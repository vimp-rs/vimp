use crate::gait;
use crate::wire::Pose;

pub const K_JUMP_MPS: f32 = 0.5;
pub const K_RETRY_MAX: i32 = 2;
pub const K_FOLLOW16_DEFAULT_MS: u64 = 150;
pub const K_FOLLOW16_2122_MS: u64 = 200;
pub const K_FOLLOW16_18_MS: u64 = 400;
pub const MOTION_WALK: u32 = 0xD827_C3DB;
pub const MOTION_IDLE: u32 = 0x9072_A713;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HoldRemote {
    pub name: String,
    pub ped: u64,
    pub jump_way: i32,
    pub jump_speed: f32,
    pub jump_anim: bool,
    pub jump_following: bool,
    pub jump_landed: bool,
    pub jump_landed_at: u64,
    pub jump_retries: i32,
    pub jump_force_at: u64,
    pub delayed_jump_at: u64,
    pub jump_delayed: bool,
    pub jump_anim_at: u64,
    pub jump_z: f32,
    pub jump_to_x: f32,
    pub jump_to_y: f32,
    pub jump_sender_z: f32,
    pub run_jump_low: f32,
    pub last_jump: u64,
    pub follow_standing: bool,
    pub vel_faulted: bool,
    pub jump_retries_total: i32,
}

pub trait Host {
    fn is_ped_jumping(&mut self, ped: u64) -> bool;
    fn is_ped_climbing(&mut self, ped: u64) -> bool;
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]);
    fn clear_ped_tasks(&mut self, ped: u64);
    fn force_ped_motion_state(&mut self, ped: u64, state: u32);
    fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()>;
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]);
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]);
    fn set_entity_heading(&mut self, ped: u64, heading: f32);
    fn ped_orders_ok(&mut self, ped: u64) -> bool;
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32);
    fn task_jump(&mut self, ped: u64, force: bool);
    fn log(&mut self, line: String);
}

pub fn jump_way_15<H: Host>(host: &mut H, id: u16, name: &str, ped: u64) {
    if !host.ped_orders_ok(ped) {
        host.log(format!(
            "jump: player {} ({}) cannot take orders now: no jump",
            id, name
        ));
        return;
    }
    host.set_ped_move_rate_override(ped, 1.0);
    host.task_jump(ped, false);
}

pub fn guarded_ped_velocity<H: Host>(
    host: &mut H,
    rm: &mut HoldRemote,
    ped: u64,
) -> Option<[f32; 3]> {
    if rm.vel_faulted {
        return None;
    }
    match host.speed_vec_native(ped) {
        Ok(v) => Some(v),
        Err(()) => {
            rm.vel_faulted = true;
            host.log("jump: GET_ENTITY_SPEED_VECTOR faulted on a ped".to_string());
            None
        }
    }
}

pub fn held_jump<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut HoldRemote,
    p: &Pose,
    cur: [f32; 3],
    _speed: f32,
    now: u64,
) {
    let since = now.wrapping_sub(rm.last_jump);
    let follow_delay = if rm.jump_way == 21 || rm.jump_way == 22 {
        K_FOLLOW16_2122_MS
    } else if rm.jump_way >= 18 {
        K_FOLLOW16_18_MS
    } else {
        K_FOLLOW16_DEFAULT_MS
    };
    let follow16 = (rm.jump_way == 16 || rm.jump_way >= 18)
        && !rm.jump_anim
        && since >= follow_delay
        && {
            let jumping = host.is_ped_jumping(rm.ped);
            jumping || host.is_ped_climbing(rm.ped)
        } == false;
    if follow16 && !rm.jump_following {
        rm.jump_following = true;
        host.blackbox(id, "jump-follow", p.pos);
    }
    let standing_air = rm.jump_way == 23 && rm.jump_speed < K_JUMP_MPS;
    if standing_air
        && !rm.jump_anim
        && !rm.jump_following
        && rm.jump_retries < K_RETRY_MAX
        && rm.jump_force_at == 0
        && rm.delayed_jump_at == 0
    {
        let retry_wait = gait::K_STANDING_JUMP_DELAY_MS as u64 * (rm.jump_retries as u64 + 1)
            + if rm.jump_delayed {
                gait::K_STANDING_JUMP_DELAY_MS as u64
            } else {
                0
            };
        if since >= retry_wait {
            rm.jump_retries += 1;
            rm.jump_retries_total += 1;
            host.clear_ped_tasks(rm.ped);
            host.force_ped_motion_state(rm.ped, MOTION_WALK);
            rm.delayed_jump_at = now + 1;
        }
    }
    if standing_air && !rm.jump_following && rm.jump_anim {
        if !rm.jump_landed && !host.is_ped_jumping(rm.ped) {
            rm.jump_landed = true;
            rm.jump_landed_at = now;
            host.clear_ped_tasks(rm.ped);
            host.force_ped_motion_state(rm.ped, MOTION_IDLE);
            rm.follow_standing = true;
        }
        let lifts = gait::standing_jump_lifts(now.wrapping_sub(rm.jump_anim_at));
        let mut own = [0.0f32; 3];
        let have_own = if !rm.jump_landed {
            if lifts {
                true
            } else {
                match guarded_ped_velocity(host, rm, rm.ped) {
                    Some(v) => {
                        own = v;
                        true
                    }
                    None => false,
                }
            }
        } else {
            false
        };
        if have_own {
            let gap = (p.pos[2] - rm.jump_sender_z) - (cur[2] - rm.jump_z);
            let vz = if lifts {
                gait::standing_jump_vz(gap, p.vel[2])
            } else {
                own[2]
            };
            let dx = rm.jump_to_x - cur[0];
            let dy = rm.jump_to_y - cur[1];
            let gain = gait::standing_jump_gain(dx.hypot(dy));
            host.set_entity_velocity(rm.ped, [dx * gain, dy * gain, vz]);
        }
    }
    if rm.jump_way == 23
        && rm.jump_speed >= K_JUMP_MPS
        && rm.jump_anim
        && !rm.jump_landed
        && !rm.jump_following
        && !host.is_ped_climbing(rm.ped)
    {
        let gap = (p.pos[2] - rm.run_jump_low) - (cur[2] - rm.jump_z);
        if let Some(own) = guarded_ped_velocity(host, rm, rm.ped) {
            host.set_entity_velocity(
                rm.ped,
                [own[0], own[1], gait::standing_jump_vz(gap, p.vel[2])],
            );
        }
    }
    if rm.jump_way == 5 || rm.jump_way == 8 || rm.jump_way == 9 || follow16 {
        host.set_entity_coords_no_offset(rm.ped, p.pos);
        host.set_entity_heading(rm.ped, p.heading);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        jumping: bool,
        climbing: bool,
        speed_vec: Option<[f32; 3]>,
        orders_ok: bool,
    }

    impl Host for Mock {
        fn is_ped_jumping(&mut self, ped: u64) -> bool {
            self.calls.push(format!("jumping {}", ped));
            self.jumping
        }
        fn is_ped_climbing(&mut self, ped: u64) -> bool {
            self.calls.push(format!("climbing {}", ped));
            self.climbing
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
            self.calls
                .push(format!("motion {} {:X}", ped, state));
        }
        fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
            self.calls.push(format!("speed_vec {}", ped));
            match self.speed_vec {
                Some(v) => Ok(v),
                None => Err(()),
            }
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
            self.calls.push(format!("heading {} {:.2}", ped, heading));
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

    fn pose() -> Pose {
        Pose {
            pos: [10.0, 20.0, 30.0],
            vel: [1.0, 2.0, 3.0],
            heading: 90.0,
            ..Default::default()
        }
    }

    fn remote() -> HoldRemote {
        HoldRemote {
            name: "ann".into(),
            ped: 77,
            jump_way: 16,
            jump_speed: 0.0,
            last_jump: 1000,
            ..Default::default()
        }
    }

    #[test]
    fn follow16_thresholds_latch_blackbox_and_short_circuit() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_anim = true;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 5000);
        assert!(h.calls.is_empty());

        let mut h = Mock::default();
        let mut rm = remote();
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1149);
        assert!(h.calls.is_empty());
        assert!(!rm.jump_following);

        h.jumping = true;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1150);
        assert_eq!(h.calls, vec!["jumping 77"]);
        assert!(!rm.jump_following);

        h.calls.clear();
        h.jumping = false;
        h.climbing = true;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1150);
        assert_eq!(h.calls, vec!["jumping 77", "climbing 77"]);
        assert!(!rm.jump_following);

        h.calls.clear();
        h.jumping = false;
        h.climbing = false;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1150);
        assert!(rm.jump_following);
        assert_eq!(
            h.calls,
            vec![
                "jumping 77",
                "climbing 77",
                "bb 9 jump-follow 10.00,20.00,30.00",
                "coords 77 10.00,20.00,30.00",
                "heading 77 90.00"
            ]
        );
        h.calls.clear();
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1160);
        assert_eq!(
            h.calls,
            vec![
                "jumping 77",
                "climbing 77",
                "coords 77 10.00,20.00,30.00",
                "heading 77 90.00"
            ]
        );

        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_way = 18;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1399);
        assert!(h.calls.is_empty());
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1400);
        assert!(rm.jump_following);
        assert_eq!(h.calls[0..2], ["jumping 77", "climbing 77"]);

        let mut rm = remote();
        rm.jump_way = 21;
        let mut h = Mock::default();
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1199);
        assert!(h.calls.is_empty());
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1200);
        assert!(rm.jump_following);
        assert_eq!(h.calls.len(), 5);
    }

    #[test]
    fn standing_retries_wait_and_respect_pending_flags() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_speed = 0.0;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1119);
        assert!(h.calls.is_empty());
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1120);
        assert_eq!(
            h.calls,
            vec!["clear 77", "motion 77 D827C3DB"]
        );
        assert_eq!(rm.jump_retries, 1);
        assert_eq!(rm.jump_retries_total, 1);
        assert_eq!(rm.delayed_jump_at, 1121);

        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_retries = 1;
        rm.jump_delayed = true;
        rm.delayed_jump_at = 5000;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1240);
        assert!(h.calls.is_empty());

        rm.delayed_jump_at = 0;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1359);
        assert!(h.calls.is_empty());
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 1360);
        assert_eq!(rm.jump_retries, 2);
        assert_eq!(rm.jump_retries_total, 1);
        assert_eq!(rm.delayed_jump_at, 1361);

        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_force_at = 999;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 9999);
        assert_eq!(rm.jump_retries, 0);
        assert_eq!(rm.delayed_jump_at, 0);
        assert!(h.calls.iter().any(|c| c.starts_with("bb 9 jump-follow")));
        assert!(!h
            .calls
            .iter()
            .any(|c| c.starts_with("clear") || c.starts_with("motion")));

        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_way = 23;
        rm.delayed_jump_at = 5000;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 9999);
        assert_eq!(rm.jump_retries, 0);
        assert_eq!(rm.delayed_jump_at, 5000);
        assert!(!h.calls.iter().any(|c| c.starts_with("clear")));

        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_retries = 2;
        held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 9999);
        assert_eq!(rm.jump_retries, 2);
        assert_eq!(rm.jump_retries_total, 0);
        assert!(!h.calls.iter().any(|c| c.starts_with("clear")));
    }

    #[test]
    fn standing_landing_latch_and_lift_velocity() {
        let mut h = Mock {
            jumping: true,
            ..Default::default()
        };
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_anim = true;
        rm.jump_anim_at = 500;
        rm.jump_z = 10.0;
        rm.jump_sender_z = 12.0;
        rm.jump_to_x = 4.0;
        rm.jump_to_y = 8.0;
        rm.last_jump = 1000;
        let p = pose();
        let cur = [1.0, 2.0, 10.5];
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 580);
        assert!(!rm.jump_landed);
        assert_eq!(
            h.calls,
            vec!["jumping 77", "vel 77 0.6708,1.3416,5.0000"]
        );

        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_anim = true;
        rm.jump_anim_at = 500;
        rm.jump_z = 10.0;
        rm.jump_sender_z = 12.0;
        rm.jump_to_x = 4.0;
        rm.jump_to_y = 8.0;
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 580);
        assert!(rm.jump_landed);
        assert_eq!(rm.jump_landed_at, 580);
        assert!(rm.follow_standing);
        assert_eq!(
            h.calls,
            vec!["jumping 77", "clear 77", "motion 77 9072A713"]
        );

        let mut h = Mock {
            jumping: true,
            speed_vec: Some([1.0, 2.0, 7.0]),
            ..Default::default()
        };
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_anim = true;
        rm.jump_anim_at = 250;
        rm.jump_z = 10.0;
        rm.jump_sender_z = 12.0;
        rm.jump_to_x = 4.0;
        rm.jump_to_y = 8.0;
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 300);
        assert!(!rm.jump_landed);
        assert_eq!(
            h.calls,
            vec![
                "jumping 77",
                "speed_vec 77",
                "vel 77 0.6708,1.3416,7.0000"
            ]
        );
    }

    #[test]
    fn standing_lower_branch_reads_guarded_velocity_and_latches_fault() {
        let mut h = Mock {
            jumping: true,
            speed_vec: Some([0.0, 0.0, 6.5]),
            ..Default::default()
        };
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_anim = true;
        rm.jump_anim_at = 1000;
        rm.jump_z = 10.0;
        rm.jump_sender_z = 12.0;
        rm.jump_to_x = 4.0;
        rm.jump_to_y = 8.0;
        let p = pose();
        let cur = [1.0, 2.0, 10.0];
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 1050);
        assert!(!rm.jump_landed);
        assert_eq!(
            h.calls,
            vec![
                "jumping 77",
                "speed_vec 77",
                "vel 77 0.6708,1.3416,6.5000"
            ]
        );

        let mut h = Mock {
            jumping: true,
            ..Default::default()
        };
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_anim = true;
        rm.jump_anim_at = 1000;
        rm.jump_z = 10.0;
        rm.jump_sender_z = 12.0;
        rm.jump_to_x = 4.0;
        rm.jump_to_y = 8.0;
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 1050);
        assert!(rm.vel_faulted);
        assert_eq!(
            h.logs,
            vec!["jump: GET_ENTITY_SPEED_VECTOR faulted on a ped"]
        );
        assert_eq!(
            h.calls,
            vec!["jumping 77", "speed_vec 77", "log"]
        );
        h.calls.clear();
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 1060);
        assert!(!h.calls.iter().any(|c| c == "speed_vec 77"));
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn moving_jump_uses_run_jump_low_gap_and_keeps_xy() {
        let mut h = Mock {
            speed_vec: Some([4.0, -2.0, 1.0]),
            ..Default::default()
        };
        let mut rm = remote();
        rm.jump_way = 23;
        rm.jump_speed = 2.0;
        rm.jump_anim = true;
        rm.jump_z = 10.0;
        rm.run_jump_low = 11.5;
        let p = pose();
        let cur = [1.0, 2.0, 11.0];
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 1500);
        let gap = (p.pos[2] - 11.5) - (cur[2] - 10.0);
        let expected = gait::standing_jump_vz(gap, p.vel[2]);
        assert_eq!(
            h.calls,
            vec![
                "climbing 77".to_string(),
                "speed_vec 77".to_string(),
                format!("vel 77 4.0000,-2.0000,{:.4}", expected)
            ]
        );

        let mut h = Mock {
            climbing: true,
            ..Default::default()
        };
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 1500);
        assert_eq!(h.calls, vec!["climbing 77"]);

        rm.jump_following = true;
        let mut h = Mock {
            speed_vec: Some([4.0, -2.0, 1.0]),
            ..Default::default()
        };
        held_jump(&mut h, 9, &mut rm, &p, cur, 0.0, 1500);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn placement_ways_and_order_and_jump_way_15() {
        for (way, follow16, placed) in [
            (5, false, true),
            (8, false, true),
            (9, false, true),
            (15, false, false),
            (21, true, true),
        ] {
            let mut h = Mock::default();
            let mut rm = remote();
            rm.jump_way = way;
            held_jump(&mut h, 9, &mut rm, &pose(), [0.0; 3], 0.0, 5000);
            if placed {
                assert_eq!(follow16, rm.jump_following);
                assert_eq!(
                    h.calls.last().unwrap(),
                    "heading 77 90.00"
                );
                assert!(h.calls[h.calls.len() - 2].starts_with("coords 77 10.00,20.00,30.00"));
            } else {
                assert!(!rm.jump_following);
            }
        }

        let mut h = Mock {
            orders_ok: false,
            ..Default::default()
        };
        jump_way_15(&mut h, 9, "ann", 77);
        assert_eq!(h.calls, vec!["orders 77", "log"]);
        assert_eq!(
            h.logs,
            vec!["jump: player 9 (ann) cannot take orders now: no jump"]
        );

        let mut h = Mock {
            orders_ok: true,
            ..Default::default()
        };
        jump_way_15(&mut h, 9, "ann", 77);
        assert_eq!(
            h.calls,
            vec!["orders 77", "move_rate 77 1.0", "task_jump 77 false"]
        );
    }
}
