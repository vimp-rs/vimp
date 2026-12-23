use std::collections::VecDeque;

use vimp_ui::draw::{DrawList, Painter, Viewport};
use vimp_ui::metrics::{plain_measure, Metrics};
use vimp_ui::palette::{Align, Font, TextStyle, Theme};
use vimp_ui::text::plain_wrap;

pub const MAX_LINES: usize = 1000;
pub const MAX_HISTORY: usize = 100;
pub const MAX_INPUT_CHARS: usize = 1024;
pub const SCROLL_STEP: usize = 8;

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
    Clear,
    Char(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConsoleEvent {
    Opened,
    Closed,
    Submit(String),
}

#[derive(Debug)]
pub struct Console {
    open: bool,
    lines: VecDeque<ConsoleLine>,
    input: String,
    cursor: usize,
    history: Vec<String>,
    history_pos: Option<usize>,
    draft: String,
    scroll: usize,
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
            lines: VecDeque::new(),
            input: String::new(),
            cursor: 0,
            history: Vec::new(),
            history_pos: None,
            draft: String::new(),
            scroll: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        if !self.open {
            self.open = true;
            self.scroll = 0;
        }
    }

    pub fn close(&mut self) {
        if self.open {
            self.open = false;
            self.input.clear();
            self.cursor = 0;
            self.history_pos = None;
            self.draft.clear();
            self.scroll = 0;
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

    pub fn lines(&self) -> &VecDeque<ConsoleLine> {
        &self.lines
    }

    pub fn input(&self) -> &str {
        &self.input
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn scroll(&self) -> usize {
        self.scroll
    }

    pub fn history(&self) -> &[String] {
        &self.history
    }

    pub fn push_line(&mut self, kind: ConsoleKind, text: &str) {
        for part in text.split('\n') {
            self.lines.push_back(ConsoleLine {
                kind,
                text: part.trim_end_matches('\r').to_string(),
            });
            while self.lines.len() > MAX_LINES {
                self.lines.pop_front();
            }
        }
        self.clamp_scroll();
    }

    pub fn log(&mut self, text: &str) {
        self.push_line(ConsoleKind::Log, text);
    }

    pub fn output(&mut self, text: &str) {
        self.push_line(ConsoleKind::Output, text);
    }

    pub fn error(&mut self, text: &str) {
        self.push_line(ConsoleKind::Error, text);
    }

    pub fn warning(&mut self, text: &str) {
        self.push_line(ConsoleKind::Warning, text);
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.scroll = 0;
    }

    fn max_scroll(&self) -> usize {
        self.lines.len().saturating_sub(1)
    }

    fn clamp_scroll(&mut self) {
        let max = self.max_scroll();
        if self.scroll > max {
            self.scroll = max;
        }
    }

    pub fn scroll_up(&mut self, n: usize) {
        self.scroll = self.scroll.saturating_add(n).min(self.max_scroll());
    }

    pub fn scroll_down(&mut self, n: usize) {
        self.scroll = self.scroll.saturating_sub(n);
    }

    pub fn insert_char(&mut self, ch: char) {
        if !self.open || ch.is_control() {
            return;
        }
        if self.input.chars().count() >= MAX_INPUT_CHARS {
            return;
        }
        self.input.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
        self.history_pos = None;
    }

    pub fn insert_str(&mut self, text: &str) {
        for ch in text.chars() {
            self.insert_char(ch);
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let prev = self.prev_boundary(self.cursor);
        self.input.remove(prev);
        self.cursor = prev;
        self.history_pos = None;
    }

    pub fn delete(&mut self) {
        if self.cursor >= self.input.len() {
            return;
        }
        self.input.remove(self.cursor);
        self.history_pos = None;
    }

    pub fn move_left(&mut self) {
        self.cursor = self.prev_boundary(self.cursor);
    }

    pub fn move_right(&mut self) {
        if self.cursor < self.input.len() {
            self.cursor = self.next_boundary(self.cursor);
        }
    }

    pub fn move_home(&mut self) {
        self.cursor = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor = self.input.len();
    }

    fn prev_boundary(&self, mut i: usize) -> usize {
        i = i.min(self.input.len());
        if i == 0 {
            return 0;
        }
        i -= 1;
        while i > 0 && !self.input.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn next_boundary(&self, mut i: usize) -> usize {
        i = i.min(self.input.len());
        if i < self.input.len() {
            i += 1;
            while i < self.input.len() && !self.input.is_char_boundary(i) {
                i += 1;
            }
        }
        i
    }

    fn set_input(&mut self, text: String) {
        self.input = text;
        self.cursor = self.input.len();
    }

    pub fn history_up(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let next = match self.history_pos {
            None => {
                self.draft = self.input.clone();
                self.history.len() - 1
            }
            Some(0) => 0,
            Some(pos) => pos - 1,
        };
        let line = self.history[next].clone();
        self.history_pos = Some(next);
        self.set_input(line);
    }

    pub fn history_down(&mut self) {
        let Some(pos) = self.history_pos else {
            return;
        };
        if pos + 1 < self.history.len() {
            let line = self.history[pos + 1].clone();
            self.history_pos = Some(pos + 1);
            self.set_input(line);
        } else {
            self.history_pos = None;
            let draft = std::mem::take(&mut self.draft);
            self.set_input(draft);
        }
    }

    pub fn enter(&mut self) -> Option<String> {
        let command = self.input.trim().to_string();
        if command.is_empty() {
            return None;
        }
        self.input.clear();
        self.cursor = 0;
        self.history_pos = None;
        self.draft.clear();
        self.scroll = 0;
        self.push_line(ConsoleKind::Input, &command);
        if self.history.last().map(String::as_str) != Some(command.as_str()) {
            if self.history.len() >= MAX_HISTORY {
                self.history.remove(0);
            }
            self.history.push(command.clone());
        }
        Some(command)
    }

    pub fn handle_key(&mut self, key: ConsoleKey, ctrl: bool) -> Option<ConsoleEvent> {
        if !self.open {
            return match key {
                ConsoleKey::Toggle => {
                    self.open();
                    Some(ConsoleEvent::Opened)
                }
                _ => None,
            };
        }
        match key {
            ConsoleKey::Toggle | ConsoleKey::Escape => {
                self.close();
                Some(ConsoleEvent::Closed)
            }
            ConsoleKey::Enter => self.enter().map(ConsoleEvent::Submit),
            ConsoleKey::Backspace => {
                self.backspace();
                None
            }
            ConsoleKey::Delete => {
                self.delete();
                None
            }
            ConsoleKey::Left => {
                self.move_left();
                None
            }
            ConsoleKey::Right => {
                self.move_right();
                None
            }
            ConsoleKey::Up => {
                self.history_up();
                None
            }
            ConsoleKey::Down => {
                self.history_down();
                None
            }
            ConsoleKey::Home => {
                self.move_home();
                None
            }
            ConsoleKey::End => {
                self.move_end();
                None
            }
            ConsoleKey::PageUp => {
                self.scroll_up(SCROLL_STEP);
                None
            }
            ConsoleKey::PageDown => {
                self.scroll_down(SCROLL_STEP);
                None
            }
            ConsoleKey::Tab => None,
            ConsoleKey::Clear => {
                if ctrl {
                    self.clear();
                }
                None
            }
            ConsoleKey::Char(ch) => {
                if !ctrl {
                    self.insert_char(ch);
                }
                None
            }
        }
    }

    pub fn render(&self, view: Viewport, theme: &Theme, metrics: &dyn Metrics, now: u64) -> DrawList {
        let mut list = DrawList::new(view);
        if !self.open {
            return list;
        }
        let mut p = Painter::new(&mut list, theme, now, metrics);
        let v = p.view;
        let margin = v.u(20.0);
        let panel_w = (v.width as f32 * 0.70)
            .clamp(v.u(420.0), v.u(1180.0))
            .min((v.width as f32 - 2.0 * margin).max(v.u(200.0)));
        let panel_h = (v.height as f32 * 0.48)
            .clamp(v.u(260.0), v.u(620.0))
            .min((v.height as f32 - 2.0 * margin).max(v.u(160.0)));
        let x = ((v.width as f32 - panel_w) / 2.0).round();
        let y = margin;
        let pad = v.u(18.0);
        let inner_w = (panel_w - 2.0 * pad).max(1.0);

        p.rect(x, y, panel_w, panel_h, theme.night0, 0.93);
        p.stripe(x + pad, y + v.u(14.0), v.u(86.0), v.u(6.0), 1.0);
        p.text(
            "CONSOLE",
            x + pad + v.u(100.0),
            y + v.u(7.0),
            TextStyle::new(v.u(22.0).max(12.0), Font::XBold, theme.sand).no_shadow().track(80),
        );
        p.text(
            "F8 CLOSE",
            x + panel_w - pad,
            y + v.u(11.0),
            TextStyle::new(v.u(14.0).max(10.0), Font::Semi, theme.mist)
                .no_shadow()
                .track(100)
                .align(Align::Right),
        );
        p.rect(x + pad, y + v.u(44.0), inner_w, v.u(1.0).max(1.0), theme.night2, 1.0);

        let input_h = v.u(36.0).max(18.0);
        let input_y = y + panel_h - pad - input_h;
        let body_top = y + v.u(54.0);
        let body_bottom = (input_y - v.u(10.0)).max(body_top + v.u(12.0));
        let body_h = body_bottom - body_top;
        let size = v.u(18.0).round().max(11.0);
        let line_h = (size * 1.26).round().max(size);
        let rows_fit = (body_h / line_h).floor().max(1.0) as usize;

        let mut rows: Vec<(ConsoleKind, String)> = Vec::new();
        if !self.lines.is_empty() {
            let total = self.lines.len();
            let start = total - 1 - self.scroll.min(total - 1);
            let wrap_w = (inner_w - v.u(12.0)).max(v.u(40.0));
            let mut idx = start as isize;
            while idx >= 0 && rows.len() < rows_fit {
                let line = &self.lines[idx as usize];
                let wrapped = plain_wrap(metrics, &line.text, size, wrap_w, wrap_w);
                for row in wrapped.into_iter().rev() {
                    if rows.len() >= rows_fit {
                        break;
                    }
                    rows.push((line.kind, row));
                }
                idx -= 1;
            }
            rows.reverse();
        }

        let text_x = x + pad + v.u(8.0);
        if rows.is_empty() {
            p.plain("No log lines yet.", text_x, body_top, size, theme.mist2, 1.0);
        } else {
            let mut ty = body_top;
            for (kind, row) in &rows {
                p.plain(row, text_x, ty, size, kind_colour(theme, *kind), 1.0);
                ty += line_h;
            }
        }

        p.rect(x + pad, input_y, inner_w, input_h, theme.night2, 0.95);
        let prompt_w = v.u(28.0);
        p.rect(x + pad, input_y, prompt_w, input_h, theme.aqua, 0.18);
        let input_size = v.u(19.0).round().max(12.0);
        p.text(
            ">",
            x + pad + prompt_w / 2.0,
            input_y + (input_h - input_size * 1.2) / 2.0,
            TextStyle::new(input_size, Font::Bold, theme.aqua).no_shadow().align(Align::Center),
        );
        let input_left = x + pad + prompt_w + v.u(10.0);
        let right_pad = if self.scroll > 0 { v.u(140.0) } else { v.u(10.0) };
        let room = (x + pad + inner_w - right_pad - input_left).max(v.u(20.0));
        let mut from = 0usize;
        if plain_measure(metrics, &self.input, input_size) > room {
            let mut found = self.input.len();
            for (i, _) in self.input.char_indices().skip(1) {
                if plain_measure(metrics, &self.input[i..], input_size) <= room {
                    found = i;
                    break;
                }
            }
            from = found;
        }
        let input_y_text = input_y + (input_h - input_size * 1.2) / 2.0;
        if from < self.input.len() {
            p.plain(&self.input[from..], input_left, input_y_text, input_size, theme.sand, 1.0);
        }
        if (now / 530).is_multiple_of(2) {
            let upto = self.cursor.clamp(from, self.input.len());
            let caret_off = plain_measure(metrics, &self.input[from..upto], input_size);
            let caret_x = (input_left + caret_off).min(input_left + room);
            p.rect(
                caret_x,
                input_y + v.u(7.0),
                v.u(2.0).max(1.0),
                input_h - v.u(14.0),
                theme.aqua,
                1.0,
            );
        }
        if self.scroll > 0 {
            let label = format!("SCROLL -{}", self.scroll);
            p.text(
                &label,
                x + pad + inner_w - v.u(10.0),
                input_y + (input_h - v.u(14.0) * 1.2) / 2.0,
                TextStyle::new(v.u(14.0).max(10.0), Font::Semi, theme.warn)
                    .no_shadow()
                    .track(60)
                    .align(Align::Right),
            );
        }
        list
    }
}

fn kind_colour(theme: &Theme, kind: ConsoleKind) -> u32 {
    match kind {
        ConsoleKind::Log => theme.mist,
        ConsoleKind::Output => theme.sand,
        ConsoleKind::Input => theme.aqua,
        ConsoleKind::Error => theme.danger,
        ConsoleKind::Warning => theme.warn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_ui::draw::DrawOp;
    use vimp_ui::metrics::ApproxMetrics;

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
        c.move_left();
        c.move_left();
        assert_eq!(c.cursor(), 2);
        c.backspace();
        assert_eq!(c.input(), "a\u{00e9}d");
        assert_eq!(c.cursor(), 1);
        c.delete();
        assert_eq!(c.input(), "ad");
        assert_eq!(c.cursor(), 1);
        c.move_home();
        assert_eq!(c.cursor(), 0);
        c.move_left();
        assert_eq!(c.cursor(), 0);
        c.insert_char('>');
        c.move_end();
        c.insert_char('!');
        assert_eq!(c.input(), ">ad!");
        assert_eq!(c.cursor(), 4);
        c.move_left();
        c.move_right();
        assert_eq!(c.cursor(), 4);
        c.insert_str(" ");
        c.insert_char('\n');
        assert_eq!(c.input(), ">ad! ");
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
    fn enter_submits_trims_records_history_and_clears() {
        let mut c = Console::new();
        c.open();
        c.insert_str("   ");
        assert_eq!(c.enter(), None);
        c.insert_str("  hello world  ");
        assert_eq!(c.enter().as_deref(), Some("hello world"));
        assert_eq!(c.input(), "");
        assert_eq!(c.cursor(), 0);
        assert_eq!(c.lines().len(), 1);
        assert_eq!(c.lines()[0].kind, ConsoleKind::Input);
        assert_eq!(c.lines()[0].text, "hello world");
        c.insert_str("hello world");
        assert_eq!(c.enter().as_deref(), Some("hello world"));
        assert_eq!(c.history().len(), 1);
        c.insert_str("second");
        c.enter();
        assert_eq!(c.history(), &["hello world".to_string(), "second".to_string()]);
    }

    #[test]
    fn history_browses_and_restores_draft() {
        let mut c = Console::new();
        c.open();
        for cmd in ["one", "two", "three"] {
            c.insert_str(cmd);
            c.enter();
        }
        c.insert_str("dra");
        c.insert_char('f');
        c.insert_char('t');
        c.history_up();
        assert_eq!(c.input(), "three");
        assert_eq!(c.cursor(), 5);
        c.history_up();
        assert_eq!(c.input(), "two");
        c.history_up();
        assert_eq!(c.input(), "one");
        c.history_up();
        assert_eq!(c.input(), "one");
        c.history_down();
        assert_eq!(c.input(), "two");
        c.history_down();
        assert_eq!(c.input(), "three");
        c.history_down();
        assert_eq!(c.input(), "draft");
        assert_eq!(c.cursor(), 5);
        c.history_down();
        assert_eq!(c.input(), "draft");
        c.history_up();
        c.insert_char('x');
        assert_eq!(c.input(), "threex");
        c.history_down();
        assert_eq!(c.input(), "threex");
    }

    #[test]
    fn lines_split_cap_and_scroll() {
        let mut c = Console::new();
        c.open();
        c.push_line(ConsoleKind::Log, "a\nb\r");
        assert_eq!(c.lines().len(), 2);
        assert_eq!(c.lines()[1].text, "b");
        for i in 0..(MAX_LINES + 20) {
            c.push_line(ConsoleKind::Output, &format!("line {i}"));
        }
        assert_eq!(c.lines().len(), MAX_LINES);
        assert_eq!(c.lines().back().unwrap().text, format!("line {}", MAX_LINES + 19));
        assert_eq!(c.scroll(), 0);
        c.scroll_up(5);
        assert_eq!(c.scroll(), 5);
        c.scroll_up(MAX_LINES * 2);
        assert_eq!(c.scroll(), MAX_LINES - 1);
        c.scroll_down(3);
        assert_eq!(c.scroll(), MAX_LINES - 4);
        c.push_line(ConsoleKind::Warning, "still here");
        assert!(c.scroll() < MAX_LINES);
        c.clear();
        assert!(c.lines().is_empty());
        assert_eq!(c.scroll(), 0);
    }

    #[test]
    fn closed_console_renders_nothing() {
        let c = Console::new();
        let list = c.render(Viewport::default(), &Theme::default(), &ApproxMetrics, 0);
        assert!(list.is_empty());
    }

    #[test]
    fn open_console_draws_panel_header_lines_and_caret() {
        let mut c = Console::new();
        c.open();
        c.log("hello log");
        c.error("boom");
        c.warning("careful");
        c.output("answer");
        c.insert_str("say hi");
        let theme = Theme::default();
        let view = Viewport::new(1920, 1080, 1.0);
        let list = c.render(view, &theme, &ApproxMetrics, 0);
        assert!(!list.is_empty());
        let texts: Vec<&str> = list
            .texts()
            .filter_map(|op| match op {
                DrawOp::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"CONSOLE"));
        assert!(texts.contains(&"F8 CLOSE"));
        assert!(texts.contains(&"hello log"));
        assert!(texts.contains(&"boom"));
        assert!(texts.contains(&"careful"));
        assert!(texts.contains(&"answer"));
        assert!(texts.contains(&"say hi"));
        assert!(texts.contains(&">"));
        let color_of = |needle: &str| {
            list.texts().find_map(|op| match op {
                DrawOp::Text { text, color, .. }
                    if text == needle && (color.r != 0 || color.g != 0 || color.b != 0) =>
                {
                    Some(*color)
                }
                _ => None,
            })
        };
        assert_eq!(color_of("boom").unwrap().r, 0xFF);
        assert_eq!(color_of("boom").unwrap().g, 0x5A);
        assert_eq!(color_of("careful").unwrap().r, 0xFF);
        assert_eq!(color_of("careful").unwrap().g, 0xC2);
    }

    #[test]
    fn scroll_indicator_and_empty_state_render() {
        let mut c = Console::new();
        c.open();
        let empty = c.render(Viewport::default(), &Theme::default(), &ApproxMetrics, 0);
        assert!(empty.texts().any(|op| matches!(op, DrawOp::Text { text, .. } if text == "No log lines yet.")));
        for i in 0..40 {
            c.log(&format!("line {i}"));
        }
        c.scroll_up(SCROLL_STEP);
        let list = c.render(Viewport::default(), &Theme::default(), &ApproxMetrics, 0);
        assert!(list.texts().any(|op| matches!(op, DrawOp::Text { text, .. } if text == "SCROLL -8")));
        assert!(list.texts().any(|op| matches!(op, DrawOp::Text { text, .. } if text == "line 31")));
        assert!(!list.texts().any(|op| matches!(op, DrawOp::Text { text, .. } if text == "line 39")));
        assert!(!list.texts().any(|op| matches!(op, DrawOp::Text { text, .. } if text == "line 0")));
        let lit = c.render(Viewport::default(), &Theme::default(), &ApproxMetrics, 0);
        let dark = c.render(Viewport::default(), &Theme::default(), &ApproxMetrics, 530);
        let caret_count = |list: &DrawList| {
            list.rects()
                .filter(|op| matches!(op, DrawOp::Rect { w, h, .. } if *w <= 2.0 && *h > 10.0))
                .count()
        };
        assert_eq!(caret_count(&lit), 1);
        assert_eq!(caret_count(&dark), 0);
    }

    #[test]
    fn long_input_scrolls_to_keep_caret_visible() {
        let mut c = Console::new();
        c.open();
        let long = "abcdefghijklmnopqrstuvwxyz0123456789".repeat(8);
        c.insert_str(&long);
        let view = Viewport::new(960, 540, 1.0);
        let list = c.render(view, &Theme::default(), &ApproxMetrics, 0);
        let drawn: Vec<&str> = list
            .texts()
            .filter_map(|op| match op {
                DrawOp::Text { text, color, .. }
                    if !matches!(text.as_str(), "CONSOLE" | "F8 CLOSE" | ">")
                        && (color.r != 0 || color.g != 0 || color.b != 0) =>
                {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(drawn.len(), 2, "{drawn:?}");
        let tail = drawn.last().unwrap();
        assert!(long.ends_with(tail));
        assert!(tail.len() < long.len());
    }

    #[test]
    fn toggle_opens_only_from_closed_and_escape_closes() {
        let mut c = Console::new();
        assert_eq!(c.handle_key(ConsoleKey::Char('a'), false), None);
        assert_eq!(c.input(), "");
        assert_eq!(c.handle_key(ConsoleKey::Toggle, false), Some(ConsoleEvent::Opened));
        assert!(c.is_open());
        assert_eq!(c.handle_key(ConsoleKey::Toggle, false), Some(ConsoleEvent::Closed));
        assert!(!c.is_open());
        assert_eq!(c.handle_key(ConsoleKey::Toggle, false), Some(ConsoleEvent::Opened));
        c.insert_str("draft");
        assert_eq!(c.handle_key(ConsoleKey::Escape, false), Some(ConsoleEvent::Closed));
        assert!(!c.is_open());
        assert_eq!(c.input(), "");
    }

    #[test]
    fn key_events_drive_editing_history_and_submit() {
        let mut c = Console::new();
        c.open();
        for ch in "clear".chars() {
            assert_eq!(c.handle_key(ConsoleKey::Char(ch), false), None);
        }
        assert_eq!(c.handle_key(ConsoleKey::Char('x'), true), None);
        assert_eq!(c.input(), "clear");
        c.handle_key(ConsoleKey::Left, false);
        c.handle_key(ConsoleKey::Backspace, false);
        assert_eq!(c.input(), "cler");
        c.handle_key(ConsoleKey::Right, false);
        c.handle_key(ConsoleKey::End, false);
        c.handle_key(ConsoleKey::Home, false);
        c.handle_key(ConsoleKey::Delete, false);
        assert_eq!(c.input(), "ler");
        c.handle_key(ConsoleKey::End, false);
        assert_eq!(c.handle_key(ConsoleKey::Enter, false), Some(ConsoleEvent::Submit("ler".into())));
        assert_eq!(c.input(), "");
        assert_eq!(c.handle_key(ConsoleKey::Enter, false), None);
        c.insert_str("second");
        c.handle_key(ConsoleKey::Enter, false);
        c.handle_key(ConsoleKey::Up, false);
        assert_eq!(c.input(), "second");
        c.handle_key(ConsoleKey::Up, false);
        assert_eq!(c.input(), "ler");
        c.handle_key(ConsoleKey::Down, false);
        assert_eq!(c.input(), "second");
        c.handle_key(ConsoleKey::Down, false);
        assert_eq!(c.input(), "");
    }

    #[test]
    fn page_keys_scroll_and_ctrl_l_clears_the_log() {
        let mut c = Console::new();
        c.open();
        for i in 0..40 {
            c.log(&format!("line {i}"));
        }
        c.handle_key(ConsoleKey::PageUp, false);
        assert_eq!(c.scroll(), SCROLL_STEP);
        c.handle_key(ConsoleKey::PageUp, false);
        assert_eq!(c.scroll(), SCROLL_STEP * 2);
        c.handle_key(ConsoleKey::PageDown, false);
        assert_eq!(c.scroll(), SCROLL_STEP);
        c.handle_key(ConsoleKey::PageDown, false);
        assert_eq!(c.scroll(), 0);
        c.scroll_up(5);
        c.handle_key(ConsoleKey::Clear, false);
        assert_eq!(c.lines().len(), 40);
        c.handle_key(ConsoleKey::Clear, true);
        assert!(c.lines().is_empty());
        assert_eq!(c.scroll(), 0);
        c.handle_key(ConsoleKey::Tab, false);
        assert!(c.is_open());
    }
}
