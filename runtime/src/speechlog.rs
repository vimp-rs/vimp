use std::collections::BTreeSet;

pub const K_PLAYING_CONTEXT: u64 = 0x56C92433B5671DD7;
pub const K_AMBIENT_PLAYING: u64 = 0x66F840526F8D374B;
pub const K_SCRIPTED_PLAYING: u64 = 0x338F7B0B33655E72;
pub const K_EVERY_MS: u64 = 100;
pub const K_MAX_LINES: i32 = 200;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub broken: bool,
    pub now: u32,
    pub step_at: u64,
    pub sum_at: u64,
    pub lines: i32,
    pub said: u32,
    pub said_minute: u32,
    pub not_logged: u32,
    pub contexts: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Faulted,
    Summary {
        said_minute: u32,
        said: u32,
        contexts: usize,
        not_logged: bool,
    },
    Says {
        ctx: u32,
        ambient: bool,
        scripted: bool,
        pos: [f32; 3],
        last_logged: bool,
    },
}

pub fn summary_line(said_minute: u32, said: u32, contexts: usize, not_logged: bool) -> String {
    format!(
        "speech: ours said {} lines this minute, {} so far, {} different contexts{}",
        said_minute,
        said,
        contexts,
        if not_logged { " (some not logged one by one)" } else { "" }
    )
}

pub fn says_line(
    ctx: u32,
    ambient: bool,
    scripted: bool,
    pos: [f32; 3],
    last_logged: bool,
) -> String {
    format!(
        "speech: ours says context 0x{:08X} ({}) at {:.1} {:.1} {:.1}{}",
        ctx,
        if ambient {
            "ambient"
        } else if scripted {
            "scripted"
        } else {
            "neither ambient nor scripted"
        },
        pos[0],
        pos[1],
        pos[2],
        if last_logged {
            " (last such line; the minute summaries go on)"
        } else {
            ""
        }
    )
}

pub const FAULT_LINE: &str = "speech: off: reading our ped's speech faulted (guarded)";

impl State {
    pub fn step<R, P>(&mut self, now: u64, mut read: R, mut pos: P) -> Vec<Event>
    where
        R: FnMut() -> Option<(u32, bool, bool)>,
        P: FnMut() -> [f32; 3],
    {
        let mut events = Vec::new();
        if self.broken || now.wrapping_sub(self.step_at) < K_EVERY_MS {
            return events;
        }
        self.step_at = now;
        if now.wrapping_sub(self.sum_at) >= 60000 {
            if self.sum_at != 0 && self.said_minute != 0 {
                events.push(Event::Summary {
                    said_minute: self.said_minute,
                    said: self.said,
                    contexts: self.contexts.len(),
                    not_logged: self.not_logged > 0,
                });
            }
            self.said_minute = 0;
            self.sum_at = now;
        }
        let (ctx, ambient, scripted) = match read() {
            Some(v) => v,
            None => {
                self.broken = true;
                events.push(Event::Faulted);
                return events;
            }
        };
        if ctx == self.now {
            return events;
        }
        self.now = ctx;
        if ctx == 0 {
            return events;
        }
        self.said += 1;
        self.said_minute += 1;
        self.contexts.insert(ctx);
        if self.lines >= K_MAX_LINES {
            self.not_logged += 1;
            return events;
        }
        self.lines += 1;
        events.push(Event::Says {
            ctx,
            ambient,
            scripted,
            pos: pos(),
            last_logged: self.lines == K_MAX_LINES,
        });
        events
    }

    pub fn lines(events: &[Event]) -> Vec<String> {
        events
            .iter()
            .map(|e| match e {
                Event::Faulted => FAULT_LINE.to_string(),
                Event::Summary {
                    said_minute,
                    said,
                    contexts,
                    not_logged,
                } => summary_line(*said_minute, *said, *contexts, *not_logged),
                Event::Says {
                    ctx,
                    ambient,
                    scripted,
                    pos,
                    last_logged,
                } => says_line(*ctx, *ambient, *scripted, *pos, *last_logged),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_log_counts_and_lines() {
        let mut s = State::default();
        let p = [1.0f32, 2.5, -3.25];
        assert!(s.step(50, || Some((1, true, false)), || p).is_empty());
        assert_eq!(s.step_at, 0);
        let ev = s.step(100, || Some((1, true, false)), || p);
        assert_eq!(ev.len(), 1);
        match &ev[0] {
            Event::Says { ctx: 1, ambient: true, scripted: false, last_logged: false, .. } => {}
            _ => panic!("wrong event"),
        }
        assert_eq!(
            State::lines(&ev),
            vec!["speech: ours says context 0x00000001 (ambient) at 1.0 2.5 -3.2".to_string()]
        );
        assert_eq!(s.lines, 1);
        assert_eq!(s.said, 1);
        assert!(s.step(150, || Some((1, true, false)), || p).is_empty());
        assert_eq!(s.said, 1);
        assert_eq!(s.step(200, || Some((0, false, false)), || p).len(), 0);
        assert_eq!(s.now, 0);
        let ev = s.step(300, || Some((2, false, true)), || p);
        assert_eq!(ev.len(), 1);
        assert_eq!(
            State::lines(&ev)[0],
            "speech: ours says context 0x00000002 (scripted) at 1.0 2.5 -3.2"
        );
        assert_eq!(s.said, 2);
        assert_eq!(s.contexts.len(), 2);
        let ev = s.step(60100, || Some((3, false, false)), || p);
        assert_eq!(ev.len(), 1);
        assert_eq!(s.sum_at, 60100);
        assert_eq!(s.said_minute, 1);
        assert_eq!(
            State::lines(&ev)[0],
            "speech: ours says context 0x00000003 (neither ambient nor scripted) at 1.0 2.5 -3.2"
        );
        let ev = s.step(120100, || Some((4, true, true)), || p);
        assert_eq!(ev.len(), 2);
        assert_eq!(
            State::lines(&ev)[0],
            "speech: ours said 1 lines this minute, 3 so far, 3 different contexts"
        );
        assert_eq!(
            State::lines(&ev)[1],
            "speech: ours says context 0x00000004 (ambient) at 1.0 2.5 -3.2"
        );
        assert_eq!(s.said_minute, 1);
        assert_eq!(s.sum_at, 120100);
        assert_eq!(s.said, 4);
        assert_eq!(s.contexts.len(), 4);

        let mut fault = State::default();
        let ev = fault.step(100, || None, || p);
        assert_eq!(ev, vec![Event::Faulted]);
        assert!(fault.broken);
        assert!(fault.step(500, || Some((9, false, false)), || p).is_empty());
    }

    #[test]
    fn speech_log_line_cap_and_summary_flag() {
        let mut s = State::default();
        let mut t = 0u64;
        for i in 1..=200u32 {
            t += 100;
            let ev = s.step(t, || Some((i, true, false)), || [0.0; 3]);
            assert_eq!(ev.len(), 1);
            match &ev[0] {
                Event::Says { last_logged, .. } => assert_eq!(*last_logged, i == 200),
                _ => panic!("expected says"),
            }
        }
        t += 100;
        assert!(s.step(t, || Some((201, true, false)), || [0.0; 3]).is_empty());
        assert_eq!(s.lines, 200);
        assert_eq!(s.not_logged, 1);
        assert_eq!(s.said, 201);
        assert!(s.step(70000, || Some((201, true, false)), || [0.0; 3]).is_empty());
        assert_eq!(s.sum_at, 70000);
        assert_eq!(s.said_minute, 0);
        let ev = s.step(70100, || Some((202, true, false)), || [0.0; 3]);
        assert!(ev.is_empty());
        assert_eq!(s.said, 202);
        assert_eq!(s.not_logged, 2);
        assert_eq!(s.lines, 200);
        let ev = s.step(130000, || Some((202, true, false)), || [0.0; 3]);
        assert_eq!(ev.len(), 1);
        assert_eq!(
            State::lines(&ev)[0],
            "speech: ours said 1 lines this minute, 202 so far, 202 different contexts (some not logged one by one)"
        );
        assert_eq!(s.said_minute, 0);
        assert_eq!(s.lines, 200);
    }
}
