use crate::jump_mirror::{JumpTest, K_JUMP_WAYS};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct JumpVerdictRemote {
    pub name: String,
    pub ped: u64,
    pub jump_variant: i32,
    pub jump_anim: bool,
    pub jump_anim_at: u64,
    pub jump_seen: bool,
    pub jump_z: f32,
    pub jump_rise: f32,
    pub jump_travel: f32,
    pub jump_x: f32,
    pub jump_y: f32,
    pub jump_speed: f32,
    pub jump_way: i32,
    pub jump_following: bool,
    pub jump_retries: i32,
    pub last_jump: u64,
}

pub trait Host {
    fn is_ped_jumping(&mut self, ped: u64) -> bool;
    fn is_ped_climbing(&mut self, ped: u64) -> bool;
    fn log(&mut self, line: String);
}

pub fn foot_jump_verdict<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut JumpVerdictRemote,
    cur: [f32; 3],
    test: &mut JumpTest,
    now: u64,
) {
    if rm.jump_variant < 0 {
        return;
    }
    if (host.is_ped_jumping(rm.ped) || host.is_ped_climbing(rm.ped)) && !rm.jump_anim {
        rm.jump_anim = true;
        rm.jump_anim_at = now;
    }
    if cur[2] - rm.jump_z > 0.3 {
        rm.jump_seen = true;
    }
    rm.jump_rise = rm.jump_rise.max(cur[2] - rm.jump_z);
    rm.jump_travel = rm.jump_travel.max((cur[0] - rm.jump_x).hypot(cur[1] - rm.jump_y));
    if now.wrapping_sub(rm.last_jump) > 1000 {
        let variant = rm.jump_variant as usize;
        let js = &mut test.jumps[variant];
        js.tried += 1;
        if rm.jump_seen {
            js.jumped += 1;
        }
        if rm.jump_anim {
            js.anim += 1;
        }
        let speed_kind = if rm.jump_speed < 0.5 {
            "standing"
        } else if rm.jump_speed < 2.5 {
            "walking"
        } else {
            "running"
        };
        let verdict = if rm.jump_anim {
            if rm.jump_seen {
                "JUMPED with the jump animation"
            } else {
                "jump animation, no height"
            }
        } else if rm.jump_seen {
            "rose (no jump animation)"
        } else {
            "did not jump"
        };
        host.log(format!(
            "jump test: player {} ({}) {} at {:.1} m/s: way {} ({}) {}, rose {:.2} m, moved {:.2} m, retries {} | so far:{}",
            id,
            rm.name,
            speed_kind,
            rm.jump_speed,
            rm.jump_variant,
            K_JUMP_WAYS[variant],
            verdict,
            rm.jump_rise,
            rm.jump_travel,
            rm.jump_retries,
            test.summary()
        ));
        if rm.jump_way == 16 || rm.jump_way >= 18 {
            host.log(format!(
                "jump: player {} ({}) way {} {}",
                id,
                rm.name,
                rm.jump_way,
                if rm.jump_following {
                    "followed the height (no jump animation in time)"
                } else {
                    "played TASK_JUMP"
                }
            ));
        }
        rm.jump_variant = -1;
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
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn remote() -> JumpVerdictRemote {
        JumpVerdictRemote {
            name: "ann".into(),
            ped: 77,
            jump_variant: 15,
            jump_z: 1.0,
            jump_x: 10.0,
            jump_y: 10.0,
            jump_speed: 3.0,
            jump_way: 15,
            last_jump: 1000,
            ..Default::default()
        }
    }

    #[test]
    fn no_pending_variant_touches_nothing() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_variant = -1;
        let mut test = JumpTest::default();
        foot_jump_verdict(&mut h, 9, &mut rm, [10.0, 10.0, 1.0], &mut test, 5000);
        assert!(h.calls.is_empty());
        assert_eq!(rm.jump_rise, 0.0);
        assert_eq!(test.jumps[0].tried, 0);
    }

    #[test]
    fn animation_flag_latches_on_jumping_or_climbing_until_judged() {
        let mut h = Mock {
            jumping: true,
            ..Default::default()
        };
        let mut rm = remote();
        let mut test = JumpTest::default();
        foot_jump_verdict(&mut h, 9, &mut rm, [10.0, 10.0, 1.0], &mut test, 1500);
        assert!(rm.jump_anim);
        assert_eq!(rm.jump_anim_at, 1500);

        let mut h = Mock {
            climbing: true,
            ..Default::default()
        };
        let mut rm = remote();
        foot_jump_verdict(&mut h, 9, &mut rm, [10.0, 10.0, 1.0], &mut test, 1600);
        assert!(rm.jump_anim);
        assert_eq!(rm.jump_anim_at, 1600);
        assert_eq!(h.calls, vec!["jumping 77", "climbing 77"]);

        let mut h = Mock::default();
        let mut rm = remote();
        foot_jump_verdict(&mut h, 9, &mut rm, [10.0, 10.0, 1.0], &mut test, 1700);
        assert!(!rm.jump_anim);
        assert_eq!(rm.jump_anim_at, 0);
    }

    #[test]
    fn rise_threshold_travel_and_strict_one_second_judgement() {
        let mut h = Mock::default();
        let mut rm = remote();
        let mut test = JumpTest::default();
        foot_jump_verdict(&mut h, 9, &mut rm, [13.0, 14.0, 1.31], &mut test, 1100);
        assert!(rm.jump_seen);
        assert!((rm.jump_rise - 0.31).abs() < 1e-5);
        assert!((rm.jump_travel - 5.0).abs() < 1e-5);
        assert_eq!(rm.jump_variant, 15);

        foot_jump_verdict(&mut h, 9, &mut rm, [13.0, 14.0, 2.5], &mut test, 2000);
        assert_eq!(rm.jump_variant, 15);
        assert!(h.logs.is_empty());

        foot_jump_verdict(&mut h, 9, &mut rm, [13.0, 14.0, 2.5], &mut test, 2001);
        assert_eq!(rm.jump_variant, -1);
        assert_eq!(h.logs.len(), 1);
        assert!((rm.jump_rise - 1.5).abs() < 1e-5);
        assert_eq!(test.jumps[15].tried, 1);
        assert_eq!(test.jumps[15].jumped, 1);
        assert_eq!(test.jumps[15].anim, 0);

        let mut h = Mock::default();
        let mut rm = remote();
        let mut test = JumpTest::default();
        foot_jump_verdict(&mut h, 9, &mut rm, [10.0, 10.0, 1.31], &mut test, 2001);
        assert!(rm.jump_seen);
        assert!(!h.logs.is_empty());
        let mut h = Mock::default();
        let mut rm = remote();
        rm.jump_z = 2.0;
        let mut test = JumpTest::default();
        foot_jump_verdict(&mut h, 9, &mut rm, [10.0, 10.0, 2.3], &mut test, 2001);
        assert!(!rm.jump_seen);
    }

    #[test]
    fn verdict_log_lines_cover_speed_bands_and_outcomes() {
        let cases = [
            (0.4f32, false, false, "standing", "did not jump"),
            (1.0, false, false, "walking", "did not jump"),
            (2.5, false, false, "running", "did not jump"),
            (5.0, true, false, "running", "rose (no jump animation)"),
            (5.0, false, true, "running", "jump animation, no height"),
            (5.0, true, true, "running", "JUMPED with the jump animation"),
        ];
        for (speed, seen, anim, kind, verdict) in cases {
            let mut h = Mock::default();
            let mut rm = remote();
            rm.jump_speed = speed;
            rm.jump_variant = 3;
            rm.jump_way = 3;
            rm.jump_rise = 0.42;
            rm.jump_travel = 1.25;
            rm.jump_retries = 2;
            rm.jump_x = 0.0;
            rm.jump_y = 0.0;
            rm.last_jump = 0;
            rm.jump_seen = false;
            rm.jump_anim = false;
            rm.jump_z = if seen { 0.0 } else { 100.0 };
            if anim {
                h.jumping = true;
            }
            let mut test = JumpTest::default();
            let z = if seen { 0.31 } else { 0.0 };
            foot_jump_verdict(&mut h, 9, &mut rm, [0.0, 0.0, z], &mut test, 1001);
            let expected = format!(
                "jump test: player 9 (ann) {} at {:.1} m/s: way 3 ({}) {}, rose 0.42 m, moved 1.25 m, retries 2 | so far: way3 anim {} rose {} of 1",
                kind,
                speed,
                K_JUMP_WAYS[3],
                verdict,
                if anim { 1 } else { 0 },
                if seen { 1 } else { 0 }
            );
            assert_eq!(h.logs, vec![expected]);
            assert_eq!(test.jumps[3].tried, 1);
            assert_eq!(test.jumps[3].anim, if anim { 1 } else { 0 });
            assert_eq!(test.jumps[3].jumped, if seen { 1 } else { 0 });
        }
    }

    #[test]
    fn second_jump_line_only_for_way_16_or_18_plus_with_follow_flag() {
        for (way, following, logged) in [
            (15, false, false),
            (16, false, true),
            (17, false, false),
            (18, true, true),
            (25, false, true),
        ] {
            let mut h = Mock::default();
            let mut rm = remote();
            rm.jump_variant = 16;
            rm.jump_way = way;
            rm.jump_following = following;
            rm.last_jump = 0;
            rm.jump_z = 100.0;
            let mut test = JumpTest::default();
            foot_jump_verdict(&mut h, 9, &mut rm, [10.0, 10.0, 100.0], &mut test, 5000);
            assert_eq!(h.logs.len(), if logged { 2 } else { 1 });
            if logged {
                assert_eq!(
                    h.logs[1],
                    format!(
                        "jump: player 9 (ann) way {} {}",
                        way,
                        if following {
                            "followed the height (no jump animation in time)"
                        } else {
                            "played TASK_JUMP"
                        }
                    )
                );
            }
            assert_eq!(rm.jump_variant, -1);
        }
    }
}
