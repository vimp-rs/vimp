use crate::wire::{self, Writer};

pub const K_MIRROR_ID: u16 = 0xFFFF;

pub trait Host {
    fn log(&mut self, line: String);
    fn last_heard(&mut self) -> u64;
    fn send_msg(&mut self, msg: Vec<u8>);
    fn remotes(&mut self) -> Vec<(u16, u64)>;
    fn delete_ped(&mut self, ped: u64);
    fn erase_remote(&mut self, net: u16);
    fn set_my_id(&mut self, id: i32);
    fn set_srv_global_blips(&mut self, on: bool);
    fn clear_global_blips(&mut self);
    fn set_last_from_server(&mut self, at: u64);
    fn set_ever_joined(&mut self, joined: bool);
    fn clear_lateness(&mut self);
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
    fn reset_pedactivity(&mut self);
    fn reset_trafficsync(&mut self);
    fn reset_crimesync(&mut self);
    fn reset_polishsync(&mut self);
    fn reset_tuningsync(&mut self);
    fn reset_deformationsync(&mut self);
    fn clear_controls_version(&mut self);
    fn reset_scripts(&mut self);
    fn leave_propsync(&mut self);
    fn reset_drops(&mut self);
    fn reset_logsend(&mut self);
    fn stop_integrity(&mut self);
    fn roster_reset(&mut self);
    fn set_lost_at(&mut self, now: u64);
}

pub fn net_disconnect<H: Host>(host: &mut H, now: u64) {
    let heard = host.last_heard();
    let secs = now.wrapping_sub(heard) / 1000;
    host.log(format!(
        "net: the server sent nothing for {} s: disconnected{}",
        secs, " (join again from the launcher)"
    ));
    host.send_msg(Writer::new(wire::BYE).b);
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
    host.set_ever_joined(false);
    host.clear_lateness();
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
    host.reset_pedactivity();
    host.reset_trafficsync();
    host.reset_crimesync();
    host.reset_polishsync();
    host.reset_tuningsync();
    host.reset_deformationsync();
    host.clear_controls_version();
    host.reset_scripts();
    host.leave_propsync();
    host.reset_drops();
    host.reset_logsend();
    host.stop_integrity();
    host.roster_reset();
    host.set_lost_at(now);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        events: Vec<String>,
        logs: Vec<String>,
        heard: u64,
        remotes: Vec<(u16, u64)>,
    }

    impl Mock {
        fn new(heard: u64) -> Mock {
            Mock {
                events: Vec::new(),
                logs: Vec::new(),
                heard,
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
        fn last_heard(&mut self) -> u64 {
            self.heard
        }
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.events.push(format!("send {:?}", msg));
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
            self.events.push(format!("my_id {}", id));
        }
        fn set_srv_global_blips(&mut self, on: bool) {
            self.events.push(format!("srv_global_blips {}", on));
        }
        fn clear_global_blips(&mut self) {
            self.push("clear_global_blips");
        }
        fn set_last_from_server(&mut self, at: u64) {
            self.events.push(format!("last_from_server {}", at));
        }
        fn set_ever_joined(&mut self, joined: bool) {
            self.events.push(format!("ever_joined {}", joined));
        }
        fn clear_lateness(&mut self) {
            self.push("clear_lateness");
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
        fn reset_scripts(&mut self) {
            self.push("reset_scripts");
        }
        fn leave_propsync(&mut self) {
            self.push("leave_propsync");
        }
        fn reset_drops(&mut self) {
            self.push("reset_drops");
        }
        fn reset_logsend(&mut self) {
            self.push("reset_logsend");
        }
        fn stop_integrity(&mut self) {
            self.push("stop_integrity");
        }
        fn roster_reset(&mut self) {
            self.push("roster_reset");
        }
        fn set_lost_at(&mut self, now: u64) {
            self.events.push(format!("lost_at {}", now));
        }
    }

    fn full_sequence() -> Vec<String> {
        vec![
            "send [86, 77, 3]".to_string(),
            "my_id -1".to_string(),
            "srv_global_blips false".to_string(),
            "clear_global_blips".to_string(),
            "last_from_server 0".to_string(),
            "ever_joined false".to_string(),
            "clear_lateness".to_string(),
            "reset_rel_send".to_string(),
            "reset_rel_recv".to_string(),
            "net_caps 0".to_string(),
            "session_token 0".to_string(),
            "reset_quant_dec".to_string(),
            "reset_vsync".to_string(),
            "reset_platesync".to_string(),
            "reset_signtext".to_string(),
            "reset_objsync".to_string(),
            "reset_movedsync".to_string(),
            "reset_pedactivity".to_string(),
            "reset_trafficsync".to_string(),
            "reset_crimesync".to_string(),
            "reset_polishsync".to_string(),
            "reset_tuningsync".to_string(),
            "reset_deformationsync".to_string(),
            "clear_controls_version".to_string(),
            "reset_scripts".to_string(),
            "leave_propsync".to_string(),
            "reset_drops".to_string(),
            "reset_logsend".to_string(),
            "stop_integrity".to_string(),
            "roster_reset".to_string(),
            "lost_at 12345".to_string(),
        ]
    }

    #[test]
    fn disconnect_logs_sends_bye_and_resets_everything_in_order() {
        let mut h = Mock::new(345);
        net_disconnect(&mut h, 12345);
        assert_eq!(
            h.logs,
            vec!["net: the server sent nothing for 12 s: disconnected (join again from the launcher)"]
        );
        assert_eq!(h.events, full_sequence());
    }

    #[test]
    fn disconnect_rounds_seconds_down_and_wraps_last_heard() {
        let mut h = Mock::new(1000);
        net_disconnect(&mut h, 1999);
        assert_eq!(
            h.logs,
            vec!["net: the server sent nothing for 0 s: disconnected (join again from the launcher)"]
        );

        let mut h = Mock::new(3000);
        net_disconnect(&mut h, 2000);
        let secs = (u64::MAX - 999) / 1000;
        assert_eq!(
            h.logs[0],
            format!(
                "net: the server sent nothing for {} s: disconnected (join again from the launcher)",
                secs
            )
        );
    }

    #[test]
    fn disconnect_deletes_non_mirror_remotes_and_keeps_the_mirror() {
        let mut h = Mock::new(0);
        h.remotes = vec![(2, 200), (K_MIRROR_ID, 999), (7, 700), (0, 100)];
        net_disconnect(&mut h, 5000);
        let mut want = vec![
            "send [86, 77, 3]".to_string(),
            "delete_ped 200".to_string(),
            "erase_remote 2".to_string(),
            "delete_ped 700".to_string(),
            "erase_remote 7".to_string(),
            "delete_ped 100".to_string(),
            "erase_remote 0".to_string(),
        ];
        let seq = full_sequence();
        want.extend(seq.into_iter().skip(1).take(full_sequence().len() - 2));
        want.push("lost_at 5000".to_string());
        assert_eq!(h.events, want);
    }
}
