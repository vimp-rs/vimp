use crate::blend;
use crate::jitter;
use crate::player_spawn;
use crate::push_stage::EntityLabel;
use crate::remote_cleanup;
use crate::remote_timing;
use crate::wire::{ENTITY_PLAYER, ENTITY_VEHICLE};

pub const K_MODEL_WAIT_MS: u64 = 60000;
pub const K_MODEL_SAY_MS: u64 = 1000;
pub const K_ROOM_WAIT_MS: u64 = 500;
pub const K_SPOT_WAIT_MS: u64 = 1000;
pub const K_FAIL_BASE_MS: u64 = 3000;
pub const K_FAIL_MID_MS: u64 = 10000;
pub const K_FAIL_HIGH_MS: u64 = 30000;
pub const K_FAIL_MID_N: i32 = 4;
pub const K_FAIL_HIGH_N: i32 = 8;
pub const K_ABOVE_SPOT_M: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct SpawnConfig {
    pub timing: remote_timing::TimingConfig,
    pub params: jitter::Params,
}

impl Default for SpawnConfig {
    fn default() -> Self {
        SpawnConfig {
            timing: remote_timing::TimingConfig::default(),
            params: jitter::Params::default(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SpawnJob {
    pub state: i32,
    pub id: u16,
    pub first_seen: u64,
    pub vehicle: bool,
    pub player: bool,
    pub model_timed_out: bool,
    pub player_stamp: player_spawn::Stamp,
    pub model: u64,
    pub pos: [f32; 3],
    pub heading: f32,
    pub ok: bool,
    pub out: u64,
    pub asked: u64,
    pub done: u64,
}

#[derive(Clone, Debug)]
pub struct SpawnRemote {
    pub first_seen: u64,
    pub kind: u8,
    pub left: bool,
    pub stale: bool,
    pub spawned: bool,
    pub ped: u64,
    pub owner: u16,
    pub player_spawn: player_spawn::Stamp,
    pub have_info: bool,
    pub model: u64,
    pub spawned_model: u64,
    pub spawn_fails: i32,
    pub spawn_tries: i32,
    pub next_spawn_try: u64,
    pub state: EntityLabel,
    pub timing: remote_timing::TimingRemote,
    pub blend: blend::Offset,
    pub car_placed: bool,
    pub car_prev_t: u64,
    pub car_carried: bool,
    pub car_spot_at: u64,
    pub car_boat: i32,
    pub car_air_since: u64,
}

impl Default for SpawnRemote {
    fn default() -> Self {
        SpawnRemote {
            first_seen: 0,
            kind: ENTITY_PLAYER,
            left: false,
            stale: false,
            spawned: false,
            ped: 0,
            owner: 0,
            player_spawn: player_spawn::Stamp::default(),
            have_info: false,
            model: 0,
            spawned_model: 0,
            spawn_fails: 0,
            spawn_tries: 0,
            next_spawn_try: 0,
            state: EntityLabel::default(),
            timing: remote_timing::TimingRemote::default(),
            blend: blend::Offset::default(),
            car_placed: false,
            car_prev_t: 0,
            car_carried: false,
            car_spot_at: 0,
            car_boat: -1,
            car_air_since: 0,
        }
    }
}

pub struct SpawnFlow {
    pub job: SpawnJob,
    pub model_broken: bool,
    pub player_models: player_spawn::Models,
}

impl Default for SpawnFlow {
    fn default() -> Self {
        SpawnFlow {
            job: SpawnJob::default(),
            model_broken: false,
            player_models: player_spawn::Models::default(),
        }
    }
}

pub trait Host: remote_timing::Host {
    fn now_ms(&mut self) -> u64;
    fn wait_frame(&mut self);
    fn remote(&mut self, id: u16) -> Option<SpawnRemote>;
    fn has_model(&mut self, model: u64) -> Option<bool>;
    fn request_model(&mut self, model: u64) -> bool;
    fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64);
    fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64);
    fn spot_taken(&mut self, id: u16, at: [f32; 3]) -> Option<String>;
    fn clear_for_copy(&mut self, id: u16, at: [f32; 3]);
    fn newcars_room(&mut self, what: &str) -> bool;
    fn newcars_made(&mut self, v: u64);
    fn open_doors(&mut self, v: u64, what: &str);
    fn does_entity_exist(&mut self, e: u64) -> bool;
    fn set_mission_entity(&mut self, v: u64);
    fn set_invincible(&mut self, v: u64);
    fn set_engine_on(&mut self, v: u64);
    fn delete_copy(&mut self, gone: &mut remote_cleanup::CleanupRemote);
    fn log(&mut self, line: String);

    fn set_state(&mut self, id: u16, label: &mut EntityLabel, st: &str, now: u64) {
        if label.state == st {
            return;
        }
        self.log(format!(
            "entity {} ({}): {} -> {}",
            id,
            if label.vehicle { "car" } else { &label.name },
            label.state,
            st
        ));
        label.state = st.to_string();
        label.state_since = now;
    }
}

pub fn player_job_current_for(rm: &SpawnRemote, stamp: player_spawn::Stamp) -> bool {
    player_spawn::complete(
        stamp,
        rm.player_spawn,
        rm.kind == ENTITY_PLAYER && !rm.left && !rm.stale && !rm.spawned,
        true,
    ) == player_spawn::Outcome::Adopt
}

fn job_cancelled_for<H: Host>(host: &mut H, cancel: Option<(u16, player_spawn::Stamp)>) -> bool {
    match cancel {
        None => false,
        Some((id, stamp)) => match host.remote(id) {
            None => true,
            Some(rm) => !player_job_current_for(&rm, stamp),
        },
    }
}

pub fn spawn_result(
    flow: &mut SpawnFlow,
    id: u16,
    rm: &SpawnRemote,
) -> Option<SpawnJob> {
    if flow.job.state != 3 || flow.job.id != id {
        return None;
    }
    if flow.job.player {
        if !player_job_current_for(rm, flow.job.player_stamp) {
            return None;
        }
    } else if flow.job.first_seen != rm.first_seen {
        return None;
    }
    let got = flow.job.clone();
    flow.job = SpawnJob::default();
    Some(got)
}

pub fn prepare_player_model<H: Host>(
    host: &mut H,
    flow: &mut SpawnFlow,
    model: u64,
    now: u64,
) -> player_spawn::Load {
    if flow.model_broken || model == 0 {
        return player_spawn::Load::Ready;
    }
    let loaded = match host.has_model(model) {
        Some(v) => v,
        None => {
            flow.model_broken = true;
            host.log(
                "player models: HAS_MODEL_LOADED failed; using the creation worker".to_string(),
            );
            return player_spawn::Load::Ready;
        }
    };
    let SpawnFlow {
        model_broken,
        player_models,
        ..
    } = flow;
    let load = player_models.poll(model, loaded, now, |m| {
        if !host.request_model(m) {
            *model_broken = true;
        }
    });
    if *model_broken {
        player_spawn::Load::Ready
    } else {
        load
    }
}

pub fn wait_model<H: Host>(
    host: &mut H,
    broken: &mut bool,
    model: u64,
    what: &str,
    cancel: Option<(u16, player_spawn::Stamp)>,
    timed_out: &mut bool,
) -> bool {
    if job_cancelled_for(host, cancel) {
        return false;
    }
    if *broken {
        return true;
    }
    let mut loaded = false;
    match host.has_model(model) {
        None => {
            *broken = true;
            host.log(format!(
                "{}: HAS_MODEL_LOADED failed; creating without waiting for the model from now on",
                what
            ));
            return true;
        }
        Some(v) => loaded = v,
    }
    if loaded {
        return true;
    }
    let t0 = host.now_ms();
    let mut said = t0;
    if !host.request_model(model) {
        *broken = true;
        host.log(format!(
            "{}: REQUEST_MODEL failed; creating without waiting for the model from now on",
            what
        ));
        return true;
    }
    host.log(format!(
        "{}: model 0x{:016X} not loaded yet: asked for it",
        what, model
    ));
    loop {
        host.wait_frame();
        if job_cancelled_for(host, cancel) {
            return false;
        }
        let now = host.now_ms();
        match host.has_model(model) {
            None => {
                *broken = true;
                return true;
            }
            Some(v) => loaded = v,
        }
        if loaded {
            host.log(format!(
                "{}: model 0x{:016X} loaded after {} ms",
                what,
                model,
                now.wrapping_sub(t0)
            ));
            return true;
        }
        if now.wrapping_sub(t0) >= K_MODEL_WAIT_MS {
            *timed_out = true;
            host.log(format!(
                "{}: model 0x{:016X} still not loaded after {} s: given up",
                what,
                model,
                now.wrapping_sub(t0) / 1000
            ));
            return false;
        }
        if now.wrapping_sub(said) >= K_MODEL_SAY_MS {
            said = now;
            host.request_model(model);
            host.log(format!(
                "{}: model 0x{:016X} loading, {} s",
                what,
                model,
                now.wrapping_sub(t0) / 1000
            ));
        }
    }
}

pub fn spawn_job_step<H: Host>(host: &mut H, flow: &mut SpawnFlow) {
    let SpawnFlow {
        job,
        model_broken,
        ..
    } = flow;
    if job.state != 1 {
        return;
    }
    job.state = 2;
    let what = format!(
        "{} {}",
        if job.vehicle { "vehicle" } else { "player" },
        job.id
    );
    let cancel = if job.player {
        Some((job.id, job.player_stamp))
    } else {
        None
    };
    let mut timed_out = false;
    let waited = wait_model(
        host,
        model_broken,
        job.model,
        &what,
        cancel,
        &mut timed_out,
    );
    job.model_timed_out = timed_out;
    let mut e = 0u64;
    if !waited {
        job.ok = false;
    } else if job.vehicle {
        let (ok, out) = host.spawn_vehicle(job.model, job.pos, job.heading);
        job.ok = ok;
        e = out;
    } else {
        let (ok, out) = host.spawn_ped(job.model, job.pos, job.heading);
        job.ok = ok;
        e = out;
    }
    job.out = e;
    job.done = host.now_ms();
    job.state = 3;
}

pub fn spawn_orphans<H: Host>(host: &mut H, flow: &mut SpawnFlow) {
    if flow.job.state != 3 {
        return;
    }
    let job = flow.job.clone();
    let keep = match host.remote(job.id) {
        None => false,
        Some(rm) => {
            if job.player {
                player_job_current_for(&rm, job.player_stamp)
            } else {
                rm.first_seen == job.first_seen && !rm.spawned && !rm.stale
            }
        }
    };
    if keep {
        return;
    }
    if job.player {
        host.log(format!(
            "player {}: discarded obsolete spawn (scope={} appearance={} life={})",
            job.id, job.player_stamp.occurrence, job.player_stamp.appearance, job.player_stamp.life
        ));
    }
    if (job.ok || job.player) && job.out != 0 && host.does_entity_exist(job.out) {
        let mut gone = remote_cleanup::CleanupRemote::default();
        gone.player_spawn = job.player_stamp;
        gone.kind = if job.vehicle {
            ENTITY_VEHICLE
        } else {
            ENTITY_PLAYER
        };
        gone.ped = job.out as i32;
        gone.spawned = true;
        host.delete_copy(&mut gone);
        host.log(format!(
            "{} {}: its copy was made after it left; deleted",
            if job.vehicle { "vehicle" } else { "player" },
            job.id
        ));
    }
    flow.job = SpawnJob::default();
}

pub fn ask_spawn(
    flow: &mut SpawnFlow,
    id: u16,
    rm: &SpawnRemote,
    vehicle: bool,
    model: u64,
    pos: [f32; 3],
    heading: f32,
    now: u64,
) {
    flow.job = SpawnJob {
        state: 1,
        id,
        first_seen: rm.first_seen,
        vehicle,
        player: rm.kind == ENTITY_PLAYER,
        player_stamp: rm.player_spawn,
        model,
        pos,
        heading,
        asked: now,
        ..SpawnJob::default()
    };
}

fn fail_delay(fails: i32) -> u64 {
    if fails >= K_FAIL_HIGH_N {
        K_FAIL_HIGH_MS
    } else if fails >= K_FAIL_MID_N {
        K_FAIL_MID_MS
    } else {
        K_FAIL_BASE_MS
    }
}

fn fail_secs(fails: i32) -> i32 {
    if fails >= K_FAIL_HIGH_N {
        30
    } else if fails >= K_FAIL_MID_N {
        10
    } else {
        3
    }
}

pub fn try_spawn_vehicle<H: Host>(
    host: &mut H,
    cfg: &SpawnConfig,
    flow: &mut SpawnFlow,
    id: u16,
    rm: &mut SpawnRemote,
    now: u64,
) -> bool {
    if let Some(got) = spawn_result(flow, id, rm) {
        let asked = got.asked;
        let model = got.model;
        let v = got.out;
        let ok = got.ok;
        let after = got.done;
        if !ok || v == 0 {
            rm.spawn_fails += 1;
            rm.next_spawn_try = after.wrapping_add(fail_delay(rm.spawn_fails));
            host.log(format!(
                "vehicle {}: spawnVehicle 0x{:016X} failed after {} ms (try {}); trying again in {} s, its driver hidden meanwhile",
                id,
                model,
                after.wrapping_sub(asked),
                rm.spawn_tries,
                fail_secs(rm.spawn_fails)
            ));
            let st = format!(
                "failed {} times ({} ms)",
                rm.spawn_fails,
                after.wrapping_sub(asked)
            );
            host.set_state(id, &mut rm.state, &st, after);
            return true;
        }
        rm.ped = v;
        rm.spawned = true;
        rm.spawned_model = model;
        host.open_doors(v, &format!("vehicle {}", id));
        rm.car_placed = false;
        rm.car_prev_t = 0;
        rm.car_carried = false;
        rm.car_spot_at = 0;
        blend::reset(&mut rm.blend);
        rm.car_boat = -1;
        rm.car_air_since = 0;
        rm.spawn_fails = 0;
        host.newcars_made(v);
        host.set_state(id, &mut rm.state, "made", after);
        host.set_mission_entity(v);
        host.set_invincible(v);
        host.set_engine_on(v);
        host.log(format!(
            "vehicle {} (owner {}): 0x{:016X} created in {} ms",
            id,
            rm.owner,
            model,
            after.wrapping_sub(asked)
        ));
        return true;
    }
    if flow.job.state != 0 {
        return false;
    }
    if !rm.have_info {
        return false;
    }
    let rt = remote_timing::render_time(host, &cfg.timing, &cfg.params, &rm.timing, now);
    let p = match remote_timing::pose_at(&cfg.timing, &rm.timing, rt) {
        Some(p) => p,
        None => return false,
    };
    let mut at = [p.pos[0], p.pos[1], p.pos[2]];
    if let Some(why) = host.spot_taken(id, p.pos) {
        if why != "a player stands there" {
            host.set_state(id, &mut rm.state, &format!("waiting: {}", why), now);
            rm.next_spawn_try = now.wrapping_add(K_SPOT_WAIT_MS);
            return true;
        }
        at[2] += K_ABOVE_SPOT_M;
        let above = [at[0], at[1], at[2]];
        if host.spot_taken(id, above).is_some() {
            host.set_state(id, &mut rm.state, &format!("waiting: {}", why), now);
            rm.next_spawn_try = now.wrapping_add(K_SPOT_WAIT_MS);
            return true;
        }
        host.log(format!(
            "vehicle {}: a player's copy stands where it goes: made 4 m above, then put in place",
            id
        ));
    }
    let model = rm.model;
    if !host.newcars_room("a player's car copy") {
        rm.next_spawn_try = now.wrapping_add(K_ROOM_WAIT_MS);
        return false;
    }
    if rm.spawn_fails == 0 {
        host.clear_for_copy(id, p.pos);
    }
    rm.spawn_tries += 1;
    let st = format!("creating (try {})", rm.spawn_tries);
    host.set_state(id, &mut rm.state, &st, now);
    ask_spawn(flow, id, rm, true, model, at, p.heading, now);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire;
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    struct Mock {
        now: u64,
        wait_step: u64,
        wait_frames: u32,
        cancel_on_wait: Option<u16>,
        shared: u32,
        speed: f32,
        remotes: BTreeMap<u16, SpawnRemote>,
        model_seq: VecDeque<Option<bool>>,
        model_default: Option<bool>,
        has_model_calls: Vec<u64>,
        request_ok: bool,
        request_calls: Vec<u64>,
        spawn_vehicle_result: (bool, u64),
        spawn_vehicle_calls: Vec<(u64, [f32; 3], f32)>,
        spawn_ped_result: (bool, u64),
        spawn_ped_calls: Vec<(u64, [f32; 3], f32)>,
        spot_results: VecDeque<Option<String>>,
        spot_calls: Vec<[f32; 3]>,
        clear_calls: Vec<(u16, [f32; 3])>,
        room: bool,
        room_calls: Vec<String>,
        made: Vec<u64>,
        doors: Vec<(u64, String)>,
        exists: BTreeSet<u64>,
        mission: Vec<u64>,
        invincible: Vec<u64>,
        engine: Vec<u64>,
        deleted: Vec<remote_cleanup::CleanupRemote>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                now: 0,
                wait_step: 0,
                wait_frames: 0,
                cancel_on_wait: None,
                shared: 0,
                speed: 0.0,
                remotes: BTreeMap::new(),
                model_seq: VecDeque::new(),
                model_default: Some(false),
                has_model_calls: Vec::new(),
                request_ok: true,
                request_calls: Vec::new(),
                spawn_vehicle_result: (true, 555),
                spawn_vehicle_calls: Vec::new(),
                spawn_ped_result: (true, 777),
                spawn_ped_calls: Vec::new(),
                spot_results: VecDeque::new(),
                spot_calls: Vec::new(),
                clear_calls: Vec::new(),
                room: true,
                room_calls: Vec::new(),
                made: Vec::new(),
                doors: Vec::new(),
                exists: BTreeSet::new(),
                mission: Vec::new(),
                invincible: Vec::new(),
                engine: Vec::new(),
                deleted: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn push_model(&mut self, v: Option<bool>) {
            self.model_seq.push_back(v);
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

    impl Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn wait_frame(&mut self) {
            self.wait_frames += 1;
            self.now += self.wait_step;
            if let Some(id) = self.cancel_on_wait.take() {
                self.remotes.remove(&id);
            }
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
            self.request_ok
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
            match self.spot_results.pop_front() {
                Some(v) => v,
                None => None,
            }
        }
        fn clear_for_copy(&mut self, id: u16, at: [f32; 3]) {
            self.clear_calls.push((id, at));
        }
        fn newcars_room(&mut self, what: &str) -> bool {
            self.room_calls.push(what.to_string());
            self.room
        }
        fn newcars_made(&mut self, v: u64) {
            self.made.push(v);
        }
        fn open_doors(&mut self, v: u64, what: &str) {
            self.doors.push((v, what.to_string()));
        }
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.exists.contains(&e)
        }
        fn set_mission_entity(&mut self, v: u64) {
            self.mission.push(v);
        }
        fn set_invincible(&mut self, v: u64) {
            self.invincible.push(v);
        }
        fn set_engine_on(&mut self, v: u64) {
            self.engine.push(v);
        }
        fn delete_copy(&mut self, gone: &mut remote_cleanup::CleanupRemote) {
            self.deleted.push(gone.clone());
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn stamp(occurrence: u64, appearance: u64, life: u64) -> player_spawn::Stamp {
        player_spawn::Stamp {
            occurrence,
            appearance,
            life,
            timeouts: 0,
        }
    }

    fn pose(pos: [f32; 3], heading: f32) -> wire::Pose {
        wire::Pose {
            pos,
            heading,
            vel: [0.0; 3],
            flags: 0,
            rot: [0.0; 2],
            has_spin: false,
            spin: [0.0; 3],
        }
    }

    fn ready_rm(first_seen: u64, model: u64, sample: wire::Pose) -> SpawnRemote {
        let mut rm = SpawnRemote {
            first_seen,
            kind: ENTITY_VEHICLE,
            have_info: true,
            model,
            state: EntityLabel {
                vehicle: true,
                name: String::new(),
                state: "waiting".to_string(),
                state_since: 5,
            },
            ..SpawnRemote::default()
        };
        rm.timing.kind = ENTITY_VEHICLE;
        rm.timing.local_clock = true;
        rm.timing.samples.push_back((0, sample));
        rm
    }

    #[test]
    fn player_job_current_checks_presence_and_stamp() {
        let mut rm = SpawnRemote {
            kind: ENTITY_PLAYER,
            player_spawn: stamp(5, 1, 2),
            ..SpawnRemote::default()
        };
        assert!(player_job_current_for(&rm, stamp(5, 1, 2)));
        rm.left = true;
        assert!(!player_job_current_for(&rm, stamp(5, 1, 2)));
        rm.left = false;
        rm.stale = true;
        assert!(!player_job_current_for(&rm, stamp(5, 1, 2)));
        rm.stale = false;
        rm.spawned = true;
        assert!(!player_job_current_for(&rm, stamp(5, 1, 2)));
        rm.spawned = false;
        rm.kind = ENTITY_VEHICLE;
        assert!(!player_job_current_for(&rm, stamp(5, 1, 2)));
        rm.kind = ENTITY_PLAYER;
        assert!(!player_job_current_for(&rm, stamp(5, 0, 2)));
        assert!(!player_job_current_for(&rm, stamp(4, 1, 2)));
        assert!(!player_job_current_for(&rm, stamp(5, 1, 3)));
        assert!(!player_job_current_for(&rm, stamp(0, 0, 0)));
    }

    #[test]
    fn spawn_result_matches_id_scope_and_life_then_frees_job() {
        let mut flow = SpawnFlow::default();
        let rm = SpawnRemote {
            first_seen: 99,
            kind: ENTITY_PLAYER,
            player_spawn: stamp(5, 1, 2),
            ..SpawnRemote::default()
        };
        flow.job = SpawnJob {
            state: 2,
            id: 4,
            ..SpawnJob::default()
        };
        assert!(spawn_result(&mut flow, 4, &rm).is_none());
        flow.job = SpawnJob {
            state: 3,
            id: 4,
            player: true,
            player_stamp: stamp(5, 1, 2),
            ..SpawnJob::default()
        };
        assert!(spawn_result(&mut flow, 5, &rm).is_none());
        let got = spawn_result(&mut flow, 4, &rm).unwrap();
        assert_eq!(got.state, 3);
        assert_eq!(got.id, 4);
        assert_eq!(flow.job.state, 0);

        flow.job = SpawnJob {
            state: 3,
            id: 4,
            player: true,
            player_stamp: stamp(5, 1, 99),
            ..SpawnJob::default()
        };
        assert!(spawn_result(&mut flow, 4, &rm).is_none());
        assert_eq!(flow.job.state, 3);

        flow.job = SpawnJob {
            state: 3,
            id: 4,
            vehicle: true,
            first_seen: 99,
            ..SpawnJob::default()
        };
        assert!(spawn_result(&mut flow, 4, &rm).is_some());
        assert_eq!(flow.job.state, 0);
        flow.job = SpawnJob {
            state: 3,
            id: 4,
            vehicle: true,
            first_seen: 100,
            ..SpawnJob::default()
        };
        assert!(spawn_result(&mut flow, 4, &rm).is_none());
    }

    #[test]
    fn prepare_player_model_polls_ready_retry_and_broken_natives() {
        let mut h = Mock::new();
        let mut flow = SpawnFlow::default();
        flow.model_broken = true;
        assert_eq!(
            prepare_player_model(&mut h, &mut flow, 0x1234, 1000),
            player_spawn::Load::Ready
        );
        assert!(h.has_model_calls.is_empty());

        flow.model_broken = false;
        assert_eq!(
            prepare_player_model(&mut h, &mut flow, 0, 1000),
            player_spawn::Load::Ready
        );
        assert!(h.has_model_calls.is_empty());

        h.push_model(None);
        assert_eq!(
            prepare_player_model(&mut h, &mut flow, 0x1234, 1000),
            player_spawn::Load::Ready
        );
        assert!(flow.model_broken);
        assert_eq!(
            h.logs,
            vec!["player models: HAS_MODEL_LOADED failed; using the creation worker"]
        );

        let mut flow2 = SpawnFlow::default();
        h.model_seq.clear();
        h.has_model_calls.clear();
        h.model_default = Some(true);
        assert_eq!(
            prepare_player_model(&mut h, &mut flow2, 0x1234, 1000),
            player_spawn::Load::Ready
        );
        assert!(h.request_calls.is_empty());

        h.model_default = Some(false);
        assert_eq!(
            prepare_player_model(&mut h, &mut flow2, 0x1234, 1000),
            player_spawn::Load::Queued
        );
        assert_eq!(h.request_calls.len(), 1);
        assert_eq!(
            prepare_player_model(&mut h, &mut flow2, 0x1234, 1500),
            player_spawn::Load::Queued
        );
        assert_eq!(h.request_calls.len(), 1);
        assert_eq!(
            prepare_player_model(&mut h, &mut flow2, 0x1234, 2000),
            player_spawn::Load::Queued
        );
        assert_eq!(h.request_calls.len(), 2);
        h.push_model(Some(true));
        h.model_default = Some(false);
        assert_eq!(
            prepare_player_model(&mut h, &mut flow2, 0x1234, 2100),
            player_spawn::Load::Ready
        );

        let mut flow3 = SpawnFlow::default();
        h.model_seq.clear();
        h.model_default = Some(false);
        assert_eq!(
            prepare_player_model(&mut h, &mut flow3, 0x9999, 1000),
            player_spawn::Load::Queued
        );
        assert_eq!(
            prepare_player_model(&mut h, &mut flow3, 0x9999, 16000),
            player_spawn::Load::Retry
        );

        let mut flow4 = SpawnFlow::default();
        h.request_ok = false;
        assert_eq!(
            prepare_player_model(&mut h, &mut flow4, 0x2222, 1000),
            player_spawn::Load::Ready
        );
        assert!(flow4.model_broken);
    }

    #[test]
    fn wait_model_immediate_paths_and_guards() {
        let mut h = Mock::new();
        let mut broken = false;
        let mut timed = false;
        assert!(!wait_model(
            &mut h,
            &mut broken,
            0x1234,
            "vehicle 5",
            Some((4, stamp(1, 0, 0))),
            &mut timed
        ));
        assert!(h.has_model_calls.is_empty());

        broken = true;
        assert!(wait_model(
            &mut h,
            &mut broken,
            0x1234,
            "vehicle 5",
            None,
            &mut timed
        ));
        assert!(h.has_model_calls.is_empty());

        broken = false;
        h.push_model(Some(true));
        assert!(wait_model(
            &mut h,
            &mut broken,
            0x1234,
            "vehicle 5",
            None,
            &mut timed
        ));
        assert!(h.request_calls.is_empty());

        h.push_model(None);
        assert!(wait_model(
            &mut h,
            &mut broken,
            0x1234,
            "vehicle 5",
            None,
            &mut timed
        ));
        assert!(broken);
        assert_eq!(
            h.logs,
            vec!["vehicle 5: HAS_MODEL_LOADED failed; creating without waiting for the model from now on"]
        );

        let mut h2 = Mock::new();
        h2.push_model(Some(false));
        h2.request_ok = false;
        let mut broken2 = false;
        assert!(wait_model(
            &mut h2,
            &mut broken2,
            0x1234,
            "vehicle 5",
            None,
            &mut timed
        ));
        assert!(broken2);
        assert_eq!(
            h2.logs,
            vec!["vehicle 5: REQUEST_MODEL failed; creating without waiting for the model from now on"]
        );
    }

    #[test]
    fn wait_model_waits_logs_loading_and_returns_when_loaded() {
        let mut h = Mock::new();
        h.now = 1000;
        h.wait_step = 1000;
        h.push_model(Some(false));
        h.push_model(Some(false));
        h.push_model(Some(true));
        let mut broken = false;
        let mut timed = false;
        assert!(wait_model(
            &mut h,
            &mut broken,
            0x1234,
            "vehicle 5",
            None,
            &mut timed
        ));
        assert!(!broken);
        assert!(!timed);
        assert_eq!(h.wait_frames, 2);
        assert_eq!(h.request_calls.len(), 2);
        assert_eq!(
            h.logs,
            vec![
                "vehicle 5: model 0x0000000000001234 not loaded yet: asked for it",
                "vehicle 5: model 0x0000000000001234 loading, 1 s",
                "vehicle 5: model 0x0000000000001234 loaded after 2000 ms",
            ]
        );
    }

    #[test]
    fn wait_model_times_out_and_loop_fault_sets_broken() {
        let mut h = Mock::new();
        h.now = 1000;
        h.wait_step = 10000;
        h.model_default = Some(false);
        let mut broken = false;
        let mut timed = false;
        assert!(!wait_model(
            &mut h,
            &mut broken,
            0xAB,
            "vehicle 5",
            None,
            &mut timed
        ));
        assert!(timed);
        assert!(!broken);
        assert_eq!(h.logs[0], "vehicle 5: model 0x00000000000000AB not loaded yet: asked for it");
        assert_eq!(h.logs[1], "vehicle 5: model 0x00000000000000AB loading, 10 s");
        assert_eq!(
            h.logs.last().unwrap(),
            "vehicle 5: model 0x00000000000000AB still not loaded after 60 s: given up"
        );

        let mut h2 = Mock::new();
        h2.now = 500;
        h2.wait_step = 100;
        h2.push_model(Some(false));
        h2.push_model(None);
        let mut broken2 = false;
        let mut timed2 = false;
        assert!(wait_model(
            &mut h2,
            &mut broken2,
            0xAB,
            "vehicle 5",
            None,
            &mut timed2
        ));
        assert!(broken2);
        assert!(!timed2);

        let mut h3 = Mock::new();
        h3.now = 500;
        h3.wait_step = 100;
        h3.push_model(Some(false));
        h3.push_model(Some(false));
        let mut broken3 = false;
        let mut timed3 = false;
        assert!(!wait_model(
            &mut h3,
            &mut broken3,
            0xAB,
            "vehicle 5",
            Some((4, stamp(1, 0, 0))),
            &mut timed3
        ));
        assert!(!broken3);
        assert_eq!(h3.wait_frames, 0);
        assert!(h3.has_model_calls.is_empty());

        let mut h4 = Mock::new();
        h4.now = 500;
        h4.wait_step = 100;
        h4.remotes.insert(
            4,
            SpawnRemote {
                kind: ENTITY_PLAYER,
                player_spawn: stamp(1, 0, 0),
                ..SpawnRemote::default()
            },
        );
        h4.cancel_on_wait = Some(4);
        h4.push_model(Some(false));
        let mut broken4 = false;
        let mut timed4 = false;
        assert!(!wait_model(
            &mut h4,
            &mut broken4,
            0xAB,
            "player 4",
            Some((4, stamp(1, 0, 0))),
            &mut timed4
        ));
        assert!(!broken4);
        assert_eq!(h4.wait_frames, 1);
        assert_eq!(h4.has_model_calls.len(), 1);
        assert_eq!(h4.request_calls.len(), 1);
        assert_eq!(
            h4.logs,
            vec!["player 4: model 0x00000000000000AB not loaded yet: asked for it"]
        );
    }

    #[test]
    fn spawn_job_step_runs_wait_and_spawns_vehicle_or_ped() {
        let mut h = Mock::new();
        let mut flow = SpawnFlow::default();
        spawn_job_step(&mut h, &mut flow);
        assert_eq!(flow.job.state, 0);

        h.model_default = Some(true);
        h.now = 2000;
        flow.job = SpawnJob {
            state: 1,
            id: 4,
            vehicle: true,
            model: 0x1234,
            pos: [1.0, 2.0, 3.0],
            heading: 0.5,
            ..SpawnJob::default()
        };
        spawn_job_step(&mut h, &mut flow);
        assert_eq!(flow.job.state, 3);
        assert!(flow.job.ok);
        assert_eq!(flow.job.out, 555);
        assert_eq!(flow.job.done, 2000);
        assert!(!flow.job.model_timed_out);
        assert_eq!(
            h.spawn_vehicle_calls,
            vec![(0x1234u64, [1.0, 2.0, 3.0], 0.5)]
        );
        assert!(h.spawn_ped_calls.is_empty());

        let mut h2 = Mock::new();
        let mut flow2 = SpawnFlow::default();
        h2.model_default = Some(true);
        h2.now = 3000;
        h2.spawn_ped_result = (true, 777);
        flow2.job = SpawnJob {
            state: 1,
            id: 9,
            player: true,
            player_stamp: stamp(2, 0, 0),
            model: 0x55,
            pos: [4.0, 5.0, 6.0],
            heading: 1.0,
            ..SpawnJob::default()
        };
        h2.remotes.insert(
            9,
            SpawnRemote {
                kind: ENTITY_PLAYER,
                player_spawn: stamp(2, 0, 0),
                ..SpawnRemote::default()
            },
        );
        spawn_job_step(&mut h2, &mut flow2);
        assert_eq!(flow2.job.state, 3);
        assert!(flow2.job.ok);
        assert_eq!(flow2.job.out, 777);
        assert_eq!(h2.spawn_ped_calls, vec![(0x55u64, [4.0, 5.0, 6.0], 1.0)]);

        let mut h3 = Mock::new();
        let mut flow3 = SpawnFlow::default();
        h3.now = 4000;
        flow3.job = SpawnJob {
            state: 1,
            id: 10,
            player: true,
            player_stamp: stamp(3, 0, 0),
            model: 0x66,
            ..SpawnJob::default()
        };
        spawn_job_step(&mut h3, &mut flow3);
        assert_eq!(flow3.job.state, 3);
        assert!(!flow3.job.ok);
        assert_eq!(flow3.job.out, 0);
        assert!(h3.spawn_ped_calls.is_empty());
    }

    #[test]
    fn spawn_orphans_keeps_live_jobs_and_deletes_abandoned_copies() {
        let mut h = Mock::new();
        let mut flow = SpawnFlow::default();
        flow.job = SpawnJob {
            state: 2,
            id: 4,
            ..SpawnJob::default()
        };
        spawn_orphans(&mut h, &mut flow);
        assert_eq!(flow.job.state, 2);

        let mut h2 = Mock::new();
        let mut flow2 = SpawnFlow::default();
        flow2.job = SpawnJob {
            state: 3,
            id: 4,
            vehicle: true,
            first_seen: 10,
            ok: true,
            out: 555,
            ..SpawnJob::default()
        };
        h2.exists.insert(555);
        h2.remotes.insert(
            4,
            SpawnRemote {
                first_seen: 10,
                spawned: false,
                stale: false,
                ..SpawnRemote::default()
            },
        );
        spawn_orphans(&mut h2, &mut flow2);
        assert_eq!(flow2.job.state, 3);
        assert!(h2.deleted.is_empty());
        assert!(h2.logs.is_empty());

        h2.remotes.get_mut(&4).unwrap().spawned = true;
        spawn_orphans(&mut h2, &mut flow2);
        assert_eq!(flow2.job.state, 0);
        assert_eq!(h2.deleted.len(), 1);
        assert_eq!(h2.deleted[0].kind, ENTITY_VEHICLE);
        assert_eq!(h2.deleted[0].ped, 555);
        assert!(h2.deleted[0].spawned);
        assert_eq!(
            h2.logs,
            vec!["vehicle 4: its copy was made after it left; deleted"]
        );

        let mut h3 = Mock::new();
        let mut flow3 = SpawnFlow::default();
        flow3.job = SpawnJob {
            state: 3,
            id: 7,
            player: true,
            ok: false,
            out: 888,
            player_stamp: stamp(5, 1, 2),
            ..SpawnJob::default()
        };
        h3.exists.insert(888);
        spawn_orphans(&mut h3, &mut flow3);
        assert_eq!(flow3.job.state, 0);
        assert_eq!(h3.deleted.len(), 1);
        assert_eq!(h3.deleted[0].kind, ENTITY_PLAYER);
        assert_eq!(h3.deleted[0].ped, 888);
        assert_eq!(h3.deleted[0].player_spawn.occurrence, 5);
        assert_eq!(
            h3.logs,
            vec![
                "player 7: discarded obsolete spawn (scope=5 appearance=1 life=2)",
                "player 7: its copy was made after it left; deleted",
            ]
        );

        let mut h4 = Mock::new();
        let mut flow4 = SpawnFlow::default();
        flow4.job = SpawnJob {
            state: 3,
            id: 7,
            vehicle: true,
            first_seen: 10,
            ok: true,
            out: 999,
            ..SpawnJob::default()
        };
        spawn_orphans(&mut h4, &mut flow4);
        assert_eq!(flow4.job.state, 0);
        assert!(h4.deleted.is_empty());
        assert!(h4.logs.is_empty());
    }

    #[test]
    fn try_spawn_vehicle_asks_clears_and_starts_job() {
        let mut h = Mock::new();
        let cfg = SpawnConfig::default();
        let mut flow = SpawnFlow::default();
        let mut rm = ready_rm(10, 0x1234, pose([1.0, 2.0, 3.0], 0.5));
        flow.job = SpawnJob {
            state: 1,
            id: 4,
            ..SpawnJob::default()
        };
        assert!(!try_spawn_vehicle(&mut h, &cfg, &mut flow, 4, &mut rm, 2000));
        flow.job = SpawnJob::default();

        let mut rm2 = ready_rm(10, 0x1234, pose([1.0, 2.0, 3.0], 0.5));
        rm2.have_info = false;
        assert!(!try_spawn_vehicle(&mut h, &cfg, &mut flow, 4, &mut rm2, 2000));
        assert!(h.room_calls.is_empty());

        let mut rm3 = ready_rm(10, 0x1234, pose([1.0, 2.0, 3.0], 0.5));
        rm3.timing.samples.clear();
        assert!(!try_spawn_vehicle(&mut h, &cfg, &mut flow, 4, &mut rm3, 2000));
        assert!(h.room_calls.is_empty());

        assert!(try_spawn_vehicle(&mut h, &cfg, &mut flow, 4, &mut rm, 2000));
        assert_eq!(h.room_calls, vec!["a player's car copy"]);
        assert_eq!(h.clear_calls, vec![(4u16, [1.0, 2.0, 3.0])]);
        assert_eq!(rm.spawn_tries, 1);
        assert_eq!(
            h.logs,
            vec!["entity 4 (car): waiting -> creating (try 1)"]
        );
        assert_eq!(flow.job.state, 1);
        assert_eq!(flow.job.id, 4);
        assert_eq!(flow.job.first_seen, 10);
        assert!(flow.job.vehicle);
        assert!(!flow.job.player);
        assert_eq!(flow.job.model, 0x1234);
        assert_eq!(flow.job.pos, [1.0, 2.0, 3.0]);
        assert_eq!(flow.job.heading, 0.5);
        assert_eq!(flow.job.asked, 2000);
        assert_eq!(flow.job.player_stamp, player_spawn::Stamp::default());

        let mut h2 = Mock::new();
        let mut flow2 = SpawnFlow::default();
        let mut rm4 = ready_rm(10, 0x1234, pose([1.0, 2.0, 3.0], 0.5));
        rm4.spawn_fails = 2;
        rm4.state.state = "failed 2 times (10 ms)".to_string();
        assert!(try_spawn_vehicle(&mut h2, &cfg, &mut flow2, 4, &mut rm4, 2000));
        assert!(h2.clear_calls.is_empty());
        assert_eq!(rm4.spawn_tries, 1);
        assert_eq!(
            h2.logs,
            vec!["entity 4 (car): failed 2 times (10 ms) -> creating (try 1)"]
        );
    }

    #[test]
    fn try_spawn_vehicle_spot_rules_and_room_wait() {
        let cfg = SpawnConfig::default();
        let p = [1.0, 2.0, 3.0];

        let mut h = Mock::new();
        let mut flow = SpawnFlow::default();
        let mut rm = ready_rm(10, 5, pose(p, 0.0));
        h.spot_results.push_back(Some("we stand there".to_string()));
        assert!(try_spawn_vehicle(&mut h, &cfg, &mut flow, 4, &mut rm, 2000));
        assert_eq!(rm.state.state, "waiting: we stand there");
        assert_eq!(rm.next_spawn_try, 3000);
        assert_eq!(flow.job.state, 0);
        assert!(h.room_calls.is_empty());
        assert_eq!(
            h.logs,
            vec!["entity 4 (car): waiting -> waiting: we stand there"]
        );

        let mut h2 = Mock::new();
        let mut flow2 = SpawnFlow::default();
        let mut rm2 = ready_rm(10, 5, pose(p, 0.0));
        h2.spot_results.push_back(Some("a player stands there".to_string()));
        h2.spot_results.push_back(Some("our own car is there".to_string()));
        assert!(try_spawn_vehicle(&mut h2, &cfg, &mut flow2, 4, &mut rm2, 2000));
        assert_eq!(h2.spot_calls, vec![p, [1.0, 2.0, 7.0]]);
        assert_eq!(rm2.state.state, "waiting: a player stands there");
        assert_eq!(rm2.next_spawn_try, 3000);
        assert_eq!(flow2.job.state, 0);

        let mut h3 = Mock::new();
        let mut flow3 = SpawnFlow::default();
        let mut rm3 = ready_rm(10, 5, pose(p, 0.25));
        h3.spot_results.push_back(Some("a player stands there".to_string()));
        assert!(try_spawn_vehicle(&mut h3, &cfg, &mut flow3, 4, &mut rm3, 2000));
        assert_eq!(h3.spot_calls, vec![p, [1.0, 2.0, 7.0]]);
        assert_eq!(
            h3.logs,
            vec![
                "vehicle 4: a player's copy stands where it goes: made 4 m above, then put in place",
                "entity 4 (car): waiting -> creating (try 1)",
            ]
        );
        assert_eq!(h3.clear_calls, vec![(4u16, p)]);
        assert_eq!(flow3.job.pos, [1.0, 2.0, 7.0]);
        assert_eq!(flow3.job.heading, 0.25);

        let mut h4 = Mock::new();
        let mut flow4 = SpawnFlow::default();
        let mut rm4 = ready_rm(10, 5, pose(p, 0.0));
        h4.room = false;
        assert!(!try_spawn_vehicle(&mut h4, &cfg, &mut flow4, 4, &mut rm4, 2000));
        assert_eq!(rm4.next_spawn_try, 2500);
        assert_eq!(rm4.spawn_tries, 0);
        assert_eq!(flow4.job.state, 0);
        assert_eq!(rm4.state.state, "waiting");
        assert!(h4.clear_calls.is_empty());
    }

    #[test]
    fn try_spawn_vehicle_accept_failures_back_off_and_success_fills_copy() {
        let mut h = Mock::new();
        let cfg = SpawnConfig::default();
        let mut flow = SpawnFlow::default();
        let mut rm = ready_rm(10, 0x1234, pose([0.0; 3], 0.0));
        rm.spawn_tries = 2;
        flow.job = SpawnJob {
            state: 3,
            id: 4,
            vehicle: true,
            first_seen: 10,
            model: 0x1234,
            ok: false,
            out: 0,
            asked: 1000,
            done: 4500,
            ..SpawnJob::default()
        };
        assert!(try_spawn_vehicle(&mut h, &cfg, &mut flow, 4, &mut rm, 9999));
        assert_eq!(rm.spawn_fails, 1);
        assert_eq!(rm.next_spawn_try, 7500);
        assert_eq!(rm.state.state, "failed 1 times (3500 ms)");
        assert_eq!(rm.state.state_since, 4500);
        assert_eq!(
            h.logs,
            vec![
                "vehicle 4: spawnVehicle 0x0000000000001234 failed after 3500 ms (try 2); trying again in 3 s, its driver hidden meanwhile",
                "entity 4 (car): waiting -> failed 1 times (3500 ms)",
            ]
        );
        assert_eq!(flow.job.state, 0);

        for (before, delay, secs) in [(3, 10000u64, 10), (7, 30000u64, 30)] {
            let mut hh = Mock::new();
            let mut ff = SpawnFlow::default();
            let mut rr = ready_rm(10, 0x1234, pose([0.0; 3], 0.0));
            rr.spawn_fails = before;
            rr.spawn_tries = 4;
            ff.job = SpawnJob {
                state: 3,
                id: 4,
                vehicle: true,
                first_seen: 10,
                model: 0x1234,
                ok: true,
                out: 0,
                asked: 1000,
                done: 2000,
                ..SpawnJob::default()
            };
            assert!(try_spawn_vehicle(&mut hh, &cfg, &mut ff, 4, &mut rr, 9999));
            assert_eq!(rr.spawn_fails, before + 1);
            assert_eq!(rr.next_spawn_try, 2000 + delay);
            assert!(hh.logs[0].contains(&format!("trying again in {} s", secs)));
        }

        let mut h2 = Mock::new();
        let mut flow2 = SpawnFlow::default();
        let mut rm2 = ready_rm(10, 0x1234, pose([0.0; 3], 0.0));
        rm2.owner = 2;
        rm2.spawn_fails = 2;
        rm2.spawn_tries = 1;
        rm2.car_placed = true;
        rm2.car_prev_t = 77;
        rm2.car_carried = true;
        rm2.car_spot_at = 5;
        rm2.car_boat = 0;
        rm2.car_air_since = 9;
        rm2.blend = blend::Offset {
            off: [1.0, 2.0, 3.0],
            at: 10,
            prev: [4.0, 5.0, 6.0],
            prev_vel: [0.1, 0.2, 0.3],
            prev_t: 11,
            have: true,
            blends: 4,
            largest: 2.5,
        };
        rm2.state.state = "creating (try 1)".to_string();
        flow2.job = SpawnJob {
            state: 3,
            id: 4,
            vehicle: true,
            first_seen: 10,
            model: 0x1234,
            ok: true,
            out: 555,
            asked: 1000,
            done: 4000,
            ..SpawnJob::default()
        };
        assert!(try_spawn_vehicle(&mut h2, &cfg, &mut flow2, 4, &mut rm2, 9999));
        assert_eq!(flow2.job.state, 0);
        assert_eq!(rm2.ped, 555);
        assert!(rm2.spawned);
        assert_eq!(rm2.spawned_model, 0x1234);
        assert_eq!(rm2.spawn_fails, 0);
        assert!(!rm2.car_placed);
        assert_eq!(rm2.car_prev_t, 0);
        assert!(!rm2.car_carried);
        assert_eq!(rm2.car_spot_at, 0);
        assert_eq!(rm2.car_boat, -1);
        assert_eq!(rm2.car_air_since, 0);
        assert_eq!(rm2.blend.off, [0.0; 3]);
        assert!(!rm2.blend.have);
        assert_eq!(rm2.blend.blends, 4);
        assert_eq!(rm2.state.state, "made");
        assert_eq!(rm2.state.state_since, 4000);
        assert_eq!(h2.doors, vec![(555u64, "vehicle 4".to_string())]);
        assert_eq!(h2.made, vec![555]);
        assert_eq!(h2.mission, vec![555]);
        assert_eq!(h2.invincible, vec![555]);
        assert_eq!(h2.engine, vec![555]);
        assert_eq!(
            h2.logs,
            vec![
                "entity 4 (car): creating (try 1) -> made",
                "vehicle 4 (owner 2): 0x0000000000001234 created in 3000 ms",
            ]
        );

        let mut h3 = Mock::new();
        let mut flow3 = SpawnFlow::default();
        let mut rm3 = ready_rm(10, 0x1234, pose([0.0; 3], 0.0));
        flow3.job = SpawnJob {
            state: 3,
            id: 4,
            vehicle: true,
            first_seen: 11,
            ..SpawnJob::default()
        };
        assert!(!try_spawn_vehicle(&mut h3, &cfg, &mut flow3, 4, &mut rm3, 2000));
        assert_eq!(flow3.job.state, 3);
        assert!(h3.room_calls.is_empty());
    }

    #[test]
    fn ask_spawn_copies_player_stamp_from_remote() {
        let mut flow = SpawnFlow::default();
        let mut rm = ready_rm(10, 0x1234, pose([1.0, 2.0, 3.0], 0.5));
        rm.kind = ENTITY_PLAYER;
        rm.player_spawn.begin(7);
        rm.player_spawn.new_appearance();
        rm.player_spawn.revived();
        ask_spawn(&mut flow, 9, &rm, false, 0x1234, [1.0, 2.0, 3.0], 0.5, 2000);
        assert!(flow.job.player);
        assert_eq!(flow.job.player_stamp, rm.player_spawn);
        assert_eq!(flow.job.player_stamp.occurrence, 7);
        assert_eq!(flow.job.player_stamp.appearance, 1);
        assert_eq!(flow.job.player_stamp.life, 1);
        assert_eq!(flow.job.asked, 2000);
    }
}
