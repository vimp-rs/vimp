use crate::gait;
use crate::wire::Pose;

pub const K_BACK23_MAX_MS: u64 = 2300;
pub const K_BACK23_RAMP_MS: f32 = 300.0;
pub const K_BACK23_STEP_M: f32 = 0.015;
pub const K_BACK23_MIN_M: f32 = 0.03;
pub const K_MOVING_JUMP_MPS: f32 = 0.5;
pub const K_OLD_JUMP_HOLD_MS: u64 = 1200;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LandRemote {
    pub ped: u64,
    pub jump_way: i32,
    pub jump_speed: f32,
    pub jump_anim: bool,
    pub jump_landed: bool,
    pub jump_landed_at: u64,
    pub jump_following: bool,
    pub last_jump: u64,
    pub ps_at: u64,
    pub follow_last_issued: u64,
}

pub trait Host {
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]);
    fn is_ped_jumping(&mut self, ped: u64) -> bool;
    fn is_ped_climbing(&mut self, ped: u64) -> bool;
}

pub fn back23_slide<H: Host>(
    host: &mut H,
    rm: &mut LandRemote,
    p: &Pose,
    cur: [f32; 3],
    now: u64,
    speed: f32,
) -> bool {
    let back23 = (p.pos[0] - cur[0]).hypot(p.pos[1] - cur[1]);
    if rm.jump_way == 23
        && rm.jump_landed
        && rm.jump_speed < K_MOVING_JUMP_MPS
        && speed < K_MOVING_JUMP_MPS
        && back23 > K_BACK23_MIN_M
        && now.wrapping_sub(rm.last_jump) < K_BACK23_MAX_MS
    {
        let ramp = (now.wrapping_sub(rm.jump_landed_at) as f32 / K_BACK23_RAMP_MS).min(1.0);
        let k = (K_BACK23_STEP_M * ramp / back23).min(1.0);
        host.set_entity_coords_no_offset(
            rm.ped,
            [
                cur[0] + (p.pos[0] - cur[0]) * k,
                cur[1] + (p.pos[1] - cur[1]) * k,
                cur[2],
            ],
        );
        return true;
    }
    false
}

pub fn moving_land_latch<H: Host>(
    host: &mut H,
    rm: &mut LandRemote,
    now: u64,
    jump_hold_ms: i32,
) -> bool {
    if rm.jump_way >= 15
        && rm.jump_speed >= K_MOVING_JUMP_MPS
        && rm.jump_anim
        && !rm.jump_landed
        && now.wrapping_sub(rm.last_jump) < jump_hold_ms as u64
        && !host.is_ped_jumping(rm.ped)
        && !host.is_ped_climbing(rm.ped)
    {
        rm.jump_landed = true;
        rm.jump_landed_at = now;
        rm.ps_at = 0;
        rm.follow_last_issued = 0;
        return true;
    }
    false
}

pub fn jump_still_held(rm: &LandRemote, speed: f32, now: u64, jump_hold_ms: i32) -> bool {
    let moving_landed = rm.jump_landed && rm.jump_speed >= K_MOVING_JUMP_MPS;
    let air_held = rm.jump_way == 23
        && rm.jump_speed < K_MOVING_JUMP_MPS
        && !rm.jump_following
        && gait::standing_jump_held(
            rm.jump_anim,
            rm.jump_landed,
            speed,
            now.wrapping_sub(rm.last_jump),
        );
    let hold = if rm.jump_way >= 15 {
        jump_hold_ms as u64
    } else {
        K_OLD_JUMP_HOLD_MS
    };
    air_held || (!moving_landed && now.wrapping_sub(rm.last_jump) < hold)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        jumping: bool,
        climbing: bool,
    }

    impl Host for Mock {
        fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
            self.calls.push(format!(
                "coords {} {:.4} {:.4} {:.4}",
                ped, pos[0], pos[1], pos[2]
            ));
        }
        fn is_ped_jumping(&mut self, ped: u64) -> bool {
            self.calls.push(format!("jumping {}", ped));
            self.jumping
        }
        fn is_ped_climbing(&mut self, ped: u64) -> bool {
            self.calls.push(format!("climbing {}", ped));
            self.climbing
        }
    }

    fn landed_remote() -> LandRemote {
        LandRemote {
            ped: 77,
            jump_way: 23,
            jump_speed: 0.0,
            jump_landed: true,
            jump_landed_at: 1000,
            last_jump: 1000,
            ..Default::default()
        }
    }

    fn pose_at(x: f32, y: f32) -> Pose {
        Pose {
            pos: [x, y, 0.0],
            ..Default::default()
        }
    }

    #[test]
    fn back23_slides_toward_pose_with_ramp_and_accelerating_factor() {
        let mut h = Mock::default();
        let mut rm = landed_remote();
        let p = pose_at(0.4, 0.0);
        assert!(back23_slide(&mut h, &mut rm, &p, [0.0, 0.0, 2.0], 1150, 0.0));
        let ramp = 0.5f32;
        let k = (0.015f32 * ramp / 0.4f32).min(1.0);
        assert_eq!(
            h.calls,
            vec![format!("coords 77 {:.4} {:.4} {:.4}", 0.4 * k, 0.0, 2.0)]
        );
        assert!((0.4 * k - 0.0075).abs() < 1e-6);

        let mut h = Mock::default();
        let mut rm = landed_remote();
        let p = pose_at(0.4, 0.0);
        assert!(back23_slide(&mut h, &mut rm, &p, [0.0, 0.0, 2.0], 1300, 0.0));
        assert!(h.calls[0].starts_with("coords 77 0.0150 "));

        let mut h = Mock::default();
        let mut rm = landed_remote();
        let p = pose_at(0.04, 0.0);
        assert!(back23_slide(&mut h, &mut rm, &p, [0.0, 0.0, 2.0], 1300, 0.0));
        assert_eq!(
            h.calls,
            vec!["coords 77 0.0150 0.0000 2.0000".to_string()]
        );
    }

    #[test]
    fn back23_guards_way_landing_speed_distance_and_window() {
        let p = pose_at(0.4, 0.0);
        let cur = [0.0, 0.0, 2.0];

        let mut h = Mock::default();
        let mut rm = landed_remote();
        rm.jump_way = 22;
        assert!(!back23_slide(&mut h, &mut rm, &p, cur, 1100, 0.0));

        let mut rm = landed_remote();
        rm.jump_landed = false;
        assert!(!back23_slide(&mut h, &mut rm, &p, cur, 1100, 0.0));

        let mut rm = landed_remote();
        rm.jump_speed = 0.5;
        assert!(!back23_slide(&mut h, &mut rm, &p, cur, 1100, 0.0));

        let mut rm = landed_remote();
        assert!(!back23_slide(&mut h, &mut rm, &p, cur, 1100, 0.5));

        let p_near = pose_at(0.03, 0.0);
        let mut rm = landed_remote();
        assert!(!back23_slide(&mut h, &mut rm, &p_near, cur, 1100, 0.0));

        let mut rm = landed_remote();
        assert!(back23_slide(&mut h, &mut rm, &p, cur, 3299, 0.0));
        assert!(!back23_slide(&mut h, &mut rm, &p, cur, 3300, 0.0));
        assert_eq!(h.calls.len(), 1);
    }

    #[test]
    fn moving_land_latch_requires_end_of_jump_and_window() {
        let mut rm = LandRemote {
            ped: 77,
            jump_way: 15,
            jump_speed: 2.0,
            jump_anim: true,
            last_jump: 1000,
            ps_at: 1500,
            follow_last_issued: 1600,
            ..Default::default()
        };
        let mut h = Mock {
            jumping: true,
            ..Default::default()
        };
        assert!(!moving_land_latch(&mut h, &mut rm, 1100, 800));
        assert_eq!(rm.ps_at, 1500);
        assert_eq!(h.calls, vec!["jumping 77"]);

        h.calls.clear();
        h.jumping = false;
        h.climbing = true;
        assert!(!moving_land_latch(&mut h, &mut rm, 1100, 800));
        assert_eq!(h.calls, vec!["jumping 77", "climbing 77"]);

        h.calls.clear();
        h.climbing = false;
        assert!(moving_land_latch(&mut h, &mut rm, 1200, 800));
        assert!(rm.jump_landed);
        assert_eq!(rm.jump_landed_at, 1200);
        assert_eq!(rm.ps_at, 0);
        assert_eq!(rm.follow_last_issued, 0);

        let mut rm2 = LandRemote {
            ped: 77,
            jump_way: 14,
            jump_speed: 2.0,
            jump_anim: true,
            last_jump: 1000,
            ..Default::default()
        };
        let mut h = Mock::default();
        assert!(!moving_land_latch(&mut h, &mut rm2, 1200, 800));
        rm2.jump_way = 15;
        rm2.jump_speed = 0.49;
        assert!(!moving_land_latch(&mut h, &mut rm2, 1200, 800));
        rm2.jump_speed = 2.0;
        rm2.jump_anim = false;
        assert!(!moving_land_latch(&mut h, &mut rm2, 1200, 800));
        rm2.jump_anim = true;
        rm2.jump_landed = true;
        assert!(!moving_land_latch(&mut h, &mut rm2, 1200, 800));
        rm2.jump_landed = false;
        assert!(!moving_land_latch(&mut h, &mut rm2, 1800, 800));
        assert!(moving_land_latch(&mut h, &mut rm2, 1799, 800));
        assert!(rm2.jump_landed);
    }

    #[test]
    fn jump_hold_rules_cover_old_window_moving_and_standing_air_hold() {
        let mut rm = LandRemote {
            jump_way: 14,
            last_jump: 1000,
            ..Default::default()
        };
        assert!(jump_still_held(&rm, 0.0, 2199, 800));
        assert!(!jump_still_held(&rm, 0.0, 2200, 800));

        rm.jump_way = 15;
        assert!(jump_still_held(&rm, 0.0, 1799, 800));
        assert!(!jump_still_held(&rm, 0.0, 1800, 800));

        let rm = LandRemote {
            jump_way: 15,
            jump_speed: 2.0,
            jump_anim: true,
            jump_landed: true,
            last_jump: 1000,
            ..Default::default()
        };
        assert!(!jump_still_held(&rm, 0.0, 1100, 800));

        let mut rm = LandRemote {
            jump_way: 23,
            jump_speed: 0.0,
            jump_anim: true,
            last_jump: 1000,
            ..Default::default()
        };
        assert!(jump_still_held(&rm, 0.0, 1100, 800));
        rm.jump_landed = true;
        assert!(jump_still_held(&rm, 0.0, 1100, 800));
        assert!(jump_still_held(&rm, 0.6, 1100, 800));
        assert!(!jump_still_held(&rm, 0.0, 1800, 800));
        rm.jump_landed = false;
        rm.jump_anim = false;
        assert!(jump_still_held(&rm, 0.0, 1100, 800));
        assert!(!jump_still_held(&rm, 0.0, 1800, 800));
        rm.jump_anim = true;
        rm.jump_following = true;
        assert!(jump_still_held(&rm, 0.0, 1100, 800));
        assert!(!jump_still_held(&rm, 0.0, 1800, 800));
        rm.jump_following = false;
        assert!(!jump_still_held(&rm, 0.0, 5000, 800));
        assert!(jump_still_held(&rm, 0.0, 1100, 100));
        assert!(!jump_still_held(&rm, 0.6, 1100, 100));
    }
}
