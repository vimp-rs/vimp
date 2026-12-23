use std::collections::BTreeMap;

pub const MAX_MESSAGE: usize = 1024;
pub const MAX_STACK: usize = 4096;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Info {
    pub message: String,
    pub file: String,
    pub line: i32,
    pub stack: String,
}

pub fn cut(mut s: String, max: usize) -> String {
    if s.len() <= max {
        return s;
    }
    let mut at = max;
    let bytes = s.as_bytes();
    while at > 0 && (bytes[at] & 0xC0) == 0x80 {
        at -= 1;
    }
    s.truncate(at);
    s
}

fn bytes_of(s: &str) -> &[u8] {
    s.as_bytes()
}

fn digits(s: &str, from: usize, to: usize) -> bool {
    if from >= to || to - from > 9 {
        return false;
    }
    let b = bytes_of(s);
    (from..to).all(|i| b[i].is_ascii_digit())
}

fn find_byte(s: &str, from: usize, needle: u8) -> Option<usize> {
    s.as_bytes()[from..].iter().position(|&b| b == needle).map(|i| i + from)
}

fn rfind_byte(s: &str, from: usize, needle: u8) -> Option<usize> {
    s.as_bytes()[..from].iter().rposition(|&b| b == needle)
}

fn find_str(s: &str, from: usize, needle: &str) -> Option<usize> {
    if from > s.len() {
        return None;
    }
    s[from..].find(needle).map(|i| i + from)
}

fn rfind_str(s: &str, from: usize, needle: &str) -> Option<usize> {
    if from > s.len() {
        return None;
    }
    s[..from].rfind(needle)
}

fn atoi(s: &str) -> i32 {
    let t = s.trim_start();
    let (neg, rest) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let mut n: i64 = 0;
    for b in rest.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        n = (n * 10 + i64::from(b - b'0')).min(i64::from(i32::MAX) + 1);
    }
    let v = if neg { -n } else { n };
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn ours(file: &str) -> bool {
    file.contains('/')
        && !file.contains('<')
        && !file.contains('>')
        && !file.starts_with("vimp/prelude")
        && !file.starts_with("vimp/js_")
}

pub fn resource_path(file: &str) -> String {
    let page = "https://cfx-nui-";
    let stripped = file.strip_prefix(page).unwrap_or(file);
    let end = stripped.find(|c| c == '?' || c == '#').unwrap_or(stripped.len());
    stripped[..end].to_string()
}

pub fn position(mut at: String, file: &mut String, line: &mut i32) -> bool {
    let Some(mut colon) = at.rfind(':') else { return false };
    if !digits(&at, colon + 1, at.len()) {
        return false;
    }
    if colon > 0 {
        if let Some(before) = rfind_byte(&at, colon, b':') {
            if digits(&at, before + 1, colon) {
                at.truncate(colon);
                colon = before;
            }
        }
    }
    let f = resource_path(&at[..colon]);
    if !ours(&f) {
        return false;
    }
    *file = f;
    *line = atoi(&at[colon + 1..]);
    true
}

pub fn at_start(s: &str, file: &mut String, line: &mut i32, end: &mut usize) -> bool {
    let mut search = 0usize;
    while let Some(sep) = find_str(s, search, ": ") {
        let colon = rfind_byte(s, if sep > 0 { sep } else { 0 }, b':');
        let ok = match colon {
            Some(c) if c > 0 && c < sep && digits(s, c + 1, sep) => Some(c),
            _ => None,
        };
        if let Some(colon) = ok {
            let from = match rfind_str(s, colon, ": ") {
                Some(p) => p + 2,
                None => 0,
            };
            let at = &s[from..colon];
            if at.contains('/') {
                *file = at.to_string();
                *line = atoi(&s[colon + 1..]);
                *end = sep + 2;
                return true;
            }
        }
        search = sep + 2;
    }
    false
}

fn first_non_ws(s: &str) -> usize {
    s.bytes().position(|b| b != b' ' && b != b'\t').unwrap_or(s.len())
}

pub fn in_frame(text: &str, file: &mut String, line: &mut i32) -> bool {
    let s = &text[first_non_ws(text)..];
    if s.starts_with("at ") {
        if let Some(dotnet) = s.rfind(":line ") {
            let Some(in_at) = rfind_str(s, dotnet, " in ") else { return false };
            if !digits(s, dotnet + 6, s.len()) {
                return false;
            }
            *file = s[in_at + 4..dotnet].to_string();
            *line = atoi(&s[dotnet + 6..]);
            return true;
        }
        if let Some(open) = s.rfind('(') {
            if s.ends_with(')') {
                return position(s[open + 1..s.len() - 1].to_string(), file, line);
            }
        }
        return position(s[3..].to_string(), file, line);
    }
    let Some(end) = s.find(": in ") else { return false };
    position(s[..end].to_string(), file, line)
}

pub fn parse(text: &str) -> Info {
    let mut text = text.to_string();
    while text.ends_with('\n') || text.ends_with('\r') {
        text.pop();
    }
    let mut info = Info { stack: cut(text.clone(), MAX_STACK), ..Info::default() };
    let mut first = text.split('\n').next().unwrap_or("").to_string();
    if first.ends_with('\r') {
        first.pop();
    }
    let mut end = 0usize;
    let mut tmp_file = String::new();
    let mut tmp_line = 0i32;
    if at_start(&first, &mut tmp_file, &mut tmp_line, &mut end) {
        info.file = tmp_file;
        info.line = tmp_line;
        first = first[end..].to_string();
    } else if let Some(at) = first.rfind(" @ ") {
        let mut f = String::new();
        let mut l = 0i32;
        if position(first[at + 3..].to_string(), &mut f, &mut l) {
            info.file = f;
            info.line = l;
            first.truncate(at);
        }
    }
    info.message = cut(first, MAX_MESSAGE);
    if ours(&info.file) {
        return info;
    }
    info.file.clear();
    info.line = 0;
    let mut search = 0usize;
    while let Some(nl) = find_byte(&text, search, b'\n') {
        let next = find_byte(&text, nl + 1, b'\n');
        let mut frame = text[nl + 1..next.unwrap_or(text.len())].to_string();
        if frame.ends_with('\r') {
            frame.pop();
        }
        if in_frame(&frame, &mut info.file, &mut info.line) {
            break;
        }
        match next {
            Some(n) => search = n,
            None => break,
        }
    }
    info
}

pub fn runtime_of(told: &str, file: &str) -> String {
    if told != "lua" || file.len() < 3 {
        return told.to_string();
    }
    let end = &file[file.len() - 3..];
    if end == ".js" {
        "js".to_string()
    } else if end == ".cs" {
        "cs".to_string()
    } else {
        told.to_string()
    }
}

pub fn pack_int(o: &mut Vec<u8>, v: u32) {
    o.push(0xce);
    for shift in [24, 16, 8, 0] {
        o.push((v >> shift) as u8);
    }
}

pub fn pack_str(o: &mut Vec<u8>, s: &str) {
    o.push(0xda);
    o.push((s.len() >> 8) as u8);
    o.push(s.len() as u8);
    o.extend_from_slice(s.as_bytes());
}

pub fn pack(resource: &str, runtime: &str, info: &Info, count: i32) -> Vec<u8> {
    let placed = !info.file.is_empty();
    let mut o = if placed { vec![0x91, 0x87] } else { vec![0x91, 0x85] };
    for (key, value) in [
        ("resource", resource),
        ("runtime", runtime),
        ("message", info.message.as_str()),
        ("stack", info.stack.as_str()),
    ] {
        pack_str(&mut o, key);
        pack_str(&mut o, value);
    }
    pack_str(&mut o, "count");
    pack_int(&mut o, count as u32);
    if placed {
        pack_str(&mut o, "file");
        pack_str(&mut o, &info.file);
        pack_str(&mut o, "line");
        pack_int(&mut o, info.line as u32);
    }
    o
}

pub const SAME_MS: u64 = 10_000;
pub const WINDOW_MS: u64 = 2000;
pub const PER_WINDOW: i32 = 10;
pub const KEPT: usize = 64;

#[derive(Default)]
struct Seen {
    at: u64,
    held: i32,
    hidden: bool,
}

#[derive(Default)]
pub struct Gate {
    seen: BTreeMap<String, Seen>,
    window: u64,
    told: i32,
}

impl Gate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pass(&mut self, key: &str, now: u64) -> i32 {
        if let Some(seen) = self.seen.get_mut(key) {
            if now.wrapping_sub(seen.at) < SAME_MS {
                seen.held += 1;
                return 0;
            }
        }
        if now.wrapping_sub(self.window) >= WINDOW_MS {
            self.window = now;
            self.told = 0;
        }
        if self.told >= PER_WINDOW {
            if let Some(seen) = self.seen.get_mut(key) {
                seen.held += 1;
            }
            return 0;
        }
        self.told += 1;
        if !self.seen.contains_key(key) {
            if self.seen.len() >= KEPT {
                self.forget_oldest();
            }
            self.seen.insert(key.to_string(), Seen::default());
        }
        let seen = self.seen.get_mut(key).unwrap();
        let count = seen.held + 1;
        seen.at = now;
        seen.held = 0;
        count
    }

    pub fn hide(&mut self, key: &str, on: bool) {
        if let Some(seen) = self.seen.get_mut(key) {
            seen.hidden = on;
        }
    }

    pub fn hidden(&self, key: &str) -> bool {
        self.seen.get(key).is_some_and(|s| s.hidden)
    }

    pub fn clear(&mut self) {
        self.seen.clear();
        self.window = 0;
        self.told = 0;
    }

    fn forget_oldest(&mut self) {
        let mut oldest: Option<String> = None;
        let mut at = u64::MAX;
        for (k, v) in &self.seen {
            if v.at < at {
                at = v.at;
                oldest = Some(k.clone());
            }
        }
        if let Some(k) = oldest {
            self.seen.remove(&k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(text: &str, message: &str, file: &str, line: i32) {
        let i = parse(text);
        assert_eq!((i.message.as_str(), i.file.as_str(), i.line), (message, file, line), "{text:?}");
    }

    #[test]
    fn parse_follows_lua_js_cs_and_page_errors() {
        says(
            "hud/client/main.lua:12: boom\nstack traceback:\n\thud/client/main.lua:12: in function <hud/client/main.lua:10>",
            "boom",
            "hud/client/main.lua",
            12,
        );
        says("hud/main.lua:3: bad value: 4:5", "bad value: 4:5", "hud/main.lua", 3);
        says(
            "no money\nstack traceback:\n\t[C]: in function 'error'\n\thud/main.lua:9: in function 'pay'",
            "no money",
            "hud/main.lua",
            9,
        );
        says(
            "vimp/prelude.lua:95: bad\nstack traceback:\n\tvimp/prelude.lua:95: in function 'x'\n\tshop/a.lua:7: in function 'y'",
            "bad",
            "shop/a.lua",
            7,
        );
        says("hud/main.lua:2: syntax error near 'x'", "syntax error near 'x'", "hud/main.lua", 2);
        says(
            "TypeError: x is null\n    at pay (shop/client.js:8:15)\n    at shop/client.js:20:3",
            "TypeError: x is null",
            "shop/client.js",
            8,
        );
        says("Error: boom\n    at shop/client.js:20:3", "Error: boom", "shop/client.js", 20);
        says(
            "Error: boom\n    at guarded (vimp/js_api.js:437:14)\n    at Array.map (<anonymous>)\n    at shop/a.js:4:1",
            "Error: boom",
            "shop/a.js",
            4,
        );
        says(
            "shop/client.js:5: SyntaxError: Unexpected token '}'",
            "SyntaxError: Unexpected token '}'",
            "shop/client.js",
            5,
        );
        says(
            "unhandled promise rejection: Error: late\n    at later (shop/client.js:30:9)",
            "unhandled promise rejection: Error: late",
            "shop/client.js",
            30,
        );
        says(
            "Shop tick: System.InvalidOperationException: empty\r\n   at Shop.Client.OnTick() in C:\\work\\Client.cs:line 42\r\n",
            "Shop tick: System.InvalidOperationException: empty",
            "C:\\work\\Client.cs",
            42,
        );
        says("System.Exception: empty\n   at Shop.Client.OnTick()", "System.Exception: empty", "", 0);
        says(
            "Uncaught TypeError: a is not a function @ https://cfx-nui-hud/html/app.js:14\nTypeError: a is not a function\n    at https://cfx-nui-hud/html/app.js:14:3",
            "Uncaught TypeError: a is not a function",
            "hud/html/app.js",
            14,
        );
        says(
            "unhandled rejection: Error: late\nError: late\n    at load (https://cfx-nui-hud/html/app.js?v=2:9:11)",
            "unhandled rejection: Error: late",
            "hud/html/app.js",
            9,
        );
        says("at 12:30: closed", "at 12:30: closed", "", 0);
        says("", "", "", 0);
        says(": : :1: \n:\nat :\nat ()", ": : :1: ", "", 0);
    }

    #[test]
    fn runtime_and_cut_and_pack_follow_host_rules() {
        assert_eq!(runtime_of("lua", "shop/a.js"), "js");
        assert_eq!(runtime_of("lua", "C:\\work\\Client.cs"), "cs");
        assert_eq!(runtime_of("lua", "shop/a.lua"), "lua");
        assert_eq!(runtime_of("nui", "shop/a.js"), "nui");
        assert_eq!(runtime_of("lua", ""), "lua");
        let big = parse(&format!("a/b.lua:1: {}", "x".repeat(9000)));
        assert_eq!(big.message.len(), MAX_MESSAGE);
        assert_eq!(big.stack.len(), MAX_STACK);
        assert_eq!(cut("ab\u{e9}".to_string(), 3), "ab");
        let placed = pack("hud", "lua", &parse("hud/a.lua:258: boom"), 3);
        assert_eq!(&placed[..2], &[0x91, 0x87]);
        let needle = b"\xda\x00\x04line\xce\x00\x00\x01\x02";
        assert!(placed.windows(needle.len()).any(|w| w == needle));
        let unplaced = pack("hud", "lua", &parse("boom"), 1);
        assert_eq!(&unplaced[..2], &[0x91, 0x85]);
        let text = String::from_utf8_lossy(&unplaced).into_owned();
        assert!(!text.contains("line") && !text.contains("file"));
    }

    #[test]
    fn gate_tells_same_error_after_ten_seconds_and_limits_bursts() {
        let mut g = Gate::new();
        assert_eq!(g.pass("a", 1000), 1);
        for i in 0..600 {
            assert_eq!(g.pass("a", 1000 + i * 16), 0);
        }
        assert_eq!(g.pass("a", 11000), 601);
        assert!(!g.hidden("a"));
        g.hide("a", true);
        assert!(g.hidden("a") && !g.hidden("b"));
        g.clear();
        let mut told = 0;
        for i in 0..100 {
            if g.pass(&format!("e{i}"), 50000) != 0 {
                told += 1;
            }
        }
        assert_eq!(told, PER_WINDOW);
        assert_eq!(g.pass("later", 52000), 1);
        for i in 0..500u64 {
            g.pass(&format!("m{i}"), 60000 + i * 3000);
        }
        assert_eq!(g.pass("m499", 60000 + 499 * 3000), 0);
        assert_eq!(g.pass("m0", 60000 + 600 * 3000), 1);
    }
}
