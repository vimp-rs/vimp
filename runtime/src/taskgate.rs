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
}
