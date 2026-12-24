use crate::interp::remainder;

pub const KIND_OBJ_MOVED: u8 = 75;
pub const OBJECTS_MOVES: u8 = 2;
pub const AT_REST: u8 = 1;
pub const BODY_LEN: usize = 41;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Msg {
    pub model: u32,
    pub home: [f32; 3],
    pub rest: bool,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
}

impl Default for Msg {
    fn default() -> Self {
        Msg { model: 0, home: [0.0; 3], rest: false, pos: [0.0; 3], rot: [0.0; 3] }
    }
}

pub fn write(m: &Msg) -> [u8; BODY_LEN] {
    let mut b = [0u8; BODY_LEN];
    b[0..4].copy_from_slice(&m.model.to_le_bytes());
    for k in 0..3 {
        b[4 + k * 4..8 + k * 4].copy_from_slice(&m.home[k].to_le_bytes());
    }
    b[16] = if m.rest { AT_REST } else { 0 };
    for k in 0..3 {
        b[17 + k * 4..21 + k * 4].copy_from_slice(&m.pos[k].to_le_bytes());
    }
    for k in 0..3 {
        b[29 + k * 4..33 + k * 4].copy_from_slice(&m.rot[k].to_le_bytes());
    }
    b
}

pub fn read(b: &[u8]) -> Option<Msg> {
    if b.len() < BODY_LEN {
        return None;
    }
    let mut m = Msg::default();
    m.model = u32::from_le_bytes(b[0..4].try_into().unwrap());
    for k in 0..3 {
        m.home[k] = f32::from_le_bytes(b[4 + k * 4..8 + k * 4].try_into().unwrap());
        m.pos[k] = f32::from_le_bytes(b[17 + k * 4..21 + k * 4].try_into().unwrap());
        m.rot[k] = f32::from_le_bytes(b[29 + k * 4..33 + k * 4].try_into().unwrap());
        if !m.home[k].is_finite() || !m.pos[k].is_finite() || !m.rot[k].is_finite() {
            return None;
        }
    }
    m.rest = (b[16] & AT_REST) != 0;
    if m.model == 0 {
        return None;
    }
    Some(m)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub start_m: f32,
    pub nudge_m: f32,
    pub tip_rad: f32,
    pub still_m: f32,
    pub still_rad: f32,
    pub home_ms: u64,
    pub send_ms: u64,
    pub rest_ms: u64,
    pub silent_ms: u64,
    pub match_m: f32,
    pub on_foot_m: f32,
    pub by_car_m: f32,
    pub per_s: f32,
    pub most: i32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            start_m: 0.25,
            nudge_m: 0.05,
            tip_rad: 0.35,
            still_m: 0.02,
            still_rad: 0.03,
            home_ms: 1000,
            send_ms: 100,
            rest_ms: 500,
            silent_ms: 2000,
            match_m: 1.0,
            on_foot_m: 3.0,
            by_car_m: 8.0,
            per_s: 20.0,
            most: 16,
        }
    }
}

pub fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

pub fn turned(a: [f32; 3], b: [f32; 3]) -> f32 {
    let mut m = 0.0f32;
    for i in 0..3 {
        m = m.max(remainder(b[i] - a[i], 6.28318530718).abs());
    }
    m
}

pub fn our_doing(k: &Params, driving: bool, us: f32, nearest_other: f32) -> bool {
    us <= if driving { k.by_car_m } else { k.on_foot_m } && us <= nearest_other
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    New,
    Stands,
    Ours,
    Theirs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Nothing,
    Moves,
    Rests,
}

#[derive(Debug, Clone)]
pub struct Track {
    pub phase: Phase,
    pub known: bool,
    pub home: [f32; 3],
    pub home_rot: [f32; 3],
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub said_pos: [f32; 3],
    pub said_rot: [f32; 3],
    pub still_at: u64,
    pub said_at: u64,
    pub heard_at: u64,
}

impl Default for Track {
    fn default() -> Self {
        Track {
            phase: Phase::New,
            known: false,
            home: [0.0; 3],
            home_rot: [0.0; 3],
            pos: [0.0; 3],
            rot: [0.0; 3],
            said_pos: [0.0; 3],
            said_rot: [0.0; 3],
            still_at: 0,
            said_at: 0,
            heard_at: 0,
        }
    }
}

impl Track {
    pub fn first(&mut self, p: [f32; 3], now: u64) {
        self.home = p;
        self.pos = p;
        self.still_at = now;
    }

    pub fn wants_turn(&self, k: &Params, p: [f32; 3], now: u64) -> bool {
        match self.phase {
            Phase::Ours => true,
            Phase::Stands => apart(self.pos, p) >= k.nudge_m,
            Phase::New => now.saturating_sub(self.still_at) >= k.home_ms,
            Phase::Theirs => false,
        }
    }

    pub fn step(
        &mut self,
        k: &Params,
        p: [f32; 3],
        r: [f32; 3],
        ours: impl FnOnce() -> bool,
        budget: &mut f32,
        now: u64,
    ) -> Say {
        match self.phase {
            Phase::New => {
                if apart(self.pos, p) > k.still_m {
                    self.pos = p;
                    if !self.known {
                        self.home = p;
                    }
                    self.still_at = now;
                } else if now.saturating_sub(self.still_at) >= k.home_ms {
                    self.rot = r;
                    if !self.known {
                        self.home_rot = r;
                    }
                    self.known = true;
                    self.phase = Phase::Stands;
                }
                Say::Nothing
            }
            Phase::Stands => {
                let d = apart(self.pos, p);
                if d < k.nudge_m || (d < k.start_m && turned(self.rot, r) < k.tip_rad) {
                    return Say::Nothing;
                }
                if *budget < 1.0 || !ours() {
                    self.settle(p, now);
                    return Say::Nothing;
                }
                self.phase = Phase::Ours;
                self.still_at = now;
                self.say(p, r, Say::Moves, budget, now)
            }
            Phase::Ours => {
                if apart(self.pos, p) > k.still_m || turned(self.rot, r) > k.still_rad {
                    self.pos = p;
                    self.rot = r;
                    self.still_at = now;
                }
                if now.saturating_sub(self.still_at) >= k.rest_ms {
                    self.phase = Phase::Stands;
                    return self.say(p, r, Say::Rests, budget, now);
                }
                if now.saturating_sub(self.said_at) < k.send_ms
                    || *budget < 1.0
                    || (apart(self.said_pos, p) <= k.still_m && turned(self.said_rot, r) <= k.still_rad)
                {
                    return Say::Nothing;
                }
                self.say(p, r, Say::Moves, budget, now)
            }
            Phase::Theirs => {
                if now.saturating_sub(self.heard_at) >= k.silent_ms {
                    self.settle(p, now);
                }
                Say::Nothing
            }
        }
    }

    pub fn theirs(&mut self, h: [f32; 3], now: u64) {
        self.home = h;
        self.known = true;
        self.phase = Phase::Theirs;
        self.heard_at = now;
    }

    pub fn settle(&mut self, p: [f32; 3], now: u64) {
        self.phase = Phase::New;
        self.pos = p;
        self.still_at = now;
    }

    fn say(&mut self, p: [f32; 3], r: [f32; 3], what: Say, budget: &mut f32, now: u64) -> Say {
        self.pos = p;
        self.rot = r;
        self.said_pos = p;
        self.said_rot = r;
        self.said_at = now;
        *budget -= 1.0;
        what
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Obj {
        k: Params,
        t: Track,
        p: [f32; 3],
        r: [f32; 3],
        ours: bool,
        budget: f32,
        now: u64,
        moves: i32,
        rests: i32,
    }

    impl Obj {
        fn new() -> Self {
            let mut o = Obj {
                k: Params::default(),
                t: Track::default(),
                p: [10.0, 20.0, 30.0],
                r: [0.0; 3],
                ours: true,
                budget: 20.0,
                now: 1000,
                moves: 0,
                rests: 0,
            };
            o.t.first(o.p, o.now);
            o
        }

        fn run(&mut self, ms: u64, vx: f32) {
            let end = self.now + ms;
            while self.now < end {
                self.now += 50;
                self.p[0] += vx * 0.05;
                let ours = self.ours;
                let s = self.t.step(&self.k, self.p, self.r, || ours, &mut self.budget, self.now);
                self.moves += (s == Say::Moves) as i32;
                self.rests += (s == Say::Rests) as i32;
            }
        }
    }

    #[test]
    fn wire_matches_the_41_byte_layout_and_refuses_bad_bodies() {
        let m = Msg { model: 0x0102_0304, home: [1.0, 0.0, 0.0], rest: true, pos: [0.0, -2.0, 0.0], rot: [0.0, 0.0, 0.5] };
        let b = write(&m);
        assert_eq!(b.len(), 41);
        assert_eq!(b[0], 4);
        assert_eq!(b[3], 1);
        assert_eq!(b[16], 1);
        let n = read(&b).unwrap();
        assert_eq!(n.model, m.model);
        assert_eq!(n.home[0], 1.0);
        assert_eq!(n.pos[1], -2.0);
        assert_eq!(n.rot[2], 0.5);
        assert!(n.rest);
        assert!(read(&b[..40]).is_none());
        let bad = Msg { pos: [f32::NAN, 0.0, 0.0], ..m };
        assert!(read(&write(&bad)).is_none());
        let zero = Msg { model: 0, ..m };
        assert!(read(&write(&zero)).is_none());
    }

    #[test]
    fn knocked_object_moves_then_rests_and_can_move_again() {
        let mut o = Obj::new();
        o.run(1500, 0.0);
        assert_eq!(o.t.phase, Phase::Stands);
        assert_eq!(o.moves, 0);
        o.run(1000, 5.0);
        assert!(o.moves >= 8 && o.moves <= 11 && o.rests == 0);
        o.run(1000, 0.0);
        assert_eq!(o.rests, 1);
        assert_eq!(o.t.phase, Phase::Stands);
        assert_eq!(o.t.home[0], 10.0);
        assert!((o.t.said_pos[0] - 15.0).abs() < 0.01);
        o.run(200, 5.0);
        o.run(1000, 0.0);
        assert_eq!(o.rests, 2);
        assert_eq!(o.t.home[0], 10.0);
    }

    #[test]
    fn tipping_over_counts_but_a_tremble_does_not() {
        let mut o = Obj::new();
        o.run(1500, 0.0);
        o.p[0] += 0.04;
        o.run(1000, 0.0);
        assert_eq!(o.moves, 0);
        o.p[0] += 0.04;
        o.r[1] = 1.5;
        o.run(1000, 0.0);
        assert_eq!(o.moves, 1);
        assert_eq!(o.rests, 1);
        assert_eq!(o.t.home_rot[1], 0.0);
    }

    #[test]
    fn another_players_doing_is_never_told() {
        let mut o = Obj::new();
        o.ours = false;
        o.run(1500, 0.0);
        o.run(1000, 5.0);
        o.run(2000, 0.0);
        assert!(o.moves == 0 && o.rests == 0 && o.t.phase == Phase::Stands && o.t.home[0] == 10.0);
        o.ours = true;
        o.run(500, 5.0);
        assert!(o.moves > 0);
    }

    #[test]
    fn theirs_takes_over_and_is_let_go_when_silent() {
        let mut o = Obj::new();
        o.run(1500, 0.0);
        o.run(300, 5.0);
        o.t.theirs([10.0, 20.0, 30.0], o.now);
        let was = o.moves;
        o.run(1500, 5.0);
        assert_eq!(o.moves, was);
        assert_eq!(o.t.phase, Phase::Theirs);
        o.run(2500, 0.0);
        assert_eq!(o.t.phase, Phase::Stands);
        assert_eq!(o.moves, was);
        assert_eq!(o.rests, 0);
    }

    #[test]
    fn still_falling_object_takes_home_where_first_seen() {
        let mut o = Obj::new();
        o.run(500, 3.0);
        o.run(1500, 0.0);
        assert_eq!(o.moves, 0);
        assert!(o.t.known);
        assert!((o.t.home[0] - 11.5).abs() < 0.01);
        assert!(!o.t.wants_turn(&o.k, o.p, o.now + 1));
    }

    #[test]
    fn exhausted_budget_still_sends_the_rest_message() {
        let mut o = Obj::new();
        o.run(1500, 0.0);
        o.budget = 3.0;
        o.run(1000, 5.0);
        o.run(1000, 0.0);
        assert_eq!(o.moves, 3);
        assert_eq!(o.rests, 1);
    }

    #[test]
    fn our_doing_respects_on_foot_and_driving_ranges() {
        let k = Params::default();
        assert!(our_doing(&k, true, 6.0, 20.0));
        assert!(!our_doing(&k, true, 6.0, 5.0));
        assert!(!our_doing(&k, false, 6.0, 20.0));
        assert!(our_doing(&k, false, 1.0, 1e9));
    }

    #[test]
    fn wants_turn_asks_only_when_needed() {
        let k = Params::default();
        let mut t = Track::default();
        t.first([0.0; 3], 100);
        assert!(!t.wants_turn(&k, [0.0; 3], 500));
        assert!(t.wants_turn(&k, [0.0; 3], 1100));
        t.phase = Phase::Stands;
        assert!(!t.wants_turn(&k, [0.04, 0.0, 0.0], 1100));
        assert!(t.wants_turn(&k, [0.05, 0.0, 0.0], 1100));
        t.phase = Phase::Ours;
        assert!(t.wants_turn(&k, [0.0; 3], 1100));
        t.phase = Phase::Theirs;
        assert!(!t.wants_turn(&k, [10.0, 0.0, 0.0], 1100));
    }
}
