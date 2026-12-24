pub const NODE_EMOTE: u8 = 32;
pub const K_LOOK_MS: u64 = 100;
pub const K_START_MS: u64 = 1500;
pub const K_GONE_MS: u64 = 300;
pub const K_LOAD_MS: u64 = 8000;
pub const K_COPY_LOOK_MS: u64 = 500;
pub const K_AGAIN: i32 = 3;
pub const K_SHORT_MS: u32 = 250;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Clip {
    pub dict: u32,
    pub clip: u32,
    pub at: u32,
    pub ms: u32,
}

impl Clip {
    pub fn any(&self) -> bool {
        self.dict != 0 && self.clip != 0
    }
}

pub fn write(c: &Clip) -> Vec<u8> {
    if !c.any() {
        return Vec::new();
    }
    let mut d = vec![0u8; 16];
    let v = [c.dict, c.clip, c.at, c.ms];
    for (i, x) in v.iter().enumerate() {
        d[i * 4..i * 4 + 4].copy_from_slice(&x.to_le_bytes());
    }
    d
}

pub fn read(d: &[u8]) -> Option<Clip> {
    if d.is_empty() {
        return Some(Clip::default());
    }
    if d.len() < 16 {
        return None;
    }
    let c = Clip {
        dict: u32::from_le_bytes(d[0..4].try_into().unwrap()),
        clip: u32::from_le_bytes(d[4..8].try_into().unwrap()),
        at: u32::from_le_bytes(d[8..12].try_into().unwrap()),
        ms: u32::from_le_bytes(d[12..16].try_into().unwrap()),
    };
    if c.any() {
        Some(c)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mine {
    pub now: Clip,
    pub since: u64,
    pub seen_at: u64,
}

impl Mine {
    pub fn start(&mut self, c: Clip, t: u64) {
        self.now = c;
        self.since = t;
        self.seen_at = 0;
    }

    pub fn look(&mut self, plays: bool, able: bool, t: u64) {
        if !self.now.any() {
            return;
        }
        if plays {
            self.seen_at = if t != 0 { t } else { 1 };
        }
        let over = if self.seen_at != 0 {
            t.wrapping_sub(self.seen_at) >= K_GONE_MS
        } else {
            t.wrapping_sub(self.since) >= K_START_MS
        };
        if !able || over {
            self.now = Clip::default();
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct In {
    pub ped: u64,
    pub server: u32,
    pub may_start: bool,
    pub may_go_on: bool,
    pub exists: bool,
    pub loaded: bool,
    pub plays: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    None,
    Ask,
    Play,
    Stop,
    Over,
    GiveUp,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Theirs {
    pub want: Clip,
    pub on: bool,
    pub left: i32,
    pub played: Clip,
    pub ped: u64,
    pub asked_at: u64,
    pub looked_at: u64,
    pub asked: bool,
    pub done: bool,
    pub again: i32,
}

impl Theirs {
    pub fn heard(&mut self, c: Clip) {
        if c == self.want {
            return;
        }
        self.want = c;
        self.asked = false;
        self.done = false;
        self.again = 0;
    }

    pub fn due(&self, now: u64) -> bool {
        if self.on {
            self.want != self.played || now.wrapping_sub(self.looked_at) >= K_COPY_LOOK_MS
        } else {
            self.want.any() && !self.done
        }
    }

    pub fn step(&mut self, i: &In, now: u64) -> Do {
        if i.ped != self.ped {
            self.ped = i.ped;
            self.on = false;
            self.asked = false;
            self.again = 0;
        }
        let age = i.server.wrapping_sub(self.want.at);
        let early = age > 0x8000_0000;
        let time_up = self.want.any()
            && self.want.ms != 0
            && !early
            && age.wrapping_add(K_SHORT_MS) >= self.want.ms;
        if self.on {
            if self.want != self.played || !i.may_go_on {
                self.on = false;
                self.asked = false;
                return Do::Stop;
            }
            if now.wrapping_sub(self.looked_at) < K_COPY_LOOK_MS {
                return Do::None;
            }
            self.looked_at = now;
            if i.plays {
                self.again = 0;
                return Do::None;
            }
            if time_up || self.again >= K_AGAIN {
                self.on = false;
                self.done = true;
                return Do::Over;
            }
            self.again += 1;
            return self.play(age, early, now);
        }
        if !self.want.any() || self.done {
            return Do::None;
        }
        if time_up || !i.exists {
            self.done = true;
            return if i.exists { Do::None } else { Do::GiveUp };
        }
        if !i.may_start {
            return Do::None;
        }
        if !self.asked {
            self.asked = true;
            self.asked_at = now;
            return Do::Ask;
        }
        if i.loaded {
            return self.play(age, early, now);
        }
        if now.wrapping_sub(self.asked_at) < K_LOAD_MS {
            return Do::None;
        }
        self.done = true;
        Do::GiveUp
    }

    fn play(&mut self, age: u32, early: bool, now: u64) -> Do {
        self.on = true;
        self.played = self.want;
        self.looked_at = now;
        self.left = if self.want.ms != 0 {
            self.want.ms.wrapping_sub(if early { 0 } else { age }) as i32
        } else {
            -1
        };
        Do::Play
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Game {
        t: Theirs,
        i: In,
        now: u64,
        loaded_at: u64,
        ends_at: u64,
        clock_off: u32,
        asks: i32,
        plays: i32,
        stops: i32,
        overs: i32,
        gave_up: i32,
        last_ms: i32,
    }

    impl Game {
        fn new() -> Self {
            let mut i = In::default();
            i.ped = 1;
            i.may_start = true;
            i.may_go_on = true;
            i.exists = true;
            Game {
                t: Theirs::default(),
                i,
                now: 0,
                loaded_at: 0,
                ends_at: 0,
                clock_off: 1000,
                asks: 0,
                plays: 0,
                stops: 0,
                overs: 0,
                gave_up: 0,
                last_ms: 0,
            }
        }

        fn run(&mut self, ms: u64) {
            let to = self.now + ms;
            while self.now < to {
                self.i.server = (self.now as u32).wrapping_add(self.clock_off);
                self.i.loaded = self.loaded_at != 0 && self.now >= self.loaded_at;
                self.i.plays = self.ends_at > self.now;
                match self.t.step(&self.i, self.now) {
                    Do::Ask => {
                        self.asks += 1;
                        if self.loaded_at == 0 {
                            self.loaded_at = self.now + 200;
                        }
                    }
                    Do::Play => {
                        self.plays += 1;
                        self.last_ms = self.t.left;
                        self.ends_at = if self.t.left < 0 {
                            u64::MAX
                        } else {
                            self.now + self.t.left as u64
                        };
                    }
                    Do::Stop => {
                        self.stops += 1;
                        self.ends_at = 0;
                    }
                    Do::Over => self.overs += 1,
                    Do::GiveUp => self.gave_up += 1,
                    Do::None => {}
                }
                self.now += 20;
            }
        }
    }

    #[test]
    fn wire_and_mine_look() {
        let c = Clip { dict: 0x0102_0304, clip: 5, at: 6, ms: 0x0100 };
        assert_eq!(write(&c), vec![4, 3, 2, 1, 5, 0, 0, 0, 6, 0, 0, 0, 0, 1, 0, 0]);
        assert_eq!(read(&write(&c)), Some(c));
        assert_eq!(read(&[]), Some(Clip::default()));
        assert_eq!(read(&[1, 2, 3]), None);
        assert!(write(&Clip::default()).is_empty());

        let mut m = Mine::default();
        m.start(c, 1000);
        m.look(false, true, 1100);
        assert!(m.now.any());
        m.look(true, true, 1200);
        m.look(false, true, 1400);
        assert!(m.now.any());
        m.look(false, true, 1500);
        assert!(!m.now.any());
        m.start(c, 2000);
        m.look(true, false, 2100);
        assert!(!m.now.any());
        m.start(c, 3000);
        m.look(false, true, 4400);
        assert!(m.now.any());
        m.look(false, true, 4500);
        assert!(!m.now.any());
    }

    #[test]
    fn held_clip_and_timed_clip_end() {
        let mut a = Game::new();
        a.t.heard(Clip { dict: 1, clip: 2, at: 1000, ms: 0 });
        a.run(5000);
        assert!(a.asks == 1 && a.plays == 1 && a.last_ms == -1 && a.t.on);
        a.t.heard(Clip::default());
        a.run(1000);
        assert!(a.stops == 1 && !a.t.on && a.plays == 1);

        let mut b = Game::new();
        b.t.heard(Clip { dict: 1, clip: 2, at: 1000, ms: 2000 });
        b.run(6000);
        assert!(b.plays == 1 && b.last_ms > 1700 && b.last_ms < 1900 && b.overs == 1 && b.stops == 0 && !b.t.on);
        b.t.heard(Clip { dict: 1, clip: 2, at: 7000, ms: 2000 });
        b.run(4000);
        assert!(b.plays == 2 && b.overs == 2);
        b.t.heard(Clip { dict: 1, clip: 2, at: 1000, ms: 2000 });
        b.run(2000);
        assert!(b.plays == 2);
        b.t.heard(Clip { dict: 1, clip: 2, at: (b.now as u32).wrapping_add(b.clock_off + 40), ms: 2000 });
        b.run(3000);
        assert!(b.plays == 3 && b.last_ms == 2000);
    }

    #[test]
    fn stop_restart_redrop_and_failure_paths() {
        let mut d = Game::new();
        d.t.heard(Clip { dict: 1, clip: 2, at: 1000, ms: 0 });
        d.run(1000);
        d.i.may_start = false;
        d.i.may_go_on = false;
        d.run(1000);
        assert!(d.stops == 1 && !d.t.on);
        d.i.may_start = true;
        d.i.may_go_on = true;
        d.run(1000);
        assert!(d.plays == 2 && d.t.on);
        d.t.heard(Clip { dict: 1, clip: 3, at: 4000, ms: 0 });
        d.run(1000);
        assert!(d.stops == 2 && d.plays == 3 && d.t.played.clip == 3);
        d.i.ped = 2;
        d.ends_at = 0;
        d.run(1000);
        assert!(d.plays == 4 && d.t.on);
        for _ in 0..20 {
            d.ends_at = 0;
            d.run(1500);
        }
        assert!(d.plays == 4 + 20 && d.t.on);

        let mut e = Game::new();
        e.t.heard(Clip { dict: 1, clip: 9, at: 1000, ms: 0 });
        for _ in 0..300 {
            e.ends_at = 0;
            e.run(20);
        }
        assert!(e.plays == 1 + K_AGAIN && e.overs == 1 && !e.t.on);

        let mut f = Game::new();
        f.i.exists = false;
        f.t.heard(Clip { dict: 7, clip: 2, at: 1000, ms: 0 });
        f.run(10000);
        assert!(f.asks == 0 && f.plays == 0 && f.gave_up == 1);

        let mut g = Game::new();
        g.loaded_at = u64::MAX;
        g.t.heard(Clip { dict: 7, clip: 2, at: 1000, ms: 0 });
        g.run(20000);
        assert!(g.asks == 1 && g.plays == 0 && g.gave_up == 1);
    }
}
