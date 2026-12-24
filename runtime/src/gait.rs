pub const STILL: u8 = 0;
pub const WALK: u8 = 1;
pub const RUN: u8 = 2;
pub const SPRINT: u8 = 3;

pub const K_SPRINT_MPS: f32 = 4.8;
pub const K_SPRINT_HELD_MPS: f32 = 3.0;
pub const K_RUN_MPS: f32 = 2.4;
pub const K_HORIZON_S: f32 = 8.0;
pub const K_MIN_HORIZON_M: f32 = 8.0;
pub const K_RENEW_PART: f32 = 0.4;
pub const K_START_SHARE: f32 = 0.6;
pub const K_START_RUN_MPS: f32 = 1.9;
pub const K_WALK_START: f32 = 0.9;
pub const K_BRISK_START: f32 = 1.6;
pub const K_BRISK_MPS: f32 = 1.0;
pub const K_STOOD_MPS: f32 = 0.15;
pub const K_FIRST_POSES_MS: u64 = 300;
pub const K_CATCH_FROM_M: f32 = 0.6;
pub const K_WALK_CATCH_FAR: f32 = 1.5;
pub const K_SET_OFF_MS: u64 = 1300;
pub const K_DEAD_ORDER_MS: u64 = 600;
pub const K_RUN_ORDER: f32 = 1.55;
pub const K_STRIDE_MS: i32 = 130;
pub const K_BEFORE_MS: i32 = 450;
pub const K_DROP_MPS: f32 = 0.8;
pub const K_HARD_DROP: f32 = 0.6;
pub const K_WALK_BRAKE_MPS: f32 = 1.0;
pub const K_RUN_BRAKE_MPS: f32 = 2.4;
pub const K_PLACE_AHEAD_MAX_M: f32 = 3.0;
pub const K_STANDING_JUMP_DELAY_MS: u32 = 120;
pub const K_RUN_JUMP_RISE_M: f32 = 0.02;
pub const K_RUN_JUMP_WAIT_MS: u64 = 450;
pub const K_RUN_JUMP_STALE_MS: u64 = K_RUN_JUMP_WAIT_MS + 200;
pub const K_STANDING_JUMP_LIFT_MS: u64 = 80;
pub const K_STANDING_JUMP_MAX_MS: u64 = 1400;

pub fn from_input(said: u8, speed_mps: f32, sprint_held: bool, input_gait: bool) -> u8 {
    if !input_gait || speed_mps < 0.5 {
        return said;
    }
    let mut g = said;
    if speed_mps > K_SPRINT_MPS || (sprint_held && speed_mps > K_SPRINT_HELD_MPS) {
        g = SPRINT;
    } else if speed_mps > K_RUN_MPS && g < RUN {
        g = RUN;
    }
    if g > said {
        g
    } else {
        said
    }
}

pub fn horizon(speed_mps: f32, run_horizon: bool) -> f32 {
    if run_horizon {
        K_MIN_HORIZON_M.max(K_HORIZON_S * speed_mps)
    } else {
        K_MIN_HORIZON_M.max(2.0 * speed_mps)
    }
}

pub fn renew_when_left(horizon_m: f32, run_horizon: bool) -> f32 {
    if run_horizon {
        K_RENEW_PART * horizon_m
    } else {
        4.0
    }
}

pub fn blend_for(speed_mps: f32) -> f32 {
    const MPS: [f32; 14] = [1.9, 2.1, 2.3, 2.7, 3.4, 4.4, 4.75, 5.05, 5.4, 5.7, 6.1, 6.45, 6.9, 7.2];
    const BLEND: [f32; 14] = [1.0, 1.2, 1.4, 1.55, 1.7, 1.8, 1.85, 1.9, 1.95, 2.0, 2.25, 2.5, 2.75, 3.0];
    if !(speed_mps > 0.05) {
        return 0.0;
    }
    if speed_mps <= MPS[0] {
        return (speed_mps / MPS[0]).max(0.3);
    }
    for i in 1..MPS.len() {
        if speed_mps <= MPS[i] {
            return BLEND[i - 1] + (BLEND[i] - BLEND[i - 1]) * (speed_mps - MPS[i - 1]) / (MPS[i] - MPS[i - 1]);
        }
    }
    3.0
}

pub fn starts_running(own_mps: f32, drawn_mps: f32, newest_mps: f32, newest_gait: u8) -> bool {
    own_mps < K_START_SHARE * drawn_mps.max(0.5) && (newest_gait >= RUN || newest_mps > K_START_RUN_MPS)
}

pub fn walk_start_blend(newest_mps: f32) -> f32 {
    if newest_mps > K_BRISK_MPS {
        K_BRISK_START
    } else {
        K_WALK_START
    }
}

pub fn own_along(own: [f32; 2], way: [f32; 2]) -> f32 {
    let l = (way[0] * way[0] + way[1] * way[1]).sqrt();
    if l > 0.05 {
        (0.0f32).max((own[0] * way[0] + own[1] * way[1]) / l)
    } else {
        (own[0] * own[0] + own[1] * own[1]).sqrt()
    }
}

pub fn too_soon_to_tell(newest_mps: f32, since_stood_ms: u64, starts_run: bool) -> bool {
    !starts_run && newest_mps > K_STOOD_MPS && newest_mps <= K_BRISK_MPS && since_stood_ms < K_FIRST_POSES_MS
}

pub fn walk_start(blend: f32, own_mps: f32, drawn_mps: f32, newest_mps: f32) -> f32 {
    if drawn_mps > 0.3 && own_mps < K_START_SHARE * drawn_mps {
        blend.max(walk_start_blend(newest_mps))
    } else {
        blend
    }
}

pub fn catch_pace(mps: f32, behind_m: f32) -> f32 {
    mps + 0.6 * behind_m
        + if mps > K_RUN_MPS {
            0.8 * (behind_m - K_CATCH_FROM_M).max(0.0)
        } else {
            0.0
        }
}

pub fn walk_cap(mps: f32, behind_m: f32, walk_catchup: f32) -> f32 {
    mps * if behind_m > K_CATCH_FROM_M { walk_catchup.max(K_WALK_CATCH_FAR) } else { walk_catchup }
}

pub fn leaves(own_mps: f32, drawn_mps: f32, newest_mps: f32) -> bool {
    own_mps < 0.3 && drawn_mps <= 0.5 && newest_mps > 0.5 && newest_mps > drawn_mps + 0.1
}

pub fn eases_in_place(drawn_mps: f32, newest_mps: f32) -> bool {
    drawn_mps <= 0.05 && newest_mps <= 0.05
}

pub fn order_dead(own_mps: f32, since_ms: u64, starting: bool) -> bool {
    own_mps < 0.3 && since_ms > if starting { K_SET_OFF_MS } else { K_DEAD_ORDER_MS }
}

pub fn go_to_repeats(since_ms: u64, moved_goal_m: f32) -> bool {
    since_ms < K_SET_OFF_MS && moved_goal_m < 0.3
}

pub fn order_pace(blend: f32, gait: u8, starting: bool) -> f32 {
    if starting {
        3.0
    } else if gait >= RUN {
        K_RUN_ORDER.max(blend)
    } else {
        blend
    }
}

pub fn order_too_slow(ordered: f32, wanted: f32) -> bool {
    ordered >= 0.0 && ordered < K_RUN_ORDER && wanted - ordered > 0.5
}

pub fn order_speed(speed: f32, gait: u8) -> f32 {
    if gait == RUN {
        speed.max(4.0)
    } else if gait == SPRINT {
        speed.max(6.5)
    } else {
        speed
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Peaks {
    pub recent: f32,
    pub before: f32,
}

impl Peaks {
    pub fn add(&mut self, ago_ms: i32, mps: f32) {
        if !(0..=K_BEFORE_MS).contains(&ago_ms) {
            return;
        }
        let top = if ago_ms <= K_STRIDE_MS { &mut self.recent } else { &mut self.before };
        *top = top.max(mps);
    }
}

pub fn slows_down(p: &Peaks, newest_mps: f32) -> bool {
    p.before - p.recent > K_DROP_MPS || newest_mps < K_HARD_DROP * p.before
}

pub fn eased_pace(pace_mps: f32, drawn_mps: f32, newest_mps: f32) -> f32 {
    pace_mps.min(newest_mps.max(0.6 * drawn_mps))
}

pub fn letting_go(newest_gait: u8, newest_mps: f32, brake_mps2: f32, slows_down: bool) -> bool {
    newest_mps < 0.3 || newest_gait == STILL || (brake_mps2 > 3.0 && slows_down)
}

pub fn brake_path(mps: f32) -> f32 {
    0.08 * mps * mps
}

pub fn brake_now(own_mps: f32, way_m: f32, released: bool) -> bool {
    if own_mps > K_RUN_BRAKE_MPS {
        way_m <= brake_path(own_mps) + 0.1 * own_mps
    } else {
        released && own_mps > K_WALK_BRAKE_MPS
    }
}

pub fn goes_on(newest_mps: f32, slowest_mps: f32, newest_gait: u8, slows_mps2: f32) -> bool {
    newest_mps > slowest_mps + 0.8 || (newest_gait != STILL && newest_mps > K_BRISK_MPS && slows_mps2 < 1.0)
}

pub fn places_at_newest(drawn_mps: f32, newest_mps: f32, apart_m: f32) -> bool {
    drawn_mps > K_RUN_MPS && newest_mps > K_RUN_MPS && apart_m <= K_PLACE_AHEAD_MAX_M
}

pub fn standing_jump_vz(height_error: f32, sender_vz: f32) -> f32 {
    if !height_error.is_finite() || !sender_vz.is_finite() {
        return 0.0;
    }
    let correction = (height_error * 10.0).clamp(-3.5, 3.5);
    (sender_vz + correction).clamp(-8.0, 5.0)
}

pub fn standing_jump_gain(distance: f32) -> f32 {
    if distance > 0.15 {
        1.5 / distance
    } else {
        10.0
    }
}

pub fn run_jump_stale(since_ms: u64) -> bool {
    since_ms > K_RUN_JUMP_STALE_MS
}

pub fn run_jump_due(rise_m: f32, since_ms: u64) -> bool {
    rise_m > K_RUN_JUMP_RISE_M || since_ms >= K_RUN_JUMP_WAIT_MS
}

pub fn standing_jump_lifts(since_anim_ms: u64) -> bool {
    since_anim_ms >= K_STANDING_JUMP_LIFT_MS
}

pub fn standing_jump_held(animated: bool, landed: bool, sender_mps: f32, since_jump_ms: u64) -> bool {
    animated && !landed && sender_mps < 0.5 && since_jump_ms < K_STANDING_JUMP_MAX_MS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turns;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn jump_rules() {
        assert!(!standing_jump_lifts(0) && !standing_jump_lifts(79) && standing_jump_lifts(80));
        assert!(standing_jump_held(true, false, 0.0, 900) && standing_jump_held(true, false, 0.0, 1399));
        assert!(!standing_jump_held(true, true, 0.0, 900) && !standing_jump_held(false, false, 0.0, 900));
        assert!(!standing_jump_held(true, false, 1.5, 900) && !standing_jump_held(true, false, 0.0, 1400));
        assert!(!run_jump_due(0.0, 0) && !run_jump_due(0.02, 449));
        assert!(run_jump_due(0.021, 0) && run_jump_due(-0.5, 450));
        assert!(!run_jump_stale(500) && run_jump_stale(700));
        assert_eq!(standing_jump_gain(0.0), 10.0);
        assert_eq!(standing_jump_gain(3.0) * 3.0, 1.5);
        assert!(standing_jump_vz(0.25, -0.4) > 0.0);
        assert_eq!(standing_jump_vz(0.0, 0.0), 0.0);
        assert!(standing_jump_vz(-0.2, -1.0) < -1.0);
        assert_eq!(standing_jump_vz(10.0, 10.0), 5.0);
        assert_eq!(standing_jump_vz(-10.0, -10.0), -8.0);
    }

    #[test]
    fn gait_from_buttons_and_speed_never_lowers() {
        assert_eq!(from_input(RUN, 5.4, false, true), SPRINT);
        assert_eq!(from_input(RUN, 3.9, true, true), SPRINT);
        assert_eq!(from_input(RUN, 3.9, false, true), RUN);
        assert_eq!(from_input(WALK, 1.5, true, true), WALK);
        assert_eq!(from_input(WALK, 3.0, false, true), RUN);
        assert_eq!(from_input(SPRINT, 2.0, false, true), SPRINT);
        assert_eq!(from_input(STILL, 0.2, true, true), STILL);
        assert_eq!(from_input(RUN, 5.4, true, false), RUN);
    }

    #[test]
    fn horizon_and_renewal_pace() {
        assert_eq!(horizon(5.5, true), 44.0);
        assert_eq!(horizon(0.8, true), K_MIN_HORIZON_M);
        assert!(horizon(5.5, true) - 2.0 * 3.0 * 5.5 > 2.0);
        assert_eq!(horizon(5.5, false), 11.0);
        assert!(renew_when_left(16.5, true) > 6.5 && renew_when_left(16.5, true) < 6.7);
        assert_eq!(renew_when_left(16.5, false), 4.0);
        let h = horizon(5.5, true);
        let s = (h - renew_when_left(h, true)) / 5.5;
        assert!(s > 1.7);
        let h0 = horizon(5.5, false);
        let s0 = (h0 - renew_when_left(h0, false)) / 5.5;
        assert!(s > s0);
    }

    #[test]
    fn blend_curve_is_monotonic_and_bounded() {
        assert!(blend_for(5.0) > 1.85 && blend_for(5.0) < 1.95);
        assert!(blend_for(5.55) > 1.95 && blend_for(5.55) < 2.0);
        assert_eq!(blend_for(7.2), 3.0);
        assert_eq!(blend_for(9.0), 3.0);
        assert_eq!(blend_for(0.0), 0.0);
        assert_eq!(blend_for(0.2), 0.3);
        assert_eq!(blend_for(f32::NAN), 0.0);
        let mut v = 0.6f32;
        while v < 7.2 {
            assert!(blend_for(v + 0.05) > blend_for(v));
            v += 0.05;
        }
    }

    #[test]
    fn order_and_start_rules() {
        assert_eq!(order_pace(0.5, WALK, true), 3.0);
        assert_eq!(order_pace(0.5, SPRINT, true), 3.0);
        assert_eq!(order_pace(1.9, SPRINT, false), 1.9);
        assert_eq!(order_pace(0.5, RUN, false), K_RUN_ORDER);
        assert!(starts_running(0.0, 0.3, 0.7, RUN));
        assert!(starts_running(0.0, 0.8, 2.4, WALK));
        assert!(!starts_running(0.0, 1.4, 1.4, WALK));
        assert!(!starts_running(4.8, 5.0, 5.0, SPRINT));
        assert!(catch_pace(5.0, 0.5) < 5.4 && catch_pace(5.0, 2.0) > 7.2);
        assert!(walk_cap(1.4, 0.3, 1.25) < 1.8 && walk_cap(1.4, 1.0, 1.25) > 2.0);
        assert!(leaves(0.0, 0.2, 0.7) && !leaves(0.0, 0.4, 0.2) && !leaves(1.4, 0.4, 0.9));
        assert!(eases_in_place(0.0, 0.0) && !eases_in_place(0.0, 0.4) && !eases_in_place(0.2, 0.0));
        assert!(order_dead(0.0, 1400, true) && !order_dead(0.0, 700, true));
        assert!(order_dead(0.0, 700, false) && !order_dead(1.0, 5000, false));
        assert!(go_to_repeats(200, 0.05) && !go_to_repeats(200, 1.0) && !go_to_repeats(1400, 0.05));
        assert_eq!(walk_start(0.35, 0.0, 0.5, 0.8), K_WALK_START);
        assert_eq!(walk_start(0.7, 1.3, 1.4, 1.4), 0.7);
        assert_eq!(walk_start(0.57, 0.0, 1.1, 1.3), K_BRISK_START);
        assert_eq!(walk_start(0.3, 0.0, 0.1, 0.1), 0.3);
        assert_eq!(walk_start(0.35, 0.0, 0.5, 1.2), K_BRISK_START);
        assert!(K_BRISK_START >= K_RUN_ORDER && walk_start_blend(0.8) == K_WALK_START);
        assert!(too_soon_to_tell(0.6, 100, false) && !too_soon_to_tell(1.1, 100, false));
        assert!(!too_soon_to_tell(0.6, 100, true));
        assert!(!too_soon_to_tell(0.6, 300, false) && !too_soon_to_tell(0.0, 0, false));
        assert!(order_too_slow(0.6, 1.9) && !order_too_slow(1.9, 3.0) && !order_too_slow(-1.0, 3.0));
        assert_eq!(order_pace(0.8, WALK, false), 0.8);
        assert_eq!(order_speed(0.8, RUN), 4.0);
        assert_eq!(order_speed(0.8, SPRINT), 6.5);
        assert_eq!(order_speed(7.0, SPRINT), 7.0);
    }

    #[test]
    fn letting_go_and_braking_rules() {
        assert!(letting_go(STILL, 3.8, 0.0, false));
        assert!(letting_go(RUN, 4.0, 6.0, true));
        assert!(!letting_go(RUN, 5.0, 0.0, false));
        let goes = |v: &[f32]| {
            let mut p = Peaks::default();
            let mut ago = (v.len() as i32 - 1) * 60;
            for &s in v {
                p.add(ago, s);
                ago -= 60;
            }
            let last = v[v.len() - 1];
            letting_go(RUN, last, (v[v.len() - 3] - last) / 0.12, slows_down(&p, last))
        };
        assert!(!goes(&[3.8, 3.9, 3.8, 3.9, 3.0]));
        assert!(!goes(&[3.9, 3.8, 3.9, 3.0, 3.3]));
        assert!(!goes(&[5.6, 6.1, 5.4, 5.1, 5.7, 5.2]));
        assert!(goes(&[5.5, 5.5, 5.5, 5.3, 4.9, 4.6, 4.2, 3.9]));
        assert!(goes(&[5.5, 5.5, 5.5, 3.2]));
        assert_eq!(eased_pace(7.0, 5.0, 4.6), 4.6);
        assert_eq!(eased_pace(4.0, 5.0, 4.6), 4.0);
        assert_eq!(eased_pace(7.0, 5.0, 1.0), 3.0);
        assert!(letting_go(RUN, 0.2, 0.0, false));
        assert!(places_at_newest(5.5, 5.4, 1.4));
        assert!(!places_at_newest(5.5, 1.0, 1.0));
        assert!(!places_at_newest(1.4, 1.4, 0.3));
        assert!(!places_at_newest(5.5, 5.5, 9.0));
        assert!(!brake_now(5.0, 3.0, true) && brake_now(5.0, 2.4, true) && brake_now(5.0, 2.4, false));
        assert!(!goes_on(4.0, 3.6, RUN, 5.0) && goes_on(4.0, 3.0, RUN, 0.0));
        assert!(goes_on(1.75, 1.75, WALK, 0.2) && !goes_on(2.5, 2.5, WALK, 5.0));
        assert!(!goes_on(1.75, 1.75, STILL, 0.2));
        assert!(brake_now(1.7, 0.9, true) && !brake_now(0.8, 0.1, true));
        assert!(!brake_now(2.2, 0.1, false));
    }

    #[test]
    fn own_along_and_turns_rules() {
        let back = [0.0f32, -1.0];
        let with = [0.0f32, 1.0];
        let still = [0.0f32, 0.0];
        let north = [0.0f32, 3.4];
        assert_eq!(own_along(back, north), 0.0);
        assert_eq!(own_along(with, north), 1.0);
        assert_eq!(own_along(back, still), 1.0);
        assert_eq!(walk_start(0.57, own_along(back, north), 1.1, 1.3), K_BRISK_START);
        use turns::*;
        let north = [0.0f32, 1.4];
        let south = [0.0f32, -1.4];
        let east = [1.4f32, 0.0];
        let slight = [0.2f32, 1.4];
        let up = [0.0f32, 1.0];
        let none = [0.0f32, 0.0];
        let bad = [f32::NAN, f32::NAN];
        assert!(newest_leads(north, south) && newest_leads(north, east) && !newest_leads(north, slight));
        assert!(!newest_leads(north, none) && !newest_leads(none, south) && !newest_leads(north, bad));
        assert!(leaves_order(up, south, 60) && leaves_order(up, east, 200) && !leaves_order(up, slight, 200));
        assert!(!leaves_order(up, south, 59) && !leaves_order(up, none, 200) && !leaves_order(up, bad, 200));
        let on = way_to(none, north);
        assert!(near(on.mps, 1.4) && near(on.dir[1], 1.0) && !on.bends);
        let right = [1.0f32, 0.0];
        let behind = [0.0f32, 1.0];
        let ahead = [0.0f32, -5.0];
        let far_off = [30.0f32, 0.0];
        let side = way_to(right, north);
        assert!(side.bends && side.dir[0] > 0.3 && side.dir[1] > 0.8 && side.mps > 1.4);
        assert!(!way_to(behind, north).bends && near(way_to(behind, north).mps, 2.0));
        assert!(near(way_to(far_off, north).mps, K_WALK_CATCH_FAR * 1.4));
        let w = way_to(ahead, north);
        assert!(near((w.dir[0] * w.dir[0] + w.dir[1] * w.dir[1]).sqrt(), 1.0));
        let level = [0.0f32, -1.4 / K_CLOSE_GAIN];
        assert!(near(way_to(level, north).dir[1], 1.0) && near(way_to(level, north).mps, K_SLOWEST * 1.4));
        assert_eq!(way_to(right, none).mps, 0.0);
        assert_eq!(way_to(right, bad).mps, 0.0);
        assert!(!way_to(bad, north).bends);
        let before = [0.0f32, 1.2];
        let past = [0.0f32, -0.3];
        assert!(short_of_corner(up, before, south, 1.4));
        assert!(!short_of_corner(up, past, south, 1.4));
        assert!(!short_of_corner(up, before, north, 1.4));
        assert!(!short_of_corner(up, before, south, 0.0));
        assert!(!short_of_corner(up, before, none, 1.4));
        assert!(near(walk_limit(1.4, 0.0), 1.4));
        assert!(walk_limit(1.4, 1.0) > 2.3 && walk_limit(1.4, 9.0) < 3.5);
        assert!(near(walk_limit(1.4, -9.0), K_SLOWEST * 1.4));
        assert!(near(slow_to(3.5, 1.4, false), 0.4) && slow_to(1.6, 1.4, false) == 1.0);
        assert_eq!(slow_to(3.5, 1.4, true), 1.0);
        assert_eq!(slow_to(0.0, 1.4, false), 1.0);
        assert_eq!(slow_to(f32::NAN, 1.4, false), 1.0);
        assert!(slow_to(3.5, 0.0, false) > 0.14);
    }
}
