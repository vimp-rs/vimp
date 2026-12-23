use std::collections::VecDeque;

use vimp_ui::draw::{DrawList, DrawOp, Painter, Viewport};
use vimp_ui::metrics::{plain_measure, Metrics};
use vimp_ui::palette::{Align, Color, Font, TextStyle, Theme};

use crate::line::{next_char, prev_char, LineEdit};
use crate::logtree::{preview, read_tree, sized, Node};

pub const MAX_LINES: usize = 2000;
pub const MAX_LOG_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_HISTORY: usize = 50;
pub const MAX_INPUT_CHARS: usize = 1024;
pub const MAX_LINE_CHARS: usize = 16_384;
pub const PAGE_ROWS: i32 = 10;
pub const FLASH_MS: u64 = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleKind {
    Log,
    Output,
    Input,
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleLine {
    pub kind: ConsoleKind,
    pub text: String,
    pub stamp: Option<String>,
    pub own: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleKey {
    Toggle,
    Escape,
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Tab,
    Char(char),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConsoleEvent {
    Opened,
    Closed,
    Submit(String),
    Copy(String),
    Paste,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConsoleCommand {
    Say(String),
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterLevel {
    #[default]
    All,
    Errors,
    Warnings,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub text: String,
    pub level: FilterLevel,
}

impl Filter {
    pub fn on(&self) -> bool {
        self.level != FilterLevel::All || self.text.bytes().any(|b| b != b' ')
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Flat,
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    pub name: &'static str,
    pub args: &'static str,
    pub what: &'static str,
}

pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "help",
        args: "[command]",
        what: "the commands and how to use them",
    },
    CommandSpec {
        name: "clear",
        args: "",
        what: "empties the console",
    },
    CommandSpec {
        name: "filter",
        args: "[errors | warnings] [text]",
        what: "only the lines with these words; alone, every line (Ctrl+F, Ctrl+E)",
    },
    CommandSpec {
        name: "cmdlist",
        args: "",
        what: "every command the console knows",
    },
    CommandSpec {
        name: "say",
        args: "<text>",
        what: "a chat line, or a server command with /",
    },
    CommandSpec {
        name: "quit",
        args: "",
        what: "closes the game",
    },
];

fn builtin_names() -> Vec<String> {
    let mut names: Vec<String> = COMMANDS.iter().map(|s| s.name.to_string()).collect();
    names.sort();
    names.dedup();
    names
}

pub fn level_of(s: &str) -> ConsoleKind {
    let l = s.to_ascii_lowercase();
    for word in [
        "error",
        "failed",
        "crash",
        "exception",
        "uncaught",
        "unhandled",
    ] {
        if l.contains(word) {
            return ConsoleKind::Error;
        }
    }
    for word in [
        "warn",
        "cannot",
        "could not",
        "refused",
        "denied",
        "not found",
    ] {
        if l.contains(word) {
            return ConsoleKind::Warning;
        }
    }
    ConsoleKind::Log
}

pub fn said_level(s: &str) -> ConsoleKind {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut colour = 0u8;
    while i < bytes.len() {
        if bytes[i] == b'^' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            if colour == 0 {
                colour = bytes[i + 1];
            }
            i += 2;
        } else if matches!(bytes[i], b' ' | b'[' | b'(') {
            i += 1;
        } else {
            break;
        }
    }
    let start: String = s[i..].chars().take(16).collect::<String>().to_ascii_lowercase();
    let with = |word: &str| -> bool {
        start.starts_with(word)
            && (start.len() == word.len()
                || !start[word.len()..].chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
    };
    for word in ["error", "fatal", "exception", "script error"] {
        if with(word) {
            return ConsoleKind::Error;
        }
    }
    if with("warn") || with("warning") {
        return ConsoleKind::Warning;
    }
    match colour {
        b'1' => ConsoleKind::Error,
        b'3' => ConsoleKind::Warning,
        _ => ConsoleKind::Log,
    }
}

pub fn without_colours(s: &str) -> String {
    if !s.contains('^') {
        return s.to_string();
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'^' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            i += 2;
        } else {
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

pub fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    for ch in line.chars() {
        if ch == ' ' || ch == '\t' {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
        } else {
            word.push(ch);
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

pub fn rest(line: &str) -> String {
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

pub fn on_off(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

pub fn filter_of(typed: &str) -> Filter {
    let w = words(&typed.to_ascii_lowercase());
    let mut level = FilterLevel::All;
    let mut from = 0usize;
    if !w.is_empty() && (w[0] == "errors" || w[0] == "warnings") {
        level = if w[0] == "errors" {
            FilterLevel::Errors
        } else {
            FilterLevel::Warnings
        };
        from = 1;
    }
    Filter {
        text: w[from..].join(" "),
        level,
    }
}

pub fn matches(typed: &str, all: &[String]) -> Vec<String> {
    let t = typed.to_ascii_lowercase();
    let mut out: Vec<String> = Vec::new();
    for name in all {
        if name.starts_with(&t) && !out.contains(name) {
            out.push(name.clone());
        }
    }
    out.sort();
    out
}

pub fn shared(names: &[String]) -> String {
    let Some(first) = names.first() else {
        return String::new();
    };
    let mut prefix = first.clone();
    for name in names {
        let mut i = 0usize;
        let a = prefix.as_bytes();
        let b = name.as_bytes();
        while i < a.len() && i < b.len() && a[i] == b[i] {
            i += 1;
        }
        prefix.truncate(i);
    }
    prefix
}

fn split_stamp(s: &str) -> (Option<String>, &str) {
    let b = s.as_bytes();
    if b.len() >= 14
        && b[0] == b'['
        && b[3] == b':'
        && b[6] == b':'
        && b[9] == b'.'
        && b[13] == b']'
        && b[1..3].iter().all(u8::is_ascii_digit)
        && b[4..6].iter().all(u8::is_ascii_digit)
        && b[7..9].iter().all(u8::is_ascii_digit)
        && b[10..13].iter().all(u8::is_ascii_digit)
    {
        let stamp = s[1..9].to_string();
        let rest = if b.len() > 14 && b[14] == b' ' {
            &s[15..]
        } else {
            &s[14..]
        };
        return (Some(stamp), rest);
    }
    (None, s)
}

fn normalize_text(text: &str) -> String {
    let mut out = without_colours(text);
    if out.contains('\t') {
        out = out.replace('\t', "    ");
    }
    out.retain(|c| c != '\r');
    while out.ends_with('\n') {
        out.pop();
    }
    if out.chars().count() > MAX_LINE_CHARS {
        out = out.chars().take(MAX_LINE_CHARS).collect();
    }
    out
}

fn passes(
    filter: &Filter,
    filter_words: &[String],
    filter_since: u64,
    seq: u64,
    line: &ConsoleLine,
    low: &str,
) -> bool {
    if !filter.on() || (line.own && seq >= filter_since) {
        return true;
    }
    match filter.level {
        FilterLevel::Errors => {
            if line.kind != ConsoleKind::Error {
                return false;
            }
        }
        FilterLevel::Warnings => {
            if line.kind != ConsoleKind::Error && line.kind != ConsoleKind::Warning {
                return false;
            }
        }
        FilterLevel::All => {}
    }
    filter_words.iter().all(|w| low.contains(w.as_str()))
}

fn entry_fold(e: &Entry) -> Fold {
    if e.tree.is_empty() {
        Fold::Flat
    } else if e.open {
        Fold::Open
    } else {
        Fold::Closed
    }
}

fn node_fold(n: &Node) -> Fold {
    if n.kind == 0 || n.count == 0 {
        Fold::Flat
    } else if n.open {
        Fold::Open
    } else {
        Fold::Closed
    }
}

#[derive(Clone, Debug)]
struct TextRow {
    text: String,
    more: bool,
    node: i32,
    depth: u32,
    label: usize,
}

impl Default for TextRow {
    fn default() -> Self {
        TextRow {
            text: String::new(),
            more: false,
            node: -1,
            depth: 0,
            label: 0,
        }
    }
}

fn wrap_with(
    s: &str,
    first: f32,
    rest: f32,
    mut advance: impl FnMut(char) -> f32,
) -> Vec<TextRow> {
    let mut out: Vec<TextRow> = Vec::new();
    let mut from = 0usize;
    let mut space: Option<usize> = None;
    let mut i = 0usize;
    let mut at = 0f32;
    let mut at_space = 0f32;
    let mut more = false;
    while i < s.len() {
        let ch = s[i..].chars().next().unwrap();
        let n = ch.len_utf8();
        if ch == '\n' {
            out.push(TextRow {
                text: s[from..i].to_string(),
                more,
                ..TextRow::default()
            });
            more = true;
            from = i + n;
            i = from;
            at = 0.0;
            space = None;
            continue;
        }
        let w = advance(ch);
        if at + w > if out.is_empty() { first } else { rest } && i > from {
            let here = ch == ' ';
            let word = !here && space.is_some_and(|sp| sp > from);
            let cut = if word { space.unwrap() } else { i };
            out.push(TextRow {
                text: s[from..cut].to_string(),
                more,
                ..TextRow::default()
            });
            if word {
                from = space.unwrap() + 1;
                at -= at_space;
            } else if here {
                from = i + n;
                i += n;
                at = 0.0;
            } else {
                from = i;
                at = 0.0;
            }
            space = None;
            continue;
        }
        if ch == ' ' {
            space = Some(i);
            at_space = at + w;
        }
        at += w;
        i += n;
    }
    if from < s.len() || out.is_empty() {
        out.push(TextRow {
            text: s[from..].to_string(),
            more,
            ..TextRow::default()
        });
    }
    out
}

fn wrap_text(s: &str, first: f32, rest: f32, metrics: &dyn Metrics, px: i32) -> Vec<TextRow> {
    let mut buf = [0u8; 4];
    wrap_with(s, first, rest, |ch| metrics.plain_advance(ch.encode_utf8(&mut buf), px))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Lay {
    first: f32,
    rest: f32,
    indent: f32,
    size: f32,
    px: i32,
}

#[derive(Debug)]
struct Entry {
    seq: u64,
    line: ConsoleLine,
    low: String,
    fits: bool,
    fresh: bool,
    read: bool,
    open: bool,
    tree: Vec<Node>,
    rows: Vec<TextRow>,
    rows_laid: bool,
}

impl Entry {
    fn new(seq: u64, line: ConsoleLine) -> Self {
        let low = line.text.to_ascii_lowercase();
        Entry {
            seq,
            line,
            low,
            fits: true,
            fresh: true,
            read: false,
            open: false,
            tree: Vec::new(),
            rows: Vec::new(),
            rows_laid: false,
        }
    }

    fn laid(&mut self, first: f32, rest: f32, indent: f32, metrics: &dyn Metrics, px: i32) -> &[TextRow] {
        if self.rows_laid {
            return &self.rows;
        }
        if !self.read {
            self.read = true;
            if !self.line.own {
                self.tree = read_tree(&self.line.text);
            }
        }
        if self.tree.is_empty() {
            self.rows = wrap_text(&self.line.text, first, rest, metrics, px);
            self.rows_laid = true;
            return &self.rows;
        }
        let s = self.line.text.clone();
        let mut tree = std::mem::take(&mut self.tree);
        let mut head = String::new();
        let mut from = 0usize;
        let mut roots = 0usize;
        let mut i = 0usize;
        while i < tree.len() {
            let n = tree[i];
            head.push_str(&s[from..n.at]);
            head.push_str(&preview(&s, &tree, i, 160));
            from = n.end;
            i = n.next;
            roots += 1;
        }
        head.push_str(&s[from..]);
        let mut rows = wrap_text(&head, first, rest, metrics, px);
        if self.open {
            let base: u32 = if roots > 1 { 0 } else { 1 };
            if base > 0 && !tree.is_empty() {
                tree[0].open = true;
            }
            let mut i = base as usize;
            while i < tree.len() {
                let n = tree[i];
                let label = if n.depth != 0 {
                    let key = if n.key == n.key_end {
                        n.index.to_string()
                    } else {
                        s[n.key..n.key_end].to_string()
                    };
                    format!("{key}: ")
                } else {
                    String::new()
                };
                let depth = n.depth - base;
                let room = (rest / 4.0).max(rest - indent * (depth as f32 + 1.0));
                let content = if n.open {
                    format!("{label}{}", sized(&n))
                } else {
                    format!("{label}{}", preview(&s, &tree, i, 100))
                };
                let mut sub = wrap_text(&content, room, room, metrics, px);
                for (r_idx, row) in sub.iter_mut().enumerate() {
                    row.node = i as i32;
                    row.depth = depth;
                    row.label = if r_idx > 0 {
                        0
                    } else {
                        label.len().min(row.text.len())
                    };
                }
                rows.extend(sub);
                i = if n.open { i + 1 } else { n.next };
            }
        }
        self.tree = tree;
        self.rows = rows;
        self.rows_laid = true;
        &self.rows
    }
}

#[derive(Debug)]
struct DrawnRow {
    text: String,
    label: usize,
    colour: u32,
    picked: bool,
    arrow: Option<bool>,
    stamp: Option<String>,
    kind: ConsoleKind,
    node: bool,
    continuation: bool,
    depth: u32,
}

#[derive(Debug)]
pub struct Console {
    open: bool,
    entries: VecDeque<Entry>,
    next_seq: u64,
    bytes: usize,
    input: LineEdit,
    find: LineEdit,
    finding: bool,
    level: FilterLevel,
    filter: Filter,
    filter_words: Vec<String>,
    filter_since: u64,
    history: Vec<String>,
    history_pos: Option<usize>,
    draft: String,
    scroll: i32,
    scroll_by: i32,
    to_end: bool,
    picked_seq: u64,
    picked_node: i32,
    pick_by: i32,
    turn_ask: bool,
    copy_ask: bool,
    copy_pending: Option<String>,
    flash: String,
    flash_at: Option<u64>,
    tab_next: i32,
    tab_base: String,
    names: Vec<String>,
    lay: Option<Lay>,
}

impl Default for Console {
    fn default() -> Self {
        Console::new()
    }
}

impl Console {
    pub fn new() -> Self {
        Console {
            open: false,
            entries: VecDeque::new(),
            next_seq: 1,
            bytes: 0,
            input: LineEdit::new(),
            find: LineEdit::new(),
            finding: false,
            level: FilterLevel::All,
            filter: Filter::default(),
            filter_words: Vec::new(),
            filter_since: 0,
            history: Vec::new(),
            history_pos: None,
            draft: String::new(),
            scroll: 0,
            scroll_by: 0,
            to_end: false,
            picked_seq: 0,
            picked_node: -1,
            pick_by: 0,
            turn_ask: false,
            copy_ask: false,
            copy_pending: None,
            flash: String::new(),
            flash_at: None,
            tab_next: -1,
            tab_base: String::new(),
            names: builtin_names(),
            lay: None,
        }
    }

    pub fn set_extra_names(&mut self, extra: &[String]) {
        self.names = builtin_names();
        self.names
            .extend(extra.iter().map(|name| name.to_ascii_lowercase()));
        self.names.sort();
        self.names.dedup();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        if !self.open {
            self.open = true;
            self.to_end = true;
            self.tab_next = -1;
            self.finding = false;
        }
    }

    pub fn close(&mut self) {
        if self.open {
            self.open = false;
            self.input.clear();
            self.history_pos = None;
            self.draft.clear();
            self.finding = false;
            self.tab_next = -1;
        }
    }

    pub fn toggle(&mut self) -> bool {
        if self.open {
            self.close();
        } else {
            self.open();
        }
        self.open
    }

    pub fn is_finding(&self) -> bool {
        self.finding
    }

    pub fn lines(&self) -> impl DoubleEndedIterator<Item = &ConsoleLine> + ExactSizeIterator {
        self.entries.iter().map(|e| &e.line)
    }

    pub fn line_count(&self) -> usize {
        self.entries.len()
    }

    pub fn input(&self) -> &str {
        self.input.text()
    }

    pub fn input_edit(&self) -> &LineEdit {
        &self.input
    }

    pub fn cursor(&self) -> usize {
        self.input.cursor()
    }

    pub fn scroll(&self) -> i32 {
        (self.scroll + self.scroll_by).max(0)
    }

    pub fn history(&self) -> &[String] {
        &self.history
    }

    pub fn filter(&self) -> &Filter {
        &self.filter
    }

    pub fn wanted(&self) -> &[String] {
        &self.filter_words
    }

    pub fn found(&self) -> usize {
        self.entries.iter().filter(|e| e.fits).count()
    }

    pub fn picked(&self) -> u64 {
        self.picked_seq
    }

    pub fn picked_fold(&self) -> Fold {
        let Some(e) = self.find_entry(self.picked_seq) else {
            return Fold::Flat;
        };
        if self.picked_node < 0 {
            return entry_fold(e);
        }
        e.tree
            .get(self.picked_node as usize)
            .map(node_fold)
            .unwrap_or(Fold::Flat)
    }

    pub fn picked_text(&self) -> Option<String> {
        let e = self.find_entry(self.picked_seq)?;
        if self.picked_node < 0 {
            return Some(e.line.text.clone());
        }
        let n = e.tree.get(self.picked_node as usize)?;
        let s = &e.line.text[n.at..n.end];
        let plain = s.len() > 1
            && (s.starts_with('"') || s.starts_with('\''))
            && s.ends_with(s.chars().next().unwrap())
            && !s.contains('\\');
        Some(if plain { s[1..s.len() - 1].to_string() } else { s.to_string() })
    }

    pub fn flash(&mut self, msg: &str, now: u64) {
        self.flash.clear();
        self.flash.push_str(msg);
        self.flash_at = Some(now);
    }

    pub fn take_copied(&mut self) -> Option<String> {
        self.copy_pending.take()
    }

    fn find_index(&self, seq: u64) -> Option<usize> {
        if seq == 0 {
            return None;
        }
        let front = self.entries.front()?.seq;
        if seq < front {
            return None;
        }
        let i = (seq - front) as usize;
        let e = self.entries.get(i)?;
        (e.seq == seq).then_some(i)
    }

    fn find_entry(&self, seq: u64) -> Option<&Entry> {
        self.find_index(seq).map(|i| &self.entries[i])
    }

    fn picked_to_none(&mut self) {
        self.picked_seq = 0;
        self.picked_node = -1;
    }

    fn push_norm(&mut self, kind: ConsoleKind, text: String, stamp: Option<String>, own: bool) {
        let seq = self.next_seq;
        self.next_seq += 1;
        let line = ConsoleLine {
            kind,
            text,
            stamp,
            own,
        };
        let low = line.text.to_ascii_lowercase();
        let fits = passes(
            &self.filter,
            &self.filter_words,
            self.filter_since,
            seq,
            &line,
            &low,
        );
        let size = line.text.len();
        let mut entry = Entry::new(seq, line);
        entry.fits = fits;
        entry.low = low;
        self.bytes += size;
        self.entries.push_back(entry);
        while self.entries.len() > MAX_LINES || (self.bytes > MAX_LOG_BYTES && self.entries.len() > 1) {
            if let Some(front) = self.entries.pop_front() {
                self.bytes = self.bytes.saturating_sub(front.line.text.len());
                if self.picked_seq == front.seq {
                    self.picked_to_none();
                }
            }
        }
    }

    pub fn push_line(&mut self, kind: ConsoleKind, text: &str) {
        let (stamp, body) = split_stamp(text);
        let norm = normalize_text(body);
        self.push_norm(kind, norm, stamp, false);
    }

    fn push_own(&mut self, kind: ConsoleKind, text: &str) {
        let norm = normalize_text(text);
        self.push_norm(kind, norm, None, true);
    }

    pub fn log(&mut self, text: &str) {
        self.push_line(ConsoleKind::Log, text);
    }

    pub fn output(&mut self, text: &str) {
        self.push_own(ConsoleKind::Output, text);
    }

    pub fn error(&mut self, text: &str) {
        self.push_own(ConsoleKind::Error, text);
    }

    pub fn warning(&mut self, text: &str) {
        self.push_own(ConsoleKind::Warning, text);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.scroll = 0;
        self.picked_to_none();
        self.to_end = true;
    }

    pub fn scroll_up(&mut self, n: usize) {
        let n = n.min(i32::MAX as usize) as i32;
        self.scroll_by = self.scroll_by.saturating_add(n);
    }

    pub fn scroll_down(&mut self, n: usize) {
        let n = n.min(i32::MAX as usize) as i32;
        self.scroll_by = self.scroll_by.saturating_sub(n);
    }

    pub fn insert_char(&mut self, ch: char) {
        if !self.open {
            return;
        }
        if self.finding {
            if self.find.insert_char(ch, MAX_INPUT_CHARS) {
                self.sync_filter();
            }
        } else {
            self.input.insert_char(ch, MAX_INPUT_CHARS);
        }
    }

    pub fn insert_str(&mut self, text: &str) {
        for ch in text.chars() {
            self.insert_char(ch);
        }
    }

    pub fn paste(&mut self, text: &str) {
        if !self.open {
            return;
        }
        if self.finding {
            if self.find.insert(text, MAX_INPUT_CHARS) > 0 {
                self.sync_filter();
            }
        } else {
            self.input.insert(text, MAX_INPUT_CHARS);
        }
    }

    fn target_mut(&mut self) -> &mut LineEdit {
        if self.finding {
            &mut self.find
        } else {
            &mut self.input
        }
    }

    fn target(&self) -> &LineEdit {
        if self.finding {
            &self.find
        } else {
            &self.input
        }
    }

    fn selected_text(&self) -> Option<String> {
        let target = self.target();
        target.has_selection().then(|| target.selected())
    }

    fn history_reset(&mut self) {
        self.history_pos = None;
        self.draft.clear();
    }

    fn history_push(&mut self, command: &str) {
        self.history_reset();
        if command.is_empty() {
            return;
        }
        if self.history.last().map(String::as_str) == Some(command) {
            return;
        }
        self.history.push(command.to_string());
        if self.history.len() > MAX_HISTORY {
            self.history.remove(0);
        }
    }

    fn history_up(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let next = match self.history_pos {
            None => {
                self.draft = self.input.text().to_string();
                self.history.len() - 1
            }
            Some(0) => return,
            Some(pos) => pos - 1,
        };
        let line = self.history[next].clone();
        self.history_pos = Some(next);
        self.input.set(&line);
    }

    fn history_down(&mut self) {
        let Some(pos) = self.history_pos else {
            return;
        };
        if pos + 1 < self.history.len() {
            let line = self.history[pos + 1].clone();
            self.history_pos = Some(pos + 1);
            self.input.set(&line);
        } else {
            self.history_pos = None;
            let draft = std::mem::take(&mut self.draft);
            self.input.set(&draft);
        }
    }

    fn submit_input(&mut self) -> Option<String> {
        if self.input.text().is_empty() {
            return None;
        }
        let command = self.input.text().to_string();
        self.input.clear();
        self.history_reset();
        self.to_end = true;
        self.push_own(ConsoleKind::Input, &command);
        self.history_push(&command);
        Some(command)
    }

    pub fn enter(&mut self) -> Option<String> {
        self.submit_input()
    }

    pub fn command_names(&self) -> Vec<String> {
        self.names.clone()
    }

    fn tab_complete(&mut self) {
        if self.finding || self.input.text().contains(' ') {
            return;
        }
        if self.tab_next < 0 {
            self.tab_base = self.input.text().to_string();
        }
        let fit = matches(&self.tab_base, &self.command_names());
        if fit.is_empty() {
            return;
        }
        if self.tab_next < 0 {
            let done = if fit.len() == 1 {
                format!("{} ", fit[0])
            } else {
                shared(&fit)
            };
            if done.len() > self.input.text().len() {
                self.input.set(&done);
                return;
            }
        }
        self.tab_next = (self.tab_next + 1) % fit.len() as i32;
        let next = fit[self.tab_next as usize].clone();
        self.input.set(&next);
    }

    fn ctrl_char(&mut self, ch: char) -> Option<ConsoleEvent> {
        match ch.to_ascii_uppercase() {
            'A' => self.target_mut().select_all(),
            'C' => {
                if let Some(sel) = self.selected_text() {
                    return Some(ConsoleEvent::Copy(sel));
                }
                self.copy_ask = true;
            }
            'X' => {
                if let Some(sel) = self.selected_text() {
                    self.target_mut().erase_selection();
                    if self.finding {
                        self.sync_filter();
                    }
                    return Some(ConsoleEvent::Copy(sel));
                }
            }
            'V' => return Some(ConsoleEvent::Paste),
            'L' => self.clear(),
            'F' => {
                self.finding = !self.finding;
                if self.finding {
                    self.find.select_all();
                }
            }
            'E' => {
                self.level = match self.level {
                    FilterLevel::All => FilterLevel::Errors,
                    FilterLevel::Errors => FilterLevel::Warnings,
                    FilterLevel::Warnings => FilterLevel::All,
                };
                self.sync_filter();
            }
            _ => {}
        }
        None
    }

    pub fn handle_key(&mut self, key: ConsoleKey, mods: Mods) -> Option<ConsoleEvent> {
        if !self.open {
            return if key == ConsoleKey::Toggle {
                self.open();
                Some(ConsoleEvent::Opened)
            } else {
                None
            };
        }
        if !matches!(key, ConsoleKey::Tab) {
            self.tab_next = -1;
        }
        match key {
            ConsoleKey::Toggle => {
                self.close();
                return Some(ConsoleEvent::Closed);
            }
            ConsoleKey::Escape => {
                if self.finding {
                    self.finding = false;
                    self.find.clear();
                    self.level = FilterLevel::All;
                    self.sync_filter();
                    return None;
                }
                self.close();
                return Some(ConsoleEvent::Closed);
            }
            ConsoleKey::Char(ch) => {
                if mods.ctrl {
                    if mods.alt {
                        return None;
                    }
                    return self.ctrl_char(ch);
                }
                if mods.alt {
                    return None;
                }
                self.target_mut().insert_char(ch, MAX_INPUT_CHARS);
                return None;
            }
            _ => {}
        }
        match key {
            ConsoleKey::Enter => {
                if self.finding {
                    self.finding = false;
                    return None;
                }
                if self.input.text().is_empty() {
                    self.turn_ask = true;
                    return None;
                }
                return self.submit_input().map(ConsoleEvent::Submit);
            }
            ConsoleKey::Left => self.target_mut().left(mods.shift, mods.ctrl),
            ConsoleKey::Right => self.target_mut().right(mods.shift, mods.ctrl),
            ConsoleKey::Home => self.target_mut().home(mods.shift),
            ConsoleKey::End => self.target_mut().end(mods.shift),
            ConsoleKey::Backspace => {
                self.target_mut().backspace(mods.ctrl);
                if self.finding {
                    self.sync_filter();
                }
            }
            ConsoleKey::Delete => {
                self.target_mut().del(mods.ctrl);
                if self.finding {
                    self.sync_filter();
                }
            }
            ConsoleKey::Up => {
                if mods.ctrl {
                    self.pick_by += 1;
                } else if !self.finding {
                    self.history_up();
                }
            }
            ConsoleKey::Down => {
                if mods.ctrl {
                    self.pick_by -= 1;
                } else if !self.finding {
                    self.history_down();
                }
            }
            ConsoleKey::PageUp => self.scroll_up(PAGE_ROWS as usize),
            ConsoleKey::PageDown => self.scroll_down(PAGE_ROWS as usize),
            ConsoleKey::Tab => self.tab_complete(),
            ConsoleKey::Toggle | ConsoleKey::Escape | ConsoleKey::Char(_) => {}
        }
        None
    }

    pub fn help(&mut self, args: &[String]) {
        if !args.is_empty() {
            let c = args[0].to_ascii_lowercase();
            if let Some(spec) = COMMANDS.iter().find(|s| s.name == c) {
                let args_text = if spec.args.is_empty() {
                    String::new()
                } else {
                    format!(" {}", spec.args)
                };
                self.output(&format!("{}{} · {}", spec.name, args_text, spec.what));
            } else {
                self.warning(&format!("no command {c} here: help lists them"));
            }
            return;
        }
        let own: String = COMMANDS.iter().map(|s| format!(" {}", s.name)).collect();
        self.output(&format!("Console:{own}"));
        self.output("Tab completes, Up/Down: lines typed before, PgUp/PgDn scroll, Ctrl+L empties, F8 or Esc closes.");
        self.output("Ctrl+F filters the lines, Ctrl+E keeps the errors, Ctrl+Up/Down picks a line, Enter opens its object, Ctrl+C copies it.");
    }

    pub fn set_filter(&mut self, typed: &str) {
        let f = filter_of(typed);
        self.find.set(&f.text);
        self.level = f.level;
        self.sync_filter();
    }

    pub fn run_line(&mut self, raw: &str) -> Option<ConsoleCommand> {
        let mut line = raw;
        while line.starts_with(' ') || line.starts_with('/') {
            line = &line[1..];
        }
        let w = words(line);
        let first = w.first()?;
        let cmd = first.to_ascii_lowercase();
        match cmd.as_str() {
            "help" => self.help(&w[1..]),
            "clear" => self.clear(),
            "filter" => self.set_filter(&rest(line)),
            "cmdlist" => {
                let own: String = COMMANDS.iter().map(|s| format!(" {}", s.name)).collect();
                self.output(&format!("Console:{own}"));
            }
            "say" => {
                let text = rest(line);
                if text.is_empty() {
                    self.warning("say <text>");
                } else {
                    return Some(ConsoleCommand::Say(text));
                }
            }
            "quit" => return Some(ConsoleCommand::Quit),
            _ => self.warning(&format!("no command {cmd} here: help lists them")),
        }
        None
    }

    fn ensure_layout(&mut self, lay: Lay) {
        if self.lay == Some(lay) {
            return;
        }
        for e in self.entries.iter_mut() {
            e.rows_laid = false;
            e.rows.clear();
        }
        self.lay = Some(lay);
    }

    fn laid(&mut self, idx: usize, lay: Lay, metrics: &dyn Metrics) -> &[TextRow] {
        self.entries[idx].laid(lay.first, lay.rest, lay.indent, metrics, lay.px)
    }

    fn sync_fresh(&mut self, lay: Lay, metrics: &dyn Metrics) {
        if !self.entries.iter().any(|e| e.fresh) {
            return;
        }
        let scrolled = self.scroll > 0;
        let len = self.entries.len();
        for i in 0..len {
            if !self.entries[i].fresh {
                continue;
            }
            self.entries[i].fresh = false;
            let fits = {
                let e = &self.entries[i];
                passes(
                    &self.filter,
                    &self.filter_words,
                    self.filter_since,
                    e.seq,
                    &e.line,
                    &e.low,
                )
            };
            self.entries[i].fits = fits;
            if scrolled && fits {
                let rows = self.laid(i, lay, metrics).len() as i32;
                self.scroll += rows;
            }
        }
    }

    fn sync_filter(&mut self) {
        let derived = Filter {
            text: self.find.text().to_string(),
            level: self.level,
        };
        if derived != self.filter {
            self.apply_filter(derived);
        }
    }

    fn apply_filter(&mut self, filter: Filter) {
        self.filter = filter;
        self.filter_words = words(&self.filter.text.to_ascii_lowercase());
        self.filter_since = self.next_seq;
        let f = self.filter.clone();
        let fw = self.filter_words.clone();
        let since = self.filter_since;
        for e in self.entries.iter_mut() {
            e.fits = passes(&f, &fw, since, e.seq, &e.line, &e.low);
        }
        self.scroll = 0;
        if self.picked_seq != 0 {
            let still = self
                .find_index(self.picked_seq)
                .is_some_and(|i| self.entries[i].fits);
            if !still {
                self.picked_to_none();
            }
        }
    }

    fn step_inside(&mut self, newer: bool, lay: Lay, metrics: &dyn Metrics) -> bool {
        if self.picked_seq == 0 {
            return false;
        }
        let Some(idx) = self.find_index(self.picked_seq) else {
            return false;
        };
        if !self.entries[idx].open {
            return false;
        }
        let rows: Vec<(i32,)> = self
            .laid(idx, lay, metrics)
            .iter()
            .map(|r| (r.node,))
            .collect();
        let mut older = -1i32;
        let mut after = -2i32;
        for &(node,) in &rows {
            if node < self.picked_node {
                older = node;
            } else if node > self.picked_node && after == -2 {
                after = node;
            }
        }
        let blocked = if !newer {
            self.picked_node < 0
        } else {
            after == -2
        };
        if blocked {
            return false;
        }
        self.picked_node = if !newer { older } else { after };
        true
    }

    fn step_pick(&mut self, newer: bool, lay: Lay, metrics: &dyn Metrics) {
        if self.entries.is_empty() {
            return;
        }
        if self.step_inside(newer, lay, metrics) {
            return;
        }
        let front = self.entries.front().map(|e| e.seq).unwrap_or(0);
        let len = self.entries.len() as i64;
        let delta: i64 = if newer { 1 } else { -1 };
        let mut i: i64 = if self.picked_seq != 0 {
            (self.picked_seq - front) as i64 + delta
        } else if !newer {
            len - 1
        } else {
            -1
        };
        while i >= 0 && i < len && !self.entries[i as usize].fits {
            i += delta;
        }
        if i >= len || (i < 0 && self.picked_seq == 0) {
            self.picked_to_none();
        } else if i >= 0 {
            let idx = i as usize;
            let seq = self.entries[idx].seq;
            let node = if !newer {
                self.laid(idx, lay, metrics)
                    .last()
                    .map(|r| r.node)
                    .unwrap_or(-1)
            } else {
                -1
            };
            self.picked_seq = seq;
            self.picked_node = node;
        }
    }

    fn reveal(&mut self, n: usize, lay: Lay, metrics: &dyn Metrics) {
        if self.picked_seq == 0 {
            return;
        }
        let room = n as i32;
        let mut below = 0i32;
        let len = self.entries.len();
        for i in (0..len).rev() {
            if !self.entries[i].fits {
                continue;
            }
            let seq = self.entries[i].seq;
            let rows_len = self.laid(i, lay, metrics).len() as i32;
            if seq != self.picked_seq {
                below += rows_len;
                continue;
            }
            let nodes: Vec<i32> = self.laid(i, lay, metrics).iter().map(|r| r.node).collect();
            let mut last = nodes.len();
            while last > 0 && nodes[last - 1] != self.picked_node {
                last -= 1;
            }
            let mut first = last;
            while first > 0 && nodes[first - 1] == self.picked_node {
                first -= 1;
            }
            let top = below + nodes.len() as i32 - first as i32;
            let low = below + nodes.len() as i32 - last as i32;
            if top > self.scroll + room {
                self.scroll = top - room;
            } else if low < self.scroll {
                self.scroll = if top - low > room { top - room } else { low };
            }
            return;
        }
    }

    fn pick(&mut self, older: i32, n: usize, lay: Lay, metrics: &dyn Metrics) {
        if older > 0 {
            for _ in 0..older {
                self.step_pick(false, lay, metrics);
            }
        } else {
            for _ in 0..(-older) {
                self.step_pick(true, lay, metrics);
            }
        }
        self.reveal(n, lay, metrics);
    }

    fn turn(&mut self, n: usize, lay: Lay, metrics: &dyn Metrics) {
        let Some(idx) = self.find_index(self.picked_seq) else {
            return;
        };
        if self.picked_fold() == Fold::Flat {
            return;
        }
        if self.picked_node < 0 {
            let e = &mut self.entries[idx];
            if e.tree.is_empty() {
                return;
            }
            e.open = !e.open;
            e.rows_laid = false;
            e.rows.clear();
        } else {
            let node = self.picked_node as usize;
            let e = &mut self.entries[idx];
            let Some(n) = e.tree.get_mut(node) else {
                return;
            };
            n.open = !n.open;
            e.rows_laid = false;
            e.rows.clear();
        }
        self.reveal(n, lay, metrics);
    }

    fn shown(&mut self, n: usize, lay: Lay, metrics: &dyn Metrics) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        let mut below = 0usize;
        let mut i = self.entries.len();
        while i > 0 && out.len() < n {
            i -= 1;
            if !self.entries[i].fits {
                continue;
            }
            let rows_len = self.laid(i, lay, metrics).len();
            let mut r = rows_len;
            while r > 0 && out.len() < n {
                r -= 1;
                let passed = below >= self.scroll.max(0) as usize;
                below += 1;
                if passed {
                    out.push((i, r));
                }
            }
        }
        if out.len() < n && self.scroll > 0 {
            self.scroll = if below > n { (below - n) as i32 } else { 0 };
            out.clear();
            return self.shown(n, lay, metrics);
        }
        out.reverse();
        out
    }

    pub fn render(&mut self, view: Viewport, theme: &Theme, metrics: &dyn Metrics, now: u64) -> DrawList {
        let mut list = DrawList::new(view);
        if !self.open {
            return list;
        }
        let x = view.u(16.0);
        let y = view.u(16.0);
        let w = view.width as f32 - view.u(32.0);
        let h = (view.height as f32 * 0.44).round();
        let size = view.u(16.0).round();
        let px = size as i32;
        let row_h = view.u(21.0);
        let bar_h = view.u(36.0);
        let top = y + view.u(34.0) + view.u(10.0);
        let bar_y = y + h - bar_h - view.u(8.0);
        let rows_fit = (((bar_y - top - view.u(6.0)) / row_h).floor().max(1.0)) as usize;
        let stamp_size = view.u(14.0).round();
        let stamp_w = plain_measure(metrics, "00:00:00", stamp_size) + view.u(20.0);
        let text_x = x + view.u(16.0) + stamp_w;
        let room = (x + w - view.u(16.0) - text_x).max(view.u(80.0));
        let rest_w = room - view.u(14.0);
        let indent = view.u(18.0);
        let lay = Lay {
            first: room,
            rest: rest_w,
            indent,
            size,
            px,
        };
        self.ensure_layout(lay);
        self.sync_fresh(lay, metrics);
        let derived = Filter {
            text: self.find.text().to_string(),
            level: self.level,
        };
        if derived != self.filter {
            self.apply_filter(derived);
        }
        if self.to_end {
            self.to_end = false;
            self.scroll = 0;
            self.picked_to_none();
        }
        if self.scroll_by != 0 {
            let by = std::mem::take(&mut self.scroll_by);
            self.scroll = (self.scroll + by).max(0);
        }
        if self.pick_by != 0 {
            let by = std::mem::take(&mut self.pick_by);
            self.pick(by, rows_fit, lay, metrics);
        }
        if self.turn_ask {
            self.turn_ask = false;
            self.turn(rows_fit, lay, metrics);
        }
        if self.copy_ask {
            self.copy_ask = false;
            if self.picked_seq == 0 {
                self.flash("CTRL+UP PICKS A LINE FIRST", now);
            } else {
                if let Some(idx) = self.find_index(self.picked_seq) {
                    let _ = self.laid(idx, lay, metrics);
                }
                if let Some(text) = self.picked_text() {
                    self.copy_pending = Some(text);
                    self.flash("COPIED", now);
                } else {
                    self.flash("NOT COPIED", now);
                }
            }
        }
        let shown = self.shown(rows_fit, lay, metrics);
        let mut drawn: Vec<DrawnRow> = Vec::with_capacity(shown.len());
        for &(idx, r_idx) in &shown {
            let e = &self.entries[idx];
            let row = &e.rows[r_idx];
            let picked = e.seq == self.picked_seq && row.node == self.picked_node;
            if row.node >= 0 {
                let Some(n) = e.tree.get(row.node as usize) else {
                    continue;
                };
                let fold = node_fold(n);
                let show_arrow = fold != Fold::Flat && (row.label > 0 || n.depth == 0);
                let c = e.line.text.as_bytes().get(n.at).copied().unwrap_or(0);
                let colour = if n.kind != 0 {
                    theme.mist
                } else if matches!(c, b'"' | b'\'' | b'`') {
                    theme.ok
                } else {
                    theme.aqua
                };
                drawn.push(DrawnRow {
                    text: row.text.clone(),
                    label: row.label,
                    colour,
                    picked,
                    arrow: show_arrow.then_some(fold == Fold::Open),
                    stamp: (r_idx == 0).then(|| e.line.stamp.clone()).flatten(),
                    kind: e.line.kind,
                    node: true,
                    continuation: r_idx > 0,
                    depth: row.depth,
                });
            } else {
                let fold = entry_fold(e);
                let show_arrow = fold != Fold::Flat && r_idx == 0;
                drawn.push(DrawnRow {
                    text: row.text.clone(),
                    label: 0,
                    colour: kind_colour(theme, e.line.kind, row.more),
                    picked,
                    arrow: show_arrow.then_some(fold == Fold::Open),
                    stamp: (r_idx == 0).then(|| e.line.stamp.clone()).flatten(),
                    kind: e.line.kind,
                    node: false,
                    continuation: r_idx > 0,
                    depth: 0,
                });
            }
        }
        let filter_words = self.filter_words.clone();
        let filter = self.filter.clone();
        let found = self.found();
        let scroll = self.scroll;
        let finding = self.finding;
        let picked_fold = self.picked_fold();
        let picked = self.picked_seq != 0;
        let flashing = self
            .flash_at
            .is_some_and(|at| now.saturating_sub(at) < FLASH_MS && !self.flash.is_empty());
        let flash_text = self.flash.clone();
        let entry = self.target().clone();
        let hint_fit = if !finding && !entry.text().is_empty() && !entry.text().contains(' ') {
            let base = if self.tab_next >= 0 {
                self.tab_base.clone()
            } else {
                entry.text().to_string()
            };
            matches(&base, &self.command_names())
        } else {
            Vec::new()
        };

        let mut p = Painter::new(&mut list, theme, now, metrics);
        p.rect(x, y, w, h, theme.night0, 0.93);
        let header_size = view.u(18.0);
        let cw = p.text(
            "CONSOLE",
            x + view.u(14.0),
            y + view.u(8.0),
            TextStyle::new(header_size, Font::BlackIt, theme.sand)
                .no_shadow()
                .track(40),
        );
        let hx = x + view.u(14.0) + cw + view.u(16.0);
        if filter.on() {
            let mut what = match filter.level {
                FilterLevel::Errors => "ERRORS".to_string(),
                FilterLevel::Warnings => "WARNINGS + ERRORS".to_string(),
                FilterLevel::All => String::new(),
            };
            if !self.wanted().is_empty() {
                if !what.is_empty() {
                    what.push(' ');
                }
                what.push('"');
                what.push_str(&filter.text);
                what.push('"');
            }
            what.push_str(&format!(
                " · {} {}",
                found,
                if found == 1 { "LINE" } else { "LINES" }
            ));
            let _ = p.text(
                &what,
                hx,
                y + view.u(11.0),
                TextStyle::new(view.u(13.0).max(9.0), Font::XBold, theme.sun)
                    .no_shadow()
                    .track(60),
            );
        }
        let small = view.u(13.0);
        let keys: String = if flashing {
            flash_text
        } else if finding {
            "TYPE TO FILTER · ENTER KEEPS IT · ESC SHOWS EVERY LINE".to_string()
        } else if picked_fold == Fold::Closed {
            "ENTER OPENS IT · CTRL+C COPIES · CTRL+UP/DOWN PICKS ANOTHER".to_string()
        } else if picked_fold == Fold::Open {
            "ENTER CLOSES IT · CTRL+C COPIES · CTRL+UP/DOWN PICKS ANOTHER".to_string()
        } else if picked {
            "CTRL+C COPIES THE LINE · CTRL+UP/DOWN PICKS ANOTHER".to_string()
        } else {
            "CTRL+F FILTER · CTRL+E ERRORS · CTRL+UP PICK A LINE · PGUP/PGDN SCROLL · F8 CLOSES".to_string()
        };
        let _ = p.text(
            &keys,
            x + w - view.u(14.0),
            y + view.u(11.0),
            TextStyle::new(small, if flashing { Font::XBold } else { Font::Semi }, if flashing { theme.sun } else { theme.mist2 })
                .no_shadow()
                .track(100)
                .align(Align::Right),
        );
        p.stripe(x, y + view.u(34.0), w * 0.25, view.u(3.0).max(1.0), 1.0);

        let mut ly = bar_y - view.u(6.0) - row_h * drawn.len() as f32;
        for d in &drawn {
            let tx = if d.node {
                text_x + indent * (d.depth as f32 + 1.0)
            } else if d.continuation {
                text_x + view.u(14.0)
            } else {
                text_x
            };
            if d.picked {
                p.rect(x + view.u(8.0), ly, w - view.u(16.0), row_h, theme.night2, 1.0);
            }
            if d.picked || d.kind == ConsoleKind::Error || d.kind == ConsoleKind::Warning {
                let rgb = if d.picked {
                    theme.flamingo
                } else if d.kind == ConsoleKind::Error {
                    theme.danger
                } else {
                    theme.warn
                };
                p.rect(x + view.u(8.0), ly, view.u(3.0).max(1.0), row_h, rgb, 1.0);
            }
            for word in &filter_words {
                let low = d.text.to_ascii_lowercase();
                let mut from = 0usize;
                while let Some(pos) = low[from..].find(word.as_str()) {
                    let at = from + pos;
                    let end = at + word.len();
                    let x0 = tx + plain_measure(metrics, &d.text[..at], size);
                    let x1 = tx + plain_measure(metrics, &d.text[..end], size);
                    p.rect(
                        x0,
                        ly + view.u(1.0),
                        (x1 - x0).max(0.0),
                        (row_h - view.u(2.0)).max(1.0),
                        theme.sun,
                        0.28,
                    );
                    from = end;
                    if from >= low.len() {
                        break;
                    }
                }
            }
            if let Some(stamp) = &d.stamp {
                let _ = p.plain(stamp, x + view.u(16.0), ly + view.u(1.0), stamp_size, theme.mist2, 1.0);
            }
            if let Some(open) = d.arrow {
                draw_arrow(&mut p, tx - view.u(9.0), ly, row_h, open, theme, view);
            }
            if d.node && d.label > 0 {
                let label = &d.text[..d.label.min(d.text.len())];
                let adv = plain_measure(metrics, label, size);
                let _ = p.plain(label, tx, ly, size, theme.sand, 1.0);
                let _ = p.plain(&d.text[label.len()..], tx + adv, ly, size, d.colour, 1.0);
            } else {
                let _ = p.plain(&d.text, tx, ly, size, d.colour, 1.0);
            }
            ly += row_h;
        }
        if scroll > 0 {
            let label = format!("{scroll} ROWS BELOW · PGDN");
            let _ = p.text(
                &label,
                x + w - view.u(14.0),
                bar_y - view.u(24.0),
                TextStyle::new(small, Font::XBold, theme.sun)
                    .no_shadow()
                    .track(100)
                    .align(Align::Right),
            );
        }

        let bar_x = x + view.u(8.0);
        let bar_w = w - view.u(16.0);
        p.rect(bar_x, bar_y, bar_w, bar_h, theme.night2, 1.0);
        p.rect(
            bar_x,
            bar_y,
            view.u(3.0).max(1.0),
            bar_h,
            if finding { theme.sun } else { theme.aqua },
            1.0,
        );
        let tx = x + view.u(24.0);
        let ty = bar_y + (bar_h - size * 1.25) / 2.0;
        let ex = if finding {
            let adv = p.plain("filter", tx, ty, size, theme.sun, 1.0);
            tx + adv + view.u(12.0)
        } else {
            let _ = p.plain(">", tx, ty, size, theme.aqua, 1.0);
            tx + view.u(18.0)
        };
        let mut entry_room = x + w - view.u(24.0) - ex;
        if !hint_fit.is_empty() {
            let mut hint = String::new();
            for (i, name) in hint_fit.iter().take(8).enumerate() {
                if i > 0 {
                    hint.push_str("  ");
                }
                hint.push_str(name);
            }
            if hint_fit.len() > 8 {
                hint.push_str(&format!("  +{}", hint_fit.len() - 8));
            }
            let hw = plain_measure(metrics, &hint, stamp_size);
            let _ = p.plain(
                &hint,
                x + w - view.u(24.0) - hw,
                bar_y + (bar_h - view.u(14.0) * 1.25) / 2.0,
                stamp_size,
                theme.mist2,
                1.0,
            );
            entry_room -= hw + view.u(16.0);
        }
        let text = entry.text();
        let cur = entry.cursor();
        let mut from = 0usize;
        while from < cur && plain_measure(metrics, &text[from..cur], size) > entry_room {
            from = next_char(text, from);
        }
        let at = |i: usize| -> f32 {
            let i = i.max(from).min(text.len());
            ex + plain_measure(metrics, &text[from..i], size)
        };
        if entry.has_selection() {
            let a0 = at(entry.sel_lo());
            let a1 = at(entry.sel_hi());
            p.rect(
                a0,
                bar_y + view.u(7.0),
                (a1 - a0).max(0.0),
                bar_h - view.u(14.0),
                theme.aqua,
                0.42,
            );
        }
        let mut shown_end = text.len();
        while shown_end > from && plain_measure(metrics, &text[from..shown_end], size) > entry_room {
            shown_end = prev_char(text, shown_end);
        }
        if from < shown_end {
            let _ = p.plain(&text[from..shown_end], ex, ty, size, theme.sand, 1.0);
        }
        if (now / 530).is_multiple_of(2) {
            let caret_x = at(cur).min(ex + entry_room.max(0.0));
            p.rect(
                caret_x.round(),
                bar_y + view.u(8.0),
                view.u(2.0).max(1.0),
                bar_h - view.u(16.0),
                if finding { theme.sun } else { theme.aqua },
                1.0,
            );
        }
        list
    }
}

fn draw_arrow(
    p: &mut Painter<'_>,
    x: f32,
    y: f32,
    h: f32,
    open: bool,
    theme: &Theme,
    view: Viewport,
) {
    let d = view.u(4.0).max(2.0);
    let cy = (y + h / 2.0).round();
    let color = Color::rgba(theme.sand, 1.0);
    let points = if open {
        [[x - d, cy - d * 0.5], [x + d, cy - d * 0.5], [x, cy + d * 0.5]]
    } else {
        [[x - d * 0.5, cy - d], [x + d * 0.5, cy], [x - d * 0.5, cy + d]]
    };
    p.list.push(DrawOp::Triangle { points, color });
}

fn kind_colour(theme: &Theme, kind: ConsoleKind, more: bool) -> u32 {
    if kind == ConsoleKind::Input {
        return theme.aqua;
    }
    if kind == ConsoleKind::Output {
        return theme.sand;
    }
    if more {
        return theme.mist;
    }
    match kind {
        ConsoleKind::Error => theme.danger,
        ConsoleKind::Warning => theme.warn,
        _ => theme.mist,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use vimp_ui::metrics::ApproxMetrics;

    fn ctrl() -> Mods {
        Mods { ctrl: true, shift: false, alt: false }
    }

    fn shift() -> Mods {
        Mods { ctrl: false, shift: true, alt: false }
    }

    fn plain() -> Mods {
        Mods::default()
    }

    fn lift(c: &mut Console) {
        let _ = c.render(Viewport::new(1920, 1080, 1.0), &Theme::default(), &ApproxMetrics, 0);
    }

    fn rows(c: &mut Console, n: usize) -> Vec<String> {
        let lay = c.lay.expect("console was not laid out");
        c.shown(n, lay, &ApproxMetrics)
            .into_iter()
            .map(|(i, r)| c.entries[i].rows[r].text.clone())
            .collect()
    }

    fn said(s: &str, first: f32, rest: f32) -> String {
        let mut out = String::new();
        for r in wrap_with(s, first, rest, |_| 1.0) {
            if !out.is_empty() {
                out.push('|');
            }
            out.push_str(&r.text);
            if r.more {
                out.push('+');
            }
        }
        out
    }

    fn lit(list: &DrawList) -> Vec<(String, Color)> {
        list.texts()
            .filter_map(|op| match op {
                DrawOp::Text { text, color, .. } if color.r != 0 || color.g != 0 || color.b != 0 => {
                    Some((text.clone(), *color))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn levels_and_colours_follow_the_log_rules() {
        assert_eq!(level_of("script error: [x] boom"), ConsoleKind::Error);
        assert_eq!(level_of("download FAILED"), ConsoleKind::Error);
        assert_eq!(level_of("phone: cannot keep the key"), ConsoleKind::Warning);
        assert_eq!(level_of("Access denied for command x."), ConsoleKind::Warning);
        assert_eq!(level_of("scripts: started chat (1 scripts)"), ConsoleKind::Log);
        assert_eq!(level_of("nui: [hud] unhandled rejection: x"), ConsoleKind::Error);
        assert_eq!(level_of("nui: [hud] Uncaught x"), ConsoleKind::Error);

        assert_eq!(said_level("error: boom"), ConsoleKind::Error);
        assert_eq!(said_level("[ERROR] no money"), ConsoleKind::Error);
        assert_eq!(said_level("Error"), ConsoleKind::Error);
        assert_eq!(said_level("warning: slow"), ConsoleKind::Warning);
        assert_eq!(said_level("[Warn] slow"), ConsoleKind::Warning);
        assert_eq!(said_level("no error here"), ConsoleKind::Log);
        assert_eq!(said_level("errors: 0"), ConsoleKind::Log);
        assert_eq!(said_level(""), ConsoleKind::Log);
        assert_eq!(said_level("^1no money^7"), ConsoleKind::Error);
        assert_eq!(said_level("^3slow"), ConsoleKind::Warning);
        assert_eq!(said_level("^2error: x"), ConsoleKind::Error);
        assert_eq!(said_level("^5hello"), ConsoleKind::Log);
        assert_eq!(without_colours("^1no^7 money ^x 2^"), "no money ^x 2^");
        assert_eq!(on_off("1"), Some(true));
        assert_eq!(on_off("On"), Some(true));
        assert_eq!(on_off("off"), Some(false));
        assert_eq!(on_off("NO"), Some(false));
        assert_eq!(on_off("2"), None);
    }

    #[test]
    fn wrap_breaks_between_words_and_keeps_letters_whole() {
        assert_eq!(said("one two three", 20.0, 20.0), "one two three");
        assert_eq!(said("one two three", 8.0, 8.0), "one two|three");
        assert_eq!(said("one two three four", 13.0, 5.0), "one two three|four");
        assert_eq!(said("abcdefghij", 4.0, 3.0), "abcd|efg|hij");
        assert_eq!(said("ab\u{00e9}\u{00e9}z", 3.0, 3.0), "ab\u{00e9}|\u{00e9}z");
        assert_eq!(said("boom\n  at a\n  at b", 20.0, 20.0), "boom|  at a+|  at b+");
        assert_eq!(said("a\n\nb", 9.0, 9.0), "a|+|b+");
        assert_eq!(said("", 9.0, 9.0), "");
        let mut all = String::new();
        for r in wrap_with(&format!("{}y", "x".repeat(3000)), 7.0, 5.0, |_| 1.0) {
            all.push_str(&r.text);
        }
        assert_eq!(all, format!("{}y", "x".repeat(3000)));
    }

    #[test]
    fn filter_parsing_and_word_helpers() {
        let f = filter_of("  ERRORS  Shop pay ");
        assert_eq!(f.level, FilterLevel::Errors);
        assert_eq!(f.text, "shop pay");
        assert!(f.on());
        let f = filter_of("warnings");
        assert_eq!(f.level, FilterLevel::Warnings);
        let f = filter_of("shop errors");
        assert_eq!(f.level, FilterLevel::All);
        assert_eq!(f.text, "shop errors");
        assert!(!filter_of("  ").on());
        let w = words("  set   tag_range  80 ");
        assert_eq!(w, vec!["set", "tag_range", "80"]);
        assert_eq!(rest("say  hola a  todos"), "hola a  todos");
        assert_eq!(rest("help"), "");
        assert_eq!(rest("  x y"), "y");
        let all: Vec<String> = ["debug", "debug", "clear", "clearworld", "cmdlist", "resmon"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let m = matches("CL", &all);
        assert_eq!(m, vec!["clear", "clearworld"]);
        assert_eq!(matches("de", &all).len(), 1);
        assert_eq!(shared(&m), "clear");
        assert_eq!(shared(&["cmdlist".to_string(), "clear".to_string()]), "c");
        assert!(shared(&[]).is_empty());
        assert!(COMMANDS.iter().any(|s| s.name == "help"));
    }

    #[test]
    fn toggle_and_close_reset_editing_state() {
        let mut c = Console::new();
        assert!(!c.is_open());
        assert!(c.toggle());
        assert!(c.is_open());
        c.insert_str("hello");
        assert_eq!(c.input(), "hello");
        assert!(!c.toggle());
        assert_eq!(c.input(), "");
        assert_eq!(c.cursor(), 0);
        c.open();
        c.insert_str("x");
        c.close();
        assert_eq!(c.input(), "");
    }

    #[test]
    fn editing_handles_utf8_boundaries() {
        let mut c = Console::new();
        c.open();
        c.insert_str("ab\u{00e9}d");
        assert_eq!(c.input(), "ab\u{00e9}d");
        assert_eq!(c.cursor(), 5);
        c.handle_key(ConsoleKey::Left, plain());
        c.handle_key(ConsoleKey::Left, plain());
        assert_eq!(c.cursor(), 2);
        c.handle_key(ConsoleKey::Backspace, plain());
        assert_eq!(c.input(), "a\u{00e9}d");
        assert_eq!(c.cursor(), 1);
        c.handle_key(ConsoleKey::Delete, plain());
        assert_eq!(c.input(), "ad");
        assert_eq!(c.cursor(), 1);
        c.handle_key(ConsoleKey::Home, plain());
        assert_eq!(c.cursor(), 0);
        c.handle_key(ConsoleKey::Left, plain());
        assert_eq!(c.cursor(), 0);
        c.insert_char('>');
        c.handle_key(ConsoleKey::End, plain());
        c.insert_char('!');
        assert_eq!(c.input(), ">ad!");
        assert_eq!(c.cursor(), 4);
        c.handle_key(ConsoleKey::Left, plain());
        c.handle_key(ConsoleKey::Right, plain());
        assert_eq!(c.cursor(), 4);
        c.insert_str(" ");
        c.insert_char('\n');
        assert_eq!(c.input(), ">ad! ");
        c.insert_char('\u{00e9}');
        assert_eq!(c.input(), ">ad! \u{00e9}");
        c.handle_key(ConsoleKey::Left, ctrl());
        assert_eq!(c.cursor(), 5);
        c.handle_key(ConsoleKey::Backspace, ctrl());
        assert_eq!(c.input(), "\u{00e9}");
        c.handle_key(ConsoleKey::Delete, ctrl());
        assert_eq!(c.input(), "");
    }

    #[test]
    fn input_char_limit_is_enforced() {
        let mut c = Console::new();
        c.open();
        for _ in 0..(MAX_INPUT_CHARS + 10) {
            c.insert_char('a');
        }
        assert_eq!(c.input().chars().count(), MAX_INPUT_CHARS);
        assert_eq!(c.cursor(), MAX_INPUT_CHARS);
    }

    #[test]
    fn enter_submits_records_history_and_clears() {
        let mut c = Console::new();
        c.open();
        assert_eq!(c.enter(), None);
        c.insert_str("  hello world  ");
        assert_eq!(c.enter().as_deref(), Some("  hello world  "));
        assert_eq!(c.input(), "");
        assert_eq!(c.cursor(), 0);
        assert_eq!(c.line_count(), 1);
        let first = c.lines().next().unwrap();
        assert_eq!(first.kind, ConsoleKind::Input);
        assert_eq!(first.text, "  hello world  ");
        assert!(first.own);
        c.insert_str("hello world");
        assert_eq!(c.enter().as_deref(), Some("hello world"));
        c.insert_str("hello world");
        assert_eq!(c.enter().as_deref(), Some("hello world"));
        assert_eq!(
            c.history(),
            &["  hello world  ".to_string(), "hello world".to_string()]
        );
        for i in 0..(MAX_HISTORY + 5) {
            c.insert_str(&format!("cmd {i}"));
            c.enter();
        }
        assert_eq!(c.history().len(), MAX_HISTORY);
        assert_eq!(
            c.history().last().unwrap(),
            &format!("cmd {}", MAX_HISTORY + 4)
        );
    }

    #[test]
    fn history_browses_and_restores_draft() {
        let mut c = Console::new();
        c.open();
        for cmd in ["one", "two", "three"] {
            c.insert_str(cmd);
            c.handle_key(ConsoleKey::Enter, plain());
            c.run_line("clear");
        }
        c.insert_str("draft");
        c.handle_key(ConsoleKey::Up, plain());
        assert_eq!(c.input(), "three");
        assert_eq!(c.cursor(), 5);
        c.handle_key(ConsoleKey::Up, plain());
        assert_eq!(c.input(), "two");
        c.handle_key(ConsoleKey::Up, plain());
        assert_eq!(c.input(), "one");
        c.handle_key(ConsoleKey::Up, plain());
        assert_eq!(c.input(), "one");
        c.handle_key(ConsoleKey::Down, plain());
        assert_eq!(c.input(), "two");
        c.handle_key(ConsoleKey::Down, plain());
        assert_eq!(c.input(), "three");
        c.handle_key(ConsoleKey::Down, plain());
        assert_eq!(c.input(), "draft");
        assert_eq!(c.cursor(), 5);
        c.handle_key(ConsoleKey::Down, plain());
        assert_eq!(c.input(), "draft");
        c.handle_key(ConsoleKey::Up, plain());
        c.insert_char('x');
        assert_eq!(c.input(), "threex");
        c.handle_key(ConsoleKey::Down, plain());
        assert_eq!(c.input(), "draft");
        assert_eq!(c.cursor(), 5);
    }

    #[test]
    fn scrolling_keeps_read_lines_in_place_and_clamps_at_the_start() {
        let view = Viewport::new(1920, 1080, 1.0);
        let theme = Theme::default();
        let mut c = Console::new();
        c.open();
        lift(&mut c);
        for i in 0..25 {
            c.log(&format!("line {i}"));
        }
        lift(&mut c);
        assert_eq!(c.scroll(), 0);
        assert_eq!(rows(&mut c, 3), ["line 22", "line 23", "line 24"]);
        c.scroll_up(1);
        lift(&mut c);
        assert_eq!(c.scroll(), 1);
        assert_eq!(rows(&mut c, 3), ["line 21", "line 22", "line 23"]);
        c.log("new");
        lift(&mut c);
        assert_eq!(c.scroll(), 2);
        assert_eq!(rows(&mut c, 3), ["line 21", "line 22", "line 23"]);
        c.scroll_up(100);
        lift(&mut c);
        assert_eq!(c.scroll(), 8);
        let visible = rows(&mut c, 18);
        assert_eq!(visible.len(), 18);
        assert_eq!(visible.first().unwrap(), "line 0");
        assert_eq!(visible.last().unwrap(), "line 17");
        c.scroll_down(3);
        lift(&mut c);
        assert_eq!(c.scroll(), 5);
        c.scroll_down(100);
        lift(&mut c);
        assert_eq!(c.scroll(), 0);

        let list = c.render(view, &theme, &ApproxMetrics, 0);
        let names: Vec<String> = lit(&list).into_iter().map(|(t, _)| t).collect();
        assert!(names.iter().any(|t| t == "new"));
        assert!(!names.iter().any(|t| t == "line 0"));
    }

    #[test]
    fn scroll_indicator_caret_and_header_states_render() {
        let view = Viewport::new(1920, 1080, 1.0);
        let theme = Theme::default();
        let mut c = Console::new();
        assert!(c.render(view, &theme, &ApproxMetrics, 0).is_empty());
        c.open();
        c.insert_str("abc");
        for i in 0..40 {
            c.log(&format!("line {i}"));
        }
        c.scroll_up(8);
        let list = c.render(view, &theme, &ApproxMetrics, 0);
        let names: Vec<String> = lit(&list).into_iter().map(|(t, _)| t).collect();
        assert!(names.contains(&"CONSOLE".to_string()));
        assert!(names.contains(&"8 ROWS BELOW · PGDN".to_string()));
        assert!(names.contains(&"line 31".to_string()));
        assert!(!names.contains(&"line 39".to_string()));
        assert!(!names.contains(&"line 0".to_string()));
        assert!(names.contains(&"abc".to_string()));
        let caret_count = |list: &DrawList| {
            list.rects()
                .filter(|op| matches!(op, DrawOp::Rect { w, h, .. } if *w <= 2.0 && *h > 10.0))
                .count()
        };
        assert_eq!(caret_count(&list), 1);
        let dark = c.render(view, &theme, &ApproxMetrics, 530);
        assert_eq!(caret_count(&dark), 0);
        let lit_now = c.render(view, &theme, &ApproxMetrics, 1060);
        assert_eq!(caret_count(&lit_now), 1);
    }

    #[test]
    fn timestamps_colours_and_lines_render() {
        let view = Viewport::new(1920, 1080, 1.0);
        let theme = Theme::default();
        let mut c = Console::new();
        c.open();
        c.push_line(ConsoleKind::Log, "[12:34:56.789] hello world");
        c.push_line(ConsoleKind::Error, "[12:00:00.000] boom");
        c.push_line(ConsoleKind::Warning, "[12:00:01.000] careful");
        c.output("answer");
        c.push_line(ConsoleKind::Log, "[12:00:02.000] ^1red^7 text");
        c.insert_str("say hi");
        let list = c.render(view, &theme, &ApproxMetrics, 0);
        let texts = lit(&list);
        let names: Vec<&str> = texts.iter().map(|(t, _)| t.as_str()).collect();
        assert!(names.contains(&"CONSOLE"));
        assert!(names.contains(&"CTRL+F FILTER · CTRL+E ERRORS · CTRL+UP PICK A LINE · PGUP/PGDN SCROLL · F8 CLOSES"));
        assert!(names.contains(&"12:34:56"));
        assert!(names.contains(&"12:00:00"));
        assert!(names.contains(&"hello world"));
        assert!(names.contains(&"boom"));
        assert!(names.contains(&"careful"));
        assert!(names.contains(&"answer"));
        assert!(names.contains(&"red text"));
        assert!(names.contains(&"say hi"));
        assert!(names.contains(&">"));
        let colour = |needle: &str| {
            texts
                .iter()
                .find(|(t, _)| t == needle)
                .map(|(_, c)| *c)
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        let boom = colour("boom");
        assert_eq!((boom.r, boom.g, boom.b), (0xFF, 0x5A, 0x3C));
        let careful = colour("careful");
        assert_eq!((careful.r, careful.g, careful.b), (0xFF, 0xC2, 0x47));
        let answer = colour("answer");
        assert_eq!((answer.r, answer.g, answer.b), (0xFF, 0xF3, 0xE4));
        let hi = colour("say hi");
        assert_eq!((hi.r, hi.g, hi.b), (0xFF, 0xF3, 0xE4));
        let line = c.lines().next().unwrap();
        assert_eq!(line.stamp.as_deref(), Some("12:34:56"));
        assert_eq!(line.text, "hello world");
        assert_eq!(c.lines().nth(4).unwrap().text, "red text");
    }

    #[test]
    fn multiline_log_lines_and_long_lines_are_normalised() {
        let mut c = Console::new();
        c.open();
        c.push_line(ConsoleKind::Log, "first");
        c.push_line(ConsoleKind::Log, "[01:02:03.004] ^1red^7\r\n\tsecond\n");
        let last = c.lines().next_back().unwrap();
        assert_eq!(last.text, "red\n    second");
        assert_eq!(last.stamp.as_deref(), Some("01:02:03"));
        lift(&mut c);
        assert_eq!(
            rows(&mut c, 9),
            vec!["first".to_string(), "red".to_string(), "    second".to_string()]
        );
        let long = "x".repeat(MAX_LINE_CHARS + 100);
        c.push_line(ConsoleKind::Log, &long);
        let last = c.lines().next_back().unwrap();
        assert_eq!(last.text.chars().count(), MAX_LINE_CHARS);
    }

    #[test]
    fn line_cap_keeps_the_newest_lines() {
        let mut c = Console::new();
        c.open();
        for i in 0..(MAX_LINES + 20) {
            c.log(&format!("line {i}"));
        }
        assert_eq!(c.line_count(), MAX_LINES);
        assert_eq!(c.lines().next().unwrap().text, "line 20");
        assert_eq!(c.lines().next_back().unwrap().text, format!("line {}", MAX_LINES + 19));
    }

    #[test]
    fn picking_moves_through_lines_and_out_of_objects() {
        let mut c = Console::new();
        c.open();
        lift(&mut c);
        c.log("before");
        c.log(r#"me {"job":{"name":"police"},"cash":5}"#);
        c.log("after");
        lift(&mut c);
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some("after"));
        assert_eq!(c.picked_fold(), Fold::Flat);
        c.handle_key(ConsoleKey::Enter, plain());
        lift(&mut c);
        assert_eq!(c.picked_fold(), Fold::Flat);

        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some(r#"me {"job":{"name":"police"},"cash":5}"#));
        assert_eq!(c.picked_fold(), Fold::Closed);
        c.handle_key(ConsoleKey::Enter, plain());
        lift(&mut c);
        assert_eq!(c.picked_fold(), Fold::Open);
        assert_eq!(
            rows(&mut c, 9),
            vec![
                "before".to_string(),
                r#"me {"job":{"name":"police"},"cash":5}"#.to_string(),
                r#"job: {"name":"police"}"#.to_string(),
                "cash: 5".to_string(),
                "after".to_string(),
            ]
        );
        c.handle_key(ConsoleKey::Down, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some(r#"{"name":"police"}"#));
        assert_eq!(c.picked_fold(), Fold::Closed);
        c.handle_key(ConsoleKey::Enter, plain());
        lift(&mut c);
        assert_eq!(c.picked_fold(), Fold::Open);
        assert_eq!(
            rows(&mut c, 4),
            vec![
                r#"job: {1}"#.to_string(),
                r#"name: "police""#.to_string(),
                "cash: 5".to_string(),
                "after".to_string(),
            ]
        );
        c.handle_key(ConsoleKey::Down, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some("police"));
        assert_eq!(c.picked_fold(), Fold::Flat);
        c.handle_key(ConsoleKey::Down, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some("5"));
        c.handle_key(ConsoleKey::Down, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some("after"));
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some("5"));
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some("police"));
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some(r#"{"name":"police"}"#));
        assert_eq!(c.picked_fold(), Fold::Open);
        c.handle_key(ConsoleKey::Enter, plain());
        lift(&mut c);
        assert_eq!(c.picked_fold(), Fold::Closed);
        assert_eq!(
            rows(&mut c, 9),
            vec![
                "before".to_string(),
                r#"me {"job":{"name":"police"},"cash":5}"#.to_string(),
                r#"job: {"name":"police"}"#.to_string(),
                "cash: 5".to_string(),
                "after".to_string(),
            ]
        );
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some(r#"me {"job":{"name":"police"},"cash":5}"#));
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some("before"));
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        assert_eq!(c.picked_text().as_deref(), Some("before"));
        c.run_line("clear");
        lift(&mut c);
        assert_eq!(c.picked(), 0);
        assert!(rows(&mut c, 9).is_empty());
    }

    #[test]
    fn long_object_selection_follows_picked_value_and_clear_resets() {
        let mut c = Console::new();
        c.open();
        lift(&mut c);
        let mut many = String::from("{\"k0\":0");
        for i in 1..50 {
            many.push_str(&format!(",\"k{i}\":{i}"));
        }
        many.push('}');
        c.log(&many);
        lift(&mut c);
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        c.handle_key(ConsoleKey::Enter, plain());
        lift(&mut c);
        for _ in 0..5 {
            c.handle_key(ConsoleKey::Down, ctrl());
            lift(&mut c);
        }
        assert_eq!(c.picked_text().as_deref(), Some("4"));
        let list = c.render(Viewport::new(1920, 1080, 1.0), &Theme::default(), &ApproxMetrics, 0);
        let names: Vec<String> = lit(&list).into_iter().map(|(t, _)| t).collect();
        assert!(names.iter().any(|t| t == "k4: "), "{names:?}");
        assert!(names.iter().any(|t| t == "4"), "{names:?}");
        c.clear();
        lift(&mut c);
        assert_eq!(c.picked(), 0);
        assert!(rows(&mut c, 5).is_empty());
    }

    #[test]
    fn selected_text_copy_cut_paste_and_render_highlight() {
        let mut c = Console::new();
        c.open();
        c.insert_str("hello");
        c.handle_key(ConsoleKey::Left, shift());
        assert_eq!(c.input_edit().selected(), "o");
        assert_eq!(
            c.handle_key(ConsoleKey::Char('c'), ctrl()),
            Some(ConsoleEvent::Copy("o".into()))
        );
        assert_eq!(
            c.handle_key(ConsoleKey::Char('x'), ctrl()),
            Some(ConsoleEvent::Copy("o".into()))
        );
        assert_eq!(c.input(), "hell");
        assert_eq!(c.handle_key(ConsoleKey::Char('v'), ctrl()), Some(ConsoleEvent::Paste));
        c.paste("line\r\nnext\t!");
        assert_eq!(c.input(), "hellline next !");
        c.handle_key(ConsoleKey::Char('a'), ctrl());
        c.handle_key(ConsoleKey::Char('z'), plain());
        assert_eq!(c.input(), "z");
        c.insert_str("ello");
        c.handle_key(ConsoleKey::Char('a'), ctrl());
        let list = c.render(Viewport::new(1920, 1080, 1.0), &Theme::default(), &ApproxMetrics, 0);
        assert!(list.rects().any(|op| matches!(
            op,
            DrawOp::Rect { color, .. }
                if color.r == 0x27 && color.g == 0xD3 && color.b == 0xC3 && color.a > 76 && color.a < 153
        )));
    }

    #[test]
    fn picking_copy_resolves_at_render_and_reports_flash() {
        let mut c = Console::new();
        c.open();
        lift(&mut c);
        c.log("hello");
        lift(&mut c);
        c.handle_key(ConsoleKey::Char('c'), ctrl());
        lift(&mut c);
        assert_eq!(c.take_copied(), None);
        assert!(c.flash_text_for_test().contains("CTRL+UP PICKS A LINE FIRST"));
        c.handle_key(ConsoleKey::Up, ctrl());
        lift(&mut c);
        c.handle_key(ConsoleKey::Char('c'), ctrl());
        lift(&mut c);
        assert_eq!(c.take_copied().as_deref(), Some("hello"));
        assert_eq!(c.take_copied(), None);
        assert_eq!(c.flash_text_for_test(), "COPIED");
        let names: Vec<String> = lit(&c.render(Viewport::new(1920, 1080, 1.0), &Theme::default(), &ApproxMetrics, 100))
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        assert!(names.iter().any(|t| t == "COPIED"));
        let later: Vec<String> = lit(&c.render(Viewport::new(1920, 1080, 1.0), &Theme::default(), &ApproxMetrics, 2000))
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        assert!(later.iter().any(|t| t.starts_with("CTRL+C COPIES")));
    }

    impl Console {
        fn flash_text_for_test(&self) -> String {
            self.flash.clone()
        }
    }

    #[test]
    fn finding_mode_filters_live_and_ctrl_e_cycles_levels() {
        let mut c = Console::new();
        c.open();
        lift(&mut c);
        c.log("shop money");
        c.error("shop boom");
        c.warning("careful");
        lift(&mut c);
        c.handle_key(ConsoleKey::Char('f'), ctrl());
        assert!(c.is_finding());
        assert!(c.is_open());
        for ch in "shop".chars() {
            c.handle_key(ConsoleKey::Char(ch), plain());
        }
        lift(&mut c);
        assert_eq!(c.filter().text, "shop");
        assert_eq!(c.found(), 2);
        assert_eq!(rows(&mut c, 10), vec!["shop money".to_string(), "shop boom".to_string()]);
        let list = c.render(Viewport::new(1920, 1080, 1.0), &Theme::default(), &ApproxMetrics, 0);
        let names: Vec<String> = lit(&list).into_iter().map(|(t, _)| t).collect();
        assert!(names.iter().any(|t| t.contains("\"shop\" · 2 LINES")), "{names:?}");
        assert!(names.iter().any(|t| t == "filter"));
        assert!(names.iter().any(|t| t.starts_with("TYPE TO FILTER")));
        assert_eq!(c.handle_key(ConsoleKey::Enter, plain()), None);
        assert!(!c.is_finding());
        assert!(c.is_open());
        assert_eq!(c.filter().text, "shop");
        lift(&mut c);
        assert_eq!(c.found(), 2);
        c.run_line("help");
        lift(&mut c);
        assert!(c.found() > 2);
        c.handle_key(ConsoleKey::Char('f'), ctrl());
        assert!(c.is_finding());
        assert_eq!(c.handle_key(ConsoleKey::Escape, plain()), None);
        assert!(!c.is_finding());
        assert!(c.is_open());
        assert_eq!(c.filter().text, "");
        assert_eq!(c.filter().level, FilterLevel::All);
        lift(&mut c);
        assert_eq!(c.found(), c.line_count());

        c.handle_key(ConsoleKey::Char('e'), ctrl());
        lift(&mut c);
        assert_eq!(c.filter().level, FilterLevel::Errors);
        assert_eq!(c.found(), 1);
        c.handle_key(ConsoleKey::Char('e'), ctrl());
        lift(&mut c);
        assert_eq!(c.filter().level, FilterLevel::Warnings);
        assert_eq!(c.found(), 2);
        c.handle_key(ConsoleKey::Char('e'), ctrl());
        lift(&mut c);
        assert_eq!(c.filter().level, FilterLevel::All);
        assert_eq!(c.found(), c.line_count());

        c.handle_key(ConsoleKey::Char('f'), ctrl());
        for ch in "money".chars() {
            c.handle_key(ConsoleKey::Char(ch), plain());
        }
        lift(&mut c);
        assert_eq!(c.found(), 1);
        c.handle_key(ConsoleKey::Escape, plain());
        assert!(!c.is_finding());
        assert!(c.is_open());
    }

    #[test]
    fn tab_completes_command_names_and_ctrl_l_clears() {
        let mut c = Console::new();
        c.open();
        for ch in "cl".chars() {
            c.handle_key(ConsoleKey::Char(ch), plain());
        }
        c.handle_key(ConsoleKey::Tab, plain());
        assert_eq!(c.input(), "clear ");
        c.handle_key(ConsoleKey::Tab, plain());
        assert_eq!(c.input(), "clear ");
        c.handle_key(ConsoleKey::Char('a'), ctrl());
        c.handle_key(ConsoleKey::Char('c'), plain());
        c.handle_key(ConsoleKey::Tab, plain());
        assert_eq!(c.input(), "clear");
        c.handle_key(ConsoleKey::Tab, plain());
        assert_eq!(c.input(), "cmdlist");
        c.handle_key(ConsoleKey::Tab, plain());
        assert_eq!(c.input(), "clear");
        c.handle_key(ConsoleKey::Char('a'), ctrl());
        for ch in "say hi".chars() {
            c.handle_key(ConsoleKey::Char(ch), plain());
        }
        c.handle_key(ConsoleKey::Tab, plain());
        assert_eq!(c.input(), "say hi");
        c.handle_key(ConsoleKey::Char('l'), ctrl());
        assert_eq!(c.input(), "say hi");
        for i in 0..30 {
            c.log(&format!("line {i}"));
        }
        c.handle_key(ConsoleKey::Char('l'), ctrl());
        assert!(c.lines().next().is_none());
        c.handle_key(ConsoleKey::PageUp, plain());
        assert_eq!(c.scroll(), PAGE_ROWS);
        c.handle_key(ConsoleKey::PageDown, plain());
        assert_eq!(c.scroll(), 0);
    }

    #[test]
    fn commands_help_filter_say_quit_and_unknown() {
        let mut c = Console::new();
        c.open();
        lift(&mut c);
        c.log("existing");
        assert_eq!(c.run_line("   "), None);
        assert_eq!(c.line_count(), 1);
        c.run_line("help");
        let lines: Vec<ConsoleLine> = c.lines().cloned().collect();
        assert_eq!(lines[1].text, "Console: help clear filter cmdlist say quit");
        assert_eq!(lines[1].kind, ConsoleKind::Output);
        assert_eq!(
            lines[2].text,
            "Tab completes, Up/Down: lines typed before, PgUp/PgDn scroll, Ctrl+L empties, F8 or Esc closes."
        );
        assert!(lines[3].text.starts_with("Ctrl+F filters"));
        c.run_line("HELP filter");
        assert_eq!(
            c.lines().next_back().unwrap().text,
            "filter [errors | warnings] [text] · only the lines with these words; alone, every line (Ctrl+F, Ctrl+E)"
        );
        c.run_line("help plugin");
        let last = c.lines().next_back().unwrap();
        assert_eq!(last.kind, ConsoleKind::Warning);
        assert_eq!(last.text, "no command plugin here: help lists them");
        c.run_line("warp 9");
        let last = c.lines().next_back().unwrap();
        assert_eq!(last.kind, ConsoleKind::Warning);
        assert_eq!(last.text, "no command warp here: help lists them");
        assert_eq!(c.run_line("say hello world"), Some(ConsoleCommand::Say("hello world".into())));
        c.run_line("say");
        assert_eq!(c.lines().next_back().unwrap().text, "say <text>");
        assert_eq!(c.run_line("/quit"), Some(ConsoleCommand::Quit));
        c.run_line("cmdlist");
        assert_eq!(
            c.lines().next_back().unwrap().text,
            "Console: help clear filter cmdlist say quit"
        );
        c.run_line("clear");
        assert!(c.lines().next().is_none());

        c.log("shop ok");
        c.log("shop bad");
        c.error("shop boom");
        lift(&mut c);
        c.run_line("filter errors shop");
        lift(&mut c);
        assert_eq!(c.filter().level, FilterLevel::Errors);
        assert_eq!(c.wanted(), &["shop".to_string()]);
        assert_eq!(c.found(), 1);
        c.run_line("filter");
        lift(&mut c);
        assert!(!c.filter().on());
        assert_eq!(c.found(), 3);
    }

    #[test]
    fn toggle_opens_only_from_closed_and_escape_closes() {
        let mut c = Console::new();
        assert_eq!(c.handle_key(ConsoleKey::Char('a'), plain()), None);
        assert_eq!(c.input(), "");
        assert_eq!(c.handle_key(ConsoleKey::Toggle, plain()), Some(ConsoleEvent::Opened));
        assert!(c.is_open());
        assert_eq!(c.handle_key(ConsoleKey::Toggle, plain()), Some(ConsoleEvent::Closed));
        assert!(!c.is_open());
        assert_eq!(c.handle_key(ConsoleKey::Toggle, plain()), Some(ConsoleEvent::Opened));
        c.insert_str("draft");
        assert_eq!(c.handle_key(ConsoleKey::Escape, plain()), Some(ConsoleEvent::Closed));
        assert!(!c.is_open());
        assert_eq!(c.input(), "");
    }

    #[test]
    fn opened_console_forgets_filter_only_when_finding() {
        let mut c = Console::new();
        c.open();
        lift(&mut c);
        c.log("one");
        c.log("two");
        lift(&mut c);
        c.run_line("filter two");
        lift(&mut c);
        assert_eq!(c.found(), 1);
        c.handle_key(ConsoleKey::Toggle, plain());
        assert!(!c.is_open());
        c.handle_key(ConsoleKey::Toggle, plain());
        assert!(c.is_open());
        lift(&mut c);
        assert_eq!(c.filter().text, "two");
        assert_eq!(c.found(), 1);
        c.handle_key(ConsoleKey::Char('f'), ctrl());
        c.handle_key(ConsoleKey::Backspace, plain());
        c.handle_key(ConsoleKey::Char('f'), ctrl());
        c.handle_key(ConsoleKey::Char('f'), ctrl());
        c.handle_key(ConsoleKey::Escape, plain());
        assert_eq!(c.filter().text, "");
        assert!(c.is_open());
        lift(&mut c);
        assert_eq!(c.found(), 2);
    }

    #[test]
    fn extra_names_join_tab_completion_sorted_and_unique() {
        let mut c = Console::new();
        c.open();
        c.set_extra_names(&[
            "players".to_string(),
            "HELP".to_string(),
            "resmon".to_string(),
            "players".to_string(),
        ]);
        assert_eq!(
            c.command_names(),
            vec![
                "clear".to_string(),
                "cmdlist".to_string(),
                "filter".to_string(),
                "help".to_string(),
                "players".to_string(),
                "quit".to_string(),
                "resmon".to_string(),
                "say".to_string(),
            ]
        );
        for ch in "re".chars() {
            c.handle_key(ConsoleKey::Char(ch), plain());
        }
        c.handle_key(ConsoleKey::Tab, plain());
        assert_eq!(c.input(), "resmon ");
    }
}
