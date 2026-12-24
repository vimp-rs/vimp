use std::sync::OnceLock;

pub const K_REACH_M: f32 = 15.0;
pub const K_ON_LINE_M: f32 = 0.6;
pub const K_TALL_M: f32 = 0.6;
pub const K_NEAR_LINE_M: f32 = 3.0;
pub const K_PAST_M: f32 = 1.0;
pub const K_WAIT_MS: u64 = 250;
pub const K_DOWN_MS: u64 = 4000;
pub const K_SPARE_MS: u64 = 3000;
pub const K_LET_GAME_MS: u64 = 150;

pub fn stun_gun() -> u32 {
    static HASH: OnceLock<u32> = OnceLock::new();
    *HASH.get_or_init(|| crate::speclists::item_of("weaponspec_special_stungun_default"))
}

pub fn is_stun_gun(weapon: u64) -> bool {
    weapon as u32 == stun_gun()
}

pub fn off_line(from: [f32; 3], to: [f32; 3], at: [f32; 3]) -> f32 {
    let mut d = [0.0f32; 3];
    let mut v = [0.0f32; 3];
    let mut len2 = 0.0f32;
    let mut reach2 = 0.0f32;
    for i in 0..3 {
        d[i] = to[i] - from[i];
        v[i] = at[i] - from[i];
        len2 += d[i] * d[i];
        reach2 += v[i] * v[i];
    }
    let len = len2.sqrt();
    if !len.is_finite() || !reach2.is_finite() || len < 0.01 || reach2 > K_REACH_M * K_REACH_M {
        return -1.0;
    }
    let mut t = 0.0f32;
    for i in 0..3 {
        t += v[i] * d[i] / len;
    }
    if t < 0.0 || t > len + K_PAST_M {
        return -1.0;
    }
    let mut off = 0.0f32;
    for i in 0..3 {
        let mut p = (v[i] - d[i] / len * t).abs();
        if i == 2 && p > K_TALL_M {
            p -= K_TALL_M;
        } else if i == 2 {
            p = 0.0;
        }
        off += p * p;
    }
    off.sqrt()
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Fire {
    pub shot_at: u64,
    pub on_line: bool,
    pub stunned_before: bool,
    pub stunned: bool,
    pub told: bool,
}

impl Fire {
    pub fn shot(&mut self, off: f32, is_stunned: bool, now: u64) {
        if self.shot_at != 0 || off < 0.0 || off > K_NEAR_LINE_M {
            return;
        }
        *self = Fire::default();
        self.shot_at = if now != 0 { now } else { 1 };
        self.on_line = off <= K_ON_LINE_M;
        self.stunned_before = is_stunned;
    }

    pub fn step(&mut self, is_stunned: bool, hit_told: bool, now: u64) -> bool {
        if self.shot_at == 0 {
            return false;
        }
        self.told = self.told || hit_told;
        self.stunned = self.stunned || (is_stunned && !self.stunned_before);
        if now.wrapping_sub(self.shot_at) < K_WAIT_MS {
            return false;
        }
        let tell = !self.told && (self.on_line || self.stunned);
        *self = Fire::default();
        tell
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    None,
    PutDown,
    GetUp,
}

#[derive(Debug, Clone, Default)]
pub struct Down {
    pub hit_at: u64,
    pub down_at: u64,
    pub spare_to: u64,
    pub left: u32,
}

impl Down {
    pub fn hit(&mut self, now: u64) -> bool {
        if self.hit_at != 0 || self.down_at != 0 || now < self.spare_to {
            return false;
        }
        self.hit_at = if now != 0 { now } else { 1 };
        true
    }

    pub fn step(&mut self, able: bool, is_down: bool, now: u64) -> Do {
        if self.hit_at != 0 {
            if !able {
                self.hit_at = 0;
            } else if is_down {
                self.hit_at = 0;
                self.left += 1;
                self.spare_to = now + K_DOWN_MS + K_SPARE_MS;
            } else if now.wrapping_sub(self.hit_at) >= K_LET_GAME_MS {
                self.hit_at = 0;
                self.down_at = if now != 0 { now } else { 1 };
                return Do::PutDown;
            }
            return Do::None;
        }
        if self.down_at != 0 && (!able || now.wrapping_sub(self.down_at) >= K_DOWN_MS) {
            self.down_at = 0;
            self.spare_to = now + K_SPARE_MS;
            return if able { Do::GetUp } else { Do::None };
        }
        Do::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stun_hash_and_line_testing() {
        assert!(crate::speclists::weapon_of_item(stun_gun()).is_some());
        assert!(is_stun_gun(stun_gun() as u64));
        assert!(!is_stun_gun(0));
        assert!(!is_stun_gun(0xA271_9263));
        let from = [0.0f32, 0.0, 1.0];
        let to = [0.0f32, 20.0, 1.0];
        let hit = [0.2f32, 8.0, 1.0];
        let beside = [2.0f32, 8.0, 1.0];
        let behind = [0.0f32, -2.0, 1.0];
        let far = [0.0f32, 18.0, 1.0];
        assert!(off_line(from, to, hit) > 0.19 && off_line(from, to, hit) < 0.21);
        assert!(off_line(from, to, beside) > 1.9);
        assert!(off_line(from, to, behind) < 0.0);
        assert!(off_line(from, to, far) < 0.0);
        let wall = [0.0f32, 4.0, 1.0];
        let at_wall = [0.0f32, 4.5, 1.0];
        assert!(off_line(from, wall, hit) < 0.0);
        assert!(off_line(from, wall, at_wall) >= 0.0);
        assert!(off_line(from, from, hit) < 0.0);
        let head = [0.0f32, 8.0, 0.2];
        let over = [0.0f32, 8.0, -1.5];
        assert!(off_line(from, to, head) <= K_ON_LINE_M && off_line(from, to, over) > K_ON_LINE_M);
        assert!(off_line(from, to, [f32::NAN, 0.0, 0.0]) < 0.0);
    }

    #[test]
    fn fire_tells_once_after_the_hit_window() {
        let mut f = Fire::default();
        f.shot(0.3, false, 1000);
        let mut told = 0;
        let mut t = 1000;
        while t < 4000 {
            told += f.step(false, false, t) as i32;
            t += 16;
        }
        assert_eq!(told, 1);
        f.shot(0.3, false, 5000);
        told = 0;
        t = 5000;
        while t < 7000 {
            told += f.step(true, t == 5000 + 16 * 13, t) as i32;
            t += 16;
        }
        assert_eq!(told, 0);
        for k in 0..3 {
            f.shot(1.5, k == 2, 10000);
            told = 0;
            t = 10000;
            while t < 12000 {
                told += f.step(k == 2 || (k == 1 && t > 10100), false, t) as i32;
                t += 16;
            }
            assert_eq!(told, (k == 1) as i32, "k {k}");
        }
        f.shot(-1.0, false, 20000);
        assert_eq!(f.shot_at, 0);
        f.shot(3.5, false, 20000);
        assert_eq!(f.shot_at, 0);
    }

    #[test]
    fn down_puts_own_ped_down_spares_and_recovers() {
        let mut d = Down::default();
        assert!(d.hit(1000));
        let mut down_at = 0u64;
        let mut up_at = 0u64;
        let mut downs = 0;
        let mut t = 1000u64;
        while t < 7000 {
            d.hit(t);
            let x = d.step(true, down_at != 0 && up_at == 0, t);
            if x == Do::PutDown {
                down_at = t;
                downs += 1;
            }
            if x == Do::GetUp {
                up_at = t;
            }
            t += 10;
        }
        assert_eq!(downs, 1);
        assert_eq!(down_at, 1150);
        assert_eq!(up_at, 1150 + K_DOWN_MS);
        assert!(!d.hit(up_at + K_SPARE_MS - 1) && d.hit(up_at + K_SPARE_MS));

        let mut g = Down::default();
        g.hit(1000);
        assert_eq!(g.step(true, true, 1050), Do::None);
        assert_eq!(g.left, 1);
        assert_eq!(g.step(true, true, 3000), Do::None);
        assert!(!g.hit(1050 + K_DOWN_MS) && g.hit(1050 + K_DOWN_MS + K_SPARE_MS));

        let mut w = Down::default();
        w.hit(1000);
        assert_eq!(w.step(false, false, 1200), Do::None);
        assert!(w.hit_at == 0 && w.down_at == 0);
        w.hit(2000);
        assert_eq!(w.step(true, false, 2200), Do::PutDown);
        assert_eq!(w.step(false, false, 2300), Do::None);
        assert!(w.down_at == 0 && !w.hit(2400));
    }
}
