use crate::crashlog;
use crate::logup;

pub const K_PENDING_LIMIT: usize = 32;
pub const K_ROOM: usize = 4;

pub struct LogSend {
    pub up: logup::Sender,
    pub fed_ahead: u64,
    pub prev_checked: bool,
    pub read_open: bool,
}

impl Default for LogSend {
    fn default() -> LogSend {
        LogSend::new()
    }
}

impl LogSend {
    pub fn new() -> LogSend {
        LogSend {
            up: logup::Sender::new(),
            fed_ahead: 0,
            prev_checked: false,
            read_open: false,
        }
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn log_upload(&mut self) -> bool;
    fn log_upload_previous(&mut self) -> bool;
    fn log_previous_kb(&mut self) -> i32;
    fn prev_log(&mut self) -> String;
    fn prev_unclean(&mut self) -> bool;
    fn prev_log_origin(&mut self) -> String;
    fn crash_log_scope(&mut self) -> String;
    fn log_name(&mut self) -> String;
    fn open_previous(&mut self) -> bool;
    fn previous_identity(&mut self) -> crashlog::LogIdentity;
    fn read_tail(&mut self, limit: usize) -> String;
    fn close_previous(&mut self);
    fn open_own_log(&mut self) -> bool;
    fn seek_own(&mut self, pos: i64) -> bool;
    fn read_own(&mut self, buf: &mut [u8]) -> usize;
    fn clear_own_err(&mut self);
    fn close_own_log(&mut self);
    fn pending(&mut self) -> usize;
    fn send_blob(&mut self, kind: u8, data: Vec<u8>);
    fn log(&mut self, line: String);
}

pub fn previous<H: Host>(host: &mut H) -> String {
    let prev_log = host.prev_log();
    if prev_log.is_empty()
        || !crashlog::may_open_previous(
            host.my_id() >= 0,
            host.prev_unclean(),
            host.log_upload(),
            host.log_upload_previous(),
            &host.prev_log_origin(),
            &host.crash_log_scope(),
        )
    {
        return String::new();
    }
    if !host.open_previous() {
        return String::new();
    }
    let kb = host.log_previous_kb();
    let cap = if kb < 0 { 0 } else { kb as usize * 1024 };
    let origin = host.prev_log_origin();
    let scope = host.crash_log_scope();
    let identity = host.previous_identity();
    let cut = crashlog::read_attributed_tail(&origin, &scope, identity, cap, |limit| {
        host.read_tail(limit + 1)
    });
    host.close_previous();
    if cut.is_empty() {
        return String::new();
    }
    let head = format!(
        "----- the last session of this game ({}), which did not close cleanly: its last {} KB -----\r\n",
        prev_log,
        cut.len() / 1024
    );
    let tail = "----- end of the last session; this session's log from here -----\r\n";
    format!("{}{}{}", head, cut, tail)
}

impl LogSend {
    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.up = logup::Sender::new();
        if host.log_upload() {
            host.send_blob(logup::KIND_HELLO_LOGS, Vec::new());
        }
    }

    pub fn reset<H: Host>(&mut self, host: &mut H) {
        self.up = logup::Sender::new();
        if self.read_open {
            host.close_own_log();
        }
        self.read_open = false;
    }

    pub fn on_blob<H: Host>(&mut self, host: &mut H, kind: u8, now: u64) -> bool {
        if kind != logup::KIND_HELLO_LOGS {
            return false;
        }
        if host.my_id() < 0 || !host.log_upload() || self.up.asked {
            return true;
        }
        self.reset(host);
        if !host.open_own_log() {
            let name = host.log_name();
            host.log(format!(
                "log: this server keeps its players' logs, but {} cannot be read: none sent",
                name
            ));
            return true;
        }
        self.read_open = true;
        self.up.start(now);
        self.fed_ahead = 0;
        if !self.prev_checked {
            self.prev_checked = true;
            let excerpt = previous(host);
            if !excerpt.is_empty() {
                self.up.feed(excerpt.as_bytes());
                self.fed_ahead = excerpt.len() as u64;
                host.log(format!(
                    "log: the end of the last session's log from this server ({} KB) goes first (log_upload_previous=0: not)",
                    excerpt.len() / 1024
                ));
            }
        }
        let name = host.log_name();
        host.log(format!(
            "log: this server keeps its players' logs: {} is sent to it from its first line (log_upload=0: not)",
            name
        ));
        true
    }

    pub fn step<H: Host>(&mut self, host: &mut H, now: u64) {
        if !self.up.asked || !self.read_open {
            return;
        }
        if self.up.wants_more() {
            let mut buf = vec![0u8; logup::K_READ_AHEAD];
            let pos = self.up.read_to.wrapping_sub(self.fed_ahead) as i64;
            host.seek_own(pos);
            let n = host.read_own(&mut buf);
            if n > 0 {
                let take = n.min(buf.len());
                self.up.feed(&buf[..take]);
            }
            host.clear_own_err();
        }
        let room = if host.pending() < K_PENDING_LIMIT {
            K_ROOM
        } else {
            0
        };
        self.up.pump(now, room, |piece| {
            host.send_blob(logup::KIND_LOG, piece.to_vec());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        my_id: i32,
        log_upload: bool,
        log_upload_previous: bool,
        log_previous_kb: i32,
        prev_log: String,
        prev_unclean: bool,
        prev_origin: String,
        scope: String,
        log_name: String,
        prev_file_open: bool,
        prev_content: Vec<u8>,
        prev_identity: crashlog::LogIdentity,
        prev_opens: usize,
        prev_closes: usize,
        prev_limits: Vec<usize>,
        own_open_ok: bool,
        own_open: bool,
        own_opens: usize,
        own_closes: usize,
        own_content: Vec<u8>,
        own_pos: usize,
        own_seek_ok: bool,
        own_seeks: Vec<i64>,
        own_reads: usize,
        own_clears: usize,
        pending: usize,
        blobs: Vec<(u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            let identity = crashlog::LogIdentity {
                volume: 1,
                index: [0xAB; 16],
                created: 123,
            };
            Mock {
                my_id: 4,
                log_upload: true,
                log_upload_previous: true,
                log_previous_kb: 16,
                prev_log: "vimp-anterior.log".to_string(),
                prev_unclean: true,
                prev_origin: crashlog::origin_line("srv.example:2200", identity),
                scope: "srv.example:2200".to_string(),
                log_name: "vimp.log".to_string(),
                prev_file_open: true,
                prev_content: Vec::new(),
                prev_identity: identity,
                prev_opens: 0,
                prev_closes: 0,
                prev_limits: Vec::new(),
                own_open_ok: true,
                own_open: false,
                own_opens: 0,
                own_closes: 0,
                own_content: Vec::new(),
                own_pos: 0,
                own_seek_ok: true,
                own_seeks: Vec::new(),
                own_reads: 0,
                own_clears: 0,
                pending: 0,
                blobs: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn log_upload(&mut self) -> bool {
            self.log_upload
        }
        fn log_upload_previous(&mut self) -> bool {
            self.log_upload_previous
        }
        fn log_previous_kb(&mut self) -> i32 {
            self.log_previous_kb
        }
        fn prev_log(&mut self) -> String {
            self.prev_log.clone()
        }
        fn prev_unclean(&mut self) -> bool {
            self.prev_unclean
        }
        fn prev_log_origin(&mut self) -> String {
            self.prev_origin.clone()
        }
        fn crash_log_scope(&mut self) -> String {
            self.scope.clone()
        }
        fn log_name(&mut self) -> String {
            self.log_name.clone()
        }
        fn open_previous(&mut self) -> bool {
            self.prev_opens += 1;
            self.prev_file_open
        }
        fn previous_identity(&mut self) -> crashlog::LogIdentity {
            self.prev_identity
        }
        fn read_tail(&mut self, limit: usize) -> String {
            self.prev_limits.push(limit);
            if limit == 0 || self.prev_content.is_empty() {
                return String::new();
            }
            let bytes = self.prev_content.len().min(limit);
            let start = self.prev_content.len() - bytes;
            String::from_utf8_lossy(&self.prev_content[start..]).into_owned()
        }
        fn close_previous(&mut self) {
            self.prev_closes += 1;
        }
        fn open_own_log(&mut self) -> bool {
            self.own_opens += 1;
            if !self.own_open_ok {
                return false;
            }
            self.own_open = true;
            self.own_pos = 0;
            true
        }
        fn seek_own(&mut self, pos: i64) -> bool {
            self.own_seeks.push(pos);
            if !self.own_seek_ok || pos < 0 {
                return false;
            }
            self.own_pos = pos as usize;
            true
        }
        fn read_own(&mut self, buf: &mut [u8]) -> usize {
            self.own_reads += 1;
            if self.own_pos >= self.own_content.len() {
                return 0;
            }
            let n = buf.len().min(self.own_content.len() - self.own_pos);
            buf[..n].copy_from_slice(&self.own_content[self.own_pos..self.own_pos + n]);
            self.own_pos += n;
            n
        }
        fn clear_own_err(&mut self) {
            self.own_clears += 1;
        }
        fn close_own_log(&mut self) {
            self.own_closes += 1;
            self.own_open = false;
        }
        fn pending(&mut self) -> usize {
            self.pending
        }
        fn send_blob(&mut self, kind: u8, data: Vec<u8>) {
            self.blobs.push((kind, data));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn previous_returns_head_excerpt_and_tail_around_the_attributed_content() {
        let mut h = Mock::new();
        let marker = h.prev_origin.clone();
        let mut content = marker.into_bytes();
        let pad = 2048usize.saturating_sub(content.len());
        content.extend(std::iter::repeat(b'a').take(pad));
        content.push(b'\n');
        h.prev_content = content.clone();
        assert_eq!(content.len(), 2049);
        let cut = String::from_utf8(content).unwrap();
        let got = previous(&mut h);
        let expected = format!(
            "----- the last session of this game (vimp-anterior.log), which did not close cleanly: its last 2 KB -----\r\n{}----- end of the last session; this session's log from here -----\r\n",
            cut
        );
        assert_eq!(got, expected);
        assert_eq!(h.prev_opens, 1);
        assert_eq!(h.prev_closes, 1);
        assert_eq!(h.prev_limits, vec![16 * 1024 + 1]);
    }

    #[test]
    fn previous_gates_on_join_upload_unclean_marker_and_open() {
        let mut h = Mock::new();
        h.my_id = -1;
        assert!(previous(&mut h).is_empty());
        assert_eq!(h.prev_opens, 0);

        let mut h = Mock::new();
        h.prev_log.clear();
        assert!(previous(&mut h).is_empty());
        assert_eq!(h.prev_opens, 0);

        let mut h = Mock::new();
        h.prev_unclean = false;
        assert!(previous(&mut h).is_empty());

        let mut h = Mock::new();
        h.log_upload = false;
        assert!(previous(&mut h).is_empty());

        let mut h = Mock::new();
        h.log_upload_previous = false;
        assert!(previous(&mut h).is_empty());

        let mut h = Mock::new();
        h.prev_origin = crashlog::origin_line("other-scope", h.prev_identity);
        assert!(previous(&mut h).is_empty());
        assert_eq!(h.prev_opens, 0);

        let mut h = Mock::new();
        h.prev_file_open = false;
        assert!(previous(&mut h).is_empty());
        assert_eq!(h.prev_opens, 1);
        assert_eq!(h.prev_closes, 0);

        let mut h = Mock::new();
        h.prev_identity = crashlog::LogIdentity {
            volume: 9,
            ..h.prev_identity
        };
        h.prev_content = b"line one\n".to_vec();
        assert!(previous(&mut h).is_empty());
        assert_eq!(h.prev_opens, 1);
        assert_eq!(h.prev_closes, 1);
        assert!(h.prev_limits.is_empty());
    }

    #[test]
    fn previous_honours_zero_cap_and_non_positive_kb() {
        let mut h = Mock::new();
        h.log_previous_kb = 0;
        h.prev_content = b"line\n".to_vec();
        assert!(previous(&mut h).is_empty());
        assert!(h.prev_limits.is_empty());
        assert_eq!(h.prev_closes, 1);

        let mut h = Mock::new();
        h.log_previous_kb = -5;
        h.prev_content = b"line\n".to_vec();
        assert!(previous(&mut h).is_empty());
        assert!(h.prev_limits.is_empty());
        assert_eq!(h.prev_closes, 1);
    }

    #[test]
    fn hello_resets_and_announces_only_when_upload_enabled() {
        let mut h = Mock::new();
        let mut send = LogSend::new();
        send.up.start(100);
        send.hello(&mut h);
        assert!(!send.up.asked);
        assert_eq!(send.up.read_to, 0);
        assert_eq!(h.blobs, vec![(logup::KIND_HELLO_LOGS, Vec::new())]);

        h.blobs.clear();
        h.log_upload = false;
        send.up.start(200);
        send.hello(&mut h);
        assert!(!send.up.asked);
        assert!(h.blobs.is_empty());
    }

    #[test]
    fn on_blob_gates_kind_id_upload_and_repeat_requests() {
        let mut h = Mock::new();
        let mut send = LogSend::new();
        send.up.start(50);
        assert!(!send.on_blob(&mut h, logup::KIND_LOG, 100));
        assert!(send.up.asked);
        assert_eq!(h.logs.len(), 0);
        assert_eq!(h.own_opens, 0);

        send.up.asked = false;
        h.my_id = -1;
        assert!(send.on_blob(&mut h, logup::KIND_HELLO_LOGS, 100));
        assert_eq!(h.own_opens, 0);
        assert!(h.logs.is_empty());

        h.my_id = 3;
        h.log_upload = false;
        assert!(send.on_blob(&mut h, logup::KIND_HELLO_LOGS, 100));
        assert_eq!(h.own_opens, 0);
        assert!(h.logs.is_empty());

        h.log_upload = true;
        send.up.start(60);
        assert!(send.on_blob(&mut h, logup::KIND_HELLO_LOGS, 100));
        assert_eq!(h.own_opens, 0);
        assert!(h.logs.is_empty());
        assert!(!send.read_open);
    }

    #[test]
    fn on_blob_reports_unreadable_own_log_and_leaves_sender_unasked() {
        let mut h = Mock::new();
        h.own_open_ok = false;
        let mut send = LogSend::new();
        assert!(send.on_blob(&mut h, logup::KIND_HELLO_LOGS, 100));
        assert_eq!(h.own_opens, 1);
        assert!(!send.up.asked);
        assert!(!send.read_open);
        assert_eq!(
            h.logs,
            vec!["log: this server keeps its players' logs, but vimp.log cannot be read: none sent"]
        );
    }

    #[test]
    fn on_blob_feeds_the_previous_excerpt_once_then_logs_the_own_log() {
        let mut h = Mock::new();
        let marker = h.prev_origin.clone();
        let mut content = marker.into_bytes();
        content.extend(std::iter::repeat(b'b').take(1500));
        content.push(b'\n');
        h.prev_content = content.clone();
        let mut send = LogSend::new();
        assert!(send.on_blob(&mut h, logup::KIND_HELLO_LOGS, 1000));
        assert!(send.read_open);
        assert!(send.up.asked);
        assert!(send.prev_checked);
        let mut excerpt = format!(
            "----- the last session of this game (vimp-anterior.log), which did not close cleanly: its last {} KB -----\r\n",
            content.len() / 1024
        )
        .into_bytes();
        excerpt.extend_from_slice(&content);
        excerpt.extend_from_slice(
            b"----- end of the last session; this session's log from here -----\r\n",
        );
        assert_eq!(send.fed_ahead as usize, excerpt.len());
        assert_eq!(send.up.read_to as usize, excerpt.len());
        assert!(!send.up.carry.is_empty());
        assert_eq!(h.own_opens, 1);
        assert_eq!(h.prev_opens, 1);
        assert_eq!(h.prev_closes, 1);
        let kb = excerpt.len() / 1024;
        assert_eq!(
            h.logs,
            vec![
                format!(
                    "log: the end of the last session's log from this server ({} KB) goes first (log_upload_previous=0: not)",
                    kb
                ),
                "log: this server keeps its players' logs: vimp.log is sent to it from its first line (log_upload=0: not)".to_string()
            ]
        );

        send.reset(&mut h);
        assert_eq!(h.own_closes, 1);
        assert!(!send.read_open);
        assert!(!send.up.asked);

        h.prev_opens = 0;
        h.logs.clear();
        h.prev_content.clear();
        assert!(send.on_blob(&mut h, logup::KIND_HELLO_LOGS, 2000));
        assert_eq!(h.prev_opens, 0);
        assert_eq!(send.fed_ahead, 0);
        assert_eq!(send.up.read_to, 0);
        assert_eq!(
            h.logs,
            vec!["log: this server keeps its players' logs: vimp.log is sent to it from its first line (log_upload=0: not)"]
        );
    }

    #[test]
    fn step_seeks_from_the_end_of_the_previous_excerpt_and_streams_log_pieces() {
        let mut h = Mock::new();
        let marker = h.prev_origin.clone();
        let mut content = marker.into_bytes();
        content.extend(std::iter::repeat(b'p').take(1100));
        content.push(b'\n');
        h.prev_content = content.clone();
        h.own_content = b"line one\nline two\n".to_vec();
        let mut send = LogSend::new();
        assert!(send.on_blob(&mut h, logup::KIND_HELLO_LOGS, 1000));
        send.step(&mut h, 1000);
        let mut excerpt = format!(
            "----- the last session of this game (vimp-anterior.log), which did not close cleanly: its last {} KB -----\r\n",
            content.len() / 1024
        )
        .into_bytes();
        excerpt.extend_from_slice(&content);
        excerpt.extend_from_slice(
            b"----- end of the last session; this session's log from here -----\r\n",
        );
        let mut all = excerpt;
        all.extend_from_slice(b"line one\nline two\n");
        let payload: Vec<u8> = h
            .blobs
            .iter()
            .filter(|(k, _)| *k == logup::KIND_LOG)
            .flat_map(|(_, d)| d.clone())
            .collect();
        assert_eq!(payload, all);
        assert_eq!(h.own_seeks, vec![0]);
        assert_eq!(h.own_reads, 1);
        assert_eq!(h.own_clears, 1);
        assert!(send.up.carry.is_empty());

        h.blobs.clear();
        send.step(&mut h, 1100);
        assert_eq!(h.own_seeks, vec![0, 18]);
        assert_eq!(h.own_reads, 2);
        assert_eq!(h.own_clears, 2);
        assert!(h.blobs.is_empty());
    }

    #[test]
    fn step_waits_for_asked_open_log_and_delays_pieces_while_the_lane_is_busy() {
        let mut h = Mock::new();
        let mut send = LogSend::new();
        send.step(&mut h, 100);
        assert!(h.own_seeks.is_empty());

        h.own_content = b"abc\n".to_vec();
        assert!(send.on_blob(&mut h, logup::KIND_HELLO_LOGS, 100));
        send.read_open = false;
        send.step(&mut h, 100);
        assert!(h.own_seeks.is_empty());
        send.read_open = true;

        h.pending = 32;
        send.step(&mut h, 100);
        assert_eq!(h.own_seeks, vec![0]);
        assert_eq!(h.own_reads, 1);
        assert!(h.blobs.is_empty());
        assert_eq!(send.up.carry, b"abc\n");

        h.pending = 31;
        send.step(&mut h, 100);
        assert_eq!(h.own_seeks, vec![0, 4]);
        assert_eq!(h.own_reads, 2);
        assert_eq!(h.blobs, vec![(logup::KIND_LOG, b"abc\n".to_vec())]);
        assert!(send.up.carry.is_empty());
    }
}
