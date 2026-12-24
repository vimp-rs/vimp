pub const NODE_FUEL: u8 = 31;
pub const K_LOOK_MS: u64 = 1000;
pub const K_SAY_STEP: f32 = 0.01;
pub const K_SAY_FINE: f32 = 0.001;
pub const K_SETTLE_MS: u64 = 10000;
pub const K_SAME: f32 = 0.002;
pub const K_TRIES: i32 = 5;

pub fn pack(full: f32) -> u16 {
    if !(full > 0.0) {
        return 0;
    }
    if full >= 1.0 {
        65535
    } else {
        (full * 65535.0).round() as u16
    }
}

pub fn unpack(v: u16) -> f32 {
    v as f32 / 65535.0
}

pub fn write(v: u16) -> Vec<u8> {
    vec![(v & 0xFF) as u8, (v >> 8) as u8]
}

pub fn read(d: &[u8]) -> Option<u16> {
    if d.len() < 2 {
        return None;
    }
    Some(d[0] as u16 | ((d[1] as u16) << 8))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    None,
    Say,
    Fill,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tank {
    pub have: bool,
    pub said: u16,
    pub said_at: u64,
    pub entity: u64,
    pub taken: bool,
    pub tries: i32,
}

impl Tank {
    pub fn heard(&mut self, v: u16, now: u64) {
        if !self.have || v != self.said {
            self.taken = false;
            self.tries = 0;
        }
        self.have = true;
        self.said = v;
        self.said_at = now;
    }

    pub fn step(&mut self, veh: u64, ours: bool, full: f32, now: u64) -> Do {
        if veh != self.entity {
            self.entity = veh;
            self.taken = false;
            self.tries = 0;
        }
        if !self.have {
            if !ours {
                return Do::None;
            }
            return self.say(full, now);
        }
        let off = (full - unpack(self.said)).abs();
        let same = off <= K_SAME && (self.said == 0) == (pack(full) == 0);
        if !self.taken || !ours {
            if same {
                self.taken = true;
                self.tries = 0;
                return Do::None;
            }
            if self.tries < K_TRIES {
                self.tries += 1;
                return Do::Fill;
            }
            if !ours {
                return Do::None;
            }
            self.taken = true;
        }
        let edge = (self.said == 0) != (pack(full) == 0);
        if off >= K_SAY_STEP
            || (edge && off > 0.0)
            || (off >= K_SAY_FINE && now.wrapping_sub(self.said_at) >= K_SETTLE_MS)
        {
            return self.say(full, now);
        }
        Do::None
    }

    fn say(&mut self, full: f32, now: u64) -> Do {
        self.have = true;
        self.taken = true;
        self.said = pack(full);
        self.said_at = now;
        Do::Say
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Game {
        t: Tank,
        veh: u64,
        full: f32,
        takes: bool,
        said: i32,
        filled: i32,
    }

    impl Game {
        fn new() -> Self {
            Game { t: Tank::default(), veh: 1, full: 1.0, takes: true, said: 0, filled: 0 }
        }

        fn second(&mut self, ours: bool, now: u64) -> bool {
            let d = self.t.step(self.veh, ours, self.full, now);
            if d == Do::Fill {
                self.filled += 1;
                if self.takes {
                    self.full = unpack(self.t.said);
                }
            }
            if d == Do::Say {
                self.said += 1;
            }
            d == Do::Say
        }
    }

    #[test]
    fn packing_and_wire() {
        assert_eq!(write(pack(0.0)), vec![0, 0]);
        assert_eq!(write(pack(0.25)), vec![0, 0x40]);
        assert_eq!(write(pack(2.0)), vec![0xFF, 0xFF]);
        assert_eq!(read(&[0xFF, 0xFF]), Some(65535));
        assert_eq!(read(&[1]), None);
        assert_eq!(pack(f32::NAN), 0);
        assert_eq!(pack(-1.0), 0);
    }

    #[test]
    fn burning_talking_and_handover() {
        let mut a = Game::new();
        let mut b = Game::new();
        a.full = 0.8;
        assert!(!b.second(false, 1000) && b.full == 1.0);
        let mut apart = 0.0f32;
        let mut now = 1000u64;
        for _ in 0..300 {
            a.full -= 0.002;
            b.full -= 0.001;
            if a.second(true, now) {
                b.t.heard(a.t.said, now);
            }
            b.second(false, now);
            b.second(false, now);
            let d = (a.full - b.full).abs();
            if d > apart {
                apart = d;
            }
            now += 1000;
        }
        assert!((40..=75).contains(&a.said), "said {}", a.said);
        assert!(apart <= K_SAY_STEP + 2.0 * K_SAME);
        assert!(a.filled == 0 && b.said == 0);
        let left = b.full;
        assert!(!b.second(true, now) && (b.full - left).abs() < 0.0001);
        b.full -= 0.02;
        assert!(b.second(true, now + 1000));
        a.t.heard(b.t.said, now + 1000);
        assert!(!a.second(false, now + 1000) && (a.full - b.full).abs() < 0.0001 && a.filled == 1);

        let mut c = Game::new();
        c.t.heard(pack(0.3), 5000);
        assert!(!c.second(true, 5000) && c.filled == 1 && (c.full - 0.3).abs() < 0.0001);
        assert!(!c.second(true, 6000) && c.said == 0);
        c.full = 1.0;
        assert!(c.second(true, 7000) && c.t.said == 65535 && !c.second(true, 8000) && c.full == 1.0);
        c.t.heard(pack(0.29), 8500);
        assert!(!c.second(true, 9000) && (c.full - 0.29).abs() < 0.0001);
    }

    #[test]
    fn slow_burn_dry_copy_replacement_and_refusal() {
        let mut d = Game::new();
        d.full = 0.5;
        assert!(d.second(true, 0));
        let mut n = 0;
        let mut t = 1000u64;
        while t <= 60000 {
            d.full -= 0.0003;
            if d.second(true, t) {
                n += 1;
            }
            t += 1000;
        }
        assert!((5..=6).contains(&n), "n {n}");
        d.full = 0.0005;
        assert!(d.second(true, 61000));
        d.full = 0.0;
        assert!(d.second(true, 62000) && d.t.said == 0 && !d.second(true, 90000));
        let mut e = Game::new();
        e.full = 0.001;
        e.t.heard(0, 0);
        assert!(!e.second(false, 0) && e.full == 0.0);
        e.t.heard(pack(0.6), 1000);
        assert!(!e.second(false, 1000) && !e.second(false, 2000) && e.filled == 2);
        e.veh = 2;
        e.full = 1.0;
        assert!(!e.second(false, 3000) && e.filled == 3 && (e.full - 0.6).abs() < 0.0001);

        let mut f = Game::new();
        f.takes = false;
        f.t.heard(pack(0.2), 0);
        let mut t = 0u64;
        while t < 60000 {
            f.second(false, t);
            t += 1000;
        }
        assert!(f.filled == K_TRIES && f.said == 0);
        assert!(f.second(true, 61000) && f.t.said == 65535);
    }
}
