use std::collections::BTreeMap;

use vimp_net::SendError;
use vimp_proto::blob;

use crate::chatcmd::{self, Route, ServerChat};
use crate::resmon;
use crate::runtime::ClientRuntime;
use crate::serverui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Aqua,
    Sunset,
    Mist,
    Warn,
    Danger,
    Sun,
    Ok,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostAction {
    ConsoleReply(String),
    ConsoleWarn(String),
    Log(String),
    ChatNote { tag: String, text: String, tone: Tone },
    ChatClear,
    ConsoleClear,
    ConsoleFilter(String),
    RefreshServerInfo,
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConsoleSettings {
    pub debug: bool,
    pub prompt_debug: bool,
    pub fps: bool,
    pub tag_range: f32,
    pub ui_scale: f32,
}

impl Default for ConsoleSettings {
    fn default() -> Self {
        ConsoleSettings { debug: false, prompt_debug: false, fps: false, tag_range: 150.0, ui_scale: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingKind {
    Bool,
    Number,
}

#[derive(Clone, Copy, Debug)]
pub struct SettingSpec {
    pub name: &'static str,
    pub what: &'static str,
    pub kind: SettingKind,
    pub lo: f32,
    pub hi: f32,
}

pub const SETTINGS: [SettingSpec; 5] = [
    SettingSpec {
        name: "debug",
        what: "the F11 panel, the marks over remote players and the test commands",
        kind: SettingKind::Bool,
        lo: 0.0,
        hi: 0.0,
    },
    SettingSpec {
        name: "prompt_debug",
        what: "the game prompts' state and labels in vimp.log",
        kind: SettingKind::Bool,
        lo: 0.0,
        hi: 0.0,
    },
    SettingSpec {
        name: "fps",
        what: "a frames-a-second counter",
        kind: SettingKind::Bool,
        lo: 0.0,
        hi: 0.0,
    },
    SettingSpec {
        name: "tag_range",
        what: "no name tag past this many metres",
        kind: SettingKind::Number,
        lo: 10.0,
        hi: 2000.0,
    },
    SettingSpec {
        name: "ui_scale",
        what: "everything of VI:MP bigger or smaller",
        kind: SettingKind::Number,
        lo: 0.5,
        hi: 3.0,
    },
];

pub fn setting_spec(name: &str) -> Option<&'static SettingSpec> {
    SETTINGS.iter().find(|s| s.name == name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleKind {
    Builtin,
    Test,
}

#[derive(Clone, Copy, Debug)]
pub struct ConsoleSpec {
    pub name: &'static str,
    pub args: &'static str,
    pub what: &'static str,
    pub kind: ConsoleKind,
}

pub const CONSOLE_SPECS: [ConsoleSpec; 19] = [
    ConsoleSpec { name: "help", args: "[command]", what: "the commands and how to use them", kind: ConsoleKind::Builtin },
    ConsoleSpec { name: "clear", args: "", what: "empties the console", kind: ConsoleKind::Builtin },
    ConsoleSpec {
        name: "voicemute",
        args: "<id>",
        what: "silence this player only for you until they leave",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec {
        name: "voiceunmute",
        args: "<id>",
        what: "hear this player again (local only)",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec {
        name: "filter",
        args: "[errors | warnings] [text]",
        what: "only the lines with these words; alone: every line (Ctrl+F, Ctrl+E)",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec {
        name: "resmon",
        args: "[0 | 1]",
        what: "what each resource takes: this game's, and the server's for its admins",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec {
        name: "profiler",
        args: "record <frames> | nui [seconds] | view | help",
        what: "records script or in-frame NUI compositor performance",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec {
        name: "nui_devtools",
        args: "",
        what: "opens WebView2 DevTools for active resource pages (NUI)",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec {
        name: "nui_gpu_diagnostics",
        args: "arm | status | off",
        what: "local one-shot device-loss diagnostics for the in-frame NUI compositor",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec {
        name: "settings",
        args: "",
        what: "the settings you can change here and their values",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec {
        name: "cmdlist",
        args: "",
        what: "every command: the console's, the chat's, the resources' and the server's",
        kind: ConsoleKind::Builtin,
    },
    ConsoleSpec { name: "say", args: "<text>", what: "a chat line, or a server command with /", kind: ConsoleKind::Builtin },
    ConsoleSpec { name: "quit", args: "", what: "closes the game", kind: ConsoleKind::Builtin },
    ConsoleSpec {
        name: "ents",
        args: "",
        what: "the remote players and cars, and marks over them",
        kind: ConsoleKind::Test,
    },
    ConsoleSpec {
        name: "mark",
        args: "<text>",
        what: "a line in vimp.log with the time and where you are",
        kind: ConsoleKind::Test,
    },
    ConsoleSpec {
        name: "clearworld",
        args: "[peds | cars]",
        what: "the game's own people and cars within 150 m go",
        kind: ConsoleKind::Test,
    },
    ConsoleSpec { name: "tasks", args: "", what: "the tasks of your character, in the log", kind: ConsoleKind::Test },
    ConsoleSpec { name: "scripts", args: "[kill <name>]", what: "the game scripts that run", kind: ConsoleKind::Test },
    ConsoleSpec {
        name: "controls",
        args: "",
        what: "15 s of control numbers, in the log",
        kind: ConsoleKind::Test,
    },
];

pub fn console_spec(name: &str) -> Option<&'static ConsoleSpec> {
    CONSOLE_SPECS.iter().find(|s| s.name == name)
}

fn g6(value: f32) -> String {
    let v = f64::from(value);
    if v == 0.0 {
        return "0".to_string();
    }
    let exp = v.abs().log10().floor() as i32;
    if (-4..6).contains(&exp) {
        let dec = (5 - exp).max(0) as usize;
        let mut s = format!("{:.*}", dec, v);
        if s.contains('.') {
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
        s
    } else {
        let mut s = format!("{:.*e}", 5, v);
        if let Some(e) = s.find('e') {
            let mut mant = s[..e].to_string();
            let rest = s[e..].to_string();
            if mant.contains('.') {
                while mant.ends_with('0') {
                    mant.pop();
                }
                if mant.ends_with('.') {
                    mant.pop();
                }
            }
            s = format!("{mant}{rest}");
        }
        s
    }
}

impl ConsoleSettings {
    pub fn value_text(&self, name: &str) -> Option<String> {
        match name {
            "debug" => Some(if self.debug { "1" } else { "0" }.to_string()),
            "prompt_debug" => Some(if self.prompt_debug { "1" } else { "0" }.to_string()),
            "fps" => Some(if self.fps { "1" } else { "0" }.to_string()),
            "tag_range" => Some(g6(self.tag_range)),
            "ui_scale" => Some(g6(self.ui_scale)),
            _ => None,
        }
    }

    fn bool_mut(&mut self, name: &str) -> Option<&mut bool> {
        match name {
            "debug" => Some(&mut self.debug),
            "prompt_debug" => Some(&mut self.prompt_debug),
            "fps" => Some(&mut self.fps),
            _ => None,
        }
    }

    fn num_mut(&mut self, name: &str) -> Option<&mut f32> {
        match name {
            "tag_range" => Some(&mut self.tag_range),
            "ui_scale" => Some(&mut self.ui_scale),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerState {
    pub pos: [f32; 3],
    pub heading_rad: f32,
    pub alive: bool,
}

impl PlayerState {
    pub fn pose(&self) -> vimp_proto::Pose {
        vimp_proto::Pose {
            pos: self.pos,
            heading: self.heading_rad.to_degrees().rem_euclid(360.0),
            vel: [0.0; 3],
            flags: 0,
            rot: [0.0; 2],
            spin: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RangePlayer {
    pub id: u16,
    pub name: String,
    pub pos: Option<[f32; 3]>,
}

pub trait HostEnv {
    fn player(&self) -> Option<PlayerState>;
    fn clock(&self) -> Option<(i32, i32)>;
    fn set_clock(&mut self, hours: i32, minutes: i32);
    fn kill(&mut self);
    fn fps(&self) -> i32;
    fn server_name(&self) -> &str;
    fn set_clipboard(&mut self, text: &str) -> bool;

    fn range_players(&self) -> Vec<RangePlayer> {
        Vec::new()
    }

    fn voice_mute(&mut self, _id: u16, _name: &str) {}

    fn voice_unmute(&mut self, _id: u16) {}

    fn resource_commands(&self) -> Vec<String> {
        Vec::new()
    }

    fn run_resource_command(&mut self, _line: &str) -> bool {
        false
    }

    fn run_test_command(&mut self, _line: &str) -> bool {
        false
    }

    fn profiler(&mut self, _args: &[String]) -> Vec<String> {
        Vec::new()
    }

    fn nui_gpu_diagnostics(&mut self, _arg: &str) -> String {
        String::new()
    }

    fn nui_devtools(&mut self) -> bool {
        false
    }

    fn local_health(&self) -> Option<i32> {
        None
    }

    fn camera(&self) -> Option<vimp_ui::Cam> {
        None
    }

    fn projection(&self) -> vimp_ui::Projection {
        vimp_ui::Projection::default()
    }

    fn menu_open(&self) -> bool {
        false
    }

    fn loadscreen(&self) -> bool {
        false
    }

    fn world_ready(&self) -> bool {
        true
    }

    fn voice_on(&self) -> bool {
        false
    }

    fn voice_talking(&self, _id: u16) -> bool {
        false
    }

    fn voice_self_talking(&self) -> bool {
        false
    }

    fn extra_tags(
        &self,
        _me_pos: [f32; 3],
        _cam: vimp_ui::Cam,
        _now: u64,
        _theme: &vimp_ui::Theme,
    ) -> Vec<vimp_ui::TagView> {
        Vec::new()
    }
}

#[derive(Debug, Default)]
pub struct Host {
    pub settings: ConsoleSettings,
    pub debug_panel: bool,
    time_ask: Option<(i32, i32, u64)>,
}

fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in line.chars() {
        if ch == ' ' || ch == '\t' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn rest(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    while i < bytes.len() && bytes[i] != b' ' {
        i += 1;
    }
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    line[i..].to_string()
}

fn reply(actions: &mut Vec<HostAction>, text: impl Into<String>) {
    actions.push(HostAction::ConsoleReply(text.into()));
}

fn warn(actions: &mut Vec<HostAction>, text: impl Into<String>) {
    actions.push(HostAction::ConsoleWarn(text.into()));
}

fn note(actions: &mut Vec<HostAction>, tag: &str, text: impl Into<String>, tone: Tone) {
    let text = text.into();
    actions.push(HostAction::Log(format!("chat: [{tag}] {text}")));
    actions.push(HostAction::ChatNote { tag: tag.to_string(), text, tone });
}

fn ping_tone(ms: u64) -> Tone {
    if ms < 80 {
        Tone::Ok
    } else if ms < 160 {
        Tone::Warn
    } else {
        Tone::Danger
    }
}

fn clean_heading(deg: f32) -> f32 {
    let mut d = deg % 360.0;
    d += 360.0;
    d % 360.0
}

impl Host {
    pub fn new() -> Self {
        Host::default()
    }

    fn setting(&mut self, name: &str, w: &[String], actions: &mut Vec<HostAction>) {
        let Some(spec) = setting_spec(name) else { return };
        if spec.kind == SettingKind::Bool {
            if w.len() < 2 {
                let slot = self.settings.bool_mut(name).unwrap();
                *slot = !*slot;
                let val = self.settings.value_text(name).unwrap();
                reply(actions, format!("{} = {}  ({})", name, val, spec.what));
            } else {
                let v = resmon::on_off(&w[1]);
                if v < 0 {
                    warn(actions, format!("{name}: 0 or 1"));
                    return;
                }
                *self.settings.bool_mut(name).unwrap() = v == 1;
                let val = self.settings.value_text(name).unwrap();
                reply(actions, format!("{name} = {val}"));
            }
        } else if w.len() < 2 {
            let val = self.settings.value_text(name).unwrap();
            reply(actions, format!("{} = {}  ({})", name, val, spec.what));
        } else {
            let parsed = w[1].parse::<f32>().ok().filter(|v| v.is_finite());
            let valid = parsed.filter(|v| *v >= spec.lo && *v <= spec.hi);
            let Some(v) = valid else {
                warn(actions, format!("{}: a number from {} to {}", name, g6(spec.lo), g6(spec.hi)));
                return;
            };
            *self.settings.num_mut(name).unwrap() = v;
            let val = self.settings.value_text(name).unwrap();
            reply(actions, format!("{name} = {val}"));
        }
        let val = self.settings.value_text(name).unwrap();
        actions.push(HostAction::Log(format!(
            "console: {name}={val} (until the game closes; vimp.ini keeps it)"
        )));
        if name == "debug" && self.settings.debug {
            self.debug_panel = true;
        }
    }

    pub fn all_names(&self, runtime: &ClientRuntime, env: &dyn HostEnv) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for s in &CONSOLE_SPECS {
            if s.kind != ConsoleKind::Test || self.settings.debug {
                names.push(s.name.to_string());
            }
        }
        for s in &SETTINGS {
            names.push(s.name.to_string());
        }
        for s in chatcmd::specs() {
            if s.where_ == chatcmd::Where::Local && s.name != "help" && s.name != "clear" {
                names.push(s.name.to_string());
            }
        }
        match runtime.scripts() {
            Some(scripts) => {
                for c in scripts.command_names() {
                    names.push(c.to_ascii_lowercase());
                }
            }
            None => {
                for c in env.resource_commands() {
                    names.push(c.to_ascii_lowercase());
                }
            }
        }
        for c in &runtime.server_chat().commands {
            names.push(c.clone());
        }
        names.sort();
        names.dedup();
        names
    }

    fn console_help(&mut self, w: &[String], actions: &mut Vec<HostAction>) {
        if w.len() > 1 {
            let c = w[1].to_ascii_lowercase();
            if let Some(s) = console_spec(&c) {
                let args = if s.args.is_empty() { String::new() } else { format!(" {}", s.args) };
                let test = if s.kind == ConsoleKind::Test { " (with debug on)" } else { "" };
                reply(actions, format!("{c}{args} · {}{test}", s.what));
            } else if let Some(s) = setting_spec(&c) {
                let value = self.settings.value_text(&c).unwrap();
                let arg = if s.kind == SettingKind::Bool { " [0 | 1]" } else { " [value]" };
                reply(actions, format!("{c}{arg} · {} (now {value})", s.what));
            } else if let Some(s) = chatcmd::find(&c) {
                let args = if s.args.is_empty() { String::new() } else { format!(" {}", s.args) };
                reply(actions, format!("{c}{args} · {}", s.what));
            } else {
                warn(actions, format!("no command {c} here: help lists them"));
            }
            return;
        }
        let mut own = String::new();
        let mut tests = String::new();
        for s in &CONSOLE_SPECS {
            if s.kind == ConsoleKind::Test {
                tests.push(' ');
                tests.push_str(s.name);
            } else {
                own.push(' ');
                own.push_str(s.name);
            }
        }
        let mut sets = String::new();
        for s in &SETTINGS {
            sets.push(' ');
            sets.push_str(s.name);
        }
        reply(actions, format!("Console:{own}"));
        reply(
            actions,
            format!("Settings (the name alone says or turns it over; with a value sets it, until the game closes):{sets}"),
        );
        reply(
            actions,
            format!(
                "Tests (with debug on):{tests}{}",
                if self.settings.debug { "" } else { "  [debug is off: debug 1]" }
            ),
        );
        reply(actions, "cmdlist: every command, the chat's, the resources' and the server's too. help <command>: how to use it.");
        reply(actions, "Tab completes, Up/Down: lines typed before, PgUp/PgDn scroll, Ctrl+L empties, F8 or Esc closes.");
        reply(actions, "Ctrl+F filters the lines, Ctrl+E keeps the errors, Ctrl+Up/Down picks a line, Enter opens its object, Ctrl+C copies it.");
    }

    fn cmdlist_lines(&self, runtime: &ClientRuntime, env: &dyn HostEnv, actions: &mut Vec<HostAction>) {
        let mut chat = String::new();
        for s in chatcmd::specs() {
            if s.where_ == chatcmd::Where::Local {
                chat.push(' ');
                chat.push_str(s.name);
            }
        }
        let mut res = String::new();
        let names = match runtime.scripts() {
            Some(scripts) => scripts.command_names(),
            None => env.resource_commands(),
        };
        for c in names {
            res.push(' ');
            res.push_str(&c);
        }
        let sc = runtime.server_chat();
        let mut srv = String::new();
        for c in &sc.commands {
            srv.push(' ');
            srv.push_str(c);
        }
        let mut own = String::new();
        for s in &CONSOLE_SPECS {
            own.push(' ');
            own.push_str(s.name);
        }
        for s in &SETTINGS {
            own.push(' ');
            own.push_str(s.name);
        }
        reply(actions, format!("Console:{own}"));
        reply(actions, format!("Chat's (here without the /):{chat}"));
        reply(actions, format!("Client resources':{}", if res.is_empty() { " none".to_string() } else { res }));
        let server = if !sc.listed {
            " it does not list them (an older one)".to_string()
        } else if srv.is_empty() {
            " none".to_string()
        } else {
            srv
        };
        reply(actions, format!("Server's:{server}"));
    }

    fn send_chat(runtime: &mut ClientRuntime, line: &str) -> Result<(), &'static str> {
        if runtime.player_id().is_none() {
            return Err("not in a server");
        }
        match runtime.send_chat(line) {
            Ok(()) => Ok(()),
            Err(SendError::NotConnected) => Err("not in a server"),
            Err(SendError::Unsupported | SendError::InvalidPose) => Err("this server does not take chat"),
        }
    }

    fn to_server(&self, line: &str, runtime: &mut ClientRuntime, actions: &mut Vec<HostAction>) {
        match Self::send_chat(runtime, line) {
            Ok(()) => actions.push(HostAction::Log(format!("console: sent to the server: {line}"))),
            Err(msg) => warn(actions, msg),
        }
    }

    pub fn run_console_line(
        &mut self,
        raw: &str,
        now: u64,
        runtime: &mut ClientRuntime,
        env: &mut dyn HostEnv,
    ) -> Vec<HostAction> {
        let mut actions = Vec::new();
        let mut line = raw;
        while line.starts_with(' ') || line.starts_with('/') {
            line = &line[1..];
        }
        let w = words(line);
        let Some(first) = w.first() else { return actions };
        let cmd = first.to_ascii_lowercase();
        if let Some(spec) = console_spec(&cmd) {
            if spec.kind == ConsoleKind::Test {
                if !self.settings.debug {
                    warn(&mut actions, format!("{cmd}: a test command: debug 1 first"));
                    return actions;
                }
                let tail = if line.len() > first.len() { &line[first.len()..] } else { "" };
                let l = format!("/{cmd}{tail}");
                if !env.run_test_command(&l) {
                    warn(&mut actions, format!("{cmd}: did not take {line}"));
                }
                return actions;
            }
            match cmd.as_str() {
                "help" => self.console_help(&w, &mut actions),
                "clear" => actions.push(HostAction::ConsoleClear),
                "filter" => actions.push(HostAction::ConsoleFilter(rest(line))),
                "voicemute" | "voiceunmute" => {
                    if w.len() != 2
                        || w[1].is_empty()
                        || w[1].len() > 5
                        || !w[1].bytes().all(|b| b.is_ascii_digit())
                    {
                        warn(&mut actions, format!("usage: {cmd} <server player ID>"));
                        return actions;
                    }
                    let Ok(n) = w[1].parse::<u32>() else {
                        warn(&mut actions, format!("usage: {cmd} <server player ID>"));
                        return actions;
                    };
                    if n > 65535 || Some(n as u16) == runtime.player_id() {
                        warn(&mut actions, "choose another player's ID");
                        return actions;
                    }
                    let id = n as u16;
                    if cmd == "voiceunmute" {
                        env.voice_unmute(id);
                    } else {
                        let name = runtime.roster().get(&id).cloned();
                        if !runtime.roster_on() || name.is_none() {
                            warn(&mut actions, "not in this server's player list; use players to check the ID");
                            return actions;
                        }
                        env.voice_mute(id, name.as_deref().unwrap_or(""));
                    }
                    reply(&mut actions, format!("{cmd} {}: applied only for you", w[1]));
                }
                "resmon" => {
                    let msg = runtime.resmon_mut().command(w.get(1).map(String::as_str));
                    reply(&mut actions, msg);
                }
                "profiler" => {
                    let lines = match runtime.scripts() {
                        Some(scripts) => scripts.profiler_command(&w),
                        None => env.profiler(&w),
                    };
                    for l in lines {
                        reply(&mut actions, l);
                    }
                }
                "nui_gpu_diagnostics" => {
                    let arg = if w.len() > 2 {
                        ""
                    } else if w.len() == 2 {
                        w[1].as_str()
                    } else {
                        "status"
                    };
                    let text = env.nui_gpu_diagnostics(&arg.to_ascii_lowercase());
                    reply(&mut actions, text);
                }
                "nui_devtools" => {
                    let off = serverui::says(runtime.convar("vimp_nui_devtools")) == 0;
                    if off && runtime.player_id().is_some() {
                        match runtime.send_blob(blob::KIND_DEVTOOLS_ASK, &[]) {
                            Ok(()) => reply(&mut actions, "nui_devtools: asking this server (vimp.nui_devtools)..."),
                            Err(SendError::NotConnected) => warn(&mut actions, "not in a server"),
                            Err(_) => warn(&mut actions, "this server does not take it"),
                        }
                    } else if env.nui_devtools() {
                        reply(&mut actions, "opening NUI DevTools window...");
                    } else {
                        warn(&mut actions, "no NUI window running yet (join a server with a resource page first)");
                    }
                }
                "settings" => {
                    for s in &SETTINGS {
                        let v = self.settings.value_text(s.name).unwrap();
                        reply(&mut actions, format!("{} = {}  ({})", s.name, v, s.what));
                    }
                }
                "cmdlist" => self.cmdlist_lines(runtime, env, &mut actions),
                "say" => {
                    let text = rest(line);
                    if text.is_empty() {
                        warn(&mut actions, "say <text>");
                    } else {
                        self.to_server(&text, runtime, &mut actions);
                    }
                }
                "quit" => {
                    actions.push(HostAction::Log("console: quit".to_string()));
                    actions.push(HostAction::Quit);
                }
                _ => {}
            }
            return actions;
        }
        if setting_spec(&cmd).is_some() {
            self.setting(&cmd, &w, &mut actions);
            return actions;
        }
        if let Some(s) = chatcmd::find(&cmd) {
            let local_here = s.where_ == chatcmd::Where::Local && !chatcmd::has(&runtime.server_chat().commands, &cmd);
            if local_here {
                let l = format!("/{line}");
                if self.chat_dispatch(&l, now, runtime, env, &mut actions) {
                    return actions;
                }
            }
        }
        let ran = match runtime.scripts() {
            Some(scripts) => scripts.command(line),
            None => env.run_resource_command(line),
        };
        if ran {
            return actions;
        }
        let sc = runtime.server_chat().clone();
        if !sc.listed || chatcmd::has(&sc.commands, &cmd) {
            self.to_server(&format!("/{line}"), runtime, &mut actions);
        } else {
            warn(&mut actions, format!("no command {cmd} here or on this server: help lists them"));
        }
        actions
    }

    pub fn run_chat_line(
        &mut self,
        line: &str,
        now: u64,
        runtime: &mut ClientRuntime,
        env: &mut dyn HostEnv,
    ) -> Vec<HostAction> {
        let mut actions = Vec::new();
        let handled = self.chat_dispatch(line, now, runtime, env, &mut actions);
        if !handled {
            match Self::send_chat(runtime, line) {
                Ok(()) => actions.push(HostAction::Log(format!("chat: sent {} bytes", line.len()))),
                Err(msg) => actions.push(HostAction::Log(format!("chat: not sent: {msg}"))),
            }
        }
        actions
    }

    fn chat_dispatch(
        &mut self,
        line: &str,
        now: u64,
        runtime: &mut ClientRuntime,
        env: &mut dyn HostEnv,
        actions: &mut Vec<HostAction>,
    ) -> bool {
        let w = chatcmd::word(line);
        if w.is_empty() {
            return false;
        }
        let srv = runtime.server_chat().clone();
        if w == "me" && chatcmd::me_action(line).is_empty() {
            note(actions, "me", format!("/me <what you do>: * {} waves", runtime.config.client.name), Tone::Warn);
            return true;
        }
        if let Some(t) = chatcmd::find(&w) {
            if t.where_ == chatcmd::Where::Debug && !chatcmd::has(&srv.commands, &w) {
                note(
                    actions,
                    "chat",
                    format!("/{w} is in the F8 console now (with debug on: debug 1 there)"),
                    Tone::Warn,
                );
                return true;
            }
        }
        if w == "help" {
            self.chat_help(line, &srv, actions);
            return !chatcmd::has(&srv.commands, "help");
        }
        let route = chatcmd::route(&w, &srv);
        let ran = route != Route::RunHere
            && match runtime.scripts() {
                Some(scripts) => scripts.command(line),
                None => env.run_resource_command(line),
            };
        if ran {
            return true;
        }
        match route {
            Route::RunHere => self.chat_local(&w, line, now, runtime, env, actions),
            Route::ToServer => false,
            Route::ToFallback => {
                let body = chatcmd::fallback_request(line);
                match runtime.send_blob(blob::KIND_EVENT, &body) {
                    Ok(()) => {}
                    Err(SendError::NotConnected) => actions.push(HostAction::Log("chat: not sent: not in a server".into())),
                    Err(_) => actions.push(HostAction::Log("chat: not sent: this server does not take it".into())),
                }
                true
            }
            Route::Unknown => {
                note(actions, "chat", format!("no command /{w} here or on this server: /help lists them"), Tone::Warn);
                true
            }
        }
    }

    fn chat_help(&mut self, line: &str, srv: &ServerChat, actions: &mut Vec<HostAction>) {
        let join = |names: &[String]| -> String {
            let mut s = String::new();
            for n in names {
                s.push_str(if s.is_empty() { "/" } else { "  /" });
                s.push_str(n);
            }
            s
        };
        let a = chatcmd::args(line);
        if !a.is_empty() {
            let mut w = a[0].to_ascii_lowercase();
            if w.starts_with('/') {
                w.remove(0);
            }
            let spec = chatcmd::find(&w);
            let server = chatcmd::has(&srv.commands, &w);
            if spec.is_none() && !server {
                note(actions, "help", format!("no command /{w} here: /help lists them"), Tone::Warn);
                return;
            }
            let args = match spec {
                Some(s) if !s.args.is_empty() => format!(" {}", s.args),
                _ => String::new(),
            };
            let what = spec.map(|s| s.what).unwrap_or("a command of the server");
            note(
                actions,
                "help",
                format!("/{w}{args} · {what}{}", if server { " (the server's)" } else { "" }),
                Tone::Aqua,
            );
            return;
        }
        let mut ours = Vec::new();
        let mut tests = Vec::new();
        for s in chatcmd::specs() {
            if s.where_ == chatcmd::Where::Local && !chatcmd::has(&srv.commands, s.name) {
                ours.push(s.name.to_string());
            }
            if s.where_ == chatcmd::Where::Debug {
                tests.push(s.name.to_string());
            }
        }
        note(actions, "help", format!("Yours: {}", join(&ours)), Tone::Aqua);
        if srv.listed {
            if srv.commands.is_empty() {
                note(actions, "help", "This server has no commands of its own.", Tone::Sunset);
            } else {
                note(actions, "help", format!("Server: {}", join(&srv.commands)), Tone::Sunset);
            }
        } else {
            note(
                actions,
                "help",
                "This server does not list its commands (an older one): /passive /pvp /team if it has them.",
                Tone::Sunset,
            );
        }
        let tests_part = if tests.is_empty() { String::new() } else { format!(": {}", join(&tests)) };
        note(
            actions,
            "help",
            format!("F8: the console (debug, resmon, the test commands{tests_part})"),
            Tone::Mist,
        );
        note(
            actions,
            "help",
            "/help <command>: how to use it. Tab completes, Up/Down: lines sent, Shift selects, Ctrl+C/X/V/A, PgUp/PgDn scroll, Ctrl+Up/Down pick a line to copy.",
            Tone::Aqua,
        );
        actions.push(HostAction::RefreshServerInfo);
    }

    fn chat_local(
        &mut self,
        w: &str,
        line: &str,
        now: u64,
        runtime: &mut ClientRuntime,
        env: &mut dyn HostEnv,
        actions: &mut Vec<HostAction>,
    ) -> bool {
        match w {
            "help" => true,
            "clear" => {
                actions.push(HostAction::ChatClear);
                true
            }
            "players" => {
                self.players_list(env, runtime, actions);
                true
            }
            "id" => {
                let id = runtime.player_id().map(i64::from).unwrap_or(-1);
                note(
                    actions,
                    "id",
                    format!("you are #{id} {} on {}", runtime.config.client.name, env.server_name()),
                    Tone::Aqua,
                );
                true
            }
            "pos" => {
                let Some(player) = env.player() else {
                    note(actions, "pos", "no character of yours yet", Tone::Warn);
                    return true;
                };
                let xyz = format!("{:.1} {:.1} {:.1}", player.pos[0], player.pos[1], player.pos[2]);
                let copied = env.set_clipboard(&xyz);
                let heading = clean_heading(player.heading_rad * 57.29578);
                note(
                    actions,
                    "pos",
                    format!("{xyz} · heading {heading:.0}{}", if copied { " (copied)" } else { "" }),
                    Tone::Aqua,
                );
                true
            }
            "time" => {
                let a = chatcmd::args(line);
                let (h, m) = env.clock().unwrap_or((0, 0));
                if a.is_empty() {
                    note(
                        actions,
                        "time",
                        format!("{h:02}:{m:02} in your game (/time 14:30, day or night sets it, only for you)"),
                        Tone::Aqua,
                    );
                    return true;
                }
                let Some((nh, nm)) = chatcmd::clock(&a[0]) else {
                    note(actions, "time", "/time <hh[:mm]> or day, night, dawn, dusk", Tone::Warn);
                    return true;
                };
                env.set_clock(nh, nm);
                self.time_ask = Some((nh, nm, now.saturating_add(500)));
                note(actions, "time", format!("{h:02}:{m:02} -> {nh:02}:{nm:02}, only in your game"), Tone::Aqua);
                true
            }
            "kill" => {
                match env.player() {
                    Some(p) if p.alive => {
                        env.kill();
                        note(actions, "kill", "down", Tone::Danger);
                    }
                    _ => note(actions, "kill", "nothing to do", Tone::Warn),
                }
                true
            }
            "ping" => {
                let have = runtime.ping_ms();
                let ms = have.unwrap_or(0);
                note(
                    actions,
                    "ping",
                    format!("{ms} ms to {}{}", env.server_name(), if have.is_some() { "" } else { " (not measured yet)" }),
                    ping_tone(ms),
                );
                true
            }
            "fps" => {
                self.settings.fps = !self.settings.fps;
                let fps = env.fps();
                let each = if fps > 0 { 1000.0 / f64::from(fps) } else { 0.0 };
                let state = if self.settings.fps { "on, top centre (/fps again: off)" } else { "off" };
                note(actions, "fps", format!("{fps} frames a second ({each:.1} ms each) · counter {state}"), Tone::Aqua);
                true
            }
            _ => false,
        }
    }

    fn players_list(&self, env: &dyn HostEnv, runtime: &ClientRuntime, actions: &mut Vec<HostAction>) {
        let range = env.range_players();
        let mut positions: BTreeMap<u16, Option<[f32; 3]>> = BTreeMap::new();
        let mut all: BTreeMap<u16, String> = runtime.roster().clone();
        for p in runtime.world().players() {
            if p.kind == vimp_ui::PLAYER_KIND && p.net != vimp_ui::MIRROR_ID && !p.name.is_empty() {
                all.insert(p.net, p.name.clone());
            }
            if let Some(pose) = p.last_pose() {
                positions.insert(p.net, Some(pose.pos));
            }
        }
        for p in &range {
            if p.pos.is_some() || !positions.contains_key(&p.id) {
                positions.insert(p.id, p.pos);
            }
            if !p.name.is_empty() {
                all.insert(p.id, p.name.clone());
            }
        }
        let my = runtime.player_id();
        if let Some(id) = my {
            all.insert(id, runtime.config.client.name.clone());
        }
        let local = env.player();
        let mut parts: Vec<String> = Vec::new();
        for (id, name) in &all {
            let mut s = format!("#{id} {name}");
            if Some(*id) == my {
                s.push_str(" (you)");
            } else if let (Some(me), Some(Some(at))) = (local, positions.get(id)) {
                let dx = at[0] - me.pos[0];
                let dy = at[1] - me.pos[1];
                let dz = at[2] - me.pos[2];
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                let m = if dist < 1000.0 { format!("{dist:.0} m") } else { format!("{:.1} km", dist / 1000.0) };
                s.push(' ');
                s.push_str(&m);
            } else {
                s.push_str(" (far)");
            }
            parts.push(s);
        }
        let count = all.len();
        let first = format!(
            "{count} {} in the server{}",
            if count == 1 { "player" } else { "players" },
            if runtime.roster_on() { "" } else { " (in range: this server does not send its list)" }
        );
        note(actions, "players", first, Tone::Aqua);
        for chunk in parts.chunks(6) {
            note(actions, "players", chunk.join(" · "), Tone::Mist);
        }
    }

    pub fn step(&mut self, now: u64, env: &dyn HostEnv) -> Vec<HostAction> {
        let mut actions = Vec::new();
        let Some((th, tm, at)) = self.time_ask else { return actions };
        if now < at {
            return actions;
        }
        self.time_ask = None;
        let Some((h, m)) = env.clock() else { return actions };
        actions.push(HostAction::Log(format!(
            "time: asked {th:02}:{tm:02}, the clock says {h:02}:{m:02}"
        )));
        let diff = ((h * 60 + m) - (th * 60 + tm)).abs();
        if diff > 30 && diff < 24 * 60 - 30 {
            note(&mut actions, "time", format!("the game kept its own clock ({h}:{m:02})"), Tone::Warn);
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use vimp_proto::{Item, Msg};

    use super::*;
    use crate::{roster, RuntimeConfig};

    struct MockEnv {
        player: RefCell<Option<PlayerState>>,
        clock: Cell<(i32, i32)>,
        asked_clock: Cell<Option<(i32, i32)>>,
        killed: Cell<u32>,
        fps: Cell<i32>,
        server: String,
        clipboard: RefCell<String>,
        range: RefCell<Vec<RangePlayer>>,
        muted: RefCell<Vec<(u16, String)>>,
        unmuted: RefCell<Vec<u16>>,
        resource_cmds: RefCell<Vec<String>>,
        resource_line: RefCell<Option<String>>,
        test_line: RefCell<Option<String>>,
        gpu_arg: RefCell<String>,
        devtools: Cell<bool>,
    }

    impl MockEnv {
        fn new() -> Self {
            MockEnv {
                player: RefCell::new(None),
                clock: Cell::new((12, 30)),
                asked_clock: Cell::new(None),
                killed: Cell::new(0),
                fps: Cell::new(60),
                server: "Vice Beach".into(),
                clipboard: RefCell::new(String::new()),
                range: RefCell::new(Vec::new()),
                muted: RefCell::new(Vec::new()),
                unmuted: RefCell::new(Vec::new()),
                resource_cmds: RefCell::new(Vec::new()),
                resource_line: RefCell::new(None),
                test_line: RefCell::new(None),
                gpu_arg: RefCell::new(String::new()),
                devtools: Cell::new(false),
            }
        }
    }

    impl HostEnv for MockEnv {
        fn player(&self) -> Option<PlayerState> {
            *self.player.borrow()
        }

        fn clock(&self) -> Option<(i32, i32)> {
            Some(self.clock.get())
        }

        fn set_clock(&mut self, hours: i32, minutes: i32) {
            self.asked_clock.set(Some((hours, minutes)));
            self.clock.set((hours, minutes));
        }

        fn kill(&mut self) {
            self.killed.set(self.killed.get() + 1);
            if let Some(p) = self.player.borrow_mut().as_mut() {
                p.alive = false;
            }
        }

        fn fps(&self) -> i32 {
            self.fps.get()
        }

        fn server_name(&self) -> &str {
            &self.server
        }

        fn set_clipboard(&mut self, text: &str) -> bool {
            *self.clipboard.borrow_mut() = text.to_string();
            true
        }

        fn range_players(&self) -> Vec<RangePlayer> {
            self.range.borrow().clone()
        }

        fn voice_mute(&mut self, id: u16, name: &str) {
            self.muted.borrow_mut().push((id, name.to_string()));
        }

        fn voice_unmute(&mut self, id: u16) {
            self.unmuted.borrow_mut().push(id);
        }

        fn resource_commands(&self) -> Vec<String> {
            self.resource_cmds.borrow().clone()
        }

        fn run_resource_command(&mut self, line: &str) -> bool {
            *self.resource_line.borrow_mut() = Some(line.to_string());
            false
        }

        fn run_test_command(&mut self, line: &str) -> bool {
            *self.test_line.borrow_mut() = Some(line.to_string());
            true
        }

        fn profiler(&mut self, args: &[String]) -> Vec<String> {
            vec![format!("profiler: {}", args.join(" "))]
        }

        fn nui_gpu_diagnostics(&mut self, arg: &str) -> String {
            *self.gpu_arg.borrow_mut() = arg.to_string();
            format!("gpu: {arg}")
        }

        fn nui_devtools(&mut self) -> bool {
            self.devtools.get()
        }
    }

    fn legacy_runtime(id: u16) -> ClientRuntime {
        let mut rt = ClientRuntime::new(RuntimeConfig::new("Ana"));
        let welcome = Msg::welcome_with_session(id, 20, 5000, rt.session());
        assert!(rt.on_datagram(&welcome, 5));
        assert_eq!(rt.player_id(), Some(id));
        let _ = rt.take_events();
        rt
    }

    fn chat_sent(rt: &mut ClientRuntime, now: u64) -> Vec<String> {
        let mut out = Vec::new();
        for datagram in rt.tick(now, None) {
            let Some(msg) = Msg::decode(&datagram) else { continue };
            if let Msg::Rel { item: Item::Blob { kind, data, .. }, .. } = msg {
                if kind == blob::KIND_CHAT {
                    out.push(String::from_utf8_lossy(&data).into_owned());
                }
            }
        }
        out
    }

    fn replies(actions: &[HostAction]) -> Vec<String> {
        actions
            .iter()
            .filter_map(|a| match a {
                HostAction::ConsoleReply(t) => Some(format!("R:{t}")),
                HostAction::ConsoleWarn(t) => Some(format!("W:{t}")),
                _ => None,
            })
            .collect()
    }

    fn notes(actions: &[HostAction]) -> Vec<(String, String, Tone)> {
        actions
            .iter()
            .filter_map(|a| match a {
                HostAction::ChatNote { tag, text, tone } => Some((tag.clone(), text.clone(), *tone)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn settings_toggle_validate_and_log_like_legacy_console() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        let mut env = MockEnv::new();

        let a = host.run_console_line("debug", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:debug = 1  (the F11 panel, the marks over remote players and the test commands)"]);
        assert!(host.settings.debug && host.debug_panel);
        assert!(a.iter().any(|x| matches!(x, HostAction::Log(t) if t == "console: debug=1 (until the game closes; vimp.ini keeps it)")));

        let a = host.run_console_line("debug 0", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:debug = 0"]);
        assert!(!host.settings.debug);

        let a = host.run_console_line("fps on", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:fps = 1"]);
        assert!(host.settings.fps);

        let a = host.run_console_line("prompt_debug maybe", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:prompt_debug: 0 or 1"]);

        let a = host.run_console_line("tag_range", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:tag_range = 150  (no name tag past this many metres)"]);

        let a = host.run_console_line("tag_range 9", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:tag_range: a number from 10 to 2000"]);

        let a = host.run_console_line("/tag_range 420.5", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:tag_range = 420.5"]);
        assert_eq!(host.settings.tag_range, 420.5);

        let a = host.run_console_line("ui_scale 0.4", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:ui_scale: a number from 0.5 to 3"]);

        let a = host.run_console_line("ui_scale 2", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:ui_scale = 2"]);
        assert_eq!(host.settings.ui_scale, 2.0);

        let a = host.run_console_line("ui_scale", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:ui_scale = 2  (everything of VI:MP bigger or smaller)"]);
        assert_eq!(host.settings.value_text("fps").as_deref(), Some("1"));
        assert_eq!(host.settings.value_text("missing"), None);
    }

    #[test]
    fn console_help_settings_cmdlist_and_names_match_legacy_text() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        rt.set_server_chat_json(r#"{"vimpChat":{"commands":["passive","Car"]}}"#);
        let mut env = MockEnv::new();
        env.resource_cmds.borrow_mut().extend(["Door", "engine"].map(String::from));

        let a = host.run_console_line("help", 0, &mut rt, &mut env);
        assert_eq!(
            replies(&a),
            vec![
                "R:Console: help clear voicemute voiceunmute filter resmon profiler nui_devtools nui_gpu_diagnostics settings cmdlist say quit".to_string(),
                "R:Settings (the name alone says or turns it over; with a value sets it, until the game closes): debug prompt_debug fps tag_range ui_scale".to_string(),
                "R:Tests (with debug on): ents mark clearworld tasks scripts controls  [debug is off: debug 1]".to_string(),
                "R:cmdlist: every command, the chat's, the resources' and the server's too. help <command>: how to use it.".to_string(),
                "R:Tab completes, Up/Down: lines typed before, PgUp/PgDn scroll, Ctrl+L empties, F8 or Esc closes.".to_string(),
                "R:Ctrl+F filters the lines, Ctrl+E keeps the errors, Ctrl+Up/Down picks a line, Enter opens its object, Ctrl+C copies it.".to_string(),
            ]
        );

        let a = host.run_console_line("help tag_range", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:tag_range [value] · no name tag past this many metres (now 150)"]);
        let a = host.run_console_line("help debug", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:debug [0 | 1] · the F11 panel, the marks over remote players and the test commands (now 0)"]);
        let a = host.run_console_line("help mark", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:mark <text> · a line in vimp.log with the time and where you are (with debug on)"]);
        let a = host.run_console_line("help players", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:players · who is in the server, with ids and distances"]);
        let a = host.run_console_line("help nope", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:no command nope here: help lists them"]);

        let a = host.run_console_line("settings", 0, &mut rt, &mut env);
        assert_eq!(replies(&a).len(), 5);
        assert_eq!(replies(&a)[2], "R:fps = 0  (a frames-a-second counter)");

        let a = host.run_console_line("cmdlist", 0, &mut rt, &mut env);
        assert_eq!(
            replies(&a),
            vec![
                "R:Console: help clear voicemute voiceunmute filter resmon profiler nui_devtools nui_gpu_diagnostics settings cmdlist say quit ents mark clearworld tasks scripts controls debug prompt_debug fps tag_range ui_scale".to_string(),
                "R:Chat's (here without the /): help clear me players id pos time kill ping fps".to_string(),
                "R:Client resources': Door engine".to_string(),
                "R:Server's: passive car".to_string(),
            ]
        );

        let names = host.all_names(&rt, &env);
        assert!(names.contains(&"door".to_string()));
        assert!(names.contains(&"engine".to_string()));
        assert!(!names.contains(&"ents".to_string()));
        assert!(names.contains(&"car".to_string()));

        host.settings.debug = true;
        let names = host.all_names(&rt, &env);
        assert!(names.contains(&"ents".to_string()));
        let a = host.run_console_line("help", 0, &mut rt, &mut env);
        assert!(replies(&a)[2].starts_with("R:Tests (with debug on): ents mark clearworld tasks scripts controls"));
        assert!(!replies(&a)[2].contains("debug is off"));

        rt.set_server_chat_json(r#"{"vimpChat":{"commands":[]}}"#);
        let a = host.run_console_line("cmdlist", 0, &mut rt, &mut env);
        assert_eq!(replies(&a)[3], "R:Server's: none");

        rt.set_server_chat_json(r#"{"server":"old"}"#);
        let a = host.run_console_line("cmdlist", 0, &mut rt, &mut env);
        assert_eq!(replies(&a)[3], "R:Server's: it does not list them (an older one)");
    }

    #[test]
    fn test_commands_need_debug_and_delegate_with_slash() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        let mut env = MockEnv::new();

        let a = host.run_console_line("mark hello", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:mark: a test command: debug 1 first"]);
        assert!(env.test_line.borrow().is_none());

        host.run_console_line("debug 1", 0, &mut rt, &mut env);
        let a = host.run_console_line("/mark hello world", 0, &mut rt, &mut env);
        assert!(a.is_empty());
        assert_eq!(env.test_line.borrow().as_deref(), Some("/mark hello world"));
    }

    #[test]
    fn console_builtins_route_and_delegate() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        rt.set_server_chat_json(r#"{"vimpChat":{"commands":["passive"]}}"#);
        let mut env = MockEnv::new();

        let a = host.run_console_line("filter warnings shop", 0, &mut rt, &mut env);
        assert_eq!(a, vec![HostAction::ConsoleFilter("warnings shop".into())]);
        let a = host.run_console_line("clear", 0, &mut rt, &mut env);
        assert_eq!(a, vec![HostAction::ConsoleClear]);

        let a = host.run_console_line("resmon", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:resmon: on (resmon again: off)"]);
        assert!(rt.resmon().on);
        let a = host.run_console_line("resmon 0", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:resmon: off"]);
        assert!(!rt.resmon().on);

        let a = host.run_console_line("profiler nui 2", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:profiler: profiler nui 2"]);
        let a = host.run_console_line("nui_gpu_diagnostics ARM", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:gpu: arm"]);
        let a = host.run_console_line("nui_gpu_diagnostics a b", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:gpu: "]);
        let a = host.run_console_line("nui_gpu_diagnostics", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:gpu: status"]);

        let a = host.run_console_line("nui_devtools", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:no NUI window running yet (join a server with a resource page first)"]);
        env.devtools.set(true);
        let a = host.run_console_line("nui_devtools", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:opening NUI DevTools window..."]);

        let a = host.run_console_line("voicemute", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:usage: voicemute <server player ID>"]);
        let a = host.run_console_line("voicemute 5", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:choose another player's ID"]);
        let a = host.run_console_line("voicemute 99999", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:choose another player's ID"]);
        let a = host.run_console_line("voicemute 9", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:not in this server's player list; use players to check the ID"]);
        let mut roster_body = Vec::new();
        roster_body.extend_from_slice(&1u16.to_le_bytes());
        roster_body.extend_from_slice(&9u16.to_le_bytes());
        roster_body.extend_from_slice(&3u16.to_le_bytes());
        roster_body.extend_from_slice(b"Ben");
        let frame = Msg::Rel { seq: 1, item: Item::Blob { kind: roster::KIND_PLAYERS, more: false, data: roster_body } }.encode();
        assert!(rt.on_datagram(&frame, 10));
        let a = host.run_console_line("voicemute 9", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:voicemute 9: applied only for you"]);
        assert_eq!(*env.muted.borrow(), vec![(9, "Ben".to_string())]);
        let a = host.run_console_line("voiceunmute 9", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:voiceunmute 9: applied only for you"]);
        assert_eq!(*env.unmuted.borrow(), vec![9]);

        let a = host.run_console_line("say", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:say <text>"]);
        let a = host.run_console_line("/say hello there", 0, &mut rt, &mut env);
        assert!(a.iter().any(|x| matches!(x, HostAction::Log(t) if t == "console: sent to the server: hello there")));
        assert_eq!(chat_sent(&mut rt, 20), vec!["hello there"]);

        let a = host.run_console_line("unknown", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:no command unknown here or on this server: help lists them"]);
        let a = host.run_console_line("passive", 0, &mut rt, &mut env);
        assert!(a.iter().any(|x| matches!(x, HostAction::Log(t) if t == "console: sent to the server: /passive")));
        assert_eq!(chat_sent(&mut rt, 30), vec!["/passive"]);

        let a = host.run_console_line("quit", 0, &mut rt, &mut env);
        assert_eq!(a, vec![HostAction::Log("console: quit".into()), HostAction::Quit]);

        let mut old = ClientRuntime::new(RuntimeConfig::new("Ana"));
        let a = host.run_console_line("say hi", 0, &mut old, &mut env);
        assert_eq!(replies(&a), vec!["W:not in a server"]);
    }

    #[test]
    fn console_resource_and_local_chat_dispatch_order() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        rt.set_server_chat_json(r#"{"vimpChat":{"commands":["passive"]}}"#);
        let mut env = MockEnv::new();
        env.resource_cmds.borrow_mut().push("door".into());

        let a = host.run_console_line("door open", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["W:no command door here or on this server: help lists them"]);
        assert_eq!(env.resource_line.borrow().as_deref(), Some("door open"));

        let a = host.run_console_line("players", 0, &mut rt, &mut env);
        let n = notes(&a);
        assert_eq!(n[0], ("players".into(), "1 player in the server (in range: this server does not send its list)".into(), Tone::Aqua));

        let mut old = ClientRuntime::new(RuntimeConfig::new("Ana"));
        let a = host.run_console_line("mystery", 0, &mut old, &mut env);
        assert_eq!(replies(&a), vec!["W:not in a server"]);
        assert_eq!(env.resource_line.borrow().as_deref(), Some("mystery"));
    }

    #[test]
    fn chat_help_players_id_pos_time_kill_ping_fps_and_notes() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        let mut env = MockEnv::new();

        let a = host.run_chat_line("/me", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("me".into(), "/me <what you do>: * Ana waves".into(), Tone::Warn)]);
        let a = host.run_chat_line("/ents", 0, &mut rt, &mut env);
        assert_eq!(
            notes(&a),
            vec![("chat".into(), "/ents is in the F8 console now (with debug on: debug 1 there)".into(), Tone::Warn)]
        );
        rt.set_server_chat_json(r#"{"vimpChat":{"commands":["passive"]}}"#);
        let a = host.run_chat_line("/nope", 0, &mut rt, &mut env);
        assert_eq!(
            notes(&a),
            vec![("chat".into(), "no command /nope here or on this server: /help lists them".into(), Tone::Warn)]
        );
        rt.set_server_chat_json(r#"{"server":"old"}"#);

        let a = host.run_chat_line("/help", 0, &mut rt, &mut env);
        let n = notes(&a);
        assert_eq!(n[0].0, "help");
        assert!(n[0].1.starts_with("Yours: /help  /clear  /me  /players"));
        assert_eq!(n[1], ("help".into(), "This server does not list its commands (an older one): /passive /pvp /team if it has them.".into(), Tone::Sunset));
        assert_eq!(n[2], ("help".into(), "F8: the console (debug, resmon, the test commands: /ents  /mark  /clearworld  /tasks  /scripts  /controls)".into(), Tone::Mist));
        assert!(n[3].1.starts_with("/help <command>: how to use it."));
        assert!(a.contains(&HostAction::RefreshServerInfo));
        assert!(a.iter().any(|x| matches!(x, HostAction::Log(t) if t.starts_with("chat: [help] "))));

        let a = host.run_chat_line("/help me", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("help".into(), "/me <action> · says what you do: * Name waves".into(), Tone::Aqua)]);
        let a = host.run_chat_line("/help ghost", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("help".into(), "no command /ghost here: /help lists them".into(), Tone::Warn)]);

        rt.set_server_chat_json(r#"{"vimpChat":{"commands":["passive","Kick"]}}"#);
        let a = host.run_chat_line("/help", 0, &mut rt, &mut env);
        let n = notes(&a);
        assert_eq!(n[1], ("help".into(), "Server: /passive  /kick".into(), Tone::Sunset));
        let a = host.run_chat_line("/help passive", 0, &mut rt, &mut env);
        assert_eq!(
            notes(&a),
            vec![("help".into(), "/passive [status] · passive mode: nobody can hurt you, you hurt nobody (the server's)".into(), Tone::Aqua)]
        );
        assert!(chat_sent(&mut rt, 10).is_empty());

        let mut env = MockEnv::new();
        env.player.replace(Some(PlayerState { pos: [1.0, 2.0, 3.0], heading_rad: 0.0, alive: true }));
        let a = host.run_chat_line("/id", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("id".into(), "you are #5 Ana on Vice Beach".into(), Tone::Aqua)]);
        env.server = "Los Santos".into();
        env.clipboard.borrow_mut().clear();
        let a = host.run_chat_line("/pos", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("pos".into(), "1.0 2.0 3.0 · heading 0 (copied)".into(), Tone::Aqua)]);
        assert_eq!(env.clipboard.borrow().as_str(), "1.0 2.0 3.0");
        env.player.replace(Some(PlayerState { pos: [0.0; 3], heading_rad: -1.0, alive: true }));
        let a = host.run_chat_line("/pos", 0, &mut rt, &mut env);
        let s = &notes(&a)[0].1;
        assert!(s.contains("· heading 303 (copied)"), "{s}");
        env.player.replace(None);
        let a = host.run_chat_line("/pos", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("pos".into(), "no character of yours yet".into(), Tone::Warn)]);

        env.player.replace(Some(PlayerState { pos: [0.0; 3], heading_rad: 0.0, alive: true }));
        let a = host.run_chat_line("/time", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("time".into(), "12:30 in your game (/time 14:30, day or night sets it, only for you)".into(), Tone::Aqua)]);
        let a = host.run_chat_line("/time 14:30", 1000, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("time".into(), "12:30 -> 14:30, only in your game".into(), Tone::Aqua)]);
        assert_eq!(env.asked_clock.get(), Some((14, 30)));
        let early = host.step(1499, &env);
        assert!(early.is_empty());
        let a = host.step(1500, &env);
        assert!(a.iter().any(|x| matches!(x, HostAction::Log(t) if t == "time: asked 14:30, the clock says 14:30")));
        assert!(notes(&a).is_empty());
        let a = host.run_chat_line("/time night", 2000, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("time".into(), "14:30 -> 00:00, only in your game".into(), Tone::Aqua)]);
        env.clock.set((12, 0));
        let a = host.step(2500, &env);
        assert_eq!(notes(&a), vec![("time".into(), "the game kept its own clock (12:00)".into(), Tone::Warn)]);
        let a = host.run_chat_line("/time nope", 3000, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("time".into(), "/time <hh[:mm]> or day, night, dawn, dusk".into(), Tone::Warn)]);

        env.player.replace(Some(PlayerState { pos: [0.0; 3], heading_rad: 0.0, alive: true }));
        let a = host.run_chat_line("/kill", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("kill".into(), "down".into(), Tone::Danger)]);
        assert_eq!(env.killed.get(), 1);
        let a = host.run_chat_line("/kill", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("kill".into(), "nothing to do".into(), Tone::Warn)]);

        let a = host.run_chat_line("/ping", 0, &mut rt, &mut env);
        let n = notes(&a);
        assert!(n[0].1.starts_with("0 ms to Los Santos"), "{:?}", n);
        assert!(n[0].1.ends_with(" (not measured yet)"));
        assert_eq!(n[0].2, Tone::Ok);

        env.fps.set(120);
        let a = host.run_chat_line("/fps", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("fps".into(), "120 frames a second (8.3 ms each) · counter on, top centre (/fps again: off)".into(), Tone::Aqua)]);
        assert!(host.settings.fps);
        let a = host.run_chat_line("/fps", 0, &mut rt, &mut env);
        assert_eq!(notes(&a), vec![("fps".into(), "120 frames a second (8.3 ms each) · counter off".into(), Tone::Aqua)]);

        let a = host.run_chat_line("/clear", 0, &mut rt, &mut env);
        assert_eq!(a, vec![HostAction::ChatClear]);

        let a = host.run_chat_line("hola", 0, &mut rt, &mut env);
        assert!(a.iter().any(|x| matches!(x, HostAction::Log(t) if t == "chat: sent 4 bytes")));
        assert!(notes(&a).is_empty());
        assert_eq!(chat_sent(&mut rt, 20), vec!["hola"]);
    }

    #[test]
    fn players_list_chunks_team_and_distances() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        let list: Vec<(u16, String)> = (1..=30u16).map(|id| (id, format!("P{id:02}"))).collect();
        let body = blob::players(list.iter().map(|(id, name)| (*id, name.as_str())));
        for (i, item) in blob::split(roster::KIND_PLAYERS, &body).into_iter().enumerate() {
            let frame = Msg::Rel { seq: i as u32 + 1, item }.encode();
            assert!(rt.on_datagram(&frame, 1));
        }
        assert!(rt.roster_on());
        let _ = rt.take_events();
        let mut env = MockEnv::new();
        env.player.replace(Some(PlayerState { pos: [0.0; 3], heading_rad: 0.0, alive: true }));
        env.range.borrow_mut().push(RangePlayer { id: 1, name: "P01".into(), pos: Some([30.0, 40.0, 0.0]) });
        env.range.borrow_mut().push(RangePlayer { id: 2, name: String::new(), pos: Some([2000.0, 0.0, 0.0]) });
        let a = host.run_chat_line("/players", 0, &mut rt, &mut env);
        let n = notes(&a);
        assert_eq!(n[0], ("players".into(), "30 players in the server".into(), Tone::Aqua));
        assert_eq!(n.len(), 1 + 5);
        assert_eq!(n[1].1, "#1 P01 50 m · #2 P02 2.0 km · #3 P03 (far) · #4 P04 (far) · #5 Ana (you) · #6 P06 (far)");
        assert_eq!(n[1].2, Tone::Mist);
        assert_eq!(n[5].1, "#25 P25 (far) · #26 P26 (far) · #27 P27 (far) · #28 P28 (far) · #29 P29 (far) · #30 P30 (far)");
        let a = host.run_chat_line("/me waves", 0, &mut rt, &mut env);
        assert!(a.iter().any(|x| matches!(x, HostAction::Log(t) if t == "chat: sent 9 bytes")));
        assert!(notes(&a).is_empty());
        assert_eq!(chat_sent(&mut rt, 20), vec!["/me waves"]);
    }

    #[test]
    fn players_list_uses_runtime_world_poses_and_env_overrides() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        let rel = Msg::Rel {
            seq: 1,
            item: Item::Entity { net: 9, owner: 9, kind: vimp_ui::PLAYER_KIND, local: 0 },
        }
        .encode();
        assert!(rt.on_datagram(&rel, 6));
        let legacy_pose = vimp_proto::Pose {
            pos: [30.0, 40.0, 0.0],
            heading: 0.0,
            vel: [0.0; 3],
            flags: 0,
            rot: [0.0, 0.0],
            spin: None,
        };
        let snapshot = Msg::snapshot_with_ack(1, &[vimp_proto::Moved { net: 9, t: 5000, pose: legacy_pose }], None);
        assert!(rt.on_datagram(&snapshot, 7));
        let identity = Msg::Rel {
            seq: 2,
            item: Item::Node {
                net: 9,
                node: vimp_proto::NODE_IDENTITY,
                version: 1,
                data: b"Ben".to_vec(),
            },
        }
        .encode();
        assert!(rt.on_datagram(&identity, 7));
        let body = blob::players([(9u16, "Ben")]);
        for (i, item) in blob::split(roster::KIND_PLAYERS, &body).into_iter().enumerate() {
            let frame = Msg::Rel { seq: 3 + i as u32, item }.encode();
            assert!(rt.on_datagram(&frame, 8));
        }
        let _ = rt.take_events();
        let mut env = MockEnv::new();
        env.player.replace(Some(PlayerState { pos: [0.0; 3], heading_rad: 0.0, alive: true }));

        let a = host.run_chat_line("/players", 0, &mut rt, &mut env);
        let n = notes(&a);
        assert_eq!(n[0], ("players".into(), "2 players in the server".into(), Tone::Aqua));
        assert_eq!(n[1].1, "#5 Ana (you) \u{00b7} #9 Ben 50 m");

        env.range.borrow_mut().push(RangePlayer { id: 9, name: String::new(), pos: None });
        let a = host.run_chat_line("/players", 0, &mut rt, &mut env);
        assert_eq!(notes(&a)[1].1, "#5 Ana (you) \u{00b7} #9 Ben 50 m");

        env.range.borrow_mut().clear();
        env.range.borrow_mut().push(RangePlayer { id: 9, name: String::new(), pos: Some([60.0, 80.0, 0.0]) });
        let a = host.run_chat_line("/players", 0, &mut rt, &mut env);
        assert_eq!(notes(&a)[1].1, "#5 Ana (you) \u{00b7} #9 Ben 100 m");
    }

    #[test]
    fn chat_fallback_sends_event_blob_and_unknown_server_flags() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        rt.set_server_chat_json(r#"{"vimpChat":{"commandFallback":true,"commands":["passive"]}}"#);
        let mut env = MockEnv::new();
        let a = host.run_chat_line("/mystery arg", 0, &mut rt, &mut env);
        assert!(a.is_empty());
        let mut found = false;
        for datagram in rt.tick(10, None) {
            let Some(msg) = Msg::decode(&datagram) else { continue };
            if let Msg::Rel { item: Item::Blob { kind, data, .. }, .. } = msg {
                if kind == blob::KIND_EVENT {
                    assert_eq!(data, chatcmd::fallback_request("/mystery arg"));
                    found = true;
                }
            }
        }
        assert!(found);
    }

    #[test]
    fn nui_devtools_asks_server_when_convar_turns_it_off() {
        let mut host = Host::new();
        let mut rt = legacy_runtime(5);
        let mut env = MockEnv::new();
        rt.set_server_chat_json(r#"{}"#);
        let convar_body = blob::convar("vimp_nui_devtools", "off");
        let frame = Msg::Rel { seq: 1, item: Item::Blob { kind: blob::KIND_CONVAR, more: false, data: convar_body } }.encode();
        assert!(rt.on_datagram(&frame, 1));
        let a = host.run_console_line("nui_devtools", 0, &mut rt, &mut env);
        assert_eq!(replies(&a), vec!["R:nui_devtools: asking this server (vimp.nui_devtools)..."]);
        let out = rt.tick(2, None);
        let asked = out.iter().filter_map(|d| Msg::decode(d)).any(|m| {
            matches!(m, Msg::Rel { item: Item::Blob { kind, .. }, .. } if kind == blob::KIND_DEVTOOLS_ASK)
        });
        assert!(asked);

        let mut no_server = ClientRuntime::new(RuntimeConfig::new("Ana"));
        env.devtools.set(false);
        let a = host.run_console_line("nui_devtools", 0, &mut no_server, &mut env);
        assert_eq!(replies(&a), vec!["W:no NUI window running yet (join a server with a resource page first)"]);
    }
}
