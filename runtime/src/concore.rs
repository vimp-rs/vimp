use crate::logtree::{preview, read_tree, sized, Node};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn lower(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_uppercase() { ((c as u8) + 32) as char } else { c })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info,
    Warn,
    Err,
    Typed,
    Reply,
}

pub fn level_of(s: &str) -> Level {
    let l = lower(s);
    for w in ["error", "failed", "crash", "exception", "uncaught", "unhandled"] {
        if l.contains(w) {
            return Level::Err;
        }
    }
    for w in ["warn", "cannot", "could not", "refused", "denied", "not found"] {
        if l.contains(w) {
            return Level::Warn;
        }
    }
    Level::Info
}

pub fn said_level(s: &str) -> Level {
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut colour = 0u8;
    while i < b.len() {
        if b[i] == b'^' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
            if colour == 0 {
                colour = b[i + 1];
            }
            i += 2;
        } else if b[i] == b' ' || b[i] == b'[' || b[i] == b'(' {
            i += 1;
        } else {
            break;
        }
    }
    let end = (i + 16).min(b.len());
    let start = lower(&s[i..end]);
    let with = |w: &str| -> bool {
        let sb = start.as_bytes();
        let wb = w.as_bytes();
        sb.len() >= wb.len()
            && &sb[..wb.len()] == wb
            && (sb.len() == wb.len() || !sb[wb.len()].is_ascii_alphabetic())
    };
    for w in ["error", "fatal", "exception", "script error"] {
        if with(w) {
            return Level::Err;
        }
    }
    if with("warn") || with("warning") {
        return Level::Warn;
    }
    match colour {
        b'1' => Level::Err,
        b'3' => Level::Warn,
        _ => Level::Info,
    }
}

pub fn without_colours(s: &str) -> String {
    if !s.contains('^') {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'^' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
            i += 2;
        } else {
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub seq: u64,
    pub text: String,
    pub level: Level,
    pub own: bool,
    pub at: i64,
}

#[derive(Default)]
struct LogInner {
    lines: VecDeque<Line>,
    bytes: usize,
    next: u64,
}

pub struct Log {
    max: usize,
    inner: Mutex<LogInner>,
}

impl Log {
    pub const K_MAX_BYTES: usize = 4 * 1024 * 1024;

    pub fn new(max: usize) -> Self {
        Log {
            max,
            inner: Mutex::new(LogInner {
                lines: VecDeque::new(),
                bytes: 0,
                next: 1,
            }),
        }
    }

    fn now() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    pub fn push(&self, text: &str, level: Level, own: bool) {
        let at = Self::now();
        let mut inner = self.inner.lock().unwrap();
        let seq = inner.next;
        inner.next += 1;
        inner.lines.push_back(Line {
            seq,
            text: text.to_string(),
            level,
            own,
            at,
        });
        inner.bytes += text.len();
        while inner.lines.len() > self.max
            || (inner.bytes > Self::K_MAX_BYTES && inner.lines.len() > 1)
        {
            if let Some(front) = inner.lines.pop_front() {
                inner.bytes -= front.text.len();
            }
        }
    }

    pub fn push_plain(&self, text: &str) {
        self.push(text, level_of(text), false);
    }

    pub fn since(&self, seq: u64) -> Vec<Line> {
        let inner = self.inner.lock().unwrap();
        inner.lines.iter().filter(|l| l.seq > seq).cloned().collect()
    }

    pub fn first(&self) -> u64 {
        let inner = self.inner.lock().unwrap();
        if inner.lines.is_empty() {
            inner.next
        } else {
            inner.lines.front().unwrap().seq
        }
    }

    pub fn size(&self) -> usize {
        self.inner.lock().unwrap().lines.len()
    }

    pub fn last(&self) -> u64 {
        let inner = self.inner.lock().unwrap();
        inner.next - 1
    }

    pub fn clear(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.lines.clear();
        inner.bytes = 0;
    }
}

impl Default for Log {
    fn default() -> Self {
        Log::new(2000)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub text: String,
    pub level: Level,
}

impl Default for Level {
    fn default() -> Self {
        Level::Info
    }
}

impl Filter {
    pub fn on(&self) -> bool {
        self.level != Level::Info || self.text.bytes().any(|b| b != b' ')
    }
}

pub fn filter_of(typed: &str) -> Filter {
    let mut f = Filter::default();
    let w = words(&lower(typed));
    let mut from = 0usize;
    if !w.is_empty() && (w[0] == "errors" || w[0] == "warnings") {
        f.level = if w[0] == "errors" {
            Level::Err
        } else {
            Level::Warn
        };
        from = 1;
    }
    for word in &w[from..] {
        if !f.text.is_empty() {
            f.text.push(' ');
        }
        f.text.push_str(word);
    }
    f
}

pub fn char_at(s: &str, i: usize) -> (u32, usize) {
    let b = s.as_bytes();
    let c = b[i];
    let n: usize = if c >= 0xF0 {
        4
    } else if c >= 0xE0 {
        3
    } else if c >= 0xC0 {
        2
    } else {
        1
    };
    let mut code: u32 = if n == 1 {
        c as u32
    } else {
        (c as u32) & (0xFFu32 >> (n + 1))
    };
    let mut k = 1usize;
    while k < n && i + k < b.len() && (b[i + k] & 0xC0) == 0x80 {
        code = (code << 6) | ((b[i + k] & 0x3F) as u32);
        k += 1;
    }
    (code, k)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextRow {
    pub text: String,
    pub more: bool,
    pub node: i32,
    pub depth: u32,
    pub label: usize,
}

pub fn wrap(
    s: &str,
    first: f32,
    rest: f32,
    advance: &mut dyn FnMut(u32) -> f32,
) -> Vec<TextRow> {
    let mut out: Vec<TextRow> = Vec::new();
    let mut from = 0usize;
    let mut space: Option<usize> = None;
    let mut i = 0usize;
    let mut at = 0f32;
    let mut at_space = 0f32;
    let mut more = false;
    let size = s.len();
    while i < size {
        let (c, n) = char_at(s, i);
        if c == '\n' as u32 {
            out.push(TextRow {
                text: s[from..i].to_string(),
                more,
                node: -1,
                depth: 0,
                label: 0,
            });
            more = true;
            from = i + n;
            i = from;
            at = 0.0;
            space = None;
            continue;
        }
        let w = advance(c);
        let limit = if out.is_empty() { first } else { rest };
        if at + w > limit && i > from {
            let here = c == ' ' as u32;
            let word = !here && space.map(|sp| sp > from).unwrap_or(false);
            let to = if word { space.unwrap() } else { i };
            out.push(TextRow {
                text: s[from..to].to_string(),
                more,
                node: -1,
                depth: 0,
                label: 0,
            });
            from = if word {
                space.unwrap() + 1
            } else if here {
                i + n
            } else {
                i
            };
            at = if word { at - at_space } else { 0.0 };
            space = None;
            if here {
                i += n;
            }
            continue;
        }
        if c == ' ' as u32 {
            space = Some(i);
            at_space = at + w;
        }
        at += w;
        i += n;
    }
    if from < size || out.is_empty() {
        out.push(TextRow {
            text: s[from..].to_string(),
            more,
            node: -1,
            depth: 0,
            label: 0,
        });
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fold {
    Flat,
    Closed,
    Open,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub line: Line,
    pub low: String,
    pub stamp: String,
    pub rows: Vec<TextRow>,
    pub tree: Vec<Node>,
    pub fits: bool,
    pub read: bool,
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub seq: u64,
    pub row: usize,
    pub text: String,
    pub node: i32,
    pub depth: u32,
    pub label: usize,
}

fn stamp_of(at: i64) -> String {
    let s = at.rem_euclid(86400);
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

fn laid_entry(
    e: &mut Entry,
    first: f32,
    rest: f32,
    indent: f32,
    advance: &mut dyn FnMut(u32) -> f32,
) {
    if !e.rows.is_empty() {
        return;
    }
    let s = &e.line.text;
    if !e.read {
        e.read = true;
        if !e.line.own {
            e.tree = read_tree(s);
        }
    }
    if e.tree.is_empty() {
        e.rows = wrap(s, first, rest, advance);
        return;
    }
    let mut head = String::new();
    let mut from = 0usize;
    let mut roots = 0usize;
    let mut i = 0usize;
    while i < e.tree.len() {
        let at = e.tree[i].at;
        let end = e.tree[i].end;
        let next = e.tree[i].next as usize;
        head.push_str(&s[from..at]);
        head.push_str(&preview(s, &e.tree, i, 160));
        from = end;
        i = next;
        roots += 1;
    }
    head.push_str(&s[from..]);
    e.rows = wrap(&head, first, rest, advance);
    if !e.open {
        return;
    }
    let base: usize = if roots > 1 { 0 } else { 1 };
    if base == 1 {
        e.tree[0].open = true;
    }
    let mut i = base;
    while i < e.tree.len() {
        let n = e.tree[i].clone();
        let mut label = String::new();
        if n.depth != 0 {
            if n.key == n.key_end {
                label = format!("{}: ", n.index);
            } else {
                label = format!("{}: ", &s[n.key..n.key_end]);
            }
        }
        let depth = n.depth - base as u32;
        let room = (rest / 4.0).max(rest - indent * ((depth + 1) as f32));
        let body = if n.open {
            sized(&n)
        } else {
            preview(s, &e.tree, i, 100)
        };
        let combined = format!("{}{}", label, body);
        let mut rows = wrap(&combined, room, room, advance);
        for (r, row) in rows.iter_mut().enumerate() {
            row.node = i as i32;
            row.depth = depth;
            row.label = if r != 0 {
                0
            } else {
                label.len().min(row.text.len())
            };
            e.rows.push(row.clone());
        }
        i = if n.open { i + 1 } else { n.next as usize };
    }
}

pub struct View {
    entries: VecDeque<Entry>,
    filter: Filter,
    words: Vec<String>,
    advance: Box<dyn FnMut(u32) -> f32>,
    first: f32,
    rest: f32,
    indent: f32,
    seen: u64,
    since: u64,
    picked: u64,
    scroll: i32,
    node: i32,
}

impl Default for View {
    fn default() -> Self {
        View {
            entries: VecDeque::new(),
            filter: Filter::default(),
            words: Vec::new(),
            advance: Box::new(|_| 1.0),
            first: 100.0,
            rest: 100.0,
            indent: 1.0,
            seen: 0,
            since: 0,
            picked: 0,
            scroll: 0,
            node: -1,
        }
    }
}

impl View {
    pub fn new() -> Self {
        View::default()
    }

    fn laid(&mut self, idx: usize) {
        let first = self.first;
        let rest = self.rest;
        let indent = self.indent;
        laid_entry(&mut self.entries[idx], first, rest, indent, &mut *self.advance);
    }

    fn passes_with(filter: &Filter, words: &[String], since: u64, e: &Entry) -> bool {
        if !filter.on() || (e.line.own && e.line.seq > since) {
            return true;
        }
        if filter.level == Level::Err && e.line.level != Level::Err {
            return false;
        }
        if filter.level == Level::Warn
            && e.line.level != Level::Err
            && e.line.level != Level::Warn
        {
            return false;
        }
        for w in words {
            if !e.low.contains(w) {
                return false;
            }
        }
        true
    }

    fn passes(&self, e: &Entry) -> bool {
        Self::passes_with(&self.filter, &self.words, self.since, e)
    }

    pub fn sync(&mut self, log: &Log) {
        let first = log.first();
        while let Some(front) = self.entries.front() {
            if front.line.seq < first {
                self.entries.pop_front();
            } else {
                break;
            }
        }
        for mut l in log.since(self.seen) {
            self.seen = l.seq;
            l.text = without_colours(&l.text);
            l.text = l.text.replace('\t', "    ");
            l.text = l.text.replace('\r', "");
            while l.text.ends_with('\n') {
                l.text.pop();
            }
            let low = lower(&l.text);
            let stamp = stamp_of(l.at);
            let mut e = Entry {
                line: l,
                low,
                stamp,
                rows: Vec::new(),
                tree: Vec::new(),
                fits: true,
                read: false,
                open: false,
            };
            e.fits = self.passes(&e);
            let mut len = 0usize;
            if self.scroll > 0 && e.fits {
                let first_ = self.first;
                let rest_ = self.rest;
                let indent_ = self.indent;
                laid_entry(&mut e, first_, rest_, indent_, &mut *self.advance);
                len = e.rows.len();
            }
            self.entries.push_back(e);
            if len > 0 {
                self.scroll += len as i32;
            }
        }
        if self.picked != 0 && self.find(self.picked).is_none() {
            self.to_none();
        }
    }

    pub fn layout(&mut self, first: f32, rest: f32, indent: f32, advance: impl FnMut(u32) -> f32 + 'static) {
        self.advance = Box::new(advance);
        if first == self.first && rest == self.rest && indent == self.indent {
            return;
        }
        self.first = first;
        self.rest = rest;
        self.indent = indent;
        for e in self.entries.iter_mut() {
            e.rows.clear();
        }
    }

    pub fn filter(&mut self, f: Filter) {
        if f == self.filter {
            return;
        }
        self.filter = f;
        self.words = words(&lower(&self.filter.text));
        self.since = self.seen;
        for e in self.entries.iter_mut() {
            e.fits = Self::passes_with(&self.filter, &self.words, self.since, e);
        }
        self.scroll = 0;
        if let Some(idx) = self.find(self.picked) {
            if !self.entries[idx].fits {
                self.to_none();
            }
        }
    }

    pub fn filter_ref(&self) -> &Filter {
        &self.filter
    }

    pub fn wanted(&self) -> &[String] {
        &self.words
    }

    pub fn found(&self) -> usize {
        self.entries.iter().filter(|e| e.fits).count()
    }

    pub fn scroll_by(&mut self, by: i32) {
        self.scroll = (self.scroll + by).max(0);
    }

    pub fn scrolled(&self) -> i32 {
        self.scroll
    }

    pub fn to_end(&mut self) {
        self.scroll = 0;
        self.to_none();
    }

    pub fn shown(&mut self, n: usize) -> Vec<Shown> {
        loop {
            let mut out: Vec<Shown> = Vec::new();
            let mut below = 0usize;
            let len = self.entries.len();
            for ii in (0..len).rev() {
                if out.len() >= n {
                    break;
                }
                if !self.entries[ii].fits {
                    continue;
                }
                self.laid(ii);
                let rows_len = self.entries[ii].rows.len();
                let seq = self.entries[ii].line.seq;
                let mut r = rows_len;
                while r > 0 && out.len() < n {
                    r -= 1;
                    if below >= self.scroll as usize {
                        let row = &self.entries[ii].rows[r];
                        out.push(Shown {
                            seq,
                            row: r,
                            text: row.text.clone(),
                            node: row.node,
                            depth: row.depth,
                            label: row.label,
                        });
                    }
                    below += 1;
                }
            }
            if out.len() < n && self.scroll > 0 {
                self.scroll = if below > n { (below - n) as i32 } else { 0 };
                continue;
            }
            out.reverse();
            return out;
        }
    }

    pub fn pick(&mut self, older: i32, n: usize) {
        let mut older = older;
        while older > 0 {
            self.step(-1);
            older -= 1;
        }
        while older < 0 {
            self.step(1);
            older += 1;
        }
        self.reveal(n);
    }

    pub fn picked(&self) -> u64 {
        self.picked
    }

    pub fn picked_shown(&self, s: &Shown) -> bool {
        s.seq == self.picked && s.node == self.node
    }

    pub fn picked_text(&self) -> String {
        let Some(idx) = self.find(self.picked) else {
            return String::new();
        };
        let e = &self.entries[idx];
        if self.node < 0 {
            return e.line.text.clone();
        }
        let n = &e.tree[self.node as usize];
        let s = &e.line.text[n.at..n.end];
        let plain = s.len() > 1
            && (s.starts_with('"') || s.starts_with('\''))
            && s.ends_with(s.chars().next().unwrap())
            && !s.contains('\\');
        if plain {
            s[1..s.len() - 1].to_string()
        } else {
            s.to_string()
        }
    }

    pub fn picked_fold(&self) -> Fold {
        let Some(idx) = self.find(self.picked) else {
            return Fold::Flat;
        };
        let e = &self.entries[idx];
        if self.node < 0 {
            Self::fold_of_entry(e)
        } else {
            Self::fold_of_node(&e.tree[self.node as usize])
        }
    }

    pub fn fold_of_entry(e: &Entry) -> Fold {
        if e.tree.is_empty() {
            Fold::Flat
        } else if e.open {
            Fold::Open
        } else {
            Fold::Closed
        }
    }

    pub fn fold_of_node(n: &Node) -> Fold {
        if n.kind == 0 || n.count == 0 {
            Fold::Flat
        } else if n.open {
            Fold::Open
        } else {
            Fold::Closed
        }
    }

    pub fn turn(&mut self, n: usize) {
        let Some(idx) = self.find(self.picked) else {
            return;
        };
        if self.picked_fold() == Fold::Flat {
            return;
        }
        if self.node < 0 {
            self.entries[idx].open = !self.entries[idx].open;
        } else {
            let ni = self.node as usize;
            self.entries[idx].tree[ni].open = !self.entries[idx].tree[ni].open;
        }
        self.entries[idx].rows.clear();
        self.reveal(n);
    }

    fn to_none(&mut self) {
        self.picked = 0;
        self.node = -1;
    }

    fn reveal(&mut self, n: usize) {
        if self.picked == 0 {
            return;
        }
        let room = n as i32;
        let mut below = 0i32;
        let len = self.entries.len();
        for ii in (0..len).rev() {
            if !self.entries[ii].fits {
                continue;
            }
            self.laid(ii);
            let e = &self.entries[ii];
            let rows_len = e.rows.len();
            if e.line.seq != self.picked {
                below += rows_len as i32;
                continue;
            }
            let mut last = rows_len;
            while last > 0 && e.rows[last - 1].node != self.node {
                last -= 1;
            }
            let mut first = last;
            while first > 0 && e.rows[first - 1].node == self.node {
                first -= 1;
            }
            let top = below + (rows_len - first) as i32;
            let low = below + (rows_len - last) as i32;
            if top > self.scroll + room {
                self.scroll = top - room;
            } else if low < self.scroll {
                self.scroll = if top - low > room { top - room } else { low };
            }
            return;
        }
    }

    fn find(&self, seq: u64) -> Option<usize> {
        if seq == 0 || self.entries.is_empty() {
            return None;
        }
        let front = self.entries.front().unwrap().line.seq;
        if seq < front {
            return None;
        }
        let i = (seq - front) as usize;
        if i < self.entries.len() {
            Some(i)
        } else {
            None
        }
    }

    fn step_inside(&mut self, newer: i32) -> bool {
        let Some(idx) = self.find(self.picked) else {
            return false;
        };
        if !self.entries[idx].open {
            return false;
        }
        self.laid(idx);
        let mut older = -1i32;
        let mut after = -2i32;
        for r in &self.entries[idx].rows {
            if r.node < self.node {
                older = r.node;
            } else if r.node > self.node && after == -2 {
                after = r.node;
            }
        }
        if newer < 0 {
            if self.node < 0 {
                return false;
            }
        } else if after == -2 {
            return false;
        }
        self.node = if newer < 0 { older } else { after };
        true
    }

    fn step(&mut self, newer: i32) {
        if self.entries.is_empty() || self.step_inside(newer) {
            return;
        }
        let first = self.entries.front().unwrap().line.seq;
        let len = self.entries.len() as i64;
        let mut i: i64 = if self.picked != 0 {
            (self.picked - first) as i64 + newer as i64
        } else if newer < 0 {
            len - 1
        } else {
            -1
        };
        while i >= 0 && i < len && !self.entries[i as usize].fits {
            i += newer as i64;
        }
        if i >= len || (i < 0 && self.picked == 0) {
            self.to_none();
        } else if i >= 0 {
            let idx = i as usize;
            let seq = self.entries[idx].line.seq;
            self.picked = seq;
            if newer < 0 {
                self.laid(idx);
                self.node = self.entries[idx]
                    .rows
                    .last()
                    .map(|r| r.node)
                    .unwrap_or(-1);
            } else {
                self.node = -1;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Builtin,
    Setting,
    Test,
    Chat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub name: &'static str,
    pub args: &'static str,
    pub what: &'static str,
    pub kind: Kind,
}

pub const SPECS: &[Spec] = &[
    Spec { name: "help", args: "[command]", what: "the commands and how to use them", kind: Kind::Builtin },
    Spec { name: "clear", args: "", what: "empties the console", kind: Kind::Builtin },
    Spec { name: "voicemute", args: "<id>", what: "silence this player only for you until they leave", kind: Kind::Builtin },
    Spec { name: "voiceunmute", args: "<id>", what: "hear this player again (local only)", kind: Kind::Builtin },
    Spec { name: "filter", args: "[errors | warnings] [text]", what: "only the lines with these words; alone: every line (Ctrl+F, Ctrl+E)", kind: Kind::Builtin },
    Spec { name: "resmon", args: "[0 | 1]", what: "what each resource takes: this game's, and the server's for its admins", kind: Kind::Builtin },
    Spec { name: "profiler", args: "record <frames> | nui [seconds] | view | help", what: "records script or in-frame NUI compositor performance", kind: Kind::Builtin },
    Spec { name: "nui_devtools", args: "", what: "opens WebView2 DevTools for active resource pages (NUI)", kind: Kind::Builtin },
    Spec { name: "nui_gpu_diagnostics", args: "arm | status | off", what: "local one-shot device-loss diagnostics for the in-frame NUI compositor", kind: Kind::Builtin },
    Spec { name: "settings", args: "", what: "the settings you can change here and their values", kind: Kind::Builtin },
    Spec { name: "cmdlist", args: "", what: "every command: the console's, the chat's, the resources' and the server's", kind: Kind::Builtin },
    Spec { name: "say", args: "<text>", what: "a chat line, or a server command with /", kind: Kind::Builtin },
    Spec { name: "quit", args: "", what: "closes the game", kind: Kind::Builtin },
    Spec { name: "ents", args: "", what: "the remote players and cars, and marks over them", kind: Kind::Test },
    Spec { name: "mark", args: "<text>", what: "a line in vimp.log with the time and where you are", kind: Kind::Test },
    Spec { name: "clearworld", args: "[peds | cars]", what: "the game's own people and cars within 150 m go", kind: Kind::Test },
    Spec { name: "tasks", args: "", what: "the tasks of your character, in the log", kind: Kind::Test },
    Spec { name: "scripts", args: "[kill <name>]", what: "the game scripts that run", kind: Kind::Test },
    Spec { name: "controls", args: "", what: "15 s of control numbers, in the log", kind: Kind::Test },
];

pub fn specs() -> &'static [Spec] {
    SPECS
}

pub fn find(name: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.name == name)
}

pub fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut w = String::new();
    for c in line.chars() {
        if c == ' ' || c == '\t' {
            if !w.is_empty() {
                out.push(std::mem::take(&mut w));
            }
        } else {
            w.push(c);
        }
    }
    if !w.is_empty() {
        out.push(w);
    }
    out
}

pub fn rest(line: &str) -> String {
    let b = line.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    while i < b.len() && b[i] != b' ' {
        i += 1;
    }
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    line[i..].to_string()
}

pub fn on_off(v: &str) -> i32 {
    let l = lower(v);
    if matches!(l.as_str(), "1" | "on" | "true" | "yes") {
        return 1;
    }
    if matches!(l.as_str(), "0" | "off" | "false" | "no") {
        return 0;
    }
    -1
}

pub fn matches(typed: &str, all: &[&str]) -> Vec<String> {
    let t = lower(typed);
    let mut out: Vec<String> = Vec::new();
    for n in all {
        if n.starts_with(&t) && !out.iter().any(|x| x == n) {
            out.push((*n).to_string());
        }
    }
    out.sort();
    out
}

pub fn shared(names: &[String]) -> String {
    if names.is_empty() {
        return String::new();
    }
    let mut p = names[0].clone();
    for n in names {
        let mut i = 0usize;
        let pb = p.as_bytes();
        let nb = n.as_bytes();
        while i < pb.len() && i < nb.len() && pb[i] == nb[i] {
            i += 1;
        }
        p.truncate(i);
    }
    p
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub name: String,
    pub ms: f32,
    pub peak_ms: f32,
    pub kb: u32,
}

pub fn sort_rows(rows: &mut [Row]) {
    rows.sort_by(|a, b| {
        if a.ms != b.ms {
            b.ms.partial_cmp(&a.ms).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            a.name.cmp(&b.name)
        }
    });
}

pub fn mem_text(kb: u32) -> String {
    if kb < 1024 {
        format!("{} KiB", kb)
    } else {
        format!("{:.1} MiB", kb as f64 / 1024.0)
    }
}

pub fn ms_text(ms: f32) -> String {
    if ms <= 0.0 {
        return "0 ms".to_string();
    }
    if ms < 0.01 {
        return "<0.01 ms".to_string();
    }
    format!("{:.2} ms", ms)
}

pub fn read_resmon(b: &[u8], status: &mut u8, rows: &mut Vec<Row>) -> bool {
    rows.clear();
    if b.len() < 3 {
        return false;
    }
    *status = b[0];
    let count = (b[1] as usize) | ((b[2] as usize) << 8);
    let mut at = 3usize;
    let n = b.len();
    let f32_at = |o: usize| -> f32 {
        f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
    };
    for _ in 0..count {
        if at + 2 > n {
            return false;
        }
        let len = (b[at] as usize) | ((b[at + 1] as usize) << 8);
        if at + 2 + len + 12 > n {
            return false;
        }
        let mut r = Row::default();
        r.name = String::from_utf8_lossy(&b[at + 2..at + 2 + len]).to_string();
        at += 2 + len;
        r.ms = f32_at(at);
        r.peak_ms = f32_at(at + 4);
        r.kb = u32::from_le_bytes([b[at + 8], b[at + 9], b[at + 10], b[at + 11]]);
        at += 12;
        rows.push(r);
    }
    at == n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(v: &mut View, n: usize) -> String {
        let shown = v.shown(n);
        shown
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn levels_filter_words_and_wrap() {
        assert_eq!(level_of("script error: [x] boom"), Level::Err);
        assert_eq!(level_of("download FAILED"), Level::Err);
        assert_eq!(level_of("phone: cannot keep the key"), Level::Warn);
        assert_eq!(level_of("Access denied for command x."), Level::Warn);
        assert_eq!(level_of("scripts: started chat (1 scripts)"), Level::Info);
        let log = Log::new(3);
        assert_eq!(log.last(), 0);
        assert!(log.since(0).is_empty());
        assert_eq!(log.first(), 1);
        for s in ["a", "b", "c", "d"] {
            log.push_plain(s);
        }
        let t = log.since(0);
        assert_eq!(log.size(), 3);
        assert_eq!(t.len(), 3);
        assert_eq!(t.first().unwrap().text, "b");
        assert_eq!(t.last().unwrap().text, "d");
        assert_eq!(log.last(), 4);
        assert_eq!(t.last().unwrap().seq, 4);
        let s = log.since(3);
        assert!(s.len() == 1 && s[0].text == "d");
        assert!(log.since(4).is_empty());
        assert_eq!(log.first(), 2);
        assert!(t.last().unwrap().at > 0 && !t.last().unwrap().own);
        log.clear();
        assert!(log.size() == 0 && log.last() == 4 && log.first() == 5);

        assert_eq!(said_level("error: boom"), Level::Err);
        assert_eq!(said_level("[ERROR] no money"), Level::Err);
        assert_eq!(said_level("Error"), Level::Err);
        assert_eq!(said_level("warning: slow"), Level::Warn);
        assert_eq!(said_level("[Warn] slow"), Level::Warn);
        assert_eq!(said_level("no error here"), Level::Info);
        assert_eq!(said_level("errors: 0"), Level::Info);
        assert_eq!(said_level(""), Level::Info);
        assert_eq!(said_level("^1no money^7"), Level::Err);
        assert_eq!(said_level("^3slow"), Level::Warn);
        assert_eq!(said_level("^2error: x"), Level::Err);
        assert_eq!(said_level("^5hello"), Level::Info);
        assert_eq!(without_colours("^1no^7 money ^x 2^"), "no money ^x 2^");
        assert_eq!(level_of("nui: [hud] unhandled rejection: x"), Level::Err);
        assert_eq!(level_of("nui: [hud] Uncaught x"), Level::Err);

        let mut one = |_: u32| 1.0f32;
        let mut said = |s: &str, first: f32, rest: f32| -> String {
            let mut out = String::new();
            for r in wrap(s, first, rest, &mut one) {
                if !out.is_empty() {
                    out.push('|');
                }
                out.push_str(&r.text);
                if r.more {
                    out.push('+');
                }
            }
            out
        };
        assert_eq!(said("one two three", 20.0, 20.0), "one two three");
        assert_eq!(said("one two three", 8.0, 8.0), "one two|three");
        assert_eq!(said("one two three four", 13.0, 5.0), "one two three|four");
        assert_eq!(said("abcdefghij", 4.0, 3.0), "abcd|efg|hij");
        assert_eq!(said("ab\u{e9}\u{e9}z", 3.0, 3.0), "ab\u{e9}|\u{e9}z");
        assert_eq!(said("boom\n  at a\n  at b", 20.0, 20.0), "boom|  at a+|  at b+");
        assert_eq!(said("a\n\nb", 9.0, 9.0), "a|+|b+");
        assert_eq!(said("", 9.0, 9.0), "");
        let mut all = String::new();
        let long = format!("{}y", "x".repeat(3000));
        for r in wrap(&long, 7.0, 5.0, &mut one) {
            all.push_str(&r.text);
        }
        assert_eq!(all, long);

        let f = filter_of("  ERRORS  Shop pay ");
        assert!(f.level == Level::Err && f.text == "shop pay" && f.on());
        assert_eq!(filter_of("warnings").level, Level::Warn);
        assert_eq!(filter_of("shop errors").level, Level::Info);
        assert_eq!(filter_of("shop errors").text, "shop errors");
        assert!(!filter_of("  ").on());
    }

    #[test]
    fn view_shows_filters_and_picks() {
        let log = Log::new(6);
        let mut v = View::new();
        v.layout(5.0, 5.0, 1.0, |_| 1.0);
        v.sync(&log);
        assert!(texts(&mut v, 3).is_empty());
        for s in ["a", "bb bb bb", "c", "d"] {
            log.push(s, Level::Info, false);
        }
        v.sync(&log);
        assert_eq!(texts(&mut v, 3), "bb|c|d");
        assert_eq!(texts(&mut v, 9), "a|bb bb|bb|c|d");
        v.scroll_by(1);
        assert_eq!(texts(&mut v, 3), "bb bb|bb|c");
        assert_eq!(v.scrolled(), 1);
        log.push("e", Level::Info, false);
        v.sync(&log);
        assert_eq!(texts(&mut v, 3), "bb bb|bb|c");
        assert_eq!(v.scrolled(), 2);
        v.scroll_by(50);
        assert_eq!(texts(&mut v, 3), "a|bb bb|bb");
        assert_eq!(v.scrolled(), 3);
        v.to_end();
        v.pick(1, 2);
        assert_eq!(v.picked_text(), "e");
        assert_eq!(v.scrolled(), 0);
        v.pick(3, 2);
        assert_eq!(v.picked_text(), "bb bb bb");
        assert_eq!(texts(&mut v, 2), "bb bb|bb");
        v.pick(5, 2);
        assert_eq!(v.picked_text(), "a");
        v.pick(-9, 2);
        assert_eq!(v.picked(), 0);
        v.to_end();
        log.push("shop money", Level::Err, false);
        log.push("shop slow", Level::Warn, false);
        v.sync(&log);
        v.filter(filter_of("shop"));
        assert_eq!(texts(&mut v, 9), "shop|money|shop|slow");
        assert_eq!(v.found(), 2);
        v.filter(filter_of("errors shop"));
        assert_eq!(v.found(), 1);
        v.filter(filter_of("warnings"));
        assert_eq!(v.found(), 2);
        log.push("help", Level::Reply, true);
        log.push("plain", Level::Info, false);
        v.sync(&log);
        assert_eq!(v.found(), 3);
        assert_eq!(texts(&mut v, 1), "help");
        v.filter(Filter::default());
        assert_eq!(v.found(), 6);
        log.clear();
        v.sync(&log);
        assert!(v.found() == 0 && texts(&mut v, 3).is_empty());
        log.push("^1x^7\r\n\ty\n", Level::Info, false);
        v.sync(&log);
        let got = texts(&mut v, 9);
        assert!(got == "x|    |y" || got == "x|    y", "{}", got);
    }

    #[test]
    fn view_tree_expand_pick_and_scroll() {
        let log = Log::new(2000);
        let mut v = View::new();
        v.layout(200.0, 200.0, 2.0, |_| 1.0);
        let texts = |v: &mut View, n: usize| -> String {
            v.shown(n)
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join("|")
        };
        log.push("before", Level::Info, false);
        log.push(
            "me {\"job\":{\"name\":\"police\"},\"cash\":5}",
            Level::Info,
            false,
        );
        log.push("after", Level::Info, false);
        v.sync(&log);
        v.pick(1, 9);
        assert_eq!(v.picked_fold(), Fold::Flat);
        v.turn(9);
        v.pick(1, 9);
        assert_eq!(v.picked_fold(), Fold::Closed);
        v.turn(9);
        assert_eq!(v.picked_fold(), Fold::Open);
        assert_eq!(
            texts(&mut v, 9),
            "before|me {\"job\":{\"name\":\"police\"},\"cash\":5}|job: {\"name\":\"police\"}|cash: 5|after"
        );
        v.pick(-1, 9);
        assert_eq!(v.picked_text(), "{\"name\":\"police\"}");
        assert_eq!(v.picked_fold(), Fold::Closed);
        v.turn(9);
        assert_eq!(texts(&mut v, 4), "job: {1}|name: \"police\"|cash: 5|after");
        v.pick(-1, 9);
        assert_eq!(v.picked_text(), "police");
        assert_eq!(v.picked_fold(), Fold::Flat);
        v.pick(-1, 9);
        assert_eq!(v.picked_text(), "5");
        v.pick(-1, 9);
        assert_eq!(v.picked_text(), "after");
        v.pick(1, 9);
        assert_eq!(v.picked_text(), "5");
        v.pick(3, 9);
        assert_eq!(v.picked_text(), "me {\"job\":{\"name\":\"police\"},\"cash\":5}");
        v.turn(2);
        assert!(!texts(&mut v, 9).contains("cash: 5"));
        assert_eq!(v.picked_fold(), Fold::Closed);
        v.to_end();
        let mut many = "{\"k0\":0".to_string();
        for i in 1..50 {
            many.push_str(&format!(",\"k{}\":{}", i, i));
        }
        many.push('}');
        log.push(&many, Level::Info, false);
        v.sync(&log);
        v.pick(1, 5);
        v.turn(5);
        let shown = texts(&mut v, 5);
        assert!(shown.contains("|k3: 3"), "{}", shown);
        assert!(!shown.contains("|k4: 4"), "{}", shown);
        v.pick(-5, 5);
        assert_eq!(v.picked_text(), "4");
        assert_eq!(texts(&mut v, 1), "k4: 4");
        log.clear();
        v.sync(&log);
        assert!(v.picked() == 0 && texts(&mut v, 5).is_empty());

        let big = Log::new(2000);
        for _ in 0..600 {
            big.push(&"x".repeat(16384), Level::Info, false);
        }
        assert!(big.size() <= Log::K_MAX_BYTES / 16384);
        assert!(big.size() > 200);
        assert_eq!(big.last(), 600);
    }

    #[test]
    fn commands_resmon_and_text() {
        let w = words("  set   tag_range  80 ");
        assert!(w.len() == 3 && w[0] == "set" && w[2] == "80");
        assert_eq!(rest("say  hola a  todos"), "hola a  todos");
        assert_eq!(rest("help"), "");
        assert_eq!(rest("  x y"), "y");
        assert_eq!(on_off("1"), 1);
        assert_eq!(on_off("On"), 1);
        assert_eq!(on_off("off"), 0);
        assert_eq!(on_off("NO"), 0);
        assert_eq!(on_off("2"), -1);
        let all = ["debug", "debug", "clear", "clearworld", "cmdlist", "resmon"];
        let m = matches("CL", &all);
        assert!(m.len() == 2 && m[0] == "clear" && m[1] == "clearworld");
        assert_eq!(matches("de", &all).len(), 1);
        assert_eq!(shared(&m), "clear");
        assert_eq!(
            shared(&["cmdlist".to_string(), "clear".to_string()]),
            "c"
        );
        assert!(shared(&[]).is_empty());
        assert!(find("resmon").is_some());
        assert_eq!(find("ents").unwrap().kind, Kind::Test);
        assert!(find("nothing").is_none());

        let mut r = vec![
            Row { name: "b".into(), ms: 0.1, peak_ms: 0.0, kb: 1 },
            Row { name: "a".into(), ms: 0.1, peak_ms: 0.0, kb: 1 },
            Row { name: "c".into(), ms: 2.0, peak_ms: 0.0, kb: 1 },
        ];
        sort_rows(&mut r);
        assert!(r[0].name == "c" && r[1].name == "a" && r[2].name == "b");

        let mut b: Vec<u8> = vec![0, 2, 0, 4, 0, b'c', b'h', b'a', b't'];
        let put = |b: &mut Vec<u8>, v: &[u8]| b.extend_from_slice(v);
        put(&mut b, &0.5f32.to_le_bytes());
        put(&mut b, &0.25f32.to_le_bytes());
        put(&mut b, &312u32.to_le_bytes());
        b.extend_from_slice(&[1, 0, b'x']);
        put(&mut b, &0.0f32.to_le_bytes());
        put(&mut b, &0.0f32.to_le_bytes());
        put(&mut b, &90u32.to_le_bytes());
        let mut st = 9u8;
        let mut rows = Vec::new();
        assert!(read_resmon(&b, &mut st, &mut rows));
        assert!(st == 0 && rows.len() == 2 && rows[0].name == "chat");
        assert!(rows[0].ms == 0.5 && rows[0].peak_ms == 0.25 && rows[0].kb == 312);
        assert!(rows[1].name == "x" && rows[1].kb == 90);
        assert!(!read_resmon(&b[..b.len() - 1], &mut st, &mut rows));
        b.push(0);
        assert!(!read_resmon(&b, &mut st, &mut rows));
        let denied = [1u8, 0, 0];
        assert!(read_resmon(&denied, &mut st, &mut rows) && st == 1 && rows.is_empty());

        assert_eq!(mem_text(312), "312 KiB");
        assert_eq!(mem_text(1536), "1.5 MiB");
        assert_eq!(ms_text(0.0), "0 ms");
        assert_eq!(ms_text(0.004), "<0.01 ms");
        assert_eq!(ms_text(1.234), "1.23 ms");
    }
}
