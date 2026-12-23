use std::fmt::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Result {
    #[default]
    Ignore,
    NoPage,
    WaitingSurface,
    WaitingPicture,
    Busy,
    Fence,
    Failed,
    Fresh,
    Repeat,
}

impl Result {
    pub const COUNT: usize = 9;
    pub const NAMES: [&'static str; Result::COUNT] = [
        "ignored",
        "no_page",
        "waiting_surface",
        "waiting_picture",
        "render_busy",
        "fence_wait",
        "draw_failed",
        "fresh",
        "repeat",
    ];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sample {
    pub begin: u64,
    pub entered: u64,
    pub take: u64,
    pub published: u64,
    pub texture_begin: u64,
    pub texture_end: u64,
    pub copy_begin: u64,
    pub copy_end: u64,
    pub record_begin: u64,
    pub submit: u64,
    pub present: u64,
    pub end: u64,
    pub bytes: u64,
    pub generation: u32,
    pub serial: u32,
    pub coalesced: u32,
    pub hr: i32,
    pub replaced_before_draw: bool,
    pub result: Result,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trace {
    pub first: u64,
    pub last: u64,
    pub overwritten: u64,
    pub samples: Vec<Sample>,
}

pub fn coalesced(prev: u32, next: u32) -> u32 {
    let gap = next.wrapping_sub(prev);
    if prev != 0 && next != 0 && gap != 0 && gap < 0x8000_0000 {
        gap - 1
    } else {
        0
    }
}

struct Slots {
    slots: Vec<Sample>,
    count: usize,
    next: usize,
    overwritten: u64,
    first: u64,
    last: u64,
    epoch: u32,
}

pub struct Ring<const CAP: usize = 4096> {
    token: AtomicU32,
    slots: Mutex<Slots>,
}

impl<const CAP: usize> Default for Ring<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> Ring<CAP> {
    pub fn new() -> Self {
        assert!(CAP > 0);
        Ring {
            token: AtomicU32::new(0),
            slots: Mutex::new(Slots {
                slots: vec![Sample::default(); CAP],
                count: 0,
                next: 0,
                overwritten: 0,
                first: 0,
                last: 0,
                epoch: 0,
            }),
        }
    }

    pub fn active(&self) -> u32 {
        self.token.load(Ordering::Acquire)
    }

    pub fn start(&self, now: u64) {
        let mut s = self.lock();
        s.first = now;
        s.last = 0;
        s.count = 0;
        s.next = 0;
        s.overwritten = 0;
        s.epoch = s.epoch.wrapping_add(1);
        if s.epoch == 0 {
            s.epoch = s.epoch.wrapping_add(1);
        }
        let epoch = s.epoch;
        self.token.store(epoch, Ordering::Release);
    }

    pub fn stop(&self, now: u64) {
        if self.token.swap(0, Ordering::AcqRel) == 0 {
            return;
        }
        let mut s = self.lock();
        s.last = now;
    }

    pub fn push(&self, token: u32, sample: Sample) {
        if token == 0 || token != self.active() || sample.result == Result::Ignore {
            return;
        }
        let Some(mut s) = self.try_lock() else {
            return;
        };
        if token == self.active() {
            let index = s.next;
            s.slots[index] = sample;
            s.next = (index + 1) % CAP;
            if s.count < CAP {
                s.count += 1;
            } else {
                s.overwritten += 1;
            }
        }
    }

    pub fn trace(&self) -> Trace {
        let s = self.lock();
        let mut samples = Vec::with_capacity(s.count);
        for i in 0..s.count {
            let index = (s.next + CAP - s.count + i) % CAP;
            samples.push(s.slots[index]);
        }
        samples.sort_by_key(|sample| sample.begin);
        Trace {
            first: s.first,
            last: s.last,
            overwritten: s.overwritten,
            samples,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Slots> {
        match self.slots.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn try_lock(&self) -> Option<MutexGuard<'_, Slots>> {
        match self.slots.try_lock() {
            Ok(guard) => Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }
}

pub fn elapsed(a: u64, b: u64, hz: u64) -> u64 {
    if a == 0 || b < a || hz == 0 {
        return 0;
    }
    let t = (b - a) as u128;
    let whole = (t / hz as u128) * 1_000_000;
    let frac = (t % hz as u128) * 1_000_000 / hz as u128;
    whole.saturating_add(frac).min(u64::MAX as u128) as u64
}

fn percentiles(v: &mut [u64]) -> String {
    if v.is_empty() {
        return "null".to_string();
    }
    v.sort_unstable();
    let p = |n: usize| v[((v.len() * n + 99) / 100) - 1];
    format!(
        "{{\"samples\":{},\"p50\":{},\"p95\":{},\"p99\":{}}}",
        v.len(),
        p(50),
        p(95),
        p(99)
    )
}

fn interval(out: &mut String, name: &str, first: u64, a: u64, b: u64, hz: u64) {
    if a == 0 || a < first || b < a {
        return;
    }
    let _ = write!(
        out,
        ",{{\"name\":\"{}\",\"cat\":\"nui\",\"ph\":\"X\",\"pid\":1,\"tid\":3,\"ts\":{},\"dur\":{}}}",
        name,
        elapsed(first, a, hz),
        elapsed(a, b, hz)
    );
}

pub fn json(t: &Trace, hz: u64) -> String {
    let mut counts = [0u64; Result::COUNT];
    let mut bytes = 0u64;
    let mut coalesced_count = 0u64;
    let mut replaced = 0u64;
    let mut present_other = 0u64;
    let mut age = Vec::new();
    let mut copy = Vec::new();
    let mut submit = Vec::new();
    let mut present = Vec::new();
    let mut take = Vec::new();
    let mut texture = Vec::new();
    for s in &t.samples {
        counts[s.result as usize] += 1;
        bytes = bytes.wrapping_add(s.bytes);
        coalesced_count = coalesced_count.wrapping_add(s.coalesced as u64);
        if s.replaced_before_draw {
            replaced += 1;
        }
        if s.hr != 0 {
            present_other += 1;
        }
        if s.published != 0 && s.take >= s.published {
            take.push(elapsed(s.published, s.take, hz));
        }
        if s.result == Result::Fresh && s.published != 0 && s.submit >= s.published {
            age.push(elapsed(s.published, s.submit, hz));
        }
        if s.copy_begin != 0 && s.copy_end >= s.copy_begin {
            copy.push(elapsed(s.copy_begin, s.copy_end, hz));
        }
        if s.texture_begin != 0 && s.texture_end >= s.texture_begin {
            texture.push(elapsed(s.texture_begin, s.texture_end, hz));
        }
        if s.record_begin != 0 && s.submit >= s.record_begin {
            submit.push(elapsed(s.record_begin, s.submit, hz));
        }
        if s.present != 0 && s.end >= s.present {
            present.push(elapsed(s.present, s.end, hz));
        }
    }
    let take_pct = percentiles(&mut take);
    let age_pct = percentiles(&mut age);
    let texture_pct = percentiles(&mut texture);
    let copy_pct = percentiles(&mut copy);
    let submit_pct = percentiles(&mut submit);
    let present_pct = percentiles(&mut present);
    let mut out = String::with_capacity(600 + t.samples.len() * 480);
    out.push_str("{\"displayTimeUnit\":\"ms\",\"otherData\":{\"app\":\"VI:MP\",\"side\":\"client\",\"nui\":{");
    let _ = write!(
        out,
        "\"duration_us\":{},\"samples\":{},\"overwritten\":{},\"page_bytes\":{},\"coalesced\":{},\"replaced_before_draw\":{},\"present_non_ok\":{}",
        elapsed(t.first, t.last, hz),
        t.samples.len(),
        t.overwritten,
        bytes,
        coalesced_count,
        replaced,
        present_other
    );
    for i in 1..Result::COUNT {
        let _ = write!(out, ",\"{}\":{}", Result::NAMES[i], counts[i]);
    }
    out.push_str(",\"publish_to_take_us\":");
    out.push_str(&take_pct);
    out.push_str(",\"publish_to_submit_us\":");
    out.push_str(&age_pct);
    out.push_str(",\"texture_us\":");
    out.push_str(&texture_pct);
    out.push_str(",\"copy_us\":");
    out.push_str(&copy_pct);
    out.push_str(",\"record_submit_us\":");
    out.push_str(&submit_pct);
    out.push_str(",\"present_us\":");
    out.push_str(&present_pct);
    out.push_str("}},\"traceEvents\":[{\"name\":\"thread_name\",\"ph\":\"M\",\"pid\":1,\"tid\":3,\"args\":{\"name\":\"NUI compositor (CPU)\"}}");
    for s in &t.samples {
        interval(&mut out, "NUI before Present", t.first, s.entered, s.present, hz);
        interval(&mut out, "Ensure page texture", t.first, s.texture_begin, s.texture_end, hz);
        interval(&mut out, "CPU page copy", t.first, s.copy_begin, s.copy_end, hz);
        interval(&mut out, "Record and submit", t.first, s.record_begin, s.submit, hz);
        interval(&mut out, "DXGI Present call", t.first, s.present, s.end, hz);
        let _ = write!(
            out,
            ",{{\"name\":\"{}\",\"cat\":\"nui\",\"ph\":\"i\",\"s\":\"t\",\"pid\":1,\"tid\":3,\"ts\":{},\"args\":{{\"generation\":{},\"picture\":{},\"coalesced\":{},\"page_bytes\":{},\"replaced_before_draw\":{},\"present_hresult\":{}}}}}",
            s.result.name(),
            elapsed(t.first, s.begin, hz),
            s.generation,
            s.serial,
            s.coalesced,
            s.bytes,
            s.replaced_before_draw,
            s.hr
        );
    }
    out.push_str("]}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(presents: u32) -> String {
        let r: Ring<80> = Ring::new();
        let hz = 1_000_000u64;
        let start = hz;
        r.start(start);
        let mut prev = 0u32;
        for i in 0..presents {
            let now = start + (i as u64 * hz) / presents as u64 + 50;
            let picture = i * 8 / presents + 1;
            let mut s = Sample {
                begin: now,
                generation: 1,
                serial: picture,
                result: if picture != prev { Result::Fresh } else { Result::Repeat },
                present: now + 5,
                end: now + 6,
                ..Sample::default()
            };
            if s.result == Result::Fresh {
                s.published = now - 20;
                s.take = now;
                s.copy_begin = now + 1;
                s.copy_end = now + 2;
                s.record_begin = now + 2;
                s.submit = now + 5;
                s.bytes = 32;
            }
            prev = picture;
            r.push(r.active(), s);
        }
        r.stop(start + hz);
        json(&r.trace(), hz)
    }

    #[test]
    fn coalesced_counts_only_wraps_within_a_known_surface_sequence() {
        assert_eq!(coalesced(1, 5), 3);
        assert_eq!(coalesced(0, 100), 0);
        assert_eq!(coalesced(15, 12), 0);
        assert_eq!(coalesced(0xffff_fffe, 1), 2);
        assert_eq!(coalesced(4, 4), 0);
        assert_eq!(coalesced(1, 0x8000_0001), 0);
    }

    #[test]
    fn fixture_traces_report_fresh_repeat_and_stage_percentiles() {
        let fast = fixture(60);
        let slow = fixture(8);
        assert!(fast.contains("\"samples\":60") && fast.contains("\"fresh\":8,\"repeat\":52"));
        assert!(slow.contains("\"samples\":8") && slow.contains("\"fresh\":8,\"repeat\":0"));
        assert!(fast.contains("\"duration_us\":1000000") && slow.contains("\"duration_us\":1000000"));
        assert!(fast.contains("\"publish_to_submit_us\":{\"samples\":8,\"p50\":25,\"p95\":25,\"p99\":25}"));
        assert!(fast.contains("\"publish_to_take_us\":{\"samples\":8,\"p50\":20"));
        assert!(fast.contains("\"page_bytes\":256"));
        assert!(slow.contains("\"record_submit_us\":{\"samples\":8,\"p50\":3"));
        assert!(fast.contains("\"present_us\":{\"samples\":60,\"p50\":1"));
        assert!(fast.contains("\"name\":\"NUI compositor (CPU)\""));
        assert!(fast.contains("\"name\":\"DXGI Present call\",\"cat\":\"nui\""));
        assert!(fast.contains("\"name\":\"fresh\",\"cat\":\"nui\",\"ph\":\"i\",\"s\":\"t\""));
        assert!(!fast.contains("NUI before Present"));
        assert!(fast.ends_with("]}"));
        assert_eq!(elapsed(0, 50, 1_000_000), 0);
        assert_eq!(elapsed(40, 30, 1_000_000), 0);
        assert_eq!(elapsed(1, 1, 0), 0);
        assert_eq!(elapsed(1_000_000, 1_001_500, 1_000_000), 1500);
        assert_eq!(elapsed(1, 251, 1000), 250_000);
        assert_eq!(elapsed(0, 250, 1000), 0);
    }

    #[test]
    fn ring_wraps_overwrites_and_ignores_stale_tokens_and_ignored_samples() {
        let r: Ring<3> = Ring::new();
        assert_eq!(r.active(), 0);
        r.stop(5);
        r.start(10);
        let first = r.active();
        assert_ne!(first, 0);
        let base = Sample {
            result: Result::Fence,
            coalesced: 2,
            replaced_before_draw: true,
            hr: -1,
            ..Sample::default()
        };
        for t in [11u64, 13, 12, 14] {
            r.push(first, Sample { begin: t, ..base });
        }
        r.stop(25);
        r.push(first, Sample { begin: 15, ..base });
        let saved = r.trace();
        assert_eq!(saved.overwritten, 1);
        assert_eq!(saved.samples.len(), 3);
        assert_eq!(saved.samples[0].begin, 12);
        assert_eq!(saved.samples[2].begin, 14);
        assert_eq!(saved.first, 10);
        assert_eq!(saved.last, 25);
        let clip = json(&saved, 1000);
        assert!(clip.contains("\"fence_wait\":3"));
        assert!(clip.contains("\"present_non_ok\":3"));
        assert!(clip.contains("\"coalesced\":6"));
        assert!(clip.contains("\"replaced_before_draw\":3"));
        assert!(clip.contains("\"publish_to_take_us\":null"));
        assert!(clip.contains("\"present_hresult\":-1"));

        r.start(100);
        let second = r.active();
        assert_ne!(first, second);
        r.push(first, Sample { begin: 101, ..base });
        r.push(second, Sample { begin: 102, result: Result::Ignore, ..base });
        r.stop(101);
        let empty = r.trace();
        assert!(empty.samples.is_empty());
        assert_eq!(empty.overwritten, 0);
        assert_eq!(empty.first, 100);
        assert_eq!(empty.last, 101);
        r.start(200);
        r.start(300);
        r.push(second, Sample { begin: 301, ..base });
        r.stop(301);
        assert!(r.trace().samples.is_empty());
    }
}
