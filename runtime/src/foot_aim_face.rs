use crate::aim;
use crate::animsync::K_MIRROR_ID;
use crate::arm;
use crate::follow;
use crate::remote_state::MirrorStats;
use crate::wire::{ENTITY_PLAYER, Pose};

pub const K_AIM_FACE_SPEED: f32 = 0.5;
pub const K_AIM_FACE_CIRCLE: f32 = 6.2831853;
pub const K_AIM_FACE_DEG: f32 = 57.29578;
pub const K_AIM_FACE_BIAS: f32 = 720.0;
pub const K_AIM_FACE_FULL: f32 = 360.0;
pub const K_AIM_FACE_HALF: f32 = 180.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AimFaceCfg {
    pub jump_turn_pause_ms: i32,
    pub aim_extrap_ms: i32,
    pub aim_face: bool,
    pub stand_heading_deg: f32,
    pub observe: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AimFaceRemote {
    pub ped: u64,
    pub kind: u8,
    pub weapon: u64,
    pub aiming: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub shot_at: [f32; 3],
    pub shot_at_when: u64,
    pub aim_prev: [f32; 3],
    pub aim_prev_when: u64,
    pub face_turning: bool,
    pub last_jump: u64,
}

pub trait Host {
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn set_entity_heading(&mut self, entity: u64, heading: f32);
}

pub fn foot_aim_face<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut AimFaceRemote,
    cfg: &AimFaceCfg,
    p: &Pose,
    now: u64,
    aim_every_ms: f64,
    mstats: &mut MirrorStats,
    mtotal: &mut MirrorStats,
) {
    let jump_turn_pause = cfg.jump_turn_pause_ms > 0
        && rm.last_jump != 0
        && now.wrapping_sub(rm.last_jump) < cfg.jump_turn_pause_ms as u64;
    let armed = arm::normalize(rm.weapon) != 0;
    let mut ain = aim::Input::default();
    aim::input_from(
        armed,
        rm.aiming,
        &rm.aim_at,
        rm.aim_at_when,
        &rm.shot_at,
        rm.shot_at_when,
        &mut ain,
    );
    let mut face_at = [0.0f32; 3];
    if aim::resolved_at(
        &ain,
        &rm.aim_prev,
        rm.aim_prev_when,
        now,
        cfg.aim_extrap_ms,
        aim_every_ms,
        &p.pos,
        &mut face_at,
    ) {
        let c = host.entity_coords(rm.ped);
        let want = (-(face_at[0] - c[0])).atan2(face_at[1] - c[1]);
        let speed_now = p.vel[0].hypot(p.vel[1]);
        if cfg.aim_face
            && speed_now < K_AIM_FACE_SPEED
            && !jump_turn_pause
            && follow::heading_gate(
                want - host.entity_heading(rm.ped),
                cfg.stand_heading_deg,
                &mut rm.face_turning,
            )
        {
            host.set_entity_heading(
                rm.ped,
                if want < 0.0 {
                    want + K_AIM_FACE_CIRCLE
                } else {
                    want
                },
            );
        }
        if id == K_MIRROR_ID || (cfg.observe && rm.kind == ENTITY_PLAYER) {
            let d_raw = host.entity_heading(rm.ped);
            let mut d = ((d_raw - want).abs() * K_AIM_FACE_DEG + K_AIM_FACE_BIAS)
                % K_AIM_FACE_FULL;
            if d > K_AIM_FACE_HALF {
                d = K_AIM_FACE_FULL - d;
            }
            mstats.aim_n += 1;
            mstats.aim_err_sum += d as f64;
            mtotal.aim_n += 1;
            mtotal.aim_err_sum += d as f64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::ENTITY_PED;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        coords: [f32; 3],
        heading: f32,
    }

    impl Host for Mock {
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.calls
                .push(format!("coords {} {:.2},{:.2},{:.2}", entity, self.coords[0], self.coords[1], self.coords[2]));
            self.coords
        }
        fn entity_heading(&mut self, entity: u64) -> f32 {
            self.calls.push(format!("get_heading {}", entity));
            self.heading
        }
        fn set_entity_heading(&mut self, entity: u64, heading: f32) {
            self.calls.push(format!("heading {} {:.4}", entity, heading));
        }
    }

    fn cfg() -> AimFaceCfg {
        AimFaceCfg {
            jump_turn_pause_ms: 0,
            aim_extrap_ms: 0,
            aim_face: true,
            stand_heading_deg: 6.0,
            observe: false,
        }
    }

    fn remote() -> AimFaceRemote {
        AimFaceRemote {
            ped: 77,
            kind: ENTITY_PLAYER,
            weapon: 0x1_0000_0001,
            aiming: true,
            aim_at: [0.0, 5.0, 0.0],
            aim_at_when: 1000,
            ..Default::default()
        }
    }

    fn pose(vel: [f32; 3]) -> Pose {
        Pose {
            vel,
            ..Default::default()
        }
    }

    #[test]
    fn unresolved_aim_skips_all_calls() {
        let p = pose([0.0; 3]);
        let mut h = Mock::default();
        let mut rm = remote();
        rm.weapon = 0;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_aim_face(&mut h, K_MIRROR_ID, &mut rm, &cfg(), &p, 1500, 50.0, &mut ms, &mut mt);
        assert!(h.calls.is_empty());
        assert_eq!(ms.aim_n, 0);

        let mut rm = remote();
        rm.aim_at_when = 100;
        foot_aim_face(&mut h, K_MIRROR_ID, &mut rm, &cfg(), &p, 1500, 50.0, &mut ms, &mut mt);
        assert!(h.calls.is_empty());

        let mut rm = remote();
        rm.aiming = false;
        rm.aim_at_when = 500;
        let mut ms = MirrorStats::default();
        foot_aim_face(&mut h, 9, &mut rm, &cfg_no_face(), &p, 1000, 50.0, &mut ms, &mut mt);
        assert_eq!(h.calls, vec!["coords 77 0.00,0.00,0.00"]);
        assert_eq!(ms.aim_n, 0);
    }

    #[test]
    fn aim_face_turns_copy_and_counts_mirror_error() {
        let p = pose([0.0; 3]);
        let mut h = Mock {
            heading: 1.0,
            coords: [0.5, 0.0, 0.0],
            ..Default::default()
        };
        let mut rm = remote();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_aim_face(&mut h, K_MIRROR_ID, &mut rm, &cfg(), &p, 1500, 50.0, &mut ms, &mut mt);
        let want = (0.5f32).atan2(5.0);
        assert_eq!(
            h.calls,
            vec![
                "coords 77 0.50,0.00,0.00".to_string(),
                "get_heading 77".to_string(),
                format!("heading 77 {:.4}", want),
                "get_heading 77".to_string()
            ]
        );
        assert!(rm.face_turning);
        assert_eq!(ms.aim_n, 1);
        assert_eq!(mt.aim_n, 1);
        let expect = (((1.0f32 - want).abs() * K_AIM_FACE_DEG + K_AIM_FACE_BIAS) % K_AIM_FACE_FULL) as f64;
        assert!((ms.aim_err_sum - expect).abs() < 1e-3, "{}", ms.aim_err_sum);
        assert!((mt.aim_err_sum - expect).abs() < 1e-3);
    }

    #[test]
    fn negative_want_wraps_into_positive_circle() {
        let p = pose([0.0; 3]);
        let mut h = Mock::default();
        let mut rm = remote();
        rm.aim_at = [5.0, 5.0, 0.0];
        let mut c = cfg();
        c.stand_heading_deg = 0.0;
        c.aim_face = true;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_aim_face(&mut h, 9, &mut rm, &c, &p, 1500, 50.0, &mut ms, &mut mt);
        assert_eq!(h.calls.len(), 3);
        assert_eq!(h.calls[0], "coords 77 0.00,0.00,0.00");
        assert_eq!(h.calls[1], "get_heading 77");
        let want = (-5.0f32).atan2(5.0) + K_AIM_FACE_CIRCLE;
        assert_eq!(h.calls[2], format!("heading 77 {:.4}", want));
        assert!(h.calls[2].starts_with("heading 77 5.4978"));
        assert_eq!(ms.aim_n, 0);
        assert_eq!(mt.aim_n, 0);
    }

    #[test]
    fn heading_gate_skips_turn_inside_band_and_keeps_hysteresis() {
        let p = pose([0.0; 3]);
        let mut h = Mock {
            heading: 0.05,
            ..Default::default()
        };
        let mut rm = remote();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_aim_face(&mut h, K_MIRROR_ID, &mut rm, &cfg(), &p, 1500, 50.0, &mut ms, &mut mt);
        assert_eq!(
            h.calls,
            vec![
                "coords 77 0.00,0.00,0.00".to_string(),
                "get_heading 77".to_string(),
                "get_heading 77".to_string()
            ]
        );
        assert!(!rm.face_turning);

        let mut h = Mock {
            heading: 0.05,
            ..Default::default()
        };
        let mut rm = remote();
        rm.face_turning = true;
        foot_aim_face(&mut h, K_MIRROR_ID, &mut rm, &cfg(), &p, 1500, 50.0, &mut ms, &mut mt);
        assert!(rm.face_turning);
        assert!(h.calls.iter().any(|c| c.starts_with("heading 77")));
    }

    #[test]
    fn moving_paused_and_disabled_aim_face_skip_turn() {
        let p = pose([0.6, 0.0, 0.0]);
        let mut h = Mock {
            heading: 1.0,
            ..Default::default()
        };
        let mut rm = remote();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_aim_face(&mut h, 9, &mut rm, &cfg(), &p, 1500, 50.0, &mut ms, &mut mt);
        assert_eq!(h.calls, vec!["coords 77 0.00,0.00,0.00"]);
        assert!(!rm.face_turning);

        let p_still = pose([0.0; 3]);
        let mut h = Mock {
            heading: 1.0,
            ..Default::default()
        };
        let mut rm = remote();
        rm.last_jump = 1300;
        let mut c = cfg();
        c.jump_turn_pause_ms = 300;
        foot_aim_face(&mut h, 9, &mut rm, &c, &p_still, 1500, 50.0, &mut ms, &mut mt);
        assert_eq!(h.calls, vec!["coords 77 0.00,0.00,0.00"]);
        assert!(!rm.face_turning);
        h.calls.clear();
        foot_aim_face(&mut h, 9, &mut rm, &c, &p_still, 1600, 50.0, &mut ms, &mut mt);
        assert!(h.calls.iter().any(|x| x.starts_with("heading 77")));

        let mut h = Mock {
            heading: 1.0,
            ..Default::default()
        };
        let mut rm = remote();
        let mut c = cfg();
        c.aim_face = false;
        foot_aim_face(&mut h, 9, &mut rm, &c, &p_still, 1500, 50.0, &mut ms, &mut mt);
        assert_eq!(h.calls, vec!["coords 77 0.00,0.00,0.00"]);
        assert!(!rm.face_turning);

        let mut h = Mock {
            heading: 1.0,
            ..Default::default()
        };
        let mut rm = remote();
        let mut c = cfg();
        c.jump_turn_pause_ms = 0;
        rm.last_jump = 1400;
        foot_aim_face(&mut h, 9, &mut rm, &c, &p_still, 1500, 50.0, &mut ms, &mut mt);
        assert!(h.calls.iter().any(|x| x.starts_with("heading 77")));
    }

    #[test]
    fn observe_player_and_mirror_stats_wrap_over_half_turn() {
        let p = pose([0.0; 3]);
        let mut h = Mock {
            heading: 4.0,
            ..Default::default()
        };
        let mut rm = remote();
        rm.aiming = false;
        rm.aim_at_when = 1300;
        let mut c = cfg();
        c.aim_face = false;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_aim_face(&mut h, 9, &mut rm, &c, &p, 1500, 50.0, &mut ms, &mut mt);
        assert_eq!(ms.aim_n, 0);
        assert_eq!(mt.aim_n, 0);
        assert!(!h.calls.iter().any(|x| x.starts_with("get_heading")));

        c.observe = true;
        foot_aim_face(&mut h, 9, &mut rm, &c, &p, 1500, 50.0, &mut ms, &mut mt);
        let expect = 360.0f64 - ((4.0f32 * 57.29578 + 720.0) % 360.0) as f64;
        assert_eq!(ms.aim_n, 1);
        assert_eq!(mt.aim_n, 1);
        assert!((ms.aim_err_sum - expect).abs() < 1e-4, "{}", ms.aim_err_sum);

        let mut ms2 = MirrorStats::default();
        let mut mt2 = MirrorStats::default();
        rm.kind = ENTITY_PED;
        foot_aim_face(&mut h, 9, &mut rm, &c, &p, 1500, 50.0, &mut ms2, &mut mt2);
        assert_eq!(ms2.aim_n, 0);
        assert_eq!(mt2.aim_n, 0);

        rm.kind = ENTITY_PLAYER;
        foot_aim_face(&mut h, K_MIRROR_ID, &mut rm, &cfg_no_face(), &p, 1500, 50.0, &mut ms2, &mut mt2);
        assert_eq!(ms2.aim_n, 1);
        assert_eq!(mt2.aim_n, 1);
        assert!((ms2.aim_err_sum - expect).abs() < 1e-4);
    }

    fn cfg_no_face() -> AimFaceCfg {
        let mut c = cfg();
        c.aim_face = false;
        c
    }
}
