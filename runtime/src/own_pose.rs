use std::collections::VecDeque;

use crate::blend;
use crate::ridesync::F_VEHICLE;
use crate::wire::{self, Item, Pose, Writer};

pub const K_VEL_SPAN_MS: u64 = 30;
pub const K_SENT_CAP: usize = 16;
pub const K_POSE_EVERY_DEFAULT: f64 = 1000.0 / 30.0;

#[derive(Clone, Debug)]
pub struct OwnPose {
    pub pose_every: f64,
    pub next_pose: f64,
    pub sent_pos: VecDeque<(u64, [f32; 3])>,
    pub last_local_flags: u8,
    pub tp_last_pos: [f32; 3],
    pub tp_last_t: u64,
    pub seq: u32,
    pub last_pose: u64,
    pub my_model: u64,
}

impl Default for OwnPose {
    fn default() -> Self {
        OwnPose {
            pose_every: K_POSE_EVERY_DEFAULT,
            next_pose: 0.0,
            sent_pos: VecDeque::new(),
            last_local_flags: 0,
            tp_last_pos: [0.0; 3],
            tp_last_t: 0,
            seq: 0,
            last_pose: 0,
            my_model: 0,
        }
    }
}

impl OwnPose {
    pub fn new() -> OwnPose {
        OwnPose::default()
    }
}

pub trait Host {
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn state_flags(&mut self, me: u64) -> u8;
    fn duck_watch(&mut self, me: u64, flags: u8, now: u64) -> u8;
    fn input_gait(&mut self, flags: u8, speed: f32, now: u64) -> u8;
    fn our_motion(&mut self, me: u64, flags: u8, vz: f32, now: u64) -> (u8, bool);
    fn my_id(&mut self) -> i32;
    fn shared_now(&mut self, now: u64) -> u32;
    fn push_item(&mut self, item: Item);
    fn log(&mut self, line: String);
    fn unsettle_jump(&mut self, now: u64);
    fn send_msg(&mut self, msg: Vec<u8>);
    fn model_of(&mut self, me: u64) -> u64;
    fn my_model_stale(&mut self) -> bool;
    fn clear_my_model_stale(&mut self);
    fn send_real_model(&mut self) -> bool;
    fn cfg_model(&mut self) -> u64;
    fn sent_model(&mut self) -> u64;
    fn set_sent_model(&mut self, model: u64);
    fn next_node_version(&mut self) -> u16;
    fn push_mirror_event(&mut self, now: u32, event: u8);
    fn send_stage2(&mut self, me: u64, now: u64);
    fn record_pose(&mut self, now: u64, pose: &Pose, my_model: u64);
    fn feed_mirror(&mut self, now: u64, pose: &Pose, my_model: u64);
}

pub fn own_pose_step<H: Host>(host: &mut H, st: &mut OwnPose, me: Option<u64>, now: u64) -> bool {
    let Some(me) = me else {
        return false;
    };
    if (now as f64) < st.next_pose {
        return false;
    }
    let pose_every = st.pose_every;
    st.next_pose = f64::max(st.next_pose + pose_every, now as f64 + pose_every / 2.0);
    let at = host.entity_coords(me);
    let mut p = Pose {
        pos: at,
        heading: host.entity_heading(me),
        ..Default::default()
    };
    let mut from: Option<usize> = None;
    let mut i = st.sent_pos.len();
    while i > 0 {
        i -= 1;
        let s = st.sent_pos[i];
        if s.0 >= now {
            continue;
        }
        from = Some(i);
        if now - s.0 >= K_VEL_SPAN_MS {
            break;
        }
    }
    let from = match from {
        Some(idx) => {
            let s = st.sent_pos[idx];
            if now.wrapping_sub(s.0) > 1000 {
                None
            } else {
                Some(s)
            }
        }
        None => None,
    };
    if let Some(s) = from {
        let dt = (now - s.0) as f32 / 1000.0;
        for k in 0..3 {
            p.vel[k] = (p.pos[k] - s.1[k]) / dt;
        }
        let s2 = p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1];
        if s2 > 100.0 * 100.0 {
            p.vel = [0.0; 3];
        }
    }
    if st.sent_pos.len() == K_SENT_CAP {
        st.sent_pos.pop_front();
    }
    st.sent_pos.push_back((now, p.pos));
    let flags = host.state_flags(me);
    let flags = host.duck_watch(me, flags, now);
    let flags = host.input_gait(flags, p.vel[0].hypot(p.vel[1]), now);
    let (flags, jumped) = host.our_motion(me, flags, p.vel[2], now);
    p.flags = flags;
    st.last_local_flags = flags;
    let my_id = host.my_id();
    if st.tp_last_t != 0
        && (p.flags & F_VEHICLE) == 0
        && my_id >= 0
        && blend::is_teleport(
            st.tp_last_pos,
            p.pos,
            now.wrapping_sub(st.tp_last_t) as f32 / 1000.0,
        )
    {
        let mut data = Vec::with_capacity(12);
        for k in 0..3 {
            data.extend_from_slice(&p.pos[k].to_le_bytes());
        }
        let item = Item {
            kind: wire::ITEM_EVENT,
            net: my_id as u16,
            t: host.shared_now(now),
            event: wire::EVENT_TELEPORT,
            data,
            ..Default::default()
        };
        host.push_item(item);
        let dx = p.pos[0] - st.tp_last_pos[0];
        let dy = p.pos[1] - st.tp_last_pos[1];
        host.log(format!(
            "teleport: ours, {:.0} m in {} ms: said (EVENT_TELEPORT)",
            dx.hypot(dy),
            now.wrapping_sub(st.tp_last_t)
        ));
        host.unsettle_jump(now);
    }
    st.tp_last_pos = p.pos;
    st.tp_last_t = now;
    if my_id >= 0 {
        st.seq = st.seq.wrapping_add(1);
        let mut w = Writer::new(wire::MOVE);
        w.put_u16(my_id as u16);
        w.put_u32(st.seq);
        w.put_u32(host.shared_now(now));
        w.pose(&p);
        host.send_msg(w.b);
    }
    st.last_pose = now;
    let stale = host.my_model_stale();
    if st.my_model == 0 || stale || now % 5000 < 50 {
        st.my_model = host.model_of(me);
    }
    host.clear_my_model_stale();
    let model = if host.send_real_model() && st.my_model != 0 {
        st.my_model
    } else {
        host.cfg_model()
    };
    if my_id >= 0 && model != host.sent_model() {
        let version = host.next_node_version();
        let mut data = vec![0u8; 16];
        data[..8].copy_from_slice(&model.to_le_bytes());
        let item = Item {
            kind: wire::ITEM_NODE,
            net: my_id as u16,
            node: wire::NODE_APPEARANCE,
            version,
            data,
            ..Default::default()
        };
        host.push_item(item);
        host.set_sent_model(model);
    }
    if jumped {
        if my_id >= 0 {
            let item = Item {
                kind: wire::ITEM_EVENT,
                net: my_id as u16,
                t: host.shared_now(now),
                event: wire::EVENT_JUMP,
                ..Default::default()
            };
            host.push_item(item);
        }
        host.push_mirror_event(now as u32, wire::EVENT_JUMP);
    }
    host.send_stage2(me, now);
    host.record_pose(now, &p, st.my_model);
    host.feed_mirror(now, &p, st.my_model);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Reader;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        items: Vec<Item>,
        msgs: Vec<Vec<u8>>,
        unsettles: Vec<u64>,
        mirror_events: Vec<(u32, u8)>,
        stages: Vec<(u64, u64)>,
        records: Vec<(u64, Pose, u64)>,
        feeds: Vec<(u64, Pose, u64)>,
        coords: [f32; 3],
        heading: f32,
        state_flags: u8,
        duck_out: u8,
        gait_out: u8,
        motion_out: u8,
        jumped: bool,
        my_id: i32,
        shared: u32,
        model: u64,
        model_calls: u32,
        stale: bool,
        clear_count: u32,
        send_real: bool,
        cfg_model: u64,
        sent_model: u64,
        node_version: u16,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                items: Vec::new(),
                msgs: Vec::new(),
                unsettles: Vec::new(),
                mirror_events: Vec::new(),
                stages: Vec::new(),
                records: Vec::new(),
                feeds: Vec::new(),
                coords: [0.0; 3],
                heading: 0.0,
                state_flags: 0,
                duck_out: 0,
                gait_out: 0,
                motion_out: 0,
                jumped: false,
                my_id: -1,
                shared: 100,
                model: 0,
                model_calls: 0,
                stale: false,
                clear_count: 0,
                send_real: false,
                cfg_model: 0,
                sent_model: 0,
                node_version: 0,
            }
        }
    }

    impl Host for Mock {
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            self.calls.push("coords".into());
            self.coords
        }
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            self.calls.push("heading".into());
            self.heading
        }
        fn state_flags(&mut self, _me: u64) -> u8 {
            self.calls.push("state_flags".into());
            self.state_flags
        }
        fn duck_watch(&mut self, _me: u64, flags: u8, _now: u64) -> u8 {
            self.calls.push(format!("duck_watch {}", flags));
            self.duck_out
        }
        fn input_gait(&mut self, flags: u8, speed: f32, _now: u64) -> u8 {
            self.calls.push(format!("input_gait {} {:.4}", flags, speed));
            self.gait_out
        }
        fn our_motion(&mut self, _me: u64, flags: u8, vz: f32, _now: u64) -> (u8, bool) {
            self.calls.push(format!("our_motion {} {:.4}", flags, vz));
            (self.motion_out, self.jumped)
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.shared
        }
        fn push_item(&mut self, item: Item) {
            self.calls.push(format!("item {}", item.kind));
            self.items.push(item);
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
        fn unsettle_jump(&mut self, now: u64) {
            self.calls.push("unsettle".into());
            self.unsettles.push(now);
        }
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.calls.push("send_msg".into());
            self.msgs.push(msg);
        }
        fn model_of(&mut self, _me: u64) -> u64 {
            self.calls.push("model_of".into());
            self.model_calls += 1;
            self.model
        }
        fn my_model_stale(&mut self) -> bool {
            self.stale
        }
        fn clear_my_model_stale(&mut self) {
            self.calls.push("clear_stale".into());
            self.clear_count += 1;
            self.stale = false;
        }
        fn send_real_model(&mut self) -> bool {
            self.send_real
        }
        fn cfg_model(&mut self) -> u64 {
            self.cfg_model
        }
        fn sent_model(&mut self) -> u64 {
            self.sent_model
        }
        fn set_sent_model(&mut self, model: u64) {
            self.calls.push(format!("sent_model {}", model));
            self.sent_model = model;
        }
        fn next_node_version(&mut self) -> u16 {
            self.node_version = self.node_version.wrapping_add(1);
            self.node_version
        }
        fn push_mirror_event(&mut self, now: u32, event: u8) {
            self.calls.push("mirror_event".into());
            self.mirror_events.push((now, event));
        }
        fn send_stage2(&mut self, me: u64, now: u64) {
            self.calls.push("stage2".into());
            self.stages.push((me, now));
        }
        fn record_pose(&mut self, now: u64, pose: &Pose, my_model: u64) {
            self.calls.push("record".into());
            self.records.push((now, *pose, my_model));
        }
        fn feed_mirror(&mut self, now: u64, pose: &Pose, my_model: u64) {
            self.calls.push("feed".into());
            self.feeds.push((now, *pose, my_model));
        }
    }

    fn parse_move(msg: &[u8]) -> (u16, u32, u32, Pose) {
        assert_eq!(&msg[..3], &[b'V', b'M', wire::MOVE]);
        let mut r = Reader::new(&msg[3..]);
        let net = r.get_u16();
        let seq = r.get_u32();
        let t = r.get_u32();
        let pos = [r.get_f32(), r.get_f32(), r.get_f32()];
        let heading = r.get_f32();
        let vel = [r.get_f32(), r.get_f32(), r.get_f32()];
        let flags = r.get_u8();
        let rot = [r.get_f32(), r.get_f32()];
        assert!(r.ok);
        assert!(r.p.is_empty());
        (
            net,
            seq,
            t,
            Pose {
                pos,
                heading,
                vel,
                flags,
                rot,
                ..Default::default()
            },
        )
    }

    #[test]
    fn pose_timing_runs_at_average_rate_and_skips_invalid_or_early() {
        let mut h = Mock {
            coords: [1.0, 2.0, 3.0],
            heading: 0.5,
            ..Default::default()
        };
        let mut st = OwnPose::new();
        assert_eq!(st.pose_every, 1000.0 / 30.0);
        assert!(!own_pose_step(&mut h, &mut st, None, 1000));
        assert!(h.calls.is_empty());
        assert_eq!(st.next_pose, 0.0);

        assert!(own_pose_step(&mut h, &mut st, Some(9), 1000));
        let due = 1000.0 + st.pose_every / 2.0;
        assert!((st.next_pose - due).abs() < 1e-9);
        assert!(!own_pose_step(&mut h, &mut st, Some(9), 1016));
        assert!(own_pose_step(&mut h, &mut st, Some(9), 1017));
        assert!((st.next_pose - 1050.0).abs() < 1e-6);
        assert!(!own_pose_step(&mut h, &mut st, Some(9), 1049));
        assert!(own_pose_step(&mut h, &mut st, Some(9), 1050));
        assert!(own_pose_step(&mut h, &mut st, Some(9), 1100));
        assert!((st.next_pose - (1100.0 + st.pose_every / 2.0)).abs() < 1e-9);
        assert_eq!(st.last_pose, 1100);
    }

    #[test]
    fn move_packet_layout_and_seq_only_increment_when_online() {
        let mut h = Mock {
            coords: [1.5, -2.25, 3.0],
            heading: 1.25,
            state_flags: 1,
            duck_out: 2,
            gait_out: 4,
            motion_out: 8,
            shared: 777,
            ..Default::default()
        };
        let mut st = OwnPose::new();
        assert!(own_pose_step(&mut h, &mut st, Some(42), 1000));
        assert!(h.msgs.is_empty());
        assert_eq!(st.seq, 0);
        assert_eq!(st.last_pose, 1000);
        assert_eq!(st.last_local_flags, 8);
        let rec = &h.records[0];
        assert_eq!(rec.0, 1000);
        assert_eq!(rec.1.pos, [1.5, -2.25, 3.0]);
        assert_eq!(rec.1.heading, 1.25);
        assert_eq!(rec.1.flags, 8);
        assert_eq!(rec.1.vel, [0.0; 3]);
        assert_eq!(h.stages, vec![(42, 1000)]);
        assert_eq!(h.feeds.len(), 1);

        h.my_id = 0x1234;
        assert!(own_pose_step(&mut h, &mut st, Some(42), 2000));
        assert_eq!(st.seq, 1);
        let (net, seq, t, p) = parse_move(&h.msgs[0]);
        assert_eq!(net, 0x1234);
        assert_eq!(seq, 1);
        assert_eq!(t, 777);
        assert_eq!(p.pos, [1.5, -2.25, 3.0]);
        assert_eq!(p.heading, 1.25);
        assert_eq!(p.flags, 8);
        assert_eq!(p.rot, [0.0, 0.0]);

        assert!(own_pose_step(&mut h, &mut st, Some(42), 3000));
        assert_eq!(parse_move(&h.msgs[1]).1, 2);
        assert_eq!(st.seq, 2);
    }

    #[test]
    fn flags_pipeline_runs_in_order_with_velocity() {
        let mut h = Mock {
            state_flags: 1,
            duck_out: 2,
            gait_out: 4,
            motion_out: 8,
            jumped: true,
            my_id: 5,
            shared: 321,
            coords: [3.0, 4.0, 0.0],
            ..Default::default()
        };
        let mut st = OwnPose::new();
        st.sent_pos.push_back((900, [0.0, 0.0, 0.0]));
        st.sent_pos.push_back((990, [2.0, 0.0, 0.0]));
        assert!(own_pose_step(&mut h, &mut st, Some(7), 1000));
        let names: Vec<&str> = h
            .calls
            .iter()
            .filter(|c| {
                c.starts_with("state_flags")
                    || c.starts_with("duck_watch")
                    || c.starts_with("input_gait")
                    || c.starts_with("our_motion")
            })
            .map(String::as_str)
            .collect();
        assert_eq!(
            names,
            vec![
                "state_flags",
                "duck_watch 1",
                "input_gait 2 50.0000",
                "our_motion 4 0.0000"
            ]
        );
        let (_, _, _, p) = parse_move(&h.msgs[0]);
        assert_eq!(p.vel, [30.0, 40.0, 0.0]);
        assert_eq!(p.flags, 8);
        assert_eq!(st.last_local_flags, 8);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_EVENT);
        assert_eq!(h.items[0].net, 5);
        assert_eq!(h.items[0].t, 321);
        assert_eq!(h.items[0].event, wire::EVENT_JUMP);
        assert!(h.items[0].data.is_empty());
        assert_eq!(h.mirror_events, vec![(1000, wire::EVENT_JUMP)]);
    }

    #[test]
    fn jump_mirror_event_even_offline_but_no_reliable_item() {
        let mut h = Mock {
            jumped: true,
            my_id: -1,
            motion_out: 9,
            ..Default::default()
        };
        let mut st = OwnPose::new();
        assert!(own_pose_step(&mut h, &mut st, Some(7), 1000));
        assert!(h.items.is_empty());
        assert!(h.msgs.is_empty());
        assert_eq!(h.mirror_events, vec![(1000, wire::EVENT_JUMP)]);
        assert_eq!(h.stages, vec![(7, 1000)]);
        assert_eq!(h.records.len(), 1);
        assert_eq!(h.feeds.len(), 1);
    }

    #[test]
    fn teleport_mark_sends_event_log_unsettle_and_skips_vehicles_or_offline() {
        let mut h = Mock {
            my_id: 5,
            shared: 777,
            ..Default::default()
        };
        let mut st = OwnPose::new();
        h.coords = [0.0, 0.0, 0.0];
        assert!(own_pose_step(&mut h, &mut st, Some(3), 1000));
        assert!(h.items.is_empty());
        assert!(h.logs.is_empty());
        assert!(h.unsettles.is_empty());
        assert_eq!(st.tp_last_t, 1000);
        assert_eq!(st.tp_last_pos, [0.0, 0.0, 0.0]);

        h.coords = [30.0, 40.0, 0.0];
        assert!(own_pose_step(&mut h, &mut st, Some(3), 2000));
        assert_eq!(h.items.len(), 1);
        let it = &h.items[0];
        assert_eq!(it.kind, wire::ITEM_EVENT);
        assert_eq!(it.net, 5);
        assert_eq!(it.t, 777);
        assert_eq!(it.event, wire::EVENT_TELEPORT);
        assert_eq!(it.data.len(), 12);
        let mut data = [0u8; 12];
        data[..4].copy_from_slice(&30.0f32.to_le_bytes());
        data[4..8].copy_from_slice(&40.0f32.to_le_bytes());
        data[8..12].copy_from_slice(&0.0f32.to_le_bytes());
        assert_eq!(it.data, data);
        assert_eq!(
            h.logs,
            vec!["teleport: ours, 50 m in 1000 ms: said (EVENT_TELEPORT)"]
        );
        assert_eq!(h.unsettles, vec![2000]);
        assert_eq!(st.tp_last_pos, [30.0, 40.0, 0.0]);
        assert_eq!(st.tp_last_t, 2000);

        h.calls.clear();
        h.coords = [30.0, 40.0, 0.0];
        assert!(own_pose_step(&mut h, &mut st, Some(3), 3000));
        assert!(h.logs.len() == 1);
        assert!(h.unsettles.len() == 1);
        assert_eq!(st.tp_last_t, 3000);

        let v = F_VEHICLE;
        let mut h2 = Mock {
            my_id: 5,
            duck_out: v,
            motion_out: v,
            ..Default::default()
        };
        let mut st2 = OwnPose::new();
        h2.coords = [0.0, 0.0, 0.0];
        assert!(own_pose_step(&mut h2, &mut st2, Some(3), 1000));
        h2.coords = [80.0, 0.0, 0.0];
        assert!(own_pose_step(&mut h2, &mut st2, Some(3), 2500));
        assert!(h2.logs.is_empty());
        assert_eq!(st2.tp_last_pos, [80.0, 0.0, 0.0]);

        let mut h3 = Mock {
            my_id: -1,
            ..Default::default()
        };
        let mut st3 = OwnPose::new();
        h3.coords = [0.0, 0.0, 0.0];
        assert!(own_pose_step(&mut h3, &mut st3, Some(3), 1000));
        h3.coords = [80.0, 0.0, 0.0];
        assert!(own_pose_step(&mut h3, &mut st3, Some(3), 2500));
        assert!(h3.logs.is_empty());
        assert_eq!(st3.tp_last_pos, [80.0, 0.0, 0.0]);
    }

    #[test]
    fn velocity_window_skips_future_entries_and_ignores_pauses_and_speed_cap() {
        let mut h = Mock::default();
        let mut st = OwnPose::new();
        st.sent_pos.push_back((950, [0.0, 0.0, 0.0]));
        st.sent_pos.push_back((1000, [0.0, 0.0, 0.0]));
        h.coords = [2.0, 0.0, 0.0];
        h.my_id = 1;
        assert!(own_pose_step(&mut h, &mut st, Some(1), 1000));
        let (_, _, _, p) = parse_move(&h.msgs[0]);
        assert_eq!(p.vel, [40.0, 0.0, 0.0]);

        let mut h = Mock::default();
        let mut st = OwnPose::new();
        st.sent_pos.push_back((0, [0.0, 0.0, 0.0]));
        h.coords = [50.0, 0.0, 0.0];
        h.my_id = 1;
        assert!(own_pose_step(&mut h, &mut st, Some(1), 2000));
        let (_, _, _, p) = parse_move(&h.msgs[0]);
        assert_eq!(p.vel, [0.0; 3]);

        let mut h = Mock::default();
        let mut st = OwnPose::new();
        st.sent_pos.push_back((900, [0.0, 0.0, 0.0]));
        h.coords = [10.0, 0.0, 0.0];
        h.my_id = 1;
        assert!(own_pose_step(&mut h, &mut st, Some(1), 1000));
        let (_, _, _, p) = parse_move(&h.msgs[0]);
        assert_eq!(p.vel, [100.0, 0.0, 0.0]);

        let mut h = Mock::default();
        let mut st = OwnPose::new();
        st.sent_pos.push_back((900, [0.0, 0.0, 0.0]));
        h.coords = [10.1, 0.0, 0.0];
        h.my_id = 1;
        assert!(own_pose_step(&mut h, &mut st, Some(1), 1000));
        let (_, _, _, p) = parse_move(&h.msgs[0]);
        assert_eq!(p.vel, [0.0; 3]);

        let mut h = Mock::default();
        let mut st = OwnPose::new();
        st.sent_pos.push_back((1000, [0.0, 0.0, 0.0]));
        st.sent_pos.push_back((950, [0.0, 0.0, 0.0]));
        h.coords = [2.0, 0.0, 0.0];
        h.my_id = 1;
        assert!(own_pose_step(&mut h, &mut st, Some(1), 1000));
        let (_, _, _, p) = parse_move(&h.msgs[0]);
        assert_eq!(p.vel, [40.0, 0.0, 0.0]);
    }

    #[test]
    fn sent_position_ring_keeps_the_newest_sixteen() {
        let mut h = Mock::default();
        let mut st = OwnPose::new();
        for i in 0..16 {
            st.sent_pos.push_back((900 + i * 5, [i as f32, 0.0, 0.0]));
        }
        h.coords = [0.0, 0.0, 0.0];
        assert!(own_pose_step(&mut h, &mut st, Some(1), 1000));
        assert_eq!(st.sent_pos.len(), 16);
        assert_eq!(st.sent_pos.front().unwrap().0, 905);
        let back = st.sent_pos.back().unwrap();
        assert_eq!(back.0, 1000);
        assert_eq!(back.1, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn model_cache_refresh_rules_and_appearance_node() {
        let mut h = Mock {
            my_id: 8,
            model: 101,
            send_real: true,
            ..Default::default()
        };
        let mut st = OwnPose::new();
        assert!(own_pose_step(&mut h, &mut st, Some(4), 1000));
        assert_eq!(h.model_calls, 1);
        assert_eq!(h.clear_count, 1);
        assert_eq!(st.my_model, 101);
        assert_eq!(h.sent_model, 101);
        assert_eq!(h.items.len(), 1);
        let node = &h.items[0];
        assert_eq!(node.kind, wire::ITEM_NODE);
        assert_eq!(node.net, 8);
        assert_eq!(node.node, wire::NODE_APPEARANCE);
        assert_eq!(node.version, 1);
        assert_eq!(node.data.len(), 16);
        assert_eq!(&node.data[..8], &101u64.to_le_bytes());
        assert_eq!(&node.data[8..], &[0u8; 8]);
        assert_eq!(h.records[0].2, 101);

        assert!(own_pose_step(&mut h, &mut st, Some(4), 2000));
        assert_eq!(h.model_calls, 1);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.sent_model, 101);

        h.model = 202;
        h.stale = true;
        assert!(own_pose_step(&mut h, &mut st, Some(4), 3000));
        assert_eq!(h.model_calls, 2);
        assert_eq!(st.my_model, 202);
        assert_eq!(h.sent_model, 202);
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.items[1].version, 2);
        assert_eq!(&h.items[1].data[..8], &202u64.to_le_bytes());

        h.model = 303;
        assert!(own_pose_step(&mut h, &mut st, Some(4), 5049));
        assert_eq!(h.model_calls, 3);
        assert_eq!(h.sent_model, 303);
        assert_eq!(h.items.len(), 3);
        assert_eq!(h.items[2].version, 3);

        assert!(own_pose_step(&mut h, &mut st, Some(4), 6000));
        assert_eq!(h.model_calls, 3);

        h.send_real = false;
        h.cfg_model = 555;
        assert!(own_pose_step(&mut h, &mut st, Some(4), 7000));
        assert_eq!(h.sent_model, 555);
        assert_eq!(&h.items[3].data[..8], &555u64.to_le_bytes());
        assert_eq!(h.items[3].version, 4);

        let mut h = Mock {
            my_id: 8,
            model: 0,
            send_real: true,
            cfg_model: 77,
            ..Default::default()
        };
        let mut st = OwnPose::new();
        assert!(own_pose_step(&mut h, &mut st, Some(4), 1000));
        assert_eq!(st.my_model, 0);
        assert_eq!(h.sent_model, 77);
        assert_eq!(h.records[0].2, 0);

        let mut h = Mock {
            my_id: -1,
            model: 101,
            send_real: true,
            ..Default::default()
        };
        let mut st = OwnPose::new();
        assert!(own_pose_step(&mut h, &mut st, Some(4), 1000));
        assert_eq!(st.my_model, 101);
        assert!(h.items.is_empty());
        assert_eq!(h.sent_model, 0);
        assert_eq!(h.records[0].2, 101);
    }

    #[test]
    fn send_order_is_teleport_unsettle_move_node_jump_mirror_stage_record_feed() {
        let mut h = Mock {
            my_id: 5,
            shared: 400,
            model: 101,
            send_real: true,
            jumped: true,
            ..Default::default()
        };
        let mut st = OwnPose::new();
        h.coords = [0.0, 0.0, 0.0];
        assert!(own_pose_step(&mut h, &mut st, Some(9), 1000));
        h.calls.clear();
        h.items.clear();
        h.coords = [30.0, 40.0, 0.0];
        h.stale = true;
        h.model = 202;
        assert!(own_pose_step(&mut h, &mut st, Some(9), 2000));
        let relevant: Vec<&str> = h
            .calls
            .iter()
            .map(String::as_str)
            .filter(|c| {
                matches!(
                    *c,
                    "log" | "unsettle" | "send_msg" | "item 3" | "item 4" | "mirror_event"
                        | "stage2" | "record" | "feed"
                )
            })
            .collect();
        assert_eq!(
            relevant,
            vec![
                "item 4",
                "log",
                "unsettle",
                "send_msg",
                "item 3",
                "item 4",
                "mirror_event",
                "stage2",
                "record",
                "feed"
            ]
        );
        assert_eq!(h.items[0].event, wire::EVENT_TELEPORT);
        assert_eq!(h.items[1].kind, wire::ITEM_NODE);
        assert_eq!(h.items[1].version, 2);
        assert_eq!(h.items[2].event, wire::EVENT_JUMP);
        assert_eq!(h.stages.last().unwrap(), &(9, 2000));
        assert_eq!(h.records.last().unwrap().0, 2000);
        assert_eq!(h.feeds.last().unwrap().0, 2000);
        assert_eq!(h.records.last().unwrap().2, 202);
        assert_eq!(h.feeds.last().unwrap().2, 202);
    }
}
