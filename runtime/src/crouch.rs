pub const K_DROP_ON: f32 = 0.28;
pub const K_DROP_OFF: f32 = 0.15;
pub const K_HOLD_MS: u64 = 150;
pub const K_MIN_OFF: f32 = 0.15;
pub const K_MAX_OFF: f32 = 1.6;
pub const K_SETTLE: f32 = 0.002;
pub const K_RISE_CAP: f32 = 0.10;
pub const K_RISE_MS: u64 = 3000;
pub const K_SPRINT_UP_MPS: f32 = 3.0;
pub const K_HEAD_CHECK_MS: u64 = 900;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    Pending,
    Lowered,
    Unchanged,
}

#[derive(Debug, Clone, Default)]
pub struct Verify {
    pub lowered: u32,
    pub unchanged: u32,
}

impl Verify {
    pub fn step(&mut self, known: bool, before: f32, after: f32) -> Evidence {
        let drop = before - after;
        if !known
            || !drop.is_finite()
            || before < K_MIN_OFF
            || before > K_MAX_OFF
            || after < K_MIN_OFF
            || after > K_MAX_OFF
            || (drop > 0.10 && drop < 0.20)
        {
            self.lowered = 0;
            self.unchanged = 0;
            return Evidence::Pending;
        }
        if drop >= 0.20 {
            self.unchanged = 0;
            self.lowered += 1;
            return if self.lowered >= 2 { Evidence::Lowered } else { Evidence::Pending };
        }
        self.lowered = 0;
        self.unchanged += 1;
        if self.unchanged >= 2 {
            Evidence::Unchanged
        } else {
            Evidence::Pending
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Head {
    pub stand: f32,
    pub have: bool,
    pub upright: bool,
    pub on: bool,
    pub low_since: u64,
    pub base: f32,
    pub high_low: f32,
    pub high_since: u64,
}

impl Head {
    pub fn reset(&mut self) {
        *self = Head::default();
    }

    pub fn step(&mut self, offset: f32, on_foot: bool, now: u64, drop_on: f32) -> bool {
        self.upright = false;
        if !on_foot || offset < K_MIN_OFF || offset > K_MAX_OFF {
            self.on = false;
            self.low_since = 0;
            self.high_since = 0;
            return false;
        }
        if !self.have {
            self.stand = offset;
            self.base = offset;
            self.have = true;
            self.upright = true;
            self.on = false;
            return false;
        }
        if offset > self.base + K_RISE_CAP {
            if self.high_since == 0 || offset < self.high_low {
                self.high_low = offset;
            }
            if self.high_since == 0 {
                self.high_since = if now != 0 { now } else { 1 };
            }
            if now - self.high_since >= K_RISE_MS {
                self.base = self.high_low;
                self.high_since = 0;
            }
        } else {
            self.high_since = 0;
        }
        let top = self.base + K_RISE_CAP;
        let up = if offset < top { offset } else { top };
        if up > self.stand {
            self.stand = up;
        }
        let drop = self.stand - offset;
        self.upright = drop < K_DROP_OFF;
        if self.on {
            if drop < K_DROP_OFF {
                self.on = false;
                self.low_since = 0;
            }
            return self.on;
        }
        if drop >= drop_on {
            if self.low_since == 0 {
                self.low_since = if now != 0 { now } else { 1 };
            }
            if now - self.low_since >= K_HOLD_MS {
                self.on = true;
            }
        } else {
            self.low_since = 0;
            if offset < self.stand {
                self.stand += (offset - self.stand) * K_SETTLE;
            }
            if self.stand < self.base {
                self.base = self.stand;
            }
        }
        self.on
    }

    pub fn step_default(&mut self, offset: f32, on_foot: bool, now: u64) -> bool {
        self.step(offset, on_foot, now, K_DROP_ON)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Toggle {
    pub on: bool,
    pub since: u64,
    pub taps: i32,
    pub dropped: i32,
}

impl Toggle {
    pub fn step(
        &mut self,
        tapped: bool,
        on_foot: bool,
        sprint_held: bool,
        speed_mps: f32,
        now: u64,
        head_known: bool,
        head_low: bool,
    ) -> bool {
        if !on_foot {
            self.on = false;
            return false;
        }
        if tapped {
            self.taps += 1;
            self.on = !self.on;
            self.since = now;
        }
        if self.on && sprint_held && speed_mps > K_SPRINT_UP_MPS && head_known && !head_low {
            self.on = false;
        }
        if head_known {
            if head_low {
                return true;
            }
            if self.on && now - self.since >= K_HEAD_CHECK_MS {
                self.on = false;
                self.dropped += 1;
            }
        }
        self.on
    }

    pub fn step_simple(&mut self, tapped: bool, on_foot: bool, sprint_held: bool, speed_mps: f32, now: u64) -> bool {
        self.step(tapped, on_foot, sprint_held, speed_mps, now, false, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_needs_two_consistent_reads() {
        let mut reads = Verify::default();
        assert_eq!(reads.step(true, 0.9, 0.9), Evidence::Pending);
        assert_eq!(reads.step(false, 0.9, 0.0), Evidence::Pending);
        assert_eq!(reads.step(true, 0.9, 0.9), Evidence::Pending);
        assert_eq!(reads.step(true, 0.9, 0.9), Evidence::Unchanged);
        assert_eq!(reads.step(true, 0.9, 0.75), Evidence::Pending);
        assert_eq!(reads.step(true, 0.9, 0.5), Evidence::Pending);
        assert_eq!(reads.step(true, 0.9, 0.5), Evidence::Lowered);
        let mut new_body = Verify::default();
        assert_eq!(new_body.step(true, 0.9, 0.9), Evidence::Pending);
    }

    #[test]
    fn head_ignores_walk_bob_and_learns_standing_height() {
        let mut h = Head::default();
        let mut t = 1000u64;
        let mut any = false;
        for i in 0..300 {
            any |= h.step_default(0.65 + (i % 7) as f32 * 0.01, true, t);
            t += 16;
        }
        assert!(!any && h.have && h.stand >= 0.7);
    }

    #[test]
    fn head_holds_low_before_counting_and_on_foot_only() {
        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.70, true, t);
            t += 16;
        }
        assert!(!h.step_default(0.30, true, t));
        t += 100;
        assert!(!h.step_default(0.30, true, t));
        t += 60;
        assert!(h.step_default(0.30, true, t));
        let mut still = true;
        for _ in 0..3000 {
            t += 16;
            still &= h.step_default(0.30, true, t);
        }
        assert!(still);
        t += 16;
        assert!(h.step_default(0.50, true, t));
        t += 16;
        assert!(!h.step_default(0.68, true, t));

        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.70, true, t);
            t += 16;
        }
        h.step_default(0.30, true, t);
        t += 100;
        assert!(!h.step_default(0.70, true, t));
        t += 200;
        assert!(!h.step_default(0.30, true, t));

        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.70, true, t);
            t += 16;
        }
        h.step_default(0.30, true, t);
        t += 200;
        assert!(h.step_default(0.30, true, t));
        t += 16;
        assert!(!h.step_default(0.30, false, t));
        t += 16;
        assert!(!h.step_default(0.0, true, t));
        assert!(!h.step_default(3.0, true, t));
    }

    #[test]
    fn head_follows_lower_stance_and_higher_stance() {
        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.70, true, t);
            t += 16;
        }
        for _ in 0..2000 {
            h.step_default(0.62, true, t);
            t += 16;
        }
        assert!(h.stand < 0.66);
        let mut any = false;
        for _ in 0..100 {
            any |= h.step_default(0.62, true, t);
            t += 16;
        }
        assert!(!any);

        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.70, true, t);
            t += 16;
        }
        h.step(0.50, true, t, 0.15);
        t += 200;
        assert!(h.step(0.50, true, t, 0.15));

        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.50, true, t);
            t += 16;
        }
        for _ in 0..250 {
            h.step_default(0.80, true, t);
            t += 16;
        }
        assert!(h.stand > 0.79);
        h.step_default(0.45, true, t + 16);
        t += 216;
        assert!(h.step_default(0.45, true, t));
    }

    #[test]
    fn head_ignores_climbed_cab_and_punch_spikes() {
        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.53, true, t);
            t += 16;
        }
        for _ in 0..260 {
            h.step_default(0.81, false, t);
            t += 16;
        }
        assert!(h.stand < 0.55);
        let mut any = false;
        for _ in 0..1000 {
            any |= h.step_default(0.50, true, t);
            t += 16;
        }
        assert!(!any);

        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.50, true, t);
            t += 16;
        }
        for _ in 0..40 {
            h.step_default(0.90, true, t);
            t += 16;
        }
        assert!(h.stand < 0.62);
        let mut any = false;
        for _ in 0..1000 {
            any |= h.step_default(0.50, true, t);
            t += 16;
        }
        assert!(!any);
    }

    #[test]
    fn head_repeated_punches_do_not_add_up() {
        let mut h = Head::default();
        let mut t = 1000u64;
        for _ in 0..60 {
            h.step_default(0.50, true, t);
            t += 16;
        }
        for _ in 0..20 {
            for _ in 0..30 {
                h.step_default(0.90, true, t);
                t += 16;
            }
            for _ in 0..20 {
                h.step_default(0.50, true, t);
                t += 16;
            }
        }
        let mut any = false;
        for _ in 0..100 {
            any |= h.step_default(0.50, true, t);
            t += 16;
        }
        assert!(!any);
        let mut down = false;
        for _ in 0..30 {
            down = h.step_default(0.20, true, t);
            t += 16;
        }
        assert!(down);
        let mut up = true;
        for _ in 0..30 {
            up = h.step_default(0.50, true, t);
            t += 16;
        }
        assert!(!up);
    }

    #[test]
    fn toggle_taps_sprints_head_check_and_drop() {
        let mut c = Toggle::default();
        let mut t = 1000u64;
        assert!(!c.step_simple(false, true, false, 0.0, t));
        t += 16;
        assert!(c.step_simple(true, true, false, 0.0, t));
        t += 500;
        assert!(c.step_simple(false, true, false, 1.0, t));
        t += 16;
        assert!(!c.step_simple(true, true, false, 0.5, t));
        t += 16;
        c.step_simple(true, true, false, 0.0, t);
        t += 16;
        assert!(!c.step(false, true, true, 4.0, t, true, false));
        t += 16;
        c.step_simple(true, true, false, 0.0, t);
        t += 16;
        assert!(!c.step_simple(false, false, false, 0.0, t));
        t += 16;
        assert!(!c.step_simple(false, true, false, 0.0, t));
        t += 16;
        c.step_simple(true, true, false, 0.0, t);
        t += 300;
        assert!(c.step(false, true, false, 0.0, t, true, false));
        t += 700;
        assert!(!c.step(false, true, false, 0.0, t, true, false));
        assert_eq!(c.dropped, 1);
        t += 16;
        assert!(c.step(false, true, false, 0.0, t, true, true));
        assert_eq!(c.taps, 5);
    }

    fn toggle_follows_head_card_while_crouched() {
        let mut h = Head::default();
        let mut c = Toggle::default();
        let mut t = 1000u64;
        let mut frame = |h: &mut Head, c: &mut Toggle, off: f32, tap: bool, sprint: bool, speed: f32, t: &mut u64| {
            *t += 16;
            let low = h.step_default(off, true, *t);
            c.step(tap, true, sprint, speed, *t, h.have && (h.upright || low), low)
        };
        for _ in 0..60 {
            frame(&mut h, &mut c, 0.51, false, false, 0.0, &mut t);
        }
        let mut held = frame(&mut h, &mut c, 0.51, true, false, 0.0, &mut t);
        for _ in 0..28 {
            held &= frame(&mut h, &mut c, 0.51, false, false, 0.0, &mut t);
        }
        for _ in 0..15 {
            held &= frame(&mut h, &mut c, 0.36, false, false, 0.0, &mut t);
        }
        for _ in 0..13 {
            held &= frame(&mut h, &mut c, 0.13, false, false, 0.0, &mut t);
        }
        for _ in 0..300 {
            held &= frame(&mut h, &mut c, 0.0, false, false, 0.0, &mut t);
        }
        assert!(held);
        let mut walked = true;
        for i in 0..300 {
            walked &= frame(&mut h, &mut c, 0.05 + (i % 6) as f32 * 0.015, false, false, 1.5, &mut t);
        }
        assert!(walked);
        let mut ran = true;
        for _ in 0..200 {
            ran &= frame(&mut h, &mut c, 0.02, false, true, 4.5, &mut t);
        }
        assert!(ran);
        let mut stood = !frame(&mut h, &mut c, -0.04, true, false, 0.0, &mut t);
        for _ in 0..30 {
            stood &= !frame(&mut h, &mut c, 0.12, false, false, 0.0, &mut t);
        }
        for _ in 0..15 {
            stood &= !frame(&mut h, &mut c, 0.36, false, false, 0.0, &mut t);
        }
        for _ in 0..200 {
            stood &= !frame(&mut h, &mut c, 0.49, false, false, 0.0, &mut t);
        }
        assert!(stood && c.dropped == 0);

        let mut h = Head::default();
        let mut c = Toggle::default();
        let mut t = 1000u64;
        let mut frame = |h: &mut Head, c: &mut Toggle, off: f32, tap: bool, t: &mut u64| {
            *t += 16;
            let low = h.step_default(off, true, *t);
            c.step(tap, true, false, 0.0, *t, h.have && (h.upright || low), low)
        };
        for _ in 0..60 {
            frame(&mut h, &mut c, 0.51, false, &mut t);
        }
        frame(&mut h, &mut c, 0.51, true, &mut t);
        let mut on = true;
        for _ in 0..100 {
            on = frame(&mut h, &mut c, 0.51, false, &mut t);
        }
        assert!(!on && c.dropped == 1);

        let mut h = Head::default();
        let mut c = Toggle::default();
        let mut t = 1000u64;
        let mut frame = |h: &mut Head, c: &mut Toggle, off: f32, tap: bool, sprint: bool, speed: f32, t: &mut u64| {
            *t += 16;
            let low = h.step_default(off, true, *t);
            c.step(tap, true, sprint, speed, *t, h.have && (h.upright || low), low)
        };
        for _ in 0..60 {
            frame(&mut h, &mut c, 0.70, false, false, 0.0, &mut t);
        }
        frame(&mut h, &mut c, 0.70, true, false, 0.0, &mut t);
        for _ in 0..30 {
            frame(&mut h, &mut c, 0.30, false, false, 0.0, &mut t);
        }
        let mut ran = true;
        for _ in 0..200 {
            ran &= frame(&mut h, &mut c, 0.30, false, true, 4.5, &mut t);
        }
        assert!(ran);
        let mut up = true;
        for _ in 0..10 {
            up = frame(&mut h, &mut c, 0.70, false, true, 6.0, &mut t);
        }
        assert!(!up);
    }
}
