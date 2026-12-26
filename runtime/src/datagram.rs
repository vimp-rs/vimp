use crate::globalblips;
use crate::loadscreen;
use crate::wire::{self, QuantEntry, Reader};

pub const K_INFO_REPLY: u8 = 13;
pub const K_VOICE_FROM: u8 = 14;
pub const K_VOICE_ACK: u8 = 15;

#[derive(Default)]
pub struct DatagramState {
    pub last_heard: Option<u64>,
    pub last_from_server: Option<u64>,
    pub last_pong: Option<u64>,
    pub refused: String,
    pub connecting: String,
    pub srv_global_blips: bool,
    pub global_blips_received: u64,
    pub global_blips_applied: u64,
    pub global_blips_errors: u64,
    pub global_blips: globalblips::State,
    pub quant_dec: wire::QuantDecoder,
    pub rel_recv: wire::RelRecv,
}

pub trait Host {
    fn session_token(&mut self) -> u32;
    fn my_id(&mut self) -> i32;
    fn session(&mut self) -> u64;
    fn info_reply(&mut self, datagram: &[u8]);
    fn voice_from(&mut self, from: u16, seq: u16, range: f32, data: &[u8], now: u64);
    fn voice_ack(&mut self, seq: u16, heard_by: u16, flags: u8, now: u64);
    fn welcome(&mut self, payload: &[u8], now: u64);
    fn loadscreen_message(&mut self, msg: String);
    fn pong(&mut self, t: u64, server_ms: u64, now: u64);
    fn rel_ack(&mut self, upto: u32, mask: u32, now: u64);
    fn apply_snapshot(&mut self, entries: &[QuantEntry], now: u64);
    fn on_item(&mut self, it: wire::Item, now: u64);
    fn log(&mut self, line: String);
}

pub fn on_datagram<H: Host>(
    host: &mut H,
    st: &mut DatagramState,
    datagram: &[u8],
    now: u64,
) -> bool {
    if datagram.len() < 3 || datagram[0] != b'V' || datagram[1] != b'M' {
        return false;
    }
    let unwrapped: Option<Vec<u8>> = if datagram[2] == wire::TOKEN_WRAP {
        let Some((tok, inner)) = wire::unwrap_token(datagram) else {
            return false;
        };
        let expect = host.session_token();
        if expect != 0 && tok != expect {
            return false;
        }
        Some(inner)
    } else {
        None
    };
    let b = match unwrapped.as_deref() {
        Some(inner) => {
            if inner.len() < 3 {
                return false;
            }
            inner
        }
        None => datagram,
    };
    st.last_heard = Some(now);
    if b[2] == K_INFO_REPLY {
        host.info_reply(b);
        return true;
    }
    if b[2] == K_VOICE_FROM {
        let mut v = Reader::new(&b[3..]);
        let from = v.get_u16();
        let seq = v.get_u16();
        let range = v.get_f32();
        let data = v.bytes();
        if v.ok {
            host.voice_from(from, seq, range, &data, now);
        }
        return true;
    }
    if b[2] == K_VOICE_ACK {
        let mut v = Reader::new(&b[3..]);
        let seq = v.get_u16();
        let heard_by = v.get_u16();
        let flags = v.get_u8();
        if v.ok {
            host.voice_ack(seq, heard_by, flags, now);
        }
        return true;
    }
    let mut r = Reader::new(&b[3..]);
    match b[2] {
        wire::GLOBAL_BLIPS => {
            st.global_blips_received += 1;
            if !st.srv_global_blips {
                return true;
            }
            let Some(packet) = globalblips::parse(b) else {
                st.global_blips_errors += 1;
                return true;
            };
            match st.global_blips.accept(&packet, now) {
                globalblips::ApplyResult::Applied => st.global_blips_applied += 1,
                globalblips::ApplyResult::Invalid => st.global_blips_errors += 1,
                globalblips::ApplyResult::Ignored | globalblips::ApplyResult::Pending => {}
            }
        }
        wire::WELCOME => {
            host.welcome(&b[3..], now);
        }
        wire::REFUSE => {
            let mut why = r.str();
            if r.ok && r.p.len() >= 2 {
                let len = usize::from(r.get_u16());
                if len != 0 && len <= r.p.len() && len <= 512 {
                    why = String::from_utf8_lossy(&r.p[..len]).into_owned();
                }
            }
            if r.ok && st.refused != why {
                host.log(format!("refused: {}", why));
            }
            st.refused = why;
            st.connecting.clear();
        }
        wire::CONNECTING => {
            let session = r.get_u64();
            let len = usize::from(r.get_u16());
            if !r.ok
                || session != host.session()
                || host.my_id() >= 0
                || !st.refused.is_empty()
                || len > r.p.len()
                || len > 512
            {
                return true;
            }
            let text = String::from_utf8_lossy(&r.p[..len]).into_owned();
            if st.connecting != text {
                host.log(format!("connecting: {}", text));
                host.loadscreen_message(loadscreen::connecting_message(&text));
            }
            st.connecting = text;
        }
        wire::PONG => {
            let t = r.get_u64();
            let server_ms = r.get_u64();
            if r.ok {
                host.pong(t, server_ms, now);
            }
            st.last_pong = Some(now);
        }
        wire::SNAPSHOT => {
            st.last_from_server = Some(now);
            let _tick = r.get_u32();
            let count = r.get_u8();
            let mut entries: Vec<QuantEntry> = Vec::new();
            for _ in 0..count {
                if !r.ok {
                    break;
                }
                let net = r.get_u16();
                let t = r.get_u32();
                let pose = r.pose();
                if r.ok {
                    entries.push(QuantEntry { net, t, pose });
                }
            }
            if r.ok && r.p.len() >= 2 && r.p[0] == wire::SNAP_SPIN {
                r.get_u8();
                let spins = r.get_u8();
                for _ in 0..spins {
                    if !r.ok {
                        break;
                    }
                    let at = usize::from(r.get_u8());
                    let mut sp = [0.0f32; 3];
                    r.spin(&mut sp);
                    if !r.ok || at >= entries.len() {
                        continue;
                    }
                    entries[at].pose.has_spin = true;
                    entries[at].pose.spin = sp;
                }
            }
            if r.ok && r.p.len() >= 9 && r.p[0] == wire::SNAP_ACK {
                r.get_u8();
                let upto = r.get_u32();
                let mask = r.get_u32();
                if r.ok {
                    host.rel_ack(upto, mask, now);
                }
            }
            host.apply_snapshot(&entries, now);
        }
        wire::SNAPSHOT_PACKED | wire::SNAPSHOT_QUANT => {
            st.last_from_server = Some(now);
            let mut entries: Vec<QuantEntry> = Vec::new();
            if let Some(header) = st.quant_dec.decode(b, &mut entries) {
                if let Some((upto, mask)) = header.ack {
                    host.rel_ack(upto, mask, now);
                }
                host.apply_snapshot(&entries, now);
            }
        }
        wire::REL => {
            st.last_from_server = Some(now);
            let seq = r.get_u32();
            let it = r.item();
            if !r.ok {
                return true;
            }
            for got in st.rel_recv.on_rel(seq, it, now) {
                host.on_item(got, now);
            }
        }
        wire::REL_BATCH => {
            st.last_from_server = Some(now);
            let ack_upto = r.get_u32();
            let ack_mask = r.get_u32();
            let count = r.get_u8();
            if !r.ok {
                return true;
            }
            host.rel_ack(ack_upto, ack_mask, now);
            for _ in 0..count {
                if !r.ok {
                    break;
                }
                let seq = r.get_u32();
                let it = r.item();
                if !r.ok {
                    break;
                }
                for got in st.rel_recv.on_rel(seq, it, now) {
                    host.on_item(got, now);
                }
            }
        }
        wire::ACK => {
            let upto = r.get_u32();
            let mask = r.get_u32();
            if r.ok {
                host.rel_ack(upto, mask, now);
            }
        }
        _ => {}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        token: u32,
        my_id: i32,
        session: u64,
        calls: Vec<String>,
        entries: Vec<Vec<QuantEntry>>,
    }

    impl Host for Mock {
        fn session_token(&mut self) -> u32 {
            self.token
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn session(&mut self) -> u64 {
            self.session
        }
        fn info_reply(&mut self, datagram: &[u8]) {
            self.calls.push(format!("info {:?}", datagram));
        }
        fn voice_from(&mut self, from: u16, seq: u16, range: f32, data: &[u8], now: u64) {
            self.calls.push(format!(
                "vfrom {} {} {:.2} {:?} {}",
                from, seq, range, data, now
            ));
        }
        fn voice_ack(&mut self, seq: u16, heard_by: u16, flags: u8, now: u64) {
            self.calls
                .push(format!("vack {} {} {} {}", seq, heard_by, flags, now));
        }
        fn welcome(&mut self, payload: &[u8], now: u64) {
            self.calls.push(format!("welcome {:?} {}", payload, now));
        }
        fn loadscreen_message(&mut self, msg: String) {
            self.calls.push(format!("loadscreen {}", msg));
        }
        fn pong(&mut self, t: u64, server_ms: u64, now: u64) {
            self.calls.push(format!("pong {} {} {}", t, server_ms, now));
        }
        fn rel_ack(&mut self, upto: u32, mask: u32, now: u64) {
            self.calls.push(format!("ack {} {} {}", upto, mask, now));
        }
        fn apply_snapshot(&mut self, entries: &[QuantEntry], now: u64) {
            self.calls
                .push(format!("snapshot {} entries {}", entries.len(), now));
            self.entries.push(entries.to_vec());
        }
        fn on_item(&mut self, it: wire::Item, now: u64) {
            self.calls.push(format!(
                "item kind {} net {} t {} {}",
                it.kind, it.net, it.t, now
            ));
        }
        fn log(&mut self, line: String) {
            self.calls.push(format!("log {}", line));
        }
    }

    fn vm(msg: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![b'V', b'M', msg];
        out.extend_from_slice(payload);
        out
    }

    fn wrap(token: u32, inner: &[u8]) -> Vec<u8> {
        let mut out = vec![b'V', b'M', wire::TOKEN_WRAP];
        out.extend_from_slice(&token.to_le_bytes());
        out.extend_from_slice(&inner[2..]);
        out
    }

    fn blips_packet(seq: u32) -> Vec<u8> {
        let mut b = vec![b'V', b'M', globalblips::K_MESSAGE];
        b.extend_from_slice(&seq.to_le_bytes());
        b.push(0);
        b.push(1);
        b.push(1);
        b.extend_from_slice(&5u16.to_le_bytes());
        for v in [1.0f32, 2.0, 3.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn rejects_bad_header_and_wrong_or_malformed_token() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        assert!(!on_datagram(&mut h, &mut st, &[b'V', b'M'], 10));
        assert!(!on_datagram(&mut h, &mut st, &[b'X', b'M', 1], 10));
        assert!(!on_datagram(&mut h, &mut st, &[b'V', b'M', wire::TOKEN_WRAP, 1], 10));
        assert!(st.last_heard.is_none());

        h.token = 9;
        let inner = vm(200, &[]);
        let wrong = wrap(7, &inner);
        assert!(!on_datagram(&mut h, &mut st, &wrong, 10));
        assert!(st.last_heard.is_none());

        let ok = wrap(9, &inner);
        assert!(on_datagram(&mut h, &mut st, &ok, 10));
        assert_eq!(st.last_heard, Some(10));
        assert!(h.calls.is_empty());
    }

    #[test]
    fn info_reply_gets_unwrapped_datagram_and_stamps_heard() {
        let mut h = Mock {
            token: 3,
            ..Default::default()
        };
        let mut st = DatagramState::default();
        let inner = vm(K_INFO_REPLY, &[1, 2, 3]);
        let outer = wrap(3, &inner);
        assert!(on_datagram(&mut h, &mut st, &outer, 77));
        assert_eq!(st.last_heard, Some(77));
        assert_eq!(h.calls, vec![format!("info {:?}", inner)]);
    }

    #[test]
    fn voice_from_and_ack_parse_length_prefixed_payload() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        let mut p = Vec::new();
        p.extend_from_slice(&4u16.to_le_bytes());
        p.extend_from_slice(&9u16.to_le_bytes());
        p.extend_from_slice(&12.5f32.to_le_bytes());
        p.push(3);
        p.extend_from_slice(&[7, 8, 9]);
        on_datagram(&mut h, &mut st, &vm(K_VOICE_FROM, &p), 50);
        assert_eq!(h.calls, vec!["vfrom 4 9 12.50 [7, 8, 9] 50"]);

        let mut bad = Vec::new();
        bad.extend_from_slice(&4u16.to_le_bytes());
        bad.extend_from_slice(&9u16.to_le_bytes());
        bad.extend_from_slice(&1.0f32.to_le_bytes());
        bad.push(5);
        bad.extend_from_slice(&[1, 2]);
        h.calls.clear();
        on_datagram(&mut h, &mut st, &vm(K_VOICE_FROM, &bad), 51);
        assert!(h.calls.is_empty());

        let mut a = Vec::new();
        a.extend_from_slice(&7u16.to_le_bytes());
        a.extend_from_slice(&2u16.to_le_bytes());
        a.push(1);
        on_datagram(&mut h, &mut st, &vm(K_VOICE_ACK, &a), 52);
        assert_eq!(h.calls, vec!["vack 7 2 1 52"]);
        h.calls.clear();
        on_datagram(&mut h, &mut st, &vm(K_VOICE_ACK, &[1, 2]), 53);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn global_blips_counters_follow_server_gate_and_parse_result() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        let good = blips_packet(1);
        on_datagram(&mut h, &mut st, &good, 10);
        assert_eq!(st.global_blips_received, 1);
        assert_eq!(st.global_blips_applied, 0);
        assert_eq!(st.global_blips_errors, 0);
        assert!(h.calls.is_empty());

        st.srv_global_blips = true;
        let mut bad = good.clone();
        bad[7] = 2;
        on_datagram(&mut h, &mut st, &bad, 11);
        assert_eq!(st.global_blips_received, 2);
        assert_eq!(st.global_blips_errors, 1);

        on_datagram(&mut h, &mut st, &good, 12);
        assert_eq!(st.global_blips_applied, 1);
        assert_eq!(st.global_blips_received, 3);
    }

    #[test]
    fn welcome_forwards_payload_only() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        on_datagram(&mut h, &mut st, &vm(wire::WELCOME, &[4, 5, 6]), 90);
        assert_eq!(h.calls, vec!["welcome [4, 5, 6] 90"]);
        assert_eq!(st.last_heard, Some(90));
    }

    #[test]
    fn refuse_short_and_long_reason_updates_state_and_logs_changes() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        st.connecting = "wait".to_string();
        let mut short = vec![3];
        short.extend_from_slice(b"bad");
        on_datagram(&mut h, &mut st, &vm(wire::REFUSE, &short), 5);
        assert_eq!(st.refused, "bad");
        assert!(st.connecting.is_empty());
        assert_eq!(h.calls, vec!["log refused: bad"]);

        h.calls.clear();
        on_datagram(&mut h, &mut st, &vm(wire::REFUSE, &short), 6);
        assert!(h.calls.is_empty());

        let long = b"server is full right now";
        let mut full = vec![3, b'x', b'y', b'z'];
        full.extend_from_slice(&(long.len() as u16).to_le_bytes());
        full.extend_from_slice(long);
        on_datagram(&mut h, &mut st, &vm(wire::REFUSE, &full), 7);
        assert_eq!(st.refused, "server is full right now");
        assert_eq!(h.calls, vec!["log refused: server is full right now"]);

        let mut bad = vec![99];
        bad.extend_from_slice(&[0u8; 40]);
        h.calls.clear();
        on_datagram(&mut h, &mut st, &vm(wire::REFUSE, &bad), 8);
        assert_eq!(st.refused, "");
        assert!(h.calls.is_empty());
    }

    #[test]
    fn connecting_checks_session_id_refusal_size_and_dedupes_text() {
        let mut h = Mock {
            my_id: -1,
            session: 42,
            ..Default::default()
        };
        let mut st = DatagramState::default();
        let text = b"Queue 2";
        let mut p = 42u64.to_le_bytes().to_vec();
        p.extend_from_slice(&(text.len() as u16).to_le_bytes());
        p.extend_from_slice(text);
        on_datagram(&mut h, &mut st, &vm(wire::CONNECTING, &p), 20);
        assert_eq!(st.connecting, "Queue 2");
        assert_eq!(h.calls[0], "log connecting: Queue 2");
        assert!(h.calls[1].starts_with("loadscreen "));
        assert!(h.calls[1].contains("vimpConnecting"));

        h.calls.clear();
        on_datagram(&mut h, &mut st, &vm(wire::CONNECTING, &p), 21);
        assert!(h.calls.is_empty());

        h.calls.clear();
        let mut wrong = p.clone();
        wrong[0] = 43;
        on_datagram(&mut h, &mut st, &vm(wire::CONNECTING, &wrong), 22);
        assert!(h.calls.is_empty());
        assert_eq!(st.connecting, "Queue 2");

        h.my_id = 9;
        on_datagram(&mut h, &mut st, &vm(wire::CONNECTING, &p), 23);
        assert!(h.calls.is_empty());
        h.my_id = -1;
        st.refused = "no".to_string();
        on_datagram(&mut h, &mut st, &vm(wire::CONNECTING, &p), 24);
        assert!(h.calls.is_empty());

        let mut too_long = 42u64.to_le_bytes().to_vec();
        too_long.extend_from_slice(&600u16.to_le_bytes());
        too_long.extend_from_slice(&vec![b'a'; 600]);
        h.calls.clear();
        st.refused.clear();
        on_datagram(&mut h, &mut st, &vm(wire::CONNECTING, &too_long), 25);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn pong_calls_clock_only_when_parse_ok_but_stamps_always() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        let mut p = 123u64.to_le_bytes().to_vec();
        p.extend_from_slice(&999u64.to_le_bytes());
        on_datagram(&mut h, &mut st, &vm(wire::PONG, &p), 40);
        assert_eq!(h.calls, vec!["pong 123 999 40"]);
        assert_eq!(st.last_pong, Some(40));

        h.calls.clear();
        on_datagram(&mut h, &mut st, &vm(wire::PONG, &[1, 2, 3]), 41);
        assert!(h.calls.is_empty());
        assert_eq!(st.last_pong, Some(41));
    }

    #[test]
    fn legacy_snapshot_parses_entries_spin_tail_and_ack_tail() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        let mut p = 77u32.to_le_bytes().to_vec();
        p.push(2);
        for (net, t) in [(5u16, 100u32), (6u16, 101u32)] {
            p.extend_from_slice(&net.to_le_bytes());
            p.extend_from_slice(&t.to_le_bytes());
            let pose = wire::Pose {
                pos: [1.0, 2.0, 3.0],
                heading: 90.0,
                vel: [4.0, 0.0, 0.0],
                flags: 2,
                rot: [0.1, 0.2],
                has_spin: false,
                spin: [0.0; 3],
            };
            for v in pose.pos {
                p.extend_from_slice(&v.to_le_bytes());
            }
            p.extend_from_slice(&pose.heading.to_le_bytes());
            for v in pose.vel {
                p.extend_from_slice(&v.to_le_bytes());
            }
            p.push(pose.flags);
            for v in pose.rot {
                p.extend_from_slice(&v.to_le_bytes());
            }
        }
        p.push(wire::SNAP_SPIN);
        p.push(1);
        p.push(1);
        for v in [0.5f32, -0.25, 1.0] {
            p.extend_from_slice(&((v * 1000.0) as i16).to_le_bytes());
        }
        p.push(wire::SNAP_ACK);
        p.extend_from_slice(&55u32.to_le_bytes());
        p.extend_from_slice(&0xAAAAu32.to_le_bytes());
        on_datagram(&mut h, &mut st, &vm(wire::SNAPSHOT, &p), 60);
        assert_eq!(st.last_from_server, Some(60));
        assert_eq!(h.calls[0], "ack 55 43690 60");
        assert_eq!(h.calls[1], "snapshot 2 entries 60");
        let got = &h.entries[0];
        assert_eq!(got[0].net, 5);
        assert!(!got[0].pose.has_spin);
        assert_eq!(got[1].net, 6);
        assert!(got[1].pose.has_spin);
        assert_eq!(got[1].pose.spin, [0.5, -0.25, 1.0]);
    }

    #[test]
    fn quant_snapshot_invalid_still_stamps_last_from_server() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        on_datagram(&mut h, &mut st, &[b'V', b'M', wire::SNAPSHOT_QUANT, 0, 0], 15);
        assert_eq!(st.last_from_server, Some(15));
        assert!(h.calls.is_empty());
    }

    fn rel_item(seq: u32, it: &wire::Item) -> Vec<u8> {
        let mut p = seq.to_le_bytes().to_vec();
        let mut w = wire::Writer { b: Vec::new() };
        w.item(it);
        p.extend_from_slice(&w.b);
        p
    }

    fn gone(net: u16) -> wire::Item {
        wire::Item {
            kind: wire::ITEM_GONE,
            net,
            ..Default::default()
        }
    }

    #[test]
    fn rel_delivers_items_in_sequence_and_rel_batch_acks_first() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        on_datagram(
            &mut h,
            &mut st,
            &vm(wire::REL, &rel_item(2, &gone(22))),
            70,
        );
        assert!(h.calls.is_empty());
        on_datagram(
            &mut h,
            &mut st,
            &vm(wire::REL, &rel_item(1, &gone(11))),
            71,
        );
        assert_eq!(
            h.calls,
            vec!["item kind 2 net 11 t 0 71", "item kind 2 net 22 t 0 71"]
        );
        assert_eq!(st.last_from_server, Some(71));

        h.calls.clear();
        let mut batch = 8u32.to_le_bytes().to_vec();
        batch.extend_from_slice(&3u32.to_le_bytes());
        batch.push(2);
        batch.extend_from_slice(&rel_item(3, &gone(33)));
        batch.extend_from_slice(&rel_item(4, &gone(44)));
        on_datagram(&mut h, &mut st, &vm(wire::REL_BATCH, &batch), 72);
        assert_eq!(h.calls[0], "ack 8 3 72");
        assert_eq!(h.calls[1], "item kind 2 net 33 t 0 72");
        assert_eq!(h.calls[2], "item kind 2 net 44 t 0 72");

        h.calls.clear();
        let mut ack = 12u32.to_le_bytes().to_vec();
        ack.extend_from_slice(&0x5u32.to_le_bytes());
        on_datagram(&mut h, &mut st, &vm(wire::ACK, &ack), 73);
        assert_eq!(h.calls, vec!["ack 12 5 73"]);
        h.calls.clear();
        on_datagram(&mut h, &mut st, &vm(wire::ACK, &[1, 2]), 74);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn unknown_message_still_stamps_last_heard() {
        let mut h = Mock::default();
        let mut st = DatagramState::default();
        assert!(on_datagram(&mut h, &mut st, &vm(200, &[1, 2]), 9));
        assert_eq!(st.last_heard, Some(9));
        assert!(h.calls.is_empty());
    }
}
