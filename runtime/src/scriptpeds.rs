pub const K_PER_RESOURCE: usize = 32;
pub const K_IN_ALL: usize = 64;
pub const K_ANIM_BLOCK: usize = 0x200;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Slot<R> {
    ticket: i32,
    made: bool,
    res: String,
    reference: Option<R>,
}

impl<R> Default for Slot<R> {
    fn default() -> Self {
        Slot { ticket: 0, made: false, res: String::new(), reference: None }
    }
}

#[derive(Debug, Clone)]
pub struct Registry<R> {
    slots: Vec<Slot<R>>,
}

impl<R> Default for Registry<R> {
    fn default() -> Self {
        Registry { slots: (0..K_IN_ALL).map(|_| Slot::default()).collect() }
    }
}

impl<R: Clone + PartialEq> Registry<R> {
    pub fn prune(&mut self, mut exists: impl FnMut(&R) -> bool) {
        for s in self.slots.iter_mut() {
            if s.ticket != 0 && s.made {
                if let Some(r) = &s.reference {
                    if !exists(r) {
                        *s = Slot::default();
                    }
                }
            }
        }
    }

    pub fn refused(&self, res: &str) -> Option<&'static str> {
        let mut own = 0usize;
        let mut all = 0usize;
        for s in &self.slots {
            if s.ticket == 0 {
                continue;
            }
            all += 1;
            if s.res == res {
                own += 1;
            }
        }
        if own >= K_PER_RESOURCE {
            return Some("it has as many as a resource may have");
        }
        if all >= K_IN_ALL {
            return Some("there are as many as all resources may have");
        }
        None
    }

    pub fn ask(&mut self, ticket: i32, res: &str) -> bool {
        if ticket == 0 || self.refused(res).is_some() {
            return false;
        }
        for s in self.slots.iter_mut() {
            if s.ticket != 0 {
                continue;
            }
            s.ticket = ticket;
            s.res = res.to_string();
            return true;
        }
        false
    }

    pub fn wanted(&self, ticket: i32) -> bool {
        self.find(ticket).is_some()
    }

    fn find(&self, ticket: i32) -> Option<&Slot<R>> {
        self.slots.iter().find(|s| ticket != 0 && s.ticket == ticket)
    }

    pub fn made(&mut self, ticket: i32, reference: R) -> bool {
        match self.slots.iter_mut().find(|s| ticket != 0 && s.ticket == ticket) {
            None => false,
            Some(s) => {
                s.made = true;
                s.reference = Some(reference);
                true
            }
        }
    }

    pub fn failed(&mut self, ticket: i32) {
        if let Some(s) = self.slots.iter_mut().find(|s| ticket != 0 && s.ticket == ticket) {
            *s = Slot::default();
        }
    }

    pub fn stop(&mut self, res: &str) -> Vec<R> {
        let mut gone = Vec::new();
        for s in self.slots.iter_mut() {
            if s.ticket == 0 || s.res != res {
                continue;
            }
            if s.made {
                if let Some(r) = &s.reference {
                    gone.push(r.clone());
                }
            }
            *s = Slot::default();
        }
        gone
    }

    pub fn slot_of(&self, reference: &R) -> i32 {
        for (i, s) in self.slots.iter().enumerate() {
            if s.ticket != 0 && s.made && s.reference.as_ref() == Some(reference) {
                return i as i32;
            }
        }
        -1
    }
}

pub fn heading(radians: f32) -> f32 {
    let turn = 6.28318531f32;
    let mut h = radians % turn;
    if h < 0.0 {
        h += turn;
    }
    if h < turn {
        h
    } else {
        0.0
    }
}

pub fn anim_params(b: &mut [u8], dict: u32, clip: u32, duration_ms: i32) {
    if b.len() < K_ANIM_BLOCK {
        return;
    }
    b[..K_ANIM_BLOCK].fill(0);
    b[0x08..0x0C].copy_from_slice(&dict.to_le_bytes());
    b[0x0C..0x10].copy_from_slice(&clip.to_le_bytes());
    b[0x18..0x1C].copy_from_slice(&1.0f32.to_le_bytes());
    b[0x1C..0x20].copy_from_slice(&1.0f32.to_le_bytes());
    let dur: u32 = if duration_ms > 0 { duration_ms as u32 } else { 0xFFFF_FFFF };
    b[0x28..0x2C].copy_from_slice(&dur.to_le_bytes());
    b[0x38..0x3C].copy_from_slice(&0x4000u32.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_ownership_limits_and_stop() {
        type Peds = Registry<i32>;
        let mut p = Peds::default();
        assert!(p.ask(1, "shop") && p.wanted(1));
        assert!(p.slot_of(&100) < 0);
        assert!(p.made(1, 100) && p.slot_of(&100) >= 0);
        assert!(p.ask(2, "bank") && p.made(2, 200));
        assert!(p.slot_of(&100) != p.slot_of(&200));
        let gone = p.stop("shop");
        assert!(gone.len() == 1 && gone[0] == 100);
        assert!(p.slot_of(&100) < 0 && p.slot_of(&200) >= 0);
        assert!(p.stop("shop").is_empty());

        let mut p = Peds::default();
        p.ask(1, "shop");
        assert!(p.stop("shop").is_empty());
        assert!(!p.wanted(1) && !p.made(1, 100));
        assert!(p.slot_of(&100) < 0);
        p.ask(2, "shop");
        p.failed(2);
        assert!(!p.wanted(2));
        assert!(!p.wanted(0) && !p.ask(0, "shop"));

        let mut p = Peds::default();
        let mut t = 0;
        for _ in 0..K_PER_RESOURCE {
            t += 1;
            assert!(p.ask(t, "a"));
            p.made(t, t);
        }
        t += 1;
        assert!(p.refused("a").is_some() && !p.ask(t, "a"));
        assert!(p.refused("b").is_none());
        p.prune(|r| *r != 5);
        assert!(p.refused("a").is_none() && p.slot_of(&5) < 0);
        t += 1;
        assert!(p.ask(t, "a") && p.refused("a").is_some());
        p.prune(|_| true);
        assert!(p.wanted(t));
        for i in K_PER_RESOURCE..K_IN_ALL {
            t += 1;
            assert!(p.ask(t, &format!("b{}", i)));
        }
        t += 1;
        assert!(p.refused("c").is_some() && !p.ask(t, "c"));
    }

    #[test]
    fn heading_and_anim_params() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        assert!(near(heading(1.5), 1.5));
        assert!(near(heading(-1.5), 4.78319));
        assert!(near(heading(7.0), 0.71681));
        assert!(heading(6.28318531) < 6.2831 && heading(-1e-9) < 6.2832);
        let mut b = [0xCCu8; K_ANIM_BLOCK];
        anim_params(&mut b, 0x1122_3344, 0x5566_7788, 1500);
        let at = |buf: &[u8], off: usize| u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
        assert!(at(&b, 0x08) == 0x1122_3344 && at(&b, 0x0C) == 0x5566_7788);
        assert!(at(&b, 0x18) == 0x3F80_0000 && at(&b, 0x1C) == 0x3F80_0000 && at(&b, 0x38) == 0x4000);
        assert!(at(&b, 0x28) == 1500 && at(&b, 0) == 0 && at(&b, K_ANIM_BLOCK - 4) == 0);
        anim_params(&mut b, 1, 2, -1);
        assert_eq!(at(&b, 0x28), 0xFFFF_FFFF);
    }
}
