use std::collections::VecDeque;

pub const K_STREAM_CHANGED: u8 = 55;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub ok: bool,
    pub text: String,
    pub rev: Vec<u8>,
}

pub trait Host {
    fn log(&mut self, line: String);
    fn chat_note(&mut self, label: &str, text: &str, danger: bool);
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn spawn_stream_worker(&mut self);
    fn fetch_stream_line(&mut self) -> String;
    fn stream_add_ready(&mut self) -> bool;
    fn call_stream_add(&mut self, rev: &str) -> (i32, String);
    fn stream_sync_probe(&mut self) -> Option<bool>;
    fn stream_sync(&mut self) -> i32;
    fn stream_status(&mut self) -> String;
}

#[derive(Clone, Debug, Default)]
pub struct StreamLive {
    pub running: bool,
    pub again: bool,
    pub watching: bool,
    pub done: VecDeque<Done>,
    pub looked: i32,
    pub last: i32,
    pub last_status: String,
    pub sync_resolved: bool,
    pub has_status: bool,
}

impl StreamLive {
    pub fn new() -> StreamLive {
        StreamLive::default()
    }
}

pub fn split(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut at = 0usize;
    loop {
        match s[at..].find('\t') {
            Some(t) => {
                v.push(s[at..at + t].to_string());
                at = at + t + 1;
            }
            None => {
                v.push(s[at..].to_string());
                return v;
            }
        }
    }
}

pub fn unhex(h: &str) -> Vec<u8> {
    let bytes = h.as_bytes();
    if bytes.len() != 64 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(32);
    let nib = |c: u8| -> i32 {
        match c {
            b'0'..=b'9' => (c - b'0') as i32,
            b'a'..=b'f' => (c - b'a' + 10) as i32,
            b'A'..=b'F' => (c - b'A' + 10) as i32,
            _ => -1,
        }
    };
    let mut i = 0usize;
    while i < 64 {
        let a = nib(bytes[i]);
        let b = nib(bytes[i + 1]);
        if a < 0 || b < 0 {
            return Vec::new();
        }
        out.push((a * 16 + b) as u8);
        i += 2;
    }
    out
}

pub fn work_once<H: Host>(host: &mut H, live: &mut StreamLive) {
    let line = host.fetch_stream_line();
    let f = split(&line);
    let add = host.stream_add_ready();
    let mut done = Done::default();
    if f.len() >= 3 && f[0] == "ready" && add {
        let (n, res) = host.call_stream_add(&f[1]);
        let parts = split(&res);
        let rejoin = if parts.len() >= 5 {
            parts[4].clone()
        } else {
            String::new()
        };
        if n < 0 {
            done.text =
                "this server's custom models changed: join again from the VI:MP launcher to get them"
                    .to_string();
        } else {
            done.ok = true;
            done.rev = unhex(&f[2]);
            let received = if n != 0 {
                let mut s = format!("{} new file(s) received", n);
                if parts.len() >= 4 && !parts[3].is_empty() {
                    s.push_str(&format!(" ({})", parts[3]));
                }
                s
            } else {
                "no new files to load".to_string()
            };
            done.text = received;
            if !rejoin.is_empty() {
                done.text
                    .push_str(&format!("; join again to get the changed ones ({})", rejoin));
            }
        }
    } else if !f.is_empty() && f[0] == "none" {
        done.text =
            "the server streams nothing now; what was loaded stays until you join again".to_string();
    } else if !add {
        done.text =
            "this server's custom models changed: join again from the VI:MP launcher to get them"
                .to_string();
    } else {
        let why = if f.len() >= 2 { f[1].as_str() } else { line.as_str() };
        done.text = format!("could not download the changed files: {}", why);
    }
    live.done.push_back(done);
}

pub fn work_loop<H: Host>(host: &mut H, live: &mut StreamLive) {
    loop {
        work_once(host, live);
        if !live.again {
            live.running = false;
            return;
        }
        live.again = false;
    }
}

pub fn stream_changed<H: Host>(host: &mut H, live: &mut StreamLive, body: &[u8]) {
    host.log(format!(
        "stream: the server's streamed files changed ({}): getting them",
        if body.is_empty() { "none now" } else { "new revision" }
    ));
    if live.running {
        live.again = true;
        return;
    }
    live.running = true;
    host.spawn_stream_worker();
}

pub fn stream_live_tick<H: Host>(host: &mut H, live: &mut StreamLive) {
    let got: Vec<Done> = live.done.drain(..).collect();
    for r in got {
        host.chat_note("custom models", &r.text, !r.ok);
        host.log(format!("stream: live change: {}", r.text));
        if r.ok {
            live.watching = true;
        }
        if r.ok && r.rev.len() == 32 {
            host.send_blob(K_STREAM_CHANGED, &r.rev);
        }
    }
}

fn scan_u32(s: &str, pos: &mut usize) -> Option<u32> {
    let b = s.as_bytes();
    while *pos < b.len() && b[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
    let start = *pos;
    let mut neg = false;
    if *pos < b.len() && (b[*pos] == b'+' || b[*pos] == b'-') {
        neg = b[*pos] == b'-';
        *pos += 1;
    }
    let digits = *pos;
    let mut val: u32 = 0;
    while *pos < b.len() && b[*pos].is_ascii_digit() {
        val = val.wrapping_mul(10).wrapping_add((b[*pos] - b'0') as u32);
        *pos += 1;
    }
    if *pos == digits {
        *pos = start;
        return None;
    }
    if neg {
        val = val.wrapping_neg();
    }
    Some(val)
}

fn take_lit(s: &str, pos: &mut usize, lit: &str) -> bool {
    if s[*pos..].starts_with(lit) {
        *pos += lit.len();
        true
    } else {
        false
    }
}

pub fn parse_sync_summary(s: &str) -> Option<[u32; 5]> {
    let mut pos = 0usize;
    if !take_lit(s, &mut pos, "stream: sync: ") {
        return None;
    }
    let mut v = [0u32; 5];
    v[0] = scan_u32(s, &mut pos)?;
    if !take_lit(s, &mut pos, " bound, ") {
        return None;
    }
    v[1] = scan_u32(s, &mut pos)?;
    if !take_lit(s, &mut pos, " added, ") {
        return None;
    }
    v[2] = scan_u32(s, &mut pos)?;
    if !take_lit(s, &mut pos, " replaced late, ") {
        return None;
    }
    v[3] = scan_u32(s, &mut pos)?;
    if !take_lit(s, &mut pos, " already loaded (kept the game's), ") {
        return None;
    }
    v[4] = scan_u32(s, &mut pos)?;
    if !take_lit(s, &mut pos, " failed") {
        return None;
    }
    Some(v)
}

pub fn stream_tick<H: Host>(host: &mut H, live: &mut StreamLive) {
    stream_live_tick(host, live);
    if !live.sync_resolved {
        let due = live.looked % 300 == 0;
        live.looked = live.looked.wrapping_add(1);
        if !due {
            return;
        }
        match host.stream_sync_probe() {
            None => return,
            Some(has_status) => {
                live.sync_resolved = true;
                live.has_status = has_status;
            }
        }
    }
    let s = host.stream_sync();
    if live.has_status {
        let st = host.stream_status();
        if st != live.last_status {
            live.last_status = st.clone();
            if live.watching {
                if let Some(v) = parse_sync_summary(&st) {
                    let added = v[1];
                    let late = v[2];
                    let kept = v[3];
                    let failed = v[4];
                    live.watching = false;
                    let mut t = format!("{} in use now", added.wrapping_add(late));
                    if kept != 0 {
                        t.push_str(&format!(
                            "; {} already shown by the game, taken when it unloads them (go far away and back) or when you join again",
                            kept
                        ));
                    }
                    if failed != 0 {
                        t.push_str(&format!("; {} failed (vimp_stream.log)", failed));
                    }
                    host.chat_note("custom models", &t, failed != 0);
                    host.log(format!("stream: live change: {}", t));
                }
            }
        }
    }
    if s != live.last {
        live.last = s;
        let state = if s == 2 {
            "on"
        } else if s == 1 {
            "waiting for the game"
        } else if s < 0 {
            "off"
        } else {
            "no streamed files"
        };
        let status = if live.has_status {
            host.stream_status()
        } else {
            String::new()
        };
        host.log(format!("stream: {} ({})", state, status));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        events: Vec<String>,
        lines: VecDeque<String>,
        add_ready: bool,
        add_replies: VecDeque<(i32, String)>,
        probe: Option<bool>,
        sync: i32,
        status: String,
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.events.push(format!("log {}", line));
        }
        fn chat_note(&mut self, label: &str, text: &str, danger: bool) {
            let tone = if danger { "danger" } else { "sun" };
            self.events
                .push(format!("note {} | {} | {}", label, text, tone));
        }
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.events.push(format!("blob {} {:?}", kind, body));
        }
        fn spawn_stream_worker(&mut self) {
            self.events.push("spawn".into());
        }
        fn fetch_stream_line(&mut self) -> String {
            self.lines.pop_front().unwrap_or_default()
        }
        fn stream_add_ready(&mut self) -> bool {
            self.add_ready
        }
        fn call_stream_add(&mut self, rev: &str) -> (i32, String) {
            self.events.push(format!("add {}", rev));
            self.add_replies.pop_front().unwrap_or((0, String::new()))
        }
        fn stream_sync_probe(&mut self) -> Option<bool> {
            self.events.push("probe".into());
            self.probe
        }
        fn stream_sync(&mut self) -> i32 {
            self.sync
        }
        fn stream_status(&mut self) -> String {
            self.status.clone()
        }
    }

    #[test]
    fn split_and_unhex_follow_legacy_rules() {
        assert_eq!(split(""), vec![""]);
        assert_eq!(split("a\tb\t"), vec!["a", "b", ""]);
        assert_eq!(split("ready\tf\t"), vec!["ready", "f", ""]);
        let h = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(h.len(), 64);
        let b = unhex(h);
        assert_eq!(b.len(), 32);
        assert_eq!(b[0], 0x01);
        assert_eq!(b[31], 0xef);
        assert!(unhex(&h[..63]).is_empty());
        assert!(unhex(&format!("z{}", &h[1..])).is_empty());
        assert!(unhex(&format!("{}g", &h[..63])).is_empty());
    }

    #[test]
    fn stream_changed_logs_and_serializes_worker_starts() {
        let mut h = Mock::default();
        let mut live = StreamLive::new();
        stream_changed(&mut h, &mut live, &[1, 2]);
        assert_eq!(
            h.events,
            vec![
                "log stream: the server's streamed files changed (new revision): getting them",
                "spawn",
            ]
        );
        assert!(live.running && !live.again);

        h.events.clear();
        stream_changed(&mut h, &mut live, &[]);
        assert_eq!(
            h.events,
            vec!["log stream: the server's streamed files changed (none now): getting them"]
        );
        assert!(live.running && live.again);
    }

    #[test]
    fn worker_reports_received_files_rejoin_kept_and_errors() {
        let rev = "ab".repeat(32);
        let mut h = Mock {
            add_ready: true,
            ..Default::default()
        };
        let mut live = StreamLive::new();
        h.lines.push_back(format!("ready\tname\t{}\thi", rev));
        h.add_replies
            .push_back((3, "ok\tx\t5\thi\tsomefile.html".to_string()));
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0],
            Done {
                ok: true,
                text: "3 new file(s) received (hi); join again to get the changed ones (somefile.html)".into(),
                rev: vec![0xab; 32],
            }
        );
        assert_eq!(h.events, vec!["add name"]);

        h.events.clear();
        live.done.clear();
        h.lines.push_back(format!("ready\tname\t{}", rev));
        h.add_replies.push_back((0, "ok\tx\t5\t\thi".to_string()));
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0],
            Done {
                ok: true,
                text: "no new files to load; join again to get the changed ones (hi)".into(),
                rev: vec![0xab; 32],
            }
        );

        live.done.clear();
        h.lines.push_back(format!("ready\tname\t{}", rev));
        h.add_replies.push_back((-1, String::new()));
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0],
            Done {
                ok: false,
                text: "this server's custom models changed: join again from the VI:MP launcher to get them".into(),
                rev: Vec::new(),
            }
        );

        live.done.clear();
        h.lines.push_back(format!("ready\tname\t{}", "zz".repeat(32)));
        h.add_replies.push_back((1, "a\tb\tc\td\trejoin\tignored".to_string()));
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0],
            Done {
                ok: true,
                text: "1 new file(s) received (d); join again to get the changed ones (rejoin)".into(),
                rev: Vec::new(),
            }
        );

        live.done.clear();
        h.lines.push_back("ready\tname".to_string());
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0],
            Done {
                ok: false,
                text: "could not download the changed files: name".into(),
                rev: Vec::new(),
            }
        );
    }

    #[test]
    fn worker_handles_none_missing_add_and_plain_error_line() {
        let mut h = Mock::default();
        let mut live = StreamLive::new();
        h.lines.push_back("none".to_string());
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0].text,
            "the server streams nothing now; what was loaded stays until you join again"
        );

        live.done.clear();
        h.lines.push_back("ready\tname\t00".to_string());
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0].text,
            "this server's custom models changed: join again from the VI:MP launcher to get them"
        );
        assert!(!h.events.iter().any(|e| e.starts_with("add ")));

        live.done.clear();
        h.add_ready = true;
        h.lines.push_back("error\tno vimp.exe".to_string());
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0].text,
            "could not download the changed files: no vimp.exe"
        );

        live.done.clear();
        h.lines.push_back("bare".to_string());
        work_once(&mut h, &mut live);
        assert_eq!(
            live.done[0].text,
            "could not download the changed files: bare"
        );
        assert_eq!(h.events, Vec::<String>::new());
    }

    #[test]
    fn work_loop_repeats_while_again_and_clears_running_after() {
        let mut h = Mock {
            add_ready: true,
            ..Default::default()
        };
        h.lines.push_back("none".to_string());
        h.lines.push_back("none".to_string());
        let mut live = StreamLive::new();
        live.running = true;
        live.again = true;
        work_loop(&mut h, &mut live);
        assert_eq!(live.done.len(), 2);
        assert!(!live.running && !live.again);
    }

    #[test]
    fn live_tick_notifies_watching_and_sends_32_byte_revision_blobs() {
        let mut h = Mock::default();
        let mut live = StreamLive::new();
        live.done.push_back(Done {
            ok: true,
            text: "2 new file(s) received".into(),
            rev: vec![7; 32],
        });
        live.done.push_back(Done {
            ok: true,
            text: "no new files to load".into(),
            rev: vec![1; 31],
        });
        live.done.push_back(Done {
            ok: false,
            text: "could not download the changed files: x".into(),
            rev: vec![9; 32],
        });
        stream_live_tick(&mut h, &mut live);
        assert_eq!(
            h.events,
            vec![
                "note custom models | 2 new file(s) received | sun".to_string(),
                "log stream: live change: 2 new file(s) received".to_string(),
                format!("blob 55 {:?}", vec![7u8; 32]),
                "note custom models | no new files to load | sun".to_string(),
                "log stream: live change: no new files to load".to_string(),
                "note custom models | could not download the changed files: x | danger".to_string(),
                "log stream: live change: could not download the changed files: x".to_string(),
            ]
        );
        assert!(live.watching);
        assert!(live.done.is_empty());
    }

    #[test]
    fn tick_retries_sync_probe_every_300_frames_then_logs_state_changes() {
        let mut h = Mock::default();
        let mut live = StreamLive::new();
        stream_tick(&mut h, &mut live);
        assert_eq!(h.events, vec!["probe"]);
        assert_eq!(live.looked, 1);
        assert!(!live.sync_resolved);

        h.events.clear();
        for _ in 0..299 {
            stream_tick(&mut h, &mut live);
        }
        assert!(h.events.is_empty());
        assert_eq!(live.looked, 300);
        stream_tick(&mut h, &mut live);
        assert_eq!(h.events, vec!["probe"]);
        assert_eq!(live.looked, 301);

        h.events.clear();
        h.probe = Some(true);
        h.sync = 2;
        h.status = "stream: sync: 4 bound, 1 added, 2 replaced late, 0 already loaded (kept the game's), 0 failed".into();
        live.looked = 0;
        stream_tick(&mut h, &mut live);
        assert!(live.sync_resolved && live.has_status);
        assert_eq!(
            h.events,
            vec!["probe", "log stream: on (stream: sync: 4 bound, 1 added, 2 replaced late, 0 already loaded (kept the game's), 0 failed)"]
        );
        assert_eq!(live.last, 2);

        h.events.clear();
        h.status = String::new();
        stream_tick(&mut h, &mut live);
        assert!(h.events.is_empty());
        assert!(live.last_status.is_empty());

        h.sync = 1;
        stream_tick(&mut h, &mut live);
        assert_eq!(h.events, vec!["log stream: waiting for the game ()"]);

        for (s, name) in [(-1, "off"), (0, "no streamed files"), (5, "no streamed files")] {
            h.events.clear();
            h.sync = s;
            stream_tick(&mut h, &mut live);
            assert_eq!(h.events, vec![format!("log stream: {} ()", name)]);
        }
    }

    #[test]
    fn tick_summarizes_sync_when_watching_and_requires_new_status() {
        let mut h = Mock::default();
        let mut live = StreamLive::new();
        live.sync_resolved = true;
        live.has_status = true;
        live.watching = true;
        live.last = 2;
        h.sync = 2;
        h.status =
            "stream: sync: 4 bound, 1 added, 2 replaced late, 3 already loaded (kept the game's), 4 failed"
                .into();
        stream_tick(&mut h, &mut live);
        let t = "3 in use now; 3 already shown by the game, taken when it unloads them (go far away and back) or when you join again; 4 failed (vimp_stream.log)";
        assert_eq!(
            h.events,
            vec![
                format!("note custom models | {} | danger", t),
                format!("log stream: live change: {}", t),
            ]
        );
        assert!(!live.watching);
        assert_eq!(live.last_status, h.status);

        h.events.clear();
        live.watching = true;
        stream_tick(&mut h, &mut live);
        assert!(h.events.is_empty());

        h.events.clear();
        live.watching = true;
        h.status = "stream: sync: 4 bound, 2 added, 0 replaced late, 0 already loaded (kept the game's), 0 failed".into();
        stream_tick(&mut h, &mut live);
        assert_eq!(
            h.events,
            vec![
                "note custom models | 2 in use now | sun",
                "log stream: live change: 2 in use now",
            ]
        );

        h.events.clear();
        live.watching = true;
        h.status = "something else".into();
        stream_tick(&mut h, &mut live);
        assert!(h.events.is_empty());
        assert!(live.watching);

        live.has_status = false;
        h.events.clear();
        live.watching = true;
        h.status = "stream: sync: 1 bound, 9 added, 0 replaced late, 0 already loaded (kept the game's), 0 failed".into();
        stream_tick(&mut h, &mut live);
        assert!(h.events.is_empty());
        assert!(live.watching);
    }

    #[test]
    fn summary_parser_requires_all_five_fields_and_exact_labels() {
        let ok = "stream: sync: 4 bound, 1 added, 2 replaced late, 3 already loaded (kept the game's), 4 failed";
        assert_eq!(parse_sync_summary(ok), Some([4, 1, 2, 3, 4]));
        assert_eq!(parse_sync_summary(&format!("{} trailing", ok)), Some([4, 1, 2, 3, 4]));
        assert_eq!(parse_sync_summary("stream: sync: 4 bound, 1 added, 2 replaced late, 3 already loaded (kept the game's)"), None);
        assert_eq!(parse_sync_summary("stream: sync: x bound, 1 added, 2 replaced late, 3 already loaded (kept the game's), 4 failed"), None);
        assert_eq!(parse_sync_summary("stream: sync: 4 bound, 1 added, 2 replaced late, 3 kept, 4 failed"), None);
        assert_eq!(parse_sync_summary("stream: sync: -1 bound, 1 added, 2 replaced late, 3 already loaded (kept the game's), 4 failed"), Some([u32::MAX, 1, 2, 3, 4]));
    }
}
