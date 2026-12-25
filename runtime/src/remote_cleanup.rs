use crate::anim;
use crate::crouch;
use crate::handheld;
use crate::player_spawn;
use crate::wire;

pub const REMOVE_BLIP: u64 = 0xB855_5AB5_0D3C_3625;
pub const DELETE_VEHICLE: u64 = 0x73B5_8F07_1DF5_6F62;

#[derive(Clone, Debug)]
pub struct CleanupRemote {
    pub player_spawn: player_spawn::Stamp,
    pub kind: u8,
    pub ped: i32,
    pub spawned: bool,
    pub stance: u8,
    pub chute: u8,
    pub scenario: u32,
    pub crouch_bone: i32,
    pub crouch_way: i32,
    pub crouch_checked: bool,
    pub crouch_task: i32,
    pub crouch_task_on: bool,
    pub crouch_task_check_at: u64,
    pub crouch_task_check_until: u64,
    pub crouch_verify: crouch::Verify,
    pub crouch_state: u32,
    pub crouch_at: u64,
    pub crouch_check_at: u64,
    pub crouch_check_until: u64,
    pub crouch_head_before: f32,
    pub duck_head_before: f32,
    pub duck_check_at: u64,
    pub duck_renew: u64,
    pub phone_copy: handheld::Copy,
    pub blip: i32,
    pub blip_ped: i32,
}

impl Default for CleanupRemote {
    fn default() -> Self {
        CleanupRemote {
            player_spawn: player_spawn::Stamp::default(),
            kind: wire::ENTITY_PLAYER,
            ped: 0,
            spawned: false,
            stance: 0,
            chute: 0,
            scenario: 0,
            crouch_bone: -2,
            crouch_way: 0,
            crouch_checked: false,
            crouch_task: 0,
            crouch_task_on: false,
            crouch_task_check_at: 0,
            crouch_task_check_until: 0,
            crouch_verify: crouch::Verify::default(),
            crouch_state: 0,
            crouch_at: 0,
            crouch_check_at: 0,
            crouch_check_until: 0,
            crouch_head_before: 0.0,
            duck_head_before: 0.0,
            duck_check_at: 0,
            duck_renew: 0,
            phone_copy: handheld::Copy::default(),
            blip: 0,
            blip_ped: 0,
        }
    }
}

pub trait Host {
    fn remove_blip(&mut self, blip: i32) -> bool;
    fn release_phone(&mut self, ped: i32);
    fn set_mission_entity(&mut self, ped: i32);
    fn before_delete_vehicle(&mut self, ped: i32);
    fn delete_vehicle(&mut self, ped: i32);
    fn delete_ped_native(&mut self, ped: i32);
    fn entity_exists(&mut self, ped: i32) -> bool;
    fn delete_entity(&mut self, ped: i32);
    fn log(&mut self, line: String);
}

pub fn drop_blip<H: Host>(host: &mut H, rm: &mut CleanupRemote) {
    if rm.blip != 0 {
        host.remove_blip(rm.blip);
    }
    rm.blip = 0;
    rm.blip_ped = 0;
}

pub fn forget_body_playback(rm: &mut CleanupRemote) {
    anim::forget_persistent_tasks(&mut rm.stance, &mut rm.chute, &mut rm.scenario);
    rm.crouch_bone = -2;
    rm.crouch_way = 0;
    rm.crouch_checked = false;
    rm.crouch_task = 0;
    rm.crouch_task_on = false;
    rm.crouch_task_check_at = 0;
    rm.crouch_task_check_until = 0;
    rm.crouch_verify = crouch::Verify::default();
    rm.crouch_state = 0;
    rm.crouch_at = 0;
    rm.crouch_check_at = 0;
    rm.crouch_check_until = 0;
    rm.crouch_head_before = 0.0;
    rm.duck_head_before = 0.0;
    rm.duck_check_at = 0;
    rm.duck_renew = 0;
    if rm.stance == 2 {
        rm.stance = 0;
    }
}

pub fn delete_ped<H: Host>(host: &mut H, rm: &mut CleanupRemote) {
    drop_blip(host, rm);
    if !rm.spawned {
        return;
    }
    if host.entity_exists(rm.ped) {
        host.release_phone(rm.ped);
        host.set_mission_entity(rm.ped);
        if rm.kind == wire::ENTITY_VEHICLE {
            host.before_delete_vehicle(rm.ped);
            host.delete_vehicle(rm.ped);
        } else {
            host.delete_ped_native(rm.ped);
        }
        if host.entity_exists(rm.ped) {
            host.delete_entity(rm.ped);
        }
        if rm.kind == wire::ENTITY_PLAYER && host.entity_exists(rm.ped) {
            host.log(format!(
                "player copy: disappearance not confirmed (scope={})",
                rm.player_spawn.occurrence
            ));
        }
    }
    rm.phone_copy = handheld::Copy::default();
    rm.spawned = false;
    rm.ped = 0;
    forget_body_playback(rm);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Mock {
        exists: VecDeque<bool>,
        remove_result: bool,
        calls: Vec<String>,
        logs: Vec<String>,
    }

    impl Host for Mock {
        fn remove_blip(&mut self, blip: i32) -> bool {
            self.calls.push(format!("remove_blip {}", blip));
            self.remove_result
        }
        fn release_phone(&mut self, ped: i32) {
            self.calls.push(format!("release_phone {}", ped));
        }
        fn set_mission_entity(&mut self, ped: i32) {
            self.calls.push(format!("set_mission {}", ped));
        }
        fn before_delete_vehicle(&mut self, ped: i32) {
            self.calls.push(format!("before_delete_vehicle {}", ped));
        }
        fn delete_vehicle(&mut self, ped: i32) {
            self.calls.push(format!("delete_vehicle {}", ped));
        }
        fn delete_ped_native(&mut self, ped: i32) {
            self.calls.push(format!("delete_ped_native {}", ped));
        }
        fn entity_exists(&mut self, ped: i32) -> bool {
            self.calls.push(format!("exists {}", ped));
            self.exists.pop_front().unwrap_or(false)
        }
        fn delete_entity(&mut self, ped: i32) {
            self.calls.push(format!("delete_entity {}", ped));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn mock() -> Mock {
        Mock {
            exists: VecDeque::new(),
            remove_result: true,
            calls: Vec::new(),
            logs: Vec::new(),
        }
    }

    fn assert_phone_default(c: &handheld::Copy) {
        let d = handheld::Copy::default();
        assert_eq!(c.ours, d.ours);
        assert_eq!(c.confirmed, d.confirmed);
        assert_eq!(c.contested, d.contested);
        assert_eq!(c.desired, d.desired);
        assert_eq!(c.put, d.put);
        assert_eq!(c.prior, d.prior);
        assert_eq!(c.attempts, d.attempts);
        assert_eq!(c.next, d.next);
        assert_eq!(c.cleanup_since, d.cleanup_since);
    }

    fn dirty_remote() -> CleanupRemote {
        CleanupRemote {
            player_spawn: {
                let mut s = player_spawn::Stamp::default();
                s.begin(42);
                s
            },
            kind: wire::ENTITY_PLAYER,
            ped: 9,
            spawned: true,
            stance: 4,
            chute: 2,
            scenario: 777,
            crouch_bone: 5,
            crouch_way: 3,
            crouch_checked: true,
            crouch_task: 1,
            crouch_task_on: true,
            crouch_task_check_at: 111,
            crouch_task_check_until: 222,
            crouch_verify: crouch::Verify {
                lowered: 2,
                unchanged: 1,
            },
            crouch_state: 0xABCD,
            crouch_at: 333,
            crouch_check_at: 444,
            crouch_check_until: 555,
            crouch_head_before: 1.5,
            duck_head_before: 2.5,
            duck_check_at: 666,
            duck_renew: 777,
            phone_copy: handheld::Copy {
                ours: true,
                confirmed: true,
                contested: true,
                desired: 3,
                put: 4,
                prior: 5,
                attempts: 6,
                next: 888,
                cleanup_since: 999,
            },
            blip: 55,
            blip_ped: 9,
        }
    }

    #[test]
    fn drop_blip_removes_handle_and_clears_fields() {
        let mut h = mock();
        h.remove_result = false;
        let mut rm = dirty_remote();
        drop_blip(&mut h, &mut rm);
        assert_eq!(h.calls, vec!["remove_blip 55"]);
        assert_eq!(rm.blip, 0);
        assert_eq!(rm.blip_ped, 0);

        h.calls.clear();
        rm.blip_ped = 12;
        drop_blip(&mut h, &mut rm);
        assert!(h.calls.is_empty());
        assert_eq!(rm.blip, 0);
        assert_eq!(rm.blip_ped, 0);
    }

    #[test]
    fn forget_body_playback_resets_body_observations_and_stance() {
        let mut rm = dirty_remote();
        rm.stance = 2;
        forget_body_playback(&mut rm);
        assert_eq!(rm.stance, 0);
        assert_eq!(rm.chute, 0);
        assert_eq!(rm.scenario, 0);
        assert_eq!(rm.crouch_bone, -2);
        assert_eq!(rm.crouch_way, 0);
        assert!(!rm.crouch_checked);
        assert_eq!(rm.crouch_task, 0);
        assert!(!rm.crouch_task_on);
        assert_eq!(rm.crouch_task_check_at, 0);
        assert_eq!(rm.crouch_task_check_until, 0);
        assert_eq!(rm.crouch_verify.lowered, 0);
        assert_eq!(rm.crouch_verify.unchanged, 0);
        assert_eq!(rm.crouch_state, 0);
        assert_eq!(rm.crouch_at, 0);
        assert_eq!(rm.crouch_check_at, 0);
        assert_eq!(rm.crouch_check_until, 0);
        assert_eq!(rm.crouch_head_before, 0.0);
        assert_eq!(rm.duck_head_before, 0.0);
        assert_eq!(rm.duck_check_at, 0);
        assert_eq!(rm.duck_renew, 0);

        let mut rm2 = dirty_remote();
        rm2.stance = 6;
        forget_body_playback(&mut rm2);
        assert_eq!(rm2.stance, 6);
        assert_eq!(rm2.chute, 0);
        assert_eq!(rm2.scenario, 0);

        let mut rm3 = dirty_remote();
        rm3.stance = 10;
        forget_body_playback(&mut rm3);
        assert_eq!(rm3.stance, 0);
    }

    #[test]
    fn delete_ped_not_spawned_drops_blip_only() {
        let mut h = mock();
        let mut rm = dirty_remote();
        rm.spawned = false;
        delete_ped(&mut h, &mut rm);
        assert_eq!(h.calls, vec!["remove_blip 55"]);
        assert_eq!(rm.blip, 0);
        assert_eq!(rm.blip_ped, 0);
        assert_eq!(rm.ped, 9);
        assert!(!rm.spawned);
        assert_eq!(rm.stance, 4);
        assert_eq!(rm.chute, 2);
        assert_eq!(rm.scenario, 777);
        assert!(rm.phone_copy.ours);
    }

    #[test]
    fn delete_ped_missing_entity_resets_copy_and_body() {
        let mut h = mock();
        let mut rm = dirty_remote();
        h.exists.push_back(false);
        delete_ped(&mut h, &mut rm);
        assert_eq!(h.calls, vec!["remove_blip 55", "exists 9"]);
        assert!(!rm.spawned);
        assert_eq!(rm.ped, 0);
        assert_phone_default(&rm.phone_copy);
        assert_eq!(rm.stance, 0);
        assert_eq!(rm.chute, 0);
        assert_eq!(rm.scenario, 0);
        assert_eq!(rm.crouch_bone, -2);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn delete_ped_player_confirms_or_logs_scope() {
        let mut h = mock();
        let mut rm = dirty_remote();
        h.exists.extend([true, true, true]);
        delete_ped(&mut h, &mut rm);
        assert_eq!(
            h.calls,
            vec![
                "remove_blip 55",
                "exists 9",
                "release_phone 9",
                "set_mission 9",
                "delete_ped_native 9",
                "exists 9",
                "delete_entity 9",
                "exists 9"
            ]
        );
        assert_eq!(h.logs, vec!["player copy: disappearance not confirmed (scope=42)"]);
        assert!(!rm.spawned);
        assert_eq!(rm.ped, 0);

        let mut h2 = mock();
        let mut rm2 = dirty_remote();
        h2.exists.extend([true, true, false]);
        delete_ped(&mut h2, &mut rm2);
        assert_eq!(
            h2.calls,
            vec![
                "remove_blip 55",
                "exists 9",
                "release_phone 9",
                "set_mission 9",
                "delete_ped_native 9",
                "exists 9",
                "delete_entity 9",
                "exists 9"
            ]
        );
        assert!(h2.logs.is_empty());

        let mut h3 = mock();
        let mut rm3 = dirty_remote();
        h3.exists.extend([true, false]);
        delete_ped(&mut h3, &mut rm3);
        assert_eq!(
            h3.calls,
            vec![
                "remove_blip 55",
                "exists 9",
                "release_phone 9",
                "set_mission 9",
                "delete_ped_native 9",
                "exists 9",
                "exists 9"
            ]
        );
        assert!(h3.logs.is_empty());
    }

    #[test]
    fn delete_ped_vehicle_uses_vehicle_delete_and_before_delete() {
        let mut h = mock();
        let mut rm = dirty_remote();
        rm.kind = wire::ENTITY_VEHICLE;
        h.exists.extend([true, true, false]);
        delete_ped(&mut h, &mut rm);
        assert_eq!(
            h.calls,
            vec![
                "remove_blip 55",
                "exists 9",
                "release_phone 9",
                "set_mission 9",
                "before_delete_vehicle 9",
                "delete_vehicle 9",
                "exists 9",
                "delete_entity 9"
            ]
        );
        assert!(h.logs.is_empty());
        assert_phone_default(&rm.phone_copy);
        assert!(!rm.spawned);
        assert_eq!(rm.ped, 0);

        let mut h2 = mock();
        let mut rm2 = dirty_remote();
        rm2.kind = wire::ENTITY_VEHICLE;
        h2.exists.extend([true, false]);
        delete_ped(&mut h2, &mut rm2);
        assert_eq!(
            h2.calls,
            vec![
                "remove_blip 55",
                "exists 9",
                "release_phone 9",
                "set_mission 9",
                "before_delete_vehicle 9",
                "delete_vehicle 9",
                "exists 9"
            ]
        );
    }

    #[test]
    fn delete_ped_npc_never_logs_player_scope() {
        let mut h = mock();
        let mut rm = dirty_remote();
        rm.kind = wire::ENTITY_PED;
        h.exists.extend([true, true, true]);
        delete_ped(&mut h, &mut rm);
        assert_eq!(
            h.calls,
            vec![
                "remove_blip 55",
                "exists 9",
                "release_phone 9",
                "set_mission 9",
                "delete_ped_native 9",
                "exists 9",
                "delete_entity 9"
            ]
        );
        assert!(h.logs.is_empty());
    }
}
