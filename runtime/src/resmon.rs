#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub name: String,
    pub ms: f32,
    pub peak_ms: f32,
    pub kb: u32,
}

pub fn sort_rows(rows: &mut [Row]) {
    rows.sort_by(|a, b| {
        if a.ms != b.ms {
            b.ms.total_cmp(&a.ms)
        } else {
            a.name.cmp(&b.name)
        }
    });
}

pub fn mem_text(kb: u32) -> String {
    if kb < 1024 {
        format!("{kb} KiB")
    } else {
        format!("{:.1} MiB", f64::from(kb) / 1024.0)
    }
}

pub fn ms_text(ms: f32) -> String {
    if ms <= 0.0 {
        "0 ms".to_string()
    } else if ms < 0.01 {
        "<0.01 ms".to_string()
    } else {
        format!("{ms:.2} ms")
    }
}

pub fn read_resmon(b: &[u8], status: &mut u8, rows: &mut Vec<Row>) -> bool {
    rows.clear();
    if b.len() < 3 {
        return false;
    }
    *status = b[0];
    let count = usize::from(u16::from_le_bytes([b[1], b[2]]));
    let mut at = 3usize;
    for _ in 0..count {
        if at + 2 > b.len() {
            return false;
        }
        let len = usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
        at += 2;
        let Some(end) = at.checked_add(len).and_then(|e| e.checked_add(12)).filter(|&e| e <= b.len()) else {
            return false;
        };
        let name = String::from_utf8_lossy(&b[at..at + len]).into_owned();
        at += len;
        let ms = f32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let peak_ms = f32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap());
        let kb = u32::from_le_bytes(b[at + 8..at + 12].try_into().unwrap());
        at = end;
        rows.push(Row { name, ms, peak_ms, kb });
    }
    at == b.len()
}

pub fn on_off(v: &str) -> i32 {
    match v.to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => 1,
        "0" | "off" | "false" | "no" => 0,
        _ => -1,
    }
}

#[derive(Debug, Clone, Default)]
pub struct ResmonState {
    pub on: bool,
    pub mine: Vec<Row>,
    pub srv: Vec<Row>,
    pub srv_status: Option<u8>,
    pub answer_at: Option<u64>,
    asked_at: Option<u64>,
    first_ask: Option<u64>,
}

impl ResmonState {
    pub fn reset_server(&mut self) {
        self.srv.clear();
        self.srv_status = None;
        self.answer_at = None;
        self.asked_at = None;
        self.first_ask = None;
    }

    pub fn on_answer(&mut self, body: &[u8], now: u64) -> bool {
        let mut status = 0u8;
        let mut rows = Vec::new();
        if !read_resmon(body, &mut status, &mut rows) {
            return false;
        }
        sort_rows(&mut rows);
        self.srv = rows;
        self.srv_status = Some(status);
        self.answer_at = Some(now);
        true
    }

    pub fn command(&mut self, arg: Option<&str>) -> &'static str {
        let v = arg.map(on_off).unwrap_or(-1);
        self.on = if v < 0 { !self.on } else { v == 1 };
        self.srv_status = None;
        self.srv.clear();
        self.answer_at = None;
        self.asked_at = None;
        self.first_ask = None;
        if self.on {
            "resmon: on (resmon again: off)"
        } else {
            "resmon: off"
        }
    }

    pub fn set_local(&mut self, mut rows: Vec<Row>) {
        sort_rows(&mut rows);
        self.mine = rows;
    }

    pub fn first_ask_at(&self) -> Option<u64> {
        self.first_ask
    }

    pub fn step(&mut self, now: u64) -> bool {
        if !self.on {
            return false;
        }
        if self.asked_at.is_some_and(|last| now.saturating_sub(last) < 1000) {
            return false;
        }
        self.asked_at = Some(now);
        if self.first_ask.is_none() {
            self.first_ask = Some(now);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_proto::blob;

    fn server_body(rows: &[(&str, f32, f32, u32)]) -> Vec<u8> {
        let usage: Vec<blob::ResUsage> = rows
            .iter()
            .map(|&(name, ms_per_s, peak_ms, mem_kb)| blob::ResUsage {
                name: name.to_string(),
                ms_per_s,
                peak_ms,
                mem_kb,
            })
            .collect();
        blob::resmon(blob::RESMON_OK, &usage)
    }

    #[test]
    fn sort_rows_puts_busiest_first_then_by_name() {
        let mut rows = vec![
            Row { name: "b".into(), ms: 0.1, peak_ms: 0.0, kb: 1 },
            Row { name: "a".into(), ms: 0.1, peak_ms: 0.0, kb: 1 },
            Row { name: "c".into(), ms: 2.0, peak_ms: 0.0, kb: 1 },
        ];
        sort_rows(&mut rows);
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["c", "a", "b"]);
    }

    #[test]
    fn read_resmon_accepts_exact_layout_and_rejects_truncated_or_trailing_bytes() {
        let mut b = vec![0, 2, 0, 4, 0, b'c', b'h', b'a', b't'];
        b.extend_from_slice(&0.5f32.to_le_bytes());
        b.extend_from_slice(&0.25f32.to_le_bytes());
        b.extend_from_slice(&312u32.to_le_bytes());
        b.extend_from_slice(&[1, 0, b'x']);
        b.extend_from_slice(&0.0f32.to_le_bytes());
        b.extend_from_slice(&0.0f32.to_le_bytes());
        b.extend_from_slice(&90u32.to_le_bytes());
        let mut st = 9u8;
        let mut rows = Vec::new();
        assert!(read_resmon(&b, &mut st, &mut rows));
        assert_eq!(st, 0);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], Row { name: "chat".into(), ms: 0.5, peak_ms: 0.25, kb: 312 });
        assert_eq!(rows[1], Row { name: "x".into(), ms: 0.0, peak_ms: 0.0, kb: 90 });
        assert!(!read_resmon(&b[..b.len() - 1], &mut st, &mut rows));
        let mut extra = b.clone();
        extra.push(0);
        assert!(!read_resmon(&extra, &mut st, &mut rows));
        let denied = [1, 0, 0];
        assert!(read_resmon(&denied, &mut st, &mut rows));
        assert_eq!(st, 1);
        assert!(rows.is_empty());
        assert!(!read_resmon(&[0, 0], &mut st, &mut rows));
    }

    #[test]
    fn text_formatters_match_console_display_rules() {
        assert_eq!(mem_text(312), "312 KiB");
        assert_eq!(mem_text(1536), "1.5 MiB");
        assert_eq!(mem_text(1024), "1.0 MiB");
        assert_eq!(ms_text(0.0), "0 ms");
        assert_eq!(ms_text(-1.0), "0 ms");
        assert_eq!(ms_text(0.004), "<0.01 ms");
        assert_eq!(ms_text(1.234), "1.23 ms");
        assert_eq!(on_off("1"), 1);
        assert_eq!(on_off("On"), 1);
        assert_eq!(on_off("off"), 0);
        assert_eq!(on_off("NO"), 0);
        assert_eq!(on_off("2"), -1);
    }

    #[test]
    fn state_toggles_command_asks_once_a_second_and_sorts_answers() {
        let mut state = ResmonState::default();
        assert_eq!(state.command(None), "resmon: on (resmon again: off)");
        assert!(state.on);
        assert!(state.step(5000));
        assert!(!state.step(5500));
        assert!(!state.step(5999));
        assert!(state.step(6000));
        assert_eq!(state.first_ask_at(), Some(5000));
        let body = server_body(&[("slow", 2.0, 1.0, 2048), ("fast", 0.5, 0.25, 312)]);
        assert!(state.on_answer(&body, 6100));
        assert_eq!(state.srv_status, Some(blob::RESMON_OK));
        assert_eq!(state.srv.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["slow", "fast"]);
        assert_eq!(state.answer_at, Some(6100));
        assert!(!state.on_answer(&[0, 1], 6200));
        assert_eq!(state.srv.len(), 2);
        assert_eq!(state.command(Some("0")), "resmon: off");
        assert!(!state.step(7000));
        assert_eq!(state.command(Some("on")), "resmon: on (resmon again: off)");
        assert!(state.step(7000));
        assert!(state.srv.is_empty());
        assert_eq!(state.srv_status, None);
        state.set_local(vec![
            Row { name: "b".into(), ms: 0.1, peak_ms: 0.0, kb: 1 },
            Row { name: "a".into(), ms: 1.0, peak_ms: 0.0, kb: 1 },
        ]);
        assert_eq!(state.mine[0].name, "a");
    }
}
