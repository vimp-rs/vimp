pub const K_SEND_EVERY_MS: u64 = 120;
pub const K_MAX_COUNT: i32 = 30;
pub const K_GAP_MAX_MS: u32 = 300;
pub const K_EVERY_MIN_MS: u32 = 30;
pub const K_EVERY_MAX_MS: u32 = 150;
pub const K_EXTRA_LATE_MS: u64 = 180;
pub const K_QUEUED_GROUPS: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Count {
    pub pending: i32,
    pub was_shooting: bool,
}

impl Count {
    pub fn sample(&mut self, shooting: bool) -> bool {
        let edge = shooting && !self.was_shooting;
        self.was_shooting = shooting;
        if edge && self.pending < K_MAX_COUNT {
            self.pending += 1;
        }
        edge
    }

    pub fn ready(&self, since_sent_ms: u64) -> bool {
        self.pending > 0 && since_sent_ms >= K_SEND_EVERY_MS
    }

    pub fn take(&mut self) -> u8 {
        let n = self.pending as u8;
        self.pending = 0;
        n
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spread {
    pub left: i32,
    pub next: u64,
    pub every: u32,
    pub at: [f32; 3],
}

impl Spread {
    pub fn start(&mut self, count: i32, gap_ms: u32, target: [f32; 3], now: u64) {
        let count = count.min(K_MAX_COUNT);
        self.left = if count > 1 { count - 1 } else { 0 };
        if self.left == 0 {
            return;
        }
        let gap = if gap_ms == 0 || gap_ms > K_GAP_MAX_MS { K_GAP_MAX_MS } else { gap_ms };
        let mut every = gap / count as u32;
        if every < K_EVERY_MIN_MS {
            every = K_EVERY_MIN_MS;
        }
        if every > K_EVERY_MAX_MS {
            every = K_EVERY_MAX_MS;
        }
        self.every = every;
        self.next = now + every as u64;
        self.at = target;
    }

    pub fn due(&mut self, now: u64) -> bool {
        if self.left <= 0 || now < self.next {
            return false;
        }
        self.left -= 1;
        self.next += self.every as u64;
        true
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Step {
    pub expired: u32,
    pub fire: bool,
    pub at: [f32; 3],
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pending {
    pub groups: [Spread; K_QUEUED_GROUPS],
}

impl Pending {
    pub fn push(&mut self, count: i32, gap_ms: u32, at: [f32; 3], now: u64) -> u32 {
        if count <= 1 {
            return 0;
        }
        for group in self.groups.iter_mut() {
            if group.left != 0 {
                continue;
            }
            group.start(count, gap_ms, at, now);
            return 0;
        }
        (count.min(K_MAX_COUNT) - 1) as u32
    }

    pub fn size(&self) -> u32 {
        let mut total = 0u32;
        for g in &self.groups {
            total += g.left as u32;
        }
        total
    }

    pub fn step(&mut self, now: u64) -> Step {
        let mut out = Step::default();
        let mut first: Option<usize> = None;
        let mut best_next = u64::MAX;
        for (i, group) in self.groups.iter_mut().enumerate() {
            while group.left != 0 && now > group.next && now - group.next > K_EXTRA_LATE_MS {
                group.due(now);
                out.expired += 1;
            }
            if group.left != 0 && (first.is_none() || group.next < best_next) {
                first = Some(i);
                best_next = group.next;
            }
        }
        if let Some(idx) = first {
            let group = &mut self.groups[idx];
            if group.due(now) {
                out.fire = true;
                out.at = group.at;
            }
        }
        out
    }
}

pub fn shot_target(shoot_at: [f32; 3], have_live: bool, live: [f32; 3]) -> [f32; 3] {
    let ok = have_live && live.iter().all(|v| v.is_finite());
    if ok {
        live
    } else {
        shoot_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_groups_edges_and_caps() {
        let mut c = Count::default();
        assert!(c.take() == 0 && !c.ready(500));
        assert!(c.sample(true) && c.ready(120) && c.take() == 1);
        for _ in 0..500 {
            c.sample(true);
        }
        assert!(!c.ready(500) && c.take() == 0);
        c.sample(false);
        c.sample(true);
        c.sample(false);
        c.sample(true);
        assert!(!c.ready(119) && c.ready(120));
        assert!(c.take() == 2 && c.pending == 0);
        c.sample(false);
        c.sample(true);
        c.sample(false);
        assert!(c.ready(120) && c.take() == 1 && !c.ready(500));
        for _ in 0..400 {
            c.sample(false);
            c.sample(true);
        }
        assert_eq!(c.take() as i32, K_MAX_COUNT);
    }

    #[test]
    fn spread_spacing_caps_and_slow_frames() {
        let mut s = Spread::default();
        let at = [1.0f32, 2.0, 3.0];
        s.start(3, 240, at, 1000);
        assert!(s.left == 2 && s.every == 80);
        assert!(!s.due(1079));
        assert!(s.due(1080));
        assert!(!s.due(1100));
        assert!(s.due(1160));
        assert!(!s.due(5000));
        assert!(s.at[0] == 1.0 && s.at[2] == 3.0);

        let mut s = Spread::default();
        let at = [0.0f32; 3];
        s.start(1, 120, at, 0);
        assert!(s.left == 0 && !s.due(1000));
        s.start(0, 120, at, 0);
        assert_eq!(s.left, 0);
        s.start(5, 0, at, 0);
        assert!(s.left == 4 && s.every == 60);
        s.start(100, 120, at, 0);
        assert!(s.left == K_MAX_COUNT - 1 && s.every == K_EVERY_MIN_MS);
        s.start(2, 290, at, 0);
        assert_eq!(s.every, 145);
        s.start(2, 1000, at, 0);
        assert_eq!(s.every, K_EVERY_MAX_MS);

        let mut s = Spread::default();
        s.start(4, 120, [0.0; 3], 1000);
        let mut fired = 0;
        for _ in 0..3 {
            if s.due(1200) {
                fired += 1;
            }
        }
        assert_eq!(fired, 3);
    }

    #[test]
    fn pending_groups_order_expiry_and_overflow() {
        let mut p = Pending::default();
        let a = [1.0f32, 2.0, 3.0];
        let b = [4.0f32, 5.0, 6.0];
        assert!(p.push(3, 120, a, 1000) == 0 && p.push(3, 120, b, 1000) == 0);
        assert_eq!(p.size(), 4);
        assert!(!p.step(1039).fire);
        let first = p.step(1040);
        let second = p.step(1041);
        assert!(first.fire && first.at[0] == 1.0 && second.fire && second.at[0] == 4.0);
        assert!(p.step(1080).fire && p.step(1081).fire && p.size() == 0);
        assert!(!p.step(1400).fire);

        let mut p = Pending::default();
        let at = [0.0f32; 3];
        p.push(3, 120, at, 1000);
        let late = p.step(1221);
        assert!(late.expired == 1 && late.fire && p.size() == 0);
        for _ in 0..K_QUEUED_GROUPS {
            p.push(2, 120, at, 2000);
        }
        assert!(p.push(3, 120, at, 2000) == 2 && p.size() == K_QUEUED_GROUPS as u32);
        let expired = p.step(2400);
        assert!(expired.expired == K_QUEUED_GROUPS as u32 && !expired.fire && p.size() == 0);
    }

    #[test]
    fn shot_target_prefers_live_finite_aim() {
        let shoot = [10.0f32, 0.0, 1.0];
        let live = [0.0f32, 10.0, 1.0];
        let out = shot_target(shoot, true, live);
        assert!(out[0] == 0.0 && out[1] == 10.0);
        let out = shot_target(shoot, false, live);
        assert!(out[0] == 10.0 && out[1] == 0.0);
        let out = shot_target(shoot, true, [f32::NAN, 0.0, 0.0]);
        assert_eq!(out[0], 10.0);
    }
}
