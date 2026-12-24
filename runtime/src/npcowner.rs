use std::collections::BTreeMap;

pub const MARGIN: f32 = 20.0;
pub const FORGET_MS: u64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sharer {
    pub id: u16,
    pub pos: [f32; 3],
}

pub fn reaches(from: [f32; 3], at: [f32; 3], radius: f32, margin: f32) -> bool {
    let keep = radius + margin;
    let dx = at[0] - from[0];
    let dy = at[1] - from[1];
    let dz = at[2] - from[2];
    dx * dx + dy * dy + dz * dz <= keep * keep
}

pub fn yields(me: i32, mine: [f32; 3], at: [f32; 3], others: &[Sharer], radius: f32, margin: f32) -> bool {
    if me < 0 {
        return false;
    }
    let ours = reaches(mine, at, radius, margin);
    for s in others {
        if s.id as i32 == me || !reaches(s.pos, at, radius, margin) {
            continue;
        }
        if !ours || (s.id as i32) < me {
            return true;
        }
    }
    false
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sharers {
    seen: BTreeMap<u16, u64>,
}

impl Sharers {
    pub fn saw(&mut self, owner: u16, now: u64) {
        if owner != 0 {
            self.seen.insert(owner, now);
        }
    }

    pub fn is(&self, id: u16, now: u64) -> bool {
        self.seen.get(&id).is_some_and(|t| now.saturating_sub(*t) <= FORGET_MS)
    }

    pub fn forget(&mut self, now: u64) {
        self.seen.retain(|_, t| now.saturating_sub(*t) <= FORGET_MS);
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lower_id_or_out_of_our_reach_owns_the_place() {
        const R: f32 = 120.0;
        let others = [Sharer { id: 3, pos: [0.0, 0.0, 0.0] }];
        let me = [100.0, 0.0, 0.0];
        let near = [50.0, 0.0, 0.0];
        let edge = [135.0, 0.0, 0.0];
        let far = [200.0, 0.0, 0.0];
        assert!(yields(5, me, near, &others, R, MARGIN));
        assert!(yields(5, me, edge, &others, R, MARGIN));
        assert!(!yields(5, me, far, &others, R, MARGIN));
        assert!(!yields(2, me, near, &others, R, MARGIN));
        assert!(!yields(3, me, near, &others, R, MARGIN));
        assert!(!yields(-1, me, near, &others, R, MARGIN));
        assert!(!yields(5, me, near, &[], R, MARGIN));
        assert!(!yields(5, me, [0.0, 0.0, 150.0], &others, R, MARGIN));
        assert!(yields(2, [-500.0, 0.0, 0.0], [-30.0, 0.0, 0.0], &others, R, MARGIN));
        assert!(!yields(2, me, [-30.0, 0.0, 0.0], &others, R, MARGIN));
    }

    #[test]
    fn every_place_has_exactly_one_maker() {
        const R: f32 = 120.0;
        let p1 = [0.0f32, 0.0, 0.0];
        let p2 = [100.0f32, 0.0, 0.0];
        let one = [Sharer { id: 1, pos: p1 }];
        let two = [Sharer { id: 2, pos: p2 }];
        let mut x = -300.0f32;
        while x <= 400.0 {
            let at = [x, 30.0, 0.0];
            let by1 = reaches(p1, at, R, MARGIN) && !yields(1, p1, at, &two, R, MARGIN);
            let by2 = reaches(p2, at, R, MARGIN) && !yields(2, p2, at, &one, R, MARGIN);
            if reaches(p1, at, R, MARGIN) || reaches(p2, at, R, MARGIN) {
                assert_ne!(by1, by2, "x {x}");
            }
            x += 25.0;
        }
    }

    #[test]
    fn car_margin_is_wider() {
        let others = [Sharer { id: 3, pos: [0.0, 0.0, 0.0] }];
        let me = [100.0, 0.0, 0.0];
        assert!(!yields(5, me, [200.0, 0.0, 0.0], &others, 150.0, 25.0));
        assert!(yields(5, me, [-160.0, 0.0, 0.0], &others, 150.0, 25.0));
        let p1 = [0.0f32, 0.0, 0.0];
        let p2 = [100.0f32, 0.0, 0.0];
        let one = [Sharer { id: 1, pos: p1 }];
        let two = [Sharer { id: 2, pos: p2 }];
        let mut x = -400.0f32;
        while x <= 500.0 {
            let at = [x, 40.0, 0.0];
            let by1 = reaches(p1, at, 150.0, 25.0) && !yields(1, p1, at, &two, 150.0, 25.0);
            let by2 = reaches(p2, at, 150.0, 25.0) && !yields(2, p2, at, &one, 150.0, 25.0);
            if reaches(p1, at, 150.0, 25.0) || reaches(p2, at, 150.0, 25.0) {
                assert_ne!(by1, by2, "x {x}");
            }
            x += 25.0;
        }
    }

    #[test]
    fn sharers_forget_after_ten_seconds() {
        let mut s = Sharers::default();
        assert!(!s.is(4, 1000));
        s.saw(4, 1000);
        assert!(s.is(4, 5000));
        assert!(!s.is(4, 1000 + FORGET_MS + 1));
        s.saw(0, 1000);
        assert!(!s.is(0, 1000));
        s.forget(1000 + FORGET_MS + 1);
        assert!(s.is_empty());
    }
}
