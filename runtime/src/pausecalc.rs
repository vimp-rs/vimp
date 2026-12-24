#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    None,
    Stopped,
    Going,
    Slept,
}

#[derive(Debug, Clone)]
pub struct Watch {
    pub stop_ms: i32,
    pub slept_ms: i32,
    pub have: bool,
    pub last_game: i64,
    pub last_wall: u64,
    pub still_since: u64,
    pub paused: bool,
    pub paused_at: u64,
    pub gap_ms: u64,
    pub game_ms: i64,
}

impl Default for Watch {
    fn default() -> Self {
        Watch {
            stop_ms: 300,
            slept_ms: 1000,
            have: false,
            last_game: 0,
            last_wall: 0,
            still_since: 0,
            paused: false,
            paused_at: 0,
            gap_ms: 0,
            game_ms: 0,
        }
    }
}

impl Watch {
    pub fn feed(&mut self, wall: u64, game: i64) -> Event {
        if !self.have {
            self.have = true;
            self.last_game = game;
            self.last_wall = wall;
            return Event::None;
        }
        let dw = if wall > self.last_wall { wall - self.last_wall } else { 0 };
        let dg = game - self.last_game;
        let before = self.last_wall;
        self.last_game = game;
        self.last_wall = wall;
        if dw == 0 {
            return Event::None;
        }
        if dw >= self.slept_ms as u64 && dg * 4 < dw as i64 {
            self.gap_ms = dw;
            self.game_ms = dg;
            self.still_since = 0;
            if self.paused {
                self.paused = false;
            }
            return Event::Slept;
        }
        if dg * 10 > dw as i64 {
            self.still_since = 0;
            if self.paused {
                self.paused = false;
                return Event::Going;
            }
            return Event::None;
        }
        if self.still_since == 0 {
            self.still_since = before;
        }
        if !self.paused && wall - self.still_since >= self.stop_ms as u64 {
            self.paused = true;
            self.paused_at = self.still_since;
            return Event::Stopped;
        }
        Event::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_and_slowed_games_are_not_paused() {
        let mut w = Watch::default();
        let mut t = 1000u64;
        let mut g = 50000i64;
        assert_eq!(w.feed(t, g), Event::None);
        let mut any = false;
        for _ in 0..100 {
            t += 33;
            g += 33;
            any |= w.feed(t, g) != Event::None;
        }
        assert!(!any && !w.paused);
        for _ in 0..30 {
            t += 33;
            g += 7;
            any |= w.feed(t, g) != Event::None;
        }
        assert!(!any);
    }

    #[test]
    fn stopped_then_going_and_slept() {
        let mut w = Watch::default();
        let mut t = 1000u64;
        let mut g = 50000i64;
        w.feed(t, g);
        for _ in 0..10 {
            t += 33;
            g += 33;
            w.feed(t, g);
        }
        let mut e = Event::None;
        let mut passes = 0;
        let last_going = t;
        while e == Event::None && passes < 100 {
            t += 33;
            e = w.feed(t, g);
            passes += 1;
        }
        assert_eq!(e, Event::Stopped);
        assert!(w.paused);
        assert!(passes * 33 >= 300 && passes * 33 < 400);
        assert_eq!(w.paused_at, last_going);
        let mut any = false;
        for _ in 0..60 {
            t += 33;
            any |= w.feed(t, g) != Event::None;
        }
        assert!(!any && w.paused);
        t += 33;
        g += 33;
        assert_eq!(w.feed(t, g), Event::Going);
        assert!(!w.paused);
        t += 33;
        g += 33;
        assert_eq!(w.feed(t, g), Event::None);

        let mut w = Watch::default();
        let mut t = 0u64;
        let mut g = 0i64;
        w.feed(t, g);
        t += 33;
        g += 33;
        w.feed(t, g);
        t += 4700;
        g += 30;
        assert_eq!(w.feed(t, g), Event::Slept);
        t -= 4700;
        assert_eq!(w.gap_ms, 4700);
        assert_eq!(w.game_ms, 30);
        t += 33;
        g += 33;
        assert_eq!(w.feed(t, g), Event::None);
        assert_eq!(w.feed(t + 1500, g + 1500), Event::None);
        let mut t2 = w.last_wall;
        let g2 = w.last_game;
        for _ in 0..20 {
            t2 += 33;
            w.feed(t2, g2);
        }
        assert!(w.paused);
        assert_eq!(w.feed(t2 + 3000, g2), Event::Slept);
        assert!(!w.paused);
    }

    #[test]
    fn short_still_spell_and_backward_clock_do_nothing() {
        let mut w = Watch::default();
        w.feed(0, 0);
        let mut t = 0u64;
        let mut any = false;
        for _ in 0..5 {
            t += 33;
            any |= w.feed(t, 0) != Event::None;
        }
        t += 33;
        any |= w.feed(t, 33) != Event::None;
        assert!(!any && !w.paused);
        let mut w = Watch::default();
        w.feed(1000, 0);
        assert_eq!(w.feed(900, 0), Event::None);
        assert_eq!(w.feed(950, 0), Event::None);
    }
}
