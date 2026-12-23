pub const ELECT_FRAMES: i64 = 60;
pub const LOST_FRAMES: i64 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    id: i64,
    frames: i64,
    last: i64,
}

#[derive(Debug, Default)]
pub struct ThreadElection {
    chosen: Option<i64>,
    chosen_seen: i64,
    elect_start: Option<i64>,
    seen: Vec<Seen>,
}

impl ThreadElection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn chosen(&self) -> Option<i64> {
        self.chosen
    }

    pub fn seen_count(&self) -> usize {
        self.seen.len()
    }

    pub fn observe(&mut self, frame: i64, thread: i64) -> bool {
        if let Some(chosen) = self.chosen {
            if thread == chosen {
                self.chosen_seen = frame;
                return true;
            }
            if frame - self.chosen_seen < LOST_FRAMES {
                return false;
            }
            self.chosen = None;
            self.elect_start = None;
        }
        if self.elect_start.is_none() {
            self.elect_start = Some(frame);
            self.seen.clear();
        }
        match self.seen.iter_mut().find(|entry| entry.id == thread) {
            Some(entry) => {
                if entry.last != frame {
                    entry.frames += 1;
                    entry.last = frame;
                }
            }
            None => self.seen.push(Seen { id: thread, frames: 1, last: frame }),
        }
        let start = self.elect_start.unwrap_or(frame);
        if frame - start < ELECT_FRAMES || self.seen.is_empty() {
            return false;
        }
        let best = self
            .seen
            .iter()
            .copied()
            .max_by(|a, b| {
                if a.frames != b.frames {
                    a.frames.cmp(&b.frames)
                } else {
                    b.id.cmp(&a.id)
                }
            })
            .unwrap();
        self.chosen = Some(best.id);
        self.chosen_seen = frame;
        self.chosen == Some(thread)
    }

    pub fn request_reload_after_tick(&mut self) {
        self.chosen = None;
        self.elect_start = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elects_busiest_thread_after_warmup_and_ignores_same_frame_repeats() {
        let mut election = ThreadElection::new();
        for frame in 0..ELECT_FRAMES {
            assert!(!election.observe(frame, 10));
            assert!(!election.observe(frame, 10));
            assert!(!election.observe(frame, 20));
        }
        assert_eq!(election.seen_count(), 2);
        assert!(election.observe(ELECT_FRAMES, 10));
        assert_eq!(election.chosen(), Some(10));
        assert!(!election.observe(ELECT_FRAMES, 20));
        assert!(election.observe(ELECT_FRAMES + 1, 10));
        assert!(election.observe(ELECT_FRAMES + 2, 10));
    }

    #[test]
    fn tie_goes_to_the_smaller_thread_id() {
        let mut election = ThreadElection::new();
        for frame in 0..ELECT_FRAMES {
            assert!(!election.observe(frame, 30));
            assert!(!election.observe(frame, 12));
        }
        assert!(election.observe(ELECT_FRAMES, 12));
        assert_eq!(election.chosen(), Some(12));
    }

    #[test]
    fn silent_chosen_thread_is_replaced_after_lost_frames() {
        let mut election = ThreadElection::new();
        for frame in 0..ELECT_FRAMES {
            election.observe(frame, 5);
            election.observe(frame, 6);
        }
        assert!(election.observe(ELECT_FRAMES, 5));
        for frame in ELECT_FRAMES + 1..ELECT_FRAMES + 1 + LOST_FRAMES {
            assert!(!election.observe(frame, 6));
        }
        let frame = ELECT_FRAMES + 1 + LOST_FRAMES;
        assert!(!election.observe(frame, 6));
        assert_eq!(election.chosen(), None);
        for next in frame + 1..frame + 1 + ELECT_FRAMES {
            election.observe(next, 6);
        }
        assert!(election.observe(frame + 1 + ELECT_FRAMES, 6));
        assert_eq!(election.chosen(), Some(6));
    }
}
