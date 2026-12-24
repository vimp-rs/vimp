use std::collections::HashMap;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::nui_profile;

const PAGE: &str = include_str!("../../server/src/profiler.html");
pub const NUI_HZ: u64 = 1_000_000;

pub const OFF: usize = usize::MAX;
pub const MAX_SLICES: usize = 300_000;
pub const MAX_NAMES: usize = 20_000;
pub const MAX_NAME: usize = 200;
pub const PAGE_MARK: &str = "/*TRACE*/null";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Frame,
    Resource,
    Scope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slice {
    pub at: u64,
    pub took: u32,
    pub name: u32,
    pub res: u32,
    pub kind: Kind,
}

struct Open {
    at: u64,
    name: u32,
    res: u32,
    kind: Kind,
    kept: bool,
    own: bool,
}

#[derive(Default)]
pub struct Recorder {
    on: bool,
    in_frame: bool,
    left: i32,
    frames: usize,
    zero: u64,
    frame_at: u64,
    only: String,
    open: Vec<Open>,
    slices: Vec<Slice>,
    strings: Vec<String>,
    ids: HashMap<String, u32>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on(&self) -> bool {
        self.on
    }

    pub fn frames_left(&self) -> i32 {
        self.left
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    pub fn calls(&self) -> usize {
        self.slices.len().saturating_sub(self.frames)
    }

    pub fn empty(&self) -> bool {
        self.slices.is_empty()
    }

    pub fn slices(&self) -> &[Slice] {
        &self.slices
    }

    pub fn text(&self, id: u32) -> &str {
        self.strings.get(id as usize).map(String::as_str).unwrap_or("")
    }

    pub fn full(&self) -> bool {
        self.slices.len() >= MAX_SLICES
    }

    pub fn start(&mut self, frames: i32, only: &str, now: u64) {
        *self = Recorder::default();
        self.on = true;
        self.left = frames;
        self.only = only.to_string();
        self.zero = now;
        self.strings.push(String::new());
    }

    pub fn stop(&mut self, now: u64) {
        if !self.on {
            return;
        }
        self.close_to(0, now);
        self.end_frame(now);
        self.on = false;
    }

    pub fn frame(&mut self, now: u64) -> bool {
        if !self.on {
            return false;
        }
        self.close_to(0, now);
        let counted = self.end_frame(now);
        if (counted && self.left > 0 && {
            self.left -= 1;
            self.left == 0
        }) || self.full()
        {
            self.on = false;
            return true;
        }
        self.frame_at = now;
        self.in_frame = true;
        false
    }

    pub fn enter(&mut self, res: &str, why: &str, now: u64) -> usize {
        self.push(Kind::Resource, res, why, now, false)
    }

    pub fn scope(&mut self, res: &str, name: &str, own: bool, now: u64) -> usize {
        self.push(Kind::Scope, res, name, now, own)
    }

    pub fn leave(&mut self, depth: usize, now: u64) {
        if self.on && depth != OFF {
            self.close_to(depth, now);
        }
    }

    pub fn exit_scope(&mut self, now: u64) {
        if self.on && self.open.last().is_some_and(|o| o.own) {
            let depth = self.open.len() - 1;
            self.close_to(depth, now);
        }
    }

    pub fn json(&self, side: &str) -> String {
        let mut out = String::with_capacity(400 + self.slices.len() * 130);
        out.push_str("{\"displayTimeUnit\":\"ms\",\"otherData\":{\"app\":\"VI:MP\",\"side\":\"");
        out.push_str(side);
        out.push_str("\",\"frames\":");
        let _ = write!(out, "{}", self.frames);
        out.push_str("},\"traceEvents\":[");
        out.push_str("{\"name\":\"process_name\",\"ph\":\"M\",\"pid\":1,\"tid\":1,\"args\":{\"name\":\"VI:MP ");
        out.push_str(side);
        out.push_str("\"}},{\"name\":\"thread_name\",\"ph\":\"M\",\"pid\":1,\"tid\":1,\"args\":{\"name\":\"Frames\"}}");
        out.push_str(",{\"name\":\"thread_name\",\"ph\":\"M\",\"pid\":1,\"tid\":2,\"args\":{\"name\":\"Resources\"}}");
        let mut order: Vec<usize> = (0..self.slices.len()).collect();
        order.sort_by(|&a, &b| {
            let x = &self.slices[a];
            let y = &self.slices[b];
            x.at.cmp(&y.at)
                .then_with(|| y.took.cmp(&x.took))
                .then_with(|| b.cmp(&a))
        });
        let mut n = 0usize;
        for index in order {
            let s = &self.slices[index];
            out.push_str(",{\"name\":\"");
            match s.kind {
                Kind::Frame => {
                    n += 1;
                    let _ = write!(out, "frame {n}");
                }
                Kind::Resource => {
                    escape(&mut out, self.text(s.name));
                    out.push_str(" (");
                    escape(&mut out, self.text(s.res));
                    out.push(')');
                }
                Kind::Scope => escape(&mut out, self.text(s.name)),
            }
            out.push_str(match s.kind {
                Kind::Frame => "\",\"cat\":\"frame\"",
                Kind::Resource => "\",\"cat\":\"resource\"",
                Kind::Scope => "\",\"cat\":\"scope\"",
            });
            out.push_str(",\"ph\":\"X\",\"pid\":1,\"tid\":");
            out.push_str(if s.kind == Kind::Frame { "1" } else { "2" });
            let _ = write!(out, ",\"ts\":{},\"dur\":{}", s.at, s.took);
            if s.kind != Kind::Frame {
                out.push_str(",\"args\":{\"resource\":\"");
                escape(&mut out, self.text(s.res));
                out.push_str("\"}");
            }
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    fn push(&mut self, kind: Kind, res: &str, name: &str, now: u64, own: bool) -> usize {
        if !self.on {
            return OFF;
        }
        let kept = self.in_frame && !self.full() && (self.only.is_empty() || self.only == res);
        let name = if kept { self.id(name) } else { 0 };
        let res = if kept { self.id(res) } else { 0 };
        self.open.push(Open { at: now, name, res, kind, kept, own });
        self.open.len() - 1
    }

    fn close_to(&mut self, depth: usize, now: u64) {
        while self.open.len() > depth {
            let Some(o) = self.open.pop() else { return };
            if o.kept {
                self.add(o.at, now, o.name, o.res, o.kind);
            }
        }
    }

    fn end_frame(&mut self, now: u64) -> bool {
        if !self.in_frame {
            return false;
        }
        self.in_frame = false;
        self.frames += 1;
        let at = self.frame_at;
        self.add(at, now, 0, 0, Kind::Frame);
        true
    }

    fn add(&mut self, from: u64, to: u64, name: u32, res: u32, kind: Kind) {
        let at = from.wrapping_sub(self.zero);
        let took = if to > from { (to - from) as u32 } else { 0 };
        self.slices.push(Slice { at, took, name, res, kind });
    }

    fn id(&mut self, s: &str) -> u32 {
        let mut end = s.len().min(MAX_NAME);
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        let t = &s[..end];
        if let Some(&i) = self.ids.get(t) {
            return i;
        }
        let t = if self.strings.len() >= MAX_NAMES { "(more names)" } else { t };
        if let Some(&i) = self.ids.get(t) {
            return i;
        }
        let id = self.strings.len() as u32;
        self.strings.push(t.to_string());
        self.ids.insert(t.to_string(), id);
        id
    }
}

fn escape(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c == '<' || c == '\u{7f}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum What {
    #[default]
    Help,
    Status,
    Start,
    Nui,
    Stop,
    Save,
    View,
    Bad,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ask {
    pub what: What,
    pub frames: i32,
    pub seconds: i32,
    pub resource: String,
    pub file: String,
    pub bad: String,
}

pub fn frame_count(s: &str) -> i32 {
    if s.is_empty() || s.len() > 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    match s.parse::<i32>() {
        Ok(n) if n <= 100_000 => n,
        _ => 0,
    }
}

pub fn file_name(s: &str) -> String {
    let s = if s.len() > 5 && s.ends_with(".json") {
        &s[..s.len() - 5]
    } else {
        s
    };
    if s.is_empty() || s.len() > 60 || s.starts_with('.') {
        return String::new();
    }
    if !s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.')) {
        return String::new();
    }
    format!("{s}.json")
}

pub fn parse(w: &[String]) -> Ask {
    let mut a = Ask::default();
    let c = w.get(1).map(|s| s.to_ascii_lowercase()).unwrap_or_else(|| "help".to_string());
    let arg = w.get(2).map(String::as_str).unwrap_or("");
    let bad = |a: &mut Ask, why: &str| {
        a.what = What::Bad;
        a.bad = why.to_string();
    };
    match c.as_str() {
        "help" => a,
        "status" => {
            a.what = What::Status;
            a
        }
        "record" | "resource" => {
            if arg == "stop" && w.len() == 3 {
                a.what = What::Stop;
                return a;
            }
            a.what = What::Start;
            let count = if c == "record" {
                arg
            } else {
                w.get(3).map(String::as_str).unwrap_or("start")
            };
            if c == "resource" {
                a.resource = arg.to_string();
            }
            a.frames = frame_count(count);
            if arg.is_empty() || (count != "start" && a.frames == 0) {
                let why = if c == "record" {
                    "profiler record start | <frames> | stop"
                } else {
                    "profiler resource <name> [frames] | stop"
                };
                bad(&mut a, why);
            }
            a
        }
        "nui" => {
            a.seconds = if w.len() == 2 { 10 } else { frame_count(arg) };
            if w.len() > 3 || a.seconds == 0 || a.seconds > 60 {
                bad(&mut a, "profiler nui [seconds]: 1 to 60, default 10");
            } else {
                a.what = What::Nui;
            }
            a
        }
        "save" | "savejson" => {
            a.what = What::Save;
            a.file = file_name(arg);
            if a.file.is_empty() {
                bad(&mut a, "profiler save <name>: letters, digits, - and _");
            }
            a
        }
        "view" => {
            a.what = What::View;
            if !arg.is_empty() {
                a.file = file_name(arg);
                if a.file.is_empty() {
                    bad(&mut a, "profiler view [name]: a name profiler save gave");
                }
            }
            a
        }
        _ => {
            bad(&mut a, &format!("profiler {c} is not one of its commands: see profiler help"));
            a
        }
    }
}

pub fn help() -> &'static [&'static str] {
    &[
        "profiler record <frames>: records what every resource's scripts run in so many frames",
        "profiler record start: records until profiler record stop",
        "profiler resource <name> [frames]: records only that resource",
        "profiler nui [seconds]: records the Windows in-frame compositor (default 10; no page content)",
        "profiler status: whether it records, and what it holds",
        "profiler view [name]: opens the recording, or a saved one, in your browser",
        "profiler save <name>: keeps it as name.json, which ui.perfetto.dev and chrome://tracing open too",
    ]
}

pub fn page(html: &str, json: &str) -> String {
    let json = json.replace('<', "\\u003c");
    let Some(at) = html.find(PAGE_MARK) else { return html.to_string() };
    let mut out = String::with_capacity(html.len() + json.len());
    out.push_str(&html[..at]);
    out.push_str(&json);
    out.push_str(&html[at + PAGE_MARK.len()..]);
    out
}

pub fn profile_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(|value| PathBuf::from(value).join("ViMP").join("profiles"))
}

fn write_page(dir: &Path, name: &str, text: &str) -> bool {
    fs::create_dir_all(dir).is_ok() && fs::write(dir.join(name), text).is_ok()
}

pub struct Profiler {
    rec: Recorder,
    nui: nui_profile::Ring,
    nui_until: Option<u64>,
    last_nui: bool,
    zero: Instant,
    said: Vec<String>,
    pending_open: Option<PathBuf>,
}

impl Default for Profiler {
    fn default() -> Self {
        Profiler::new()
    }
}

impl Profiler {
    pub fn new() -> Self {
        Profiler {
            rec: Recorder::new(),
            nui: nui_profile::Ring::new(),
            nui_until: None,
            last_nui: false,
            zero: Instant::now(),
            said: Vec::new(),
            pending_open: None,
        }
    }

    fn now_us(&self) -> u64 {
        self.zero.elapsed().as_micros() as u64
    }

    pub fn nui_active(&self) -> bool {
        self.nui_until.is_some()
    }

    pub fn nui_token(&self) -> u32 {
        self.nui.active()
    }

    pub fn nui_now(&self) -> u64 {
        self.now_us()
    }

    pub fn nui_push(&self, token: u32, sample: nui_profile::Sample) {
        self.nui.push(token, sample);
    }

    pub fn nui_json(&self) -> String {
        nui_profile::json(&self.nui.trace(), NUI_HZ)
    }

    pub fn on(&self) -> bool {
        self.rec.on()
    }

    pub fn frames(&self) -> usize {
        self.rec.frames()
    }

    pub fn calls(&self) -> usize {
        self.rec.calls()
    }

    pub fn json(&self) -> String {
        self.rec.json("client")
    }

    pub fn enter(&mut self, res: &str, why: &str) -> usize {
        let now = self.now_us();
        self.rec.enter(res, why, now)
    }

    pub fn scope(&mut self, res: &str, name: &str, own: bool) -> usize {
        let now = self.now_us();
        self.rec.scope(res, name, own, now)
    }

    pub fn leave(&mut self, depth: usize) {
        let now = self.now_us();
        self.rec.leave(depth, now);
    }

    pub fn exit_scope(&mut self) {
        let now = self.now_us();
        self.rec.exit_scope(now);
    }

    pub fn tick(&mut self) -> Vec<String> {
        if let Some(until) = self.nui_until {
            if self.now_us() >= until {
                self.nui.stop(until);
                self.nui_until = None;
                self.said.push("NUI capture complete: profiler view, or profiler save <name>".to_string());
            }
        }
        if self.rec.on() {
            let now = self.now_us();
            if self.rec.frame(now) {
                let full = if self.rec.full() { " (it is full)" } else { "" };
                self.said.push(format!(
                    "Stopped the recording after {} frames{full}: profiler view, or profiler save <name>",
                    self.rec.frames()
                ));
            }
        }
        std::mem::take(&mut self.said)
    }

    pub fn take_pending_open(&mut self) -> Option<PathBuf> {
        self.pending_open.take()
    }

    pub fn stop_nui_early(&mut self) -> bool {
        if let Some(until) = self.nui_until.take() {
            let now = self.now_us();
            self.nui.stop(now.min(until));
            return true;
        }
        false
    }

    fn stop(&mut self) -> bool {
        if !self.rec.on() {
            return false;
        }
        let now = self.now_us();
        self.rec.stop(now);
        true
    }

    pub fn command(&mut self, words: &[String], dir: &Path, running: &[String]) -> Vec<String> {
        let ask = parse(words);
        let one = |line: String| vec![line];
        match ask.what {
            What::Help => help().iter().map(|line| (*line).to_string()).collect(),
            What::Bad => one(ask.bad),
            What::Status => {
                if self.nui_until.is_some() {
                    return vec!["Recording: NUI compositor".to_string()];
                }
                if self.last_nui {
                    return vec!["Recording: No; last capture: NUI compositor (profiler view)".to_string()];
                }
                let rec = if self.rec.on() {
                    if self.rec.frames_left() > 0 {
                        format!("Recording: Yes ({} frames left)", self.rec.frames_left())
                    } else {
                        "Recording: Yes".to_string()
                    }
                } else {
                    "Recording: No".to_string()
                };
                vec![
                    rec,
                    format!(
                        "Buffer: {} events over {} frames",
                        self.rec.calls(),
                        self.rec.frames()
                    ),
                ]
            }
            What::Nui => {
                if self.rec.on() || self.nui_until.is_some() {
                    return one("A recording is already taking place".to_string());
                }
                let now = self.now_us();
                self.last_nui = true;
                self.nui.start(now);
                self.nui_until = Some(now.saturating_add((ask.seconds as u64).saturating_mul(1_000_000)));
                one(format!(
                    "Recording the in-frame NUI compositor for {} s: profiler record stop ends it early",
                    ask.seconds
                ))
            }
            What::Start => {
                if self.rec.on() || self.nui_until.is_some() {
                    return one("A recording is already taking place".to_string());
                }
                if !ask.resource.is_empty() && !running.iter().any(|name| name == &ask.resource) {
                    return one(format!("no resource {} runs here", ask.resource));
                }
                if running.is_empty() {
                    return one("no resources running: join a server first".to_string());
                }
                let now = self.now_us();
                self.last_nui = false;
                self.rec.start(ask.frames, &ask.resource, now);
                one(if ask.frames > 0 {
                    format!("Started recording {} frames", ask.frames)
                } else {
                    "Started recording: profiler record stop ends it".to_string()
                })
            }
            What::Stop => {
                if let Some(until) = self.nui_until.take() {
                    let now = self.now_us();
                    self.nui.stop(now.min(until));
                    return one("Stopped NUI capture: profiler view, or profiler save <name>".to_string());
                }
                one(if self.stop() {
                    "Stopped the recording: profiler view, or profiler save <name>".to_string()
                } else {
                    "No active recording".to_string()
                })
            }
            What::Save | What::View => {
                let view = ask.what == What::View;
                let saved = view && !ask.file.is_empty();
                if !saved && (self.rec.on() || self.nui_until.is_some()) {
                    return one("it is still recording: profiler record stop first".to_string());
                }
                if !saved && !self.last_nui && self.rec.empty() {
                    return one("nothing recorded yet: profiler record <frames> or profiler nui".to_string());
                }
                if dir.as_os_str().is_empty() {
                    return one("profiler: LOCALAPPDATA is not set".to_string());
                }
                if !view {
                    let trace = if self.last_nui { self.nui_json() } else { self.json() };
                    let ok = write_page(dir, &ask.file, &trace);
                    return one(if ok {
                        format!("Saved: {}", dir.join(&ask.file).display())
                    } else {
                        "profiler save: the file cannot be written".to_string()
                    });
                }
                let json = if saved {
                    match fs::read_to_string(dir.join(&ask.file)) {
                        Ok(json) => json,
                        Err(_) => {
                            return one(format!(
                                "profiler view: no {} in {}",
                                ask.file,
                                dir.display()
                            ))
                        }
                    }
                } else {
                    if self.last_nui { self.nui_json() } else { self.json() }
                };
                if !write_page(dir, "view.html", &page(PAGE, &json)) {
                    return one("profiler view: the page cannot be written".to_string());
                }
                let path = dir.join("view.html");
                self.pending_open = Some(path.clone());
                one(format!("Opening the recording in your browser ({})", path.display()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    fn ask(s: &str) -> Ask {
        parse(&words(s))
    }

    fn list(r: &Recorder) -> String {
        let j = r.json("client");
        let mut out = String::new();
        let mut rest = j.as_str();
        while let Some(start) = rest.find("{\"name\":\"") {
            rest = &rest[start + 9..];
            let Some(end) = rest.find("\",\"cat\"") else { break };
            let next = rest.find("{\"name\":\"");
            if next.is_some_and(|n| n < end) {
                continue;
            }
            if !out.is_empty() {
                out.push_str(" | ");
            }
            out.push_str(&rest[..end]);
        }
        out
    }

    #[test]
    fn records_frames_calls_and_scopes_in_the_legacy_trace_format() {
        let mut r = Recorder::new();
        assert_eq!(r.enter("chat", "tick", 5), OFF);
        r.leave(OFF, 6);
        assert!(!r.frame(7) && r.empty());

        r.start(2, "", 1000);
        let early = r.enter("chat", "before the first frame", 1000);
        r.leave(early, 1001);
        assert!(!r.frame(1010));
        let call = r.enter("chat", "event [</script>\"\\\n\u{00f1}]", 1020);
        let thread = r.scope("chat", "chat/client.lua:3", false, 1021);
        r.scope("chat", "price", true, 1022);
        r.exit_scope(1030);
        r.exit_scope(1031);
        r.scope("chat", "left open", true, 1032);
        r.leave(thread, 1040);
        r.exit_scope(1041);
        r.leave(call, 1050);
        assert!(!r.frame(1100));
        assert_eq!(r.frames_left(), 1);
        let open = r.enter("chat", "tick", 1110);
        assert!(r.frame(1200) && !r.on());
        r.leave(open, 1210);
        assert_eq!(r.frames(), 2);
        assert_eq!(r.calls(), 5);
        assert_eq!(
            list(&r),
            "frame 1 | event [\\u003c/script>\\\"\\\\\\u000a\u{00f1}] (chat) | chat/client.lua:3 | price | left open | frame 2 | tick (chat)"
        );
        let j = r.json("client");
        assert!(j.contains("\"otherData\":{\"app\":\"VI:MP\",\"side\":\"client\",\"frames\":2}"));
        assert!(j.contains("\"ts\":20,\"dur\":30,\"args\":{\"resource\":\"chat\"}"));
        assert!(j.contains("\"cat\":\"frame\",\"ph\":\"X\",\"pid\":1,\"tid\":1,\"ts\":10,\"dur\":90}"));
        assert!(j.contains("\"name\":\"frame 2\",\"cat\":\"frame\""));
        assert!(!j.contains('<') && j.ends_with("]}"));
        let p = page("<script>const T = /*TRACE*/null;</script>", "{\"a\":\"</script>\"}");
        assert_eq!(p, "<script>const T = {\"a\":\"\\u003c/script>\"};</script>");
    }

    #[test]
    fn one_resource_filter_records_only_its_calls_until_stopped() {
        let mut r = Recorder::new();
        r.start(0, "chat", 0);
        assert!(!r.frame(1));
        let other = r.enter("other", "tick", 2);
        r.leave(other, 3);
        let chat = r.enter("chat", "tick", 4);
        r.leave(chat, 5);
        assert!(!r.frame(6) && !r.frame(7) && r.frames_left() == 0);
        r.stop(8);
        r.stop(9);
        assert_eq!(r.frames(), 3);
        assert_eq!(r.calls(), 1);
        assert_eq!(list(&r), "frame 1 | tick (chat) | frame 2 | frame 3");
        assert_eq!(r.json("client").matches("\"cat\":\"frame\"").count(), 3);
    }

    #[test]
    fn recording_stops_when_full_and_made_up_names_stop_growing() {
        let mut r = Recorder::new();
        r.start(0, "", 0);
        assert!(!r.frame(0));
        let mut t = 1u64;
        for i in 0..MAX_SLICES + 10 {
            let depth = r.enter("chat", &format!("n{i}"), t);
            r.leave(depth, t);
            t += 1;
        }
        assert!(r.on() && r.frame(t) && !r.on() && r.full());
        assert_eq!(r.slices().len(), MAX_SLICES + 1);
        assert_eq!(r.text(r.slices()[MAX_SLICES - 5].name), "(more names)");
    }

    #[test]
    fn stop_before_any_frame_and_stop_twice_are_safe() {
        let mut r = Recorder::new();
        r.start(0, "", 100);
        r.stop(200);
        assert!(!r.on());
        assert!(r.empty());
        assert_eq!(r.frames(), 0);
        r.stop(300);
        assert!(r.empty());
    }

    #[test]
    fn ask_parses_every_profiler_command_and_rejects_bad_ones() {
        let a = What::default();
        assert_eq!(a, What::Help);
        assert_eq!(ask("profiler").what, What::Help);
        assert_eq!(ask("profiler HELP").what, What::Help);
        assert_eq!(ask("profiler status").what, What::Status);
        assert_eq!(ask("profiler nui").what, What::Nui);
        assert_eq!(ask("profiler nui").seconds, 10);
        assert_eq!(ask("profiler nui 60").what, What::Nui);
        assert_eq!(ask("profiler nui 60").seconds, 60);
        assert_eq!(ask("profiler nui 0").what, What::Bad);
        assert_eq!(ask("profiler nui 61").what, What::Bad);
        assert_eq!(ask("profiler nui 5 extra").what, What::Bad);
        assert_eq!(ask("profiler record 500").what, What::Start);
        assert_eq!(ask("profiler record 500").frames, 500);
        assert_eq!(ask("profiler record start").what, What::Start);
        assert_eq!(ask("profiler record start").frames, 0);
        assert_eq!(ask("profiler record stop").what, What::Stop);
        assert_eq!(ask("profiler resource stop").what, What::Stop);
        assert_eq!(ask("profiler resource chat 20").resource, "chat");
        assert_eq!(ask("profiler resource chat 20").frames, 20);
        assert_eq!(ask("profiler resource chat").what, What::Start);
        assert_eq!(ask("profiler resource chat").frames, 0);
        for bad in [
            "profiler record",
            "profiler record 0",
            "profiler record -5",
            "profiler record 1e3",
            "profiler record 100001",
            "profiler resource",
            "profiler resource chat x",
            "profiler save",
            "profiler save ../x",
            "profiler save a\\b",
            "profiler save C:x",
            "profiler view .json",
            "profiler dance",
        ] {
            let a = ask(bad);
            assert_eq!(a.what, What::Bad, "{bad}");
            assert!(!a.bad.is_empty(), "{bad}");
        }
        let saved = ask("profiler saveJSON join.json");
        assert_eq!(saved.what, What::Save);
        assert_eq!(saved.file, "join.json");
        let view = ask("profiler view");
        assert_eq!(view.what, What::View);
        assert!(view.file.is_empty());
        assert_eq!(ask("profiler view join").file, "join.json");
        assert_eq!(ask("profiler resource chat 000020").frames, 20);
        assert_eq!(ask("profiler resource chat 000000").what, What::Bad);
        assert_eq!(ask("profiler view a.b-c_1").file, "a.b-c_1.json");
        assert_eq!(ask("profiler save a.b-c_1").file, "a.b-c_1.json");
    }

    #[test]
    fn helpers_bound_names_files_help_and_escape_like_the_legacy_header() {
        assert_eq!(frame_count(""), 0);
        assert_eq!(frame_count("0"), 0);
        assert_eq!(frame_count("000000"), 0);
        assert_eq!(frame_count("000001"), 1);
        assert_eq!(frame_count("100000"), 100_000);
        assert_eq!(frame_count("100001"), 0);
        assert_eq!(frame_count("1234567"), 0);
        assert_eq!(frame_count("12a"), 0);
        assert_eq!(file_name("join"), "join.json");
        assert_eq!(file_name("join.json"), "join.json");
        assert_eq!(file_name(".json"), "");
        assert_eq!(file_name(""), "");
        assert_eq!(file_name("a/b"), "");
        assert_eq!(file_name(&"a".repeat(60)), format!("{}.json", "a".repeat(60)));
        assert_eq!(file_name(&"a".repeat(61)), "");
        assert_eq!(file_name(".."), "");
        assert_eq!(help().len(), 7);
        assert_eq!(help()[0], "profiler record <frames>: records what every resource's scripts run in so many frames");
        assert_eq!(page("<p>none</p>", "{}"), "<p>none</p>");

        let mut r = Recorder::new();
        r.start(0, "", 0);
        r.frame(0);
        let depth = r.enter("chat", "a\"b\\c\n<d>\u{7f}\u{00e9}", 1);
        r.leave(depth, 2);
        r.frame(3);
        let j = r.json("client");
        assert!(j.contains("a\\\"b\\\\c\\u000a\\u003cd>\\u007f\u{00e9}"), "{j}");
        assert!(j.contains("\"side\":\"client\""));
    }

    #[test]
    fn profiler_controller_records_frames_saves_and_views_traces() {
        let dir = std::env::temp_dir().join(format!("vimp-prof-ctl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let running = vec!["chat".to_string()];
        let cmd = |p: &mut Profiler, line: &str| p.command(&words(line), &dir, &running);
        let mut p = Profiler::new();
        assert_eq!(cmd(&mut p, "profiler record 2"), ["Started recording 2 frames"]);
        assert_eq!(cmd(&mut p, "profiler record 5"), ["A recording is already taking place"]);
        assert!(p.tick().is_empty());
        let call = p.enter("chat", "event [</script>]");
        let thread = p.scope("chat", "chat/client.lua:3", false);
        p.scope("chat", "stock", true);
        p.exit_scope();
        p.exit_scope();
        p.scope("chat", "left open", true);
        p.leave(thread);
        p.leave(call);
        assert!(p.tick().is_empty());
        assert_eq!(
            p.tick(),
            ["Stopped the recording after 2 frames: profiler view, or profiler save <name>"]
        );
        assert!(!p.on());
        assert_eq!(
            cmd(&mut p, "profiler status"),
            ["Recording: No", "Buffer: 4 events over 2 frames"]
        );
        let saved = cmd(&mut p, "profiler save shop");
        assert!(saved[0].starts_with("Saved: "), "{saved:?}");
        let json = fs::read_to_string(dir.join("shop.json")).unwrap();
        for name in [
            "frame 1",
            "frame 2",
            "event [\\u003c/script>] (chat)",
            "chat/client.lua:3",
            "stock",
            "left open",
        ] {
            assert!(json.contains(&format!("{{\"name\":\"{name}\"")), "{name} missing: {json}");
        }
        let view = cmd(&mut p, "profiler view");
        assert!(view[0].starts_with("Opening the recording in your browser"), "{view:?}");
        let page_path = p.take_pending_open().unwrap();
        assert_eq!(page_path, dir.join("view.html"));
        let html = fs::read_to_string(&page_path).unwrap();
        assert!(html.contains("frame 2") && !html.contains(PAGE_MARK));
        assert_eq!(html.matches("</script>").count(), 1);
        let saved_view = cmd(&mut p, "profiler view shop");
        assert!(saved_view[0].starts_with("Opening the recording in your browser"), "{saved_view:?}");
        assert_eq!(p.take_pending_open(), Some(dir.join("view.html")));
        let missing = cmd(&mut p, "profiler view missing");
        assert!(missing[0].starts_with("profiler view: no missing.json in "), "{missing:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn profiler_controller_validates_running_resources_and_stops() {
        let dir = std::env::temp_dir();
        let running = vec!["chat".to_string()];
        let mut p = Profiler::new();
        assert_eq!(
            p.command(&words("profiler record 5"), &dir, &[]),
            ["no resources running: join a server first"]
        );
        assert_eq!(
            p.command(&words("profiler resource nope 5"), &dir, &running),
            ["no resource nope runs here"]
        );
        assert_eq!(
            p.command(&words("profiler record stop"), &dir, &running),
            ["No active recording"]
        );
        assert_eq!(
            p.command(&words("profiler resource chat"), &dir, &running),
            ["Started recording: profiler record stop ends it"]
        );
        assert_eq!(
            p.command(&words("profiler status"), &dir, &running),
            ["Recording: Yes", "Buffer: 0 events over 0 frames"]
        );
        p.tick();
        let other = p.enter("other", "tick");
        p.leave(other);
        assert!(p.command(&words("profiler view"), &dir, &running)[0].contains("still recording"));
        assert_eq!(
            p.command(&words("profiler record stop"), &dir, &running),
            ["Stopped the recording: profiler view, or profiler save <name>"]
        );
        assert_eq!(
            p.command(&words("profiler record stop"), &dir, &running),
            ["No active recording"]
        );
        let json = p.json();
        assert!(json.contains("\"name\":\"frame 1\""), "{json}");
        assert!(!json.contains("\"other\""), "{json}");
    }

    #[test]
    fn profiler_controller_reports_bad_commands_missing_dir_and_idle_status() {
        let dir = Path::new("");
        let running = vec!["chat".to_string()];
        let mut p = Profiler::new();
        assert_eq!(
            p.command(&words("profiler status"), dir, &running),
            ["Recording: No", "Buffer: 0 events over 0 frames"]
        );
        assert_eq!(
            p.command(&words("profiler record stop"), dir, &running),
            ["No active recording"]
        );
        assert_eq!(
            p.command(&words("profiler dance"), dir, &running),
            ["profiler dance is not one of its commands: see profiler help"]
        );
        assert!(p.command(&words("profiler save ../x"), dir, &running)[0].contains("letters, digits"));
        assert_eq!(
            p.command(&words("profiler view"), dir, &running),
            ["nothing recorded yet: profiler record <frames> or profiler nui"]
        );
        assert_eq!(p.command(&words("profiler record 1"), dir, &running), ["Started recording 1 frames"]);
        assert!(p.tick().is_empty());
        assert_eq!(
            p.tick(),
            ["Stopped the recording after 1 frames: profiler view, or profiler save <name>"]
        );
        assert_eq!(
            p.command(&words("profiler save empty"), dir, &running),
            ["profiler: LOCALAPPDATA is not set"]
        );
        assert_eq!(
            p.command(&words("profiler view"), dir, &running),
            ["profiler: LOCALAPPDATA is not set"]
        );
    }

    #[test]
    fn profiler_nui_captures_samples_until_the_deadline_or_stop() {
        let dir = std::env::temp_dir().join(format!("vimp-nui-prof-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let running = vec!["chat".to_string()];
        let cmd = |p: &mut Profiler, line: &str| p.command(&words(line), &dir, &running);
        let mut p = Profiler::new();
        assert_eq!(
            cmd(&mut p, "profiler nui 2"),
            ["Recording the in-frame NUI compositor for 2 s: profiler record stop ends it early"]
        );
        assert!(p.nui_active());
        let token = p.nui_token();
        assert_ne!(token, 0);
        assert_eq!(cmd(&mut p, "profiler status"), ["Recording: NUI compositor"]);
        assert_eq!(cmd(&mut p, "profiler nui 2"), ["A recording is already taking place"]);
        assert_eq!(cmd(&mut p, "profiler record 5"), ["A recording is already taking place"]);
        assert_eq!(
            cmd(&mut p, "profiler save x"),
            ["it is still recording: profiler record stop first"]
        );
        let now = p.nui_now().max(1000);
        for i in 0..4u64 {
            let begin = now + i * 1000;
            let fresh = i % 2 == 0;
            p.nui_push(
                token,
                nui_profile::Sample {
                    begin,
                    entered: begin + 10,
                    take: begin + 5,
                    published: begin - 20,
                    copy_begin: begin + 15,
                    copy_end: begin + 20,
                    texture_begin: begin + 12,
                    texture_end: begin + 14,
                    record_begin: begin + 20,
                    submit: begin + 30,
                    present: begin + 35,
                    end: begin + 40,
                    bytes: if fresh { 640 } else { 0 },
                    generation: 1,
                    serial: i as u32 + 1,
                    coalesced: if i == 3 { 2 } else { 0 },
                    hr: 0,
                    replaced_before_draw: i == 2,
                    result: if fresh {
                        nui_profile::Result::Fresh
                    } else {
                        nui_profile::Result::Repeat
                    },
                },
            );
        }
        p.nui_push(
            token,
            nui_profile::Sample {
                begin: now,
                result: nui_profile::Result::Ignore,
                ..nui_profile::Sample::default()
            },
        );
        assert_eq!(
            cmd(&mut p, "profiler record stop"),
            ["Stopped NUI capture: profiler view, or profiler save <name>"]
        );
        assert!(!p.nui_active());
        assert_eq!(p.nui_token(), 0);
        assert_eq!(
            cmd(&mut p, "profiler status"),
            ["Recording: No; last capture: NUI compositor (profiler view)"]
        );
        let saved = cmd(&mut p, "profiler save compositor");
        assert!(saved[0].starts_with("Saved: "), "{saved:?}");
        let json = fs::read_to_string(dir.join("compositor.json")).unwrap();
        assert!(json.contains("\"samples\":4"), "{json}");
        assert!(json.contains("\"fresh\":2,\"repeat\":2"), "{json}");
        assert!(json.contains("\"coalesced\":2"), "{json}");
        assert!(json.contains("\"replaced_before_draw\":1"), "{json}");
        assert!(json.contains("\"page_bytes\":1280"), "{json}");
        assert!(json.contains("NUI compositor (CPU)"), "{json}");
        assert!(json.contains("\"name\":\"NUI before Present\",\"cat\":\"nui\""), "{json}");
        assert!(json.contains("\"name\":\"Ensure page texture\",\"cat\":\"nui\""), "{json}");
        assert!(json.contains("\"name\":\"CPU page copy\",\"cat\":\"nui\""), "{json}");
        assert!(json.contains("\"name\":\"Record and submit\",\"cat\":\"nui\""), "{json}");
        assert!(json.contains("\"name\":\"DXGI Present call\",\"cat\":\"nui\""), "{json}");
        let view = cmd(&mut p, "profiler view");
        assert!(view[0].starts_with("Opening the recording in your browser"), "{view:?}");
        let page_path = p.take_pending_open().unwrap();
        assert_eq!(page_path, dir.join("view.html"));
        let html = fs::read_to_string(&page_path).unwrap();
        assert!(html.contains("NUI compositor (CPU)") && !html.contains(PAGE_MARK), "{html}");
        assert_eq!(html.matches("</script>").count(), 1);

        assert_eq!(
            cmd(&mut p, "profiler nui 1"),
            ["Recording the in-frame NUI compositor for 1 s: profiler record stop ends it early"]
        );
        let second = p.nui_token();
        p.nui_push(
            second,
            nui_profile::Sample {
                begin: p.nui_now(),
                result: nui_profile::Result::Fresh,
                ..nui_profile::Sample::default()
            },
        );
        p.nui_until = Some(p.now_us());
        assert_eq!(
            p.tick(),
            ["NUI capture complete: profiler view, or profiler save <name>"]
        );
        assert!(!p.nui_active());
        assert!(p.nui_json().contains("\"fresh\":1"), "{}", p.nui_json());
        assert!(p.tick().is_empty());

        assert_eq!(
            cmd(&mut p, "profiler record start"),
            ["Started recording: profiler record stop ends it"]
        );
        assert_eq!(
            cmd(&mut p, "profiler status"),
            ["Recording: Yes", "Buffer: 0 events over 0 frames"]
        );
        assert_eq!(
            cmd(&mut p, "profiler record stop"),
            ["Stopped the recording: profiler view, or profiler save <name>"]
        );
        assert_eq!(
            cmd(&mut p, "profiler save fresh"),
            ["nothing recorded yet: profiler record <frames> or profiler nui"]
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
