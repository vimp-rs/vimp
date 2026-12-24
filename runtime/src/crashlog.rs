pub const SWITCH_CLOSE_MESSAGE: &str = "lobby: the game closes for the server picked";

pub fn code_name(code: u32) -> Option<&'static str> {
    match code {
        0xC000_0005 => Some("EXCEPTION_ACCESS_VIOLATION"),
        0xC000_0006 => Some("EXCEPTION_IN_PAGE_ERROR"),
        0xC000_001D => Some("EXCEPTION_ILLEGAL_INSTRUCTION"),
        0xC000_0025 => Some("EXCEPTION_NONCONTINUABLE_EXCEPTION"),
        0xC000_008C => Some("EXCEPTION_ARRAY_BOUNDS_EXCEEDED"),
        0xC000_008D => Some("EXCEPTION_FLT_DENORMAL_OPERAND"),
        0xC000_008E => Some("EXCEPTION_FLT_DIVIDE_BY_ZERO"),
        0xC000_0094 => Some("EXCEPTION_INT_DIVIDE_BY_ZERO"),
        0xC000_0095 => Some("EXCEPTION_INT_OVERFLOW"),
        0xC000_0096 => Some("EXCEPTION_PRIV_INSTRUCTION"),
        0xC000_00FD => Some("EXCEPTION_STACK_OVERFLOW"),
        0xC000_0374 => Some("STATUS_HEAP_CORRUPTION"),
        0xC000_0409 => Some("STATUS_STACK_BUFFER_OVERRUN"),
        0xC000_0417 => Some("STATUS_INVALID_CRUNTIME_PARAMETER"),
        0x8000_0003 => Some("EXCEPTION_BREAKPOINT"),
        0x8000_0002 => Some("EXCEPTION_DATATYPE_MISALIGNMENT"),
        0xE06D_7363 => Some("a C++ exception nobody caught"),
        _ => None,
    }
}

pub fn access_name(info0: u64) -> &'static str {
    match info0 {
        0 => "reading",
        1 => "writing",
        8 => "running code at",
        _ => "touching",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    None,
    Stuck,
    Still,
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watch {
    pub hang_ms: u64,
    pub repeat_ms: u64,
    pub stuck: bool,
    pub stuck_beat: u64,
    pub said_at: u64,
    pub lasted: u64,
}

impl Default for Watch {
    fn default() -> Self {
        Watch {
            hang_ms: 5000,
            repeat_ms: 15000,
            stuck: false,
            stuck_beat: 0,
            said_at: 0,
            lasted: 0,
        }
    }
}

impl Watch {
    pub fn check(&mut self, now: u64, beat: u64) -> Event {
        if self.hang_ms == 0 || beat == 0 {
            return Event::None;
        }
        if self.stuck {
            if beat != self.stuck_beat {
                self.stuck = false;
                self.lasted = if beat > self.stuck_beat { beat - self.stuck_beat } else { 0 };
                return Event::Over;
            }
            if now.wrapping_sub(self.said_at) >= self.repeat_ms {
                self.said_at = now;
                return Event::Still;
            }
            return Event::None;
        }
        if now > beat && now - beat >= self.hang_ms {
            self.stuck = true;
            self.stuck_beat = beat;
            self.said_at = now;
            return Event::Stuck;
        }
        Event::None
    }

    pub fn standing(&self, now: u64) -> u64 {
        if self.stuck && now > self.stuck_beat {
            now - self.stuck_beat
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LogIdentity {
    pub volume: u64,
    pub index: [u8; 16],
    pub created: u64,
}

pub fn origin_prefix(scope: &str) -> String {
    if scope.is_empty() {
        String::new()
    } else {
        format!("VI:MP crash origin 1 {} ", scope)
    }
}

pub fn log_identity_line(file: LogIdentity) -> String {
    if file.created == 0 {
        return String::new();
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut index = String::new();
    let mut present = false;
    for b in file.index {
        present |= b != 0;
        index.push(HEX[(b >> 4) as usize] as char);
        index.push(HEX[(b & 15) as usize] as char);
    }
    if !present {
        return String::new();
    }
    format!("{}:{}:{}\n", file.volume, index, file.created)
}

pub fn origin_line(scope: &str, file: LogIdentity) -> String {
    let prefix = origin_prefix(scope);
    let id = log_identity_line(file);
    if prefix.is_empty() || id.is_empty() {
        String::new()
    } else {
        format!("{}{}", prefix, id)
    }
}

pub fn switch_intent_line(file: LogIdentity) -> String {
    let id = log_identity_line(file);
    if id.is_empty() {
        String::new()
    } else {
        format!("VI:MP switch intent 1 {}", id)
    }
}

pub fn switch_was_last(marker: &str, file: LogIdentity, read: impl FnOnce(usize) -> String) -> bool {
    let expected = switch_intent_line(file);
    if expected.is_empty() || marker != expected {
        return false;
    }
    let tail = read(1024);
    if tail.is_empty() || !tail.ends_with('\n') {
        return false;
    }
    let bytes = tail.as_bytes();
    let end = bytes.len() - 1;
    let nl = if end > 0 { bytes[..end].iter().rposition(|&c| c == b'\n') } else { None };
    let start = nl.map(|i| i + 1).unwrap_or(0);
    let mut line = &tail[start..end];
    if line.ends_with('\r') {
        line = &line[..line.len() - 1];
    }
    let Some(stamp) = line.find("] ") else {
        return false;
    };
    !line.is_empty() && line.starts_with('[') && &line[stamp + 2..] == SWITCH_CLOSE_MESSAGE
}

pub fn origin_has_scope(marker: &str, scope: &str) -> bool {
    let prefix = origin_prefix(scope);
    !prefix.is_empty() && marker.starts_with(&prefix)
}

pub fn may_open_previous(
    joined: bool,
    unclean: bool,
    upload: bool,
    previous_upload: bool,
    marker: &str,
    scope: &str,
) -> bool {
    joined && unclean && upload && previous_upload && origin_has_scope(marker, scope)
}

pub fn origin_matches(marker: &str, scope: &str, file: LogIdentity) -> bool {
    let expected = origin_line(scope, file);
    !expected.is_empty() && marker == expected
}

pub fn previous_excerpt(text: &str, max_bytes: usize) -> String {
    if text.is_empty() || max_bytes == 0 {
        return String::new();
    }
    let bytes = text.as_bytes();
    let mut from = 0usize;
    if bytes.len() > max_bytes {
        from = bytes.len() - max_bytes;
        if bytes[from - 1] != b'\n' {
            match bytes[from..].iter().position(|&c| c == b'\n') {
                None => return String::new(),
                Some(nl) => from += nl + 1,
            }
        }
    }
    let mut out = text[from..].to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn read_attributed_tail(
    marker: &str,
    scope: &str,
    file: LogIdentity,
    max_bytes: usize,
    read: impl FnOnce(usize) -> String,
) -> String {
    if max_bytes == 0 || !origin_matches(marker, scope, file) {
        return String::new();
    }
    previous_excerpt(&read(max_bytes), max_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_stuck_still_over_and_disabled() {
        let mut w = Watch::default();
        assert_eq!(w.check(1000, 0), Event::None);
        assert_eq!(w.check(4000, 1000), Event::None);
        assert_eq!(w.check(5999, 1000), Event::None);
        assert_eq!(w.check(6000, 1000), Event::Stuck);
        assert_eq!(w.standing(6000), 5000);
        assert_eq!(w.check(6250, 1000), Event::None);
        assert_eq!(w.check(20999, 1000), Event::None);
        assert_eq!(w.check(21000, 1000), Event::Still);
        assert_eq!(w.check(21250, 1000), Event::None);
        assert_eq!(w.check(22000, 21900), Event::Over);
        assert_eq!(w.lasted, 20900);
        assert!(!w.stuck && w.standing(22000) == 0);
        assert_eq!(w.check(22100, 22050), Event::None);
        assert_eq!(w.check(30000, 24000), Event::Stuck);
        let mut off = Watch::default();
        off.hang_ms = 0;
        assert_eq!(off.check(100000, 1000), Event::None);
        let mut back = Watch::default();
        assert_eq!(back.check(1000, 2000), Event::None);
    }

    #[test]
    fn names_and_excerpts() {
        assert_eq!(code_name(0xC000_0005), Some("EXCEPTION_ACCESS_VIOLATION"));
        assert_eq!(code_name(0xC000_00FD), Some("EXCEPTION_STACK_OVERFLOW"));
        assert_eq!(code_name(0x1234_5678), None);
        assert!(access_name(0) == "reading" && access_name(1) == "writing" && access_name(8) == "running code at");
        let log = "line one\nline two\nline three\n";
        assert_eq!(previous_excerpt(log, 1000), log);
        assert_eq!(previous_excerpt(log, 11), "line three\n");
        assert_eq!(previous_excerpt(log, 15), "line three\n");
        assert_eq!(previous_excerpt(log, 20), "line two\nline three\n");
        assert_eq!(previous_excerpt("a\nunfinished", 100), "a\nunfinished\n");
        assert!(previous_excerpt("", 100).is_empty());
        assert!(previous_excerpt("averyveryverylongline", 5).is_empty());
        assert!(previous_excerpt(log, 0).is_empty());
        assert_eq!(previous_excerpt(&log[log.len() - 12..], 11), "line three\n");
    }

    #[test]
    fn origin_attribution_and_switch_intent() {
        let file = LogIdentity { volume: 11, index: [22; 16], created: 33 };
        let marker = origin_line("server-a", file);
        assert!(origin_has_scope(&marker, "server-a"));
        assert!(!origin_has_scope(&marker, "server"));
        assert!(origin_matches(&marker, "server-a", file));
        assert!(!origin_matches(&marker, "server-b", file));
        assert!(!origin_matches(&marker, "server-a", LogIdentity { index: [44; 16], ..file }));
        assert!(!origin_matches(&marker, "server-a", LogIdentity { created: 44, ..file }));
        assert!(!origin_matches(&marker, "server-a", LogIdentity { volume: 99, ..file }));
        assert!(!origin_matches(&marker, "server-a", LogIdentity::default()));
        assert!(!origin_has_scope("VI:MP is running since yesterday.\n", "server-a"));
        assert!(!origin_matches(&marker[..marker.len() - 1], "server-a", file));
        assert!(!origin_matches(&marker, "", file));
        assert!(may_open_previous(true, true, true, true, &marker, "server-a"));
        assert!(!may_open_previous(true, true, false, true, &marker, "server-a"));
        assert!(!may_open_previous(true, true, true, false, &marker, "server-a"));
        assert!(!may_open_previous(true, false, true, true, &marker, "server-a"));
        assert!(!may_open_previous(true, true, true, true, &marker, "server-b"));
        assert!(!may_open_previous(false, true, true, true, &marker, "server-a"));

        use std::cell::Cell;
        let reads = Cell::new(0u32);
        let simulated = |n: usize| {
            reads.set(reads.get() + 1);
            let _ = n;
            "earlier diagnostics\nrecord for this test\n".to_string()
        };
        assert!(read_attributed_tail(&marker, "server-a", LogIdentity { index: [44; 16], ..file }, 23, simulated).is_empty() && reads.get() == 0);
        assert!(read_attributed_tail(&marker, "server-b", file, 23, simulated).is_empty() && reads.get() == 0);
        assert_eq!(read_attributed_tail(&marker, "server-a", file, 23, simulated), "record for this test\n");
        assert_eq!(reads.get(), 1);

        let marker = switch_intent_line(file);
        let closing = format!("[22:11:10.003] {}", SWITCH_CLOSE_MESSAGE);
        let tail = std::cell::RefCell::new(format!("[22:11:09.001] launcher started\r\n{}\r\n", closing));
        let calls = Cell::new(0u32);
        let read = |limit: usize| {
            assert_eq!(limit, 1024);
            calls.set(calls.get() + 1);
            tail.borrow().clone()
        };
        assert!(!switch_was_last("", file, read) && calls.get() == 0);
        assert!(!switch_was_last(&marker, LogIdentity { index: [44; 16], ..file }, read) && calls.get() == 0);
        assert!(!switch_was_last(&marker, LogIdentity { created: 44, ..file }, read) && calls.get() == 0);
        assert!(!switch_was_last(&marker, LogIdentity::default(), read) && calls.get() == 0);
        assert!(switch_was_last(&marker, file, read));
        tail.borrow_mut().push_str("[22:11:10.170] crash: test\r\n");
        assert!(!switch_was_last(&marker, file, read));
        *tail.borrow_mut() = closing.clone();
        assert!(!switch_was_last(&marker, file, read));
        *tail.borrow_mut() = "[22:11:10.003] launcher started\n".to_string();
        assert!(!switch_was_last(&marker, file, read));
        *tail.borrow_mut() = format!("{} (later error)\n", closing);
        assert!(!switch_was_last(&marker, file, read));
    }
}
