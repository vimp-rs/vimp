use std::collections::BTreeMap;

use crate::wire;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct F4State {
    pub down: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct F4Remote {
    pub kind: u8,
    pub left: bool,
}

pub trait Host {
    fn key_down(&mut self, key: i32) -> bool;
    fn my_id(&mut self) -> i32;
    fn rel_srtt(&mut self) -> f64;
    fn mine_vehicles(&mut self) -> usize;
    fn npc_mine(&mut self) -> usize;
    fn traffic_mine(&mut self) -> usize;
    fn obj_remote(&mut self) -> usize;
    fn crime_states(&mut self) -> usize;
    fn log(&mut self, line: String);
}

pub fn scoreboard_frame<H: Host>(
    host: &mut H,
    st: &mut F4State,
    sync_scoreboard: bool,
    scoreboard_key: i32,
    remotes: &BTreeMap<u16, F4Remote>,
) {
    if !sync_scoreboard || scoreboard_key == 0 {
        return;
    }
    let down = host.key_down(scoreboard_key);
    if down && !st.down {
        let mut pl = 0i32;
        let mut veh = 0i32;
        let mut ped = 0i32;
        for rm in remotes.values() {
            if rm.left {
                continue;
            }
            if rm.kind == wire::ENTITY_PLAYER {
                pl += 1;
            } else if rm.kind == wire::ENTITY_VEHICLE {
                veh += 1;
            } else if rm.kind == wire::ENTITY_PED {
                ped += 1;
            }
        }
        let my_id = host.my_id();
        let srtt = host.rel_srtt();
        let rtt = if srtt >= 0.0 { srtt } else { 0.0 };
        let mv = host.mine_vehicles();
        let nm = host.npc_mine();
        let tm = host.traffic_mine();
        let or = host.obj_remote();
        let cs = host.crime_states();
        host.log(format!(
            "scoreboard(F4): id={} rtt={:.0}ms remotes(pl={} veh={} ped={}) mine(veh={} npc={} traffic={}) obj={} crime={}",
            my_id, rtt, pl, veh, ped, mv, nm, tm, or, cs
        ));
    }
    st.down = down;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        key: bool,
        my_id: i32,
        srtt: f64,
        mv: usize,
        nm: usize,
        tm: usize,
        or: usize,
        cs: usize,
        logs: Vec<String>,
    }

    impl Host for Mock {
        fn key_down(&mut self, key: i32) -> bool {
            self.calls.push(format!("key_down {}", key));
            self.key
        }
        fn my_id(&mut self) -> i32 {
            self.calls.push("my_id".into());
            self.my_id
        }
        fn rel_srtt(&mut self) -> f64 {
            self.calls.push("srtt".into());
            self.srtt
        }
        fn mine_vehicles(&mut self) -> usize {
            self.calls.push("mine_vehicles".into());
            self.mv
        }
        fn npc_mine(&mut self) -> usize {
            self.calls.push("npc_mine".into());
            self.nm
        }
        fn traffic_mine(&mut self) -> usize {
            self.calls.push("traffic_mine".into());
            self.tm
        }
        fn obj_remote(&mut self) -> usize {
            self.calls.push("obj_remote".into());
            self.or
        }
        fn crime_states(&mut self) -> usize {
            self.calls.push("crime_states".into());
            self.cs
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn rem(kind: u8, left: bool) -> F4Remote {
        F4Remote { kind, left }
    }

    #[test]
    fn disabled_configuration_reads_nothing_and_keeps_state() {
        let mut h = Mock::default();
        let mut st = F4State { down: false };
        let remotes = BTreeMap::new();
        scoreboard_frame(&mut h, &mut st, false, 0x73, &remotes);
        assert!(h.calls.is_empty());
        assert!(!st.down);
        scoreboard_frame(&mut h, &mut st, true, 0, &remotes);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn rising_edge_only_logs_once_and_release_rearms() {
        let mut h = Mock {
            key: true,
            my_id: 5,
            srtt: 12.6,
            mv: 2,
            nm: 3,
            tm: 4,
            or: 5,
            cs: 6,
            ..Default::default()
        };
        let mut st = F4State::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(1, rem(wire::ENTITY_PLAYER, false));
        remotes.insert(2, rem(wire::ENTITY_PLAYER, false));
        remotes.insert(3, rem(wire::ENTITY_VEHICLE, false));
        remotes.insert(4, rem(wire::ENTITY_PED, false));
        remotes.insert(5, rem(wire::ENTITY_PED, true));
        remotes.insert(6, rem(wire::ENTITY_VEHICLE, true));
        remotes.insert(7, rem(99, false));
        scoreboard_frame(&mut h, &mut st, true, 0x73, &remotes);
        assert!(st.down);
        assert_eq!(
            h.logs,
            vec![
                "scoreboard(F4): id=5 rtt=13ms remotes(pl=2 veh=1 ped=1) mine(veh=2 npc=3 traffic=4) obj=5 crime=6"
            ]
        );
        assert_eq!(
            h.calls,
            vec![
                "key_down 115",
                "my_id",
                "srtt",
                "mine_vehicles",
                "npc_mine",
                "traffic_mine",
                "obj_remote",
                "crime_states",
                "log"
            ]
        );

        h.calls.clear();
        scoreboard_frame(&mut h, &mut st, true, 0x73, &remotes);
        assert_eq!(h.calls, vec!["key_down 115"]);
        assert_eq!(h.logs.len(), 1);

        h.key = false;
        scoreboard_frame(&mut h, &mut st, true, 0x73, &remotes);
        assert!(!st.down);
        h.key = true;
        scoreboard_frame(&mut h, &mut st, true, 0x73, &remotes);
        assert_eq!(h.logs.len(), 2);
    }

    #[test]
    fn negative_srtt_reports_zero_and_counts_are_refreshed_each_press() {
        let mut h = Mock {
            key: true,
            my_id: -1,
            srtt: -1.0,
            ..Default::default()
        };
        let mut st = F4State::default();
        let remotes = BTreeMap::new();
        scoreboard_frame(&mut h, &mut st, true, 0x77, &remotes);
        assert_eq!(
            h.logs,
            vec![
                "scoreboard(F4): id=-1 rtt=0ms remotes(pl=0 veh=0 ped=0) mine(veh=0 npc=0 traffic=0) obj=0 crime=0"
            ]
        );
        h.key = false;
        scoreboard_frame(&mut h, &mut st, true, 0x77, &remotes);
        h.key = true;
        h.srtt = 0.4;
        h.mv = 9;
        scoreboard_frame(&mut h, &mut st, true, 0x77, &remotes);
        assert_eq!(
            h.logs[1],
            "scoreboard(F4): id=-1 rtt=0ms remotes(pl=0 veh=0 ped=0) mine(veh=9 npc=0 traffic=0) obj=0 crime=0"
        );
    }
}
