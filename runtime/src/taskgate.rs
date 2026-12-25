#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cond {
    Dead,
    Ragdoll,
    Falling,
    GettingUp,
}

impl Cond {
    pub const ALL: [Cond; 4] = [Cond::Dead, Cond::Ragdoll, Cond::Falling, Cond::GettingUp];
}

pub const YES: i32 = 1;
pub const NO: i32 = 0;
pub const UNREADABLE: i32 = -1;

fn reason(cond: Cond) -> &'static str {
    match cond {
        Cond::Dead => "dead or dying",
        Cond::Ragdoll => "ragdoll",
        Cond::Falling => "falling",
        Cond::GettingUp => "getting up",
    }
}

pub fn block<F>(ask: F, fall_ok: bool) -> Option<&'static str>
where
    F: FnMut(Cond) -> i32,
{
    let mut ask = ask;
    for cond in Cond::ALL {
        if cond == Cond::Falling && fall_ok {
            continue;
        }
        let answer = ask(cond);
        if answer == UNREADABLE {
            return Some("unreadable");
        }
        if answer == YES {
            return Some(reason(cond));
        }
    }
    None
}

pub const GETTING_UP_NATIVE: u64 = 0x0D0FF113D58B1E2A;

#[derive(Debug, Clone, Copy, Default)]
pub struct AskLatch {
    pub known: bool,
    pub have_getting_up: bool,
}

pub trait AskHost {
    fn native_exists(&mut self, hash: u64) -> bool;
    fn is_entity_dead(&mut self, ped: u64) -> Option<bool>;
    fn is_ped_ragdoll(&mut self, ped: u64) -> Option<bool>;
    fn is_ped_falling(&mut self, ped: u64) -> Option<bool>;
    fn is_ped_getting_up(&mut self, ped: u64) -> Option<bool>;
}

pub fn ask_cond<H: AskHost>(
    host: &mut H,
    latch: &mut AskLatch,
    ped: u64,
    cond: Cond,
) -> i32 {
    if !latch.known {
        latch.known = true;
        latch.have_getting_up = host.native_exists(GETTING_UP_NATIVE);
    }
    let answer = match cond {
        Cond::Dead => host.is_entity_dead(ped),
        Cond::Ragdoll => host.is_ped_ragdoll(ped),
        Cond::Falling => host.is_ped_falling(ped),
        Cond::GettingUp => {
            if !latch.have_getting_up {
                return NO;
            }
            host.is_ped_getting_up(ped)
        }
    };
    match answer {
        Some(true) => YES,
        Some(false) => NO,
        None => UNREADABLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_copy_can_take_orders() {
        assert_eq!(block(|_| NO, false), None);
    }

    #[test]
    fn each_condition_blocks_and_checks_stop_at_the_first() {
        for (index, cond) in Cond::ALL.into_iter().enumerate() {
            assert_eq!(
                block(|q| if q == cond { YES } else { NO }, false),
                Some(reason(cond))
            );
            let mut calls = 0usize;
            let _ = block(
                |q| {
                    calls += 1;
                    if q == cond {
                        YES
                    } else {
                        NO
                    }
                },
                false,
            );
            assert_eq!(calls, index + 1);
        }
    }

    #[test]
    fn unreadable_blocks_and_fall_ok_skips_only_falling() {
        assert_eq!(block(|_| UNREADABLE, false), Some("unreadable"));
        assert_eq!(block(|q| if q == Cond::Falling { YES } else { NO }, true), None);
        assert_eq!(block(|q| if q == Cond::Ragdoll { YES } else { NO }, true), Some("ragdoll"));
        assert_eq!(block(|q| if q == Cond::Falling { UNREADABLE } else { NO }, true), None);
        assert_eq!(block(|q| if q == Cond::Falling { UNREADABLE } else { NO }, false), Some("unreadable"));
    }

    struct AskMock {
        exists: bool,
        exists_calls: Vec<u64>,
        answers: [Option<bool>; 4],
        calls: Vec<(u64, Cond)>,
    }

    impl AskMock {
        fn new() -> AskMock {
            AskMock {
                exists: true,
                exists_calls: Vec::new(),
                answers: [Some(false); 4],
                calls: Vec::new(),
            }
        }
    }

    impl AskHost for AskMock {
        fn native_exists(&mut self, hash: u64) -> bool {
            self.exists_calls.push(hash);
            self.exists
        }
        fn is_entity_dead(&mut self, ped: u64) -> Option<bool> {
            self.calls.push((ped, Cond::Dead));
            self.answers[0]
        }
        fn is_ped_ragdoll(&mut self, ped: u64) -> Option<bool> {
            self.calls.push((ped, Cond::Ragdoll));
            self.answers[1]
        }
        fn is_ped_falling(&mut self, ped: u64) -> Option<bool> {
            self.calls.push((ped, Cond::Falling));
            self.answers[2]
        }
        fn is_ped_getting_up(&mut self, ped: u64) -> Option<bool> {
            self.calls.push((ped, Cond::GettingUp));
            self.answers[3]
        }
    }

    #[test]
    fn ask_cond_maps_each_answer_to_yes_no_and_faults_to_unreadable() {
        let mut h = AskMock::new();
        let mut latch = AskLatch::default();
        assert_eq!(ask_cond(&mut h, &mut latch, 44, Cond::Dead), NO);
        assert_eq!(h.calls, vec![(44, Cond::Dead)]);
        assert_eq!(h.exists_calls, vec![GETTING_UP_NATIVE]);

        h.answers[0] = Some(true);
        h.answers[1] = Some(true);
        h.answers[2] = Some(true);
        h.answers[3] = Some(true);
        assert_eq!(ask_cond(&mut h, &mut latch, 44, Cond::Dead), YES);
        assert_eq!(ask_cond(&mut h, &mut latch, 44, Cond::Ragdoll), YES);
        assert_eq!(ask_cond(&mut h, &mut latch, 44, Cond::Falling), YES);
        assert_eq!(ask_cond(&mut h, &mut latch, 44, Cond::GettingUp), YES);

        h.answers = [None; 4];
        assert_eq!(ask_cond(&mut h, &mut latch, 45, Cond::Dead), UNREADABLE);
        assert_eq!(ask_cond(&mut h, &mut latch, 45, Cond::Ragdoll), UNREADABLE);
        assert_eq!(ask_cond(&mut h, &mut latch, 45, Cond::Falling), UNREADABLE);
        assert_eq!(ask_cond(&mut h, &mut latch, 45, Cond::GettingUp), UNREADABLE);
        assert_eq!(h.exists_calls.len(), 1);
    }

    #[test]
    fn ask_cond_checks_native_presence_once_and_defaults_getting_up_to_no() {
        let mut h = AskMock::new();
        h.exists = false;
        let mut latch = AskLatch::default();
        assert_eq!(ask_cond(&mut h, &mut latch, 9, Cond::GettingUp), NO);
        assert!(h.calls.is_empty());
        assert_eq!(h.exists_calls, vec![GETTING_UP_NATIVE]);
        assert!(latch.known);
        assert!(!latch.have_getting_up);

        h.exists = true;
        h.answers[0] = Some(true);
        assert_eq!(ask_cond(&mut h, &mut latch, 9, Cond::Dead), YES);
        assert_eq!(ask_cond(&mut h, &mut latch, 9, Cond::GettingUp), NO);
        assert_eq!(h.exists_calls.len(), 1);
        assert_eq!(h.calls, vec![(9, Cond::Dead)]);
    }
}
