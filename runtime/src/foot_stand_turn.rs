use crate::follow;
use crate::gait;
use crate::interp;
use crate::wire::Pose;

pub const K_CONV_MAX_DT: f32 = 0.1;
pub const K_CONV_SPEED_MAX: f32 = 0.3;
pub const K_CONV_JUMP_GAP: u64 = 1500;
pub const K_TURN_RAD: f32 = 0.017_453_292_52;
pub const K_TURN_FULL_TURN: f32 = 6.283_185_3;
pub const K_TURN_DEG: f32 = 57.295_78;
pub const K_TURN_LOG_DEG: f32 = 0.35;
pub const K_TURN_LOG_GAP_MS: u64 = 2000;
pub const K_TURN_LOG_MAX: i32 = 20;
pub const K_TURN_STOP_RAD: f32 = 0.01;
pub const K_TURN_DEFAULT_RAD: f32 = 0.1;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StandTurnCfg {
    pub jump_mode: i32,
    pub stand_turn: bool,
    pub stand_heading_deg: f32,
    pub stand_turn_dps: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StandTurnRemote {
    pub name: String,
    pub ped: u64,
    pub follow_standing: bool,
    pub last_jump: u64,
    pub jump_anim: bool,
    pub ps_at: u64,
    pub stand_conv_at: u64,
    pub stand_turn_at: u64,
    pub stand_turning: bool,
    pub turn_log_at: u64,
    pub turn_logs: i32,
}

pub trait Host {
    fn entity_speed(&mut self, ped: u64) -> f32;
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]);
    fn entity_heading(&mut self, ped: u64) -> f32;
    fn set_entity_heading(&mut self, ped: u64, heading: f32);
    fn log(&mut self, line: String);
}

pub fn stand_conv_turn<H: Host>(
    host: &mut H,
    cfg: &StandTurnCfg,
    id: u16,
    rm: &mut StandTurnRemote,
    p: &Pose,
    cur: [f32; 3],
    sp_now: f32,
    newest_mps: Option<f32>,
    now: u64,
    aim_holds: bool,
    stopping: bool,
    jump_turn_pause: bool,
) {
    let hold_way = if cfg.jump_mode >= 19 && cfg.jump_mode <= 22 {
        cfg.jump_mode
    } else {
        0
    };
    let no_hold = hold_way == 0;
    let newest = newest_mps.unwrap_or(sp_now);
    if no_hold
        && gait::eases_in_place(sp_now, newest)
        && rm.follow_standing
        && !aim_holds
        && !stopping
        && rm.ps_at == 0
        && now.wrapping_sub(rm.last_jump) > K_CONV_JUMP_GAP
        && !rm.jump_anim
        && host.entity_speed(rm.ped) < K_CONV_SPEED_MAX
    {
        let dt = ((now.wrapping_sub(rm.stand_conv_at) as f32) / 1000.0).min(K_CONV_MAX_DT);
        if rm.stand_conv_at != 0 {
            if let Some(to) = follow::stand_converge(cur, p.pos, dt) {
                host.set_entity_coords_no_offset(rm.ped, [to[0], to[1], cur[2]]);
            }
        }
        rm.stand_conv_at = now;
    } else {
        rm.stand_conv_at = 0;
    }
    if cfg.stand_turn
        && rm.follow_standing
        && !aim_holds
        && !stopping
        && !jump_turn_pause
    {
        let h = host.entity_heading(rm.ped);
        let diff = interp::remainder(p.heading - h, K_TURN_FULL_TURN);
        let dt = ((now.wrapping_sub(rm.stand_turn_at) as f32) / 1000.0).min(K_CONV_MAX_DT);
        let most = cfg.stand_turn_dps * K_TURN_RAD * dt;
        if diff.abs()
            > if cfg.stand_heading_deg > 0.0 {
                cfg.stand_heading_deg * K_TURN_RAD
            } else {
                K_TURN_DEFAULT_RAD
            }
        {
            rm.stand_turning = true;
        }
        if diff.abs() < K_TURN_STOP_RAD {
            rm.stand_turning = false;
        }
        if rm.stand_turning {
            let mut wrote = false;
            if diff.abs() > K_TURN_LOG_DEG
                && now.wrapping_sub(rm.turn_log_at) > K_TURN_LOG_GAP_MS
            {
                let before = rm.turn_logs;
                rm.turn_logs += 1;
                if before < K_TURN_LOG_MAX {
                    rm.turn_log_at = now;
                    wrote = true;
                }
            }
            if wrote {
                host.log(format!(
                    "stand: player {} ({}) turns {:.0} deg on the spot",
                    id,
                    rm.name,
                    diff.abs() * K_TURN_DEG
                ));
            }
            host.set_entity_heading(rm.ped, h + diff.clamp(-most, most));
        }
        rm.stand_turn_at = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        speed: f32,
        heading: f32,
    }

    impl Host for Mock {
        fn entity_speed(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("speed {}", ped));
            self.speed
        }
        fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
            self.calls.push(format!(
                "coords {} {:.4},{:.4},{:.4}",
                ped, pos[0], pos[1], pos[2]
            ));
        }
        fn entity_heading(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("get_heading {}", ped));
            self.heading
        }
        fn set_entity_heading(&mut self, ped: u64, heading: f32) {
            self.calls
                .push(format!("heading {} {:.4}", ped, heading));
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn cfg() -> StandTurnCfg {
        StandTurnCfg {
            jump_mode: 0,
            stand_turn: true,
            stand_heading_deg: 6.0,
            stand_turn_dps: 540.0,
        }
    }

    fn conv_cfg() -> StandTurnCfg {
        StandTurnCfg {
            stand_turn: false,
            ..cfg()
        }
    }

    fn remote() -> StandTurnRemote {
        StandTurnRemote {
            name: "ann".into(),
            ped: 77,
            follow_standing: true,
            last_jump: 1000,
            stand_turn_at: 9000,
            ..Default::default()
        }
    }

    fn turn_remote() -> StandTurnRemote {
        StandTurnRemote {
            last_jump: 10000,
            ..remote()
        }
    }

    fn pose_at(x: f32, y: f32, z: f32, heading: f32) -> Pose {
        Pose {
            pos: [x, y, z],
            heading,
            ..Default::default()
        }
    }

    fn conv_args() -> ([f32; 3], f32, Option<f32>) {
        ([0.0, 0.0, 0.0], 0.0, Some(0.0))
    }

    #[test]
    fn convergence_gates_skip_and_reset_timer() {
        let p = pose_at(1.0, 0.0, 9.0, 0.0);
        let (cur, sp, newest) = conv_args();
        let cases: [(&str, StandTurnCfg, StandTurnRemote, bool, bool); 6] = [
            (
                "hold",
                StandTurnCfg {
                    jump_mode: 19,
                    ..conv_cfg()
                },
                remote(),
                false,
                false,
            ),
            ("aim", conv_cfg(), remote(), true, false),
            ("stopping", conv_cfg(), remote(), false, true),
            (
                "anim",
                conv_cfg(),
                StandTurnRemote {
                    jump_anim: true,
                    stand_conv_at: 5,
                    ..remote()
                },
                false,
                false,
            ),
            (
                "ps",
                conv_cfg(),
                StandTurnRemote {
                    ps_at: 5,
                    stand_conv_at: 5,
                    ..remote()
                },
                false,
                false,
            ),
            (
                "recent_jump",
                conv_cfg(),
                StandTurnRemote {
                    last_jump: 8500,
                    stand_conv_at: 5,
                    ..remote()
                },
                false,
                false,
            ),
        ];
        for (name, c, mut rm, aim, stopping) in cases {
            let mut h = Mock::default();
            stand_conv_turn(
                &mut h, &c, 9, &mut rm, &p, cur, sp, newest, 10000, aim, stopping, false,
            );
            assert!(h.calls.is_empty(), "{}", name);
            assert_eq!(rm.stand_conv_at, 0, "{}", name);
        }

        let mut h = Mock::default();
        let mut rm = StandTurnRemote {
            stand_conv_at: 5,
            ..remote()
        };
        stand_conv_turn(
            &mut h,
            &conv_cfg(),
            9,
            &mut rm,
            &p,
            cur,
            0.06,
            Some(0.0),
            10000,
            false,
            false,
            false,
        );
        assert_eq!(rm.stand_conv_at, 0);
        assert!(!h.calls.iter().any(|c| c.starts_with("speed")));

        let mut h = Mock {
            speed: 0.3,
            ..Default::default()
        };
        let mut rm = StandTurnRemote {
            stand_conv_at: 5,
            ..remote()
        };
        stand_conv_turn(
            &mut h, &conv_cfg(), 9, &mut rm, &p, cur, sp, newest, 10000, false, false, false,
        );
        assert_eq!(h.calls, vec!["speed 77"]);
        assert_eq!(rm.stand_conv_at, 0);

        let mut h = Mock {
            speed: 0.29,
            ..Default::default()
        };
        let mut rm = StandTurnRemote {
            stand_conv_at: 5,
            ..remote()
        };
        stand_conv_turn(
            &mut h, &conv_cfg(), 9, &mut rm, &p, cur, sp, newest, 10000, false, false, false,
        );
        assert_eq!(h.calls[0], "speed 77");
        assert_eq!(rm.stand_conv_at, 10000);
    }

    #[test]
    fn convergence_first_frame_sets_timer_then_moves_with_dt_cap() {
        let p = pose_at(1.0, 0.0, 9.0, 0.0);
        let cur = [0.0, 0.0, 5.0];
        let mut h = Mock::default();
        let mut rm = remote();
        stand_conv_turn(
            &mut h,
            &conv_cfg(),
            9,
            &mut rm,
            &p,
            cur,
            0.0,
            Some(0.0),
            10000,
            false,
            false,
            true,
        );
        assert_eq!(h.calls, vec!["speed 77"]);
        assert_eq!(rm.stand_conv_at, 10000);

        h.calls.clear();
        stand_conv_turn(
            &mut h,
            &conv_cfg(),
            9,
            &mut rm,
            &p,
            cur,
            0.0,
            Some(0.0),
            10500,
            false,
            false,
            true,
        );
        assert_eq!(
            h.calls,
            vec!["speed 77", "coords 77 0.0500,0.0000,5.0000"]
        );
        assert_eq!(rm.stand_conv_at, 10500);

        h.calls.clear();
        let close = pose_at(0.01, 0.0, 9.0, 0.0);
        stand_conv_turn(
            &mut h,
            &conv_cfg(),
            9,
            &mut rm,
            &close,
            cur,
            0.0,
            None,
            11000,
            false,
            false,
            true,
        );
        assert_eq!(h.calls, vec!["speed 77"]);
        assert_eq!(rm.stand_conv_at, 11000);
    }

    #[test]
    fn stand_turn_outer_gates_and_heading_step_clamp() {
        let p = pose_at(0.0, 0.0, 0.0, 1.0);
        for (stand_turn, follow, aim, stopping, pause) in [
            (false, true, false, false, false),
            (true, false, false, false, false),
            (true, true, true, false, false),
            (true, true, false, true, false),
            (true, true, false, false, true),
        ] {
            let mut c = cfg();
            c.stand_turn = stand_turn;
            let mut rm = turn_remote();
            rm.follow_standing = follow;
            let mut h = Mock {
                heading: 0.0,
                ..Default::default()
            };
            let mut p = p.clone();
            p.pos = [0.1, 0.0, 0.0];
            rm.stand_turn_at = 9000;
            stand_conv_turn(
                &mut h, &c, 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 10000, aim, stopping, pause,
            );
            assert!(!h.calls.iter().any(|x| x.starts_with("get_heading")));
            assert_eq!(rm.stand_turn_at, 9000);
        }

        let mut h = Mock {
            heading: 0.5,
            ..Default::default()
        };
        let mut rm = turn_remote();
        let p = pose_at(5.0, 0.0, 0.0, 1.0);
        let c = cfg();
        stand_conv_turn(
            &mut h, &c, 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        let dt = 0.1f32;
        let most = 540.0f32 * K_TURN_RAD * dt;
        let diff = 1.0f32 - 0.5f32;
        assert_eq!(
            h.calls,
            vec![
                "get_heading 77".to_string(),
                "log".to_string(),
                format!("heading 77 {:.4}", 0.5 + diff.clamp(-most, most))
            ]
        );
        assert_eq!(
            h.logs,
            vec!["stand: player 9 (ann) turns 29 deg on the spot"]
        );
        assert!(rm.stand_turning);
        assert_eq!(rm.stand_turn_at, 10000);
        assert_eq!(rm.turn_logs, 1);

        let mut h = Mock {
            heading: 5.0,
            ..Default::default()
        };
        let mut rm = turn_remote();
        stand_conv_turn(
            &mut h, &c, 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        let neg_most = -most;
        let diff2 = interp::remainder(1.0f32 - 5.0f32, K_TURN_FULL_TURN);
        assert_eq!(h.calls[0], "get_heading 77");
        assert_eq!(h.calls[1], "log");
        assert_eq!(
            h.calls[2],
            format!("heading 77 {:.4}", 5.0 + diff2.clamp(neg_most, most))
        );
    }

    #[test]
    fn stand_turn_threshold_and_stop_hysteresis() {
        let mut c = cfg();
        c.stand_heading_deg = 10.0;
        let p = pose_at(5.0, 0.0, 0.0, 0.15);
        let mut h = Mock {
            heading: 0.0,
            ..Default::default()
        };
        let mut rm = turn_remote();
        stand_conv_turn(
            &mut h, &c, 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        assert!(!rm.stand_turning);
        assert_eq!(h.calls, vec!["get_heading 77"]);
        assert_eq!(rm.stand_turn_at, 10000);

        let mut rm = turn_remote();
        rm.stand_turning = true;
        h.calls.clear();
        stand_conv_turn(
            &mut h, &c, 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        assert!(rm.stand_turning);
        assert!(h.calls.iter().any(|x| x.starts_with("heading")));

        c.stand_heading_deg = 0.0;
        let p_small = pose_at(5.0, 0.0, 0.0, 0.09);
        let mut rm = turn_remote();
        rm.stand_turning = true;
        h.calls.clear();
        stand_conv_turn(
            &mut h, &c, 9, &mut rm, &p_small, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        assert!(rm.stand_turning);
        assert!(h.calls.iter().any(|x| x.starts_with("heading")));

        let mut c_stop = cfg();
        c_stop.stand_heading_deg = 0.0;
        let p_stop = pose_at(5.0, 0.0, 0.0, 0.005);
        let mut rm2 = turn_remote();
        rm2.stand_turning = true;
        h.calls.clear();
        stand_conv_turn(
            &mut h, &c_stop, 9, &mut rm2, &p_stop, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        assert!(!rm2.stand_turning);
        assert_eq!(h.calls, vec!["get_heading 77"]);

        let p_between = pose_at(5.0, 0.0, 0.0, 0.095);
        h.calls.clear();
        stand_conv_turn(
            &mut h, &c_stop, 9, &mut rm2, &p_between, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        assert!(!rm2.stand_turning);
    }

    #[test]
    fn turn_log_requires_turning_gap_quota_and_sets_timestamp() {
        let p = pose_at(0.0, 0.0, 0.0, 1.0);
        let mut h = Mock {
            heading: 0.0,
            ..Default::default()
        };
        let mut rm = turn_remote();
        rm.stand_turn_at = 9000;
        rm.turn_log_at = 0;
        rm.turn_logs = 0;
        stand_conv_turn(
            &mut h, &cfg(), 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        assert_eq!(
            h.logs,
            vec!["stand: player 9 (ann) turns 57 deg on the spot"]
        );
        assert_eq!(rm.turn_logs, 1);
        assert_eq!(rm.turn_log_at, 10000);

        h.calls.clear();
        h.logs.clear();
        rm.stand_turn_at = 11999;
        stand_conv_turn(
            &mut h, &cfg(), 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 12000, false, false, false,
        );
        assert!(h.logs.is_empty());
        assert_eq!(rm.turn_logs, 1);
        assert_eq!(rm.turn_log_at, 10000);

        h.calls.clear();
        rm.stand_turn_at = 12000;
        stand_conv_turn(
            &mut h, &cfg(), 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 12001, false, false, false,
        );
        assert_eq!(h.logs.len(), 1);
        assert_eq!(rm.turn_logs, 2);
        assert_eq!(rm.turn_log_at, 12001);

        let mut h = Mock {
            heading: 0.0,
            ..Default::default()
        };
        let mut rm = turn_remote();
        rm.stand_turning = false;
        rm.turn_logs = 20;
        let p_inside = pose_at(0.0, 0.0, 0.0, 7.0);
        stand_conv_turn(
            &mut h, &cfg(), 9, &mut rm, &p_inside, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        assert_eq!(rm.turn_logs, 21);
        assert_eq!(rm.turn_log_at, 0);
        assert!(h.logs.is_empty());
        assert_eq!(h.calls[1].split(' ').next().unwrap(), "heading");

        let mut h = Mock {
            heading: 0.0,
            ..Default::default()
        };
        let mut rm = turn_remote();
        rm.turn_logs = 20;
        stand_conv_turn(
            &mut h, &cfg(), 9, &mut rm, &p, [0.0; 3], 0.0, Some(0.0), 10000, false, false, false,
        );
        assert_eq!(rm.turn_logs, 21);
        assert_eq!(rm.turn_log_at, 0);
        assert!(h.logs.is_empty());
    }
}
