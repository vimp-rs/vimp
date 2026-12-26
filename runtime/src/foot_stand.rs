use crate::follow;
use crate::gait;
use crate::wire::Pose;

pub const K_STAND_RENEW_MS: u64 = 2000;
pub const K_STAND_STILL_MS: i32 = 2600;
pub const K_STAND_HOLD_MIN: i32 = 19;
pub const K_STAND_HOLD_MAX: i32 = 22;
pub const K_STAND_HOLD_NONE: i32 = 0;
pub const K_STAND_GO_HEADING: f32 = 40000.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StandCfg {
    pub jump_mode: i32,
    pub stand_turn: bool,
    pub stand_heading_deg: f32,
    pub stop_slide: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StandRemote {
    pub ped: u64,
    pub follow_standing: bool,
    pub stand_pending: bool,
    pub stand_renew_at: u64,
    pub go_to_at: u64,
    pub ps_at: u64,
    pub ps_stopping: bool,
    pub ps_reset: [i32; 3],
    pub face_turning: bool,
}

pub trait Host {
    fn entity_heading(&mut self, ped: u64) -> f32;
    fn set_entity_heading(&mut self, ped: u64, heading: f32);
    fn clear_ped_tasks(&mut self, ped: u64);
    fn task_stand_still(&mut self, ped: u64, ms: i32);
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn entity_speed(&mut self, ped: u64) -> f32;
    fn go_straight_cells(
        &mut self,
        ped: u64,
        x: f32,
        y: f32,
        z: f32,
        speed: f32,
        timeout_ms: i32,
        slide: f32,
        heading: f32,
    );
    fn blackbox(&mut self, id: u16, tag: &str, pos: Option<[f32; 3]>, value: f32);
}

pub fn stand_hold<H: Host>(
    host: &mut H,
    cfg: &StandCfg,
    id: u16,
    rm: &mut StandRemote,
    p: &Pose,
    now: u64,
    o_stand: bool,
    aim_holds: bool,
    stopping: bool,
    brakes: bool,
    jump_turn_pause: bool,
) -> bool {
    let hold_way = if cfg.jump_mode >= K_STAND_HOLD_MIN && cfg.jump_mode <= K_STAND_HOLD_MAX {
        cfg.jump_mode
    } else {
        K_STAND_HOLD_NONE
    };
    if o_stand && (aim_holds || stopping || brakes) {
        rm.stand_pending = !aim_holds;
    }
    if !rm.follow_standing {
        rm.stand_pending = false;
    }
    let stand_now = !aim_holds && !stopping && !brakes && (o_stand || rm.stand_pending);
    let no_hold = hold_way == K_STAND_HOLD_NONE;
    if stand_now {
        rm.go_to_at = 0;
        let order_runs = rm.ps_at != 0 && !rm.ps_stopping;
        rm.stand_pending = false;
        rm.ps_stopping = false;
        if rm.ps_at != 0 {
            rm.ps_reset[2] += 1;
        }
        rm.ps_at = 0;
        host.blackbox(id, "stand", None, hold_way as f32);
        if !cfg.stand_turn
            && !jump_turn_pause
            && follow::heading_gate(
                p.heading - host.entity_heading(rm.ped),
                cfg.stand_heading_deg,
                &mut rm.face_turning,
            )
        {
            host.set_entity_heading(rm.ped, p.heading);
        }
        if no_hold {
            if order_runs {
                let own = host.entity_speed(rm.ped);
                host.go_straight_cells(
                    rm.ped,
                    p.pos[0],
                    p.pos[1],
                    p.pos[2],
                    gait::blend_for(own).max(0.5),
                    -1,
                    cfg.stop_slide,
                    K_STAND_GO_HEADING,
                );
            }
            rm.stand_renew_at = 0;
        } else if hold_way != 21 {
            host.clear_ped_tasks(rm.ped);
        }
        if no_hold || hold_way == 21 || hold_way == 22 {
            rm.stand_renew_at = 0;
        } else if hold_way == 19 {
            host.task_stand_still(rm.ped, K_STAND_STILL_MS);
            rm.stand_renew_at = now + K_STAND_RENEW_MS;
        } else if hold_way == 20 {
            host.set_ped_desired_move_blend_ratio(rm.ped, 0.0);
            rm.stand_renew_at = 0;
        } else {
            host.task_stand_still(rm.ped, -1);
            rm.stand_renew_at = 0;
        }
    }
    if hold_way == 19
        && rm.follow_standing
        && rm.stand_renew_at != 0
        && now >= rm.stand_renew_at
        && !aim_holds
    {
        host.task_stand_still(rm.ped, K_STAND_STILL_MS);
        rm.stand_renew_at = now + K_STAND_RENEW_MS;
    } else if !rm.follow_standing {
        rm.stand_renew_at = 0;
    }
    stand_now
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        speed: f32,
        heading: f32,
    }

    impl Host for Mock {
        fn entity_heading(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("get_heading {}", ped));
            self.heading
        }
        fn set_entity_heading(&mut self, ped: u64, heading: f32) {
            self.calls.push(format!("heading {} {:.2}", ped, heading));
        }
        fn clear_ped_tasks(&mut self, ped: u64) {
            self.calls.push(format!("clear {}", ped));
        }
        fn task_stand_still(&mut self, ped: u64, ms: i32) {
            self.calls.push(format!("stand_still {} {}", ped, ms));
        }
        fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
            self.calls
                .push(format!("desired_blend {} {:.1}", ped, ratio));
        }
        fn entity_speed(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("speed {}", ped));
            self.speed
        }
        fn go_straight_cells(
            &mut self,
            ped: u64,
            x: f32,
            y: f32,
            z: f32,
            speed: f32,
            timeout_ms: i32,
            slide: f32,
            heading: f32,
        ) {
            self.calls.push(format!(
                "go_straight {} {:.1},{:.1},{:.1} {:.3} {} {:.2} {:.1}",
                ped, x, y, z, speed, timeout_ms, slide, heading
            ));
        }
        fn blackbox(&mut self, id: u16, tag: &str, pos: Option<[f32; 3]>, value: f32) {
            let p = match pos {
                Some(v) => format!("{:.2},{:.2},{:.2}", v[0], v[1], v[2]),
                None => "none".to_string(),
            };
            self.calls
                .push(format!("bb {} {} {} {:.3}", id, tag, p, value));
        }
    }

    fn pose() -> Pose {
        Pose {
            pos: [10.0, 20.0, 30.0],
            heading: 1.5,
            ..Default::default()
        }
    }

    fn cfg() -> StandCfg {
        StandCfg {
            jump_mode: 0,
            stand_turn: false,
            stand_heading_deg: 6.0,
            stop_slide: 0.3,
        }
    }

    fn remote() -> StandRemote {
        StandRemote {
            ped: 77,
            follow_standing: true,
            face_turning: true,
            ..Default::default()
        }
    }

    #[test]
    fn stand_pending_gates_and_clear_on_not_standing() {
        let mut h = Mock::default();
        let mut rm = remote();
        let p = pose();
        assert!(!stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            true,
            true,
            false,
            false,
            false
        ));
        assert!(!rm.stand_pending);
        assert!(h.calls.is_empty());

        rm.stand_pending = true;
        assert!(!stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            false,
            true,
            false,
            false,
            false
        ));
        assert!(rm.stand_pending);

        assert!(!stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            false,
            false,
            true,
            false,
            false
        ));
        assert!(rm.stand_pending);
        assert!(h.calls.is_empty());

        rm.follow_standing = false;
        assert!(!stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            false,
            false,
            false,
            false,
            false
        ));
        assert!(!rm.stand_pending);
        assert!(h.calls.is_empty());

        rm.follow_standing = true;
        rm.stand_pending = true;
        assert!(stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            false,
            false,
            false,
            false,
            false
        ));
        assert!(!rm.stand_pending);
    }

    #[test]
    fn stand_now_resets_order_state_and_turns_when_gate_allows() {
        let mut h = Mock {
            heading: 1.4,
            ..Default::default()
        };
        let mut rm = remote();
        rm.go_to_at = 50;
        rm.ps_at = 400;
        rm.ps_stopping = true;
        rm.ps_reset = [1, 2, 3];
        let p = pose();
        assert!(stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert_eq!(
            h.calls,
            vec![
                "bb 9 stand none 0.000",
                "get_heading 77",
                "heading 77 1.50"
            ]
        );
        assert_eq!(rm.go_to_at, 0);
        assert_eq!(rm.ps_at, 0);
        assert!(!rm.ps_stopping);
        assert_eq!(rm.ps_reset, [1, 2, 3 + 1]);

        let mut h = Mock {
            heading: 1.4,
            ..Default::default()
        };
        let mut c = cfg();
        c.stand_turn = true;
        let mut rm = remote();
        assert!(stand_hold(
            &mut h,
            &c,
            9,
            &mut rm,
            &p,
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert_eq!(h.calls, vec!["bb 9 stand none 0.000"]);
        assert!(rm.face_turning);

        let mut h = Mock {
            heading: 1.4,
            ..Default::default()
        };
        let mut rm = remote();
        assert!(stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            true,
            false,
            false,
            false,
            true
        ));
        assert_eq!(h.calls, vec!["bb 9 stand none 0.000"]);
        assert!(rm.face_turning);

        let mut h = Mock {
            heading: 0.0,
            ..Default::default()
        };
        let mut rm = remote();
        let mut p_far = pose();
        p_far.heading = 3.0;
        assert!(stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p_far,
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert_eq!(
            h.calls,
            vec![
                "bb 9 stand none 0.000",
                "get_heading 77",
                "heading 77 3.00"
            ]
        );
    }

    #[test]
    fn no_hold_goes_to_spot_only_when_order_runs() {
        let mut h = Mock {
            speed: 1.9,
            ..Default::default()
        };
        let mut rm = remote();
        rm.ps_at = 300;
        let p = pose();
        assert!(stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert!(h
            .calls
            .contains(&"go_straight 77 10.0,20.0,30.0 1.000 -1 0.30 40000.0".to_string()));
        assert!(h.calls.contains(&"speed 77".to_string()));
        assert_eq!(rm.ps_reset[2], 1);
        assert_eq!(rm.ps_at, 0);
        assert!(!rm.ps_stopping);
        assert_eq!(rm.stand_renew_at, 0);

        let mut h = Mock {
            speed: 1.9,
            ..Default::default()
        };
        let mut rm = remote();
        rm.ps_at = 300;
        rm.ps_stopping = true;
        assert!(stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert_eq!(rm.ps_reset[2], 1);
        assert!(!h.calls.iter().any(|c| c.starts_with("go_straight")));
        assert!(!rm.ps_stopping);

        let mut h = Mock::default();
        let mut rm = remote();
        rm.stand_renew_at = 999;
        assert!(stand_hold(
            &mut h,
            &cfg(),
            9,
            &mut rm,
            &p,
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert_eq!(rm.stand_renew_at, 0);
        assert!(!h.calls.iter().any(|c| c.starts_with("clear")));
        assert_eq!(rm.ps_reset[2], 0);
    }

    #[test]
    fn no_hold_blend_floor_uses_clamped_blend_for_own_speed() {
        let p = pose();
        for (own, expect) in [(0.2f32, "0.500"), (0.6, "0.500"), (2.5, "1.475")] {
            let mut h = Mock {
                speed: own,
                ..Default::default()
            };
            let mut rm = remote();
            rm.ps_at = 300;
            stand_hold(
                &mut h,
                &cfg(),
                9,
                &mut rm,
                &p,
                1000,
                true,
                false,
                false,
                false,
                false,
            );
            let line = h
                .calls
                .iter()
                .find(|c| c.starts_with("go_straight"))
                .unwrap();
            assert!(line.contains(&format!(" {} -1 0.30 ", expect)), "{}", line);
        }
    }

    #[test]
    fn hold_way_19_clears_stands_renews_and_renews_later() {
        let mut c = cfg();
        c.jump_mode = 19;
        let mut h = Mock::default();
        let mut rm = remote();
        let p = pose();
        assert!(stand_hold(
            &mut h,
            &c,
            9,
            &mut rm,
            &p,
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert_eq!(
            h.calls,
            vec![
                "bb 9 stand none 19.000",
                "get_heading 77",
                "heading 77 1.50",
                "clear 77",
                "stand_still 77 2600"
            ]
        );
        assert_eq!(rm.stand_renew_at, 3000);

        rm.follow_standing = true;
        h.calls.clear();
        assert!(!stand_hold(
            &mut h, &c, 9, &mut rm, &p, 2999, false, false, false, false, false
        ));
        assert!(h.calls.is_empty());
        assert!(!stand_hold(
            &mut h, &c, 9, &mut rm, &p, 3000, false, true, false, false, false
        ));
        assert!(h.calls.is_empty());
        assert_eq!(rm.stand_renew_at, 3000);
        assert!(!stand_hold(
            &mut h, &c, 9, &mut rm, &p, 3000, false, false, false, false, false
        ));
        assert_eq!(h.calls, vec!["stand_still 77 2600"]);
        assert_eq!(rm.stand_renew_at, 5000);
    }

    #[test]
    fn hold_way_20_clears_and_sets_blend_without_renew() {
        let mut c = cfg();
        c.jump_mode = 20;
        let mut h = Mock::default();
        let mut rm = remote();
        rm.stand_renew_at = 777;
        assert!(stand_hold(
            &mut h,
            &c,
            9,
            &mut rm,
            &pose(),
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert_eq!(
            h.calls,
            vec![
                "bb 9 stand none 20.000",
                "get_heading 77",
                "heading 77 1.50",
                "clear 77",
                "desired_blend 77 0.0"
            ]
        );
        assert_eq!(rm.stand_renew_at, 0);
    }

    #[test]
    fn hold_way_21_22_and_other_modes_follow_clear_and_still_rules() {
        let p = pose();
        for (mode, cleared, renew) in [
            (21, false, 0u64),
            (22, true, 0),
            (18, false, 0),
            (23, false, 0),
            (-2, false, 0),
        ] {
            let mut c = cfg();
            c.jump_mode = mode;
            let mut h = Mock::default();
            let mut rm = remote();
            rm.stand_renew_at = 500;
            assert!(stand_hold(
                &mut h,
                &c,
                9,
                &mut rm,
                &p,
                1000,
                true,
                false,
                false,
                false,
                false
            ));
            assert_eq!(h.calls.iter().any(|x| x.starts_with("clear")), cleared);
            assert_eq!(rm.stand_renew_at, renew);
            assert!(!h.calls.iter().any(|x| x.starts_with("stand_still")));
        }

        let mut c = cfg();
        c.jump_mode = 21;
        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_at = 10;
        assert!(stand_hold(
            &mut h,
            &c,
            9,
            &mut rm,
            &p,
            1000,
            true,
            false,
            false,
            false,
            false
        ));
        assert!(h.calls.iter().any(|x| x == "bb 9 stand none 21.000"));
        assert_eq!(rm.ps_reset[2], 1);
        assert!(!h.calls.iter().any(|x| x.starts_with("clear")));
    }

    #[test]
    fn renewal_clears_when_not_following_standing_and_skips_zero_renew() {
        let mut c = cfg();
        c.jump_mode = 19;
        let mut h = Mock::default();
        let mut rm = remote();
        rm.stand_renew_at = 3000;
        rm.follow_standing = false;
        assert!(!stand_hold(
            &mut h, &c, 9, &mut rm, &pose(), 3000, false, false, false, false, false
        ));
        assert_eq!(rm.stand_renew_at, 0);
        assert!(h.calls.is_empty());

        let mut h = Mock::default();
        let mut rm = remote();
        assert!(!stand_hold(
            &mut h, &c, 9, &mut rm, &pose(), 5000, false, false, false, false, false
        ));
        assert!(h.calls.is_empty());
        assert_eq!(rm.stand_renew_at, 0);
    }
}
