use crate::crashlog;

pub fn where_addr(addr: u64, module: Option<(&str, u64)>) -> String {
    if addr != 0 {
        if let Some((name, base)) = module {
            if !name.is_empty() {
                return format!("{}+0x{:X}", name, addr.wrapping_sub(base));
            }
        }
    }
    format!("0x{:X}", addr)
}

pub fn stack_text(frames: &[String], size: usize) -> String {
    let mut out = String::new();
    for (i, w) in frames.iter().enumerate() {
        if out.len() + 48 >= size {
            break;
        }
        if i > 0 {
            out.push_str(" <- ");
        }
        out.push_str(w);
    }
    out
}

pub fn stall_line(what: &str, standing_ms: u64, step: &str, in_front: bool, stack: &str) -> String {
    let step = if step.is_empty() { "-" } else { step };
    let at = if stack.is_empty() { "(not read)" } else { stack };
    format!(
        "hang: {} {:.1} s (our step {}, game in front {}); the script thread is at: {}",
        what,
        standing_ms as f64 / 1000.0,
        step,
        if in_front { 1 } else { 0 },
        at
    )
}

pub fn over_line(lasted_ms: u64) -> String {
    format!(
        "hang: over: our pass ran again after {:.1} s",
        lasted_ms as f64 / 1000.0
    )
}

pub fn crash_body(
    code: u32,
    at: &str,
    access: Option<(u64, u64)>,
    tid: u32,
    script_tid: u32,
    step: &str,
) -> String {
    let name = crashlog::code_name(code).unwrap_or("an exception");
    let extra = match access {
        Some((kind, addr)) if code == 0xC000_0005 || code == 0xC000_0006 => {
            format!(", {} 0x{:X}", crashlog::access_name(kind), addr)
        }
        _ => String::new(),
    };
    let step = if step.is_empty() { "-" } else { step };
    let thread = if tid != 0 && tid == script_tid {
        "our script thread"
    } else {
        "not our script thread"
    };
    format!(
        "crash: the game is closing: {} (0x{:08X}) at {}{}, thread {} ({}), our step {}",
        name, code, at, extra, tid, thread, step
    )
}

pub fn raw_line(hour: u32, minute: u32, second: u32, ms: u32, srv_ms: Option<u32>, body: &str) -> String {
    match srv_ms {
        Some(srv) => format!(
            "[{:02}:{:02}:{:02}.{:03} s{}.{:03}] {}\r\n",
            hour,
            minute,
            second,
            ms,
            srv / 1000,
            srv % 1000,
            body
        ),
        None => format!("[{:02}:{:02}:{:02}.{:03}] {}\r\n", hour, minute, second, ms, body),
    }
}

pub fn keep_filter_line(first: bool, previous: Option<&str>) -> Option<String> {
    let w = previous?;
    Some(if first {
        format!(
            "crash: the crash filter that was there ({}) runs after ours",
            w
        )
    } else {
        format!(
            "crash: a crash filter ({}) was set after ours: ours goes first again, then it",
            w
        )
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterState {
    in_crash: bool,
    crashed: bool,
    previous: Option<u64>,
}

impl FilterState {
    pub fn new() -> Self {
        FilterState::default()
    }

    pub fn report(&mut self, faulting: bool) -> bool {
        if self.in_crash {
            return false;
        }
        self.in_crash = true;
        let wrote = faulting && !self.crashed;
        if wrote {
            self.crashed = true;
        }
        self.in_crash = false;
        wrote
    }

    pub fn crashed(&self) -> bool {
        self.crashed
    }

    pub fn previous(&self) -> Option<u64> {
        self.previous
    }

    pub fn install(&mut self, filter: u64, ours: u64, first: bool) -> bool {
        if filter != ours {
            self.previous = Some(filter);
            let _ = first;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_and_stack_text() {
        assert_eq!(where_addr(0x1000, Some(("game.exe", 0x1000))), "game.exe+0x0");
        assert_eq!(where_addr(0x1234, Some(("vimp.asi", 0x1000))), "vimp.asi+0x234");
        assert_eq!(where_addr(0x10, None), "0x10");
        assert_eq!(where_addr(0, Some(("game.exe", 0x1000))), "0x0");
        let frames = vec![
            "a.exe+0x1".to_string(),
            "b.dll+0x2".to_string(),
            "c.dll+0x3".to_string(),
        ];
        assert_eq!(stack_text(&frames, 1000), "a.exe+0x1 <- b.dll+0x2 <- c.dll+0x3");
        assert_eq!(stack_text(&frames, 55), "a.exe+0x1");
        assert_eq!(stack_text(&[], 100), "");
    }

    #[test]
    fn crash_and_hang_lines() {
        let at = "game.exe+0x2A";
        let body = crash_body(0xC000_0005, at, Some((1, 0x10)), 7, 7, "crashing on purpose");
        assert!(body.contains("EXCEPTION_ACCESS_VIOLATION (0xC0000005) at game.exe+0x2A, writing 0x10"));
        assert!(body.contains("thread 7 (our script thread)"));
        assert!(body.ends_with("our step crashing on purpose"));
        let body = crash_body(0x1234_5678, "0x10", Some((1, 0x10)), 8, 7, "");
        assert!(body.starts_with("crash: the game is closing: an exception (0x12345678) at 0x10"));
        assert!(!body.contains("writing"));
        assert!(body.contains("not our script thread") && body.ends_with("our step -"));

        let line = stall_line("our pass has not run for", 2500, "standing still on purpose", true, at);
        assert_eq!(
            line,
            "hang: our pass has not run for 2.5 s (our step standing still on purpose, game in front 1); the script thread is at: game.exe+0x2A"
        );
        let line = stall_line("still standing:", 9000, "", false, "");
        assert!(line.contains("our step -, game in front 0") && line.ends_with("(not read)"));
        assert_eq!(over_line(2500), "hang: over: our pass ran again after 2.5 s");

        assert_eq!(raw_line(22, 11, 10, 3, None, "crash: test"), "[22:11:10.003] crash: test\r\n");
        assert_eq!(
            raw_line(1, 2, 3, 4, Some(12345), "hang: x"),
            "[01:02:03.004 s12.345] hang: x\r\n"
        );
    }

    #[test]
    fn filter_chain_and_install() {
        assert_eq!(
            keep_filter_line(true, Some("game.exe+0x10")).unwrap(),
            "crash: the crash filter that was there (game.exe+0x10) runs after ours"
        );
        assert_eq!(
            keep_filter_line(false, Some("game.exe+0x10")).unwrap(),
            "crash: a crash filter (game.exe+0x10) was set after ours: ours goes first again, then it"
        );
        assert!(keep_filter_line(true, None).is_none());

        let mut s = FilterState::new();
        assert!(s.report(true));
        assert!(s.crashed());
        assert!(!s.report(true));
        assert!(s.install(0x200, 0x100, true));
        assert_eq!(s.previous(), Some(0x200));
        assert!(!s.install(0x100, 0x100, false));
        assert_eq!(s.previous(), Some(0x200));
    }
}
