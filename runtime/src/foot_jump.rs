use crate::foot_hold;
use crate::gait;
use crate::jump_mirror::{self, JumpTest};
use crate::wire::Pose;

pub const K_TRY: [i32; 6] = [6, 7, 8, 9, 5, 15];
pub const K_STANDING_ANGLE: f32 = 0.017453292;
pub const K_STANDING_AHEAD: f32 = 0.05;
pub const K_PLACED_DELAY_MS: u64 = 50;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JumpCfg {
    pub jump_mode: i32,
    pub jump_place: i32,
}

impl JumpCfg {
    pub fn defaults() -> Self {
        JumpCfg {
            jump_mode: 23,
            jump_place: 2,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct JumpRemote {
    pub name: String,
    pub ped: u64,
    pub jump_variant: i32,
    pub jump_anim: bool,
    pub jump_anim_at: u64,
    pub jump_seen: bool,
    pub jump_z: f32,
    pub jump_x: f32,
    pub jump_y: f32,
    pub jump_to_x: f32,
    pub jump_to_y: f32,
    pub jump_to_h: f32,
    pub jump_rise: f32,
    pub jump_travel: f32,
    pub jump_sender_z: f32,
    pub jump_speed: f32,
    pub jump_way: i32,
    pub jump_following: bool,
    pub jump_landed: bool,
    pub jump_landed_at: u64,
    pub jump_retries: i32,
    pub jump_force_at: u64,
    pub delayed_jump_at: u64,
    pub jump_delayed: bool,
    pub jump_game: bool,
    pub jump_still: bool,
    pub jump_placed_now: bool,
    pub run_jump_at: u64,
    pub run_jump_low: f32,
    pub last_jump: u64,
    pub follow_last_issued: u64,
    pub follow_last_task: u64,
    pub follow_standing: bool,
}

impl JumpRemote {
    pub fn new() -> Self {
        JumpRemote {
            jump_variant: -1,
            jump_way: -1,
            ..Default::default()
        }
    }
}

pub trait Host: foot_hold::Host {
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn task_jump_2(&mut self, ped: u64, to: [f32; 3]);
    fn task_jump_11(&mut self, ped: u64);
    fn jump_game_task(&mut self, ped: u64);
    fn task_climb(&mut self, ped: u64);
    fn clear_ped_tasks_immediately(&mut self, ped: u64);
    fn task_jump_4(&mut self, ped: u64);
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn state_flags(&mut self, ped: u64) -> u8;
    fn blackbox_value(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32);
}

struct Bridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> foot_hold::Host for Bridge<'_, H> {
    fn is_ped_jumping(&mut self, ped: u64) -> bool {
        foot_hold::Host::is_ped_jumping(self.h, ped)
    }
    fn is_ped_climbing(&mut self, ped: u64) -> bool {
        foot_hold::Host::is_ped_climbing(self.h, ped)
    }
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
        foot_hold::Host::blackbox(self.h, id, tag, pos)
    }
    fn clear_ped_tasks(&mut self, ped: u64) {
        foot_hold::Host::clear_ped_tasks(self.h, ped)
    }
    fn force_ped_motion_state(&mut self, ped: u64, state: u32) {
        foot_hold::Host::force_ped_motion_state(self.h, ped, state)
    }
    fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
        foot_hold::Host::speed_vec_native(self.h, ped)
    }
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
        foot_hold::Host::set_entity_velocity(self.h, ped, vel)
    }
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
        foot_hold::Host::set_entity_coords_no_offset(self.h, ped, pos)
    }
    fn set_entity_heading(&mut self, ped: u64, heading: f32) {
        foot_hold::Host::set_entity_heading(self.h, ped, heading)
    }
    fn ped_orders_ok(&mut self, ped: u64) -> bool {
        foot_hold::Host::ped_orders_ok(self.h, ped)
    }
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32) {
        foot_hold::Host::set_ped_move_rate_override(self.h, ped, rate)
    }
    fn task_jump(&mut self, ped: u64, force: bool) {
        foot_hold::Host::task_jump(self.h, ped, force)
    }
    fn log(&mut self, line: String) {
        foot_hold::Host::log(self.h, line)
    }
}

impl<H: Host> jump_mirror::Host for Bridge<'_, H> {
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
        foot_hold::Host::set_entity_velocity(self.h, ped, vel)
    }
    fn clear_ped_tasks(&mut self, ped: u64) {
        foot_hold::Host::clear_ped_tasks(self.h, ped)
    }
    fn task_climb(&mut self, ped: u64) {
        Host::task_climb(self.h, ped)
    }
    fn task_jump_2(&mut self, ped: u64, to: [f32; 3]) {
        Host::task_jump_2(self.h, ped, to)
    }
    fn clear_ped_tasks_immediately(&mut self, ped: u64) {
        Host::clear_ped_tasks_immediately(self.h, ped)
    }
    fn task_jump_4(&mut self, ped: u64) {
        Host::task_jump_4(self.h, ped)
    }
    fn task_jump(&mut self, ped: u64, force: bool) {
        foot_hold::Host::task_jump(self.h, ped, force)
    }
    fn entity_heading(&mut self, entity: u64) -> f32 {
        Host::entity_heading(self.h, entity)
    }
    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        Host::entity_coords(self.h, entity)
    }
    fn state_flags(&mut self, ped: u64) -> u8 {
        Host::state_flags(self.h, ped)
    }
    fn log(&mut self, line: String) {
        foot_hold::Host::log(self.h, line)
    }
}

fn jump_do<H: Host>(host: &mut H, ped: u64, way: i32, p: &Pose) {
    let mut bridge = Bridge { h: host };
    jump_mirror::do_jump(&mut bridge, ped, way, p);
}

pub fn jump_start<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut JumpRemote,
    cfg: &JumpCfg,
    test: &mut JumpTest,
    p: &Pose,
    cur: [f32; 3],
    speed: f32,
    now: u64,
) {
    let way_raw = if cfg.jump_mode >= 0 {
        cfg.jump_mode
    } else {
        let idx = (test.turn % 6) as usize;
        test.turn = test.turn.wrapping_add(1);
        K_TRY[idx]
    };
    let variant = way_raw;
    let way = if way_raw == 24 || way_raw == 25 {
        23
    } else {
        way_raw
    };
    rm.jump_game = variant == 24 && speed < 0.5;
    rm.jump_still = variant == 25 && speed < 0.5;
    host.blackbox_value(id, "jump", p.pos, way as f32);
    if (15..=23).contains(&way) {
        if way == 17 && speed < 0.5 {
            host.clear_ped_tasks(rm.ped);
            rm.follow_last_issued = 0;
        }
        if way >= 21 && speed < 0.5 {
            let off = (p.pos[0] - cur[0]).hypot(p.pos[1] - cur[1]);
            rm.jump_placed_now = way == 23 && off > 0.1;
            if way != 23 || off > 0.1 {
                let z = if way == 23 { cur[2] } else { p.pos[2] };
                host.set_entity_coords_no_offset(rm.ped, [p.pos[0], p.pos[1], z]);
            }
            host.set_entity_heading(rm.ped, p.heading);
            rm.follow_last_issued = 0;
        }
        if way == 23 && speed < 0.5 {
            if variant == 23 {
                rm.jump_force_at = now + gait::K_STANDING_JUMP_DELAY_MS as u64;
            } else if rm.jump_placed_now {
                rm.jump_force_at = now + K_PLACED_DELAY_MS;
            } else if rm.jump_game {
                host.jump_game_task(rm.ped);
            } else {
                host.force_ped_motion_state(rm.ped, foot_hold::MOTION_WALK);
                rm.delayed_jump_at = now + 1;
            }
        } else {
            foot_hold::jump_way_15(host, id, &rm.name, rm.ped);
        }
    } else if way >= 13 {
        rm.delayed_jump_at = now;
    } else if way >= 10 {
        host.clear_ped_tasks(rm.ped);
        rm.delayed_jump_at = now + 60;
        rm.follow_last_issued = 0;
    } else {
        jump_do(host, rm.ped, way, p);
    }
    if way == 5 && cfg.jump_place == 2 {
        host.clear_ped_tasks(rm.ped);
        rm.follow_last_issued = 0;
    }
    rm.jump_variant = variant;
    rm.jump_delayed = variant == 23 && speed < 0.5;
    rm.jump_way = way;
    rm.jump_z = cur[2];
    rm.jump_x = cur[0];
    rm.jump_y = cur[1];
    rm.jump_to_x = p.pos[0];
    rm.jump_to_y = p.pos[1];
    rm.jump_to_h = p.heading;
    rm.jump_travel = 0.0;
    rm.jump_rise = 0.0;
    rm.jump_sender_z = p.pos[2];
    rm.jump_anim_at = 0;
    rm.jump_following = false;
    rm.jump_landed = false;
    rm.jump_retries = 0;
    rm.jump_speed = speed;
    rm.jump_seen = false;
    rm.jump_anim = false;
    rm.last_jump = now;
    rm.follow_last_task = now;
    rm.follow_standing = false;
}

pub fn jump_fire<H: Host>(host: &mut H, id: u16, rm: &mut JumpRemote, p: &Pose, now: u64) {
    if rm.jump_force_at != 0 && now >= rm.jump_force_at {
        rm.jump_force_at = 0;
        if rm.jump_game {
            host.jump_game_task(rm.ped);
        } else {
            host.force_ped_motion_state(rm.ped, foot_hold::MOTION_WALK);
            rm.delayed_jump_at = now + 1;
        }
    } else if rm.delayed_jump_at != 0 && now >= rm.delayed_jump_at {
        rm.delayed_jump_at = 0;
        host.blackbox_value(id, "jump-order", p.pos, rm.jump_way as f32);
        if rm.jump_way == 23 && rm.jump_speed < 0.5 && host.ped_orders_ok(rm.ped) {
            let h = rm.jump_to_h * K_STANDING_ANGLE;
            let to = [
                rm.jump_to_x - h.sin() * K_STANDING_AHEAD,
                rm.jump_to_y + h.cos() * K_STANDING_AHEAD,
                rm.jump_z,
            ];
            host.set_ped_move_rate_override(rm.ped, 1.0);
            host.task_jump_2(rm.ped, to);
            if rm.jump_still {
                host.set_ped_desired_move_blend_ratio(rm.ped, 0.0);
            }
        } else if rm.jump_way == 23 {
            foot_hold::jump_way_15(host, id, &rm.name, rm.ped);
            if rm.jump_still {
                host.set_ped_desired_move_blend_ratio(rm.ped, 0.0);
            }
        } else if rm.jump_way == 10 || rm.jump_way == 14 {
            host.task_jump(rm.ped, true);
        } else if rm.jump_way == 11 {
            host.task_jump_11(rm.ped);
        } else {
            let to = [
                p.pos[0] + p.vel[0],
                p.pos[1] + p.vel[1],
                p.pos[2],
            ];
            host.task_jump_2(rm.ped, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        orders_ok: bool,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                orders_ok: true,
            }
        }
    }

    impl foot_hold::Host for Mock {
        fn is_ped_jumping(&mut self, ped: u64) -> bool {
            self.calls.push(format!("jumping {}", ped));
            false
        }
        fn is_ped_climbing(&mut self, ped: u64) -> bool {
            self.calls.push(format!("climbing {}", ped));
            false
        }
        fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
            self.calls.push(format!(
                "bb {} {} {:.2},{:.2},{:.2}",
                id, tag, pos[0], pos[1], pos[2]
            ));
        }
        fn clear_ped_tasks(&mut self, ped: u64) {
            self.calls.push(format!("clear {}", ped));
        }
        fn force_ped_motion_state(&mut self, ped: u64, state: u32) {
            self.calls.push(format!("motion {} {:X}", ped, state));
        }
        fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
            self.calls.push(format!("speed_vec {}", ped));
            Ok([0.0; 3])
        }
        fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
            self.calls.push(format!(
                "vel {} {:.4},{:.4},{:.4}",
                ped, vel[0], vel[1], vel[2]
            ));
        }
        fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
            self.calls.push(format!(
                "coords {} {:.2},{:.2},{:.2}",
                ped, pos[0], pos[1], pos[2]
            ));
        }
        fn set_entity_heading(&mut self, ped: u64, heading: f32) {
            self.calls
                .push(format!("heading {} {:.2}", ped, heading));
        }
        fn ped_orders_ok(&mut self, ped: u64) -> bool {
            self.calls.push(format!("orders {}", ped));
            self.orders_ok
        }
        fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32) {
            self.calls.push(format!("move_rate {} {:.1}", ped, rate));
        }
        fn task_jump(&mut self, ped: u64, force: bool) {
            self.calls.push(format!("task_jump {} {}", ped, force));
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    impl Host for Mock {
        fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
            self.calls
                .push(format!("desired_blend {} {:.1}", ped, ratio));
        }
        fn task_jump_2(&mut self, ped: u64, to: [f32; 3]) {
            self.calls.push(format!(
                "task_jump_2 {} {:.4},{:.4},{:.4}",
                ped, to[0], to[1], to[2]
            ));
        }
        fn task_jump_11(&mut self, ped: u64) {
            self.calls.push(format!("task_jump_11 {}", ped));
        }
        fn jump_game_task(&mut self, ped: u64) {
            self.calls.push(format!("jump_game {}", ped));
        }
        fn task_climb(&mut self, ped: u64) {
            self.calls.push(format!("task_climb {}", ped));
        }
        fn clear_ped_tasks_immediately(&mut self, ped: u64) {
            self.calls.push(format!("clear_now {}", ped));
        }
        fn task_jump_4(&mut self, ped: u64) {
            self.calls.push(format!("task_jump_4 {}", ped));
        }
        fn entity_heading(&mut self, entity: u64) -> f32 {
            self.calls.push(format!("get_heading {}", entity));
            0.0
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.calls.push(format!("entity_coords {}", entity));
            [0.0; 3]
        }
        fn state_flags(&mut self, ped: u64) -> u8 {
            self.calls.push(format!("flags {}", ped));
            0
        }
        fn blackbox_value(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
            self.calls.push(format!(
                "bbv {} {} {:.2},{:.2},{:.2} {:.1}",
                id, tag, pos[0], pos[1], pos[2], value
            ));
        }
    }

    fn remote() -> JumpRemote {
        let mut rm = JumpRemote::new();
        rm.name = "ann".into();
        rm.ped = 77;
        rm
    }

    fn pose() -> Pose {
        Pose {
            pos: [10.0, 20.0, 30.0],
            heading: 90.0,
            vel: [1.0, 2.0, 0.0],
            ..Default::default()
        }
    }

    #[test]
    fn standing_way_25_forces_walk_and_fires_jump_2_at_takeoff_point() {
        let mut h = Mock::default();
        let mut rm = remote();
        let mut test = JumpTest::default();
        let cfg = JumpCfg {
            jump_mode: 25,
            jump_place: 2,
        };
        let p = pose();
        let cur = [10.0, 20.0, 31.0];
        jump_start(&mut h, 9, &mut rm, &cfg, &mut test, &p, cur, 0.0, 1000);
        assert_eq!(
            h.calls,
            vec![
                "bbv 9 jump 10.00,20.00,30.00 23.0",
                "heading 77 90.00",
                "motion 77 D827C3DB"
            ]
        );
        assert_eq!(rm.jump_variant, 25);
        assert_eq!(rm.jump_way, 23);
        assert!(rm.jump_still);
        assert!(!rm.jump_game);
        assert!(!rm.jump_delayed);
        assert!(!rm.jump_placed_now);
        assert_eq!(rm.delayed_jump_at, 1001);
        assert_eq!(rm.jump_force_at, 0);
        assert_eq!(rm.last_jump, 1000);
        assert_eq!(rm.follow_last_task, 1000);
        assert_eq!(rm.follow_last_issued, 0);
        assert!(!rm.follow_standing);
        assert!(!rm.jump_anim);
        assert!(!rm.jump_seen);
        assert_eq!(rm.jump_z, 31.0);
        assert_eq!(rm.jump_x, 10.0);
        assert_eq!(rm.jump_to_h, 90.0);
        assert_eq!(rm.jump_sender_z, 30.0);
        assert_eq!(rm.jump_speed, 0.0);

        h.calls.clear();
        jump_fire(&mut h, 9, &mut rm, &p, 1001);
        assert_eq!(rm.delayed_jump_at, 0);
        assert_eq!(
            h.calls,
            vec![
                "bbv 9 jump-order 10.00,20.00,30.00 23.0",
                "orders 77",
                "move_rate 77 1.0",
                "task_jump_2 77 9.9500,20.0000,31.0000",
                "desired_blend 77 0.0"
            ]
        );
    }

    #[test]
    fn mode_test_cycles_k_try_and_moving_way23_uses_way_15() {
        let mut h = Mock::default();
        let mut rm = remote();
        let mut test = JumpTest::default();
        test.turn = 5;
        let cfg = JumpCfg {
            jump_mode: -1,
            jump_place: 0,
        };
        let p = pose();
        jump_start(&mut h, 9, &mut rm, &cfg, &mut test, &p, [0.0; 3], 0.0, 2000);
        assert_eq!(test.turn, 6);
        assert_eq!(rm.jump_variant, 15);
        assert_eq!(rm.jump_way, 15);
        assert_eq!(
            h.calls,
            vec![
                "bbv 9 jump 10.00,20.00,30.00 15.0",
                "orders 77",
                "move_rate 77 1.0",
                "task_jump 77 false"
            ]
        );

        h.calls.clear();
        let mut rm2 = remote();
        let cfg23 = JumpCfg {
            jump_mode: 23,
            jump_place: 0,
        };
        jump_start(&mut h, 9, &mut rm2, &cfg23, &mut test, &p, [10.0, 20.0, 31.0], 2.0, 3000);
        assert_eq!(rm2.jump_way, 23);
        assert!(!rm2.jump_delayed);
        assert_eq!(
            h.calls,
            vec![
                "bbv 9 jump 10.00,20.00,30.00 23.0",
                "orders 77",
                "move_rate 77 1.0",
                "task_jump 77 false"
            ]
        );
        assert_eq!(rm2.jump_force_at, 0);
        assert_eq!(rm2.delayed_jump_at, 0);
    }

    #[test]
    fn standing_way_24_calls_game_jump_or_places_then_forces_by_variant() {
        let mut h = Mock::default();
        let mut rm = remote();
        let mut test = JumpTest::default();
        let cfg = JumpCfg {
            jump_mode: 24,
            jump_place: 2,
        };
        let p = pose();
        jump_start(&mut h, 9, &mut rm, &cfg, &mut test, &p, [10.0, 20.0, 31.0], 0.0, 4000);
        assert_eq!(rm.jump_variant, 24);
        assert_eq!(rm.jump_way, 23);
        assert!(rm.jump_game);
        assert!(!rm.jump_still);
        assert_eq!(rm.jump_force_at, 0);
        assert_eq!(
            h.calls,
            vec![
                "bbv 9 jump 10.00,20.00,30.00 23.0",
                "heading 77 90.00",
                "jump_game 77"
            ]
        );

        h.calls.clear();
        let mut rm2 = remote();
        jump_start(&mut h, 9, &mut rm2, &cfg, &mut test, &p, [10.5, 20.0, 31.0], 0.0, 5000);
        assert!(rm2.jump_placed_now);
        assert!(rm2.jump_game);
        assert_eq!(rm2.jump_force_at, 5050);
        assert_eq!(
            h.calls,
            vec![
                "bbv 9 jump 10.00,20.00,30.00 23.0",
                "coords 77 10.00,20.00,31.00",
                "heading 77 90.00"
            ]
        );
        h.calls.clear();
        jump_fire(&mut h, 9, &mut rm2, &p, 5049);
        assert!(h.calls.is_empty());
        jump_fire(&mut h, 9, &mut rm2, &p, 5050);
        assert_eq!(rm2.jump_force_at, 0);
        assert_eq!(rm2.delayed_jump_at, 0);
        assert_eq!(h.calls, vec!["jump_game 77"]);
    }

    #[test]
    fn force_with_jump_game_calls_game_task_and_way23_variant_waits_to_force() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_force_at = 500;
        rm.jump_game = true;
        let p = pose();
        jump_fire(&mut h, 9, &mut rm, &p, 500);
        assert_eq!(rm.jump_force_at, 0);
        assert_eq!(rm.delayed_jump_at, 0);
        assert_eq!(h.calls, vec!["jump_game 77"]);

        h.calls.clear();
        let mut rm2 = remote();
        let mut test = JumpTest::default();
        let cfg = JumpCfg {
            jump_mode: 23,
            jump_place: 0,
        };
        let p = pose();
        jump_start(&mut h, 9, &mut rm2, &cfg, &mut test, &p, [10.5, 20.0, 31.0], 0.0, 6000);
        assert!(!rm2.jump_game);
        assert!(!rm2.jump_still);
        assert_eq!(rm2.jump_variant, 23);
        assert!(rm2.jump_delayed);
        assert!(rm2.jump_placed_now);
        assert_eq!(rm2.jump_force_at, 6120);
        h.calls.clear();
        jump_fire(&mut h, 9, &mut rm2, &p, 6120);
        assert_eq!(rm2.delayed_jump_at, 6121);
        assert_eq!(h.calls, vec!["motion 77 D827C3DB"]);
    }

    #[test]
    fn delayed_way_orders_cover_10_14_11_default_and_orders_gate_log() {
        let p = pose();
        for (way, expected) in [
            (10, "task_jump 77 true"),
            (14, "task_jump 77 true"),
            (11, "task_jump_11 77"),
            (7, "task_jump_2 77 11.0000,22.0000,30.0000"),
        ] {
            let mut h = Mock::default();
            let mut rm = remote();
            rm.jump_way = way;
            rm.delayed_jump_at = 100;
            jump_fire(&mut h, 9, &mut rm, &p, 100);
            assert_eq!(rm.delayed_jump_at, 0);
            assert_eq!(
                h.calls,
                vec![
                    format!("bbv 9 jump-order 10.00,20.00,30.00 {:.1}", way as f32),
                    expected.to_string()
                ]
            );
        }

        let mut h = Mock {
            orders_ok: false,
            ..Default::default()
        };
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_speed = 0.0;
        rm.jump_still = true;
        rm.delayed_jump_at = 100;
        jump_fire(&mut h, 9, &mut rm, &p, 100);
        assert_eq!(
            h.calls,
            vec![
                "bbv 9 jump-order 10.00,20.00,30.00 23.0",
                "orders 77",
                "orders 77",
                "log",
                "desired_blend 77 0.0"
            ]
        );
        assert_eq!(
            h.logs,
            vec!["jump: player 9 (ann) cannot take orders now: no jump"]
        );
    }

    #[test]
    fn jump_way_5_clear_rule_and_do_jump_way_6_route() {
        let mut h = Mock::default();
        let mut rm = remote();
        let mut test = JumpTest::default();
        let cfg = JumpCfg {
            jump_mode: 5,
            jump_place: 2,
        };
        let p = pose();
        jump_start(&mut h, 9, &mut rm, &cfg, &mut test, &p, [0.0; 3], 1.0, 3000);
        assert_eq!(rm.jump_way, 5);
        assert_eq!(rm.follow_last_issued, 0);
        assert_eq!(
            h.calls,
            vec!["bbv 9 jump 10.00,20.00,30.00 5.0", "clear 77"]
        );
        assert_eq!(rm.jump_variant, 5);

        h.calls.clear();
        let mut rm2 = remote();
        let cfg6 = JumpCfg {
            jump_mode: 6,
            jump_place: 0,
        };
        jump_start(&mut h, 9, &mut rm2, &cfg6, &mut test, &p, [0.0; 3], 1.0, 3000);
        assert_eq!(
            h.calls,
            vec![
                "bbv 9 jump 10.00,20.00,30.00 6.0",
                "clear 77",
                "task_climb 77"
            ]
        );
        assert_eq!(rm2.jump_way, 6);
        assert_eq!(rm2.jump_variant, 6);
    }
}
