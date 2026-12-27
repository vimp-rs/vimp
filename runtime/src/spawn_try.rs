use crate::jitter;
use crate::player_spawn;
use crate::push_stage::EntityLabel;
use crate::remote_timing;
use crate::spawn_flow::{self, SpawnConfig, SpawnFlow, SpawnRemote};
use crate::wire::{ENTITY_PED, ENTITY_PLAYER, ENTITY_VEHICLE};

#[derive(Clone, Copy, Debug)]
pub struct TryConfig {
    pub model: u64,
    pub timing: remote_timing::TimingConfig,
    pub params: jitter::Params,
}

impl Default for TryConfig {
    fn default() -> Self {
        TryConfig {
            model: 0,
            timing: remote_timing::TimingConfig::default(),
            params: jitter::Params::default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct TryRemote {
    pub spawn: SpawnRemote,
    pub name: String,
    pub follow_standing: bool,
    pub follow_last_task: u64,
    pub follow_last_issued: u64,
}

impl Default for TryRemote {
    fn default() -> TryRemote {
        TryRemote {
            spawn: SpawnRemote::default(),
            name: String::new(),
            follow_standing: false,
            follow_last_task: 0,
            follow_last_issued: 0,
        }
    }
}

impl TryRemote {
    pub fn label(name: &str) -> EntityLabel {
        EntityLabel {
            vehicle: false,
            name: name.to_string(),
            state: String::new(),
            state_since: 0,
        }
    }
}

#[derive(Default)]
pub struct TryFlow {
    pub spawn: SpawnFlow,
    pub bad_models: Vec<u64>,
}

impl TryFlow {
    pub fn bad_model(&self, model: u64) -> bool {
        self.bad_models.contains(&model)
    }
}

pub trait Host: spawn_flow::Host {
    fn forget_injured_body(&mut self, id: u16);
    fn set_blocking_of_non_temporary_events(&mut self, ped: u64, block: bool);
    fn set_ped_can_ragdoll(&mut self, ped: u64, can: bool);
    fn set_ped_can_ragdoll_from_player_impact(&mut self, ped: u64, can: bool);
    fn set_entity_visible(&mut self, ped: u64, visible: bool);
    fn set_entity_alpha(&mut self, ped: u64, alpha: i32, fade: bool);
    fn entity_coords(&mut self, ped: u64) -> [f32; 3];
    fn is_entity_visible(&mut self, ped: u64) -> bool;
    fn npc_may_make(&mut self, id: u16, rm: &TryRemote) -> bool;
    fn npc_adopt_ambient(&mut self, id: u16, rm: &TryRemote) -> Option<u64>;
    fn combat_tame(&mut self, id: u16, rm: &TryRemote);
    fn npc_apply_react(&mut self, id: u16, rm: &TryRemote);
}

pub fn try_spawn<H: Host>(
    host: &mut H,
    cfg: &TryConfig,
    flow: &mut TryFlow,
    id: u16,
    rm: &mut TryRemote,
    now: u64,
) -> bool {
    let mut now = now;
    if rm.spawn.spawned {
        return false;
    }
    if rm.spawn.kind == ENTITY_VEHICLE {
        let spawn_cfg = SpawnConfig {
            timing: cfg.timing,
            params: cfg.params,
        };
        return if now >= rm.spawn.next_spawn_try || flow.spawn.job.id == id {
            spawn_flow::try_spawn_vehicle(host, &spawn_cfg, &mut flow.spawn, id, &mut rm.spawn, now)
        } else {
            false
        };
    }
    if rm.spawn.kind == ENTITY_PED {
        if flow.spawn.job.state == 0 && !host.npc_may_make(id, rm) {
            return false;
        }
        if flow.spawn.job.state == 0 {
            if let Some(adopted) = host.npc_adopt_ambient(id, rm) {
                host.forget_injured_body(id);
                rm.spawn.ped = adopted;
                rm.spawn.spawned = true;
                rm.spawn.spawned_model = rm.spawn.model;
                rm.follow_standing = false;
                rm.follow_last_task = 0;
                host.set_invincible(adopted);
                host.set_blocking_of_non_temporary_events(adopted, true);
                host.combat_tame(id, rm);
                host.npc_apply_react(id, rm);
                spawn_flow::Host::set_state(host, id, &mut rm.spawn.state, "adopted", now);
                return true;
            }
        }
    } else if rm.spawn.kind != ENTITY_PLAYER {
        return false;
    }
    if let Some(got) = spawn_flow::spawn_result(&mut flow.spawn, id, &rm.spawn) {
        now = got.asked;
        let model = got.model;
        let ped = got.out;
        let ok = got.ok;
        let after = got.done;
        if !ok || ped == 0 {
            rm.spawn.spawn_fails += 1;
            if got.player && got.model_timed_out {
                if model != cfg.model {
                    rm.spawn.player_spawn.timeout();
                }
                rm.spawn.next_spawn_try = after.wrapping_add(if rm.spawn.spawn_fails >= 4 {
                    30000
                } else {
                    3000
                });
                return true;
            }
            if model != cfg.model && !flow.bad_model(model) {
                flow.bad_models.push(model);
                host.log(format!(
                    "model 0x{:016X} can't be made here ({} ms): players with it show as 0x{:016X}",
                    model,
                    after.wrapping_sub(now),
                    cfg.model
                ));
                return true;
            }
            rm.spawn.next_spawn_try = after.wrapping_add(3000);
            host.log(format!(
                "player {} ({}): spawnPed 0x{:016X} refused (try {}), again in 3 s",
                id, rm.name, model, rm.spawn.spawn_fails
            ));
            return true;
        }
        host.forget_injured_body(id);
        rm.spawn.ped = ped;
        rm.spawn.spawned = true;
        rm.spawn.spawned_model = model;
        rm.follow_standing = false;
        rm.follow_last_task = 0;
        host.set_mission_entity(ped);
        host.set_invincible(ped);
        host.set_blocking_of_non_temporary_events(ped, true);
        host.set_ped_can_ragdoll(ped, false);
        host.set_ped_can_ragdoll_from_player_impact(ped, false);
        host.set_entity_visible(ped, true);
        host.set_entity_alpha(ped, 255, false);
        host.combat_tame(id, rm);
        let at = host.entity_coords(ped);
        let asked = got.pos;
        let visible = if host.is_entity_visible(ped) { 1 } else { 0 };
        host.log(format!(
            "player {} ({}): ped 0x{:016X} created in {} ms at {:.1} {:.1} {:.1} (asked {:.1} {:.1} {:.1}), visible {}",
            id,
            rm.name,
            model,
            after.wrapping_sub(now),
            at[0],
            at[1],
            at[2],
            asked[0],
            asked[1],
            asked[2],
            visible
        ));
        if got.player {
            host.log(format!(
                "player {}: accepted spawn (scope={} appearance={} life={})",
                id,
                got.player_stamp.occurrence,
                got.player_stamp.appearance,
                got.player_stamp.life
            ));
        }
        if rm.spawn.kind == ENTITY_PED {
            host.npc_apply_react(id, rm);
        }
        spawn_flow::Host::set_state(host, id, &mut rm.spawn.state, "made", after);
        return true;
    }
    if now < rm.spawn.next_spawn_try
        || (flow.spawn.job.state != 0 && rm.spawn.kind != ENTITY_PLAYER)
    {
        return false;
    }
    if !rm.spawn.have_info && now.wrapping_sub(rm.spawn.first_seen) < 2000 {
        return false;
    }
    let rt = remote_timing::render_time(host, &cfg.timing, &cfg.params, &rm.spawn.timing, now);
    let p = match remote_timing::pose_at(&cfg.timing, &rm.spawn.timing, rt) {
        Some(p) => p,
        None => return false,
    };
    let model = if rm.spawn.model != 0
        && !flow.bad_model(rm.spawn.model)
        && !rm.spawn.player_spawn.use_fallback()
    {
        rm.spawn.model
    } else {
        cfg.model
    };
    if rm.spawn.kind == ENTITY_PLAYER {
        match spawn_flow::prepare_player_model(host, &mut flow.spawn, model, now) {
            player_spawn::Load::Queued => {
                rm.spawn.next_spawn_try = now.wrapping_add(100);
                return false;
            }
            player_spawn::Load::Retry => {
                if model != cfg.model {
                    rm.spawn.player_spawn.timeout();
                }
                rm.spawn.next_spawn_try = now.wrapping_add(3000);
                host.log(format!(
                    "player {}: model 0x{:016X} still streaming; {} in 3 s",
                    id,
                    model,
                    if rm.spawn.player_spawn.use_fallback() && model != cfg.model {
                        "try fallback"
                    } else {
                        "retry"
                    }
                ));
                return false;
            }
            player_spawn::Load::Ready => {
                if flow.spawn.job.state != 0 {
                    return false;
                }
            }
        }
    }
    spawn_flow::Host::set_state(host, id, &mut rm.spawn.state, "creating", now);
    spawn_flow::ask_spawn(
        &mut flow.spawn,
        id,
        &rm.spawn,
        false,
        model,
        p.pos,
        p.heading,
        now,
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::push_stage::EntityLabel;
    use crate::spawn_flow::SpawnJob;
    use crate::wire;
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    struct Mock {
        now: u64,
        shared: u32,
        speed: f32,
        wait_frames: u32,
        remotes: BTreeMap<u16, SpawnRemote>,
        model_seq: VecDeque<Option<bool>>,
        model_default: Option<bool>,
        has_model_calls: Vec<u64>,
        request_calls: Vec<u64>,
        spawn_ped_result: (bool, u64),
        spawn_ped_calls: Vec<(u64, [f32; 3], f32)>,
        spawn_vehicle_result: (bool, u64),
        spawn_vehicle_calls: Vec<(u64, [f32; 3], f32)>,
        spot_calls: Vec<[f32; 3]>,
        room: bool,
        clear_calls: Vec<(u16, [f32; 3])>,
        exists: BTreeSet<u64>,
        mission: Vec<u64>,
        invincible: Vec<u64>,
        blocking: Vec<(u64, bool)>,
        ragdoll: Vec<(u64, bool)>,
        ragdoll_impact: Vec<(u64, bool)>,
        visible_calls: Vec<(u64, bool)>,
        alpha_calls: Vec<(u64, i32, bool)>,
        coords: BTreeMap<u64, [f32; 3]>,
        visible: BTreeMap<u64, bool>,
        coords_calls: Vec<u64>,
        visible_queries: Vec<u64>,
        forget_calls: Vec<u16>,
        may_make_ok: bool,
        may_make_calls: Vec<u16>,
        adopt: Option<u64>,
        adopt_calls: Vec<u16>,
        tame_calls: Vec<u16>,
        react_calls: Vec<u16>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                now: 0,
                shared: 0,
                speed: 0.0,
                wait_frames: 0,
                remotes: BTreeMap::new(),
                model_seq: VecDeque::new(),
                model_default: Some(true),
                has_model_calls: Vec::new(),
                request_calls: Vec::new(),
                spawn_ped_result: (true, 777),
                spawn_ped_calls: Vec::new(),
                spawn_vehicle_result: (true, 888),
                spawn_vehicle_calls: Vec::new(),
                spot_calls: Vec::new(),
                room: true,
                clear_calls: Vec::new(),
                exists: BTreeSet::new(),
                mission: Vec::new(),
                invincible: Vec::new(),
                blocking: Vec::new(),
                ragdoll: Vec::new(),
                ragdoll_impact: Vec::new(),
                visible_calls: Vec::new(),
                alpha_calls: Vec::new(),
                coords: BTreeMap::new(),
                visible: BTreeMap::new(),
                coords_calls: Vec::new(),
                visible_queries: Vec::new(),
                forget_calls: Vec::new(),
                may_make_ok: true,
                may_make_calls: Vec::new(),
                adopt: None,
                adopt_calls: Vec::new(),
                tame_calls: Vec::new(),
                react_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl remote_timing::Host for Mock {
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.shared
        }
        fn entity_speed(&mut self, _net: u16) -> f32 {
            self.speed
        }
    }

    impl spawn_flow::Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn wait_frame(&mut self) {
            self.wait_frames += 1;
        }
        fn remote(&mut self, id: u16) -> Option<SpawnRemote> {
            self.remotes.get(&id).cloned()
        }
        fn has_model(&mut self, model: u64) -> Option<bool> {
            self.has_model_calls.push(model);
            match self.model_seq.pop_front() {
                Some(v) => v,
                None => self.model_default,
            }
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.request_calls.push(model);
            true
        }
        fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
            self.spawn_vehicle_calls.push((model, pos, heading));
            self.spawn_vehicle_result
        }
        fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
            self.spawn_ped_calls.push((model, pos, heading));
            self.spawn_ped_result
        }
        fn spot_taken(&mut self, _id: u16, at: [f32; 3]) -> Option<String> {
            self.spot_calls.push(at);
            None
        }
        fn clear_for_copy(&mut self, id: u16, at: [f32; 3]) {
            self.clear_calls.push((id, at));
        }
        fn newcars_room(&mut self, _what: &str) -> bool {
            self.room
        }
        fn newcars_made(&mut self, _v: u64) {}
        fn open_doors(&mut self, _v: u64, _what: &str) {}
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.exists.contains(&e)
        }
        fn set_mission_entity(&mut self, v: u64) {
            self.mission.push(v);
        }
        fn set_invincible(&mut self, v: u64) {
            self.invincible.push(v);
        }
        fn set_engine_on(&mut self, _v: u64) {}
        fn delete_copy(&mut self, _gone: &mut crate::remote_cleanup::CleanupRemote) {}
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    impl Host for Mock {
        fn forget_injured_body(&mut self, id: u16) {
            self.forget_calls.push(id);
        }
        fn set_blocking_of_non_temporary_events(&mut self, ped: u64, block: bool) {
            self.blocking.push((ped, block));
        }
        fn set_ped_can_ragdoll(&mut self, ped: u64, can: bool) {
            self.ragdoll.push((ped, can));
        }
        fn set_ped_can_ragdoll_from_player_impact(&mut self, ped: u64, can: bool) {
            self.ragdoll_impact.push((ped, can));
        }
        fn set_entity_visible(&mut self, ped: u64, visible: bool) {
            self.visible_calls.push((ped, visible));
        }
        fn set_entity_alpha(&mut self, ped: u64, alpha: i32, fade: bool) {
            self.alpha_calls.push((ped, alpha, fade));
        }
        fn entity_coords(&mut self, ped: u64) -> [f32; 3] {
            self.coords_calls.push(ped);
            self.coords.get(&ped).copied().unwrap_or([0.0; 3])
        }
        fn is_entity_visible(&mut self, ped: u64) -> bool {
            self.visible_queries.push(ped);
            self.visible.get(&ped).copied().unwrap_or(true)
        }
        fn npc_may_make(&mut self, id: u16, _rm: &TryRemote) -> bool {
            self.may_make_calls.push(id);
            self.may_make_ok
        }
        fn npc_adopt_ambient(&mut self, id: u16, _rm: &TryRemote) -> Option<u64> {
            self.adopt_calls.push(id);
            self.adopt
        }
        fn combat_tame(&mut self, id: u16, _rm: &TryRemote) {
            self.tame_calls.push(id);
        }
        fn npc_apply_react(&mut self, id: u16, _rm: &TryRemote) {
            self.react_calls.push(id);
        }
    }

    fn cfg() -> TryConfig {
        TryConfig {
            model: 0x222,
            timing: remote_timing::TimingConfig {
                delay_ms: 0,
                mirror_delay_ms: 0,
                adaptive_delay: false,
                ..remote_timing::TimingConfig::default()
            },
            params: jitter::Params::default(),
        }
    }

    fn sample(t: u32, pos: [f32; 3], heading: f32) -> (u32, wire::Pose) {
        (
            t,
            wire::Pose {
                pos,
                heading,
                vel: [0.0; 3],
                flags: 0,
                rot: [0.0; 2],
                has_spin: false,
                spin: [0.0; 3],
            },
        )
    }

    fn rm(kind: u8, name: &str) -> TryRemote {
        let mut r = TryRemote::default();
        r.spawn.kind = kind;
        r.spawn.spawned = false;
        r.name = name.to_string();
        r.spawn.state = EntityLabel {
            vehicle: kind == ENTITY_VEHICLE,
            name: name.to_string(),
            state: "waiting".to_string(),
            state_since: 1,
        };
        r
    }

    fn stamp(occurrence: u64, appearance: u64, life: u64) -> player_spawn::Stamp {
        player_spawn::Stamp {
            occurrence,
            appearance,
            life,
            timeouts: 0,
        }
    }

    fn ready_remote(kind: u8, first_seen: u64, model: u64) -> TryRemote {
        let mut r = rm(kind, "bob");
        r.spawn.first_seen = first_seen;
        r.spawn.have_info = true;
        r.spawn.model = model;
        r.spawn.timing.samples.push_back(sample(
            1000,
            [1.0, 2.0, 3.0],
            0.5,
        ));
        r
    }

    #[test]
    fn try_spawn_player_waits_for_info_pose_and_spawned_flag() {
        let mut h = Mock::new();
        let c = cfg();
        let mut flow = TryFlow::default();
        let mut r = rm(ENTITY_PLAYER, "bob");
        r.spawn.spawned = true;
        assert!(!try_spawn(&mut h, &c, &mut flow, 5, &mut r, 1000));
        r.spawn.spawned = false;
        r.spawn.first_seen = 100;
        assert!(!try_spawn(&mut h, &c, &mut flow, 5, &mut r, 2099));
        assert_eq!(flow.spawn.job.state, 0);
        assert!(!try_spawn(&mut h, &c, &mut flow, 5, &mut r, 2100));
        assert_eq!(flow.spawn.job.state, 0);
        assert!(h.logs.is_empty());

        let mut r2 = ready_remote(ENTITY_PLAYER, 100, 0x111);
        assert!(try_spawn(&mut h, &c, &mut flow, 5, &mut r2, 2100));
        let job = &flow.spawn.job;
        assert_eq!(job.state, 1);
        assert_eq!(job.id, 5);
        assert!(job.player);
        assert_eq!(job.model, 0x111);
        assert_eq!(job.pos, [1.0, 2.0, 3.0]);
        assert_eq!(job.heading, 0.5);
        assert_eq!(job.asked, 2100);
        assert_eq!(r2.spawn.state.state, "creating");
        assert_eq!(r2.spawn.state.state_since, 2100);
        assert_eq!(h.logs, vec!["entity 5 (bob): waiting -> creating"]);

        let mut r3 = ready_remote(ENTITY_PLAYER, 100, 0);
        flow = TryFlow::default();
        h.logs.clear();
        assert!(try_spawn(&mut h, &c, &mut flow, 5, &mut r3, 2100));
        assert_eq!(flow.spawn.job.model, 0x222);

        let mut r4 = ready_remote(ENTITY_PLAYER, 100, 0x111);
        r4.spawn.player_spawn = player_spawn::Stamp {
            occurrence: 1,
            appearance: 1,
            life: 1,
            timeouts: 4,
        };
        flow = TryFlow::default();
        assert!(try_spawn(&mut h, &c, &mut flow, 5, &mut r4, 2100));
        assert_eq!(flow.spawn.job.model, 0x222);

        let mut r5 = ready_remote(ENTITY_PLAYER, 100, 0x111);
        let mut flow5 = TryFlow {
            spawn: SpawnFlow::default(),
            bad_models: vec![0x111],
        };
        assert!(try_spawn(&mut h, &c, &mut flow5, 5, &mut r5, 2100));
        assert_eq!(flow5.spawn.job.model, 0x222);
    }

    #[test]
    fn try_spawn_vehicle_delegates_only_when_due_or_job_matches() {
        let mut h = Mock::new();
        let c = cfg();
        let mut flow = TryFlow::default();
        let mut r = ready_remote(ENTITY_VEHICLE, 100, 0x333);
        r.spawn.next_spawn_try = 500;
        assert!(!try_spawn(&mut h, &c, &mut flow, 7, &mut r, 499));
        assert_eq!(flow.spawn.job.state, 0);
        flow.spawn.job.id = 7;
        flow.spawn.job.state = 1;
        assert!(!try_spawn(&mut h, &c, &mut flow, 7, &mut r, 499));
        flow.spawn.job.state = 0;
        flow.spawn.job.id = 0;
        assert!(try_spawn(&mut h, &c, &mut flow, 7, &mut r, 500));
        assert_eq!(flow.spawn.job.state, 1);
        assert!(flow.spawn.job.vehicle);
        assert_eq!(flow.spawn.job.id, 7);
        assert_eq!(flow.spawn.job.model, 0x333);
        assert_eq!(r.spawn.state.state, "creating (try 1)");
        assert_eq!(h.clear_calls, vec![(7u16, [1.0, 2.0, 3.0])]);
        assert_eq!(
            h.spawn_vehicle_calls,
            Vec::<(u64, [f32; 3], f32)>::new()
        );
    }

    #[test]
    fn try_spawn_ped_checks_may_make_and_adopts_ambient() {
        let mut h = Mock::new();
        let c = cfg();
        let mut flow = TryFlow::default();
        let mut r = ready_remote(ENTITY_PED, 100, 0x444);
        h.may_make_ok = false;
        assert!(!try_spawn(&mut h, &c, &mut flow, 8, &mut r, 1000));
        assert_eq!(h.may_make_calls, vec![8]);
        assert!(h.adopt_calls.is_empty());

        h.may_make_ok = true;
        h.adopt = Some(900);
        assert!(try_spawn(&mut h, &c, &mut flow, 8, &mut r, 1000));
        assert_eq!(r.spawn.ped, 900);
        assert!(r.spawn.spawned);
        assert_eq!(r.spawn.spawned_model, 0x444);
        assert!(!r.follow_standing);
        assert_eq!(r.follow_last_task, 0);
        assert_eq!(h.forget_calls, vec![8]);
        assert_eq!(h.invincible, vec![900]);
        assert_eq!(h.blocking, vec![(900u64, true)]);
        assert_eq!(h.tame_calls, vec![8]);
        assert_eq!(h.react_calls, vec![8]);
        assert_eq!(r.spawn.state.state, "adopted");
        assert_eq!(
            h.logs,
            vec!["entity 8 (bob): waiting -> adopted"]
        );
        assert_eq!(flow.spawn.job.state, 0);

        let mut r2 = ready_remote(ENTITY_PED, 100, 0x444);
        flow = TryFlow::default();
        flow.spawn.job.state = 1;
        h.logs.clear();
        h.adopt = Some(901);
        assert!(!try_spawn(&mut h, &c, &mut flow, 8, &mut r2, 1000));
        assert_eq!(h.adopt_calls, vec![8]);
        assert_eq!(h.may_make_calls.len(), 2);
        assert_eq!(r2.spawn.ped, 0);
        assert_eq!(flow.spawn.job.state, 1);
    }

    #[test]
    fn try_spawn_player_model_queued_retry_and_job_fence() {
        let mut h = Mock::new();
        h.model_default = Some(false);
        let c = cfg();
        let mut flow = TryFlow::default();
        let mut r = ready_remote(ENTITY_PLAYER, 100, 0x111);
        assert!(!try_spawn(&mut h, &c, &mut flow, 5, &mut r, 1000));
        assert_eq!(r.spawn.next_spawn_try, 1100);
        assert_eq!(h.has_model_calls, vec![0x111]);
        assert_eq!(h.request_calls, vec![0x111]);
        assert_eq!(flow.spawn.job.state, 0);

        h.model_default = Some(false);
        assert!(!try_spawn(&mut h, &c, &mut flow, 5, &mut r, 16000));
        assert_eq!(r.spawn.next_spawn_try, 19000);
        assert_eq!(r.spawn.player_spawn.timeouts, 1);
        assert_eq!(
            h.logs,
            vec!["player 5: model 0x0000000000000111 still streaming; retry in 3 s"]
        );

        h.model_default = Some(false);
        assert!(!try_spawn(&mut h, &c, &mut flow, 5, &mut r, 19000));
        assert_eq!(r.spawn.next_spawn_try, 19100);
        assert_eq!(r.spawn.player_spawn.timeouts, 1);
        r.spawn.player_spawn.timeouts = 3;
        assert!(!try_spawn(&mut h, &c, &mut flow, 5, &mut r, 34000));
        assert_eq!(r.spawn.player_spawn.use_fallback(), true);
        assert_eq!(
            h.logs.last().unwrap(),
            "player 5: model 0x0000000000000111 still streaming; try fallback in 3 s"
        );
        assert_eq!(r.spawn.next_spawn_try, 37000);

        h.model_default = Some(true);
        flow.spawn.job.state = 1;
        h.logs.clear();
        assert!(!try_spawn(&mut h, &c, &mut flow, 5, &mut r, 37000));
        assert_eq!(flow.spawn.job.state, 1);
        assert!(h.logs.is_empty());

        flow.spawn.job.state = 0;
        assert!(try_spawn(&mut h, &c, &mut flow, 5, &mut r, 37000));
        assert_eq!(flow.spawn.job.state, 1);
        assert_eq!(flow.spawn.job.model, 0x222);

        let mut h2 = Mock::new();
        h2.model_default = Some(true);
        let mut r2 = ready_remote(ENTITY_PLAYER, 100, 0x222);
        let mut flow2 = TryFlow::default();
        assert!(try_spawn(&mut h2, &c, &mut flow2, 5, &mut r2, 1000));
        assert_eq!(flow2.spawn.job.model, 0x222);
        assert_eq!(h2.logs, vec!["entity 5 (bob): waiting -> creating"]);
    }

    #[test]
    fn try_spawn_creation_timeout_bad_model_and_refusal() {
        let mut h = Mock::new();
        let c = cfg();
        let mut flow = TryFlow::default();
        let mut r = ready_remote(ENTITY_PLAYER, 100, 0x111);
        r.spawn.player_spawn = stamp(5, 1, 1);
        flow.spawn.job = SpawnJob {
            state: 3,
            id: 5,
            player: true,
            player_stamp: stamp(5, 1, 1),
            model: 0x111,
            ok: false,
            out: 0,
            asked: 1000,
            done: 1500,
            model_timed_out: true,
            ..SpawnJob::default()
        };
        assert!(try_spawn(&mut h, &c, &mut flow, 5, &mut r, 9000));
        assert_eq!(r.spawn.spawn_fails, 1);
        assert_eq!(r.spawn.player_spawn.timeouts, 1);
        assert_eq!(r.spawn.next_spawn_try, 4500);
        assert_eq!(flow.spawn.job.state, 0);
        assert!(h.logs.is_empty());

        flow.spawn.job = SpawnJob {
            state: 3,
            id: 5,
            player: true,
            player_stamp: stamp(5, 1, 1),
            model: 0x222,
            ok: false,
            out: 0,
            asked: 1000,
            done: 1500,
            model_timed_out: true,
            ..SpawnJob::default()
        };
        r.spawn.spawn_fails = 3;
        r.spawn.next_spawn_try = 0;
        assert!(try_spawn(&mut h, &c, &mut flow, 5, &mut r, 9000));
        assert_eq!(r.spawn.spawn_fails, 4);
        assert_eq!(r.spawn.next_spawn_try, 31500);
        assert_eq!(r.spawn.player_spawn.timeouts, 1);

        let mut r2 = ready_remote(ENTITY_PLAYER, 100, 0x333);
        let mut flow2 = TryFlow::default();
        flow2.spawn.job = SpawnJob {
            state: 3,
            id: 5,
            player: false,
            first_seen: 100,
            model: 0x333,
            ok: false,
            out: 0,
            asked: 1000,
            done: 1500,
            ..SpawnJob::default()
        };
        assert!(try_spawn(&mut h, &c, &mut flow2, 5, &mut r2, 9000));
        assert_eq!(r2.spawn.spawn_fails, 1);
        assert_eq!(r2.spawn.next_spawn_try, 0);
        assert_eq!(flow2.bad_models, vec![0x333]);
        assert_eq!(
            h.logs,
            vec![format!(
                "model 0x{:016X} can't be made here ({} ms): players with it show as 0x{:016X}",
                0x333u64, 500, 0x222u64
            )]
        );

        h.logs.clear();
        let mut r3 = ready_remote(ENTITY_PLAYER, 100, 0x222);
        let mut flow3 = TryFlow::default();
        flow3.spawn.job = SpawnJob {
            state: 3,
            id: 5,
            player: false,
            first_seen: 100,
            model: 0x222,
            ok: true,
            out: 0,
            asked: 1000,
            done: 1500,
            ..SpawnJob::default()
        };
        assert!(try_spawn(&mut h, &c, &mut flow3, 5, &mut r3, 9000));
        assert_eq!(r3.spawn.spawn_fails, 1);
        assert_eq!(r3.spawn.next_spawn_try, 4500);
        assert_eq!(
            h.logs,
            vec!["player 5 (bob): spawnPed 0x0000000000000222 refused (try 1), again in 3 s"]
        );
    }

    #[test]
    fn try_spawn_creation_success_sets_copy_natives_and_logs() {
        let mut h = Mock::new();
        h.coords.insert(777, [1.5, 2.5, 3.5]);
        h.visible.insert(777, true);
        let c = cfg();
        let mut flow = TryFlow::default();
        let mut r = ready_remote(ENTITY_PLAYER, 100, 0x111);
        r.spawn.state.state = "creating".to_string();
        r.spawn.player_spawn = stamp(5, 2, 1);
        r.follow_standing = true;
        r.follow_last_task = 44;
        flow.spawn.job = SpawnJob {
            state: 3,
            id: 5,
            player: true,
            player_stamp: stamp(5, 2, 1),
            model: 0x111,
            pos: [1.0, 2.0, 3.0],
            ok: true,
            out: 777,
            asked: 1000,
            done: 1234,
            ..SpawnJob::default()
        };
        assert!(try_spawn(&mut h, &c, &mut flow, 5, &mut r, 5000));
        assert_eq!(r.spawn.ped, 777);
        assert!(r.spawn.spawned);
        assert_eq!(r.spawn.spawned_model, 0x111);
        assert!(!r.follow_standing);
        assert_eq!(r.follow_last_task, 0);
        assert_eq!(r.spawn.state.state, "made");
        assert_eq!(r.spawn.state.state_since, 1234);
        assert_eq!(h.forget_calls, vec![5]);
        assert_eq!(h.mission, vec![777]);
        assert_eq!(h.invincible, vec![777]);
        assert_eq!(h.blocking, vec![(777u64, true)]);
        assert_eq!(h.ragdoll, vec![(777u64, false)]);
        assert_eq!(h.ragdoll_impact, vec![(777u64, false)]);
        assert_eq!(h.visible_calls, vec![(777u64, true)]);
        assert_eq!(h.alpha_calls, vec![(777u64, 255, false)]);
        assert_eq!(h.tame_calls, vec![5]);
        assert_eq!(h.coords_calls, vec![777]);
        assert_eq!(h.visible_queries, vec![777]);
        assert!(h.react_calls.is_empty());
        assert_eq!(
            h.logs,
            vec![
                "player 5 (bob): ped 0x0000000000000111 created in 234 ms at 1.5 2.5 3.5 (asked 1.0 2.0 3.0), visible 1",
                "player 5: accepted spawn (scope=5 appearance=2 life=1)",
                "entity 5 (bob): creating -> made",
            ]
        );
        assert_eq!(flow.spawn.job.state, 0);

        let mut h2 = Mock::new();
        h2.coords.insert(888, [4.0, 5.0, 6.0]);
        h2.visible.insert(888, false);
        let mut flow2 = TryFlow::default();
        let mut r2 = ready_remote(ENTITY_PED, 100, 0x444);
        flow2.spawn.job = SpawnJob {
            state: 3,
            id: 6,
            player: false,
            first_seen: 100,
            model: 0x444,
            pos: [0.0; 3],
            ok: true,
            out: 888,
            asked: 200,
            done: 275,
            ..SpawnJob::default()
        };
        assert!(try_spawn(&mut h2, &c, &mut flow2, 6, &mut r2, 5000));
        assert_eq!(h2.react_calls, vec![6]);
        assert_eq!(r2.spawn.ped, 888);
        assert_eq!(h2.logs.len(), 2);
        assert_eq!(
            h2.logs[0],
            "player 6 (bob): ped 0x0000000000000444 created in 75 ms at 4.0 5.0 6.0 (asked 0.0 0.0 0.0), visible 0"
        );
        assert_eq!(h2.logs[1], "entity 6 (bob): waiting -> made");
        assert_eq!(r2.spawn.state.state_since, 275);
    }

    #[test]
    fn try_spawn_rejects_unknown_kind_and_respects_vehicle_creation_rules() {
        let mut h = Mock::new();
        let c = cfg();
        let mut flow = TryFlow::default();
        let mut r = rm(9, "thing");
        r.spawn.have_info = true;
        r.spawn.timing.samples.push_back(sample(1000, [1.0, 1.0, 1.0], 0.0));
        assert!(!try_spawn(&mut h, &c, &mut flow, 1, &mut r, 1000));
        assert_eq!(flow.spawn.job.state, 0);

        let mut v = ready_remote(ENTITY_VEHICLE, 100, 0x555);
        v.spawn.next_spawn_try = 0;
        assert!(try_spawn(&mut h, &c, &mut flow, 9, &mut v, 1000));
        assert_eq!(flow.spawn.job.state, 1);
        assert!(flow.spawn.job.vehicle);
        assert_eq!(flow.spawn.job.model, 0x555);
        assert_eq!(v.spawn.state.state, "creating (try 1)");
    }
}
