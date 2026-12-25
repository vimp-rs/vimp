use crate::own_state::{flag_text, state_flags};

pub const K_PROBE_SPAN_MS: u64 = 20000;
pub const K_PROBE_STEP_MS: u64 = 500;

pub const PERSCHAR_INDEX: u64 = 0xC2AF_EF69_CD5E_1C47;
pub const PERSCHAR_CHAR_HASH: u64 = 0xE14D_40F7_F7B2_B95D;
pub const PERSCHAR_OUTFIT: u64 = 0x8213_FCAC_2369_AA2B;
pub const PERSCHAR_MODEL_NAME: u64 = 0x39FE_8C2E_5FF2_08F9;
pub const SECONDARY_PLAYER_PED: u64 = 0xDA47_D31E_9BE2_9968;
pub const VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;

pub const NATIVE_IDS: [(&str, u64); 19] = [
    ("GET_ENTITY_MODEL", 0x6DEF_2C9A_2589_560C),
    ("IS_PED_WALKING", 0xD464_F8E5_21B3_E7B4),
    ("IS_PED_RUNNING", 0xE890_D75D_3AD7_9003),
    ("IS_PED_SPRINTING", 0xD3F0_3E97_A81B_A832),
    ("IS_PED_JUMPING", 0xFF5F_4068_3125_43A6),
    ("IS_PED_CLIMBING", 0xB740_19DC_AC17_34B0),
    ("IS_PED_FALLING", 0x0E3B_205C_046D_5EFD),
    ("IS_PED_RAGDOLL", 0xA7E3_A4AA_B81B_1688),
    ("_IS_PED_EFFECT_ACTIVE", 0x4A3A_1814_99F7_9EF6),
    ("IS_PED_SWIMMING", 0xED6A_4B3D_621C_D89C),
    ("IS_PED_IN_ANY_VEHICLE", 0xE2DA_35F4_6685_4298),
    ("IS_PED_SHOOTING", 0x32F8_0E5E_CB9E_97D7),
    ("IS_PED_IN_MELEE_COMBAT", 0xE152_AEA6_B1DF_64D3),
    ("GET_ENTITY_HEALTH", 0x158C_3F08_7DC9_7878),
    ("GET_ENTITY_SPEED", 0x5ACC_207E_0494_5AEF),
    ("VI_GET_SECONDARY_PLAYER_PED", 0xDA47_D31E_9BE2_9968),
    ("GET_VEHICLE_PED_IS_USING", 0xE5D1_5782_9F6B_52FE),
    ("TASK_JUMP", 0xFB1F_984E_F51B_F79E),
    ("SET_PED_DESIRED_MOVE_BLEND_RATIO", 0x8E96_ED3A_E167_D537),
];

pub trait Host: crate::own_state::Host {
    fn native_exists(&mut self, id: u64) -> bool;
    fn invoke_entity(&mut self, id: u64, arg: Option<u64>) -> Option<u64>;
    fn entity_speed(&mut self, entity: u64) -> f32;
    fn entity_health(&mut self, entity: u64) -> i32;
    fn ped_ducking_effect(&mut self, ped: u64) -> bool;
    fn ped_shooting(&mut self, ped: u64) -> bool;
    fn ped_melee_combat(&mut self, ped: u64) -> bool;
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug, Default)]
pub struct ProbeState {
    pub start: u64,
    pub last: u64,
    pub done: bool,
}

fn guarded<H: Host>(host: &mut H, id: u64, arg: u64) -> (u64, bool) {
    match host.invoke_entity(id, Some(arg)) {
        Some(v) => (v, true),
        None => (0, false),
    }
}

pub fn probe_perschar<H: Host>(host: &mut H, me: u64) {
    let (pc, ok1) = guarded(host, PERSCHAR_INDEX, me);
    let (char_hash, ok2) = guarded(host, PERSCHAR_CHAR_HASH, me);
    let (outfit, ok3) = guarded(host, PERSCHAR_OUTFIT, pc);
    let (name, ok4) = guarded(host, PERSCHAR_MODEL_NAME, pc);
    host.log(format!(
        "probe: perschar index 0x{:X} ({}), character hash 0x{:X} ({}), outfit 0x{:X} ({}), model name 0x{:X} ({})",
        pc,
        if ok1 { "ok" } else { "crashed" },
        char_hash,
        if ok2 { "ok" } else { "crashed" },
        outfit,
        if ok3 { "ok" } else { "crashed" },
        name,
        if ok4 { "ok" } else { "crashed" }
    ));
    let (outfit2, ok5) = guarded(host, PERSCHAR_OUTFIT, char_hash);
    host.log(format!(
        "probe: outfit by character hash 0x{:X} ({})",
        outfit2,
        if ok5 { "ok" } else { "crashed" }
    ));
}

pub fn probe<H: Host>(
    host: &mut H,
    st: &mut ProbeState,
    me: u64,
    now: u64,
    enabled: bool,
    vault_detect: bool,
) {
    if st.done || !enabled {
        return;
    }
    if st.start == 0 {
        st.start = now;
        let mut have = String::new();
        let mut missing = String::new();
        for (name, id) in NATIVE_IDS {
            let target = if host.native_exists(id) {
                &mut have
            } else {
                &mut missing
            };
            target.push(' ');
            target.push_str(name);
        }
        host.log(format!("probe: natives found:{}", have));
        if !missing.is_empty() {
            host.log(format!("probe: natives NOT in this build:{}", missing));
        }
        let second = host
            .invoke_entity(SECONDARY_PLAYER_PED, None)
            .unwrap_or(0);
        probe_perschar(host, me);
        let my_model = host.model_of(me);
        let second_model = if second != 0 {
            host.model_of(second)
        } else {
            0
        };
        host.log(format!(
            "probe: our model 0x{:016X}; the other protagonist {}, model 0x{:016X}",
            my_model,
            if second != 0 { "exists" } else { "absent" },
            second_model
        ));
    }
    if now.wrapping_sub(st.start) > K_PROBE_SPAN_MS {
        st.done = true;
        host.log(
            "probe: done (walk, run, jump, duck and get in a car during those 20 s to see every flag)"
                .to_string(),
        );
        return;
    }
    if now.wrapping_sub(st.last) < K_PROBE_STEP_MS {
        return;
    }
    st.last = now;
    let veh = host
        .invoke_entity(VEHICLE_PED_IS_USING, Some(me))
        .unwrap_or(0);
    let speed = host.entity_speed(me);
    let health = host.entity_health(me);
    let flags = state_flags(host, me, vault_detect);
    let walk = host.ped_walking(me);
    let run = host.ped_running(me);
    let sprint = host.ped_sprinting(me);
    let jump = host.ped_jumping(me);
    let climb = host.ped_climbing(me);
    let fall = host.ped_falling(me);
    let ragdoll = host.ped_ragdoll(me);
    let effect = host.ped_ducking_effect(me);
    let swim = host.ped_swimming(me);
    let in_veh = host.ped_in_any_vehicle(me);
    let veh_model = if veh != 0 { host.model_of(veh) } else { 0 };
    let shoot = host.ped_shooting(me);
    let melee = host.ped_melee_combat(me);
    host.log(format!(
        "probe: speed {:.2} health {} flags {} | walk {} run {} sprint {} jump {} climb {} fall {} ragdoll {} effect {} swim {} veh {} (model 0x{:016X}) shoot {} melee {}",
        speed,
        health,
        flag_text(flags),
        walk as i32,
        run as i32,
        sprint as i32,
        jump as i32,
        climb as i32,
        fall as i32,
        ragdoll as i32,
        effect as i32,
        swim as i32,
        in_veh as i32,
        veh_model,
        shoot as i32,
        melee as i32
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct Mock {
        exists: BTreeSet<u64>,
        invoke: BTreeMap<(u64, Option<u64>), Option<u64>>,
        invoke_calls: Vec<(u64, Option<u64>)>,
        models: BTreeMap<u64, u64>,
        model_calls: Vec<u64>,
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
        speed: f32,
        health: i32,
        effect: bool,
        shooting: bool,
        melee: bool,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                exists: BTreeSet::new(),
                invoke: BTreeMap::new(),
                invoke_calls: Vec::new(),
                models: BTreeMap::new(),
                model_calls: Vec::new(),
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
                speed: 0.0,
                health: 0,
                effect: false,
                shooting: false,
                melee: false,
                logs: Vec::new(),
            }
        }
    }

    impl crate::own_state::Host for Mock {
        fn ped_sprinting(&mut self, _me: u64) -> bool {
            self.sprint
        }
        fn ped_running(&mut self, _me: u64) -> bool {
            self.run
        }
        fn ped_walking(&mut self, _me: u64) -> bool {
            self.walk
        }
        fn ped_jumping(&mut self, _me: u64) -> bool {
            self.jump
        }
        fn ped_falling(&mut self, _me: u64) -> bool {
            self.fall
        }
        fn ped_ragdoll(&mut self, _me: u64) -> bool {
            self.ragdoll
        }
        fn ped_in_any_vehicle(&mut self, _me: u64) -> bool {
            self.vehicle
        }
        fn ped_swimming(&mut self, _me: u64) -> bool {
            self.swim
        }
        fn ped_climbing(&mut self, _me: u64) -> bool {
            self.climb
        }
        fn ped_vaulting(&mut self, _me: u64) -> bool {
            self.vault
        }
        fn model_of(&mut self, entity: u64) -> u64 {
            self.model_calls.push(entity);
            self.models.get(&entity).copied().unwrap_or(0)
        }
    }

    impl Host for Mock {
        fn native_exists(&mut self, id: u64) -> bool {
            self.exists.contains(&id)
        }
        fn invoke_entity(&mut self, id: u64, arg: Option<u64>) -> Option<u64> {
            self.invoke_calls.push((id, arg));
            match self.invoke.get(&(id, arg)) {
                Some(v) => *v,
                None => Some(0),
            }
        }
        fn entity_speed(&mut self, _entity: u64) -> f32 {
            self.speed
        }
        fn entity_health(&mut self, _entity: u64) -> i32 {
            self.health
        }
        fn ped_ducking_effect(&mut self, _ped: u64) -> bool {
            self.effect
        }
        fn ped_shooting(&mut self, _ped: u64) -> bool {
            self.shooting
        }
        fn ped_melee_combat(&mut self, _ped: u64) -> bool {
            self.melee
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn all_found_string() -> String {
        let mut s = String::new();
        for (name, _) in NATIVE_IDS {
            s.push(' ');
            s.push_str(name);
        }
        s
    }

    #[test]
    fn probe_disabled_and_done_are_silent() {
        let mut h = Mock::new();
        let mut st = ProbeState::default();
        probe(&mut h, &mut st, 7, 1000, false, true);
        assert!(h.logs.is_empty());
        assert!(h.invoke_calls.is_empty());
        assert_eq!(st.start, 0);

        st.done = true;
        probe(&mut h, &mut st, 7, 1000, true, true);
        assert!(h.logs.is_empty());
        assert_eq!(st.start, 0);
    }

    #[test]
    fn probe_first_call_logs_inventory_perschar_models_and_sample() {
        let mut h = Mock::new();
        for (_, id) in NATIVE_IDS {
            h.exists.insert(id);
        }
        h.invoke
            .insert((SECONDARY_PLAYER_PED, None), Some(777));
        h.invoke
            .insert((PERSCHAR_INDEX, Some(7)), Some(0x1111));
        h.invoke
            .insert((PERSCHAR_CHAR_HASH, Some(7)), Some(0x2222));
        h.invoke
            .insert((PERSCHAR_OUTFIT, Some(0x1111)), Some(0x3333));
        h.invoke
            .insert((PERSCHAR_MODEL_NAME, Some(0x1111)), Some(0x4444));
        h.invoke
            .insert((PERSCHAR_OUTFIT, Some(0x2222)), Some(0x5555));
        h.invoke
            .insert((VEHICLE_PED_IS_USING, Some(7)), Some(888));
        h.models.insert(7, 0xAAA);
        h.models.insert(777, 0xBBB);
        h.models.insert(888, 0xCCC);
        h.sprint = true;
        h.jump = true;
        h.vault = true;
        h.speed = 3.5;
        h.health = 200;
        h.effect = true;
        h.shooting = true;

        let mut st = ProbeState::default();
        probe(&mut h, &mut st, 7, 1000, true, true);
        assert_eq!(st.start, 1000);
        assert_eq!(st.last, 1000);
        assert!(!st.done);
        assert_eq!(
            h.logs,
            vec![
                format!("probe: natives found:{}", all_found_string()),
                "probe: perschar index 0x1111 (ok), character hash 0x2222 (ok), outfit 0x3333 (ok), model name 0x4444 (ok)".to_string(),
                "probe: outfit by character hash 0x5555 (ok)".to_string(),
                "probe: our model 0x0000000000000AAA; the other protagonist exists, model 0x0000000000000BBB".to_string(),
                "probe: speed 3.50 health 200 flags sprint+jump+climb | walk 0 run 0 sprint 1 jump 1 climb 0 fall 0 ragdoll 0 effect 1 swim 0 veh 0 (model 0x0000000000000CCC) shoot 1 melee 0".to_string(),
            ]
        );
        assert_eq!(
            h.invoke_calls,
            vec![
                (SECONDARY_PLAYER_PED, None),
                (PERSCHAR_INDEX, Some(7)),
                (PERSCHAR_CHAR_HASH, Some(7)),
                (PERSCHAR_OUTFIT, Some(0x1111)),
                (PERSCHAR_MODEL_NAME, Some(0x1111)),
                (PERSCHAR_OUTFIT, Some(0x2222)),
                (VEHICLE_PED_IS_USING, Some(7)),
            ]
        );
        assert_eq!(h.model_calls, vec![7, 777, 888]);
    }

    #[test]
    fn probe_missing_natives_logs_not_in_build_list() {
        let mut h = Mock::new();
        for (_, id) in NATIVE_IDS {
            h.exists.insert(id);
        }
        h.exists.remove(&0xFB1F_984E_F51B_F79E);
        h.exists.remove(&0x8E96_ED3A_E167_D537);
        let mut st = ProbeState::default();
        probe(&mut h, &mut st, 7, 100, false, false);
        assert!(h.logs.is_empty());
        probe(&mut h, &mut st, 7, 100, true, false);
        let found = h.logs[0].clone();
        assert!(found.starts_with("probe: natives found: "));
        assert!(!found.contains("TASK_JUMP"));
        assert!(!found.contains("SET_PED_DESIRED_MOVE_BLEND_RATIO"));
        assert_eq!(
            h.logs[1],
            "probe: natives NOT in this build: TASK_JUMP SET_PED_DESIRED_MOVE_BLEND_RATIO"
        );
        assert_eq!(h.logs.len(), 5);
    }

    #[test]
    fn probe_perschar_crash_markers() {
        let mut h = Mock::new();
        h.invoke.insert((PERSCHAR_INDEX, Some(7)), None);
        h.invoke
            .insert((PERSCHAR_CHAR_HASH, Some(7)), Some(0x22));
        h.invoke.insert((PERSCHAR_OUTFIT, Some(0)), Some(0x11));
        h.invoke.insert((PERSCHAR_MODEL_NAME, Some(0)), None);
        h.invoke.insert((PERSCHAR_OUTFIT, Some(0x22)), None);
        probe_perschar(&mut h, 7);
        assert_eq!(
            h.logs,
            vec![
                "probe: perschar index 0x0 (crashed), character hash 0x22 (ok), outfit 0x11 (ok), model name 0x0 (crashed)".to_string(),
                "probe: outfit by character hash 0x0 (crashed)".to_string(),
            ]
        );
    }

    #[test]
    fn probe_second_absent_and_sample_throttle() {
        let mut h = Mock::new();
        for (_, id) in NATIVE_IDS {
            h.exists.insert(id);
        }
        h.models.insert(7, 0xAAA);
        h.invoke.insert((SECONDARY_PLAYER_PED, None), Some(0));
        let mut st = ProbeState::default();
        probe(&mut h, &mut st, 7, 400, true, false);
        assert_eq!(
            h.logs[3],
            "probe: our model 0x0000000000000AAA; the other protagonist absent, model 0x0000000000000000"
        );
        assert_eq!(h.logs.len(), 4);
        assert_eq!(h.model_calls, vec![7]);
        assert_eq!(st.last, 0);

        probe(&mut h, &mut st, 7, 1000, true, false);
        assert_eq!(h.logs.len(), 5);
        assert!(h.logs[4].starts_with("probe: speed 0.00 health 0 flags still |"));
        assert!(h.logs[4].ends_with("(model 0x0000000000000000) shoot 0 melee 0"));
        assert_eq!(st.last, 1000);
        assert_eq!(st.start, 400);

        probe(&mut h, &mut st, 7, 1499, true, false);
        assert_eq!(st.last, 1000);
        probe(&mut h, &mut st, 7, 1500, true, false);
        assert_eq!(st.last, 1500);
        assert_eq!(h.logs.len(), 6);
    }

    #[test]
    fn probe_done_after_twenty_seconds() {
        let mut h = Mock::new();
        for (_, id) in NATIVE_IDS {
            h.exists.insert(id);
        }
        h.models.insert(7, 1);
        let mut st = ProbeState::default();
        probe(&mut h, &mut st, 7, 1000, true, true);
        assert_eq!(h.logs.len(), 5);
        probe(&mut h, &mut st, 7, 20000, true, true);
        assert!(!st.done);
        assert_eq!(h.logs.len(), 6);
        probe(&mut h, &mut st, 7, 21001, true, true);
        assert!(st.done);
        assert_eq!(h.logs.len(), 7);
        assert_eq!(
            h.logs[6],
            "probe: done (walk, run, jump, duck and get in a car during those 20 s to see every flag)"
        );
        probe(&mut h, &mut st, 7, 30000, true, true);
        assert_eq!(h.logs.len(), 7);
    }
}
