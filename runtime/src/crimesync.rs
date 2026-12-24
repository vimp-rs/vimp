use std::collections::{BTreeMap, HashSet};

use crate::wire::ENTITY_VEHICLE;

pub const KIND_HELLO_CRIME: u8 = 47;
pub const KIND_CRIME_EVENT: u8 = 48;
pub const NODE_WANTED: u8 = 17;
pub const CRIME_ROBBERY_START: u8 = 1;
pub const CRIME_ROBBERY_PROGRESS: u8 = 2;
pub const CRIME_ROBBERY_END: u8 = 3;
pub const CRIME_REGISTER_LOOTED: u8 = 4;
pub const CRIME_SAFE_CRACKED: u8 = 5;
pub const CRIME_ALARM: u8 = 6;
pub const K_GET_WANTED_SCORE: u64 = 0xB7E0_9B74_22A0_29FE;
pub const K_IS_VEH_ALARM_ACTIVE: u64 = 0xBADB_A0A6_2170_658B;
pub const K_SET_VEH_ALARM: u64 = 0xAF1B_44AD_E11A_2AB3;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WantedInfo {
    pub stars: u8,
    pub score: u32,
    pub pos: [f32; 3],
    pub flags: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub ped: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MyVehicle {
    pub net: u16,
    pub veh: u64,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn log(&mut self, line: String);
    fn send_blob(&mut self, kind: u8, body: Vec<u8>);
    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>);
    fn ped_valid(&mut self, ped: u64) -> bool;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn get_wanted_score(&mut self, me: u64) -> Option<i32>;
    fn is_veh_alarm_active(&mut self, veh: u64) -> Option<bool>;
    fn set_veh_alarm(&mut self, veh: u64, on: bool) -> bool;
    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn my_vehicles(&mut self) -> Vec<MyVehicle>;
}

#[derive(Debug, Default, Clone)]
pub struct State {
    pub active: bool,
    pub broken: bool,
    pub sent_score: u32,
    pub remote_wanted: BTreeMap<u16, WantedInfo>,
    pub crime_states: BTreeMap<u32, u8>,
    pub alarm_sent: HashSet<u16>,
    pub step_at: u64,
    pub sum_at: u64,
    pub wanted_tx: u32,
    pub wanted_rx: u32,
    pub events_tx: u32,
    pub events_rx: u32,
    pub alarms_applied: u32,
}

fn read_u32(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

fn read_f32(d: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}

fn write_pos(b: &mut [u8], at: usize, pos: [f32; 3]) {
    for i in 0..3 {
        b[at + 4 * i..at + 4 * i + 4].copy_from_slice(&pos[i].to_le_bytes());
    }
}

impl State {
    pub fn new() -> Self {
        State::default()
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.sent_score = 0;
        self.remote_wanted.clear();
        self.crime_states.clear();
        self.alarm_sent.clear();
    }

    pub fn wanted_on(&self) -> bool {
        self.active
    }

    pub fn robbery_on(&self) -> bool {
        self.active
    }

    pub fn alarm_on(&self) -> bool {
        self.active
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.reset();
        host.send_blob(KIND_HELLO_CRIME, Vec::new());
    }

    pub fn on_blob<H: Host>(&mut self, host: &mut H, kind: u8, b: &[u8]) -> bool {
        if kind == KIND_HELLO_CRIME {
            self.active = true;
            host.log("crime: server syncs wanted/crime/alarms".to_string());
            return true;
        }
        if kind != KIND_CRIME_EVENT || b.len() < 20 {
            return false;
        }
        let ckind = b[0];
        let loc = read_u32(b, 1);
        let pos = [read_f32(b, 5), read_f32(b, 9), read_f32(b, 13)];
        let st = b[17];
        self.crime_states.insert(loc, st);
        self.events_rx += 1;
        if ckind == CRIME_ALARM && self.alarm_on() {
            for (_, rm) in host.remotes() {
                if rm.kind != ENTITY_VEHICLE || !rm.spawned || !host.entity_exists(rm.ped) {
                    continue;
                }
                let at = host.entity_coords(rm.ped);
                let dx = at[0] - pos[0];
                let dy = at[1] - pos[1];
                let dz = at[2] - pos[2];
                if dx * dx + dy * dy + dz * dz <= 9.0 && host.set_veh_alarm(rm.ped, st != 0) {
                    self.alarms_applied += 1;
                }
            }
        }
        true
    }

    pub fn on_wanted_node(&mut self, net: u16, d: &[u8]) {
        if d.len() < 18 {
            return;
        }
        let w = WantedInfo {
            stars: d[0],
            score: read_u32(d, 1),
            pos: [read_f32(d, 5), read_f32(d, 9), read_f32(d, 13)],
            flags: d[17],
        };
        self.remote_wanted.insert(net, w);
        self.wanted_rx += 1;
    }

    pub fn report_crime<H: Host>(
        &mut self,
        host: &mut H,
        ckind: u8,
        loc_hash: u32,
        x: f32,
        y: f32,
        z: f32,
        state: u8,
    ) {
        let my_id = host.my_id();
        if !self.active || my_id < 0 {
            return;
        }
        let mut b = vec![0u8; 20];
        b[0] = ckind;
        b[1..5].copy_from_slice(&loc_hash.to_le_bytes());
        write_pos(&mut b, 5, [x, y, z]);
        b[17] = state;
        b[18..20].copy_from_slice(&(my_id as u16).to_le_bytes());
        host.send_blob(KIND_CRIME_EVENT, b);
        self.events_tx += 1;
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        let my_id = host.my_id();
        if self.broken || my_id < 0 || !host.ped_valid(me) {
            return;
        }
        let w_on = self.wanted_on();
        let a_on = self.alarm_on();
        let r_on = self.robbery_on();
        if !w_on && !a_on && !r_on {
            return;
        }
        if now.wrapping_sub(self.sum_at) >= 60_000 {
            if self.sum_at != 0
                && (self.wanted_tx > 0
                    || self.wanted_rx > 0
                    || self.events_tx > 0
                    || self.events_rx > 0
                    || self.alarms_applied > 0)
            {
                host.log(format!(
                    "crime: wanted tx {} rx {}, events tx {} rx {}, alarms {}",
                    self.wanted_tx, self.wanted_rx, self.events_tx, self.events_rx, self.alarms_applied
                ));
            }
            self.sum_at = now;
        }
        if now.wrapping_sub(self.step_at) < 500 {
            return;
        }
        self.step_at = now;
        if w_on {
            let Some(score) = host.get_wanted_score(me) else {
                self.broken = true;
                host.log("crime: off: GET_WANTED_SCORE failed (guarded)".to_string());
                return;
            };
            let u = if score > 0 { score as u32 } else { 0 };
            if u != self.sent_score {
                self.sent_score = u;
                let stars = if u == 0 {
                    0
                } else if u < 100 {
                    1
                } else if u < 300 {
                    2
                } else if u < 600 {
                    3
                } else if u < 1000 {
                    4
                } else {
                    5
                };
                let at = host.entity_coords(me);
                let mut d = vec![0u8; 18];
                d[0] = stars;
                d[1..5].copy_from_slice(&u.to_le_bytes());
                write_pos(&mut d, 5, at);
                host.push_node(my_id as u16, NODE_WANTED, d);
                self.wanted_tx += 1;
            }
        }
        if a_on && self.active {
            for mv in host.my_vehicles() {
                if mv.net == 0 || !host.entity_exists(mv.veh) {
                    continue;
                }
                let Some(on) = host.is_veh_alarm_active(mv.veh) else {
                    continue;
                };
                let was = self.alarm_sent.contains(&mv.net);
                if on != was {
                    if on {
                        self.alarm_sent.insert(mv.net);
                    } else {
                        self.alarm_sent.remove(&mv.net);
                    }
                    let at = host.entity_coords(mv.veh);
                    self.report_crime(
                        host,
                        CRIME_ALARM,
                        (mv.net as u32) | 0xA1A0_0000,
                        at[0],
                        at[1],
                        at[2],
                        if on { 1 } else { 0 },
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        id: i32,
        invalid: HashSet<u64>,
        missing: HashSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        wanted: BTreeMap<u64, Option<i32>>,
        alarm_active: BTreeMap<u64, Option<bool>>,
        alarm_fail: HashSet<u64>,
        remotes: Vec<(u16, Remote)>,
        vehicles: Vec<MyVehicle>,
        blobs: Vec<(u8, Vec<u8>)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
        wanted_calls: Vec<u64>,
        alarm_read_calls: Vec<u64>,
        set_alarm_calls: Vec<(u64, bool)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                invalid: HashSet::new(),
                missing: HashSet::new(),
                coords: BTreeMap::new(),
                wanted: BTreeMap::new(),
                alarm_active: BTreeMap::new(),
                alarm_fail: HashSet::new(),
                remotes: Vec::new(),
                vehicles: Vec::new(),
                blobs: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
                wanted_calls: Vec::new(),
                alarm_read_calls: Vec::new(),
                set_alarm_calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn send_blob(&mut self, kind: u8, body: Vec<u8>) {
            self.blobs.push((kind, body));
        }
        fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
            self.nodes.push((net, node, data));
        }
        fn ped_valid(&mut self, ped: u64) -> bool {
            !self.invalid.contains(&ped)
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            !self.missing.contains(&entity)
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }
        fn get_wanted_score(&mut self, me: u64) -> Option<i32> {
            self.wanted_calls.push(me);
            match self.wanted.get(&me) {
                None => Some(0),
                Some(v) => *v,
            }
        }
        fn is_veh_alarm_active(&mut self, veh: u64) -> Option<bool> {
            self.alarm_read_calls.push(veh);
            match self.alarm_active.get(&veh) {
                None => Some(false),
                Some(v) => *v,
            }
        }
        fn set_veh_alarm(&mut self, veh: u64, on: bool) -> bool {
            self.set_alarm_calls.push((veh, on));
            !self.alarm_fail.contains(&veh)
        }
        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes.clone()
        }
        fn my_vehicles(&mut self) -> Vec<MyVehicle> {
            self.vehicles.clone()
        }
    }

    fn event(ckind: u8, loc: u32, pos: [f32; 3], st: u8, me: u16) -> Vec<u8> {
        let mut b = vec![0u8; 20];
        b[0] = ckind;
        b[1..5].copy_from_slice(&loc.to_le_bytes());
        write_pos(&mut b, 5, pos);
        b[17] = st;
        b[18..20].copy_from_slice(&me.to_le_bytes());
        b
    }

    fn wanted_node(stars: u8, score: u32, pos: [f32; 3], flags: u8) -> Vec<u8> {
        let mut d = vec![0u8; 18];
        d[0] = stars;
        d[1..5].copy_from_slice(&score.to_le_bytes());
        write_pos(&mut d, 5, pos);
        d[17] = flags;
        d
    }

    fn active_state() -> State {
        State {
            active: true,
            ..State::default()
        }
    }

    #[test]
    fn reset_clears_only_the_session_fields_and_hello_announces() {
        let mut h = Mock::new();
        let mut c = State {
            active: true,
            broken: true,
            sent_score: 7,
            step_at: 11,
            sum_at: 12,
            wanted_tx: 1,
            wanted_rx: 2,
            events_tx: 3,
            events_rx: 4,
            alarms_applied: 5,
            ..State::default()
        };
        c.remote_wanted.insert(
            3,
            WantedInfo {
                stars: 2,
                score: 150,
                pos: [1.0, 2.0, 3.0],
                flags: 4,
            },
        );
        c.crime_states.insert(99, 1);
        c.alarm_sent.insert(8);
        c.reset();
        assert!(!c.active);
        assert_eq!(c.sent_score, 0);
        assert!(c.remote_wanted.is_empty());
        assert!(c.crime_states.is_empty());
        assert!(c.alarm_sent.is_empty());
        assert!(c.broken);
        assert_eq!((c.step_at, c.sum_at), (11, 12));
        assert_eq!((c.wanted_tx, c.wanted_rx, c.events_tx, c.events_rx, c.alarms_applied), (1, 2, 3, 4, 5));

        c.active = true;
        c.sent_score = 9;
        c.remote_wanted.insert(1, WantedInfo::default());
        c.crime_states.insert(1, 1);
        c.alarm_sent.insert(1);
        h.logs.clear();
        h.blobs.clear();
        c.hello(&mut h);
        assert!(!c.active);
        assert_eq!(c.sent_score, 0);
        assert!(c.remote_wanted.is_empty());
        assert!(c.crime_states.is_empty());
        assert!(c.alarm_sent.is_empty());
        assert_eq!(h.blobs, vec![(KIND_HELLO_CRIME, Vec::new())]);
        assert!(h.logs.is_empty());
        assert!(!c.wanted_on());
        assert!(!c.robbery_on());
        assert!(!c.alarm_on());
        c.active = true;
        assert!(c.wanted_on());
        assert!(c.robbery_on());
        assert!(c.alarm_on());
    }

    #[test]
    fn on_blob_hello_and_malformed_events() {
        let mut h = Mock::new();
        let mut c = State::new();
        assert!(c.on_blob(&mut h, KIND_HELLO_CRIME, &[]));
        assert!(c.active);
        assert_eq!(h.logs, vec!["crime: server syncs wanted/crime/alarms".to_string()]);

        h.logs.clear();
        assert!(!c.on_blob(&mut h, 99, &[]));
        assert!(!c.on_blob(&mut h, KIND_CRIME_EVENT, &[0u8; 19]));
        assert!(c.crime_states.is_empty());
        assert_eq!(c.events_rx, 0);
        assert!(h.logs.is_empty());

        assert!(c.on_blob(&mut h, KIND_HELLO_CRIME, &[1, 2, 3]));
        assert!(c.active);
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn crime_event_records_state_and_applies_alarm_within_three_metres() {
        let mut h = Mock::new();
        let mut c = active_state();
        h.remotes = vec![
            (1, Remote { kind: ENTITY_VEHICLE, spawned: true, ped: 500 }),
            (2, Remote { kind: ENTITY_VEHICLE, spawned: true, ped: 501 }),
            (3, Remote { kind: ENTITY_VEHICLE, spawned: true, ped: 502 }),
            (4, Remote { kind: ENTITY_VEHICLE, spawned: false, ped: 503 }),
            (5, Remote { kind: 1, spawned: true, ped: 504 }),
            (6, Remote { kind: ENTITY_VEHICLE, spawned: true, ped: 505 }),
            (7, Remote { kind: ENTITY_VEHICLE, spawned: true, ped: 506 }),
        ];
        h.coords.insert(500, [2.0, 2.0, 1.0]);
        h.coords.insert(501, [3.001, 0.0, 0.0]);
        h.coords.insert(502, [0.0, 0.0, 0.0]);
        h.coords.insert(503, [0.0, 0.0, 0.0]);
        h.coords.insert(504, [0.0, 0.0, 0.0]);
        h.missing.insert(505);
        h.coords.insert(506, [-3.0, 0.0, 0.0]);
        h.alarm_fail.insert(502);

        let body = event(CRIME_ALARM, 0x1122_3344, [0.0, 0.0, 0.0], 1, 77);
        assert!(c.on_blob(&mut h, KIND_CRIME_EVENT, &body));
        assert_eq!(c.events_rx, 1);
        assert_eq!(c.crime_states.get(&0x1122_3344), Some(&1));
        assert_eq!(
            h.set_alarm_calls,
            vec![(500, true), (502, true), (506, true)]
        );
        assert_eq!(c.alarms_applied, 2);

        h.set_alarm_calls.clear();
        let off = event(CRIME_ALARM, 5, [0.0, 0.0, 0.0], 0, 77);
        assert!(c.on_blob(&mut h, KIND_CRIME_EVENT, &off));
        assert_eq!(h.set_alarm_calls, vec![(500, false), (502, false), (506, false)]);
        assert_eq!(c.alarms_applied, 4);
        assert_eq!(c.crime_states.get(&5), Some(&0));
        assert_eq!(c.events_rx, 2);

        h.set_alarm_calls.clear();
        let other = event(CRIME_ROBBERY_START, 6, [0.0, 0.0, 0.0], 1, 77);
        assert!(c.on_blob(&mut h, KIND_CRIME_EVENT, &other));
        assert_eq!(c.crime_states.get(&6), Some(&1));
        assert_eq!(c.events_rx, 3);
        assert!(h.set_alarm_calls.is_empty());

        let mut c = State::new();
        let mut h = Mock::new();
        h.remotes = vec![(1, Remote { kind: ENTITY_VEHICLE, spawned: true, ped: 500 })];
        h.coords.insert(500, [0.0; 3]);
        assert!(c.on_blob(&mut h, KIND_CRIME_EVENT, &event(CRIME_ALARM, 8, [0.0; 3], 1, 1)));
        assert_eq!(c.crime_states.get(&8), Some(&1));
        assert_eq!(c.events_rx, 1);
        assert!(h.set_alarm_calls.is_empty());
        assert_eq!(c.alarms_applied, 0);
    }

    #[test]
    fn wanted_node_parses_short_and_overwrites() {
        let mut c = State::new();
        c.on_wanted_node(7, &[0u8; 17]);
        assert!(c.remote_wanted.is_empty());
        assert_eq!(c.wanted_rx, 0);
        let d = wanted_node(4, 650, [1.5, -2.0, 3.25], 0xA5);
        c.on_wanted_node(7, &d);
        assert_eq!(c.wanted_rx, 1);
        assert_eq!(
            c.remote_wanted.get(&7),
            Some(&WantedInfo {
                stars: 4,
                score: 650,
                pos: [1.5, -2.0, 3.25],
                flags: 0xA5
            })
        );
        let d2 = wanted_node(1, 10, [0.0; 3], 0);
        c.on_wanted_node(7, &d2);
        assert_eq!(c.wanted_rx, 2);
        assert_eq!(c.remote_wanted.get(&7).unwrap().stars, 1);
        assert_eq!(c.remote_wanted.get(&7).unwrap().score, 10);
        assert_eq!(c.remote_wanted.len(), 1);
    }

    #[test]
    fn report_crime_gates_and_writes_me_id_tail() {
        let mut h = Mock::new();
        let mut c = State::new();
        c.report_crime(&mut h, CRIME_ROBBERY_PROGRESS, 0x0102_0304, 1.0, 2.0, 3.0, 2);
        assert!(h.blobs.is_empty());
        assert_eq!(c.events_tx, 0);

        c.active = true;
        h.id = -1;
        c.report_crime(&mut h, CRIME_ALARM, 9, 0.0, 0.0, 0.0, 1);
        assert!(h.blobs.is_empty());

        h.id = 0x1_2345;
        c.report_crime(&mut h, CRIME_ROBBERY_PROGRESS, 0x0102_0304, 1.0, 2.0, 3.0, 2);
        assert_eq!(c.events_tx, 1);
        assert_eq!(h.blobs.len(), 1);
        let (kind, b) = &h.blobs[0];
        assert_eq!(*kind, KIND_CRIME_EVENT);
        assert_eq!(b.len(), 20);
        assert_eq!(b[0], CRIME_ROBBERY_PROGRESS);
        assert_eq!(read_u32(b, 1), 0x0102_0304);
        assert_eq!([read_f32(b, 5), read_f32(b, 9), read_f32(b, 13)], [1.0, 2.0, 3.0]);
        assert_eq!(b[17], 2);
        assert_eq!(u16::from_le_bytes([b[18], b[19]]), 0x2345);
    }

    #[test]
    fn step_gates_broken_invalid_inactive_and_summarises_at_60s() {
        let mut h = Mock::new();
        h.id = 5;
        let mut c = active_state();
        c.broken = true;
        c.sum_at = 1000;
        c.wanted_tx = 1;
        c.step(&mut h, 100, 61_000);
        assert_eq!(c.sum_at, 1000);
        assert!(h.logs.is_empty());
        assert!(h.wanted_calls.is_empty());

        c.broken = false;
        h.invalid.insert(100);
        c.step(&mut h, 100, 61_000);
        assert_eq!(c.sum_at, 1000);
        h.invalid.clear();
        h.id = -1;
        c.step(&mut h, 100, 61_000);
        assert_eq!(c.sum_at, 1000);
        h.id = 5;
        c.active = false;
        c.step(&mut h, 100, 61_000);
        assert_eq!(c.sum_at, 1000);
        assert!(h.logs.is_empty());

        c.active = true;
        c.step_at = 61_000;
        c.sum_at = 1000;
        c.wanted_tx = 2;
        c.wanted_rx = 3;
        c.events_tx = 4;
        c.events_rx = 5;
        c.alarms_applied = 6;
        c.step(&mut h, 100, 61_000);
        assert_eq!(c.sum_at, 61_000);
        assert_eq!(
            h.logs,
            vec!["crime: wanted tx 2 rx 3, events tx 4 rx 5, alarms 6".to_string()]
        );
        assert!(h.wanted_calls.is_empty());
        assert_eq!((c.wanted_tx, c.wanted_rx, c.events_tx, c.events_rx, c.alarms_applied), (2, 3, 4, 5, 6));

        h.logs.clear();
        c.step(&mut h, 100, 61_500);
        assert_eq!(c.sum_at, 61_000);
        assert!(h.logs.is_empty());
        c.step_at = 121_000;
        c.step(&mut h, 100, 121_000);
        assert_eq!(c.sum_at, 121_000);
        assert_eq!(h.logs.len(), 1);
        h.logs.clear();
        c.wanted_tx = 0;
        c.wanted_rx = 0;
        c.events_tx = 0;
        c.events_rx = 0;
        c.alarms_applied = 0;
        c.step_at = 181_000;
        c.step(&mut h, 100, 181_000);
        assert!(h.logs.is_empty());
        assert_eq!(c.sum_at, 181_000);

        let mut h = Mock::new();
        let mut c = State::new();
        c.active = true;
        c.sum_at = 0;
        c.wanted_tx = 7;
        c.step_at = 100;
        c.step(&mut h, 100, 60_000);
        assert!(h.logs.is_empty());
        assert_eq!(c.sum_at, 60_000);
    }

    #[test]
    fn step_wanted_score_thresholds_node_bytes_and_no_resend() {
        let mut h = Mock::new();
        h.id = 0x1_0007;
        h.coords.insert(100, [1.0, 2.0, 3.0]);
        let mut c = active_state();
        let mut now = 500;

        c.step(&mut h, 100, now);
        assert_eq!(h.wanted_calls, vec![100]);
        assert!(h.nodes.is_empty());
        assert_eq!(c.wanted_tx, 0);
        assert_eq!(c.sent_score, 0);

        for (score, stars) in [
            (99, 1u8),
            (100, 2),
            (299, 2),
            (300, 3),
            (599, 3),
            (600, 4),
            (999, 4),
            (1000, 5),
            (5000, 5),
            (0, 0),
            (-42, 0),
        ] {
            h.wanted.insert(100, Some(score));
            now += 500;
            let before = c.wanted_tx;
            c.step(&mut h, 100, now);
            let u = if score > 0 { score as u32 } else { 0 };
            if before == c.wanted_tx {
                assert_eq!(c.sent_score, u);
                continue;
            }
            assert_eq!(c.sent_score, u);
            assert_eq!(c.wanted_tx, before + 1);
            let (net, node, d) = h.nodes.last().unwrap();
            assert_eq!(*net, 7);
            assert_eq!(*node, NODE_WANTED);
            assert_eq!(d.len(), 18);
            assert_eq!(d[0], stars);
            assert_eq!(read_u32(d, 1), u);
            assert_eq!([read_f32(d, 5), read_f32(d, 9), read_f32(d, 13)], [1.0, 2.0, 3.0]);
            assert_eq!(read_f32(d, 13), 3.0);
            assert_eq!(d[17], 0);
        }
        assert_eq!(c.wanted_tx, 10);

        let count = h.nodes.len();
        now += 500;
        c.step(&mut h, 100, now);
        assert_eq!(h.nodes.len(), count);
        assert_eq!(c.wanted_tx, 10);

        now += 100;
        c.step(&mut h, 100, now);
        let calls = h.wanted_calls.len();
        now += 400;
        c.step(&mut h, 100, now);
        assert_eq!(h.wanted_calls.len(), calls + 1);
    }

    #[test]
    fn step_wanted_fault_latches_broken_and_skips_alarms() {
        let mut h = Mock::new();
        h.id = 5;
        h.wanted.insert(100, None);
        h.vehicles.push(MyVehicle { net: 9, veh: 900 });
        h.alarm_active.insert(900, Some(true));
        h.coords.insert(900, [4.0, 5.0, 6.0]);
        let mut c = active_state();
        c.wanted_tx = 1;
        c.sum_at = 1000;
        c.step(&mut h, 100, 61_000);
        assert!(c.broken);
        assert_eq!(
            h.logs,
            vec![
                "crime: wanted tx 1 rx 0, events tx 0 rx 0, alarms 0".to_string(),
                "crime: off: GET_WANTED_SCORE failed (guarded)".to_string(),
            ]
        );
        assert!(h.nodes.is_empty());
        assert!(h.blobs.is_empty());
        assert!(h.alarm_read_calls.is_empty());
        assert_eq!(c.step_at, 61_000);
        assert_eq!(c.sent_score, 0);

        h.logs.clear();
        h.wanted_calls.clear();
        c.step(&mut h, 100, 61_500);
        assert!(h.logs.is_empty());
        assert!(h.wanted_calls.is_empty());
    }

    #[test]
    fn step_alarm_changes_report_high_bit_loc_and_fault_skips() {
        let mut h = Mock::new();
        h.id = 0x10005;
        h.wanted.insert(100, Some(0));
        h.coords.insert(100, [0.0; 3]);
        h.coords.insert(900, [4.0, 5.0, 6.0]);
        h.vehicles = vec![
            MyVehicle { net: 0, veh: 899 },
            MyVehicle { net: 8, veh: 898 },
            MyVehicle { net: 10, veh: 900 },
            MyVehicle { net: 11, veh: 901 },
        ];
        h.missing.insert(898);
        h.alarm_active.insert(900, Some(false));
        h.alarm_active.insert(901, None);
        let mut c = active_state();
        c.step(&mut h, 100, 500);
        assert_eq!(h.alarm_read_calls, vec![900, 901]);
        assert!(h.blobs.is_empty());
        assert_eq!(c.events_tx, 0);

        h.alarm_read_calls.clear();
        h.alarm_active.insert(900, Some(true));
        c.step(&mut h, 100, 1000);
        assert!(c.alarm_sent.contains(&10));
        assert_eq!(c.events_tx, 1);
        assert_eq!(h.blobs.len(), 1);
        let (kind, b) = &h.blobs[0];
        assert_eq!(*kind, KIND_CRIME_EVENT);
        assert_eq!(b[0], CRIME_ALARM);
        assert_eq!(read_u32(b, 1), 10u32 | 0xA1A0_0000);
        assert_eq!([read_f32(b, 5), read_f32(b, 9), read_f32(b, 13)], [4.0, 5.0, 6.0]);
        assert_eq!(b[17], 1);
        assert_eq!(u16::from_le_bytes([b[18], b[19]]), 5);

        c.step(&mut h, 100, 1500);
        assert_eq!(c.events_tx, 1);
        assert_eq!(h.blobs.len(), 1);
        assert!(c.alarm_sent.contains(&10));

        h.alarm_active.insert(900, Some(false));
        c.step(&mut h, 100, 2000);
        assert!(!c.alarm_sent.contains(&10));
        assert_eq!(c.events_tx, 2);
        let b = &h.blobs[1].1;
        assert_eq!(read_u32(b, 1), 10u32 | 0xA1A0_0000);
        assert_eq!(b[17], 0);

        h.alarm_active.insert(900, Some(true));
        c.step(&mut h, 100, 2500);
        assert!(c.alarm_sent.contains(&10));
        assert_eq!(c.events_tx, 3);
        let b = &h.blobs[2].1;
        assert_eq!(b[17], 1);
    }
}
