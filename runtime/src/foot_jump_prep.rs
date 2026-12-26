use crate::gait;
use crate::ridesync::F_VEHICLE;

pub const K_JUMP_OFF_MODE: i32 = -2;
pub const K_JUMP_RUN_MODE: i32 = 23;
pub const K_JUMP_MIN_GAP_MS: u64 = 500;
pub const K_JUMP_MIN_SPEED: f32 = 0.5;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct JumpPrepRemote {
    pub run_jump_at: u64,
    pub run_jump_low: f32,
    pub last_jump: u64,
}

pub fn foot_jump_prep(
    rm: &mut JumpPrepRemote,
    jump_now: bool,
    flags: u8,
    speed: f32,
    newest_z: f32,
    jump_mode: i32,
    now: u64,
) -> bool {
    let mut jump_now = jump_now;
    if jump_now && jump_mode == K_JUMP_OFF_MODE {
        jump_now = false;
    }
    if (flags & F_VEHICLE) != 0
        || (rm.run_jump_at != 0 && gait::run_jump_stale(now.wrapping_sub(rm.run_jump_at)))
    {
        rm.run_jump_at = 0;
    }
    if jump_now
        && rm.run_jump_at == 0
        && jump_mode == K_JUMP_RUN_MODE
        && speed >= K_JUMP_MIN_SPEED
        && now.wrapping_sub(rm.last_jump) > K_JUMP_MIN_GAP_MS
    {
        rm.run_jump_at = now;
        rm.run_jump_low = newest_z;
    }
    if rm.run_jump_at != 0 {
        rm.run_jump_low = rm.run_jump_low.min(newest_z);
        jump_now = gait::run_jump_due(
            newest_z - rm.run_jump_low,
            now.wrapping_sub(rm.run_jump_at),
        );
        if jump_now {
            rm.run_jump_at = 0;
        }
    }
    jump_now
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote() -> JumpPrepRemote {
        JumpPrepRemote::default()
    }

    #[test]
    fn off_mode_clears_jump_and_never_starts_a_wait() {
        let mut rm = remote();
        assert!(!foot_jump_prep(
            &mut rm,
            true,
            F_VEHICLE,
            2.0,
            10.0,
            K_JUMP_OFF_MODE,
            1000
        ));
        assert_eq!(rm.run_jump_at, 0);
        assert!(!foot_jump_prep(
            &mut rm,
            true,
            0,
            2.0,
            10.0,
            K_JUMP_OFF_MODE,
            1000
        ));
        assert_eq!(rm.run_jump_at, 0);
    }

    #[test]
    fn vehicle_flag_or_stale_wait_clears_run_jump_at() {
        let mut rm = JumpPrepRemote {
            run_jump_at: 1000,
            run_jump_low: 1.0,
            last_jump: 0,
        };
        assert!(!foot_jump_prep(&mut rm, false, F_VEHICLE, 2.0, 1.0, 0, 1200));
        assert_eq!(rm.run_jump_at, 0);

        let mut rm = JumpPrepRemote {
            run_jump_at: 1000,
            run_jump_low: 1.0,
            last_jump: 0,
        };
        assert!(foot_jump_prep(&mut rm, false, 0, 2.0, 1.0, 0, 1650));
        assert_eq!(rm.run_jump_at, 0);

        let mut rm = JumpPrepRemote {
            run_jump_at: 1000,
            run_jump_low: 1.0,
            last_jump: 0,
        };
        assert!(!foot_jump_prep(&mut rm, false, 0, 2.0, 1.0, 0, 1651));
        assert_eq!(rm.run_jump_at, 0);

        let mut rm = JumpPrepRemote {
            run_jump_at: 1000,
            run_jump_low: 1.0,
            last_jump: 0,
        };
        assert!(!foot_jump_prep(&mut rm, false, 0, 2.0, 1.0, 0, 1100));
        assert_eq!(rm.run_jump_at, 1000);
        assert!(!foot_jump_prep(&mut rm, false, 0, 2.0, 1.0, 0, 1449));
        assert_eq!(rm.run_jump_at, 1000);
        assert!(foot_jump_prep(&mut rm, false, 0, 2.0, 1.0, 0, 1450));
        assert_eq!(rm.run_jump_at, 0);
    }

    #[test]
    fn mode_23_moving_jump_waits_for_rise_or_timeout() {
        let mut rm = remote();
        assert!(!foot_jump_prep(&mut rm, true, 0, 2.0, 5.0, K_JUMP_RUN_MODE, 1000));
        assert_eq!(rm.run_jump_at, 1000);
        assert_eq!(rm.run_jump_low, 5.0);

        let mut rm = remote();
        assert!(!foot_jump_prep(&mut rm, true, 0, 2.0, 5.0, K_JUMP_RUN_MODE, 1000));
        assert_eq!(rm.run_jump_at, 1000);
        assert!(!foot_jump_prep(&mut rm, false, 0, 2.0, 4.0, K_JUMP_RUN_MODE, 1100));
        assert_eq!(rm.run_jump_low, 4.0);
        assert!(!foot_jump_prep(&mut rm, false, 0, 2.0, 4.01, K_JUMP_RUN_MODE, 1200));
        assert_eq!(rm.run_jump_at, 1000);
        assert!(foot_jump_prep(&mut rm, false, 0, 2.0, 4.03, K_JUMP_RUN_MODE, 1300));
        assert_eq!(rm.run_jump_at, 0);
        assert_eq!(rm.run_jump_low, 4.0);

        let mut rm = remote();
        assert!(!foot_jump_prep(&mut rm, true, 0, 2.0, 5.0, K_JUMP_RUN_MODE, 1000));
        assert!(foot_jump_prep(&mut rm, false, 0, 2.0, 5.0, K_JUMP_RUN_MODE, 1450));
        assert_eq!(rm.run_jump_at, 0);

        let mut rm = remote();
        assert!(!foot_jump_prep(&mut rm, true, 0, 2.0, 5.0, K_JUMP_RUN_MODE, 1000));
        assert!(!foot_jump_prep(&mut rm, false, 0, 2.0, 5.0, K_JUMP_RUN_MODE, 1449));
        assert_eq!(rm.run_jump_at, 1000);
    }

    #[test]
    fn start_requires_speed_mode_and_last_jump_gap() {
        let mut rm = remote();
        assert!(foot_jump_prep(&mut rm, true, 0, 0.49, 5.0, K_JUMP_RUN_MODE, 1000));
        assert_eq!(rm.run_jump_at, 0);
        assert!(foot_jump_prep(&mut rm, true, 0, 2.0, 5.0, 22, 1000));
        assert_eq!(rm.run_jump_at, 0);

        let mut rm = JumpPrepRemote {
            last_jump: 1000,
            ..Default::default()
        };
        assert!(foot_jump_prep(&mut rm, true, 0, 2.0, 5.0, K_JUMP_RUN_MODE, 1500));
        assert_eq!(rm.run_jump_at, 0);
        assert!(!foot_jump_prep(&mut rm, true, 0, 2.0, 5.0, K_JUMP_RUN_MODE, 1501));
        assert_eq!(rm.run_jump_at, 1501);
    }

    #[test]
    fn existing_wait_is_evaluated_even_when_jump_now_arrives_again() {
        let mut rm = JumpPrepRemote {
            run_jump_at: 1000,
            run_jump_low: 10.0,
            last_jump: 0,
        };
        assert!(foot_jump_prep(&mut rm, true, 0, 0.0, 10.5, K_JUMP_RUN_MODE, 1100));
        assert_eq!(rm.run_jump_at, 0);
        assert_eq!(rm.run_jump_low, 10.0);

        let mut rm = JumpPrepRemote {
            run_jump_at: 1000,
            run_jump_low: 10.0,
            last_jump: 0,
        };
        assert!(!foot_jump_prep(&mut rm, true, 0, 2.0, 10.0, K_JUMP_RUN_MODE, 1100));
        assert_eq!(rm.run_jump_at, 1000);
    }
}
