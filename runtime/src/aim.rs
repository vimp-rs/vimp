pub const MODE_AIM: u32 = 0;
pub const MODE_FIRE: u32 = 1;
pub const SINGLE_SHOT: u32 = 0x5D60_E4E0;
pub const GUN_MUZZLE: u32 = 0x614C_6A44;
pub const FIRE_MS: i32 = 300;
pub const FIRE_HOLD_MS: u64 = 400;
pub const RETASK_TURN: f32 = 0.05;
pub const RETASK_EVERY_MS: u64 = 3000;
pub const RETASK_MIN_MS: u64 = 300;
pub const AIM_FRESH_MS: u64 = 1000;
pub const AIM_LINGER_MS: u64 = 600;
pub const SHOT_AIM_MS: u64 = 800;
pub const BLOCK_SIZE: usize = 0x70;

pub const RUN_STILL_MPS: f32 = 0.35;
pub const RUN_WALK_MPS: f32 = 2.4;
pub const RUN_MIN_MS: u64 = 100;
pub const RUN_AIM_TURN: f32 = 0.349_066;
pub const RUN_MOVE_COS: f32 = 0.906_308;

pub const RELOAD_CHECK_MS: u64 = 400;
pub const RELOAD_HOLD_MS: u64 = 2500;
pub const AIM_RELEASE_MS: u64 = 250;
pub const WEAPON_SETTLE_MS: u64 = 200;
pub const WEAPON_AIM_GRACE_MS: u64 = 500;
pub const WEAPON_AIM_BIT: u64 = 1u64 << 63;
pub const NO_SENT_WEAPON: u64 = u64::MAX;

pub fn params(block: &mut [u8; BLOCK_SIZE], mode: u32, at: &[f32; 3], duration_ms: i32, pattern: u32) {
    block.fill(0);
    block[0x00..0x04].copy_from_slice(&mode.to_le_bytes());
    for i in 0..3 {
        block[0x30 + 4 * i..0x34 + 4 * i].copy_from_slice(&at[i].to_le_bytes());
    }
    block[0x40..0x44].copy_from_slice(&duration_ms.to_le_bytes());
    block[0x44..0x48].copy_from_slice(&pattern.to_le_bytes());
    if mode == MODE_FIRE {
        block[0x4C] = 1;
        block[0x4D] = 1;
    }
    block[0x50..0x54].copy_from_slice(&1.0f32.to_le_bytes());
    block[0x5C..0x60].copy_from_slice(&1u32.to_le_bytes());
}

pub fn retask_due(
    was: &[f32; 3],
    at: &[f32; 3],
    from: &[f32; 3],
    since_ms: u64,
    turn_rad: f32,
    min_ms: u64,
) -> bool {
    if since_ms < min_ms {
        return false;
    }
    if since_ms >= RETASK_EVERY_MS {
        return true;
    }
    let mut a = [0.0f32; 3];
    let mut b = [0.0f32; 3];
    let mut la = 0.0f32;
    let mut lb = 0.0f32;
    let mut dot = 0.0f32;
    for i in 0..3 {
        a[i] = was[i] - from[i];
        b[i] = at[i] - from[i];
        la += a[i] * a[i];
        lb += b[i] * b[i];
        dot += a[i] * b[i];
    }
    la = la.sqrt();
    lb = lb.sqrt();
    if la < 0.01 || lb < 0.01 {
        return true;
    }
    let c = (dot / (la * lb)).clamp(-1.0, 1.0);
    c.acos() > turn_rad
}

pub fn retask_due_default(was: &[f32; 3], at: &[f32; 3], from: &[f32; 3], since_ms: u64) -> bool {
    retask_due(was, at, from, since_ms, RETASK_TURN, RETASK_MIN_MS)
}

pub fn move_class(speed_mps: f32) -> u8 {
    if speed_mps < RUN_STILL_MPS {
        0
    } else if speed_mps < RUN_WALK_MPS {
        1
    } else {
        2
    }
}

pub fn class_blend(cls: u8) -> f32 {
    match cls {
        0 => 0.0,
        1 => 1.0,
        _ => 2.0,
    }
}

pub fn held_blend(mbr: f32) -> f32 {
    if mbr < 0.0 {
        0.0
    } else if mbr > 2.0 {
        2.0
    } else {
        mbr
    }
}

pub fn run_order_due(cls: u8, last_cls: u8, cos_move: f32, end_near: bool, since_ms: u64) -> bool {
    if since_ms < RUN_MIN_MS {
        return false;
    }
    cls != last_cls || cos_move < RUN_MOVE_COS || end_near || since_ms > 2500
}

pub fn ahead_of(origin: &[f32; 3], to: &[f32; 3], back: f32, out: &mut [f32; 3]) {
    let d = [to[0] - origin[0], to[1] - origin[1], to[2] - origin[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    for i in 0..3 {
        out[i] = if l < 0.01 {
            origin[i]
        } else {
            origin[i] + d[i] / l * back
        };
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Input {
    pub armed: bool,
    pub aiming: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub shot_at: [f32; 3],
    pub shot_at_when: u64,
}

pub fn wants(inp: &Input, now: u64, at: &mut [f32; 3]) -> bool {
    if !inp.armed {
        return false;
    }
    let aim_limit = if inp.aiming { AIM_FRESH_MS } else { AIM_LINGER_MS };
    let aim_fresh = inp.aim_at_when != 0 && now.wrapping_sub(inp.aim_at_when) < aim_limit;
    let shot_fresh = inp.shot_at_when != 0 && now.wrapping_sub(inp.shot_at_when) < SHOT_AIM_MS;
    if !aim_fresh && !shot_fresh {
        return false;
    }
    let p = if aim_fresh && (!shot_fresh || inp.aim_at_when >= inp.shot_at_when) {
        &inp.aim_at
    } else {
        &inp.shot_at
    };
    at.copy_from_slice(p);
    at[0].is_finite() && at[1].is_finite() && at[2].is_finite()
}

pub fn input_from(
    armed: bool,
    aiming: bool,
    aim_at: &[f32; 3],
    aim_at_when: u64,
    shot_at: &[f32; 3],
    shot_at_when: u64,
    inp: &mut Input,
) {
    inp.armed = armed;
    inp.aiming = aiming;
    inp.aim_at_when = aim_at_when;
    inp.shot_at_when = shot_at_when;
    inp.aim_at = *aim_at;
    inp.shot_at = *shot_at;
}

pub fn resolved_at(
    inp: &Input,
    prev_at: &[f32; 3],
    prev_when: u64,
    now: u64,
    extrap_ms: i32,
    aim_every_ms: f64,
    origin: &[f32; 3],
    at: &mut [f32; 3],
) -> bool {
    if !wants(inp, now, at) {
        return false;
    }
    if extrap_ms <= 0 || !inp.aiming || prev_when == 0 || prev_when >= inp.aim_at_when {
        return true;
    }
    let received_gap = inp.aim_at_when.wrapping_sub(prev_when);
    if received_gap >= AIM_FRESH_MS || !aim_every_ms.is_finite() || aim_every_ms <= 0.0 {
        return true;
    }
    let dt = (received_gap as f64).max(aim_every_ms);
    let age = if now > inp.aim_at_when {
        (now - inp.aim_at_when) as f64
    } else {
        0.0
    };
    let t = 1.0f64.min((age.min(extrap_ms as f64)) / dt);
    if t <= 0.0 || (inp.shot_at_when != 0 && inp.aim_at_when < inp.shot_at_when) {
        return true;
    }
    let mut raw = [0.0f64; 3];
    let mut prev = [0.0f64; 3];
    let mut next = [0.0f64; 3];
    let mut point = [0.0f64; 3];
    for i in 0..3 {
        raw[i] = inp.aim_at[i] as f64 - origin[i] as f64;
        prev[i] = prev_at[i] as f64 - origin[i] as f64;
        point[i] = inp.aim_at[i] as f64
            + (inp.aim_at[i] as f64 - prev_at[i] as f64) * t;
        next[i] = point[i] - origin[i] as f64;
        if !point[i].is_finite() || point[i].abs() > f32::MAX as f64 {
            return true;
        }
    }
    let gradual = |ray: &[f64; 3]| {
        let mut dot = 0.0f64;
        let mut a2 = 0.0f64;
        let mut b2 = 0.0f64;
        for i in 0..3 {
            dot += raw[i] * ray[i];
            a2 += raw[i] * raw[i];
            b2 += ray[i] * ray[i];
        }
        let min_ray_squared = 0.0001f64;
        a2 > min_ray_squared
            && b2 > min_ray_squared
            && dot >= (RUN_AIM_TURN as f64).cos() * (a2 * b2).sqrt()
    };
    if gradual(&prev) && gradual(&next) {
        for i in 0..3 {
            at[i] = point[i] as f32;
        }
    }
    true
}

pub fn reload_holds(since_ms: u64, standing: bool, reloading: bool) -> bool {
    standing && since_ms < RELOAD_HOLD_MS && (since_ms < RELOAD_CHECK_MS || reloading)
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct State {
    pub on: bool,
    pub walking: bool,
    pub was: [f32; 3],
    pub given: u64,
    pub fired: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    AimStand,
    AimWalk,
    End,
}

pub fn decide(
    s: &mut State,
    want: bool,
    at: &[f32; 3],
    moving: bool,
    walk_order: bool,
    from: &[f32; 3],
    now: u64,
    aim_turn: f32,
    min_ms: u64,
) -> Action {
    if !want {
        if !s.on {
            return Action::None;
        }
        *s = State::default();
        return Action::End;
    }
    if s.fired != 0 {
        if now.wrapping_sub(s.fired) < FIRE_HOLD_MS {
            return Action::None;
        }
        s.fired = 0;
        s.given = 0;
    }
    let give = !s.on
        || s.walking != moving
        || s.given == 0
        || (moving && walk_order)
        || retask_due(&s.was, at, from, now.wrapping_sub(s.given), aim_turn, min_ms);
    if !give {
        return Action::None;
    }
    s.on = true;
    s.walking = moving;
    s.was = *at;
    s.given = now;
    if moving {
        Action::AimWalk
    } else {
        Action::AimStand
    }
}

pub fn decide_default(
    s: &mut State,
    want: bool,
    at: &[f32; 3],
    moving: bool,
    walk_order: bool,
    from: &[f32; 3],
    now: u64,
) -> Action {
    decide(s, want, at, moving, walk_order, from, now, RETASK_TURN, RETASK_MIN_MS)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct OwnAim {
    pub out: bool,
    pub raw: bool,
    pub last_on: u64,
    pub blips: u32,
}

impl OwnAim {
    pub fn step(&mut self, now_raw: bool, now: u64) -> bool {
        if now_raw {
            if self.out && !self.raw {
                self.blips += 1;
            }
            self.last_on = now;
            self.out = true;
        } else if self.out && now.wrapping_sub(self.last_on) >= AIM_RELEASE_MS {
            self.out = false;
        }
        self.raw = now_raw;
        self.out
    }

    pub fn drop(&mut self) {
        self.out = false;
        self.raw = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponUpdate {
    pub send: bool,
    pub packed: u64,
}

pub fn weapon_update(
    confirmed: bool,
    recent: bool,
    held: u64,
    aiming: bool,
    aim_due: bool,
    last_sent: u64,
) -> WeaponUpdate {
    if confirmed {
        let packed = (held & !WEAPON_AIM_BIT) | if aiming { WEAPON_AIM_BIT } else { 0 };
        return WeaponUpdate {
            send: packed != last_sent || (aiming && aim_due),
            packed,
        };
    }
    if last_sent != NO_SENT_WEAPON
        && (last_sent & WEAPON_AIM_BIT) != 0
        && (!aiming || !recent)
    {
        return WeaponUpdate {
            send: true,
            packed: last_sent & !WEAPON_AIM_BIT,
        };
    }
    WeaponUpdate {
        send: false,
        packed: last_sent,
    }
}

#[derive(Debug, Clone, Default)]
pub struct OwnWeapon {
    pub out: u64,
    pub cand: u64,
    pub since: u64,
    pub flips: u32,
}

impl OwnWeapon {
    pub fn unknown(&mut self) {
        self.cand = self.out;
    }

    pub fn step(&mut self, raw: u64, now: u64) -> u64 {
        if raw == self.out {
            if self.cand != self.out {
                self.flips += 1;
            }
            self.cand = self.out;
            return self.out;
        }
        if raw != self.cand {
            if self.cand != self.out {
                self.flips += 1;
            }
            self.cand = raw;
            self.since = now;
        }
        if now.wrapping_sub(self.since) >= WEAPON_SETTLE_MS {
            self.out = self.cand;
        }
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reloadsync;

    fn u32_at(b: &[u8; BLOCK_SIZE], off: usize) -> u32 {
        u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn f32_at(b: &[u8; BLOCK_SIZE], off: usize) -> f32 {
        f32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    #[test]
    fn weapon_task_block_layout() {
        let mut b = [0u8; BLOCK_SIZE];
        let at = [1.5f32, -2.0, 3.25];
        params(&mut b, MODE_AIM, &at, -1, 0);
        assert_eq!(u32_at(&b, 0x00), 0);
        assert_eq!(f32_at(&b, 0x30), 1.5);
        assert_eq!(f32_at(&b, 0x34), -2.0);
        assert_eq!(f32_at(&b, 0x38), 3.25);
        assert_eq!(u32_at(&b, 0x40) as i32, -1);
        assert_eq!(u32_at(&b, 0x44), 0);
        assert_eq!(f32_at(&b, 0x50), 1.0);
        assert_eq!(u32_at(&b, 0x5C), 1);
        assert_eq!(b[0x4C], 0);
        assert_eq!(b[0x4D], 0);
        assert_eq!(b[0x58], 0);
        params(&mut b, MODE_FIRE, &at, FIRE_MS, SINGLE_SHOT);
        assert_eq!(u32_at(&b, 0x00), 1);
        assert_eq!(u32_at(&b, 0x40), 300);
        assert_eq!(u32_at(&b, 0x44), 0x5D60_E4E0);
        assert_eq!(b[0x4C], 1);
        assert_eq!(b[0x4D], 1);
    }

    #[test]
    fn retask_turn_and_interval_rules() {
        let from = [0.0f32, 0.0, 0.0];
        let at = [60.0f32, 0.0, 0.0];
        let a2 = [60.0f32, 2.0, 0.0];
        let a4 = [60.0f32, 4.0, 0.0];
        assert!(!retask_due_default(&at, &a4, &from, 100));
        assert!(!retask_due_default(&at, &a2, &from, 500));
        assert!(retask_due_default(&at, &a4, &from, 500));
        assert!(retask_due_default(&at, &at, &from, RETASK_EVERY_MS));
    }

    #[test]
    fn ahead_of_steps_forward_or_stays_when_target_is_here() {
        let o = [0.0f32, 0.0, 1.0];
        let to = [10.0f32, 0.0, 1.0];
        let mut out = [0.0f32; 3];
        ahead_of(&o, &to, 0.3, &mut out);
        assert!((out[0] - 0.3).abs() < 1e-5);
        assert_eq!(out[1], 0.0);
        assert_eq!(out[2], 1.0);
        ahead_of(&o, &o, 0.3, &mut out);
        assert_eq!(out[0], 0.0);
        assert_eq!(out[2], 1.0);
    }

    #[test]
    fn wants_weapon_up_fresh_linger_shot_and_armed() {
        let mut inp = Input::default();
        let mut at = [0.0f32; 3];
        inp.armed = true;
        assert!(!wants(&inp, 5000, &mut at));
        inp.aiming = true;
        assert!(!wants(&inp, 5000, &mut at));
        inp.aim_at[0] = 7.0;
        inp.aim_at_when = 4800;
        assert!(wants(&inp, 5000, &mut at));
        assert_eq!(at[0], 7.0);
        assert!(!wants(&inp, 6000, &mut at));
        inp.aiming = false;
        assert!(wants(&inp, 5000, &mut at));
        assert_eq!(at[0], 7.0);
        assert!(!wants(&inp, 5500, &mut at));
        inp.shot_at[0] = 9.0;
        inp.shot_at_when = 4900;
        assert!(wants(&inp, 5000, &mut at));
        assert_eq!(at[0], 9.0);
        assert!(!wants(&inp, 5800, &mut at));
        inp.aiming = true;
        inp.aim_at_when = 4950;
        assert!(wants(&inp, 5000, &mut at));
        assert_eq!(at[0], 7.0);
        inp.armed = false;
        assert!(!wants(&inp, 5000, &mut at));
    }

    #[test]
    fn resolved_at_extrapolation_and_safety_guards() {
        let mut inp = Input::default();
        let mut at = [0.0f32; 3];
        let mut prev = [0.0f32; 3];
        inp.armed = true;
        inp.aiming = true;
        inp.aim_at[0] = 10.0;
        inp.aim_at[1] = 0.0;
        inp.aim_at_when = 1000;
        prev.copy_from_slice(&inp.aim_at);
        prev[0] = 0.0;
        let prev_when = 800;
        let origin = [-10.0f32, 0.0, 0.0];
        assert!(resolved_at(&inp, &prev, prev_when, 1100, 80, 100.0, &origin, &mut at));
        assert!((at[0] - 14.0).abs() < 1e-4);
        assert!(resolved_at(&inp, &prev, prev_when, 1100, 0, 100.0, &origin, &mut at));
        assert_eq!(at[0], 10.0);
        inp.aiming = false;
        assert!(resolved_at(&inp, &prev, prev_when, 1100, 80, 100.0, &origin, &mut at));
        assert_eq!(at[0], 10.0);
    }

    #[test]
    fn resolved_at_bunched_stale_reversal_behind_and_newer_shot() {
        let mut inp = Input::default();
        inp.armed = true;
        inp.aiming = true;
        inp.aim_at[0] = 100.0;
        inp.aim_at_when = 1100;
        let origin = [0.0f32, 0.0, 0.0];
        let prior = [100.0f32, -10.0, 0.0];
        let mut at = [0.0f32; 3];
        assert!(resolved_at(&inp, &prior, 1075, 1180, 80, 100.0, &origin, &mut at));
        assert!((at[1] - 8.0).abs() < 1e-4);
        assert!(resolved_at(&inp, &prior, 1075, 1400, 250, 100.0, &origin, &mut at));
        assert_eq!(at[1], 10.0);
        assert!(resolved_at(&inp, &prior, 1, 1180, 80, 100.0, &origin, &mut at));
        assert_eq!(at[1], 0.0);
        let reversal = [-100.0f32, 5.0, 0.0];
        assert!(resolved_at(&inp, &reversal, 1000, 1180, 80, 100.0, &origin, &mut at));
        assert_eq!(at[0], 100.0);
        assert_eq!(at[1], 0.0);
        inp.aim_at[0] = 10.0;
        let long_ray = [100.0f32, 20.0, 0.0];
        assert!(resolved_at(&inp, &long_ray, 1000, 1180, 80, 100.0, &origin, &mut at));
        assert_eq!(at[0], 10.0);
        assert_eq!(at[1], 0.0);
        inp.shot_at[0] = 22.0;
        inp.shot_at_when = 1150;
        assert!(resolved_at(&inp, &prior, 1075, 1180, 80, 100.0, &origin, &mut at));
        assert_eq!(at[0], 22.0);
    }

    #[test]
    fn decide_frame_transitions_and_fire_hold() {
        let mut s = State::default();
        let from = [0.0f32, 0.0, 0.0];
        let at = [20.0f32, 0.0, 1.0];
        let turned = [20.0f32, 5.0, 1.0];
        assert_eq!(decide_default(&mut s, false, &at, false, false, &from, 1000), Action::None);
        assert_eq!(decide_default(&mut s, true, &at, false, false, &from, 1000), Action::AimStand);
        assert!(s.on);
        assert!(!s.walking);
        assert_eq!(decide_default(&mut s, true, &at, false, false, &from, 1016), Action::None);
        assert_eq!(decide_default(&mut s, true, &turned, false, false, &from, 1100), Action::None);
        assert_eq!(decide_default(&mut s, true, &turned, false, false, &from, 1400), Action::AimStand);
        assert_eq!(decide_default(&mut s, true, &turned, false, false, &from, 4400), Action::AimStand);
        assert_eq!(decide_default(&mut s, true, &turned, true, false, &from, 4416), Action::AimWalk);
        assert!(s.walking);
        assert_eq!(decide_default(&mut s, true, &turned, true, false, &from, 4432), Action::None);
        assert_eq!(decide_default(&mut s, true, &turned, true, true, &from, 4448), Action::AimWalk);
        assert_eq!(decide_default(&mut s, true, &turned, false, false, &from, 4464), Action::AimStand);
        assert!(!s.walking);
        s.fired = 4500;
        assert_eq!(decide_default(&mut s, true, &turned, false, false, &from, 4600), Action::None);
        assert_eq!(decide_default(&mut s, true, &turned, false, false, &from, 4900), Action::AimStand);
        assert_eq!(s.fired, 0);
        assert_eq!(decide_default(&mut s, false, &at, false, false, &from, 5000), Action::End);
        assert!(!s.on);
        assert_eq!(decide_default(&mut s, false, &at, false, false, &from, 5016), Action::None);
        assert_eq!(decide_default(&mut s, true, &at, true, true, &from, 6000), Action::AimWalk);
    }

    #[test]
    fn own_aim_holds_short_drops_and_counts_blips() {
        let mut a = OwnAim::default();
        assert!(!a.step(false, 0));
        assert!(a.step(true, 100));
        assert!(a.step(false, 150));
        assert!(a.step(false, 190));
        assert!(a.step(true, 200));
        assert_eq!(a.blips, 1);
        assert!(a.step(false, 300));
        assert!(a.step(false, 449));
        assert!(!a.step(false, 450));
        assert_eq!(a.blips, 1);
        assert!(a.step(true, 500));
        assert_eq!(a.blips, 1);
        a.drop();
        assert!(!a.out);
        assert!(!a.step(false, 501));
    }

    #[test]
    fn move_classes_blends_and_run_order_due() {
        assert_eq!(move_class(0.2), 0);
        assert_eq!(move_class(0.35), 1);
        assert_eq!(move_class(2.39), 1);
        assert_eq!(move_class(2.4), 2);
        assert_eq!(class_blend(0), 0.0);
        assert_eq!(class_blend(1), 1.0);
        assert_eq!(class_blend(2), 2.0);
        assert_eq!(held_blend(-1.0), 0.0);
        assert_eq!(held_blend(3.0), 2.0);
        assert_eq!(held_blend(1.4), 1.4);
        assert!(!run_order_due(1, 1, 0.0, true, 99));
        assert!(!run_order_due(1, 1, 0.99, false, 1000));
        assert!(run_order_due(2, 1, 1.0, false, 100));
        assert!(run_order_due(1, 1, 0.90, false, 100));
        assert!(!run_order_due(1, 1, 0.92, false, 100));
        assert!(run_order_due(1, 1, 1.0, true, 100));
        assert!(run_order_due(1, 1, 1.0, false, 2501));
        let from = [0.0f32, 0.0, 0.0];
        let was = [10.0f32, 0.0, 0.0];
        let at = [10.0f32, 1.76, 0.0];
        assert!(retask_due_default(&was, &at, &from, 400));
        assert!(!retask_due(&was, &at, &from, 400, RUN_AIM_TURN, RUN_MIN_MS));
        let at2 = [10.0f32, 3.8, 0.0];
        assert!(retask_due(&was, &at2, &from, 120, RUN_AIM_TURN, RUN_MIN_MS));
        assert!(!retask_due(&was, &at2, &from, 80, RUN_AIM_TURN, RUN_MIN_MS));
    }

    #[test]
    fn own_weapon_settling_flips_unknown_and_reload_holds() {
        let mut w = OwnWeapon::default();
        assert_eq!(w.step(7, 1000), 0);
        assert_eq!(w.step(7, 1199), 0);
        assert_eq!(w.step(7, 1200), 7);
        let mut t = 2000u64;
        let mut kept = true;
        for i in 0..201 {
            kept = kept && w.step(if i % 2 != 0 { 0 } else { 7 }, t) == 7;
            t += 16;
        }
        assert!(kept);
        assert!(w.flips > 90);
        assert_eq!(w.step(0, t), 7);
        assert_eq!(w.step(0, t + 199), 7);
        assert_eq!(w.step(0, t + 200), 0);
        assert_eq!(w.step(9, t + 300), 0);
        assert_eq!(w.step(0, t + 320), 0);
        assert_eq!(w.step(9, t + 340), 0);
        assert_eq!(w.step(9, t + 539), 0);
        assert_eq!(w.step(9, t + 540), 9);

        let mut u = OwnWeapon::default();
        u.step(7, 1000);
        u.step(7, 1200);
        u.step(0, 1300);
        u.unknown();
        assert_eq!(u.step(0, 1510), 7);
        assert_eq!(u.step(0, 1709), 7);
        assert_eq!(u.step(0, 1710), 0);

        let packet = [0x7e, 0x33, 0x2c, 0x36, 0, 0, 0, 0];
        let hash = reloadsync::decode(&packet);
        assert_eq!(hash, 0x362C_337E);
        assert_eq!(reloadsync::decode(&packet[..7]), 0);
        assert_eq!(reloadsync::decode(&[]), 0);
        let mut wide = packet;
        wide[7] = 1;
        assert_eq!(reloadsync::decode(&wide), 0);
        let hands = [0x4f, 0x78, 0x95, 0x55, 0, 0, 0, 0];
        assert_eq!(reloadsync::decode(&hands), 0);
        assert!(reloadsync::may_play(500, true, hash, hash));
        assert!(!reloadsync::may_play(501, true, hash, hash));
        assert!(!reloadsync::may_play(-1, true, hash, hash));
        assert!(!reloadsync::may_play(0, false, hash, hash));
        assert!(!reloadsync::may_play(0, true, hash, hash + 1));
        assert!(!reloadsync::may_play(0, true, hash, 0));
        assert!(!reloadsync::may_play(0, true, 0, 0));

        let last = 7 | WEAPON_AIM_BIT;
        let release = weapon_update(false, true, 9, false, false, last);
        assert!(release.send);
        assert_eq!(release.packed, 7);
        assert!(!weapon_update(false, true, 9, false, false, release.packed).send);
        assert!(!weapon_update(false, true, 9, true, true, last).send);
        assert!(!weapon_update(false, true, 9, true, true, release.packed).send);
        let age_out = weapon_update(false, false, 9, true, true, last);
        assert!(age_out.send);
        assert_eq!(age_out.packed, 7);
        assert!(!weapon_update(false, false, 0, false, false, NO_SENT_WEAPON).send);
        let reacquire = weapon_update(true, true, 9, true, false, release.packed);
        assert!(reacquire.send);
        assert_eq!(reacquire.packed, 9 | WEAPON_AIM_BIT);

        assert!(reload_holds(0, true, false));
        assert!(reload_holds(399, true, false));
        assert!(!reload_holds(400, true, false));
        assert!(reload_holds(1500, true, true));
        assert!(!reload_holds(RELOAD_HOLD_MS, true, true));
        assert!(!reload_holds(0, false, true));
    }
}
