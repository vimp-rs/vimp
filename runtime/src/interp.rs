pub const K_MAX_SPAN_S: f32 = 0.4;
pub const K_MAX_STEP_M: f32 = 8.0;
pub const K_TANGENT_SLACK_MS: f32 = 3.0;
pub const K_TWO_PI: f32 = 6.2831853;
pub const K_SPIN_SLACK_RS: f32 = 1.5;
pub const K_MAX_ANGLE_STEP: f32 = 1.5;
pub const K_MIN_TURN_RATE: f32 = 0.05;
pub const K_MAX_TURN_RATE: f32 = 3.0;
pub const K_MAX_TURN: f32 = 1.5;
pub const K_CAR_BRAKE_S: f32 = 0.5;

pub fn remainder(x: f32, y: f32) -> f32 {
    x - (x / y).round_ties_even() * y
}

pub fn tangent(vel: [f32; 3], secant: [f32; 3]) -> [f32; 3] {
    let mut d2 = 0.0f32;
    let mut s2 = 0.0f32;
    for k in 0..3 {
        let d = vel[k] - secant[k];
        d2 += d * d;
        s2 += secant[k] * secant[k];
    }
    let slack = K_TANGENT_SLACK_MS + s2.sqrt();
    let ok = d2.is_finite() && d2 <= slack * slack;
    if ok {
        vel
    } else {
        secant
    }
}

pub fn hermite_ok(p0: [f32; 3], p1: [f32; 3], span_s: f32) -> bool {
    if !(span_s > 0.0) || span_s > K_MAX_SPAN_S {
        return false;
    }
    let mut d2 = 0.0f32;
    for k in 0..3 {
        let d = p1[k] - p0[k];
        d2 += d * d;
    }
    d2 <= K_MAX_STEP_M * K_MAX_STEP_M
}

pub fn hermite(
    p0: [f32; 3],
    v0: [f32; 3],
    p1: [f32; 3],
    v1: [f32; 3],
    span_s: f32,
    f: f32,
) -> Option<([f32; 3], [f32; 3])> {
    if !hermite_ok(p0, p1, span_s) {
        return None;
    }
    let f = f.clamp(0.0, 1.0);
    let mut secant = [0.0f32; 3];
    for k in 0..3 {
        secant[k] = (p1[k] - p0[k]) / span_s;
    }
    let m0 = tangent(v0, secant);
    let m1 = tangent(v1, secant);
    let f2 = f * f;
    let f3 = f2 * f;
    let (h00, h10, h01, h11) = (2.0 * f3 - 3.0 * f2 + 1.0, f3 - 2.0 * f2 + f, -2.0 * f3 + 3.0 * f2, f3 - f2);
    let (d00, d10, d01, d11) = (6.0 * f2 - 6.0 * f, 3.0 * f2 - 4.0 * f + 1.0, -6.0 * f2 + 6.0 * f, 3.0 * f2 - 2.0 * f);
    let mut pos = [0.0f32; 3];
    let mut vel = [0.0f32; 3];
    for k in 0..3 {
        pos[k] = h00 * p0[k] + h10 * span_s * m0[k] + h01 * p1[k] + h11 * span_s * m1[k];
        vel[k] = (d00 * p0[k] + d10 * span_s * m0[k] + d01 * p1[k] + d11 * span_s * m1[k]) / span_s;
    }
    Some((pos, vel))
}

pub fn ped_carry(from: [f32; 3], v: [f32; 3], dt: f32, horizon: f32) -> ([f32; 3], [f32; 3]) {
    let mut d = 0.0f32;
    let mut speed = 0.0f32;
    if horizon > 0.0 && dt >= 0.0 {
        let half = horizon * 0.5;
        let ease = if dt < half {
            0.0
        } else if dt >= horizon {
            1.0
        } else {
            (dt - half) / half
        };
        d = (if dt < half { dt } else { half }) + half * ease * (1.0 - 0.5 * ease);
        speed = 1.0 - ease;
    }
    let mut pos = [0.0f32; 3];
    let mut vel = [0.0f32; 3];
    for k in 0..3 {
        let axis = if v[k].is_finite() { v[k] } else { 0.0 };
        pos[k] = from[k] + d * axis;
        vel[k] = speed * axis;
    }
    (pos, vel)
}

pub fn player_flags(a: u8, b: u8, fraction: f32, t: u32, b_at: u32) -> u8 {
    const GAIT: u8 = 3;
    let discrete = if t.wrapping_sub(b_at) < 0x8000_0000 { b } else { a };
    let gait = if fraction < 0.5 { a } else { b } & GAIT;
    (discrete & !GAIT) | gait
}

pub fn hermite_angle(a0: f32, r0: f32, a1: f32, r1: f32, span_s: f32, f: f32) -> (f32, f32) {
    let f = f.clamp(0.0, 1.0);
    let d = remainder(a1 - a0, K_TWO_PI);
    let curve = span_s > 0.0 && span_s <= K_MAX_SPAN_S && d.abs() <= K_MAX_ANGLE_STEP;
    let sec = if span_s > 0.0 { d / span_s } else { 0.0 };
    if !curve {
        return (a0 + d * f, sec);
    }
    let fit = |r: f32| {
        if r.is_finite() && (r - sec).abs() <= K_SPIN_SLACK_RS + sec.abs() {
            r
        } else {
            sec
        }
    };
    let m0 = fit(r0);
    let m1 = fit(r1);
    let f2 = f * f;
    let f3 = f2 * f;
    let (h10, h01, h11) = (f3 - 2.0 * f2 + f, -2.0 * f3 + 3.0 * f2, f3 - f2);
    let (d10, d01, d11) = (3.0 * f2 - 4.0 * f + 1.0, -6.0 * f2 + 6.0 * f, 3.0 * f2 - 2.0 * f);
    let rate = (d01 * d + d10 * span_s * m0 + d11 * span_s * m1) / span_s;
    (a0 + h01 * d + h10 * span_s * m0 + h11 * span_s * m1, rate)
}

pub fn run_on(heading: f32, rate: f32, dt_s: f32) -> f32 {
    if !rate.is_finite() || !(dt_s > 0.0) {
        return heading;
    }
    heading + remainder(rate * dt_s, K_TWO_PI)
}

pub fn in_bend(rate: f32) -> bool {
    rate.abs() >= K_MIN_TURN_RATE && rate.abs() <= K_MAX_TURN_RATE
}

pub fn bend_pull(base: f32, gap: f32, rate: f32, frame_ms: u64, age_ms: i32, braking: bool) -> f32 {
    if frame_ms == 0 || frame_ms > 50 || age_ms < 0 || age_ms >= 150 {
        return base;
    }
    if !(gap >= 0.0 && gap < 0.8 && rate.abs() <= K_MAX_TURN_RATE) {
        return base;
    }
    if !braking && rate.abs() < K_MIN_TURN_RATE {
        return base;
    }
    let gain = 1.6 / gap.max(0.2);
    let weight = 1.0f32.min((150 - age_ms) as f32 / 50.0);
    base + weight * (gain - base).max(0.0)
}

pub fn wake_fraction(gap: f32, speed: f32, frame_ms: u64) -> f32 {
    if !(gap > 0.0) || frame_ms == 0 || frame_ms > 100 {
        return 1.0;
    }
    let dt = frame_ms as f32 * 0.001;
    let travel = speed * dt;
    if gap >= travel + 1.0 {
        return 1.0;
    }
    1.0f32.min((travel + (0.35 * dt).min(0.01)) / gap)
}

pub fn turn_impulse(
    yaw: f32,
    previous: f32,
    heading: f32,
    rate: f32,
    frame_ms: u64,
    filtered: &mut f32,
) -> Option<f32> {
    if frame_ms == 0 || frame_ms > 80 {
        *filtered = 0.0;
        return None;
    }
    let dt = frame_ms as f32 * 0.001;
    let actual = remainder(yaw - previous, K_TWO_PI) / dt;
    if !(actual.abs() < 4.0) {
        *filtered = 0.0;
        return None;
    }
    *filtered += (actual - *filtered) * (dt / (dt + 0.022));
    if frame_ms > 55 || !in_bend(rate) {
        return None;
    }
    let error = remainder(heading - yaw, K_TWO_PI);
    if !(error.abs() < 4.0 / 57.29578) {
        return None;
    }
    let change = 0.55 * (rate - *filtered) + 5.6 * error;
    let impulse = ((45.0 * dt).min(1.3) * change).clamp(-0.17, 0.17);
    if impulse.abs() < 0.0025 {
        Some(0.0)
    } else {
        Some(impulse)
    }
}

pub fn turn_on(pos: [f32; 3], vel: [f32; 3], rate: f32, dt_s: f32) -> ([f32; 3], [f32; 3]) {
    let t = if dt_s > 0.0 { dt_s } else { 0.0 };
    let mut rate = if rate.is_finite() { rate } else { 0.0 };
    if rate.abs() > K_MAX_TURN_RATE {
        rate = 0.0;
    }
    if (rate * t).abs() > K_MAX_TURN {
        rate = (if rate > 0.0 { K_MAX_TURN } else { -K_MAX_TURN }) / t;
    }
    let a = rate * t;
    let (s, c1) = if a.abs() < 1e-4 {
        (t, 0.5 * rate * t * t)
    } else {
        (a.sin() / rate, (1.0 - a.cos()) / rate)
    };
    let (vx, vy) = (vel[0], vel[1]);
    let pos = [pos[0] + vx * s - vy * c1, pos[1] + vx * c1 + vy * s, pos[2] + vel[2] * t];
    let (ca, sa) = (a.cos(), a.sin());
    let vel = [vx * ca - vy * sa, vx * sa + vy * ca, vel[2]];
    (pos, vel)
}

pub fn carry_on(
    pos: [f32; 3],
    vel: [f32; 3],
    rate: f32,
    dt_s: f32,
    horizon_s: f32,
) -> ([f32; 3], [f32; 3], f32) {
    let h = if horizon_s > 0.0 { horizon_s } else { 0.0 };
    let t = if dt_s > 0.0 { dt_s } else { 0.0 };
    let (mut out_pos, mut out_vel) = turn_on(pos, vel, rate, t.min(h));
    if t <= h {
        return (out_pos, out_vel, 0.0);
    }
    let b = (t - h).min(K_CAR_BRAKE_S);
    let along = b - b * b / (2.0 * K_CAR_BRAKE_S);
    let k = 1.0 - b / K_CAR_BRAKE_S;
    for i in 0..3 {
        out_pos[i] += out_vel[i] * along;
        out_vel[i] *= k;
    }
    (out_pos, out_vel, b / K_CAR_BRAKE_S)
}

pub fn angular_velocity(
    heading: f32,
    rates: [f32; 3],
    off: [f32; 3],
    pull: f32,
    max_pull: f32,
    world: bool,
) -> [f32; 3] {
    let mut w = [0.0f32; 3];
    for k in 0..3 {
        let raw = if off[k].is_finite() { off[k] * pull } else { 0.0 };
        let o = raw.clamp(-max_pull, max_pull);
        w[k] = (if rates[k].is_finite() { rates[k] } else { 0.0 }) + o;
    }
    if !world {
        return w;
    }
    let (c, s) = (heading.cos(), heading.sin());
    [w[0] * c - w[1] * s, w[0] * s + w[1] * c, w[2]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near3(a: [f32; 3], b: [f32; 3], eps: f32) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() <= eps)
    }

    #[test]
    fn ped_carry_brakes_to_a_stop() {
        let at = [3.0f32, -2.0, 6.0];
        let v = [4.0f32, 2.0, -1.0];
        let (p, w) = ped_carry(at, v, 0.05, 0.15);
        assert!((p[0] - 3.2).abs() < 1e-5 && w[0] == 4.0);
        let (p, w) = ped_carry(at, v, 0.11, 0.15);
        let (next, next_v) = ped_carry(at, v, 0.1101, 0.15);
        assert!(w[0] < v[0] && ((next[0] - p[0]) / 0.0001 - w[0]).abs() < 0.01 && next_v[0] < v[0]);
        let (p, w) = ped_carry(at, v, 0.15, 0.15);
        let (next, next_v) = ped_carry(at, v, 0.8, 0.15);
        assert!(near3(p, next, 1e-5) && w == [0.0; 3] && next_v == [0.0; 3] && p[0] < at[0] + v[0] * 0.15);
        let (p, w) = ped_carry(at, v, 0.1, 0.0);
        assert!(near3(p, at, 1e-5) && w[0] == 0.0);
    }

    #[test]
    fn player_flags_mix_discrete_and_gait() {
        assert_eq!(player_flags(0x21, 0x06, 0.99, 99, 100), 0x22);
        assert_eq!(player_flags(0x21, 0x06, 1.0, 100, 100), 0x06);
        assert_eq!(player_flags(0x21, 0x06, 0.99, u32::MAX, 1), 0x22);
        assert_eq!(player_flags(0x21, 0x06, 1.0, 1, 1), 0x06);
    }

    #[test]
    fn hermite_hits_ends_follows_lines_and_turns_without_spikes() {
        let p0 = [0.0f32, 0.0, 0.0];
        let p1 = [1.0f32, 0.0, 0.0];
        let v = [10.0f32, 0.0, 0.0];
        let (pos, _) = hermite(p0, v, p1, v, 0.1, 0.0).unwrap();
        assert!(near3(pos, p0, 1e-5));
        let (pos, _) = hermite(p0, v, p1, v, 0.1, 1.0).unwrap();
        assert!(near3(pos, p1, 1e-5));
        let (pos, vel) = hermite(p0, v, p1, v, 0.1, 0.5).unwrap();
        assert!(near3(pos, [0.5, 0.0, 0.0], 1e-5) && near3(vel, v, 1e-3));
        let d1 = [1.0f32, 1.0, 0.0];
        let v0 = [10.0f32, 0.0, 0.0];
        let v1 = [0.0f32, 10.0, 0.0];
        let (pos, _) = hermite(p0, v0, d1, v1, 0.141, 0.5).unwrap();
        assert!(pos[0] > 0.5 && pos[1] < 0.5);
        let sec = [10.0f32, 0.0, 0.0];
        assert!(near3(tangent([0.0, 80.0, 0.0], sec), sec, 1e-6));
        let (pos, _) = hermite(p0, [0.0, 80.0, 0.0], p1, v, 0.1, 0.5).unwrap();
        assert!(pos[1].abs() < 1e-4);
        assert!(near3(tangent([f32::NAN, 0.0, 0.0], sec), sec, 1e-6));
        assert!(hermite(p0, v, [20.0, 0.0, 0.0], v, 0.1, 0.5).is_none());
        assert!(hermite(p0, v, p1, v, 1.0, 0.5).is_none());
        assert!(hermite(p0, v, p1, v, 0.0, 0.5).is_none());
    }

    #[test]
    fn bend_pull_and_wake_fraction_are_bounded() {
        for rate in [-0.5f32, 0.0, 0.5] {
            let pull = |gap: f32, age: i32, frame: u64| bend_pull(2.0, gap, rate, frame, age, rate == 0.0);
            assert_eq!(pull(0.1, 100, 50), 8.0);
            assert_eq!(pull(0.4, 100, 25), 4.0);
            assert_eq!(pull(0.1, 125, 25), 5.0);
            assert_eq!(pull(0.1, 150, 25), 2.0);
            assert_eq!(pull(0.1, -1, 25), 2.0);
            assert_eq!(pull(0.1, 70, 0), 2.0);
            assert_eq!(pull(0.1, 70, 51), 2.0);
            let mut last = 0.0f32;
            let mut bounded = true;
            for i in 0..=1000 {
                let gap = i as f32 * 0.001;
                let speed = gap * pull(gap, 55, 25);
                bounded &= speed >= last - 1e-6 && speed <= gap * 2.0 + 1.20001;
                last = speed;
            }
            assert!(bounded && pull(0.8, 55, 25) == 2.0);
        }
        assert_eq!(bend_pull(2.0, 0.1, 0.0, 25, 50, false), 2.0);
        assert_eq!(bend_pull(2.0, 0.1, 3.1, 25, 50, true), 2.0);
        assert_eq!(wake_fraction(0.0, 1.0, 25), 1.0);
        assert_eq!(wake_fraction(0.01, 1.0, 25), 1.0);
        assert_eq!(wake_fraction(1.025, 1.0, 25), 1.0);
        assert_eq!(wake_fraction(0.4, 1.0, 101), 1.0);
        assert_eq!(wake_fraction(0.4, 1.0, 0), 1.0);
        for speed in [0.0f32, 1.0, 5.0, 30.0] {
            for ms in 1..=100u64 {
                let step = wake_fraction(0.65, speed, ms) * 0.65;
                let travel = speed * ms as f32 * 0.001;
                assert!(step >= 0.65f32.min(travel) - 1e-5);
                assert!(step <= 0.65f32.min(travel + 0.01) + 1e-5);
            }
        }
    }

    #[test]
    fn turn_impulse_follows_bends_and_gates_bad_inputs() {
        for sign in [-1.0f32, 1.0] {
            let rate = 0.5 * sign;
            let yaw = 0.005 * sign;
            let mut estimate = rate;
            assert_eq!(turn_impulse(yaw, -yaw, yaw + K_TWO_PI, rate, 20, &mut estimate), Some(0.0));
            let correction = turn_impulse(yaw, -yaw, yaw + sign * 0.02, rate, 20, &mut estimate).unwrap();
            assert!(correction * sign > 0.0 && correction.abs() < 0.17);
            estimate = 0.0;
            assert_eq!(turn_impulse(yaw, yaw, yaw, sign * 2.0, 55, &mut estimate), Some(sign * 0.17));
            estimate = sign * 1.5;
            let correction = turn_impulse(yaw, yaw - sign * 0.03, yaw, rate, 20, &mut estimate).unwrap();
            assert!(correction * sign < 0.0);
            assert!(turn_impulse(yaw, yaw, yaw + sign * 0.071, rate, 20, &mut estimate).is_none());
            assert!(turn_impulse(yaw, yaw, yaw, sign * 3.1, 20, &mut estimate).is_none());
            assert!(turn_impulse(yaw, yaw, yaw, 0.0, 20, &mut estimate).is_none());
            assert!(turn_impulse(yaw, yaw, yaw, rate, 56, &mut estimate).is_none());
            assert!(turn_impulse(yaw, yaw, yaw, rate, 0, &mut estimate).is_none());
            assert_eq!(estimate, 0.0);
            assert!(turn_impulse(yaw, yaw + sign * 0.2, yaw, rate, 20, &mut estimate).is_none());
            assert_eq!(estimate, 0.0);
        }
    }

    #[test]
    fn hermite_angle_and_run_on_follow_spin() {
        let (a, rate) = hermite_angle(0.0, 1.0, 0.1, 1.0, 0.1, 0.5);
        assert!((a - 0.05).abs() < 1e-5 && (rate - 1.0).abs() < 1e-3);
        let (a, rate) = hermite_angle(3.1, 0.832, -3.1, 0.832, 0.1, 0.5);
        assert!(remainder(a - 3.14159265, K_TWO_PI).abs() < 1e-3 && (rate - 0.832).abs() < 1e-2);
        let (a, _) = hermite_angle(0.0, 0.0, 0.1, 2.0, 0.1, 0.5);
        let (end, end_rate) = hermite_angle(0.0, 0.0, 0.1, 2.0, 0.1, 1.0);
        assert!(a < 0.05 && a > 0.0 && (end_rate - 2.0).abs() < 1e-3 && (end - 0.1).abs() < 1e-5);
        let (a, _) = hermite_angle(0.0, 50.0, 0.1, 1.0, 0.1, 0.5);
        assert!((a - 0.05).abs() < 1e-5);
        let (a, _) = hermite_angle(0.0, f32::NAN, 0.1, 1.0, 0.1, 0.5);
        assert!((a - 0.05).abs() < 1e-5);
        let (a, _) = hermite_angle(0.0, 20.0, 2.0, 20.0, 0.1, 0.5);
        assert!((a - 1.0).abs() < 1e-5);
        let (a, _) = hermite_angle(0.0, 1.0, 0.1, 1.0, 1.0, 0.5);
        assert!((a - 0.05).abs() < 1e-5);
        assert!((run_on(0.5, 1.0, 0.25) - 0.75).abs() < 1e-6);
        assert_eq!(run_on(0.5, f32::NAN, 0.25), 0.5);
        assert_eq!(run_on(0.5, 1.0, 0.0), 0.5);
        assert!(in_bend(0.05) && in_bend(-3.0) && !in_bend(0.04) && !in_bend(3.1));
    }

    #[test]
    fn angular_velocity_maps_to_world_or_local_axes() {
        let rates = [1.0f32, 0.0, 2.0];
        let none = [0.0f32; 3];
        assert!(near3(angular_velocity(0.0, rates, none, 4.0, 2.0, true), [1.0, 0.0, 2.0], 1e-5));
        assert!(near3(angular_velocity(1.5707963, rates, none, 4.0, 2.0, true), [0.0, 1.0, 2.0], 1e-5));
        assert!(near3(angular_velocity(1.5707963, rates, none, 4.0, 2.0, false), [1.0, 0.0, 2.0], 1e-5));
        let off = [0.0f32, 0.1, 10.0];
        assert!(near3(angular_velocity(0.0, none, off, 4.0, 2.0, true), [0.0, 0.4, 2.0], 1e-5));
    }

    #[test]
    fn turn_on_carries_arcs_and_bounds_turn() {
        let p0 = [0.0f32, 0.0, 0.0];
        let v = [0.0f32, 30.0, 0.0];
        let (pos, vel) = turn_on(p0, v, 0.0, 0.2);
        assert!(near3(pos, [0.0, 6.0, 0.0], 1e-4) && near3(vel, v, 1e-4));
        let (pos, vel) = turn_on(p0, v, 1.0, 1.0);
        let e1 = [-30.0 * (1.0 - 1.0f32.cos()), 30.0 * 1.0f32.sin(), 0.0];
        let ev1 = [-30.0 * 1.0f32.sin(), 30.0 * 1.0f32.cos(), 0.0];
        assert!(near3(pos, e1, 1e-3) && near3(vel, ev1, 1e-3));
        assert!(near3(turn_on(p0, v, f32::NAN, 0.2).0, [0.0, 6.0, 0.0], 1e-4));
        assert!(near3(turn_on(p0, v, 5.0, 0.2).0, [0.0, 6.0, 0.0], 1e-4));
        let (_, vel) = turn_on(p0, v, 2.0, 2.0);
        let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
        let turned = (-vel[0]).atan2(vel[1]);
        assert!((speed - 30.0).abs() < 1e-3 && (turned - K_MAX_TURN).abs() < 1e-3);
    }

    #[test]
    fn carry_on_turns_then_brakes_to_a_stop() {
        let p0 = [0.0f32, 0.0, 0.0];
        let v = [0.0f32, 30.0, 0.0];
        let (pos, _, b) = carry_on(p0, v, 0.0, 0.2, 0.3);
        assert!(b == 0.0 && near3(pos, [0.0, 6.0, 0.0], 1e-4));
        let (pos, vel, b) = carry_on(p0, v, 0.0, 0.55, 0.3);
        assert!((b - 0.5).abs() < 1e-4 && (pos[1] - 14.625).abs() < 1e-3 && (vel[1] - 15.0).abs() < 1e-3);
        let (pos, vel, _) = carry_on(p0, v, 0.0, 5.0, 0.3);
        assert!((pos[1] - 16.5).abs() < 1e-3 && vel[1].abs() < 1e-6);
    }
}
