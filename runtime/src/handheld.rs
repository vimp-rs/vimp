pub const AWAY: i32 = -1;

pub fn known(s: i32) -> i32 {
    match s {
        0 | 4 | 5 | 9 | 13 | 14 => s,
        _ => AWAY,
    }
}

pub fn from_flag(flags: u8) -> i32 {
    known(flags as i32 - 1)
}

pub fn closing(s: i32) -> bool {
    s == 5 || s == 14
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Make,
    Change,
    Drop,
}

#[derive(Debug, Clone)]
pub struct Copy {
    pub ours: bool,
    pub confirmed: bool,
    pub contested: bool,
    pub desired: i32,
    pub put: i32,
    pub prior: i32,
    pub attempts: u32,
    pub next: u64,
    pub cleanup_since: u64,
}

impl Default for Copy {
    fn default() -> Self {
        Copy {
            ours: false,
            confirmed: false,
            contested: false,
            desired: AWAY,
            put: AWAY,
            prior: AWAY,
            attempts: 0,
            next: 0,
            cleanup_since: 0,
        }
    }
}

impl Copy {
    pub fn desire(&mut self, want: i32) {
        if self.desired == want {
            return;
        }
        self.desired = want;
        self.attempts = 0;
        self.next = 0;
        self.cleanup_since = 0;
        if want == AWAY {
            self.contested = false;
        }
    }

    pub fn due(&self, now: u64) -> bool {
        (self.ours || (self.desired != AWAY && !self.contested)) && now >= self.next
    }

    pub fn decide(&mut self, now: u64, actual: i32, same_model: bool) -> Action {
        self.next = now + 1000;
        if self.ours && actual != AWAY {
            if !same_model || (actual != self.put && actual != self.prior) {
                self.ours = false;
                self.contested = self.desired != AWAY;
                return Action::None;
            }
            if actual == self.put {
                self.confirmed = true;
                self.prior = AWAY;
            }
        }
        if self.desired == AWAY {
            if self.ours && same_model && (actual != AWAY || !self.confirmed) {
                return Action::Drop;
            }
            self.ours = false;
            return Action::None;
        }
        if self.contested {
            return Action::None;
        }
        if (!self.ours && actual != AWAY) || (self.ours && self.confirmed && actual == AWAY) {
            self.ours = false;
            self.contested = true;
            return Action::None;
        }
        if actual == self.desired {
            self.attempts = 0;
            return Action::None;
        }
        if actual == AWAY && closing(self.desired) {
            return Action::None;
        }
        if self.attempts >= 4 {
            return Action::None;
        }
        let delay = 1000u64 << self.attempts;
        self.attempts += 1;
        self.next = now + delay;
        if actual == AWAY {
            Action::Make
        } else {
            Action::Change
        }
    }

    pub fn submitted(&mut self, a: Action, actual: i32) {
        match a {
            Action::Make => {
                self.ours = true;
                self.confirmed = false;
                self.put = self.desired;
                self.prior = AWAY;
            }
            Action::Change => {
                self.confirmed = false;
                self.put = self.desired;
                self.prior = actual;
            }
            Action::Drop => {
                self.ours = false;
                self.confirmed = false;
                self.put = AWAY;
                self.prior = AWAY;
                self.attempts = 0;
            }
            Action::None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_states_and_flags() {
        for i in -256..512 {
            let expected = if matches!(i, 0 | 4 | 5 | 9 | 13 | 14) { i } else { AWAY };
            assert_eq!(known(i), expected, "i {i}");
        }
        for i in 0..256 {
            assert_eq!(from_flag(i as u8), known(i - 1));
        }
        assert!(closing(5) && closing(14) && !closing(9) && !closing(0));
    }

    #[test]
    fn copy_makes_changes_confirms_and_drops() {
        let mut c = Copy::default();
        assert!(!c.due(0));
        c.desire(9);
        assert!(c.due(0) && c.decide(0, AWAY, false) == Action::Make);
        c.submitted(Action::Make, AWAY);
        assert!(!c.due(1));
        assert!(c.decide(1000, 9, true) == Action::None && c.confirmed);
        c.desire(13);
        assert!(c.due(1001) && c.decide(1001, 9, true) == Action::Change);
        c.submitted(Action::Change, 9);
        c.desire(14);
        assert!(c.decide(1010, 13, true) == Action::Change);
        c.submitted(Action::Change, 13);
        c.desire(AWAY);
        assert!(c.decide(1020, 14, true) == Action::Drop);
        c.submitted(Action::Drop, 14);
        assert!(!c.due(9000));
    }

    #[test]
    fn retries_back_off_and_closing_waits_for_engine() {
        let mut late = Copy::default();
        late.desire(5);
        assert_eq!(late.decide(1, AWAY, false), Action::None);
        late.desire(4);
        for _ in 0..4 {
            assert_eq!(late.decide(late.next, AWAY, false), Action::Make);
            late.submitted(Action::Make, AWAY);
        }
        assert_eq!(late.decide(late.next, AWAY, false), Action::None);
        late.desire(AWAY);
        assert_eq!(late.decide(9000, AWAY, true), Action::Drop);
    }

    #[test]
    fn external_owner_and_replacement_are_respected() {
        let mut external = Copy::default();
        external.desire(9);
        assert!(external.decide(1000, 9, true) == Action::None && !external.ours && external.contested);
        external.desire(13);
        assert!(!external.due(2000));
        external.desire(AWAY);
        external.desire(9);
        assert_eq!(external.decide(3000, AWAY, false), Action::Make);
        external.submitted(Action::Make, AWAY);
        assert_eq!(external.decide(4000, 9, true), Action::None);
        external.desire(13);
        assert!(external.decide(5000, 9, false) == Action::None && !external.ours);
        external.desire(AWAY);
        assert_eq!(external.decide(5100, 9, false), Action::None);

        let mut replaced = Copy::default();
        replaced.desire(9);
        assert_eq!(replaced.decide(1000, AWAY, false), Action::Make);
        replaced.submitted(Action::Make, AWAY);
        assert_eq!(replaced.decide(2000, 9, true), Action::None);
        replaced.desire(AWAY);
        assert!(replaced.decide(3000, 4, true) == Action::None && !replaced.ours);
    }
}
