use crate::hello_resend;
use crate::netlost::{self, Out};
use crate::server_rejoin;
use crate::serverkeys;

pub trait Host: server_rejoin::Host + hello_resend::Host {
    fn lost(&mut self) -> &mut netlost::Watch;
    fn last_heard(&mut self) -> u64;
    fn ever_joined(&mut self) -> bool;
    fn conn_lost_after_ms(&mut self) -> u64;
    fn conn_lost_seconds(&mut self) -> u64;
    fn net_disconnect(&mut self, now: u64);
}

fn log<H: Host>(host: &mut H, line: String) {
    <H as server_rejoin::Host>::log(host, line);
}

pub fn tick_net<H: Host>(
    host: &mut H,
    now: u64,
    name: &str,
    password: &str,
    version: &str,
    keys: &serverkeys::Choice,
    pass: &str,
) {
    server_rejoin::rejoin_if_stale(host, now);
    let after = host.conn_lost_after_ms();
    let seconds = host.conn_lost_seconds();
    let heard = host.last_heard();
    let joined = host.ever_joined();
    let out = host.lost().step(now, heard, joined, after, seconds * 1000);
    match out {
        Out::Show => {
            let lost_since = host.lost().lost_since;
            if lost_since == now {
                log(
                    host,
                    format!(
                        "net: nothing from the server for {} s: the connection-lost box counts down {} s",
                        after / 1000,
                        seconds
                    ),
                );
            }
        }
        Out::Back => log(
            host,
            "net: the server answers again: the connection-lost box goes".to_string(),
        ),
        Out::Disconnect => host.net_disconnect(now),
        Out::Nothing => {}
    }
    hello_resend::hello_resend(host, now, name, password, version, keys, pass);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hello_resend::K_RETRY_MS;

    struct Mock {
        events: Vec<String>,
        logs: Vec<String>,
        my_id: i32,
        last_from: u64,
        remotes: Vec<(u16, u64)>,
        lost: netlost::Watch,
        heard: u64,
        joined: bool,
        after_ms: u64,
        seconds: u64,
        disconnects: Vec<u64>,
        refused_empty: bool,
        last_hello: u64,
        session: u64,
        next_session: u64,
        sent: Vec<Vec<u8>>,
        deleted: Vec<u64>,
        erased: Vec<u16>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                logs: Vec::new(),
                my_id: 5,
                last_from: 1000,
                remotes: Vec::new(),
                lost: netlost::Watch::default(),
                heard: 1000,
                joined: true,
                after_ms: 3000,
                seconds: 15,
                disconnects: Vec::new(),
                refused_empty: true,
                last_hello: 0,
                session: 0,
                next_session: 0x1111_2222_3333_4444,
                sent: Vec::new(),
                deleted: Vec::new(),
                erased: Vec::new(),
            }
        }

        fn note(&mut self, name: &str) {
            self.events.push(name.to_string());
        }
    }

    impl server_rejoin::Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn last_from_server(&mut self) -> u64 {
            self.last_from
        }
        fn remotes(&mut self) -> Vec<(u16, u64)> {
            self.remotes.clone()
        }
        fn delete_ped(&mut self, ped: u64) {
            self.deleted.push(ped);
        }
        fn erase_remote(&mut self, net: u16) {
            self.erased.push(net);
        }
        fn set_my_id(&mut self, id: i32) {
            self.my_id = id;
        }
        fn set_srv_global_blips(&mut self, _on: bool) {
            self.note("srv_global_blips");
        }
        fn clear_global_blips(&mut self) {
            self.note("clear_global_blips");
        }
        fn set_last_from_server(&mut self, at: u64) {
            self.last_from = at;
        }
        fn clear_lateness(&mut self) {
            self.note("clear_lateness");
        }
        fn new_session(&mut self) {
            self.note("new_session");
        }
        fn reset_rel_send(&mut self) {
            self.note("rel_send");
        }
        fn reset_rel_recv(&mut self) {
            self.note("rel_recv");
        }
        fn set_net_caps(&mut self, _caps: u8) {
            self.note("net_caps");
        }
        fn set_session_token(&mut self, _token: u32) {
            self.note("session_token");
        }
        fn reset_quant_dec(&mut self) {
            self.note("quant_dec");
        }
        fn reset_vsync(&mut self) {
            self.note("vsync");
        }
        fn reset_platesync(&mut self) {
            self.note("platesync");
        }
        fn reset_signtext(&mut self) {
            self.note("signtext");
        }
        fn reset_objsync(&mut self) {
            self.note("objsync");
        }
        fn reset_movedsync(&mut self) {
            self.note("movedsync");
        }
        fn reset_propsync(&mut self) {
            self.note("propsync");
        }
        fn reset_pedactivity(&mut self) {
            self.note("pedactivity");
        }
        fn reset_trafficsync(&mut self) {
            self.note("trafficsync");
        }
        fn reset_crimesync(&mut self) {
            self.note("crimesync");
        }
        fn reset_polishsync(&mut self) {
            self.note("polishsync");
        }
        fn reset_tuningsync(&mut self) {
            self.note("tuningsync");
        }
        fn reset_deformationsync(&mut self) {
            self.note("deformationsync");
        }
        fn clear_controls_version(&mut self) {
            self.note("controls_version");
        }
    }

    impl hello_resend::Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn refused_empty(&mut self) -> bool {
            self.refused_empty
        }
        fn lost_dropped(&mut self) -> bool {
            self.lost.dropped
        }
        fn last_hello(&mut self) -> u64 {
            self.last_hello
        }
        fn session(&mut self) -> u64 {
            self.session
        }
        fn set_session(&mut self, session: u64) {
            self.session = session;
        }
        fn new_session(&mut self) -> u64 {
            self.next_session
        }
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.sent.push(msg);
        }
        fn set_last_hello(&mut self, at: u64) {
            self.last_hello = at;
        }
    }

    impl Host for Mock {
        fn lost(&mut self) -> &mut netlost::Watch {
            &mut self.lost
        }
        fn last_heard(&mut self) -> u64 {
            self.heard
        }
        fn ever_joined(&mut self) -> bool {
            self.joined
        }
        fn conn_lost_after_ms(&mut self) -> u64 {
            self.after_ms
        }
        fn conn_lost_seconds(&mut self) -> u64 {
            self.seconds
        }
        fn net_disconnect(&mut self, now: u64) {
            self.disconnects.push(now);
        }
    }

    fn keys() -> serverkeys::Choice {
        serverkeys::Choice::default()
    }

    #[test]
    fn stale_server_rejoins_and_resets_before_making_a_new_session() {
        let mut h = Mock::new();
        h.last_from = 1000;
        h.remotes = vec![(0xFFFF, 77), (5, 88)];
        h.heard = 100;
        h.my_id = 5;
        tick_net(&mut h, 10000, "me", "pw", "v9", &keys(), "");
        assert_eq!(h.deleted, vec![88]);
        assert_eq!(h.erased, vec![5]);
        assert_eq!(h.my_id, -1);
        assert_eq!(h.last_from, 0);
        assert_eq!(
            h.logs[0],
            "the server has sent nothing for 9 s: joining again"
        );
        assert_eq!(h.events[0], "srv_global_blips");
        assert!(h.events.contains(&"controls_version".to_string()));
        assert!(!h.lost.dropped);
        assert_eq!(h.sent.len(), 1);
    }

    #[test]
    fn lost_box_show_logs_only_on_the_first_silent_tick() {
        let mut h = Mock::new();
        h.my_id = 5;
        h.last_from = 1;
        h.heard = 1000;
        h.after_ms = 3000;
        h.seconds = 15;
        tick_net(&mut h, 4000, "me", "", "v", &keys(), "");
        assert_eq!(h.lost.lost_since, 4000);
        assert_eq!(
            h.logs,
            vec!["net: nothing from the server for 3 s: the connection-lost box counts down 15 s"]
        );
        tick_net(&mut h, 4500, "me", "", "v", &keys(), "");
        assert_eq!(h.logs.len(), 1);
        assert_eq!(h.lost.lost_since, 4000);
    }

    #[test]
    fn lost_box_back_logs_and_disconnect_calls_net_disconnect() {
        let mut h = Mock::new();
        h.my_id = 5;
        h.last_from = 1;
        h.heard = 3900;
        h.lost.lost_since = 2500;
        tick_net(&mut h, 4000, "me", "", "v", &keys(), "");
        assert_eq!(h.lost.lost_since, 0);
        assert_eq!(
            h.logs,
            vec!["net: the server answers again: the connection-lost box goes"]
        );

        let mut h = Mock::new();
        h.my_id = 5;
        h.last_from = 16000;
        h.heard = 1000;
        h.lost.lost_since = 1;
        h.seconds = 2;
        tick_net(&mut h, 16001, "me", "", "v", &keys(), "");
        assert_eq!(h.disconnects, vec![16001]);
        assert!(h.lost.dropped);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn hello_resends_when_away_and_skips_while_refused_or_dropped() {
        let mut h = Mock::new();
        h.my_id = -1;
        h.heard = 5000;
        h.joined = false;
        tick_net(&mut h, 2000, "me", "pw", "v9", &keys(), "");
        assert_eq!(h.sent.len(), 1);
        assert_eq!(h.sent[0], hello_resend::hello_message("me", "pw", 0x1111_2222_3333_4444, "v9", &keys(), ""));
        assert_eq!(h.session, 0x1111_2222_3333_4444);
        assert_eq!(h.last_hello, 2000);
        tick_net(&mut h, 2000 + K_RETRY_MS - 1, "me", "pw", "v9", &keys(), "");
        assert_eq!(h.sent.len(), 1);
        tick_net(&mut h, 2000 + K_RETRY_MS, "me", "pw", "v9", &keys(), "");
        assert_eq!(h.sent.len(), 2);

        let mut h = Mock::new();
        h.my_id = -1;
        h.refused_empty = false;
        tick_net(&mut h, 5000, "me", "", "v", &keys(), "");
        assert!(h.sent.is_empty());

        let mut h = Mock::new();
        h.my_id = -1;
        h.lost.dropped = true;
        tick_net(&mut h, 5000, "me", "", "v", &keys(), "");
        assert!(h.sent.is_empty());
    }
}
