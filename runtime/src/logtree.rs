#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Node {
    pub at: usize,
    pub end: usize,
    pub key: usize,
    pub key_end: usize,
    pub depth: u32,
    pub index: u32,
    pub count: u32,
    pub next: u32,
    pub kind: u8,
    pub open: bool,
}

pub const K_CUT: usize = 1000;
pub const K_DEEP: u32 = 32;

struct TreeReader<'a> {
    s: &'a str,
    nodes: Vec<Node>,
    left: i64,
}

impl<'a> TreeReader<'a> {
    fn new(s: &'a str) -> Self {
        TreeReader {
            s,
            nodes: Vec::new(),
            left: 400000,
        }
    }

    fn read(mut self) -> Vec<Node> {
        let b = self.s.as_bytes();
        let mut i = 0usize;
        while i < b.len() && self.left > 0 {
            let had = self.nodes.len();
            let mut end = i;
            if (b[i] == b'{' || b[i] == b'[') && self.container(&mut end, 0) {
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

    fn ended(&self, p: usize) -> bool {
        p >= self.s.len()
    }

    fn cut(&self, p: usize) -> bool {
        self.ended(p) && self.s.len() >= K_CUT
    }

    fn skip(&mut self, p: &mut usize) {
        let b = self.s.as_bytes();
        while !self.ended(*p) && b[*p].is_ascii_whitespace() {
            *p += 1;
            self.left -= 1;
        }
    }

    fn quote(c: u8) -> bool {
        c == b'"' || c == b'\'' || c == b'`'
    }

    fn quoted(&mut self, p: &mut usize) -> bool {
        let b = self.s.as_bytes();
        let q = b[*p];
        *p += 1;
        while !self.ended(*p) {
            if b[*p] == b'\\' {
                *p += 2;
                self.left -= 1;
                if *p > self.s.len() {
                    *p = self.s.len();
                    break;
                }
            } else if b[*p] == q {
                *p += 1;
                return true;
            } else {
                *p += 1;
                self.left -= 1;
            }
        }
        *p = self.s.len();
        self.cut(*p)
    }

    fn name(&mut self, p: &mut usize, from: &mut usize, to: &mut usize) -> bool {
        let b = self.s.as_bytes();
        if Self::quote(b[*p]) {
            *from = *p + 1;
            if !self.quoted(p) {
                return false;
            }
            *to = if self.ended(*p) { *p } else { *p - 1 };
        } else {
            *from = *p;
            while !self.ended(*p)
                && (b[*p].is_ascii_alphanumeric()
                    || b[*p] == b'_'
                    || b[*p] == b'$'
                    || b[*p] == b'-')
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
        if self.ended(*p) || b[*p] != b':' {
            return false;
        }
        *p += 1;
        true
    }

    fn scalar(&mut self, p: &mut usize) -> bool {
        let b = self.s.as_bytes();
        let from = *p;
        let mut deep = 0i32;
        while !self.ended(*p) && self.left > 0 {
            let c = b[*p];
            if Self::quote(c) && (*p == from || deep > 0) {
                if !self.quoted(p) {
                    return false;
                }
                continue;
            }
            if deep == 0 && (c == b',' || c == b'}' || c == b']') {
                break;
            }
            if c == b'(' || c == b'[' || c == b'{' {
                deep += 1;
            } else if (c == b')' || c == b']' || c == b'}') && deep > 0 {
                deep -= 1;
            }
            *p += 1;
            self.left -= 1;
        }
        if *p == from || self.left <= 0 || (self.ended(*p) && !self.cut(*p)) {
            return false;
        }
        let mut n = Node::default();
        n.at = from;
        n.end = *p;
        while n.end > from && b[n.end - 1].is_ascii_whitespace() {
            n.end -= 1;
        }
        self.nodes.push(n);
        let len = self.nodes.len() as u32;
        self.nodes.last_mut().unwrap().next = len;
        true
    }

    fn value(&mut self, p: &mut usize, depth: u32) -> bool {
        if self.ended(*p) {
            return false;
        }
        let from = *p;
        let c = self.s.as_bytes()[*p];
        if (c == b'{' || c == b'[') && self.container(p, depth) {
            return true;
        }
        *p = from;
        self.scalar(p)
    }

    fn container(&mut self, i: &mut usize, depth: u32) -> bool {
        if depth >= K_DEEP || self.left <= 0 {
            return false;
        }
        let b = self.s.as_bytes();
        let me = self.nodes.len();
        let close = if b[*i] == b'{' { b'}' } else { b']' };
        let mut n = Node::default();
        n.at = *i;
        n.depth = depth;
        n.kind = b[*i];
        self.nodes.push(n);
        let mut p = *i + 1;
        let mut count = 0u32;
        let mut whole = false;
        while self.left > 0 {
            self.skip(&mut p);
            if count != 0 && !self.ended(p) && b[p] == b',' {
                p += 1;
                self.skip(&mut p);
            } else if count != 0 && !self.ended(p) && b[p] != close {
                break;
            }
            if self.ended(p) {
                whole = count != 0 && self.cut(p);
                break;
            }
            if b[p] == close {
                p += 1;
                whole = true;
                break;
            }
            let mut key = p;
            let mut key_end = p;
            if close == b'}' && !self.name(&mut p, &mut key, &mut key_end) {
                whole = count != 0 && self.cut(p);
                break;
            }
            self.skip(&mut p);
            let child = self.nodes.len();
            if !self.value(&mut p, depth + 1) {
                whole = count != 0 && self.cut(p);
                break;
            }
            let c = &mut self.nodes[child];
            c.key = key;
            c.key_end = key_end;
            c.depth = depth + 1;
            c.index = count;
            count += 1;
        }
        if !whole
            || (close == b']'
                && count != 0
                && !self.value_like(&self.nodes[me + 1]))
        {
            self.nodes.truncate(me);
            return false;
        }
        let total = self.nodes.len() as u32;
        let node = &mut self.nodes[me];
        node.end = p;
        node.count = count;
        node.next = total;
        *i = p;
        true
    }

    fn real(&self, root: usize) -> bool {
        let n = &self.nodes[root];
        if n.kind == b'{' {
            return n.count > 0;
        }
        n.count > 1 || (n.count == 1 && self.nodes[root + 1].kind != 0)
    }

    fn value_like(&self, n: &Node) -> bool {
        let b = self.s.as_bytes();
        let c = b[n.at];
        if n.kind != 0 || Self::quote(c) || c == b'-' || c == b'[' || c.is_ascii_digit() {
            return true;
        }
        let word = &self.s[n.at..n.end];
        word == "true"
            || word == "false"
            || word == "null"
            || word == "undefined"
            || word.contains('(')
    }
}

pub fn read_tree(s: &str) -> Vec<Node> {
    if !s.contains('{') && !s.contains('[') {
        return Vec::new();
    }
    TreeReader::new(s).read()
}

pub fn cut_to(s: &str, n: usize) -> String {
    if s.len() <= n {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut n = n;
    while n > 0 && (b[n] & 0xC0) == 0x80 {
        n -= 1;
    }
    s[..n].to_string()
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
    let n = &t[i];
    let whole = &s[n.at..n.end];
    if n.kind == 0 || (whole.len() <= most && !whole.contains('\n')) {
        return whole.to_string();
    }
    let mut out = String::new();
    out.push(n.kind as char);
    let mut k = i + 1;
    while k < n.next as usize {
        let c = &t[k];
        let mut part = if c.index != 0 {
            ", ".to_string()
        } else {
            String::new()
        };
        if n.kind == b'{' {
            part.push_str(&s[c.key..c.key_end]);
            part.push_str(": ");
        }
        if c.kind != 0 {
            if c.count != 0 {
                part.push_str(&sized(c));
            } else {
                part.push_str(&s[c.at..c.end]);
            }
        } else {
            let v = &s[c.at..c.end];
            let v40 = cut_to(v, 40);
            if v40.len() < v.len() {
                part.push_str(&v40);
                part.push('\u{2026}');
            } else {
                part.push_str(v);
            }
        }
        if out.len() + part.len() > most {
            if c.index != 0 {
                out.push_str(", \u{2026}");
            } else {
                out.push('\u{2026}');
            }
            break;
        }
        out.push_str(&part);
        k = c.next as usize;
    }
    out.push(if n.kind == b'{' { '}' } else { ']' });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(s: &str) -> String {
        let t = read_tree(s);
        let mut out = String::new();
        for n in &t {
            for _ in 0..n.depth {
                out.push('.');
            }
            out.push_str(&s[n.key..n.key_end]);
            out.push('=');
            if n.kind != 0 {
                out.push_str(&sized(n));
            } else {
                out.push_str(&s[n.at..n.end]);
            }
            out.push(' ');
        }
        out
    }

    #[test]
    fn tree_reads_objects_and_rejects_noise() {
        assert_eq!(
            tree("[hud] Test: {\"money\":250,\"items\":[\"a\",\"b\"]} end)"),
            "={2} .money=250 .items=[2] ..=\"a\" ..=\"b\" "
        );
        assert_eq!(
            tree("{ a: 'x, }', b: [Circular], c: Map(1) { 'k' => 1, 'l' => 2 }, d: f(1, 2) }"),
            "={4} .a='x, }' .b=[Circular] .c=Map(1) { 'k' => 1, 'l' => 2 } .d=f(1, 2) "
        );
        assert_eq!(
            tree("{\n  \"a\" : 1,\n  \"b\" : {}\n}"),
            "={2} .a=1 .b={0} "
        );
        assert_eq!(tree("{\"a\":1} [1, 2]"), "={1} .a=1 =[2] .=1 .=2 ");
        assert_eq!(
            tree("{\"a\":\"say \\\"hi\\\" {\"}"),
            "={1} .a=\"say \\\"hi\\\" {\" "
        );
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
            assert!(read_tree(s).is_empty(), "{}", s);
        }
        let cut = format!("{{\"a\":1,\"long\":\"{}", "x".repeat(1200));
        let t = read_tree(&cut);
        assert!(t.len() == 3 && t[0].end == cut.len());
        let s = format!(
            "{{\"name\":\"Alex\",\"job\":{{\"a\":1}},\"items\":[1,2],\"none\":{{}},\"text\":\"{}\"}}",
            "y".repeat(60)
        );
        assert_eq!(preview(&s, &read_tree(&s), 0, 500), s);
        assert_eq!(
            preview(&s, &read_tree(&s), 0, 70),
            "{name: \"Alex\", job: {1}, items: [2], none: {}, \u{2026}}"
        );
        assert_eq!(cut_to("ab\u{e9}", 3), "ab");
        assert_eq!(cut_to("ab\u{e9}", 4), "ab\u{e9}");
        for s in [
            "[".repeat(16384),
            "{".repeat(16384),
            "[1,{".repeat(4000),
            "{a:[".repeat(4000),
            "\"".repeat(16384),
        ] {
            let _ = read_tree(&s);
        }
    }
}
