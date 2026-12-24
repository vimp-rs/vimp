pub const K_EXPLOSION_PROOF: i32 = 4;
pub const K_REACH_M: f32 = 30.0;
pub const K_MS: u64 = 500;
pub const K_FRAMES: i32 = 28;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub a: u64,
    pub b: u64,
    pub until: u64,
    pub frames: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Shield {
    held: Vec<Held>,
}

impl Shield {
    pub fn extend(&mut self, a: u64, b: u64, now: u64) -> bool {
        for h in &mut self.held {
            if h.a == a && h.b == b {
                h.until = now + K_MS;
                h.frames = K_FRAMES;
                return true;
            }
        }
        false
    }

    pub fn add(&mut self, a: u64, b: u64, now: u64) {
        if !self.extend(a, b, now) {
            self.held.push(Held { a, b, until: now + K_MS, frames: K_FRAMES });
        }
    }

    pub fn over(&mut self, now: u64) -> Vec<Held> {
        let mut out = Vec::new();
        let mut i = 0usize;
        while i < self.held.len() {
            let h = &mut self.held[i];
            if h.frames > 0 {
                h.frames -= 1;
            }
            if h.frames > 0 || now < h.until {
                i += 1;
                continue;
            }
            out.push(*h);
            let last = *self.held.last().unwrap();
            self.held[i] = last;
            self.held.pop();
        }
        out
    }

    pub fn size(&self) -> usize {
        self.held.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_releases_after_hold() {
        let mut s = Shield::default();
        s.add(1, 2, 1000);
        let mut t = 1000u64;
        let mut freed = 0u64;
        let mut i = 0;
        while i < 100 && freed == 0 {
            t += 16;
            for h in s.over(t) {
                assert!(h.a == 1 && h.b == 2);
                freed = t;
            }
            i += 1;
        }
        assert!(freed >= 1500 && freed < 1520);
        assert!(s.size() == 0 && s.over(t + 1000).is_empty());
    }

    #[test]
    fn slow_game_holds_frames() {
        let mut s = Shield::default();
        s.add(1, 2, 0);
        let mut frames = 0;
        let mut t = 100u64;
        while s.size() != 0 && frames < 1000 {
            s.over(t);
            frames += 1;
            t += 100;
        }
        assert_eq!(frames, K_FRAMES);
    }

    #[test]
    fn extend_and_two_held_entities() {
        let mut s = Shield::default();
        s.add(1, 2, 0);
        s.add(3, 4, 0);
        assert!(s.extend(1, 2, 400) && !s.extend(9, 9, 400));
        s.add(1, 2, 400);
        assert_eq!(s.size(), 2);
        for _ in 0..40 {
            s.over(450);
        }
        assert_eq!(s.size(), 2);
        let o = s.over(600);
        assert!(o.len() == 1 && o[0].a == 3);
        let o = s.over(900);
        assert!(o.len() == 1 && o[0].a == 1);
    }
}
