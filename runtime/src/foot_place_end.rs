use crate::follow;

pub const K_PS_RESET_PLACE: usize = 1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaceEndRemote {
    pub ps_at: u64,
    pub go_to_at: u64,
    pub ps_reset: [i32; 3],
}

pub fn foot_place_end(o: &follow::Step, rm: &mut PlaceEndRemote) {
    if o.place && !o.caught {
        if rm.ps_at != 0 {
            rm.ps_reset[K_PS_RESET_PLACE] += 1;
        }
        rm.ps_at = 0;
        rm.go_to_at = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(place: bool, caught: bool) -> follow::Step {
        follow::Step {
            place,
            caught,
            ..Default::default()
        }
    }

    #[test]
    fn place_without_caught_resets_order_timers_and_counts_reset() {
        let mut rm = PlaceEndRemote {
            ps_at: 500,
            go_to_at: 800,
            ps_reset: [1, 2, 3],
        };
        foot_place_end(&step(true, false), &mut rm);
        assert_eq!(rm.ps_at, 0);
        assert_eq!(rm.go_to_at, 0);
        assert_eq!(rm.ps_reset, [1, 3, 3]);
    }

    #[test]
    fn place_without_ps_still_clears_go_to_and_skips_reset_count() {
        let mut rm = PlaceEndRemote {
            ps_at: 0,
            go_to_at: 800,
            ps_reset: [0; 3],
        };
        foot_place_end(&step(true, false), &mut rm);
        assert_eq!(rm.ps_at, 0);
        assert_eq!(rm.go_to_at, 0);
        assert_eq!(rm.ps_reset, [0; 3]);
    }

    #[test]
    fn caught_place_and_non_place_leave_state_untouched() {
        for o in [step(true, true), step(false, false), step(false, true)] {
            let mut rm = PlaceEndRemote {
                ps_at: 500,
                go_to_at: 800,
                ps_reset: [4, 5, 6],
            };
            foot_place_end(&o, &mut rm);
            assert_eq!(rm.ps_at, 500);
            assert_eq!(rm.go_to_at, 800);
            assert_eq!(rm.ps_reset, [4, 5, 6]);
        }
    }
}
