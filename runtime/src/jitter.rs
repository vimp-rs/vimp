use std::collections::VecDeque;

const KEPT: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub min_ms: i32,
    pub max_ms: i32,
    pub interval_ms: i32,
    pub margin_ms: i32,
    pub pct: f32,
    pub window: usize,
    pub rise_rate: f32,
    pub fall_rate: f32,
    pub stall_ms: i32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            min_ms: 120,
            max_ms: 400,
            interval_ms: 50,
            margin_ms: 10,
            pct: 0.9,
            window: 60,
            rise_rate: 0.15,
            fall_rate: 0.03,
            stall_ms: 150,
        }
    }
}

pub fn own_stall(pass_gap_ms: u64, k: &Params) -> bool {
    k.stall_ms > 0 && pass_gap_ms > k.stall_ms as u64
}

#[derive(Debug, Default)]

pub struct Lateness {
    late: VecDeque<i32>,
    scratch: Vec<i32>,
    cached_rank: Option<usize>,
    cached_value: i32,
    pub last_at: u64,
}

impl Lateness {
    pub fn add(&mut self, ms: i32, now: u64, window: usize) {
        let clamped = ms.clamp(-1000, 1000);
        self.late.push_back(clamped);
        while self.late.len() > window {
            self.late.pop_front();
        }
        if self.scratch.len() < self.late.len() {
            self.scratch.resize(self.late.len(), 0);
        }
        self.cached_rank = None;
        self.last_at = now;
    }

    pub fn pct(&mut self, q: f32) -> Option<i32> {
        if self.late.len() < 5 {
            return None;
        }
        let i = (q * (self.late.len() - 1) as f32 + 0.5) as usize;
        if self.cached_rank != Some(i) {
            for (slot, v) in self.scratch.iter_mut().zip(self.late.iter()) {
                *slot = *v;
            }
            let active = &mut self.scratch[..self.late.len()];
            active.sort_unstable();
            self.cached_value = active[i];
            self.cached_rank = Some(i);
        }
        Some(self.cached_value)
    }

    pub fn target(&mut self, k: &Params) -> i32 {
        match self.pct(k.pct) {
            None => k.min_ms,
            Some(lateness) => {
                let want = lateness + k.interval_ms + k.margin_ms;
                want.clamp(k.min_ms, k.max_ms)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Interval {
    ring: [u16; KEPT],
    n: usize,
    at: usize,
    ms: i32,
}

impl Default for Interval {
    fn default() -> Self {
        Interval { ring: [0; KEPT], n: 0, at: 0, ms: 50 }
    }
}

impl Interval {
    pub fn add(&mut self, gap_ms: i32) -> bool {
        if gap_ms <= 0 || gap_ms > 2000 {
            return false;
        }
        self.ring[self.at] = gap_ms as u16;
        self.at = (self.at + 1) % KEPT;
        if self.n < KEPT {
            self.n += 1;
        }
        if self.n >= 5 {
            let mut v = self.ring;
            v[..self.n].sort_unstable();
            self.ms = v[self.n / 2] as i32;
        }
        self.n >= 5 && gap_ms * 2 > self.ms * 3 + 20
    }

    pub fn ms(&self) -> i32 {
        self.ms
    }

    pub fn extra_ms(&self, k: &Params) -> i32 {
        (self.ms - k.interval_ms).clamp(0, 200)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Delay {
    pub ms: f32,
    pub at: u64,
}

impl Default for Delay {
    fn default() -> Self {
        Delay { ms: -1.0, at: 0 }
    }
}

impl Delay {
    pub fn step(&mut self, target: f32, now: u64, k: &Params) -> f32 {
        if self.ms < 0.0 {
            self.ms = target;
        } else {
            let dt = if self.at != 0 && now > self.at {
                (now - self.at).min(100) as f32
            } else {
                0.0
            };
            if target > self.ms {
                self.ms = target.min(self.ms + dt * k.rise_rate);
            } else {
                self.ms = target.max(self.ms - dt * k.fall_rate);
            }
        }
        self.at = now;
        self.ms
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ClockSlew {
    pub offset: f64,
    pub have: bool,
    pub at: u64,
    pub rate: f64,
    pub snap_ms: f64,
}

impl Default for ClockSlew {
    fn default() -> Self {
        ClockSlew { offset: 0.0, have: false, at: 0, rate: 0.05, snap_ms: 250.0 }
    }
}

impl ClockSlew {
    pub fn step(&mut self, want: i64, now: u64) {
        let w = want as f64;
        if !self.have || (w - self.offset).abs() > self.snap_ms {
            self.offset = w;
        } else {
            let dt = if self.at != 0 && now > self.at {
                (now - self.at).min(100) as f64
            } else {
                0.0
            };
            let d = w - self.offset;
            let most = dt * self.rate;
            self.offset += if d > most {
                most
            } else if d < -most {
                -most
            } else {
                d
            };
        }
        self.have = true;
        self.at = now;
    }

    pub fn server_now(&self, now: u64) -> u32 {
        (now as i64 + self.offset.round() as i64) as u32
    }
}

pub fn sender_interval(times: &[u32]) -> i32 {
    if times.len() < 6 {
        return 50;
    }
    let mut gaps = [0i32; 24];
    let mut m = 0usize;
    let start = times.len() - times.len().min(21) + 1;
    let mut i = start;
    while i < times.len() && m < 24 {
        let d = times[i].wrapping_sub(times[i - 1]) as i32;
        if d > 0 && d < 500 {
            gaps[m] = d;
            m += 1;
        }
        i += 1;
    }
    if m < 4 {
        return 50;
    }
    gaps[..m].sort_unstable();
    gaps[m / 2].clamp(5, 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stall_is_gated_by_setting() {
        let k = Params::default();
        assert!(!own_stall(150, &k));
        assert!(own_stall(151, &k));
        let mut off = k;
        off.stall_ms = 0;
        assert!(!own_stall(5000, &off));
    }

    #[test]
    fn lateness_clamps_caps_and_targets_the_percentile() {
        let k = Params::default();
        let mut l = Lateness::default();
        assert_eq!(l.target(&k), k.min_ms);
        assert_eq!(l.pct(0.9), None);
        for ms in [10, 20, 30, 40, 50] {
            l.add(ms, 100, 60);
        }
        assert_eq!(l.pct(0.9), Some(50));
        assert_eq!(l.target(&k), 120);
        l.add(5000, 200, 60);
        l.add(-5000, 300, 60);
        assert_eq!(l.pct(0.0), Some(-1000));
        assert_eq!(l.pct(1.0), Some(1000));
        for i in 0..10 {
            l.add(1000, 400 + i, 8);
        }
        assert_eq!(l.late.len(), 8);
        assert_eq!(l.pct(0.5), Some(1000));
        assert_eq!(l.target(&k), k.max_ms);
        assert_eq!(l.last_at, 409);
    }

    #[test]
    fn interval_medians_gaps_and_flags_loss() {
        let mut iv = Interval::default();
        let mut flags = Vec::new();
        for i in 0..6 {
            flags.push(iv.add(50 + i));
        }
        assert_eq!(flags[0], false);
        assert_eq!(iv.ms(), 53);
        assert!(!iv.add(0));
        assert!(!iv.add(3000));
        assert!(!iv.add(55));
        let mut ten = Interval::default();
        for _ in 0..6 {
            ten.add(100);
        }
        assert_eq!(ten.ms(), 100);
        assert!(ten.add(200));
        assert_eq!(ten.extra_ms(&Params::default()), 50);
    }

    #[test]
    fn delay_moves_toward_target_at_rate_limits() {
        let k = Params::default();
        let mut d = Delay::default();
        assert_eq!(d.step(200.0, 1000, &k), 200.0);
        assert_eq!(d.step(300.0, 1100, &k), 215.0);
        assert_eq!(d.step(100.0, 5000, &k), 212.0);
        assert_eq!(d.step(212.0, 5000, &k), 212.0);
    }

    #[test]
    fn clock_slew_snaps_far_and_eases_near() {
        let mut c = ClockSlew::default();
        c.step(10, 1000);
        assert_eq!(c.offset, 10.0);
        c.step(500, 1050);
        assert_eq!(c.offset, 500.0);
        c.step(490, 1060);
        assert!((c.offset - 499.5).abs() < 1e-6);
        assert_eq!(c.server_now(10), 510);
        let mut n = ClockSlew::default();
        n.step(-40, 10);
        assert_eq!(n.server_now(100), 60);
    }

    #[test]
    fn sender_interval_reads_the_median_gap() {
        assert_eq!(sender_interval(&[0, 50, 100, 150, 200]), 50);
        let t: Vec<u32> = (0..10).map(|i| i * 33).collect();
        assert_eq!(sender_interval(&t), 33);
        let mut lossy: Vec<u32> = (0..8).map(|i| i * 50).collect();
        lossy.push(7 * 50 + 100);
        lossy.push(7 * 50 + 150);
        assert_eq!(sender_interval(&lossy), 50);
        let fast: Vec<u32> = (0..10).map(|i| i * 2).collect();
        assert_eq!(sender_interval(&fast), 5);
        let slow: Vec<u32> = (0..10).map(|i| i * 250).collect();
        assert_eq!(sender_interval(&slow), 100);
    }
}
