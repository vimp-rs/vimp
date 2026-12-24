const WAIT_MS: u64 = 15_000;
const ASK_AGAIN_MS: u64 = 1000;
const SLOTS: usize = 4;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stamp {
    pub occurrence: u64,
    pub appearance: u64,
    pub life: u64,
    pub timeouts: u32,
}

impl Stamp {
    pub fn begin(&mut self, id: u64) {
        *self = Stamp { occurrence: id, appearance: 0, life: 0, timeouts: 0 };
    }

    pub fn new_appearance(&mut self) {
        self.appearance += 1;
        self.timeouts = 0;
    }

    pub fn revived(&mut self) {
        self.life += 1;
    }

    pub fn timeout(&mut self) {
        if self.timeouts < 4 {
            self.timeouts += 1;
        }
    }

    pub fn use_fallback(&self) -> bool {
        self.timeouts >= 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Waiting,
    Adopt,
    Discard,
}

pub fn complete(asked: Stamp, current: Stamp, present: bool, done: bool) -> Outcome {
    if !done {
        return Outcome::Waiting;
    }
    if !present
        || asked.occurrence == 0
        || asked.occurrence != current.occurrence
        || asked.appearance != current.appearance
        || asked.life != current.life
    {
        return Outcome::Discard;
    }
    Outcome::Adopt
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Ready,
    Queued,
    Retry,
}

#[derive(Debug, Clone, Copy, Default)]
struct Slot {
    model: u64,
    since: u64,
    asked: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Models {
    slots: [Slot; SLOTS],
}

impl Models {
    pub fn poll(&mut self, model: u64, ready: bool, now: u64, mut request: impl FnMut(u64)) -> Load {
        let mut free: Option<usize> = None;
        for i in 0..SLOTS {
            let s = self.slots[i];
            if s.model == model && s.model != 0 {
                if ready {
                    self.slots[i] = Slot::default();
                    return Load::Ready;
                }
                if now.saturating_sub(s.since) >= WAIT_MS {
                    self.slots[i] = Slot::default();
                    return Load::Retry;
                }
                if now.saturating_sub(s.asked) >= ASK_AGAIN_MS {
                    self.slots[i].asked = now;
                    request(model);
                }
                return Load::Queued;
            }
            if s.model == 0 || now.saturating_sub(s.since) >= WAIT_MS {
                free = Some(i);
            }
        }
        if ready {
            return Load::Ready;
        }
        if let Some(i) = free {
            if model != 0 {
                self.slots[i] = Slot { model, since: now, asked: now };
                request(model);
            }
        }
        Load::Queued
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_gate_completion_and_bounded_fallback() {
        let mut current = Stamp::default();
        current.begin(41);
        assert_eq!(complete(current, current, true, false), Outcome::Waiting);
        assert_eq!(complete(current, current, true, true), Outcome::Adopt);
        let mut requested = current;
        current.new_appearance();
        assert_eq!(complete(requested, current, true, true), Outcome::Discard);
        requested = current;
        assert_eq!(complete(requested, current, false, true), Outcome::Discard);
        current.begin(42);
        assert_eq!(complete(requested, current, true, true), Outcome::Discard);
        requested = current;
        current.revived();
        assert_eq!(complete(requested, current, true, true), Outcome::Discard);
        assert_eq!(complete(Stamp::default(), Stamp::default(), true, true), Outcome::Discard);
        assert_eq!(complete(current, current, true, true), Outcome::Adopt);
        requested = current;
        for _ in 0..3 {
            current.timeout();
        }
        assert!(!current.use_fallback());
        current.timeout();
        assert!(current.use_fallback());
        assert_eq!(complete(requested, current, true, true), Outcome::Adopt);
        current.new_appearance();
        assert!(!current.use_fallback());
        current.begin(43);
        assert!(!current.use_fallback());
    }

    #[test]
    fn models_bound_active_requests_and_expire_abandoned() {
        let mut models = Models::default();
        let mut requests = Vec::new();
        for i in 1..=4 {
            assert_eq!(models.poll(i, false, 100, |m| requests.push(m)), Load::Queued);
        }
        assert_eq!(models.poll(5, false, 100, |m| requests.push(m)), Load::Queued);
        assert_eq!(requests.len(), 4);
        assert_eq!(models.poll(6, true, 100, |m| requests.push(m)), Load::Ready);
        assert_eq!(models.poll(1, false, 110, |m| requests.push(m)), Load::Queued);
        assert_eq!(requests.len(), 4);
        assert_eq!(models.poll(1, false, 1100, |m| requests.push(m)), Load::Queued);
        assert_eq!(requests.len(), 5);
        assert_eq!(models.poll(1, true, 1101, |m| requests.push(m)), Load::Ready);
        assert_eq!(models.poll(5, false, 1102, |m| requests.push(m)), Load::Queued);
        assert_eq!(requests.len(), 6);
        assert_eq!(models.poll(2, false, 15100, |m| requests.push(m)), Load::Retry);
        assert_eq!(models.poll(7, false, 15101, |m| requests.push(m)), Load::Queued);
        assert_eq!(requests.len(), 7);
        assert_eq!(models.poll(2, true, 15102, |m| requests.push(m)), Load::Ready);
    }
}
