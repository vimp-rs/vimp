pub fn hint(requested: u32, same_ped: bool, request_seq: u32, session_start_seq: u32) -> u32 {
    if same_ped && request_seq != session_start_seq {
        requested
    } else {
        0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Scenario {
    pub hash: u32,
    pub used_hint: bool,
}

pub fn choose(
    using_scenario: bool,
    hint_hash: u32,
    mut read_active: impl FnMut() -> u32,
    mut confirm: impl FnMut(u32) -> bool,
) -> Scenario {
    if !using_scenario {
        return Scenario::default();
    }
    let active = read_active();
    if active != 0 {
        return Scenario { hash: active, used_hint: false };
    }
    if hint_hash != 0 && confirm(hint_hash) {
        return Scenario { hash: hint_hash, used_hint: true };
    }
    Scenario::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choose_prefers_active_and_confirms_hint() {
        use std::cell::Cell;
        const A: u32 = 0xabc;
        const B: u32 = 0x123;
        let live_a = Cell::new(true);
        let reads = Cell::new(0u32);
        let checks = Cell::new(0u32);
        let active = Cell::new(B);
        let mut read = || {
            reads.set(reads.get() + 1);
            active.get()
        };
        let mut confirm = |h: u32| {
            checks.set(checks.get() + 1);
            live_a.get() && h == A
        };
        assert!(choose(false, A, &mut read, &mut confirm).hash == 0 && reads.get() == 0 && checks.get() == 0);
        let actual = choose(true, A, &mut read, &mut confirm);
        assert!(actual.hash == B && !actual.used_hint && checks.get() == 0);
        active.set(0);
        let fallback = choose(true, A, &mut read, &mut confirm);
        assert!(fallback.hash == A && fallback.used_hint && checks.get() == 1);
        live_a.set(false);
        assert!(choose(true, A, &mut read, &mut confirm).hash == 0 && checks.get() == 2);
        assert_eq!(hint(A, false, 11, 10), 0);
        assert_eq!(hint(A, true, 11, 11), 0);
        assert_eq!(hint(A, true, 12, 11), A);
        assert!(choose(true, 0, &mut read, &mut confirm).hash == 0 && checks.get() == 2);
    }
}
