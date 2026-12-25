use crate::boot;
use crate::wire;

pub const K_DEFAULT_PORT: &str = "7788";
pub const K_INVALID_SOCKET: i64 = -1;
pub const K_HELLO: u8 = 1;
pub const K_INFO: u8 = 6;
pub const K_AF_UNSPEC: i32 = 0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub family: i32,
    pub addr: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetCount {
    pub sent: u32,
    pub got: u32,
    pub sent_bytes: u64,
    pub got_bytes: u64,
}

pub trait Host: boot::Host {
    fn wsa_startup(&mut self) -> bool;
    fn getaddrinfo(&mut self, host: &str, port: &str) -> Option<Resolved>;
    fn socket(&mut self, family: i32) -> i64;
    fn set_nonblocking(&mut self, sock: i64);
    fn disable_udp_connreset(&mut self, sock: i64);
    fn last_error(&mut self) -> i32;
    fn send_to(&mut self, sock: i64, data: &[u8], server: &Resolved);
}

pub struct Net {
    pub socket: i64,
    pub server: Option<Resolved>,
    pub server_len: i32,
    pub net: NetCount,
    pub net_want: u8,
    pub net_caps: u8,
    pub session_token: u32,
    pub quant_dec: wire::QuantDecoder,
}

impl Default for Net {
    fn default() -> Self {
        Net {
            socket: K_INVALID_SOCKET,
            server: None,
            server_len: 0,
            net: NetCount::default(),
            net_want: 0,
            net_caps: 0,
            session_token: 0,
            quant_dec: wire::QuantDecoder::default(),
        }
    }
}

pub fn split_host_port(server: &str) -> (String, String) {
    let colon = server.rfind(':');
    if let Some(c) = colon {
        if server.find(':') == Some(c) {
            return (
                server[..c].to_string(),
                server[c + 1..].to_string(),
            );
        }
    }
    (server.to_string(), K_DEFAULT_PORT.to_string())
}

impl Net {
    pub fn open_socket<H: Host>(
        &mut self,
        b: &mut boot::Boot,
        host: &mut H,
        cfg_server: &str,
    ) -> bool {
        if !host.wsa_startup() {
            b.logf(host, "WSAStartup failed");
            return false;
        }
        let (name, port) = split_host_port(cfg_server);
        let resolved = match host.getaddrinfo(&name, &port) {
            Some(r) if !r.addr.is_empty() => r,
            _ => {
                b.logf(host, &format!("cannot resolve {}", cfg_server));
                return false;
            }
        };
        self.server_len = resolved.addr.len() as i32;
        self.server = Some(resolved.clone());
        let sock = host.socket(resolved.family);
        if sock == K_INVALID_SOCKET {
            let err = host.last_error();
            b.logf(host, &format!("socket failed: {}", err));
            return false;
        }
        self.socket = sock;
        host.set_nonblocking(sock);
        host.disable_udp_connreset(sock);
        b.logf(host, &format!("socket ready for {}", cfg_server));
        true
    }

    pub fn send_msg<H: Host>(&mut self, host: &mut H, data: &[u8]) {
        if self.socket == K_INVALID_SOCKET {
            return;
        }
        let tok = self.session_token;
        if tok != 0 && data.len() >= 3 && data[2] != K_HELLO && data[2] != K_INFO {
            let wrapped = wire::wrap_token(tok, data);
            self.net.sent += 1;
            self.net.sent_bytes += wrapped.len() as u64;
            if let Some(server) = &self.server {
                host.send_to(self.socket, &wrapped, server);
            }
            return;
        }
        self.net.sent += 1;
        self.net.sent_bytes += data.len() as u64;
        if let Some(server) = &self.server {
            host.send_to(self.socket, data, server);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crashlog::LogIdentity;
    use std::collections::BTreeMap;

    struct Mock {
        wsa: bool,
        resolve: Option<Resolved>,
        sock: i64,
        err: i32,
        calls: Vec<String>,
        console: Vec<String>,
        inbox: BTreeMap<String, Vec<u8>>,
        sent: Vec<(i64, Vec<u8>, Resolved)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                wsa: true,
                resolve: Some(Resolved {
                    family: 2,
                    addr: vec![127, 0, 0, 1, 0x1e, 0x6c],
                }),
                sock: 5,
                err: 0,
                calls: Vec::new(),
                console: Vec::new(),
                inbox: BTreeMap::new(),
                sent: Vec::new(),
            }
        }
    }

    impl boot::Host for Mock {
        fn env(&mut self, _name: &str) -> Option<String> {
            None
        }
        fn ini_get(&mut self, _s: &str, _k: &str, def: &str, _p: &str) -> String {
            def.to_string()
        }
        fn stream_state(&mut self) -> Option<i32> {
            None
        }
        fn random_bytes(&mut self, _len: usize) -> Option<Vec<u8>> {
            None
        }
        fn create_dir(&mut self, _dir: &str) {}
        fn read_file(&mut self, path: &str) -> Option<Vec<u8>> {
            self.inbox.get(path).cloned()
        }
        fn write_file(&mut self, _path: &str, _data: &[u8]) -> bool {
            true
        }
        fn append_file(&mut self, _path: &str, _data: &[u8]) -> bool {
            true
        }
        fn move_replace(&mut self, _from: &str, _to: &str) -> bool {
            false
        }
        fn file_exists(&mut self, _path: &str) -> bool {
            false
        }
        fn local_time(&mut self) -> (u32, u32, u32, u32) {
            (1, 2, 3, 4)
        }
        fn log_server_time(&mut self) -> Option<u32> {
            None
        }
        fn trace_log_line(&mut self, _line: &str) {}
        fn trace_skips_legacy(&self) -> bool {
            false
        }
        fn console_push(&mut self, line: &str) {
            self.console.push(line.to_string());
        }
        fn log_open(&mut self, _path: &str) -> bool {
            false
        }
        fn log_write(&mut self, _text: &str) {}
        fn log_open_marker(&mut self, _path: &str) -> bool {
            false
        }
        fn log_marker_write(&mut self, _text: &str) {}
        fn log_identity(&mut self, _path: &str) -> Option<LogIdentity> {
            None
        }
        fn file_tail(&mut self, _path: &str, _limit: usize) -> Option<String> {
            None
        }
    }

    impl Host for Mock {
        fn wsa_startup(&mut self) -> bool {
            self.calls.push("wsa".to_string());
            self.wsa
        }
        fn getaddrinfo(&mut self, host: &str, port: &str) -> Option<Resolved> {
            self.calls.push(format!("resolve:{}:{}", host, port));
            self.resolve.clone()
        }
        fn socket(&mut self, family: i32) -> i64 {
            self.calls.push(format!("socket:{}", family));
            self.sock
        }
        fn set_nonblocking(&mut self, sock: i64) {
            self.calls.push(format!("nonblock:{}", sock));
        }
        fn disable_udp_connreset(&mut self, sock: i64) {
            self.calls.push(format!("connreset:{}", sock));
        }
        fn last_error(&mut self) -> i32 {
            self.err
        }
        fn send_to(&mut self, sock: i64, data: &[u8], server: &Resolved) {
            self.sent.push((sock, data.to_vec(), server.clone()));
        }
    }

    #[test]
    fn host_port_split_rules() {
        assert_eq!(
            split_host_port("127.0.0.1:7788"),
            ("127.0.0.1".to_string(), "7788".to_string())
        );
        assert_eq!(
            split_host_port("example.com"),
            ("example.com".to_string(), "7788".to_string())
        );
        assert_eq!(
            split_host_port("[::1]:9000"),
            ("[::1]:9000".to_string(), "7788".to_string())
        );
        assert_eq!(
            split_host_port("::1"),
            ("::1".to_string(), "7788".to_string())
        );
        assert_eq!(
            split_host_port("host:"),
            ("host".to_string(), String::new())
        );
    }

    #[test]
    fn open_socket_success_sequence_and_logs() {
        let mut m = Mock::new();
        let mut b = boot::Boot::new();
        let mut n = Net::default();
        assert!(n.open_socket(&mut b, &mut m, "127.0.0.1:7788"));
        assert_eq!(
            m.calls,
            vec![
                "wsa",
                "resolve:127.0.0.1:7788",
                "socket:2",
                "nonblock:5",
                "connreset:5"
            ]
        );
        assert_eq!(n.socket, 5);
        assert_eq!(n.server_len, 6);
        assert_eq!(n.server.as_ref().unwrap().addr, vec![127, 0, 0, 1, 0x1e, 0x6c]);
        assert_eq!(m.console, vec!["socket ready for 127.0.0.1:7788"]);
    }

    #[test]
    fn open_socket_failure_paths() {
        let mut m = Mock::new();
        m.wsa = false;
        let mut b = boot::Boot::new();
        let mut n = Net::default();
        assert!(!n.open_socket(&mut b, &mut m, "host:1"));
        assert_eq!(n.socket, K_INVALID_SOCKET);
        assert_eq!(m.console, vec!["WSAStartup failed"]);
        assert_eq!(m.calls, vec!["wsa"]);

        let mut m = Mock::new();
        m.resolve = None;
        let mut b = boot::Boot::new();
        let mut n = Net::default();
        assert!(!n.open_socket(&mut b, &mut m, "bad.example:99"));
        assert_eq!(m.console, vec!["cannot resolve bad.example:99"]);
        assert_eq!(m.calls, vec!["wsa", "resolve:bad.example:99"]);

        let mut m = Mock::new();
        m.resolve = Some(Resolved {
            family: 2,
            addr: Vec::new(),
        });
        let mut b = boot::Boot::new();
        let mut n = Net::default();
        assert!(!n.open_socket(&mut b, &mut m, "empty:1"));
        assert_eq!(m.console, vec!["cannot resolve empty:1"]);

        let mut m = Mock::new();
        m.sock = K_INVALID_SOCKET;
        m.err = 10049;
        let mut b = boot::Boot::new();
        let mut n = Net::default();
        assert!(!n.open_socket(&mut b, &mut m, "host:1"));
        assert_eq!(n.socket, K_INVALID_SOCKET);
        assert_eq!(n.server_len, 6);
        assert!(n.server.is_some());
        assert_eq!(m.console, vec!["socket failed: 10049"]);
        assert_eq!(m.calls, vec!["wsa", "resolve:host:1", "socket:2"]);
    }

    #[test]
    fn send_msg_wraps_only_marked_messages_with_token() {
        let mut m = Mock::new();
        let mut n = Net::default();
        n.send_msg(&mut m, &[b'V', b'M', K_HELLO, 1, 2]);
        assert!(m.sent.is_empty());
        assert_eq!(n.net, NetCount::default());

        let mut b = boot::Boot::new();
        assert!(n.open_socket(&mut b, &mut m, "127.0.0.1:7788"));
        let srv = n.server.clone().unwrap();
        n.session_token = 0xDEADBEEF;
        n.send_msg(&mut m, &[b'V', b'M', K_HELLO, 1, 2]);
        n.send_msg(&mut m, &[b'V', b'M', K_INFO, 3]);
        n.send_msg(&mut m, &[b'V', b'M']);
        assert_eq!(n.net.sent, 3);
        assert_eq!(n.net.sent_bytes, 11);
        assert_eq!(m.sent.len(), 3);
        assert_eq!(m.sent[0].1, vec![b'V', b'M', K_HELLO, 1, 2]);
        assert_eq!(m.sent[1].1, vec![b'V', b'M', K_INFO, 3]);
        assert_eq!(m.sent[2].1, vec![b'V', b'M']);
        for s in &m.sent {
            assert_eq!(s.0, 5);
            assert_eq!(s.2, srv);
        }

        let raw = vec![b'V', b'M', 2, 9, 9];
        let wrapped = wire::wrap_token(0xDEADBEEF, &raw);
        n.send_msg(&mut m, &raw);
        assert_eq!(n.net.sent, 4);
        assert_eq!(n.net.sent_bytes, 11 + wrapped.len() as u64);
        assert_eq!(m.sent[3].1, wrapped);
        assert_ne!(m.sent[3].1, raw);

        n.session_token = 0;
        n.send_msg(&mut m, &raw);
        assert_eq!(m.sent[4].1, raw);
        assert_eq!(n.net.sent, 5);
        assert_eq!(n.net.sent_bytes, 11 + wrapped.len() as u64 + 5);
    }

    #[test]
    fn quant_decoder_starts_empty() {
        let n = Net::default();
        assert!(n.quant_dec.history.is_empty());
        assert!(!n.quant_dec.has_snap_tick);
        assert_eq!(n.net_want, 0);
        assert_eq!(n.net_caps, 0);
    }
}
