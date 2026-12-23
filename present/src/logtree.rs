const CUT: usize = 1000;
const DEEP: u32 = 32;
const WORK_LIMIT: i64 = 400_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub at: usize,
    pub end: usize,
    pub key: usize,
    pub key_end: usize,
    pub depth: u32,
    pub index: u32,
    pub count: u32,
    pub next: usize,
    pub kind: u8,
    pub open: bool,
}

struct TreeReader<'a> {
    s: &'a [u8],
    src: &'a str,
    nodes: Vec<Node>,
    left: i64,
}

fn quote(c: u8) -> bool {
    c == b'"' || c == b'\'' || c == b'`'
}

impl<'a> TreeReader<'a> {
    fn new(src: &'a str) -> Self {
        TreeReader {
            s: src.as_bytes(),
            src,
            nodes: Vec::new(),
            left: WORK_LIMIT,
        }
    }

    fn ended(&self, p: usize) -> bool {
        p >= self.s.len()
    }

    fn cut(&self, p: usize) -> bool {
        self.ended(p) && self.s.len() >= CUT
    }

    fn skip(&mut self, p: &mut usize) {
        while !self.ended(*p) && self.s[*p].is_ascii_whitespace() {
            *p += 1;
            self.left -= 1;
        }
    }

    fn quoted(&mut self, p: &mut usize) -> bool {
        let q = self.s[*p];
        *p += 1;
        while !self.ended(*p) {
            if self.s[*p] == b'\\' {
                *p += 1;
            } else if self.s[*p] == q {
                *p += 1;
                return true;
            }
            *p += 1;
            self.left -= 1;
        }
        *p = self.s.len();
        self.cut(*p)
    }

    fn name(&mut self, p: &mut usize, from: &mut usize, to: &mut usize) -> bool {
        if quote(self.s[*p]) {
            *from = *p + 1;
            if !self.quoted(p) {
                return false;
            }
            *to = if self.ended(*p) { *p } else { *p - 1 };
        } else {
            *from = *p;
            while !self.ended(*p)
                && (self.s[*p].is_ascii_alphanumeric()
                    || matches!(self.s[*p], b'_' | b'$' | b'-'))
            {
                *p += 1;
                self.left -= 1;
            }
            *to = *p;
            if *from == *to {
                return false;
            }
        }
        self.skip(p);
        if self.ended(*p) || self.s[*p] != b':' {
            return false;
        }
        *p += 1;
        true
    }

    fn scalar(&mut self, p: &mut usize) -> bool {
        let from = *p;
        let mut deep = 0i32;
        while !self.ended(*p) && self.left > 0 {
            let c = self.s[*p];
            if quote(c) && (*p == from || deep > 0) {
                if !self.quoted(p) {
                    return false;
                }
                continue;
            }
            if deep == 0 && matches!(c, b',' | b'}' | b']') {
                break;
            }
            if matches!(c, b'(' | b'[' | b'{') {
                deep += 1;
            } else if matches!(c, b')' | b']' | b'}') && deep > 0 {
                deep -= 1;
            }
            *p += 1;
            self.left -= 1;
        }
        if *p == from || self.left <= 0 || (self.ended(*p) && !self.cut(*p)) {
            return false;
        }
        let mut end = *p;
        while end > from && self.s[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        let next = self.nodes.len() + 1;
        self.nodes.push(Node {
            at: from,
            end,
            next,
            ..Node::default()
        });
        true
    }

    fn value(&mut self, p: &mut usize, depth: u32) -> bool {
        if self.ended(*p) {
            return false;
        }
        let from = *p;
        if (self.s[*p] == b'{' || self.s[*p] == b'[') && self.container(p, depth) {
            return true;
        }
        *p = from;
        self.scalar(p)
    }

    fn container(&mut self, i: &mut usize, depth: u32) -> bool {
        if depth >= DEEP || self.left <= 0 {
            return false;
        }
        let me = self.nodes.len();
        let close = if self.s[*i] == b'{' { b'}' } else { b']' };
        self.nodes.push(Node {
            at: *i,
            depth,
            kind: self.s[*i],
            next: me + 1,
            ..Node::default()
        });
        let mut p = *i + 1;
        let mut count = 0u32;
        let mut whole = false;
        while self.left > 0 {
            self.skip(&mut p);
            if count > 0 && !self.ended(p) && self.s[p] == b',' {
                p += 1;
                self.skip(&mut p);
            } else if count > 0 && !self.ended(p) && self.s[p] != close {
                break;
            }
            if self.ended(p) {
                whole = count > 0 && self.cut(p);
                break;
            }
            if self.s[p] == close {
                p += 1;
                whole = true;
                break;
            }
            let mut key = p;
            let mut key_end = p;
            if close == b'}' && !self.name(&mut p, &mut key, &mut key_end) {
                whole = count > 0 && self.cut(p);
                break;
            }
            self.skip(&mut p);
            let child = self.nodes.len();
            if !self.value(&mut p, depth + 1) {
                whole = count > 0 && self.cut(p);
                break;
            }
            self.nodes[child].key = key;
            self.nodes[child].key_end = key_end;
            self.nodes[child].depth = depth + 1;
            self.nodes[child].index = count;
            count += 1;
        }
        let first = (count > 0).then(|| self.nodes[me + 1]);
        if !whole || (close == b']' && first.is_some_and(|n| !self.value_like(n))) {
            self.nodes.truncate(me);
            return false;
        }
        self.nodes[me].end = p;
        self.nodes[me].count = count;
        self.nodes[me].next = self.nodes.len();
        *i = p;
        true
    }

    fn real(&self, root: usize) -> bool {
        let n = &self.nodes[root];
        if n.kind == b'{' {
            n.count > 0
        } else {
            n.count > 1 || (n.count == 1 && self.nodes[root + 1].kind != 0)
        }
    }

    fn value_like(&self, n: Node) -> bool {
        let c = self.s[n.at];
        if n.kind != 0 || quote(c) || c == b'-' || c == b'[' || c.is_ascii_digit() {
            return true;
        }
        let word = &self.src[n.at..n.end];
        matches!(word, "true" | "false" | "null" | "undefined") || word.contains('(')
    }

    fn read(mut self) -> Vec<Node> {
        let mut i = 0usize;
        while i < self.s.len() && self.left > 0 {
            let had = self.nodes.len();
            let mut end = i;
            if (self.s[i] == b'{' || self.s[i] == b'[') && self.container(&mut end, 0) {
                if self.real(had) {
                    i = end;
                    continue;
                }
                self.nodes.truncate(had);
            }
            i += 1;
            self.left -= 1;
        }
        self.nodes
    }
}

pub fn read_tree(s: &str) -> Vec<Node> {
    if !s.bytes().any(|b| b == b'{' || b == b'[') {
        return Vec::new();
    }
    TreeReader::new(s).read()
}

pub fn cut_to(s: &str, n: usize) -> &str {
    if s.len() <= n {
        return s;
    }
    let bytes = s.as_bytes();
    let mut n = n;
    while n > 0 && (bytes[n] & 0xC0) == 0x80 {
        n -= 1;
    }
    &s[..n]
}

pub fn sized(n: &Node) -> String {
    format!(
        "{}{}{}",
        n.kind as char,
        n.count,
        if n.kind == b'{' { '}' } else { ']' }
    )
}

pub fn preview(s: &str, t: &[Node], i: usize, most: usize) -> String {
    let n = t[i];
    let whole = &s[n.at..n.end];
    if n.kind == 0 || (whole.len() <= most && !whole.contains('\n')) {
        return whole.to_string();
    }
    let mut out = String::new();
    out.push(n.kind as char);
    let mut k = i + 1;
    while k < n.next {
        let c = t[k];
        let mut part = String::new();
        if c.index > 0 {
            part.push_str(", ");
        }
        if n.kind == b'{' {
            part.push_str(&s[c.key..c.key_end]);
            part.push_str(": ");
        }
        if c.kind != 0 {
            if c.count != 0 {
                part.push_str(&sized(&c));
            } else {
                part.push_str(&s[c.at..c.end]);
            }
        } else {
            let v = &s[c.at..c.end];
            let v40 = cut_to(v, 40);
            part.push_str(v40);
            if v40.len() < v.len() {
                part.push('\u{2026}');
            }
        }
        if out.len() + part.len() > most {
            out.push_str(if c.index > 0 { ", \u{2026}" } else { "\u{2026}" });
            break;
        }
        out.push_str(&part);
        k = c.next;
    }
    out.push(if n.kind == b'{' { '}' } else { ']' });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree_text(s: &str) -> String {
        let mut out = String::new();
        for n in read_tree(s) {
            for _ in 0..n.depth {
                out.push('.');
            }
            out.push_str(&s[n.key..n.key_end]);
            out.push('=');
            if n.kind != 0 {
                out.push_str(&sized(&n));
            } else {
                out.push_str(&s[n.at..n.end]);
            }
            out.push(' ');
        }
        out
    }

    #[test]
    fn reads_objects_arrays_and_script_prints() {
        assert_eq!(
            tree_text(r#"[hud] Test: {"money":250,"items":["a","b"]} end"#),
            "={2} .money=250 .items=[2] ..=\"a\" ..=\"b\" "
        );
        assert_eq!(
            tree_text("{ a: 'x, }', b: [Circular], c: Map(1) { 'k' => 1, 'l' => 2 }, d: f(1, 2) }"),
            "={4} .a='x, }' .b=[Circular] .c=Map(1) { 'k' => 1, 'l' => 2 } .d=f(1, 2) "
        );
        assert_eq!(
            tree_text("{\n  \"a\" : 1,\n  \"b\" : {}\n}"),
            "={2} .a=1 .b={0} "
        );
        assert_eq!(tree_text("{\"a\":1} [1, 2]"), "={1} .a=1 =[2] .=1 .=2 ");
        assert_eq!(
            tree_text(r#"{"a":"say \"hi\" {"}"#),
            r#"={1} .a="say \"hi\" {" "#
        );
    }

    #[test]
    fn rejects_plain_text_and_broken_structures() {
        for s in [
            "[shop] opened",
            "[ERROR] no money",
            "took [5] ms",
            "[10:20:30] hello",
            "[a, b]",
            "{}",
            "[]",
            "a { b",
            "{a:1",
            "function() { return a; }",
            "{ a 1 }",
            "[1, 2",
            "}{",
            "{\"a\":}",
            "stack traceback: [C]: in function 'error'",
        ] {
            assert!(read_tree(s).is_empty(), "{s}");
        }
    }

    #[test]
    fn cut_object_stops_at_the_size_limit() {
        let cut = format!("{{\"a\":1,\"long\":\"{}", "x".repeat(1200));
        let nodes = read_tree(&cut);
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0].end, cut.len());
    }

    #[test]
    fn odd_text_stays_fast_and_bounded() {
        let mut nested = String::new();
        for _ in 0..4000 {
            nested.push_str("[1,{");
        }
        let mut keys = String::new();
        for _ in 0..4000 {
            keys.push_str("{a:[");
        }
        let inputs = [
            "[".repeat(16384),
            "{".repeat(16384),
            nested,
            keys,
            "\"".repeat(16384),
        ];
        let start = std::time::Instant::now();
        for s in &inputs {
            let _ = read_tree(s);
        }
        assert!(start.elapsed() < std::time::Duration::from_millis(500));
    }

    #[test]
    fn preview_shortens_long_objects_and_cut_to_keeps_utf8() {
        let s = format!(
            "{{\"name\":\"Alex\",\"job\":{{\"a\":1}},\"items\":[1,2],\"none\":{{}},\"text\":\"{}\"}}",
            "y".repeat(60)
        );
        let nodes = read_tree(&s);
        assert_eq!(preview(&s, &nodes, 0, 500), s);
        assert_eq!(
            preview(&s, &nodes, 0, 70),
            "{name: \"Alex\", job: {1}, items: [2], none: {}, \u{2026}}"
        );
        assert_eq!(cut_to("ab\u{00e9}", 3), "ab");
        assert_eq!(cut_to("ab\u{00e9}", 4), "ab\u{00e9}");
    }
}
