use crate::anim;
use crate::player_spawn;
use crate::wire;
use std::collections::VecDeque;

pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn shared_now(&mut self, now: u64) -> u32;
    fn render_time(&mut self, now: u64) -> u32;
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug)]
pub struct RemoteNodeState {
    pub name: String,
    pub veh_net: u16,
    pub seat: i8,
    pub last_seat_try: u64,
    pub weapon: u64,
    pub aiming: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub aim_prev: [f32; 3],
    pub aim_prev_when: u64,
    pub have_motion: bool,
    pub motion: anim::MotionNode,
    pub motion_at: u64,
    pub motion_q: VecDeque<anim::TimedMotion>,
    pub motion_shown: anim::MotionNode,
    pub have_motion_shown: bool,
    pub motions: i32,
    pub motion_early_sum: f64,
    pub local_clock: bool,
    pub newest_sample: Option<u32>,
    pub controls: anim::Controls,
    pub controls_at: u64,
    pub kind: u8,
    pub have_health: bool,
    pub health: i16,
    pub dead: bool,
    pub player_spawn: player_spawn::Stamp,
    pub next_spawn_try: u64,
}

impl Default for RemoteNodeState {
    fn default() -> Self {
        RemoteNodeState {
            name: String::new(),
            veh_net: 0,
            seat: 0,
            last_seat_try: 0,
            weapon: 0,
            aiming: false,
            aim_at: [0.0; 3],
            aim_at_when: 0,
            aim_prev: [0.0; 3],
            aim_prev_when: 0,
            have_motion: false,
            motion: anim::MotionNode::default(),
            motion_at: 0,
            motion_q: VecDeque::new(),
            motion_shown: anim::MotionNode::default(),
            have_motion_shown: false,
            motions: 0,
            motion_early_sum: 0.0,
            local_clock: false,
            newest_sample: None,
            controls: anim::Controls::default(),
            controls_at: 0,
            kind: wire::ENTITY_PLAYER,
            have_health: false,
            health: 0,
            dead: false,
            player_spawn: player_spawn::Stamp::default(),
            next_spawn_try: 0,
        }
    }
}

fn read_f32_le(b: &[u8]) -> f32 {
    f32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn motion_log_line(name: &str, m: &anim::MotionNode) -> String {
    let duck = if (m.bits & anim::MB_DUCK) != 0 {
        " ducking"
    } else {
        ""
    };
    let vert = if (m.bits & anim::MB_LADDER) != 0 {
        " on a ladder"
    } else if (m.bits & anim::MB_UNDER) != 0 {
        " under water"
    } else {
        ""
    };
    let entering = if (m.bits & anim::MB_ENTERING) != 0 {
        format!(" getting into vehicle {} seat {}", m.enter_net, m.enter_seat)
    } else {
        String::new()
    };
    format!(
        "{}: motion {}{}{}{}",
        name,
        anim::motion_name(m.motion),
        duck,
        vert,
        entering
    )
}

pub fn apply_node<H: Host>(
    host: &mut H,
    st: &mut RemoteNodeState,
    node: u8,
    d: &[u8],
) -> bool {
    if node == wire::NODE_VEHICLE && d.len() >= 3 {
        let net = u16::from_le_bytes([d[0], d[1]]);
        let seat = d[2] as i8;
        if net != st.veh_net || seat != st.seat {
            let where_ = if net != 0 {
                format!("in vehicle {}, seat {}", net, seat)
            } else {
                "on foot".to_string()
            };
            host.log(format!("{}: {}", st.name, where_));
        }
        st.veh_net = net;
        st.seat = seat;
        st.last_seat_try = 0;
        return true;
    }
    if node == wire::NODE_WEAPON && d.len() >= 8 {
        let weapon = u64::from_le_bytes([
            d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7],
        ]);
        let aiming = d.len() > 8 && (d[8] & 1) != 0;
        let continuing = st.aiming && aiming && st.weapon == weapon;
        if !continuing {
            st.aim_prev_when = 0;
        }
        if st.weapon != weapon {
            st.aim_at_when = 0;
        }
        st.weapon = weapon;
        st.aiming = aiming;
        if aiming && d.len() >= 21 {
            if continuing && st.aim_at_when != 0 {
                st.aim_prev = st.aim_at;
                st.aim_prev_when = st.aim_at_when;
            }
            st.aim_at = [
                read_f32_le(&d[9..13]),
                read_f32_le(&d[13..17]),
                read_f32_le(&d[17..21]),
            ];
            st.aim_at_when = host.now_ms();
        }
        return true;
    }
    if node == anim::NODE_MOTION {
        let mut m = anim::MotionNode::default();
        if anim::read_motion(d, &mut m) {
            let special =
                m.motion >= anim::M_JUMP || (st.have_motion && st.motion.motion >= anim::M_JUMP);
            if !st.have_motion
                || m.bits != st.motion.bits
                || m.enter_net != st.motion.enter_net
                || (special && m.motion != st.motion.motion)
            {
                host.log(motion_log_line(&st.name, &m));
            }
            let came = host.now_ms();
            st.motion = m;
            st.have_motion = true;
            st.motion_at = came;
            let t = anim::motion_time(
                &m,
                st.newest_sample.is_some(),
                st.newest_sample.unwrap_or(0),
                host.shared_now(came),
            );
            st.motion_q.push_back(anim::TimedMotion { t, came, m });
            while st.motion_q.len() > 16 {
                st.motion_shown = st.motion_q.front().unwrap().m;
                st.have_motion_shown = true;
                st.motion_q.pop_front();
            }
            st.motions += 1;
            if !st.local_clock {
                st.motion_early_sum +=
                    f64::from(wire::tdiff(t, host.render_time(came)));
            }
        }
        return true;
    }
    if node == anim::NODE_CONTROLS {
        let mut c = anim::Controls::default();
        if anim::read_controls(d, &mut c) {
            st.controls = c;
            st.controls_at = host.now_ms();
        }
        return true;
    }
    if node == wire::NODE_HEALTH && d.len() >= 3 {
        if st.kind == wire::ENTITY_PLAYER && st.have_health && st.dead && d[2] == 0 {
            st.player_spawn.revived();
            st.next_spawn_try = 0;
        }
        st.health = i16::from_le_bytes([d[0], d[1]]);
        st.dead = d[2] != 0;
        st.have_health = true;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        now: u64,
        shared: u32,
        render: u32,
        logs: Vec<String>,
    }

    impl Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.shared
        }
        fn render_time(&mut self, _now: u64) -> u32 {
            self.render
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn mock() -> Mock {
        Mock {
            now: 1000,
            shared: 5000,
            render: 4800,
            logs: Vec::new(),
        }
    }

    fn weapon_data(hash: u64, aiming_bit: u8, at: Option<[f32; 3]>) -> Vec<u8> {
        let mut d = hash.to_le_bytes().to_vec();
        d.push(aiming_bit);
        if let Some(a) = at {
            for v in a {
                d.extend_from_slice(&v.to_le_bytes());
            }
        }
        d
    }

    #[test]
    fn vehicle_node_sets_and_logs_only_changes() {
        let mut h = mock();
        let mut st = RemoteNodeState::default();
        st.name = "Bob".to_string();
        assert!(!apply_node(&mut h, &mut st, 99, &[1]));
        assert!(!apply_node(&mut h, &mut st, wire::NODE_VEHICLE, &[1, 2]));
        assert_eq!(st.veh_net, 0);
        assert_eq!(h.logs.len(), 0);

        assert!(apply_node(&mut h, &mut st, wire::NODE_VEHICLE, &[0x34, 0x12, 0xFF]));
        assert_eq!(st.veh_net, 0x1234);
        assert_eq!(st.seat, -1);
        assert_eq!(st.last_seat_try, 0);
        assert_eq!(h.logs, vec!["Bob: in vehicle 4660, seat -1"]);

        st.last_seat_try = 77;
        assert!(apply_node(&mut h, &mut st, wire::NODE_VEHICLE, &[0x34, 0x12, 0xFF]));
        assert_eq!(h.logs.len(), 1);
        assert_eq!(st.last_seat_try, 0);

        assert!(apply_node(&mut h, &mut st, wire::NODE_VEHICLE, &[0, 0, 0]));
        assert_eq!(h.logs[1], "Bob: on foot");
        assert_eq!(st.veh_net, 0);
        assert_eq!(st.seat, 0);
    }

    #[test]
    fn weapon_node_tracks_aim_continuation_and_previous_point() {
        let mut h = mock();
        let mut st = RemoteNodeState::default();
        assert!(!apply_node(&mut h, &mut st, wire::NODE_WEAPON, &[1; 7]));
        assert!(apply_node(
            &mut h,
            &mut st,
            wire::NODE_WEAPON,
            &weapon_data(0x1122334455667788, 1, Some([1.0, 2.0, 3.0]))
        ));
        assert_eq!(st.weapon, 0x1122334455667788);
        assert!(st.aiming);
        assert_eq!(st.aim_at, [1.0, 2.0, 3.0]);
        assert_eq!(st.aim_at_when, 1000);
        assert_eq!(st.aim_prev_when, 0);

        h.now = 1050;
        assert!(apply_node(
            &mut h,
            &mut st,
            wire::NODE_WEAPON,
            &weapon_data(0x1122334455667788, 1, Some([4.0, 5.0, 6.0]))
        ));
        assert_eq!(st.aim_prev, [1.0, 2.0, 3.0]);
        assert_eq!(st.aim_prev_when, 1000);
        assert_eq!(st.aim_at, [4.0, 5.0, 6.0]);
        assert_eq!(st.aim_at_when, 1050);

        h.now = 1060;
        assert!(apply_node(
            &mut h,
            &mut st,
            wire::NODE_WEAPON,
            &weapon_data(0x99, 1, Some([7.0, 8.0, 9.0]))
        ));
        assert_eq!(st.aim_prev_when, 0);
        assert_eq!(st.aim_at_when, 1060);
        assert_eq!(st.weapon, 0x99);
        assert_eq!(st.aim_at, [7.0, 8.0, 9.0]);

        h.now = 1070;
        assert!(apply_node(
            &mut h,
            &mut st,
            wire::NODE_WEAPON,
            &weapon_data(0x99, 0, Some([10.0, 11.0, 12.0]))
        ));
        assert!(!st.aiming);
        assert_eq!(st.aim_prev_when, 0);
        assert_eq!(st.aim_at, [7.0, 8.0, 9.0]);
        assert_eq!(st.aim_at_when, 1060);

        h.now = 1080;
        assert!(apply_node(
            &mut h,
            &mut st,
            wire::NODE_WEAPON,
            &weapon_data(0x99, 1, None)
        ));
        assert!(st.aiming);
        assert_eq!(st.aim_at_when, 1060);
        assert_eq!(st.aim_at, [7.0, 8.0, 9.0]);
        assert_eq!(st.weapon, 0x99);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn motion_node_parses_logs_queue_and_counts_early() {
        let mut h = mock();
        let mut st = RemoteNodeState::default();
        st.name = "Ann".to_string();
        assert!(apply_node(&mut h, &mut st, anim::NODE_MOTION, &[3]));
        assert!(!st.have_motion);
        assert_eq!(st.motions, 0);

        let mut m = anim::MotionNode {
            motion: 1,
            bits: anim::MB_DUCK | anim::MB_ENTERING,
            enter_net: 22,
            enter_seat: 3,
            t: 0,
            has_t: false,
        };
        let d = anim::motion_data(&m);
        assert!(apply_node(&mut h, &mut st, anim::NODE_MOTION, &d));
        assert!(st.have_motion);
        assert_eq!(st.motion.motion, 1);
        assert_eq!(st.motions, 1);
        assert_eq!(st.motion_at, 1000);
        let tm = st.motion_q.front().unwrap();
        assert_eq!(tm.t, 5000);
        assert_eq!(tm.came, 1000);
        assert_eq!(st.motion_early_sum, 200.0);
        assert_eq!(
            h.logs[0],
            "Ann: motion walk ducking getting into vehicle 22 seat 3"
        );

        assert!(apply_node(&mut h, &mut st, anim::NODE_MOTION, &d));
        assert_eq!(h.logs.len(), 1);
        assert_eq!(st.motions, 2);
        assert_eq!(st.motion_early_sum, 400.0);

        let mut m2 = m;
        m2.enter_seat = 4;
        assert!(apply_node(
            &mut h,
            &mut st,
            anim::NODE_MOTION,
            &anim::motion_data(&m2)
        ));
        assert_eq!(h.logs.len(), 1);
        assert_eq!(st.motions, 3);

        st.newest_sample = Some(4400);
        h.shared = 9999;
        let mut m3 = m;
        m3.motion = 7;
        m3.bits = anim::MB_LADDER;
        m3.enter_net = 0;
        assert!(apply_node(
            &mut h,
            &mut st,
            anim::NODE_MOTION,
            &anim::motion_data(&m3)
        ));
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.logs[1], "Ann: motion climb on a ladder");
        assert_eq!(st.motion_q.back().unwrap().t, 4400);
        assert_eq!(st.motion_early_sum, 200.0);

        st.local_clock = true;
        h.render = 100;
        st.newest_sample = None;
        let mut m4 = m3;
        m4.motion = 8;
        m4.bits = anim::MB_UNDER;
        assert!(apply_node(
            &mut h,
            &mut st,
            anim::NODE_MOTION,
            &anim::motion_data(&m4)
        ));
        assert_eq!(st.motion_q.back().unwrap().t, 9999);
        assert_eq!(st.motion_early_sum, 200.0);
        assert_eq!(h.logs[2], "Ann: motion ragdoll under water");
    }

    #[test]
    fn motion_jump_special_rules_and_queue_cap() {
        let mut h = mock();
        let mut st = RemoteNodeState::default();
        st.name = "J".to_string();
        let mut base = anim::MotionNode {
            motion: 1,
            bits: 0,
            enter_net: 0,
            enter_seat: 0,
            t: 123,
            has_t: true,
        };
        assert!(apply_node(&mut h, &mut st, anim::NODE_MOTION, &anim::motion_data(&base)));
        assert_eq!(st.motion_q.back().unwrap().t, 123);
        assert_eq!(st.motion_early_sum, -4677.0);
        assert_eq!(h.logs[0], "J: motion walk");

        base.motion = anim::M_JUMP;
        assert!(apply_node(&mut h, &mut st, anim::NODE_MOTION, &anim::motion_data(&base)));
        assert_eq!(h.logs.len(), 2);
        assert!(st.motion.motion >= anim::M_JUMP);

        base.motion = anim::M_JUMP + 1;
        assert!(apply_node(&mut h, &mut st, anim::NODE_MOTION, &anim::motion_data(&base)));
        assert_eq!(h.logs.len(), 3);

        let mut same = base;
        same.motion = 2;
        assert!(apply_node(&mut h, &mut st, anim::NODE_MOTION, &anim::motion_data(&same)));
        assert_eq!(h.logs.len(), 4);

        for i in 0..20 {
            let mut q = anim::MotionNode::default();
            q.motion = 2;
            q.bits = (i % 2) as u8;
            q.t = i;
            q.has_t = true;
            assert!(apply_node(&mut h, &mut st, anim::NODE_MOTION, &anim::motion_data(&q)));
        }
        assert_eq!(st.motion_q.len(), 16);
        assert!(st.have_motion_shown);
        assert_eq!(st.motion_q.front().unwrap().t, 4);
        assert_eq!(st.motion_q.back().unwrap().t, 19);
        assert_eq!(st.motion_shown.t, 3);
    }

    #[test]
    fn controls_and_health_nodes() {
        let mut h = mock();
        let mut st = RemoteNodeState::default();
        assert!(apply_node(&mut h, &mut st, anim::NODE_CONTROLS, &[0, 0, 0]));
        assert_eq!(st.controls_at, 0);
        st.controls_at = 1;
        assert!(apply_node(&mut h, &mut st, anim::NODE_CONTROLS, &[0xFF, 0x80, 0x00, 0xFF]));
        assert_eq!(st.controls_at, 1000);
        assert!((st.controls.steer + 1.0 / 127.0).abs() < 1e-6);
        assert!((st.controls.throttle - 0x80 as f32 / 255.0).abs() < 1e-6);
        assert_eq!(st.controls.brake, 0.0);
        assert_eq!(st.controls.handbrake, 1.0);

        assert!(!apply_node(&mut h, &mut st, wire::NODE_HEALTH, &[1, 2]));
        st.kind = wire::ENTITY_PLAYER;
        st.next_spawn_try = 55;
        assert!(apply_node(&mut h, &mut st, wire::NODE_HEALTH, &[0x64, 0x00, 0x01]));
        assert_eq!(st.health, 100);
        assert!(st.dead);
        assert!(st.have_health);
        assert_eq!(st.player_spawn.life, 0);
        assert_eq!(st.next_spawn_try, 55);

        assert!(apply_node(&mut h, &mut st, wire::NODE_HEALTH, &[0x10, 0x00, 0x01]));
        assert_eq!(st.health, 16);
        assert_eq!(st.player_spawn.life, 0);

        st.next_spawn_try = 55;
        assert!(apply_node(&mut h, &mut st, wire::NODE_HEALTH, &[0x0A, 0x00, 0x00]));
        assert_eq!(st.health, 10);
        assert!(!st.dead);
        assert_eq!(st.player_spawn.life, 1);
        assert_eq!(st.next_spawn_try, 0);

        st.kind = wire::ENTITY_VEHICLE;
        st.dead = true;
        assert!(apply_node(&mut h, &mut st, wire::NODE_HEALTH, &[0x0B, 0x00, 0x00]));
        assert_eq!(st.player_spawn.life, 1);
        assert_eq!(st.player_spawn.occurrence, 0);
        assert_eq!(st.player_spawn.appearance, 0);
        assert_eq!(st.health, 11);
    }
}
