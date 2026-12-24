pub const K_SCAN_M: f32 = 250.0;
pub const K_LEAF_M: f32 = 2.0;
pub const K_SAME_M: f32 = 4.0;
pub const K_THEIRS_M: f32 = 8.0;
pub const K_SAME_MS: u64 = 1500;
pub const K_THEIRS_MS: u64 = 3000;
pub const K_BUDGET: i32 = 256;
pub const K_TYPES: i32 = 83;
pub const K_VEHICLE_BLEW: u8 = 1;
pub const K_HARMS: u8 = 2;
pub const K_EVENT_EXPLOSION: u8 = 7;
pub const K_SAID_MS: u64 = 2000;
pub const K_SUMMARY_MS: u64 = 60000;
pub const K_NEAR_VEHICLE_M: f32 = 6.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Seen {
    pub t: u64,
    pub p: [f32; 3],
    pub theirs: bool,
    pub counted: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EventData {
    pub pos: [f32; 3],
    pub kind: i32,
    pub flags: u8,
}

impl EventData {
    pub fn harms(&self) -> bool {
        self.flags & K_HARMS != 0
    }
    pub fn vehicle(&self) -> bool {
        self.flags & K_VEHICLE_BLEW != 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tell {
    pub data: Vec<u8>,
    pub kind: i32,
    pub flags: u8,
    pub log: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub seen: Vec<Seen>,
    pub broken: bool,
    pub told: u64,
    pub shown: u64,
    pub said_at: u64,
    pub sum_at: u64,
    pub sum_told: u64,
    pub sum_shown: u64,
    pub skipped: u64,
    pub sum_skipped: u64,
}

pub fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

pub fn encode_event(pos: [f32; 3], kind: i32, flags: u8) -> Vec<u8> {
    let mut d = Vec::with_capacity(17);
    for v in pos {
        d.extend_from_slice(&v.to_le_bytes());
    }
    d.extend_from_slice(&kind.to_le_bytes());
    d.push(flags);
    d
}

pub fn parse_event(d: &[u8]) -> Option<EventData> {
    if d.len() < 17 {
        return None;
    }
    let mut pos = [0f32; 3];
    for i in 0..3 {
        let at = i * 4;
        pos[i] = f32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]);
    }
    if !pos.iter().all(|v| v.is_finite()) {
        return None;
    }
    let mut kind = i32::from_le_bytes([d[12], d[13], d[14], d[15]]);
    if kind < 0 || kind >= K_TYPES {
        kind = 2;
    }
    Some(EventData {
        pos,
        kind,
        flags: d[16],
    })
}

pub fn find<F>(
    lo: [f32; 3],
    hi: [f32; 3],
    budget: &mut i32,
    out: &mut Vec<[f32; 3]>,
    ask: &mut F,
) -> bool
where
    F: FnMut([f32; 3], [f32; 3]) -> Option<bool>,
{
    if *budget <= 0 || out.len() >= 8 {
        return true;
    }
    *budget -= 1;
    let yes = match ask(lo, hi) {
        Some(v) => v,
        None => return false,
    };
    if !yes {
        return true;
    }
    let mid = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        (lo[2] + hi[2]) / 2.0,
    ];
    if hi[0] - lo[0] <= K_LEAF_M {
        out.push(mid);
        return true;
    }
    for i in 0..8 {
        let a = [
            if i & 1 != 0 { mid[0] } else { lo[0] },
            if i & 2 != 0 { mid[1] } else { lo[1] },
            if i & 4 != 0 { mid[2] } else { lo[2] },
        ];
        let b = [
            if i & 1 != 0 { hi[0] } else { mid[0] },
            if i & 2 != 0 { hi[1] } else { mid[1] },
            if i & 4 != 0 { hi[2] } else { mid[2] },
        ];
        if !find(a, b, budget, out, ask) {
            return false;
        }
    }
    true
}

pub fn type_at<F>(at: [f32; 3], ask: &mut F) -> i32
where
    F: FnMut(i32, [f32; 3], f32) -> Option<bool>,
{
    for t in 0..K_TYPES {
        match ask(t, at, K_LEAF_M * 1.5) {
            None => return -1,
            Some(true) => return t,
            Some(false) => {}
        }
    }
    -1
}

pub fn vehicle_near(at: [f32; 3], vehicles: &[[f32; 3]]) -> bool {
    vehicles
        .iter()
        .any(|&v| dist2(v, at) < K_NEAR_VEHICLE_M * K_NEAR_VEHICLE_M)
}

impl State {
    pub fn forget(&mut self, now: u64) {
        self.seen.retain(|s| {
            let limit = if s.theirs { K_THEIRS_MS } else { K_SAME_MS };
            now.wrapping_sub(s.t) <= limit
        });
    }

    pub fn theirs(&mut self, x: f32, y: f32, z: f32, now: u64) {
        self.seen.push(Seen {
            t: now,
            p: [x, y, z],
            theirs: true,
            counted: false,
        });
    }

    pub fn mark_broken(&mut self, what: &str) -> String {
        self.broken = true;
        format!("explosions: off: {} failed (guarded)", what)
    }

    pub fn summary(&mut self, now: u64) -> Option<String> {
        if now.wrapping_sub(self.sum_at) < K_SUMMARY_MS {
            return None;
        }
        let mut line = None;
        if self.sum_at != 0
            && (self.told != self.sum_told
                || self.shown != self.sum_shown
                || self.skipped != self.sum_skipped)
        {
            line = Some(format!(
                "explosions: last minute: {} told, {} shown, {} of others' seen here and not told",
                self.told.wrapping_sub(self.sum_told),
                self.shown.wrapping_sub(self.sum_shown),
                self.skipped.wrapping_sub(self.sum_skipped)
            ));
        }
        self.sum_at = now;
        self.sum_told = self.told;
        self.sum_shown = self.shown;
        self.sum_skipped = self.skipped;
        line
    }

    pub fn process_found<F>(&mut self, found: &[[f32; 3]], now: u64, mut classify: F) -> Vec<Tell>
    where
        F: FnMut([f32; 3]) -> (i32, u8),
    {
        let mut out = Vec::new();
        for &p in found {
            let mut same = None;
            for (i, s) in self.seen.iter().enumerate() {
                let r = if s.theirs { K_THEIRS_M } else { K_SAME_M };
                if dist2(s.p, p) < r * r {
                    same = Some(i);
                }
            }
            if let Some(i) = same {
                let s = &mut self.seen[i];
                if !s.theirs {
                    s.t = now;
                } else if !s.counted {
                    s.counted = true;
                    self.skipped += 1;
                }
                continue;
            }
            self.seen.push(Seen {
                t: now,
                p,
                theirs: false,
                counted: false,
            });
            let (kind, flags) = classify(p);
            let data = encode_event(p, kind, flags);
            self.told += 1;
            let log = if now.wrapping_sub(self.said_at) >= K_SAID_MS {
                self.said_at = now;
                Some(format!(
                    "explosions: ours at {:.1} {:.1} {:.1} (type {}{}) told ({} told, {} shown so far)",
                    p[0],
                    p[1],
                    p[2],
                    kind,
                    if flags != 0 { ", a vehicle" } else { "" },
                    self.told,
                    self.shown
                ))
            } else {
                None
            };
            out.push(Tell {
                data,
                kind,
                flags,
                log,
            });
        }
        out
    }
}

pub fn play_log(from: u16, ev: &EventData, open: i32, told: u64, shown: u64) -> String {
    format!(
        "explosions: #{}'s at {:.1} {:.1} {:.1} (type {}{}) shown, {} of our cars open to it ({} told, {} shown so far)",
        from,
        ev.pos[0],
        ev.pos[1],
        ev.pos[2],
        ev.kind,
        if ev.vehicle() { ", a vehicle" } else { "" },
        open,
        told,
        shown
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_codec_and_type_rules() {
        let e = encode_event([1.5, -2.0, 3.25], 5, K_VEHICLE_BLEW | K_HARMS);
        assert_eq!(e.len(), 17);
        assert_eq!(&e[0..4], &1.5f32.to_le_bytes());
        assert_eq!(&e[4..8], &(-2.0f32).to_le_bytes());
        assert_eq!(&e[8..12], &3.25f32.to_le_bytes());
        assert_eq!(&e[12..16], &5i32.to_le_bytes());
        assert_eq!(e[16], 3);
        let p = parse_event(&e).unwrap();
        assert_eq!(p.pos, [1.5, -2.0, 3.25]);
        assert_eq!(p.kind, 5);
        assert!(p.harms() && p.vehicle());
        assert!(parse_event(&e[..16]).is_none());
        let mut bad = e.clone();
        bad[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(parse_event(&bad).is_none());
        assert!(parse_event(&e[..17]).is_some());
        for (raw, want) in [(-1i32, 2), (0, 0), (82, 82), (83, 2), (9999, 2)] {
            let mut d = e.clone();
            d[12..16].copy_from_slice(&raw.to_le_bytes());
            assert_eq!(parse_event(&d).unwrap().kind, want);
        }
        let extra = [e.as_slice(), &[9, 9]].concat();
        assert!(parse_event(&extra).is_some());
        assert_eq!(
            play_log(7, &p, 2, 10, 4),
            "explosions: #7's at 1.5 -2.0 3.2 (type 5, a vehicle) shown, 2 of our cars open to it (10 told, 4 shown so far)"
        );
    }

    #[test]
    fn forget_summary_and_broken_latch() {
        let mut st = State::default();
        st.theirs(0.0, 0.0, 0.0, 1000);
        st.seen.push(Seen { t: 2000, p: [1.0; 3], theirs: false, counted: false });
        st.seen.push(Seen { t: 0, p: [2.0; 3], theirs: false, counted: false });
        st.forget(3000);
        assert_eq!(st.seen.len(), 2);
        assert_eq!(st.seen[0].t, 1000);
        st.forget(4000);
        assert_eq!(st.seen.len(), 1);
        assert_eq!(st.seen[0].t, 1000);
        st.forget(4001);
        assert!(st.seen.is_empty());
        st.seen.push(Seen { t: 0, p: [2.0; 3], theirs: false, counted: false });
        st.forget(1500);
        assert_eq!(st.seen.len(), 1);
        st.forget(1501);
        assert!(st.seen.is_empty());

        st.told = 5;
        st.shown = 3;
        st.skipped = 1;
        assert!(st.summary(59999).is_none());
        assert!(st.summary(60000).is_none());
        assert_eq!(st.sum_at, 60000);
        assert_eq!(st.sum_told, 5);
        st.told += 2;
        st.skipped += 1;
        assert!(st.summary(119999).is_none());
        let line = st.summary(120000).unwrap();
        assert_eq!(
            line,
            "explosions: last minute: 2 told, 0 shown, 1 of others' seen here and not told"
        );
        assert!(st.summary(180000).is_none());
        st.shown += 1;
        let line = st.summary(240000).unwrap();
        assert_eq!(
            line,
            "explosions: last minute: 0 told, 1 shown, 0 of others' seen here and not told"
        );
        assert!(!st.broken);
        let log = st.mark_broken("ADD_EXPLOSION");
        assert!(st.broken);
        assert_eq!(log, "explosions: off: ADD_EXPLOSION failed (guarded)");
    }

    #[test]
    fn recursive_find_leaf_budget_cap_and_fault() {
        let point = [3.0f32, 1.0, 2.5];
        let mut ask = |lo: [f32; 3], hi: [f32; 3]| -> Option<bool> {
            Some(
                point[0] >= lo[0]
                    && point[0] <= hi[0]
                    && point[1] >= lo[1]
                    && point[1] <= hi[1]
                    && point[2] >= lo[2]
                    && point[2] <= hi[2],
            )
        };
        let mut out = Vec::new();
        let mut budget = K_BUDGET;
        assert!(find([-4.0; 3], [4.0; 3], &mut budget, &mut out, &mut ask));
        assert_eq!(out, vec![[3.0, 1.0, 3.0]]);
        assert!(budget < K_BUDGET);

        let mut all = |_lo: [f32; 3], _hi: [f32; 3]| Some(true);
        let mut out = Vec::new();
        let mut budget = K_BUDGET;
        assert!(find([-100.0; 3], [100.0; 3], &mut budget, &mut out, &mut all));
        assert_eq!(out.len(), 8);
        let mut out = Vec::new();
        let mut budget = 1;
        let mut asked = 0;
        let mut count = |_lo: [f32; 3], _hi: [f32; 3]| {
            asked += 1;
            Some(true)
        };
        assert!(find([-4.0; 3], [4.0; 3], &mut budget, &mut out, &mut count));
        assert_eq!(budget, 0);
        assert_eq!(asked, 1);
        assert!(out.is_empty());

        let mut fault = |_lo: [f32; 3], _hi: [f32; 3]| -> Option<bool> { None };
        let mut out = Vec::new();
        let mut budget = K_BUDGET;
        assert!(!find([-4.0; 3], [4.0; 3], &mut budget, &mut out, &mut fault));
    }

    #[test]
    fn type_vehicle_and_process_tells() {
        let mut ask = |t: i32, at: [f32; 3], r: f32| -> Option<bool> {
            assert_eq!(at, [5.0, 0.0, 0.0]);
            assert_eq!(r, 3.0);
            Some(t == 7)
        };
        assert_eq!(type_at([5.0, 0.0, 0.0], &mut ask), 7);
        let mut none = |_t: i32, _at: [f32; 3], _r: f32| Some(false);
        assert_eq!(type_at([0.0; 3], &mut none), -1);
        let mut fault = |_t: i32, _at: [f32; 3], _r: f32| -> Option<bool> { None };
        assert_eq!(type_at([0.0; 3], &mut fault), -1);
        assert!(vehicle_near([5.9, 0.0, 0.0], &[[0.0; 3]]));
        assert!(!vehicle_near([6.0, 0.0, 0.0], &[[0.0; 3]]));
        assert!(!vehicle_near([0.0; 3], &[]));

        let mut st = State::default();
        let calls = std::cell::Cell::new(0u32);
        let mut classify = |p: [f32; 3]| -> (i32, u8) {
            calls.set(calls.get() + 1);
            assert_eq!(p, [10.0, 0.0, 0.0]);
            (4, K_VEHICLE_BLEW)
        };
        let tells = st.process_found(&[[10.0, 0.0, 0.0]], 5000, &mut classify);
        assert_eq!(calls.get(), 1);
        assert_eq!(tells.len(), 1);
        assert_eq!(tells[0].data.len(), 17);
        assert_eq!(parse_event(&tells[0].data).unwrap().kind, 4);
        assert_eq!(
            tells[0].log.as_deref().unwrap(),
            "explosions: ours at 10.0 0.0 0.0 (type 4, a vehicle) told (1 told, 0 shown so far)"
        );
        assert_eq!(st.told, 1);
        assert_eq!(st.seen.len(), 1);

        let tells = st.process_found(&[[11.0, 0.0, 0.0]], 6000, &mut classify);
        assert!(tells.is_empty());
        assert_eq!(st.seen[0].t, 6000);
        assert_eq!(calls.get(), 1);

        st.theirs(20.0, 0.0, 0.0, 6100);
        let says = st.process_found(&[[20.0, 0.0, 0.0]], 6200, &mut classify);
        assert!(says.is_empty());
        assert_eq!(st.skipped, 1);
        assert!(st.seen.last().unwrap().counted);
        let says = st.process_found(&[[21.0, 0.0, 0.0]], 6300, &mut classify);
        assert!(says.is_empty());
        assert_eq!(st.skipped, 1);

        let tells = st.process_found(&[[30.0, 0.0, 0.0]], 7000, &mut |_| (1, 0));
        assert_eq!(tells.len(), 1);
        let none_log = st.process_found(&[[40.0, 0.0, 0.0]], 7100, &mut |_| (2, 0));
        assert!(none_log[0].log.is_none());
        let later = st.process_found(&[[50.0, 0.0, 0.0]], 9000, &mut |_| (3, 0));
        assert!(later[0].log.as_ref().unwrap().contains("(4 told, 0 shown so far)"));
        assert_eq!(st.told, 4);
    }
}
