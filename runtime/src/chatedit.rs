pub const K_NONE: usize = usize::MAX;

pub fn cont(c: u8) -> bool {
    (c & 0xC0) == 0x80
}

pub fn count(s: &[u8]) -> usize {
    s.iter().filter(|&&c| !cont(c)).count()
}

pub fn prev_char(s: &[u8], i: usize) -> usize {
    if i == 0 {
        return 0;
    }
    let mut i = i - 1;
    while i > 0 && cont(s[i]) {
        i -= 1;
    }
    i
}

pub fn next_char(s: &[u8], i: usize) -> usize {
    if i >= s.len() {
        return s.len();
    }
    let mut i = i + 1;
    while i < s.len() && cont(s[i]) {
        i += 1;
    }
    i
}

pub fn prev_word(s: &[u8], i: usize) -> usize {
    let mut i = i;
    while i > 0 && s[prev_char(s, i)] == b' ' {
        i = prev_char(s, i);
    }
    while i > 0 && s[prev_char(s, i)] != b' ' {
        i = prev_char(s, i);
    }
    i
}

pub fn next_word(s: &[u8], i: usize) -> usize {
    let mut i = i;
    while i < s.len() && s[i] == b' ' {
        i = next_char(s, i);
    }
    while i < s.len() && s[i] != b' ' {
        i = next_char(s, i);
    }
    i
}

pub fn clean(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0usize;
    while i < input.len() {
        let mut c = input[i];
        if c == b'\r' {
            if i + 1 < input.len() && input[i + 1] == b'\n' {
                i += 1;
                continue;
            }
            c = b' ';
        }
        if c == b'\n' || c == b'\t' {
            c = b' ';
        }
        if c >= 0x20 && c != 0x7F {
            out.push(c);
        }
        i += 1;
    }
    let mut at = out.len();
    while at > 0 && cont(out[at - 1]) {
        at -= 1;
    }
    if at > 0 {
        let lead = out[at - 1];
        let want = if lead >= 0xF0 {
            4
        } else if lead >= 0xE0 {
            3
        } else if lead >= 0xC0 {
            2
        } else {
            1
        };
        if out.len() - (at - 1) < want {
            out.truncate(at - 1);
        }
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    pub text: Vec<u8>,
    pub cur: usize,
    pub anchor: usize,
}

impl Line {
    pub fn new() -> Self {
        Line { text: Vec::new(), cur: 0, anchor: K_NONE }
    }

    pub fn has_sel(&self) -> bool {
        self.anchor != K_NONE && self.anchor != self.cur
    }

    pub fn sel_lo(&self) -> usize {
        if self.has_sel() {
            self.anchor.min(self.cur)
        } else {
            self.cur
        }
    }

    pub fn sel_hi(&self) -> usize {
        if self.has_sel() {
            self.anchor.max(self.cur)
        } else {
            self.cur
        }
    }

    pub fn selected(&self) -> &[u8] {
        if self.has_sel() {
            &self.text[self.sel_lo()..self.sel_hi()]
        } else {
            &[]
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cur = 0;
        self.anchor = K_NONE;
    }

    pub fn set(&mut self, s: &[u8]) {
        self.text = s.to_vec();
        self.cur = self.text.len();
        self.anchor = K_NONE;
    }

    pub fn move_to(&mut self, to: usize, shift: bool) {
        if shift {
            if self.anchor == K_NONE {
                self.anchor = self.cur;
            }
        } else {
            self.anchor = K_NONE;
        }
        self.cur = to.min(self.text.len());
        if self.anchor == self.cur {
            self.anchor = K_NONE;
        }
    }

    pub fn left(&mut self, shift: bool, word: bool) {
        if !shift && self.has_sel() && !word {
            let lo = self.sel_lo();
            self.move_to(lo, false);
            return;
        }
        let to = if word { prev_word(&self.text, self.cur) } else { prev_char(&self.text, self.cur) };
        self.move_to(to, shift);
    }

    pub fn right(&mut self, shift: bool, word: bool) {
        if !shift && self.has_sel() && !word {
            let hi = self.sel_hi();
            self.move_to(hi, false);
            return;
        }
        let to = if word { next_word(&self.text, self.cur) } else { next_char(&self.text, self.cur) };
        self.move_to(to, shift);
    }

    pub fn home(&mut self, shift: bool) {
        self.move_to(0, shift);
    }

    pub fn end(&mut self, shift: bool) {
        let n = self.text.len();
        self.move_to(n, shift);
    }

    pub fn select_all(&mut self) {
        if self.text.is_empty() {
            return;
        }
        self.anchor = 0;
        self.cur = self.text.len();
    }

    pub fn erase_sel(&mut self) -> bool {
        if !self.has_sel() {
            self.anchor = K_NONE;
            return false;
        }
        let lo = self.sel_lo();
        let hi = self.sel_hi();
        self.text.drain(lo..hi);
        self.cur = lo;
        self.anchor = K_NONE;
        true
    }

    pub fn backspace(&mut self, word: bool) {
        if self.erase_sel() {
            return;
        }
        let from = if word { prev_word(&self.text, self.cur) } else { prev_char(&self.text, self.cur) };
        self.text.drain(from..self.cur);
        self.cur = from;
    }

    pub fn del(&mut self, word: bool) {
        if self.erase_sel() {
            return;
        }
        let to = if word { next_word(&self.text, self.cur) } else { next_char(&self.text, self.cur) };
        self.text.drain(self.cur..to);
    }

    pub fn insert(&mut self, raw: &[u8], max_chars: usize) -> usize {
        self.erase_sel();
        let s = clean(raw);
        let have = count(&self.text);
        let mut n = 0usize;
        let mut end = 0usize;
        while end < s.len() && have + n < max_chars {
            end = next_char(&s, end);
            n += 1;
        }
        let cur = self.cur.min(self.text.len());
        let tail = s[..end].to_vec();
        self.text.splice(cur..cur, tail);
        self.cur = cur + end;
        n
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    pub items: Vec<Vec<u8>>,
    pub max: usize,
    pub at: usize,
    pub draft: Vec<u8>,
}

impl Default for History {
    fn default() -> Self {
        History { items: Vec::new(), max: 50, at: K_NONE, draft: Vec::new() }
    }
}

impl History {
    pub fn push(&mut self, s: &[u8]) {
        self.at = K_NONE;
        self.draft.clear();
        if s.is_empty() {
            return;
        }
        if self.items.last().map(|v| v.as_slice()) == Some(s) {
            return;
        }
        self.items.push(s.to_vec());
        if self.items.len() > self.max {
            self.items.remove(0);
        }
    }

    pub fn up(&mut self, l: &mut Line) -> bool {
        if self.items.is_empty() {
            return false;
        }
        if self.at == K_NONE {
            self.draft = l.text.clone();
            self.at = self.items.len() - 1;
        } else if self.at == 0 {
            return false;
        } else {
            self.at -= 1;
        }
        l.set(&self.items[self.at]);
        true
    }

    pub fn down(&mut self, l: &mut Line) -> bool {
        if self.at == K_NONE {
            return false;
        }
        if self.at + 1 < self.items.len() {
            self.at += 1;
            l.set(&self.items[self.at]);
        } else {
            self.at = K_NONE;
            let d = self.draft.clone();
            l.set(&d);
            self.draft.clear();
        }
        true
    }

    pub fn reset(&mut self) {
        self.at = K_NONE;
        self.draft.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_cursor_and_selection() {
        let mut l = Line::new();
        l.insert(b"hola", 150);
        l.left(false, false);
        l.left(false, false);
        l.insert(b"XY", 150);
        assert!(l.text == b"hoXYla" && l.cur == 4);
        l.home(false);
        l.del(false);
        assert!(l.text == b"oXYla" && l.cur == 0);
        l.end(false);
        l.backspace(false);
        assert!(l.text == b"oXYl" && l.cur == 4);

        let mut l = Line::new();
        l.insert(b"a\xC2\xA2o \xC2\xA2", 150);
        assert!(count(&l.text) == 5 && l.text.len() == 7);
        l.left(false, false);
        assert_eq!(l.cur, 5);
        l.left(false, false);
        l.left(false, false);
        l.left(false, false);
        assert_eq!(l.cur, 1);
        l.backspace(false);
        assert!(l.text == b"\xC2\xA2o \xC2\xA2" && l.cur == 0);

        let mut l = Line::new();
        l.insert(b"meet at the port", 150);
        l.left(false, true);
        assert_eq!(l.cur, 12);
        l.left(false, true);
        assert_eq!(l.cur, 8);
        l.right(false, true);
        assert_eq!(l.cur, 11);
        l.end(false);
        l.backspace(true);
        assert!(l.text == b"meet at the " && l.cur == 12);
        l.home(false);
        l.del(true);
        assert_eq!(l.text, b" at the ");

        let mut l = Line::new();
        l.insert(b"one two three", 150);
        l.left(true, true);
        assert!(l.has_sel() && l.selected() == b"three");
        l.insert(b"four", 150);
        assert!(l.text == b"one two four" && !l.has_sel());
        l.select_all();
        assert_eq!(l.selected(), b"one two four");
        l.left(false, false);
        assert!(!l.has_sel() && l.cur == 0);
        l.right(true, false);
        l.right(true, false);
        l.left(true, false);
        assert_eq!(l.selected(), b"o");
        l.backspace(false);
        assert!(l.text == b"ne two four" && l.cur == 0);
        l.end(true);
        l.home(true);
        assert!(!l.has_sel());
    }

    #[test]
    fn paste_limits_cleaning_and_history() {
        let mut l = Line::new();
        l.insert(b"abc", 5);
        let n = l.insert(b"defgh", 5);
        assert!(n == 2 && l.text == b"abcde");
        l.select_all();
        l.insert(b"x\r\ny\tz\x01", 150);
        assert_eq!(l.text, b"x y z");
        assert_eq!(clean(b"ab\xC3"), b"ab");
        assert_eq!(clean(b"\xE2\x82\xAC!"), b"\xE2\x82\xAC!");

        let mut l = Line::new();
        let mut h = History::default();
        h.push(b"first");
        h.push(b"second");
        h.push(b"second");
        assert_eq!(h.items.len(), 2);
        l.insert(b"draft", 150);
        assert!(h.up(&mut l) && l.text == b"second");
        assert!(h.up(&mut l) && l.text == b"first");
        assert!(!h.up(&mut l) && l.text == b"first");
        assert!(h.down(&mut l) && l.text == b"second");
        assert!(h.down(&mut l) && l.text == b"draft" && l.cur == 5);
        assert!(!h.down(&mut l));
        let mut small = History::default();
        small.max = 2;
        small.push(b"a");
        small.push(b"b");
        small.push(b"c");
        assert!(small.items.len() == 2 && small.items[0] == b"b");
    }
}
