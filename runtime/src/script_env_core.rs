use crate::concore::Level;
use crate::logtree::cut_to;
use crate::server_endpoint;

pub const CONLOG_CUT: usize = 16384;
pub const FILE_CUT: usize = 4096;
pub const LOGFILE_CUT: usize = 1023;

pub trait Host {
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn pending(&mut self) -> usize;
    fn log(&mut self, line: String);
    fn log_to_file(&mut self, line: String);
    fn my_id(&mut self) -> i32;
    fn conlog_push(&mut self, text: &str, level: Level);
    fn my_name(&mut self) -> String;
    fn sock_open(&mut self) -> bool;
    fn server_addr(&mut self) -> (Vec<u8>, i32);
    fn game_version(&mut self) -> u32;
}

fn logfile_cut(line: &str) -> &str {
    if line.len() <= LOGFILE_CUT {
        return line;
    }
    let mut end = LOGFILE_CUT;
    while end > 0 && !line.is_char_boundary(end) {
        end -= 1;
    }
    &line[..end]
}

pub fn send_blob<H: Host>(host: &mut H, kind: u8, body: &[u8]) {
    host.send_blob(kind, body);
}

pub fn pending<H: Host>(host: &mut H) -> usize {
    host.pending()
}

pub fn log<H: Host>(host: &mut H, line: &str) {
    host.log(line.to_string());
}

pub fn log_file<H: Host>(host: &mut H, line: &str) {
    let cut = logfile_cut(line).to_string();
    host.log_to_file(cut);
}

pub fn say<H: Host>(host: &mut H, line: &str, level: Level) {
    host.conlog_push(&cut_to(line, CONLOG_CUT), level);
    host.log_to_file(cut_to(line, FILE_CUT));
}

pub fn my_server_id<H: Host>(host: &mut H) -> i32 {
    host.my_id()
}

pub fn my_name<H: Host>(host: &mut H) -> String {
    host.my_name()
}

pub fn server_endpoint<H: Host>(host: &mut H) -> String {
    if host.my_id() < 0 || !host.sock_open() {
        return String::new();
    }
    let (addr, len) = host.server_addr();
    server_endpoint::numeric(&addr, len)
}

pub fn game_build<H: Host>(host: &mut H) -> u32 {
    host.game_version()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server_endpoint::{AF_INET, STORAGE_LEN};

    struct Mock {
        calls: Vec<String>,
        pending: usize,
        id: i32,
        open: bool,
        addr: Vec<u8>,
        len: i32,
        name: String,
        version: u32,
        pushed: Vec<(String, Level)>,
        file: Vec<String>,
        logged: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                pending: 0,
                id: 1,
                open: true,
                addr: vec![0u8; STORAGE_LEN as usize],
                len: 16,
                name: "me".into(),
                version: 1794606036,
                pushed: Vec::new(),
                file: Vec::new(),
                logged: Vec::new(),
            }
        }

        fn v4(&mut self, addr: [u8; 4], port: u16) {
            let mut s = vec![0u8; STORAGE_LEN as usize];
            s[0..2].copy_from_slice(&AF_INET.to_le_bytes());
            s[2..4].copy_from_slice(&port.to_be_bytes());
            s[4..8].copy_from_slice(&addr);
            self.addr = s;
        }
    }

    impl Host for Mock {
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.calls.push(format!("blob {} {:?}", kind, body));
        }
        fn pending(&mut self) -> usize {
            self.pending
        }
        fn log(&mut self, line: String) {
            self.logged.push(line);
        }
        fn log_to_file(&mut self, line: String) {
            self.calls.push(format!("file {}", line.len()));
            self.file.push(line);
        }
        fn my_id(&mut self) -> i32 {
            self.calls.push(format!("my_id {}", self.id));
            self.id
        }
        fn conlog_push(&mut self, text: &str, level: Level) {
            self.calls.push(format!("conlog {}", text.len()));
            self.pushed.push((text.to_string(), level));
        }
        fn my_name(&mut self) -> String {
            self.name.clone()
        }
        fn sock_open(&mut self) -> bool {
            self.calls.push(format!("open {}", self.open));
            self.open
        }
        fn server_addr(&mut self) -> (Vec<u8>, i32) {
            self.calls.push("addr".into());
            (self.addr.clone(), self.len)
        }
        fn game_version(&mut self) -> u32 {
            self.version
        }
    }

    #[test]
    fn simple_forwarders_pass_values_through() {
        let mut h = Mock::new();
        send_blob(&mut h, 7, &[1, 2, 3]);
        assert_eq!(h.pending(), 0);
        h.pending = 12;
        assert_eq!(pending(&mut h), 12);
        log(&mut h, "hello");
        assert_eq!(h.logged, vec!["hello".to_string()]);
        assert_eq!(my_server_id(&mut h), 1);
        assert_eq!(my_name(&mut h), "me");
        assert_eq!(game_build(&mut h), 1794606036);
        assert_eq!(h.calls[0], "blob 7 [1, 2, 3]");
    }

    #[test]
    fn log_file_truncates_at_1023_by_char_boundary() {
        let mut h = Mock::new();
        let short = "a".repeat(1023);
        log_file(&mut h, &short);
        assert_eq!(h.file[0], short);

        let long = "b".repeat(2000);
        log_file(&mut h, &long);
        assert_eq!(h.file[1], "b".repeat(1023));

        let mut boundary = "a".repeat(1022);
        boundary.push('é');
        boundary.push('z');
        log_file(&mut h, &boundary);
        assert_eq!(h.file[2], "a".repeat(1022), "cut does not split the two-byte char");
    }

    #[test]
    fn say_cuts_console_at_16384_and_file_at_4096_with_level() {
        let mut h = Mock::new();
        let long = "x".repeat(20000);
        say(&mut h, &long, Level::Warn);
        assert_eq!(h.pushed.len(), 1);
        assert_eq!(h.pushed[0].0.len(), 16384);
        assert_eq!(h.pushed[0].1, Level::Warn);
        assert_eq!(h.file[0].len(), 4096);

        let mut edge = "a".repeat(4095);
        edge.push('é');
        edge.push('b');
        let mut h = Mock::new();
        say(&mut h, &edge, Level::Reply);
        assert_eq!(h.pushed[0].0.len(), edge.len());
        assert_eq!(h.file[0].len(), 4095);
    }

    #[test]
    fn server_endpoint_requires_online_id_and_open_socket() {
        let mut h = Mock::new();
        h.id = -1;
        assert_eq!(server_endpoint(&mut h), "");
        assert_eq!(h.calls, vec!["my_id -1".to_string()]);

        let mut h = Mock::new();
        h.open = false;
        assert_eq!(server_endpoint(&mut h), "");
        assert_eq!(h.calls, vec!["my_id 1".to_string(), "open false".to_string()]);

        let mut h = Mock::new();
        h.v4([127, 0, 0, 1], 7788);
        h.len = 16;
        assert_eq!(server_endpoint(&mut h), "127.0.0.1:7788");
        assert_eq!(
            h.calls,
            vec!["my_id 1".to_string(), "open true".to_string(), "addr".to_string()]
        );
    }

    #[test]
    fn server_endpoint_empty_for_bad_length() {
        let mut h = Mock::new();
        h.v4([1, 2, 3, 4], 99);
        h.len = 1;
        assert_eq!(server_endpoint(&mut h), "");
    }
}
