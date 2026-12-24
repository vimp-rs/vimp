pub const K_HARMS: u8 = 2;
pub const K_PAIR_MS: u64 = 1000;
pub const K_REACH_M: f32 = 12.0;
pub const K_MIN_DAMAGE: i32 = 15;
pub const K_BASE_MPS: f32 = 3.0;
pub const K_PER_DAMAGE: f32 = 0.05;
pub const K_MAX_MPS: f32 = 9.0;
pub const K_UP: f32 = 0.5;
pub const K_DOWN_MS: u64 = 1800;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shown {
    pub from: u16,
    pub p: [f32; 3],
    pub t: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Blasts {
    pub shown: Vec<Shown>,
}

impl Blasts {
    pub fn add(&mut self, from: u16, p: [f32; 3], now: u64) {
        self.shown.retain(|s| now.wrapping_sub(s.t) <= K_PAIR_MS);
        if self.shown.len() < 32 {
            self.shown.push(Shown { from, p, t: now });
        }
    }

    pub fn hurt(&mut self, from: u16, damage: i32, me: [f32; 3], now: u64, vel: &mut [f32; 3]) -> bool {
        if damage < K_MIN_DAMAGE {
            return false;
        }
        let mut best: Option<usize> = None;
        let mut best_d = K_REACH_M;
        for (i, s) in self.shown.iter().enumerate() {
            if s.from != from || now.wrapping_sub(s.t) > K_PAIR_MS {
                continue;
            }
            let dx = me[0] - s.p[0];
            let dy = me[1] - s.p[1];
            let dz = me[2] - s.p[2];
            let d = (dx * dx + dy * dy + dz * dz).sqrt();
            if d <= best_d {
                best = Some(i);
                best_d = d;
            }
        }
        let Some(idx) = best else { return false };
        let b = self.shown[idx];
        let dx = me[0] - b.p[0];
        let dy = me[1] - b.p[1];
        let flat = (dx * dx + dy * dy).sqrt();
        let speed = K_MAX_MPS.min(K_BASE_MPS + K_PER_DAMAGE * damage as f32);
        vel[0] = if flat > 0.1 { dx / flat * speed } else { 0.0 };
        vel[1] = if flat > 0.1 { dy / flat * speed } else { 0.0 };
        vel[2] = speed * K_UP;
        self.shown.remove(idx);
        true
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Down {
    pub at: u64,
}

impl Down {
    pub fn start(&mut self, now: u64) {
        self.at = if now != 0 { now } else { 1 };
    }

    pub fn up(&mut self, able: bool, now: u64) -> bool {
        if self.at == 0 || (able && now.wrapping_sub(self.at) < K_DOWN_MS) {
            return false;
        }
        self.at = 0;
        able
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blasts_pair_hurts_and_throw() {
        let at = [10.0f32, 0.0, 0.0];
        let me = [13.0f32, 4.0, 0.0];
        let mut v = [0.0f32; 3];
        let mut b = Blasts::default();
        assert!(!b.hurt(5, 60, me, 1000, &mut v));
        b.add(5, at, 1000);
        assert!(!b.hurt(6, 60, me, 1300, &mut v));
        assert!(!b.hurt(5, 5, me, 1300, &mut v));
        assert!(!b.hurt(5, 60, [40.0, 0.0, 0.0], 1300, &mut v));
        assert!(b.hurt(5, 60, me, 1300, &mut v));
        assert!((v[0] - 3.6).abs() < 0.01 && (v[1] - 4.8).abs() < 0.01 && (v[2] - 3.0).abs() < 0.01);
        assert!(!b.hurt(5, 60, me, 1400, &mut v));

        let mut b = Blasts::default();
        b.add(5, at, 1000);
        assert!(!b.hurt(5, 60, me, 2001, &mut v));
        b.add(5, at, 3000);
        assert!(b.hurt(5, 5000, me, 3100, &mut v) && (v[0] * v[0] + v[1] * v[1]).sqrt() < K_MAX_MPS + 0.01);
        b.add(5, at, 4000);
        assert!(b.hurt(5, 60, at, 4100, &mut v) && v[0] == 0.0 && v[1] == 0.0 && v[2] > 0.0);
        for _ in 0..100 {
            b.add(5, at, 5000);
        }
        assert!(b.shown.len() <= 32);
        b.add(5, at, 7000);
        assert_eq!(b.shown.len(), 1);
    }

    #[test]
    fn down_lasts_and_recovers_once() {
        let mut d = Down::default();
        assert!(!d.up(true, 100));
        d.start(1000);
        assert!(!d.up(true, 1000 + K_DOWN_MS - 1) && d.up(true, 1000 + K_DOWN_MS) && !d.up(true, 9000));
        d.start(1000);
        assert!(!d.up(false, 1100) && !d.up(true, 9000));
    }
}
