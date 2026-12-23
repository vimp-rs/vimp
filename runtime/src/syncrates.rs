pub const KINDS: usize = 6;

pub const POSE: usize = 0;
pub const NPC: usize = 1;
pub const TRAFFIC: usize = 2;
pub const AIM: usize = 3;
pub const CONTROLS: usize = 4;
pub const MOTION: usize = 5;

pub const NAMES: [&str; KINDS] = ["pose", "npc", "traffic", "aim", "controls", "motion"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub convar: &'static str,
    pub lo: i32,
    pub hi: i32,
    pub def: i32,
}

const SPECS: [Spec; KINDS] = [
    Spec { convar: "vimp_pose_hz", lo: 30, hi: 30, def: 30 },
    Spec { convar: "vimp_npc_rate", lo: 1, hi: 60, def: 0 },
    Spec { convar: "vimp_traffic_hz", lo: 1, hi: 60, def: 10 },
    Spec { convar: "vimp_aim_hz", lo: 1, hi: 60, def: 10 },
    Spec { convar: "vimp_controls_hz", lo: 1, hi: 60, def: 10 },
    Spec { convar: "vimp_motion_hz", lo: 1, hi: 60, def: 10 },
];

pub fn spec(k: usize) -> Spec {
    SPECS.get(k).copied().unwrap_or(SPECS[POSE])
}

pub fn number(value: &str) -> i32 {
    let bytes = value.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let start = i;
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    let digits = i;
    let mut accumulator: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        let digit = i64::from(bytes[i] - b'0');
        accumulator = (accumulator * 10 + digit).min(1_000_000);
        i += 1;
    }
    if i == digits || i == start {
        return -1;
    }
    let n = if negative { -accumulator } else { accumulator };
    if n <= 0 {
        return -1;
    }
    if n > 100_000 {
        100_000
    } else {
        n as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rates {
    pub hz: [i32; KINDS],
    pub server: [bool; KINDS],
}

impl Default for Rates {
    fn default() -> Self {
        Rates {
            hz: [0; KINDS],
            server: [false; KINDS],
        }
    }
}

impl Rates {
    pub fn every_ms(&self, k: usize, own: i32) -> f64 {
        let h = if self.hz[k] > 0 {
            self.hz[k]
        } else if own > 0 {
            own
        } else {
            10
        };
        1000.0 / f64::from(h)
    }
}

pub fn clamp_to(v: i32, s: Spec) -> i32 {
    v.clamp(s.lo, s.hi)
}

pub fn read<F>(get: F) -> Rates
where
    F: Fn(&str) -> String,
{
    let mut r = Rates::default();
    let all = number(&get("vimp_sync_hz"));
    for k in 0..KINDS {
        let s = spec(k);
        if s.lo == s.hi {
            r.hz[k] = s.def;
            continue;
        }
        let own = number(&get(s.convar));
        let v = if own > 0 { own } else { all };
        if v > 0 {
            r.hz[k] = clamp_to(v, s);
            r.server[k] = true;
        } else {
            r.hz[k] = s.def;
        }
    }
    r
}

pub fn due(next: &mut f64, now: u64, every: f64) -> bool {
    let t = now as f64;
    if t < *next {
        return false;
    }
    *next = if *next + every > t + every / 2.0 {
        *next + every
    } else {
        t + every / 2.0
    };
    true
}

pub fn list(r: &Rates) -> String {
    let mut out = String::new();
    for k in 0..KINDS {
        if !r.server[k] {
            continue;
        }
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(NAMES[k]);
        out.push(' ');
        out.push_str(&r.hz[k].to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn with(pairs: &[(&str, &str)]) -> Rates {
        let map: HashMap<&str, &str> = pairs.iter().copied().collect();
        read(|name| map.get(name).map(|s| s.to_string()).unwrap_or_default())
    }

    #[test]
    fn defaults_when_server_sets_nothing() {
        let r = with(&[]);
        assert_eq!(r.hz[POSE], 30);
        assert_eq!(r.hz[NPC], 0);
        assert_eq!(r.hz[TRAFFIC], 10);
        assert_eq!(r.hz[AIM], 10);
        assert_eq!(r.hz[CONTROLS], 10);
        assert_eq!(r.hz[MOTION], 10);
        assert_eq!(list(&r), "");
        assert_eq!(r.every_ms(POSE, 10), 1000.0 / 30.0);
        assert_eq!(r.every_ms(NPC, 10), 100.0);
        assert_eq!(r.every_ms(AIM, 10), 100.0);
    }

    #[test]
    fn pose_rate_is_ignored_and_fixed() {
        let r = with(&[("vimp_pose_hz", "128")]);
        assert_eq!(r.hz[POSE], 30);
        assert!(!r.server[POSE]);
        assert!(!r.server[NPC]);
        assert_eq!(r.hz[AIM], 10);
        assert_eq!(list(&r), "");
    }

    #[test]
    fn global_rate_clamps_each_kind_and_lists_them() {
        let r = with(&[("vimp_sync_hz", "128")]);
        assert_eq!(r.hz, [30, 60, 60, 60, 60, 60]);
        assert_eq!(list(&r), "npc 60, traffic 60, aim 60, controls 60, motion 60");
    }

    #[test]
    fn per_kind_convar_wins_and_minimum_applies() {
        let r = with(&[("vimp_sync_hz", "30"), ("vimp_aim_hz", "15"), ("vimp_pose_hz", "500")]);
        assert_eq!(r.hz[POSE], 30);
        assert_eq!(r.hz[AIM], 15);
        assert_eq!(r.hz[NPC], 30);
        let low = with(&[("vimp_sync_hz", "5")]);
        assert_eq!(low.hz[POSE], 30);
        assert_eq!(low.hz[NPC], 5);
        assert_eq!(low.hz[AIM], 5);
        assert_eq!(clamp_to(0, spec(NPC)), 1);
        assert_eq!(clamp_to(100, spec(AIM)), 60);
        let bad = with(&[("vimp_sync_hz", "fast"), ("vimp_pose_hz", "-3")]);
        assert_eq!(bad, with(&[]));
    }

    #[test]
    fn number_parses_whole_numbers_like_strtol() {
        assert_eq!(number(""), -1);
        assert_eq!(number(" 42"), 42);
        assert_eq!(number("42x"), 42);
        assert_eq!(number("+7"), 7);
        assert_eq!(number("0"), -1);
        assert_eq!(number("-5"), -1);
        assert_eq!(number("fast"), -1);
        assert_eq!(number("999999999"), 100_000);
        assert_eq!(number("2147483648"), 100_000);
        assert_eq!(spec(99).convar, "vimp_pose_hz");
    }

    #[test]
    fn due_keeps_average_rate_at_varying_frame_rates() {
        let mut next = 0.0;
        let mut sent = 0;
        let mut t = 0.0;
        for i in 0..600 {
            t += if i % 2 != 0 { 16.0 } else { 17.4 };
            if due(&mut next, t as u64, 1000.0 / 60.0) {
                sent += 1;
            }
        }
        assert!(sent >= 590, "{sent}");
        let mut next = 0.0;
        let mut sent = 0;
        let mut now = 0u64;
        while now < 1000 {
            if due(&mut next, now, 1000.0 / 20.0) {
                sent += 1;
            }
            now += 7;
        }
        assert_eq!(sent, 20);
        let mut next = 0.0;
        let mut sent = 0;
        let mut now = 0u64;
        while now < 1000 {
            if due(&mut next, now, 1000.0 / 128.0) {
                sent += 1;
            }
            now += 16;
        }
        assert_eq!(sent, 63);
    }
}
