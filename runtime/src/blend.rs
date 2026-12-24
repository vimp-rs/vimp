pub const K_TELEPORT_M: f32 = 8.0;
pub const K_TELEPORT_SPEED: f32 = 60.0;
pub const K_PAUSE_S: f32 = 1.0;
pub const K_MIN_STEP_M: f32 = 0.3;

pub fn is_teleport(from: [f32; 3], to: [f32; 3], dt_s: f32) -> bool {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let dz = to[2] - from[2];
    let d = (dx * dx + dy * dy + dz * dz).sqrt();
    if d <= K_TELEPORT_M {
        return false;
    }
    if dt_s >= K_PAUSE_S || dt_s <= 0.0 {
        return true;
    }
    d / dt_s > K_TELEPORT_SPEED
}

pub fn in_span(a: u32, b: u32, t: u32) -> bool {
    (t.wrapping_sub(a) as i32) > 0 && (b.wrapping_sub(t) as i32) >= 0
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Offset {
    pub off: [f32; 3],
    pub at: u64,
    pub prev: [f32; 3],
    pub prev_vel: [f32; 3],
    pub prev_t: u64,
    pub have: bool,
    pub blends: u32,
    pub largest: f32,
}

pub fn reset(o: &mut Offset) {
    let n = o.blends;
    let l = o.largest;
    *o = Offset::default();
    o.blends = n;
    o.largest = l;
}

pub fn left(o: &Offset, now: u64, ms: u32, out: &mut [f32; 3]) {
    let mut k = 0.0f32;
    if ms > 0 && now >= o.at && now - o.at < ms as u64 {
        k = 1.0 - (now - o.at) as f32 / ms as f32;
    }
    for i in 0..3 {
        out[i] = o.off[i] * k;
    }
}

pub fn step(
    o: &mut Offset,
    pos: [f32; 3],
    vel: [f32; 3],
    now: u64,
    ms: u32,
    max_m: f32,
) -> [f32; 3] {
    let mut cur = [0.0f32; 3];
    left(o, now, ms, &mut cur);
    if ms == 0 {
        reset(o);
        o.have = true;
    } else if o.have && now > o.prev_t {
        let mut dt = (now - o.prev_t) as f32 / 1000.0;
        if dt > 0.1 {
            dt = 0.1;
        }
        let mut jump = [0.0f32; 3];
        let mut d2 = 0.0f32;
        for i in 0..3 {
            jump[i] = pos[i] - (o.prev[i] + o.prev_vel[i] * dt);
            d2 += jump[i] * jump[i];
        }
        let d = d2.sqrt();
        if d > max_m {
            cur = [0.0; 3];
            o.at = 0;
            o.off = [0.0; 3];
        } else if d > K_MIN_STEP_M {
            let mut n2 = 0.0f32;
            for i in 0..3 {
                cur[i] -= jump[i];
                n2 += cur[i] * cur[i];
            }
            let n = n2.sqrt();
            if n > max_m {
                for i in 0..3 {
                    cur[i] *= max_m / n;
                }
            }
            o.off = cur;
            o.at = now;
            o.blends += 1;
            if d > o.largest {
                o.largest = d;
            }
        }
    }
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        out[i] = pos[i] + cur[i];
        o.prev[i] = pos[i];
        o.prev_vel[i] = vel[i];
    }
    o.prev_t = now;
    o.have = true;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    #[test]
    fn teleports_and_spans() {
        let a = [0.0f32, 0.0, 0.0];
        let walk = [0.35f32, 0.0, 0.0];
        let sprint = [0.4f32, 0.0, 0.0];
        let fall = [0.0f32, 0.0, -2.75];
        let car = [5.0f32, 0.0, 0.0];
        assert!(!is_teleport(a, walk, 0.05));
        assert!(!is_teleport(a, sprint, 0.05));
        assert!(!is_teleport(a, fall, 0.05));
        assert!(!is_teleport(a, car, 0.05));
        let far = [12.0f32, 0.0, 0.0];
        let map = [3000.0f32, -2000.0, 40.0];
        assert!(is_teleport(a, far, 0.05));
        assert!(!is_teleport(a, far, 0.5));
        assert!(is_teleport(a, far, 1.5));
        assert!(is_teleport(a, map, 0.05));
        assert!(is_teleport(a, map, 0.0));
        assert!(in_span(1000, 1050, 1050));
        assert!(in_span(1000, 1050, 1020));
        assert!(!in_span(1000, 1050, 1000));
        assert!(!in_span(1000, 1050, 1051));
        assert!(in_span(0xFFFF_FFF0, 0x10, 0x5));
    }

    #[test]
    fn walking_point_is_never_eased() {
        let ms = 200u32;
        let mut o = Offset::default();
        let vel = [5.0f32, 0.0, 0.0];
        let mut now = 1000u64;
        let mut worst = 0.0f32;
        for f in 0..120 {
            let pos = [5.0 * f as f32 * 0.016, 0.0, 0.0];
            let out = step(&mut o, pos, vel, now, ms, K_TELEPORT_M);
            worst = worst.max(dist(out, pos));
            now += 16;
        }
        assert_eq!(o.blends, 0);
        assert!(worst < 1e-4);
    }

    #[test]
    fn late_pose_eases_without_jumping() {
        let ms = 200u32;
        let mut o = Offset::default();
        let mut pos = [0.0f32, 0.0, 0.0];
        let mut vel = [5.0f32, 0.0, 0.0];
        let mut now = 1000u64;
        let mut out = [0.0f32; 3];
        for f in 0..10 {
            pos[0] = 5.0 * f as f32 * 0.016;
            out = step(&mut o, pos, vel, now, ms, K_TELEPORT_M);
            now += 16;
        }
        let before = out;
        pos[0] -= 1.2;
        vel[0] = 0.0;
        out = step(&mut o, pos, vel, now, ms, K_TELEPORT_M);
        assert_eq!(o.blends, 1);
        assert!(dist(out, before) < 0.15);
        assert!(dist(out, pos) > 1.0);
        let mut prev_gap = dist(out, pos);
        let mut shrinking = true;
        for _ in 0..16 {
            now += 16;
            out = step(&mut o, pos, vel, now, ms, K_TELEPORT_M);
            let gap = dist(out, pos);
            if gap > prev_gap + 1e-5 {
                shrinking = false;
            }
            prev_gap = gap;
        }
        assert!(shrinking);
        assert!(dist(out, pos) < 1e-4);
    }

    #[test]
    fn teleport_and_disabled_and_double_steps() {
        let ms = 200u32;
        let mut o = Offset::default();
        let vel = [0.0f32; 3];
        let mut pos = [0.0f32; 3];
        step(&mut o, pos, vel, 1000, ms, K_TELEPORT_M);
        pos[0] = 50.0;
        let out = step(&mut o, pos, vel, 1016, ms, K_TELEPORT_M);
        assert!(dist(out, pos) < 1e-4);
        assert_eq!(o.blends, 0);

        let mut o = Offset::default();
        let mut pos = [0.0f32; 3];
        let vel = [5.0f32, 0.0, 0.0];
        step(&mut o, pos, vel, 1000, 0, K_TELEPORT_M);
        pos[0] = -2.0;
        let out = step(&mut o, pos, vel, 1016, 0, K_TELEPORT_M);
        assert!(dist(out, pos) < 1e-4);

        let mut o = Offset::default();
        let mut pos = [0.0f32; 3];
        let vel = [0.0f32; 3];
        let mut now = 1000u64;
        step(&mut o, pos, vel, now, ms, K_TELEPORT_M);
        pos[0] = 1.0;
        now += 16;
        let mut out = step(&mut o, pos, vel, now, ms, K_TELEPORT_M);
        assert!(dist(out, pos) > 0.9);
        now += 50;
        out = step(&mut o, pos, vel, now, ms, K_TELEPORT_M);
        let last = out;
        pos[0] = 2.0;
        now += 16;
        out = step(&mut o, pos, vel, now, ms, K_TELEPORT_M);
        assert!(dist(out, last) < 0.1);
        assert_eq!(o.blends, 2);
    }
}
