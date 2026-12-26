pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_QUIET_MS: u64 = 8000;

pub trait Host {
    fn log(&mut self, line: String);
    fn my_id(&mut self) -> i32;
    fn last_from_server(&mut self) -> u64;
    fn remotes(&mut self) -> Vec<(u16, u64)>;
    fn delete_ped(&mut self, ped: u64);
    fn erase_remote(&mut self, net: u16);
    fn set_my_id(&mut self, id: i32);
    fn set_srv_global_blips(&mut self, on: bool);
    fn clear_global_blips(&mut self);
    fn set_last_from_server(&mut self, at: u64);
    fn clear_lateness(&mut self);
    fn new_session(&mut self);
    fn reset_rel_send(&mut self);
    fn reset_rel_recv(&mut self);
    fn set_net_caps(&mut self, caps: u8);
    fn set_session_token(&mut self, token: u32);
    fn reset_quant_dec(&mut self);
    fn reset_vsync(&mut self);
    fn reset_platesync(&mut self);
    fn reset_signtext(&mut self);
    fn reset_objsync(&mut self);
    fn reset_movedsync(&mut self);
    fn reset_propsync(&mut self);
    fn reset_pedactivity(&mut self);
    fn reset_trafficsync(&mut self);
    fn reset_crimesync(&mut self);
    fn reset_polishsync(&mut self);
    fn reset_tuningsync(&mut self);
    fn reset_deformationsync(&mut self);
    fn clear_controls_version(&mut self);
}

pub fn rejoin_if_stale<H: Host>(host: &mut H, now: u64) -> bool {
    let last = host.last_from_server();
    if host.my_id() < 0 || last == 0 || now.wrapping_sub(last) <= K_QUIET_MS {
        return false;
    }
    host.log(format!(
        "the server has sent nothing for {} s: joining again",
        now.wrapping_sub(last) / 1000
    ));
    let remotes = host.remotes();
    for (net, ped) in remotes {
        if net == K_MIRROR_ID {
            continue;
        }
        host.delete_ped(ped);
        host.erase_remote(net);
    }
    host.set_my_id(-1);
    host.set_srv_global_blips(false);
    host.clear_global_blips();
    host.set_last_from_server(0);
    host.clear_lateness();
    host.new_session();
    host.reset_rel_send();
    host.reset_rel_recv();
    host.set_net_caps(0);
    host.set_session_token(0);
    host.reset_quant_dec();
    host.reset_vsync();
    host.reset_platesync();
    host.reset_signtext();
    host.reset_objsync();
    host.reset_movedsync();
    host.reset_propsync();
    host.reset_pedactivity();
    host.reset_trafficsync();
    host.reset_crimesync();
    host.reset_polishsync();
    host.reset_tuningsync();
    host.reset_deformationsync();
    host.clear_controls_version();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        events: Vec<String>,
        logs: Vec<String>,
        my_id: i32,
        last: u64,
        remotes: Vec<(u16, u64)>,
    }

    impl Mock {
        fn new(my_id: i32, last: u64) -> Mock {
            Mock {
                events: Vec::new(),
                logs: Vec::new(),
                my_id,
                last,
                remotes: Vec::new(),
            }
        }

        fn push(&mut self, event: &str) {
            self.events.push(event.to_string());
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn last_from_server(&mut self) -> u64 {
            self.last
        }
        fn remotes(&mut self) -> Vec<(u16, u64)> {
            self.remotes.clone()
        }
        fn delete_ped(&mut self, ped: u64) {
            self.events.push(format!("delete_ped {}", ped));
        }
        fn erase_remote(&mut self, net: u16) {
            self.events.push(format!("erase_remote {}", net));
        }
        fn set_my_id(&mut self, id: i32) {
            self.my_id = id;
            self.events.push(format!("my_id {}", id));
        }
        fn set_srv_global_blips(&mut self, on: bool) {
            self.events.push(format!("srv_global_blips {}", on));
        }
        fn clear_global_blips(&mut self) {
            self.push("clear_global_blips");
        }
        fn set_last_from_server(&mut self, at: u64) {
            self.last = at;
            self.events.push(format!("last_from_server {}", at));
        }
        fn clear_lateness(&mut self) {
            self.push("clear_lateness");
        }
        fn new_session(&mut self) {
            self.push("new_session");
        }
        fn reset_rel_send(&mut self) {
            self.push("reset_rel_send");
        }
        fn reset_rel_recv(&mut self) {
            self.push("reset_rel_recv");
        }
        fn set_net_caps(&mut self, caps: u8) {
            self.events.push(format!("net_caps {}", caps));
        }
        fn set_session_token(&mut self, token: u32) {
            self.events.push(format!("session_token {}", token));
        }
        fn reset_quant_dec(&mut self) {
            self.push("reset_quant_dec");
        }
        fn reset_vsync(&mut self) {
            self.push("reset_vsync");
        }
        fn reset_platesync(&mut self) {
            self.push("reset_platesync");
        }
        fn reset_signtext(&mut self) {
            self.push("reset_signtext");
        }
        fn reset_objsync(&mut self) {
            self.push("reset_objsync");
        }
        fn reset_movedsync(&mut self) {
            self.push("reset_movedsync");
        }
        fn reset_propsync(&mut self) {
            self.push("reset_propsync");
        }
        fn reset_pedactivity(&mut self) {
            self.push("reset_pedactivity");
        }
        fn reset_trafficsync(&mut self) {
            self.push("reset_trafficsync");
        }
        fn reset_crimesync(&mut self) {
            self.push("reset_crimesync");
        }
        fn reset_polishsync(&mut self) {
            self.push("reset_polishsync");
        }
        fn reset_tuningsync(&mut self) {
            self.push("reset_tuningsync");
        }
        fn reset_deformationsync(&mut self) {
            self.push("reset_deformationsync");
        }
        fn clear_controls_version(&mut self) {
            self.push("clear_controls_version");
        }
    }

    fn reset_sequence() -> Vec<String> {
        vec![
            "my_id -1".into(),
            "srv_global_blips false".into(),
            "clear_global_blips".into(),
            "last_from_server 0".into(),
            "clear_lateness".into(),
            "new_session".into(),
            "reset_rel_send".into(),
            "reset_rel_recv".into(),
            "net_caps 0".into(),
            "session_token 0".into(),
            "reset_quant_dec".into(),
            "reset_vsync".into(),
            "reset_platesync".into(),
            "reset_signtext".into(),
            "reset_objsync".into(),
            "reset_movedsync".into(),
            "reset_propsync".into(),
            "reset_pedactivity".into(),
            "reset_trafficsync".into(),
            "reset_crimesync".into(),
            "reset_polishsync".into(),
            "reset_tuningsync".into(),
            "reset_deformationsync".into(),
            "clear_controls_version".into(),
        ]
    }

    #[test]
    fn quiet_server_over_eight_seconds_logs_and_resets_in_order() {
        let mut h = Mock::new(5, 1000);
        assert!(rejoin_if_stale(&mut h, 9001));
        assert_eq!(
            h.logs,
            vec!["the server has sent nothing for 8 s: joining again"]
        );
        assert_eq!(h.events, reset_sequence());
    }

    #[test]
    fn stale_check_requires_id_server_time_and_strict_silence() {
        let mut h = Mock::new(-1, 1000);
        assert!(!rejoin_if_stale(&mut h, 20000));
        assert!(h.events.is_empty() && h.logs.is_empty());

        let mut h = Mock::new(5, 0);
        assert!(!rejoin_if_stale(&mut h, 20000));
        assert!(h.events.is_empty());

        let mut h = Mock::new(5, 1000);
        assert!(!rejoin_if_stale(&mut h, 9000));
        assert!(h.events.is_empty());
        assert!(rejoin_if_stale(&mut h, 9001));
    }

    #[test]
    fn rejoin_deletes_remotes_except_mirror_and_wraps_quiet_time() {
        let mut h = Mock::new(2, 4000);
        h.remotes = vec![(3, 30), (K_MIRROR_ID, 99), (9, 90)];
        assert!(rejoin_if_stale(&mut h, 12001));
        let mut want = vec![
            "delete_ped 30".to_string(),
            "erase_remote 3".to_string(),
            "delete_ped 90".to_string(),
            "erase_remote 9".to_string(),
        ];
        want.extend(reset_sequence());
        assert_eq!(h.events, want);

        let mut h = Mock::new(2, 3000);
        assert!(rejoin_if_stale(&mut h, 1000));
        let secs = (u64::MAX - 1999) / 1000;
        assert_eq!(
            h.logs[0],
            format!("the server has sent nothing for {} s: joining again", secs)
        );
    }
}
