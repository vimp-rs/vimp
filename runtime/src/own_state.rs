use crate::remote_state::K_GAIT_NAMES;
pub use crate::ridesync::{F_CLIMB, F_DUCK, F_FALL, F_JUMP, F_SWIM, F_VEHICLE, GAIT_MASK};

pub const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;

pub trait Host {
    fn ped_sprinting(&mut self, me: u64) -> bool;
    fn ped_running(&mut self, me: u64) -> bool;
    fn ped_walking(&mut self, me: u64) -> bool;
    fn ped_jumping(&mut self, me: u64) -> bool;
    fn ped_falling(&mut self, me: u64) -> bool;
    fn ped_ragdoll(&mut self, me: u64) -> bool;
    fn ped_in_any_vehicle(&mut self, me: u64) -> bool;
    fn ped_swimming(&mut self, me: u64) -> bool;
    fn ped_climbing(&mut self, me: u64) -> bool;
    fn ped_vaulting(&mut self, me: u64) -> bool;
    fn model_of(&mut self, entity: u64) -> u64;
}

pub fn model_of<H: Host>(host: &mut H, entity: u64) -> u64 {
    host.model_of(entity)
}

pub fn state_flags<H: Host>(host: &mut H, me: u64, vault_detect: bool) -> u8 {
    let mut f = 0u8;
    if host.ped_sprinting(me) {
        f |= 3;
    } else if host.ped_running(me) {
        f |= 2;
    } else if host.ped_walking(me) {
        f |= 1;
    }
    if host.ped_jumping(me) {
        f |= F_JUMP;
    }
    if host.ped_falling(me) || host.ped_ragdoll(me) {
        f |= F_FALL;
    }
    if host.ped_in_any_vehicle(me) {
        f |= F_VEHICLE;
    }
    if host.ped_swimming(me) {
        f |= F_SWIM;
    }
    if host.ped_climbing(me) {
        f |= F_CLIMB;
    }
    if vault_detect && host.ped_vaulting(me) {
        f |= F_CLIMB;
    }
    f
}

pub fn flag_text(f: u8) -> String {
    let mut s = K_GAIT_NAMES[usize::from(f & GAIT_MASK)].to_string();
    if f & F_JUMP != 0 {
        s.push_str("+jump");
    }
    if f & F_FALL != 0 {
        s.push_str("+fall");
    }
    if f & F_DUCK != 0 {
        s.push_str("+crouch");
    }
    if f & F_VEHICLE != 0 {
        s.push_str("+vehicle");
    }
    if f & F_SWIM != 0 {
        s.push_str("+swim");
    }
    if f & F_CLIMB != 0 {
        s.push_str("+climb");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        sprint: bool,
        run: bool,
        walk: bool,
        jump: bool,
        fall: bool,
        ragdoll: bool,
        vehicle: bool,
        swim: bool,
        climb: bool,
        vault: bool,
        model: u64,
        asked: Vec<&'static str>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                sprint: false,
                run: false,
                walk: false,
                jump: false,
                fall: false,
                ragdoll: false,
                vehicle: false,
                swim: false,
                climb: false,
                vault: false,
                model: 0,
                asked: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn ped_sprinting(&mut self, _me: u64) -> bool {
            self.asked.push("sprint");
            self.sprint
        }
        fn ped_running(&mut self, _me: u64) -> bool {
            self.asked.push("run");
            self.run
        }
        fn ped_walking(&mut self, _me: u64) -> bool {
            self.asked.push("walk");
            self.walk
        }
        fn ped_jumping(&mut self, _me: u64) -> bool {
            self.asked.push("jump");
            self.jump
        }
        fn ped_falling(&mut self, _me: u64) -> bool {
            self.asked.push("fall");
            self.fall
        }
        fn ped_ragdoll(&mut self, _me: u64) -> bool {
            self.asked.push("ragdoll");
            self.ragdoll
        }
        fn ped_in_any_vehicle(&mut self, _me: u64) -> bool {
            self.asked.push("vehicle");
            self.vehicle
        }
        fn ped_swimming(&mut self, _me: u64) -> bool {
            self.asked.push("swim");
            self.swim
        }
        fn ped_climbing(&mut self, _me: u64) -> bool {
            self.asked.push("climb");
            self.climb
        }
        fn ped_vaulting(&mut self, _me: u64) -> bool {
            self.asked.push("vault");
            self.vault
        }
        fn model_of(&mut self, _entity: u64) -> u64 {
            self.model
        }
    }

    #[test]
    fn state_flags_prefers_sprint_then_run_then_walk_then_still() {
        let mut h = Mock::new();
        assert_eq!(state_flags(&mut h, 1, true), 0);
        assert_eq!(
            h.asked,
            vec!["sprint", "run", "walk", "jump", "fall", "ragdoll", "vehicle", "swim", "climb", "vault"]
        );
        h.asked.clear();
        h.walk = true;
        assert_eq!(state_flags(&mut h, 1, true), 1);
        assert_eq!(h.asked[..3], ["sprint", "run", "walk"]);
        h.asked.clear();
        h.run = true;
        assert_eq!(state_flags(&mut h, 1, true), 2);
        assert_eq!(h.asked[..2], ["sprint", "run"]);
        h.asked.clear();
        h.sprint = true;
        assert_eq!(state_flags(&mut h, 1, true), 3);
        assert_eq!(h.asked[0], "sprint");
    }

    #[test]
    fn state_flags_sets_each_bit_and_falls_on_ragdoll() {
        let mut h = Mock::new();
        h.jump = true;
        assert_eq!(state_flags(&mut h, 1, false), F_JUMP);
        h.jump = false;
        h.fall = true;
        assert_eq!(state_flags(&mut h, 1, false), F_FALL);
        h.fall = false;
        h.ragdoll = true;
        assert_eq!(state_flags(&mut h, 1, false), F_FALL);
        h.ragdoll = false;
        h.vehicle = true;
        assert_eq!(state_flags(&mut h, 1, false), F_VEHICLE);
        h.vehicle = false;
        h.swim = true;
        assert_eq!(state_flags(&mut h, 1, false), F_SWIM);
        h.swim = false;
        h.climb = true;
        assert_eq!(state_flags(&mut h, 1, false), F_CLIMB);
        h.climb = false;
        h.vault = true;
        assert_eq!(state_flags(&mut h, 1, false), 0);
        assert_eq!(state_flags(&mut h, 1, true), F_CLIMB);
        h.vehicle = true;
        h.swim = true;
        h.climb = true;
        h.jump = true;
        h.fall = true;
        assert_eq!(
            state_flags(&mut h, 1, false),
            F_VEHICLE | F_SWIM | F_CLIMB | F_JUMP | F_FALL
        );
    }

    #[test]
    fn flag_text_lists_gait_and_every_flag() {
        assert_eq!(flag_text(0), "still");
        assert_eq!(flag_text(1), "walk");
        assert_eq!(flag_text(2), "run");
        assert_eq!(flag_text(3), "sprint");
        assert_eq!(flag_text(3 | F_JUMP | F_FALL | F_DUCK), "sprint+jump+fall+crouch");
        assert_eq!(
            flag_text(F_VEHICLE | F_SWIM | F_CLIMB),
            "still+vehicle+swim+climb"
        );
        assert_eq!(
            flag_text(0xFF),
            "sprint+jump+fall+crouch+vehicle+swim+climb"
        );
        assert_eq!(flag_text(0xFC), "still+jump+fall+crouch+vehicle+swim+climb");
    }

    #[test]
    fn model_hash_and_lookup() {
        assert_eq!(GET_ENTITY_MODEL, 0x6DEF2C9A2589560C);
        let mut h = Mock::new();
        h.model = 0xDEAD_BEEF_1234_5678;
        assert_eq!(model_of(&mut h, 77), 0xDEAD_BEEF_1234_5678);
    }
}
