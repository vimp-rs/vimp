use std::collections::BTreeMap;

use crate::f4_scoreboard::{self, F4Remote, F4State};
use crate::integrity_send;
use crate::pads_probe::{self, PadsProbe};

pub trait Host: f4_scoreboard::Host + integrity_send::Host + pads_probe::Host {
    fn osync_step(&mut self, me: u64, now: u64);
    fn csync_step(&mut self, me: u64, now: u64);
    fn drops_step(&mut self, me: u64, now: u64);
    fn logsend_step(&mut self, now: u64);
}

pub fn tick_checks<H: Host>(
    host: &mut H,
    f4: &mut F4State,
    sync_scoreboard: bool,
    scoreboard_key: i32,
    remotes: &BTreeMap<u16, F4Remote>,
    pads: &mut PadsProbe,
    me: u64,
    now: u64,
) {
    f4_scoreboard::scoreboard_frame(host, f4, sync_scoreboard, scoreboard_key, remotes);
    host.osync_step(me, now);
    host.csync_step(me, now);
    host.drops_step(me, now);
    host.logsend_step(now);
    integrity_send::integrity_report(host);
    pads_probe::pads_probe(host, pads, now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire;
    use std::collections::BTreeMap;

    struct Mock {
        events: Vec<String>,
        logs: Vec<String>,
        key: bool,
        my_id: i32,
        srtt: f64,
        mv: usize,
        nm: usize,
        tm: usize,
        or: usize,
        cs: usize,
        pending: Option<(Vec<u8>, usize)>,
        slot: bool,
        xinput_calls: u32,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                logs: Vec::new(),
                key: false,
                my_id: 5,
                srtt: 42.5,
                mv: 2,
                nm: 3,
                tm: 4,
                or: 5,
                cs: 6,
                pending: None,
                slot: false,
                xinput_calls: 0,
            }
        }
    }

    impl f4_scoreboard::Host for Mock {
        fn key_down(&mut self, key: i32) -> bool {
            self.events.push(format!("key_down {}", key));
            self.key
        }
        fn my_id(&mut self) -> i32 {
            self.events.push("my_id".into());
            self.my_id
        }
        fn rel_srtt(&mut self) -> f64 {
            self.events.push("srtt".into());
            self.srtt
        }
        fn mine_vehicles(&mut self) -> usize {
            self.events.push("mine_vehicles".into());
            self.mv
        }
        fn npc_mine(&mut self) -> usize {
            self.events.push("npc_mine".into());
            self.nm
        }
        fn traffic_mine(&mut self) -> usize {
            self.events.push("traffic_mine".into());
            self.tm
        }
        fn obj_remote(&mut self) -> usize {
            self.events.push("obj_remote".into());
            self.or
        }
        fn crime_states(&mut self) -> usize {
            self.events.push("crime_states".into());
            self.cs
        }
        fn log(&mut self, line: String) {
            self.events.push("f4_log".into());
            self.logs.push(line);
        }
    }

    impl integrity_send::Host for Mock {
        fn integrity_take(&mut self) -> Option<(Vec<u8>, usize)> {
            self.events.push("take".into());
            self.pending.take()
        }
        fn send_blob(&mut self, kind: u8, report: Vec<u8>) {
            self.events
                .push(format!("send_blob {} {}", kind, report.len()));
        }
        fn log(&mut self, line: String) {
            self.events.push("integrity_log".into());
            self.logs.push(line);
        }
    }

    impl pads_probe::Host for Mock {
        fn get_slot_ready(&mut self) -> bool {
            self.events.push("pads_ready".into());
            self.slot
        }
        fn calls(&mut self) -> u32 {
            self.events.push("pads_calls".into());
            self.xinput_calls
        }
        fn log(&mut self, line: String) {
            self.events.push("pads_log".into());
            self.logs.push(line);
        }
    }

    impl Host for Mock {
        fn osync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("osync {} {}", me, now));
        }
        fn csync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("csync {} {}", me, now));
        }
        fn drops_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("drops {} {}", me, now));
        }
        fn logsend_step(&mut self, now: u64) {
            self.events.push(format!("logsend {}", now));
        }
    }

    fn rem(kind: u8, left: bool) -> F4Remote {
        F4Remote { kind, left }
    }

    #[test]
    fn scoreboard_edge_logs_then_sync_steps_integrity_and_pads_probe_run_in_order() {
        let mut h = Mock::new();
        h.key = true;
        h.pending = Some((vec![1, 2, 3], 2));
        h.slot = true;
        let mut f4 = F4State::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(1, rem(wire::ENTITY_PLAYER, false));
        remotes.insert(2, rem(wire::ENTITY_VEHICLE, false));
        remotes.insert(3, rem(wire::ENTITY_PED, false));
        remotes.insert(4, rem(wire::ENTITY_PLAYER, true));
        let mut pads = PadsProbe::default();
        tick_checks(&mut h, &mut f4, true, 0x73, &remotes, &mut pads, 55, 1000);
        assert_eq!(
            h.events,
            vec![
                "key_down 115".to_string(),
                "my_id".to_string(),
                "srtt".to_string(),
                "mine_vehicles".to_string(),
                "npc_mine".to_string(),
                "traffic_mine".to_string(),
                "obj_remote".to_string(),
                "crime_states".to_string(),
                "f4_log".to_string(),
                "osync 55 1000".to_string(),
                "csync 55 1000".to_string(),
                "drops 55 1000".to_string(),
                "logsend 1000".to_string(),
                "take".to_string(),
                "send_blob 54 3".to_string(),
                "integrity_log".to_string(),
                "pads_ready".to_string(),
            ]
        );
        assert_eq!(
            h.logs,
            vec![
                "scoreboard(F4): id=5 rtt=42ms remotes(pl=1 veh=1 ped=1) mine(veh=2 npc=3 traffic=4) obj=5 crime=6"
                    .to_string(),
                "integrity: reported 2 file(s) to the server (3 bytes)".to_string(),
            ]
        );
        assert_eq!(pads.since, 1000);
        assert!(!pads.said);
    }

    #[test]
    fn disabled_scoreboard_reads_no_key_but_steps_still_run() {
        let mut h = Mock::new();
        h.key = true;
        let mut f4 = F4State::default();
        let remotes = BTreeMap::new();
        let mut pads = PadsProbe::default();
        tick_checks(&mut h, &mut f4, false, 0x73, &remotes, &mut pads, 55, 2000);
        assert_eq!(
            h.events,
            vec![
                "osync 55 2000".to_string(),
                "csync 55 2000".to_string(),
                "drops 55 2000".to_string(),
                "logsend 2000".to_string(),
                "take".to_string(),
                "pads_ready".to_string(),
            ]
        );
        assert!(h.logs.is_empty());
        assert!(!f4.down);
    }

    #[test]
    fn pads_probe_fires_once_after_a_minute_with_the_zero_calls_suffix() {
        let mut h = Mock::new();
        h.slot = true;
        h.xinput_calls = 0;
        let mut f4 = F4State::default();
        let remotes = BTreeMap::new();
        let mut pads = PadsProbe {
            since: 1,
            said: false,
        };
        tick_checks(&mut h, &mut f4, false, 0, &remotes, &mut pads, 55, 60001);
        assert!(pads.said);
        assert_eq!(
            h.events[h.events.len() - 3..],
            vec!["pads_calls".to_string(), "pads_calls".to_string(), "pads_log".to_string()]
        );
        assert_eq!(
            h.logs,
            vec!["pads: the game made 0 XInput calls through the filter in the last minute: it is not reading controllers this way"]
        );
    }
}
