use crate::serverkeys;
use crate::wire::{self, Writer};

pub const K_RETRY_MS: u64 = 1000;
pub const K_MAX_NAME: usize = 32;
pub const K_MAX_PASSWORD: usize = 64;
pub const K_MAX_VERSION: usize = 32;

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn refused_empty(&mut self) -> bool;
    fn lost_dropped(&mut self) -> bool;
    fn last_hello(&mut self) -> u64;
    fn session(&mut self) -> u64;
    fn set_session(&mut self, session: u64);
    fn new_session(&mut self) -> u64;
    fn send_msg(&mut self, msg: Vec<u8>);
    fn set_last_hello(&mut self, at: u64);
}

pub fn hello_message(
    name: &str,
    password: &str,
    session: u64,
    version: &str,
    keys: &serverkeys::Choice,
    pass: &str,
) -> Vec<u8> {
    let mut w = Writer::new(wire::HELLO);
    w.put_u16(wire::K_VERSION);
    let nb = name.as_bytes();
    let n = nb.len().min(K_MAX_NAME);
    w.put_u8(n as u8);
    w.b.extend_from_slice(&nb[..n]);
    let kb = keys.key.as_bytes();
    w.put_u8(kb.len() as u8);
    w.b.extend_from_slice(kb);
    let pb = password.as_bytes();
    let pn = pb.len().min(K_MAX_PASSWORD);
    w.put_u8(pn as u8);
    w.b.extend_from_slice(&pb[..pn]);
    w.b.extend_from_slice(&session.to_le_bytes());
    let vb = version.as_bytes();
    let vn = vb.len().min(K_MAX_VERSION);
    w.put_u8(vn as u8);
    w.b.extend_from_slice(&vb[..vn]);
    let sb = keys.server_key.as_bytes();
    if !sb.is_empty() || !pass.is_empty() {
        w.put_u8(sb.len() as u8);
        w.b.extend_from_slice(sb);
    }
    if !pass.is_empty() {
        let db = pass.as_bytes();
        w.put_u8(db.len() as u8);
        w.b.extend_from_slice(db);
    }
    w.b
}

pub fn hello_resend<H: Host>(
    host: &mut H,
    now: u64,
    name: &str,
    password: &str,
    version: &str,
    keys: &serverkeys::Choice,
    pass: &str,
) -> bool {
    if host.my_id() >= 0
        || !host.refused_empty()
        || host.lost_dropped()
        || now.wrapping_sub(host.last_hello()) < K_RETRY_MS
    {
        return false;
    }
    let mut session = host.session();
    if session == 0 {
        session = host.new_session();
        host.set_session(session);
    }
    let msg = hello_message(name, password, session, version, keys, pass);
    host.send_msg(msg);
    host.set_last_hello(now);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        events: Vec<String>,
        my_id: i32,
        refused_empty: bool,
        dropped: bool,
        last_hello: u64,
        session: u64,
        next_session: u64,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                my_id: -1,
                refused_empty: true,
                dropped: false,
                last_hello: 0,
                session: 0,
                next_session: 0x1111_2222_3333_4444,
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn refused_empty(&mut self) -> bool {
            self.refused_empty
        }
        fn lost_dropped(&mut self) -> bool {
            self.dropped
        }
        fn last_hello(&mut self) -> u64 {
            self.last_hello
        }
        fn session(&mut self) -> u64 {
            self.session
        }
        fn set_session(&mut self, session: u64) {
            self.session = session;
            self.events.push(format!("set_session {:X}", session));
        }
        fn new_session(&mut self) -> u64 {
            self.events.push("new_session".into());
            self.next_session
        }
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.events.push(format!("send {:?}", msg));
        }
        fn set_last_hello(&mut self, at: u64) {
            self.last_hello = at;
            self.events.push(format!("last_hello {}", at));
        }
    }

    fn keys(key: &str, server_key: &str) -> serverkeys::Choice {
        serverkeys::Choice {
            key: key.to_string(),
            server_key: server_key.to_string(),
            install_key: false,
        }
    }

    fn expected_msg(
        name: &str,
        password: &str,
        session: u64,
        version: &str,
        key: &str,
        server_key: &str,
        pass: &str,
    ) -> Vec<u8> {
        let mut w = Writer::new(wire::HELLO);
        w.put_u16(wire::K_VERSION);
        w.put_u8(name.len() as u8);
        w.b.extend_from_slice(name.as_bytes());
        w.put_u8(key.len() as u8);
        w.b.extend_from_slice(key.as_bytes());
        w.put_u8(password.len() as u8);
        w.b.extend_from_slice(password.as_bytes());
        w.b.extend_from_slice(&session.to_le_bytes());
        w.put_u8(version.len() as u8);
        w.b.extend_from_slice(version.as_bytes());
        if !server_key.is_empty() || !pass.is_empty() {
            w.put_u8(server_key.len() as u8);
            w.b.extend_from_slice(server_key.as_bytes());
        }
        if !pass.is_empty() {
            w.put_u8(pass.len() as u8);
            w.b.extend_from_slice(pass.as_bytes());
        }
        w.b
    }

    #[test]
    fn sends_hello_retrying_after_a_second_and_making_a_session() {
        let mut h = Mock::new();
        h.my_id = 4;
        assert!(!hello_resend(&mut h, 5000, "al", "pw", "0.3.8-beta.2", &keys("K", "S"), "dp"));
        assert!(h.events.is_empty());

        h.my_id = -1;
        h.refused_empty = false;
        assert!(!hello_resend(&mut h, 5000, "al", "pw", "0.3.8-beta.2", &keys("K", "S"), "dp"));
        assert!(h.events.is_empty());

        h.refused_empty = true;
        h.dropped = true;
        assert!(!hello_resend(&mut h, 5000, "al", "pw", "0.3.8-beta.2", &keys("K", "S"), "dp"));
        assert!(h.events.is_empty());

        h.dropped = false;
        h.last_hello = 4001;
        assert!(!hello_resend(&mut h, 5000, "al", "pw", "0.3.8-beta.2", &keys("K", "S"), "dp"));
        assert!(h.events.is_empty());

        assert!(hello_resend(&mut h, 5001, "al", "pw", "0.3.8-beta.2", &keys("K", "S"), "dp"));
        assert_eq!(h.session, 0x1111_2222_3333_4444);
        let msg = expected_msg("al", "pw", 0x1111_2222_3333_4444, "0.3.8-beta.2", "K", "S", "dp");
        assert_eq!(
            h.events,
            vec![
                "new_session".to_string(),
                format!("set_session {:X}", 0x1111_2222_3333_4444u64),
                format!("send {:?}", msg),
                "last_hello 5001".to_string(),
            ]
        );
        assert_eq!(&msg[..3], &[b'V', b'M', wire::HELLO]);

        let mut h = Mock::new();
        h.session = 99;
        assert!(hello_resend(&mut h, 1000, "al", "pw", "v", &keys("K", "S"), "dp"));
        assert!(h.events[0].starts_with("send "));
        assert_eq!(h.session, 99);
        assert!(!h.events.iter().any(|e| e == "new_session"));
    }

    #[test]
    fn hello_message_layout_and_trailing_fields() {
        let k = keys("KEY", "SRV");
        let want = expected_msg("alice", "secret", 7, "0.3.8-beta.2", "KEY", "SRV", "pass");
        assert_eq!(hello_message("alice", "secret", 7, "0.3.8-beta.2", &k, "pass"), want);

        let k0 = keys("KEY", "");
        let want = expected_msg("alice", "secret", 7, "v1", "KEY", "", "");
        assert_eq!(hello_message("alice", "secret", 7, "v1", &k0, ""), want);

        let ks = keys("KEY", "SRV");
        let want = expected_msg("alice", "secret", 7, "v1", "KEY", "SRV", "");
        assert_eq!(hello_message("alice", "secret", 7, "v1", &ks, ""), want);

        let mut want = expected_msg("alice", "secret", 7, "v1", "K", "", "");
        let mut w = Writer::new(wire::HELLO);
        w.put_u16(wire::K_VERSION);
        w.put_u8(5);
        w.b.extend_from_slice(b"alice");
        w.put_u8(1);
        w.b.extend_from_slice(b"K");
        w.put_u8(6);
        w.b.extend_from_slice(b"secret");
        w.b.extend_from_slice(&7u64.to_le_bytes());
        w.put_u8(2);
        w.b.extend_from_slice(b"v1");
        w.put_u8(0);
        w.put_u8(4);
        w.b.extend_from_slice(b"pass");
        assert_eq!(hello_message("alice", "secret", 7, "v1", &keys("K", ""), "pass"), w.b);
        want.push(0);
        want.push(4);
        want.extend_from_slice(b"pass");
        assert_eq!(w.b, want);
    }

    #[test]
    fn hello_message_truncates_long_name_password_and_version() {
        let long_name = "n".repeat(40);
        let long_pw = "p".repeat(80);
        let long_ver = "v".repeat(40);
        let k = keys("K", "");
        let msg = hello_message(&long_name, &long_pw, 1, &long_ver, &k, "");
        let mut pos = 3;
        assert_eq!(&msg[pos..pos + 2], &wire::K_VERSION.to_le_bytes());
        pos += 2;
        assert_eq!(msg[pos], 32);
        pos += 1 + 32;
        assert_eq!(msg[pos], 1);
        pos += 2;
        assert_eq!(msg[pos], 64);
        pos += 1 + 64;
        assert_eq!(&msg[pos..pos + 8], &1u64.to_le_bytes());
        pos += 8;
        assert_eq!(msg[pos], 32);
        pos += 1 + 32;
        assert_eq!(pos, msg.len());
    }

    #[test]
    fn retry_window_wraps_last_hello() {
        let mut h = Mock::new();
        h.last_hello = u64::MAX - 498;
        assert!(!hello_resend(&mut h, 500, "a", "b", "c", &keys("K", ""), ""));
        assert!(h.events.is_empty());
        assert!(hello_resend(&mut h, 501, "a", "b", "c", &keys("K", ""), ""));
        assert_eq!(h.last_hello, 501);
    }
}
