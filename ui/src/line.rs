pub fn char_count(s: &str) -> usize {
    s.chars().count()
}

pub fn prev_char(s: &str, i: usize) -> usize {
    if i == 0 {
        return 0;
    }
    let mut i = i.min(s.len()) - 1;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn next_char(s: &str, i: usize) -> usize {
    if i >= s.len() {
        return s.len();
    }
    let mut i = i + 1;
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

pub fn prev_word(s: &str, i: usize) -> usize {
    let bytes = s.as_bytes();
    let mut i = i.min(s.len());
    while i > 0 && bytes[prev_char(s, i)] == b' ' {
        i = prev_char(s, i);
    }
    while i > 0 && bytes[prev_char(s, i)] != b' ' {
        i = prev_char(s, i);
    }
    i
}

pub fn next_word(s: &str, i: usize) -> usize {
    let bytes = s.as_bytes();
    let mut i = i.min(s.len());
    while i < s.len() && bytes[i] == b' ' {
        i = next_char(s, i);
    }
    while i < s.len() && bytes[i] != b' ' {
        i = next_char(s, i);
    }
    i
}

pub fn clean_paste(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        let mapped = match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                ' '
            }
            '\n' | '\t' => ' ',
            c if (c as u32) < 0x20 || c == '\x7f' => continue,
            c => c,
        };
        out.push(mapped);
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineEdit {
    text: String,
    cur: usize,
    anchor: Option<usize>,
}

impl LineEdit {
    pub fn new() -> Self {
        LineEdit::default()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cur
    }

    pub fn has_selection(&self) -> bool {
        matches!(self.anchor, Some(anchor) if anchor != self.cur)
    }

    pub fn sel_lo(&self) -> usize {
        match self.anchor {
            Some(anchor) if anchor != self.cur => anchor.min(self.cur),
            _ => self.cur,
        }
    }

    pub fn sel_hi(&self) -> usize {
        match self.anchor {
            Some(anchor) if anchor != self.cur => anchor.max(self.cur),
            _ => self.cur,
        }
    }

    pub fn selected(&self) -> String {
        if self.has_selection() {
            self.text[self.sel_lo()..self.sel_hi()].to_string()
        } else {
            String::new()
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cur = 0;
        self.anchor = None;
    }

    pub fn set(&mut self, s: &str) {
        self.text.clear();
        self.text.push_str(s);
        self.cur = self.text.len();
        self.anchor = None;
    }

    fn move_to(&mut self, to: usize, shift: bool) {
        if shift {
            if self.anchor.is_none() {
                self.anchor = Some(self.cur);
            }
        } else {
            self.anchor = None;
        }
        self.cur = to.min(self.text.len());
        if self.anchor == Some(self.cur) {
            self.anchor = None;
        }
    }

    pub fn left(&mut self, shift: bool, word: bool) {
        if !shift && self.has_selection() && !word {
            let lo = self.sel_lo();
            self.move_to(lo, false);
            return;
        }
        let to = if word {
            prev_word(&self.text, self.cur)
        } else {
            prev_char(&self.text, self.cur)
        };
        self.move_to(to, shift);
    }

    pub fn right(&mut self, shift: bool, word: bool) {
        if !shift && self.has_selection() && !word {
            let hi = self.sel_hi();
            self.move_to(hi, false);
            return;
        }
        let to = if word {
            next_word(&self.text, self.cur)
        } else {
            next_char(&self.text, self.cur)
        };
        self.move_to(to, shift);
    }

    pub fn home(&mut self, shift: bool) {
        self.move_to(0, shift);
    }

    pub fn end(&mut self, shift: bool) {
        let len = self.text.len();
        self.move_to(len, shift);
    }

    pub fn select_all(&mut self) {
        if self.text.is_empty() {
            return;
        }
        self.anchor = Some(0);
        self.cur = self.text.len();
    }

    pub fn erase_selection(&mut self) -> bool {
        if !self.has_selection() {
            self.anchor = None;
            return false;
        }
        let lo = self.sel_lo();
        let hi = self.sel_hi();
        self.text.replace_range(lo..hi, "");
        self.cur = lo;
        self.anchor = None;
        true
    }

    pub fn backspace(&mut self, word: bool) {
        if self.erase_selection() {
            return;
        }
        let from = if word {
            prev_word(&self.text, self.cur)
        } else {
            prev_char(&self.text, self.cur)
        };
        self.text.replace_range(from..self.cur, "");
        self.cur = from;
    }

    pub fn del(&mut self, word: bool) {
        if self.erase_selection() {
            return;
        }
        let to = if word {
            next_word(&self.text, self.cur)
        } else {
            next_char(&self.text, self.cur)
        };
        self.text.replace_range(self.cur..to, "");
    }

    pub fn insert(&mut self, raw: &str, max_chars: usize) -> usize {
        self.erase_selection();
        let s = clean_paste(raw);
        let have = char_count(&self.text);
        let mut end = 0usize;
        let mut n = 0usize;
        for (idx, ch) in s.char_indices() {
            if have + n >= max_chars {
                break;
            }
            n += 1;
            end = idx + ch.len_utf8();
        }
        self.text.insert_str(self.cur, &s[..end]);
        self.cur += end;
        n
    }

    pub fn insert_char(&mut self, ch: char, max_chars: usize) -> bool {
        if ch.is_control() {
            return false;
        }
        self.erase_selection();
        if char_count(&self.text) >= max_chars {
            return false;
        }
        self.text.insert(self.cur, ch);
        self.cur += ch.len_utf8();
        true
    }
}

const HISTORY_MAX: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    items: Vec<String>,
    at: Option<usize>,
    draft: String,
}

impl History {
    pub fn new() -> Self {
        History::default()
    }

    pub fn items(&self) -> &[String] {
        &self.items
    }

    pub fn push(&mut self, s: &str) {
        self.at = None;
        self.draft.clear();
        if s.is_empty() {
            return;
        }
        if self.items.last().is_some_and(|last| last == s) {
            return;
        }
        self.items.push(s.to_string());
        if self.items.len() > HISTORY_MAX {
            self.items.remove(0);
        }
    }

    pub fn up(&mut self, line: &mut LineEdit) -> bool {
        if self.items.is_empty() {
            return false;
        }
        match self.at {
            None => {
                self.draft = line.text().to_string();
                self.at = Some(self.items.len() - 1);
            }
            Some(0) => return false,
            Some(at) => self.at = Some(at - 1),
        }
        line.set(&self.items[self.at.unwrap()]);
        true
    }

    pub fn down(&mut self, line: &mut LineEdit) -> bool {
        let Some(at) = self.at else { return false };
        if at + 1 < self.items.len() {
            self.at = Some(at + 1);
            line.set(&self.items[at + 1]);
        } else {
            self.at = None;
            line.set(&self.draft);
            self.draft.clear();
        }
        true
    }

    pub fn reset(&mut self) {
        self.at = None;
        self.draft.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_in_the_middle_and_deleting_at_the_ends() {
        let mut l = LineEdit::new();
        l.insert("hola", 150);
        l.left(false, false);
        l.left(false, false);
        l.insert("XY", 150);
        assert_eq!(l.text(), "hoXYla");
        assert_eq!(l.cursor(), 4);
        l.home(false);
        l.del(false);
        assert_eq!(l.text(), "oXYla");
        assert_eq!(l.cursor(), 0);
        l.end(false);
        l.backspace(false);
        assert_eq!(l.text(), "oXYl");
        assert_eq!(l.cursor(), 4);
    }

    #[test]
    fn the_cursor_steps_over_whole_characters() {
        let mut l = LineEdit::new();
        l.set("a\u{00e9}o \u{00fc}c");
        assert_eq!(char_count(l.text()), 6);
        assert_eq!(l.text().len(), 8);
        l.end(false);
        l.left(false, false);
        assert_eq!(l.cursor(), 7);
        l.left(false, false);
        assert_eq!(l.cursor(), 5);
        l.left(false, false);
        l.left(false, false);
        l.left(false, false);
        l.left(false, false);
        assert_eq!(l.cursor(), 0);
        l.right(false, false);
        l.right(false, false);
        assert_eq!(l.cursor(), 3);
        l.backspace(false);
        assert_eq!(l.text(), "ao \u{00fc}c");
        assert_eq!(l.cursor(), 1);
    }

    #[test]
    fn words_move_and_erase_whole_runs() {
        let mut l = LineEdit::new();
        l.set("meet at the port");
        l.left(false, true);
        assert_eq!(l.cursor(), 12);
        l.left(false, true);
        assert_eq!(l.cursor(), 8);
        l.right(false, true);
        assert_eq!(l.cursor(), 11);
        l.end(false);
        l.backspace(true);
        assert_eq!(l.text(), "meet at the ");
        assert_eq!(l.cursor(), 12);
        l.home(false);
        l.del(true);
        assert_eq!(l.text(), " at the ");
    }

    #[test]
    fn selection_replaces_erases_and_moves_like_a_text_field() {
        let mut l = LineEdit::new();
        l.set("one two three");
        l.left(true, true);
        assert!(l.has_selection());
        assert_eq!(l.selected(), "three");
        l.insert("four", 150);
        assert_eq!(l.text(), "one two four");
        assert!(!l.has_selection());
        l.select_all();
        assert_eq!(l.selected(), "one two four");
        l.left(false, false);
        assert!(!l.has_selection());
        assert_eq!(l.cursor(), 0);
        l.right(true, false);
        l.right(true, false);
        l.left(true, false);
        assert_eq!(l.selected(), "o");
        l.backspace(false);
        assert_eq!(l.text(), "ne two four");
        assert_eq!(l.cursor(), 0);
        l.end(true);
        l.home(true);
        assert!(!l.has_selection());
    }

    #[test]
    fn insert_cleans_paste_and_caps_characters() {
        let mut l = LineEdit::new();
        l.set("abc");
        let n = l.insert("defgh", 5);
        assert_eq!(n, 2);
        assert_eq!(l.text(), "abcde");
        l.select_all();
        l.insert("x\r\ny\tz\u{0001}", 150);
        assert_eq!(l.text(), "x y z");
        assert_eq!(clean_paste("\r"), " ");
        assert_eq!(clean_paste("\r\n"), " ");
        assert_eq!(clean_paste("a\rb"), "a b");
        assert_eq!(clean_paste("a\u{7f}b"), "ab");
        assert_eq!(clean_paste("\u{20ac}!"), "\u{20ac}!");
        let mut l = LineEdit::new();
        l.set("ab\u{00e9}");
        l.home(false);
        let added = l.insert("one\r\ntwo\tthree\u{0001}", 8);
        assert_eq!(added, 5);
        assert_eq!(l.text(), "one tab\u{00e9}");
        assert_eq!(char_count(l.text()), 8);
    }

    #[test]
    fn history_walks_back_and_forth_and_keeps_the_draft() {
        let mut h = History::new();
        let mut l = LineEdit::new();
        assert!(!h.up(&mut l));
        h.push("one");
        h.push("one");
        h.push("two");
        l.set("draft");
        assert!(h.up(&mut l));
        assert_eq!(l.text(), "two");
        assert!(h.up(&mut l));
        assert_eq!(l.text(), "one");
        assert!(!h.up(&mut l));
        assert_eq!(l.text(), "one");
        assert!(h.down(&mut l));
        assert_eq!(l.text(), "two");
        assert!(h.down(&mut l));
        assert_eq!(l.text(), "draft");
        assert!(!h.down(&mut l));
        l.set("again");
        h.push("three");
        assert!(h.up(&mut l));
        assert_eq!(l.text(), "three");
        h.reset();
        assert!(h.up(&mut l));
        assert_eq!(l.text(), "three");
        for i in 0..60 {
            h.push(&format!("line {i}"));
        }
        assert_eq!(h.items().len(), 50);
        assert_eq!(h.items()[0], "line 10");
    }
}
