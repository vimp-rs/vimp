pub const DROPPED_SHOW_MS: u64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    Nothing,
    Show,
    Disconnect,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LostBox {
    pub left: i32,
    pub frac: f32,
    pub dropped: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Watch {
    pub lost_since: u64,
    pub dropped: bool,
}

impl Watch {
    pub fn step(&mut self, now: u64, heard: u64, joined: bool, after_ms: u64, countdown_ms: u64) -> Out {
        if self.dropped {
            return Out::Nothing;
        }
        if !joined || after_ms == 0 {
            let was = self.lost_since != 0;
            self.lost_since = 0;
            return if was { Out::Back } else { Out::Nothing };
        }
        let silent = heard == 0 || (now >= heard && now - heard >= after_ms);
        if !silent {
            if self.lost_since == 0 {
                return Out::Nothing;
            }
            self.lost_since = 0;
            return Out::Back;
        }
        if self.lost_since == 0 {
            self.lost_since = if now == 0 { 1 } else { now };
        }
        if now.saturating_sub(self.lost_since) >= countdown_ms {
            self.dropped = true;
            self.lost_since = 0;
            return Out::Disconnect;
        }
        Out::Show
    }

    pub fn left(&self, now: u64, countdown_ms: u64) -> i32 {
        if self.lost_since == 0 || now < self.lost_since {
            return countdown_ms.div_ceil(1000) as i32;
        }
        let gone = now - self.lost_since;
        if gone >= countdown_ms {
            0
        } else {
            (countdown_ms - gone).div_ceil(1000) as i32
        }
    }

    pub fn frac(&self, now: u64, countdown_ms: u64) -> f32 {
        if self.lost_since == 0 || countdown_ms == 0 || now < self.lost_since {
            return 1.0;
        }
        let gone = now - self.lost_since;
        if gone >= countdown_ms {
            0.0
        } else {
            1.0 - gone as f32 / countdown_ms as f32
        }
    }

    pub fn box_state(&self, now: u64, countdown_ms: u64, dropped_at: u64) -> Option<LostBox> {
        if self.lost_since != 0 {
            Some(LostBox {
                left: self.left(now, countdown_ms),
                frac: self.frac(now, countdown_ms),
                dropped: false,
            })
        } else if self.dropped && now.saturating_sub(dropped_at) < DROPPED_SHOW_MS {
            Some(LostBox {
                left: self.left(now, countdown_ms),
                frac: self.frac(now, countdown_ms),
                dropped: true,
            })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_matches_the_legacy_netlost_checks() {
        let (after, count) = (3000u64, 15000u64);
        {
            let mut w = Watch::default();
            assert_eq!(w.step(1000, 0, false, after, count), Out::Nothing);
            assert_eq!(w.step(1000, 900, true, after, count), Out::Nothing);
            assert_eq!(w.step(3800, 900, true, after, count), Out::Nothing);
            assert_eq!(w.step(3900, 900, true, after, count), Out::Show);
            assert_eq!(w.left(3900, count), 15);
            assert_eq!(w.frac(3900, count), 1.0);
            assert_eq!(w.step(10900, 900, true, after, count), Out::Show);
            assert_eq!(w.left(10900, count), 8);
            assert_eq!(w.step(11000, 10950, true, after, count), Out::Back);
            assert_eq!(w.step(11100, 10950, true, after, count), Out::Nothing);
        }
        {
            let mut w = Watch::default();
            w.step(5000, 1000, true, after, count);
            assert_eq!(w.lost_since, 5000);
            assert_eq!(w.step(19999, 1000, true, after, count), Out::Show);
            assert_eq!(w.left(19999, count), 1);
            assert_eq!(w.step(20000, 1000, true, after, count), Out::Disconnect);
            assert!(w.dropped);
            assert_eq!(w.step(20100, 1000, true, after, count), Out::Nothing);
            assert_eq!(w.step(20200, 20150, true, after, count), Out::Nothing);
        }
        {
            let mut w = Watch::default();
            assert_eq!(w.step(9000, 1000, true, 0, count), Out::Nothing);
            let mut v = Watch::default();
            v.step(5000, 1000, true, after, count);
            assert_eq!(v.step(5100, 1000, false, after, count), Out::Back);
        }
        {
            let mut w = Watch::default();
            assert_eq!(w.step(5000, 0, true, after, count), Out::Show);
            assert_eq!(w.step(5000, 6000, true, after, count), Out::Back);
        }
    }

    #[test]
    fn countdown_and_fraction_track_the_remaining_time() {
        let mut w = Watch::default();
        w.step(5000, 1000, true, 3000, 15000);
        assert_eq!(w.left(5000, 15000), 15);
        assert_eq!(w.left(7500, 15000), 13);
        assert!((w.frac(7500, 15000) - 5.0 / 6.0).abs() < 1e-6);
        assert_eq!(w.left(20000, 15000), 0);
        assert_eq!(w.frac(20000, 15000), 0.0);
        let none = Watch::default();
        assert_eq!(none.left(100, 15000), 15);
        assert_eq!(none.frac(100, 15000), 1.0);
        let zero = Watch { lost_since: 1, dropped: false };
        assert_eq!(zero.left(0, 15000), 15);
        assert_eq!(zero.frac(0, 0), 1.0);
    }
}
