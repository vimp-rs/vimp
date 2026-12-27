use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::Mutex;

use vimp_client::aim;
use vimp_client::aimsync as rs;
use vimp_client::follow;
use vimp_client::scripts::env::Entity as EnvEntity;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP: u64 = 0x79B6_1FEA_F10E_504E;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const GET_IS_TASK_ACTIVE: u64 = 0x3855_BEAA_4F89_FCCE;
const SET_PED_DESIRED_MOVE_BLEND_RATIO: u64 = 0x8E96_ED3A_E167_D537;
const GET_ENTITY_SPEED: u64 = 0x5ACC_207E_0494_5AEF;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const IS_PED_RELOADING: u64 = 0x739B_A6AE_DB4E_FF39;
const K_CIV_GROUP: u32 = 0xE884_F9B9;
const DEFAULT_AIM_EVERY_MS: u64 = 0x4059_0000_0000_0000;

static AIM_SYNC: AtomicBool = AtomicBool::new(true);
static AIM_EXTRAP_MS: AtomicI32 = AtomicI32::new(80);
static AIM_EVERY_MS: AtomicU64 = AtomicU64::new(DEFAULT_AIM_EVERY_MS);

#[repr(C, align(16))]
struct TaskBlock([u8; aim::BLOCK_SIZE]);

fn cells_valid(a: u64, b: u64) -> bool {
    a != 0 || b != 0
}

fn unpack_vec(ret: &[u64; 4]) -> [f32; 3] {
    [
        f32::from_bits(ret[0] as u32),
        f32::from_bits((ret[0] >> 32) as u32),
        f32::from_bits(ret[1] as u32),
    ]
}

fn vec_arg(p: [f32; 3]) -> [u64; 2] {
    [
        u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32),
        u64::from(p[2].to_bits()),
    ]
}

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn key_of(&mut self, a: u64, b: u64) -> u64;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn aim_sync(&mut self) -> bool;
    fn aim_extrap_ms(&mut self) -> i32;
    fn aim_every_ms(&mut self) -> f64;
    fn remote(&mut self, id: u16) -> Option<rs::Remote>;
    fn log(&mut self, line: &str);
    fn bb(&mut self, id: u16, what: &str, at: Option<[f32; 3]>, extra: f32);
    fn now_ms(&mut self) -> u64;

    fn native_bool(&mut self, id: u64, args: &[u64]) -> bool {
        self.call_native(id, args).is_some_and(|ret| ret[0] != 0)
    }

    fn player_ped(&mut self) -> u64 {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn entity_valid(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        cells_valid(a, b)
    }

    fn entity_exists(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(DOES_ENTITY_EXIST, &[a, b])
    }

    fn entity_dead(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_ENTITY_DEAD, &[a, b])
    }

    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_PED_IN_ANY_VEHICLE, &[a, b, 0, 0, 0])
    }

    fn guarded_immune(&mut self, me: u64, immune: bool) -> bool {
        let (a, b) = self.entity_of(me);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(
            SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
            &[a, b, u64::from(!immune), u64::from(K_CIV_GROUP)],
        )
        .is_some()
    }

    fn weapon_task_call(&mut self, ped: u64, block: &[u8; aim::BLOCK_SIZE]) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        let mut aligned = TaskBlock([0u8; aim::BLOCK_SIZE]);
        aligned.0.copy_from_slice(block);
        let ptr = aligned.0.as_mut_ptr() as usize as u64;
        self.call_native(rs::K_TASK_SHOOT_WITH_WEAPON, &[a, b, ptr])
            .is_some()
    }

    fn walk_aim_task_call(
        &mut self,
        ped: u64,
        goal: [f32; 3],
        at: [f32; 3],
        blend: f32,
    ) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        let g = vec_arg(goal);
        let t = vec_arg(at);
        self.call_native(
            rs::K_GO_TO_WHILE_AIMING,
            &[
                a,
                b,
                g[0],
                g[1],
                t[0],
                t[1],
                u64::from(blend.to_bits()),
                u64::from(0.5f32.to_bits()),
                0,
                0,
                0,
                0,
                0,
            ],
        )
        .is_some()
    }

    fn clear_ped_tasks(&mut self, ped: u64) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(CLEAR_PED_TASKS, &[a, b, 0, 0]).is_some()
    }

    fn gun_task_active(&mut self, ped: u64) -> i32 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return -1;
        }
        match self.call_native(
            GET_IS_TASK_ACTIVE,
            &[a, b, rs::K_GUN_TASK as u32 as u64],
        ) {
            Some(ret) => {
                if ret[0] != 0 {
                    1
                } else {
                    0
                }
            }
            None => -1,
        }
    }

    fn guarded_reloading(&mut self, ped: u64) -> Option<bool> {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return None;
        }
        self.call_native(IS_PED_RELOADING, &[a, b])
            .map(|ret| ret[0] != 0)
    }

    fn weapon_entity(&mut self, ped: u64) -> Option<u64> {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return None;
        }
        let ret = self.call_native(rs::K_WEAPON_ENTITY, &[a, b, 0])?;
        Some(self.key_of(ret[0], ret[1]))
    }

    fn bone_index_by_name(&mut self, entity: u64, hash: u32) -> Option<i32> {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return None;
        }
        let ret = self.call_native(rs::K_BONE_INDEX_BY_NAME, &[a, b, u64::from(hash)])?;
        Some(ret[0] as u32 as i32)
    }

    fn bone_position(&mut self, entity: u64, bone: i32) -> Option<[f32; 3]> {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return None;
        }
        let ret = self.call_native(
            rs::K_BONE_POSITION,
            &[a, b, bone as u32 as u64],
        )?;
        Some(unpack_vec(&ret))
    }

    fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]> {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return None;
        }
        let ret = self.call_native(GET_ENTITY_COORDS, &[a, b, 0])?;
        Some(unpack_vec(&ret))
    }

    fn is_weapon_throwable(&mut self, hash: u32) -> Option<bool> {
        self.call_native(rs::K_IS_WEAPON_THROWABLE, &[u64::from(hash)])
            .map(|ret| ret[0] != 0)
    }

    fn set_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return;
        }
        let _ = self.call_native(
            SET_PED_DESIRED_MOVE_BLEND_RATIO,
            &[a, b, u64::from(ratio.to_bits())],
        );
    }

    fn entity_speed(&mut self, entity: u64) -> f32 {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return 0.0;
        }
        match self.call_native(GET_ENTITY_SPEED, &[a, b]) {
            Some(ret) => f32::from_bits(ret[0] as u32),
            None => 0.0,
        }
    }
}

struct BbSink {
    file: Option<File>,
}

static BB_SINK: Mutex<Option<BbSink>> = Mutex::new(None);

pub struct ProdBackend;

impl ProdBackend {
    fn native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
        let mut inv = crate::session::app().invoker.lock().ok()?;
        if !inv.native_exists(id) {
            return None;
        }
        let ret = inv.invoke(id, args);
        if inv.last_fault() != 0 {
            return None;
        }
        let mut out = [0u64; 4];
        out.copy_from_slice(&ret[..4]);
        Some(out)
    }
}

impl Backend for ProdBackend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
        self.native(id, args)
    }

    fn entity_of(&mut self, key: u64) -> (u64, u64) {
        let e = crate::script_worker::entity_of(key);
        (e.a, e.b)
    }

    fn key_of(&mut self, a: u64, b: u64) -> u64 {
        crate::script_worker::key_of(EnvEntity { a, b })
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        crate::session::app()
            .invoker
            .lock()
            .map(|inv| inv.native_exists(hash))
            .unwrap_or(false)
    }

    fn aim_sync(&mut self) -> bool {
        AIM_SYNC.load(Ordering::Relaxed)
    }

    fn aim_extrap_ms(&mut self) -> i32 {
        AIM_EXTRAP_MS.load(Ordering::Relaxed)
    }

    fn aim_every_ms(&mut self) -> f64 {
        f64::from_bits(AIM_EVERY_MS.load(Ordering::Relaxed))
    }

    fn remote(&mut self, id: u16) -> Option<rs::Remote> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        let rm = state.remotes.get(&id)?;
        if rm.spawn.left {
            return None;
        }
        let info = state.remote_aim.get(&id).cloned().unwrap_or_default();
        let name = state
            .remote_names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| rm.name.clone());
        Some(rs::Remote {
            name,
            ped: rm.spawn.ped,
            weapon: state.remote_weapon.get(&id).copied().unwrap_or(0),
            dead: state.remote_dead.get(&id).copied().unwrap_or(false),
            stance: 0,
            aiming: info.aiming,
            aim_at: info.aim_at,
            aim_at_when: info.aim_at_when,
            aim_prev: info.aim_prev,
            aim_prev_when: info.aim_prev_when,
            shot_at: info.shot_at,
            shot_at_when: info.shot_at_when,
            ..rs::Remote::default()
        })
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }

    fn bb(&mut self, id: u16, what: &str, at: Option<[f32; 3]>, extra: f32) {
        let mut guard = BB_SINK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = guard.get_or_insert_with(|| {
            let dir = crate::session::app()
                .hook_dir
                .read()
                .map(|d| d.clone())
                .unwrap_or_default();
            let file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(dir.join("ViceHook-cajanegra.log"))
                .ok();
            BbSink { file }
        });
        let Some(file) = sink.file.as_mut() else {
            return;
        };
        let t = self.now_ms();
        let line = match at {
            Some(a) => format!(
                "{} {} {} {:.2} {:.2} {:.2} {:.2}",
                t, id, what, a[0], a[1], a[2], extra
            ),
            None => format!("{} {} {} {:.2}", t, id, what, extra),
        };
        let _ = writeln!(file, "{line}");
        let _ = file.flush();
    }

    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MeleeGuard {
    pub on: bool,
    pub who: u64,
    pub until: u64,
    pub broken: bool,
    pub lines: u32,
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
    melee: &'a mut MeleeGuard,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B, melee: &'a mut MeleeGuard) -> Self {
        Host { backend, melee }
    }

    pub fn player_ped(&mut self) -> u64 {
        self.backend.player_ped()
    }

    pub fn refresh_guard(&mut self, now: u64) {
        let me = self.backend.player_ped();
        melee_guard(self.backend, self.melee, me, now);
    }
}

fn melee_guard<B: Backend>(backend: &mut B, guard: &mut MeleeGuard, me: u64, now: u64) {
    if guard.on && me != guard.who {
        guard.on = false;
    }
    let valid = me != 0 && backend.entity_valid(me);
    let want = !guard.broken && now < guard.until && valid && !backend.entity_dead(me);
    if want != guard.on && valid {
        if !backend.guarded_immune(me, want) {
            guard.broken = true;
            guard.until = 0;
            backend.log(
                "melee: guard: SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP failed (guarded): copies fighting us only face us",
            );
            return;
        }
        guard.on = want;
        guard.who = me;
        if guard.lines < 20 {
            guard.lines += 1;
            backend.log(if want {
                "melee: guard on: a copy fires its own weapon; its bullets cannot hurt us here"
            } else {
                "melee: guard off: civilians can hurt us again"
            });
        }
    }
}

impl<B: Backend> rs::Host for Host<'_, B> {
    fn aim_sync_on(&mut self) -> bool {
        self.backend.aim_sync()
    }

    fn aim_extrap_ms(&mut self) -> i32 {
        self.backend.aim_extrap_ms()
    }

    fn aim_every_ms(&mut self) -> f64 {
        self.backend.aim_every_ms()
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        self.backend.native_exists(hash)
    }

    fn log(&mut self, line: &str) {
        self.backend.log(line);
    }

    fn bb(&mut self, id: u16, what: &str, at: Option<[f32; 3]>, extra: f32) {
        self.backend.bb(id, what, at, extra);
    }

    fn weapon_task_call(&mut self, ped: u64, block: &[u8; aim::BLOCK_SIZE]) -> bool {
        self.backend.weapon_task_call(ped, block)
    }

    fn walk_aim_task_call(&mut self, ped: u64, goal: [f32; 3], at: [f32; 3], blend: f32) -> bool {
        self.backend.walk_aim_task_call(ped, goal, at, blend)
    }

    fn clear_ped_tasks(&mut self, ped: u64) -> bool {
        self.backend.clear_ped_tasks(ped)
    }

    fn gun_task_active(&mut self, ped: u64) -> i32 {
        self.backend.gun_task_active(ped)
    }

    fn guarded_reloading(&mut self, ped: u64) -> Option<bool> {
        self.backend.guarded_reloading(ped)
    }

    fn weapon_entity(&mut self, ped: u64) -> Option<u64> {
        self.backend.weapon_entity(ped)
    }

    fn entity_valid(&mut self, entity: u64) -> bool {
        self.backend.entity_valid(entity)
    }

    fn entity_exists(&mut self, entity: u64) -> bool {
        self.backend.entity_exists(entity)
    }

    fn bone_index_by_name(&mut self, entity: u64, hash: u32) -> Option<i32> {
        self.backend.bone_index_by_name(entity, hash)
    }

    fn bone_position(&mut self, entity: u64, bone: i32) -> Option<[f32; 3]> {
        self.backend.bone_position(entity, bone)
    }

    fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]> {
        self.backend.entity_coords(entity)
    }

    fn is_weapon_throwable(&mut self, hash: u32) -> Option<bool> {
        self.backend.is_weapon_throwable(hash)
    }

    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        self.backend.ped_in_any_vehicle(ped)
    }

    fn set_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
        self.backend.set_desired_move_blend_ratio(ped, ratio);
    }

    fn entity_speed(&mut self, entity: u64) -> f32 {
        self.backend.entity_speed(entity)
    }

    fn melee_guard_broken(&mut self) -> bool {
        self.melee.broken
    }

    fn melee_guard_until(&mut self) -> u64 {
        self.melee.until
    }

    fn set_melee_guard_until(&mut self, until: u64) {
        self.melee.until = until;
    }

    fn refresh_melee_guard(&mut self, now: u64) {
        self.refresh_guard(now);
    }

    fn melee_guard_on(&mut self) -> bool {
        self.melee.on
    }
}

pub struct State {
    pub sync: rs::AimSync,
    pub remotes: BTreeMap<u16, rs::Remote>,
    pub melee: MeleeGuard,
}

impl Default for State {
    fn default() -> Self {
        State {
            sync: rs::AimSync::new(),
            remotes: BTreeMap::new(),
            melee: MeleeGuard::default(),
        }
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn lock_tests() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    AIM_SYNC.store(true, Ordering::Relaxed);
    AIM_EXTRAP_MS.store(80, Ordering::Relaxed);
    AIM_EVERY_MS.store(100.0f64.to_bits(), Ordering::Relaxed);
}

fn state_lock() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn state_mut(guard: &mut Option<State>) -> &mut State {
    guard.get_or_insert_with(State::default)
}

pub fn configure(aim_sync: bool, aim_extrap_ms: i32) {
    AIM_SYNC.store(aim_sync, Ordering::Relaxed);
    AIM_EXTRAP_MS.store(aim_extrap_ms.clamp(0, 250), Ordering::Relaxed);
}

pub fn set_aim_every_ms(ms: f64) {
    let value = if ms.is_finite() && ms > 0.0 {
        ms
    } else {
        f64::from_bits(DEFAULT_AIM_EVERY_MS)
    };
    AIM_EVERY_MS.store(value.to_bits(), Ordering::Relaxed);
}

fn merge_meta(rm: &mut rs::Remote, base: rs::Remote) {
    rm.name = base.name;
    rm.ped = base.ped;
    rm.weapon = base.weapon;
    rm.dead = base.dead;
    rm.stance = base.stance;
    rm.aiming = base.aiming;
    rm.aim_at = base.aim_at;
    rm.aim_at_when = base.aim_at_when;
    rm.aim_prev = base.aim_prev;
    rm.aim_prev_when = base.aim_prev_when;
    rm.shot_at = base.shot_at;
    rm.shot_at_when = base.shot_at_when;
}

pub fn step(now: u64) {
    let mut guard = state_lock();
    let state = state_mut(&mut guard);
    let mut backend = ProdBackend;
    let me = backend.player_ped();
    melee_guard(&mut backend, &mut state.melee, me, now);
    let State { sync, melee, .. } = state;
    let mut host = Host::new(&mut backend, melee);
    let _ = sync.on(&mut host);
}

pub fn reset() {
    let mut guard = state_lock();
    if let Some(state) = guard.as_mut() {
        state.remotes.clear();
        state.melee = MeleeGuard::default();
    }
}

pub fn on() -> bool {
    let mut guard = state_lock();
    let state = state_mut(&mut guard);
    let mut backend = ProdBackend;
    let State { sync, melee, .. } = state;
    let mut host = Host::new(&mut backend, melee);
    sync.on(&mut host)
}

pub fn counts() -> rs::Counts {
    let guard = state_lock();
    guard
        .as_ref()
        .map(|state| state.sync.counts.clone())
        .unwrap_or_default()
}

pub fn melee_guard_on() -> bool {
    let guard = state_lock();
    guard.as_ref().is_some_and(|state| state.melee.on)
}

pub fn shot(id: u16, at: [f32; 3], now: u64) -> bool {
    let mut guard = state_lock();
    let state = state_mut(&mut guard);
    let mut backend = ProdBackend;
    let Some(base) = backend.remote(id) else {
        return false;
    };
    let State { sync, remotes, melee } = state;
    let rm = remotes.entry(id).or_default();
    merge_meta(rm, base);
    let mut host = Host::new(&mut backend, melee);
    sync.shot(&mut host, id, rm, &at, now)
}

pub fn throw_it(id: u16, at: [f32; 3], now: u64) -> bool {
    let mut guard = state_lock();
    let state = state_mut(&mut guard);
    let mut backend = ProdBackend;
    let Some(base) = backend.remote(id) else {
        return false;
    };
    let State { sync, remotes, melee } = state;
    let rm = remotes.entry(id).or_default();
    merge_meta(rm, base);
    let mut host = Host::new(&mut backend, melee);
    sync.throw_it(&mut host, id, rm, &at, now)
}

pub fn muzzle(
    ped: u64,
    copy: &[f32; 3],
    to: &[f32; 3],
    from: &mut [f32; 3],
    obj: &mut u64,
) -> bool {
    let mut guard = state_lock();
    let state = state_mut(&mut guard);
    let mut backend = ProdBackend;
    let State { sync, melee, .. } = state;
    let mut host = Host::new(&mut backend, melee);
    sync.muzzle(&mut host, ped, copy, to, from, obj)
}

#[allow(clippy::too_many_arguments)]
pub fn frame(
    id: u16,
    o: &follow::Step,
    cur: [f32; 3],
    pose: [f32; 3],
    now: u64,
    vel: [f32; 3],
    mbr: f32,
) -> bool {
    let mut guard = state_lock();
    let state = state_mut(&mut guard);
    let mut backend = ProdBackend;
    let Some(base) = backend.remote(id) else {
        return false;
    };
    let State { sync, remotes, melee } = state;
    let rm = remotes.entry(id).or_default();
    merge_meta(rm, base);
    let mut host = Host::new(&mut backend, melee);
    sync.frame(&mut host, id, rm, o, cur, pose, now, vel, mbr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    struct Mock {
        calls: Vec<(u64, Vec<u64>)>,
        results: BTreeMap<u64, Option<[u64; 4]>>,
        natives: BTreeSet<u64>,
        cells: BTreeMap<u64, (u64, u64)>,
        keys: BTreeMap<(u64, u64), u64>,
        aim_sync: bool,
        extrap_ms: i32,
        aim_every: f64,
        remotes: BTreeMap<u16, rs::Remote>,
        logs: Vec<String>,
        bb_calls: Vec<(u16, String, Option<[f32; 3]>, f32)>,
        blocks: Vec<Vec<u8>>,
        block_ptrs: Vec<u64>,
        now: u64,
    }

    impl Mock {
        fn new() -> Self {
            let mut natives = BTreeSet::new();
            for k in [
                rs::K_TASK_SHOOT_WITH_WEAPON,
                rs::K_GO_TO_WHILE_AIMING,
                rs::K_WEAPON_ENTITY,
                rs::K_BONE_INDEX_BY_NAME,
                rs::K_BONE_POSITION,
            ] {
                natives.insert(k);
            }
            Mock {
                calls: Vec::new(),
                results: BTreeMap::new(),
                natives,
                cells: BTreeMap::new(),
                keys: BTreeMap::new(),
                aim_sync: true,
                extrap_ms: 80,
                aim_every: 100.0,
                remotes: BTreeMap::new(),
                logs: Vec::new(),
                bb_calls: Vec::new(),
                blocks: Vec::new(),
                block_ptrs: Vec::new(),
                now: 1000,
            }
        }

        fn add(&mut self, key: u64, base: u64) {
            self.cells.insert(key, (base, base + 1));
            self.keys.insert((base, base + 1), key);
        }

        fn set(&mut self, id: u64, ret: Option<[u64; 4]>) {
            self.results.insert(id, ret);
        }

        fn last(&self) -> &(u64, Vec<u64>) {
            self.calls.last().unwrap()
        }

        fn count(&self, id: u64) -> usize {
            self.calls.iter().filter(|(c, _)| *c == id).count()
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            if id == rs::K_TASK_SHOOT_WITH_WEAPON && args.len() >= 3 {
                let ptr = args[2];
                self.block_ptrs.push(ptr);
                let bytes =
                    unsafe { std::slice::from_raw_parts(ptr as *const u8, aim::BLOCK_SIZE) };
                self.blocks.push(bytes.to_vec());
            }
            self.results.get(&id).copied().flatten()
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            if key == 0 {
                return (0, 0);
            }
            self.cells.get(&key).copied().unwrap_or((0, 0))
        }

        fn key_of(&mut self, a: u64, b: u64) -> u64 {
            if a == 0 && b == 0 {
                return 0;
            }
            self.keys.get(&(a, b)).copied().unwrap_or(0)
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }

        fn aim_sync(&mut self) -> bool {
            self.aim_sync
        }

        fn aim_extrap_ms(&mut self) -> i32 {
            self.extrap_ms
        }

        fn aim_every_ms(&mut self) -> f64 {
            self.aim_every
        }

        fn remote(&mut self, id: u16) -> Option<rs::Remote> {
            self.remotes.get(&id).cloned()
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn bb(&mut self, id: u16, what: &str, at: Option<[f32; 3]>, extra: f32) {
            self.bb_calls.push((id, what.to_string(), at, extra));
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }
    }

    fn pack_vec(p: [f32; 3]) -> [u64; 4] {
        [
            u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32),
            u64::from(p[2].to_bits()),
            0,
            0,
        ]
    }

    fn u32_at(b: &[u8], off: usize) -> u32 {
        u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn i32_at(b: &[u8], off: usize) -> i32 {
        i32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn f32_at(b: &[u8], off: usize) -> f32 {
        f32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn record_of(b: &[u8]) -> (u32, [f32; 3], i32, u32) {
        (
            u32_at(b, 0),
            [f32_at(b, 0x30), f32_at(b, 0x34), f32_at(b, 0x38)],
            i32_at(b, 0x40),
            u32_at(b, 0x44),
        )
    }

    fn on_with(b: &mut Mock, melee: &mut MeleeGuard, sync: &mut rs::AimSync) -> bool {
        let mut host = Host::new(b, melee);
        sync.on(&mut host)
    }

    #[test]
    fn configure_and_global_state_defaults_reset() {
        let _guard = lock_tests();
        reset_for_tests();
        configure(true, 80);
        assert!(AIM_SYNC.load(Ordering::Relaxed));
        assert_eq!(AIM_EXTRAP_MS.load(Ordering::Relaxed), 80);
        assert_eq!(f64::from_bits(AIM_EVERY_MS.load(Ordering::Relaxed)), 100.0);
        configure(false, -20);
        assert!(!AIM_SYNC.load(Ordering::Relaxed));
        assert_eq!(AIM_EXTRAP_MS.load(Ordering::Relaxed), 0);
        configure(true, 999);
        assert_eq!(AIM_EXTRAP_MS.load(Ordering::Relaxed), 250);
        set_aim_every_ms(50.0);
        assert_eq!(f64::from_bits(AIM_EVERY_MS.load(Ordering::Relaxed)), 50.0);
        set_aim_every_ms(0.0);
        assert_eq!(f64::from_bits(AIM_EVERY_MS.load(Ordering::Relaxed)), 100.0);
        set_aim_every_ms(f64::NAN);
        assert_eq!(f64::from_bits(AIM_EVERY_MS.load(Ordering::Relaxed)), 100.0);
        set_aim_every_ms(f64::INFINITY);
        assert_eq!(f64::from_bits(AIM_EVERY_MS.load(Ordering::Relaxed)), 100.0);
        {
            let mut guard = state_lock();
            let state = state_mut(&mut guard);
            state.remotes.insert(9, rs::Remote::default());
            state.melee.on = true;
        }
        assert!(melee_guard_on());
        reset();
        assert!(!melee_guard_on());
        let guard = state_lock();
        assert!(guard.as_ref().is_some_and(|s| s.remotes.is_empty()));
        drop(guard);
        reset_for_tests();
        assert!(AIM_SYNC.load(Ordering::Relaxed));
        assert_eq!(AIM_EXTRAP_MS.load(Ordering::Relaxed), 80);
        let guard = state_lock();
        assert!(guard.is_none());
        drop(guard);
        assert_eq!(counts(), rs::Counts::default());
        assert!(!melee_guard_on());
    }

    #[test]
    fn default_backend_maps_entity_checks_and_faults() {
        let mut b = Mock::new();
        b.add(10, 100);
        b.set(PLAYER_PED_ID, Some([100, 101, 0, 0]));
        assert_eq!(b.player_ped(), 10);
        assert_eq!(b.last(), &(PLAYER_PED_ID, vec![]));
        b.set(PLAYER_PED_ID, None);
        assert_eq!(b.player_ped(), 0);
        b.set(PLAYER_PED_ID, Some([0, 0, 0, 0]));
        assert_eq!(b.player_ped(), 0);

        assert!(b.entity_valid(10));
        assert!(!b.entity_valid(0));
        assert!(!b.entity_valid(99));

        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        assert!(b.entity_exists(10));
        assert_eq!(b.last(), &(DOES_ENTITY_EXIST, vec![100, 101]));
        b.set(DOES_ENTITY_EXIST, None);
        assert!(!b.entity_exists(10));
        let before = b.calls.len();
        assert!(!b.entity_exists(0));
        assert_eq!(b.calls.len(), before);

        b.set(IS_ENTITY_DEAD, Some([1, 0, 0, 0]));
        assert!(b.entity_dead(10));
        assert_eq!(b.last(), &(IS_ENTITY_DEAD, vec![100, 101]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        assert!(!b.entity_dead(10));
        b.set(IS_ENTITY_DEAD, None);
        assert!(!b.entity_dead(10));

        b.set(IS_PED_IN_ANY_VEHICLE, Some([1, 0, 0, 0]));
        assert!(b.ped_in_any_vehicle(10));
        assert_eq!(b.last(), &(IS_PED_IN_ANY_VEHICLE, vec![100, 101, 0, 0, 0]));
        b.set(IS_PED_IN_ANY_VEHICLE, None);
        assert!(!b.ped_in_any_vehicle(10));

        b.set(
            SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
            Some([0, 0, 0, 0]),
        );
        assert!(b.guarded_immune(10, true));
        assert_eq!(
            b.last(),
            &(
                SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
                vec![100, 101, 0, u64::from(K_CIV_GROUP)]
            )
        );
        assert!(b.guarded_immune(10, false));
        assert_eq!(b.last().1, vec![100, 101, 1, u64::from(K_CIV_GROUP)]);
        b.set(SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, None);
        assert!(!b.guarded_immune(10, true));
    }

    #[test]
    fn default_backend_maps_weapon_and_walk_tasks_and_clear() {
        let mut b = Mock::new();
        b.add(10, 100);
        let block = [0x5Au8; aim::BLOCK_SIZE];
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, Some([0, 0, 0, 0]));
        assert!(b.weapon_task_call(10, &block));
        assert_eq!(b.last().0, rs::K_TASK_SHOOT_WITH_WEAPON);
        assert_eq!(b.last().1.len(), 3);
        assert_eq!(b.last().1[0], 100);
        assert_eq!(b.last().1[1], 101);
        assert_eq!(b.block_ptrs[0] % 16, 0);
        assert_eq!(b.blocks[0], block);
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, None);
        assert!(!b.weapon_task_call(10, &block));
        let before = b.calls.len();
        assert!(!b.weapon_task_call(0, &block));
        assert_eq!(b.calls.len(), before);

        let goal = [1.5f32, -2.25, 3.0];
        let at = [4.0f32, 5.5, -6.0];
        b.set(rs::K_GO_TO_WHILE_AIMING, Some([0, 0, 0, 0]));
        assert!(b.walk_aim_task_call(10, goal, at, 0.75));
        assert_eq!(b.last().0, rs::K_GO_TO_WHILE_AIMING);
        assert_eq!(
            b.last().1,
            vec![
                100,
                101,
                u64::from(goal[0].to_bits()) | (u64::from(goal[1].to_bits()) << 32),
                u64::from(goal[2].to_bits()),
                u64::from(at[0].to_bits()) | (u64::from(at[1].to_bits()) << 32),
                u64::from(at[2].to_bits()),
                u64::from(0.75f32.to_bits()),
                u64::from(0.5f32.to_bits()),
                0,
                0,
                0,
                0,
                0,
            ]
        );
        b.set(rs::K_GO_TO_WHILE_AIMING, None);
        assert!(!b.walk_aim_task_call(10, goal, at, 0.75));

        b.set(CLEAR_PED_TASKS, Some([0, 0, 0, 0]));
        assert!(b.clear_ped_tasks(10));
        assert_eq!(b.last(), &(CLEAR_PED_TASKS, vec![100, 101, 0, 0]));
        b.set(CLEAR_PED_TASKS, None);
        assert!(!b.clear_ped_tasks(10));
    }

    #[test]
    fn default_backend_maps_task_reload_and_muzzle_reads() {
        let mut b = Mock::new();
        b.add(10, 100);
        b.add(50, 500);

        b.set(GET_IS_TASK_ACTIVE, Some([1, 0, 0, 0]));
        assert_eq!(b.gun_task_active(10), 1);
        assert_eq!(
            b.last(),
            &(GET_IS_TASK_ACTIVE, vec![100, 101, rs::K_GUN_TASK as u32 as u64])
        );
        b.set(GET_IS_TASK_ACTIVE, Some([0, 0, 0, 0]));
        assert_eq!(b.gun_task_active(10), 0);
        b.set(GET_IS_TASK_ACTIVE, None);
        assert_eq!(b.gun_task_active(10), -1);
        assert_eq!(b.gun_task_active(0), -1);

        b.set(IS_PED_RELOADING, Some([1, 0, 0, 0]));
        assert_eq!(b.guarded_reloading(10), Some(true));
        assert_eq!(b.last(), &(IS_PED_RELOADING, vec![100, 101]));
        b.set(IS_PED_RELOADING, Some([0, 0, 0, 0]));
        assert_eq!(b.guarded_reloading(10), Some(false));
        b.set(IS_PED_RELOADING, None);
        assert_eq!(b.guarded_reloading(10), None);
        assert_eq!(b.guarded_reloading(0), None);

        b.set(rs::K_WEAPON_ENTITY, Some([500, 501, 0, 0]));
        assert_eq!(b.weapon_entity(10), Some(50));
        assert_eq!(b.last(), &(rs::K_WEAPON_ENTITY, vec![100, 101, 0]));
        b.set(rs::K_WEAPON_ENTITY, Some([0, 0, 0, 0]));
        assert_eq!(b.weapon_entity(10), Some(0));
        b.set(rs::K_WEAPON_ENTITY, None);
        assert_eq!(b.weapon_entity(10), None);
        let before = b.calls.len();
        assert_eq!(b.weapon_entity(0), None);
        assert_eq!(b.calls.len(), before);

        b.set(rs::K_BONE_INDEX_BY_NAME, Some([0xFFFF_FFFE, 0, 0, 0]));
        assert_eq!(b.bone_index_by_name(50, aim::GUN_MUZZLE), Some(-2));
        assert_eq!(
            b.last(),
            &(
                rs::K_BONE_INDEX_BY_NAME,
                vec![500, 501, u64::from(aim::GUN_MUZZLE)]
            )
        );
        b.set(rs::K_BONE_INDEX_BY_NAME, Some([3, 0, 0, 0]));
        assert_eq!(b.bone_index_by_name(50, aim::GUN_MUZZLE), Some(3));
        b.set(rs::K_BONE_INDEX_BY_NAME, None);
        assert_eq!(b.bone_index_by_name(50, aim::GUN_MUZZLE), None);
        assert_eq!(b.bone_index_by_name(0, aim::GUN_MUZZLE), None);

        let pos = [1.25f32, 2.25, 3.25];
        b.set(rs::K_BONE_POSITION, Some(pack_vec(pos)));
        assert_eq!(b.bone_position(50, 3), Some(pos));
        assert_eq!(b.last(), &(rs::K_BONE_POSITION, vec![500, 501, 3]));
        b.set(rs::K_BONE_POSITION, None);
        assert_eq!(b.bone_position(50, 3), None);
        assert_eq!(b.bone_position(0, 3), None);

        let coords = [5.0f32, 6.0, 7.0];
        b.set(GET_ENTITY_COORDS, Some(pack_vec(coords)));
        assert_eq!(b.entity_coords(50), Some(coords));
        assert_eq!(b.last(), &(GET_ENTITY_COORDS, vec![500, 501, 0]));
        b.set(GET_ENTITY_COORDS, None);
        assert_eq!(b.entity_coords(50), None);
        assert_eq!(b.entity_coords(0), None);
    }

    #[test]
    fn default_backend_maps_throwable_blend_and_speed() {
        let mut b = Mock::new();
        b.add(10, 100);
        b.set(rs::K_IS_WEAPON_THROWABLE, Some([1, 0, 0, 0]));
        assert_eq!(b.is_weapon_throwable(0x1234), Some(true));
        assert_eq!(b.last(), &(rs::K_IS_WEAPON_THROWABLE, vec![0x1234]));
        b.set(rs::K_IS_WEAPON_THROWABLE, Some([0, 0, 0, 0]));
        assert_eq!(b.is_weapon_throwable(0x1234), Some(false));
        b.set(rs::K_IS_WEAPON_THROWABLE, None);
        assert_eq!(b.is_weapon_throwable(0x1234), None);

        b.set(SET_PED_DESIRED_MOVE_BLEND_RATIO, Some([0, 0, 0, 0]));
        b.set_desired_move_blend_ratio(10, 1.5);
        assert_eq!(
            b.last(),
            &(
                SET_PED_DESIRED_MOVE_BLEND_RATIO,
                vec![100, 101, u64::from(1.5f32.to_bits())]
            )
        );
        let before = b.calls.len();
        b.set_desired_move_blend_ratio(0, 1.5);
        assert_eq!(b.calls.len(), before);

        b.set(GET_ENTITY_SPEED, Some([u64::from(2.25f32.to_bits()), 0, 0, 0]));
        assert_eq!(b.entity_speed(10), 2.25);
        assert_eq!(b.last(), &(GET_ENTITY_SPEED, vec![100, 101]));
        b.set(GET_ENTITY_SPEED, None);
        assert_eq!(b.entity_speed(10), 0.0);
        assert_eq!(b.entity_speed(0), 0.0);
    }

    #[test]
    fn host_enable_logs_disabled_missing_and_full() {
        let mut b = Mock::new();
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        b.aim_sync = false;
        assert!(!on_with(&mut b, &mut melee, &mut sync));
        assert_eq!(
            b.logs,
            vec!["aim: off: aim_sync=0 (an aiming copy is only turned to its player's aim)".to_string()]
        );

        let mut b = Mock::new();
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        b.natives.clear();
        assert!(!on_with(&mut b, &mut melee, &mut sync));
        assert_eq!(
            b.logs,
            vec!["aim: off: this game has neither the weapon task nor the walk-while-aiming task".to_string()]
        );

        let mut b = Mock::new();
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        b.natives.remove(&rs::K_GO_TO_WHILE_AIMING);
        assert!(on_with(&mut b, &mut melee, &mut sync));
        assert_eq!(
            b.logs,
            vec!["aim: on (aim_sync=1): an aiming copy raises its weapon at its player's aim (weapon task found, walk-while-aiming task NOT in this game); bullets leave the weapon's muzzle: yes; a standing copy fires its own weapon".to_string()]
        );
        b.logs.clear();
        assert!(on_with(&mut b, &mut melee, &mut sync));
        assert!(b.logs.is_empty());

        let mut b = Mock::new();
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        b.natives.remove(&rs::K_WEAPON_ENTITY);
        assert!(on_with(&mut b, &mut melee, &mut sync));
        assert!(b.logs[0].contains("muzzle: no (natives not in this game: from the gun hand)"));
    }

    #[test]
    fn host_drives_weapon_task_walk_task_and_reload_probes() {
        let mut b = Mock::new();
        b.add(20, 200);
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, Some([0, 0, 0, 0]));
        b.set(rs::K_GO_TO_WHILE_AIMING, Some([0, 0, 0, 0]));
        b.set(IS_PED_RELOADING, Some([1, 0, 0, 0]));
        b.set(GET_IS_TASK_ACTIVE, Some([0, 0, 0, 0]));
        b.set(CLEAR_PED_TASKS, Some([0, 0, 0, 0]));
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        assert!(on_with(&mut b, &mut melee, &mut sync));
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.weapon_task(
                &mut host,
                20,
                aim::MODE_FIRE,
                &[1.5, -2.0, 3.25],
                aim::FIRE_MS,
                aim::SINGLE_SHOT
            ));
            assert!(sync.walk_aim_task(
                &mut host,
                20,
                &[4.0, 5.0, 6.0],
                &[7.0, 8.0, 9.0],
                0.5
            ));
            assert!(sync.clear_tasks(&mut host, 20));
            assert_eq!(sync.gun_task_active(&mut host, 20), 0);
            assert_eq!(sync.guarded_reloading(&mut host, 20), Some(true));
        }
        let (mode, at, dur, pat) = record_of(&b.blocks[0]);
        assert_eq!(mode, aim::MODE_FIRE);
        assert_eq!(at, [1.5, -2.0, 3.25]);
        assert_eq!(dur, aim::FIRE_MS);
        assert_eq!(pat, aim::SINGLE_SHOT);
        assert_eq!(b.blocks[0][0x4C], 1);
        assert_eq!(b.blocks[0][0x4D], 1);
        let walk_call = b
            .calls
            .iter()
            .find(|(id, _)| *id == rs::K_GO_TO_WHILE_AIMING)
            .unwrap();
        assert_eq!(
            walk_call.1,
            vec![
                200,
                201,
                u64::from(4.0f32.to_bits()) | (u64::from(5.0f32.to_bits()) << 32),
                u64::from(6.0f32.to_bits()),
                u64::from(7.0f32.to_bits()) | (u64::from(8.0f32.to_bits()) << 32),
                u64::from(9.0f32.to_bits()),
                u64::from(0.5f32.to_bits()),
                u64::from(0.5f32.to_bits()),
                0,
                0,
                0,
                0,
                0,
            ]
        );
        assert_eq!(b.count(CLEAR_PED_TASKS), 1);
        assert_eq!(b.count(GET_IS_TASK_ACTIVE), 1);
        assert_eq!(b.count(IS_PED_RELOADING), 1);

        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, None);
        b.set(rs::K_GO_TO_WHILE_AIMING, None);
        let mut host = Host::new(&mut b, &mut melee);
        assert!(!sync.weapon_task(&mut host, 20, aim::MODE_AIM, &[0.0; 3], -1, 0));
        assert!(!sync.walk_aim_task(&mut host, 20, &[0.0; 3], &[0.0; 3], 1.0));
    }

    #[test]
    fn melee_guard_transitions_logs_breaks_and_caps_lines() {
        let mut b = Mock::new();
        b.add(10, 100);
        b.add(20, 200);
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        b.set(
            SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
            Some([0, 0, 0, 0]),
        );
        let mut g = MeleeGuard::default();
        melee_guard(&mut b, &mut g, 10, 100);
        assert!(!g.on);
        assert!(b.calls.is_empty());
        assert_eq!(g.lines, 0);

        g.until = 1000;
        let before = b.count(SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP);
        melee_guard(&mut b, &mut g, 99, 100);
        assert!(!g.on);
        assert!(!g.broken);
        assert_eq!(b.count(SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP), before);
        melee_guard(&mut b, &mut g, 10, 100);
        assert!(g.on);
        assert_eq!(g.who, 10);
        assert_eq!(
            b.last(),
            &(
                SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
                vec![100, 101, 0, u64::from(K_CIV_GROUP)]
            )
        );
        assert_eq!(
            b.logs,
            vec!["melee: guard on: a copy fires its own weapon; its bullets cannot hurt us here".to_string()]
        );
        assert_eq!(g.lines, 1);
        let calls = b.count(SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP);
        melee_guard(&mut b, &mut g, 10, 150);
        assert_eq!(b.count(SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP), calls);
        assert_eq!(g.lines, 1);

        melee_guard(&mut b, &mut g, 10, 1001);
        assert!(!g.on);
        assert_eq!(b.last().1, vec![100, 101, 1, u64::from(K_CIV_GROUP)]);
        assert_eq!(
            b.logs[1],
            "melee: guard off: civilians can hurt us again"
        );
        assert_eq!(g.lines, 2);

        g.until = 5000;
        melee_guard(&mut b, &mut g, 20, 2000);
        assert!(g.on);
        assert_eq!(g.who, 20);
        assert_eq!(b.last().1, vec![200, 201, 0, u64::from(K_CIV_GROUP)]);

        b.set(IS_ENTITY_DEAD, Some([1, 0, 0, 0]));
        melee_guard(&mut b, &mut g, 20, 2001);
        assert!(!g.on);
        assert_eq!(b.last().1, vec![200, 201, 1, u64::from(K_CIV_GROUP)]);

        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        b.set(SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, None);
        let mut g = MeleeGuard {
            until: 1000,
            ..MeleeGuard::default()
        };
        let logs_before = b.logs.len();
        melee_guard(&mut b, &mut g, 10, 100);
        assert!(g.broken);
        assert_eq!(g.until, 0);
        assert!(!g.on);
        assert_eq!(g.lines, 0);
        assert_eq!(
            b.logs.last().unwrap(),
            "melee: guard: SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP failed (guarded): copies fighting us only face us"
        );
        assert_eq!(b.logs.len(), logs_before + 1);
        b.set(
            SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
            Some([0, 0, 0, 0]),
        );
        let calls = b.calls.len();
        g.until = 9000;
        melee_guard(&mut b, &mut g, 10, 200);
        assert_eq!(b.calls.len(), calls);
        assert!(!g.on);

        let mut g = MeleeGuard::default();
        b.logs.clear();
        let mut now = 100u64;
        for _ in 0..25 {
            g.until = now + 1000;
            melee_guard(&mut b, &mut g, 10, now);
            now += 2000;
            melee_guard(&mut b, &mut g, 10, now);
            now += 10;
        }
        assert_eq!(g.lines, 20);
        assert_eq!(b.logs.len(), 20);
    }

    #[test]
    fn host_shot_guards_fires_and_reports_faults() {
        let mut b = Mock::new();
        b.add(10, 100);
        b.add(20, 200);
        b.set(PLAYER_PED_ID, Some([100, 101, 0, 0]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        b.set(
            SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
            Some([0, 0, 0, 0]),
        );
        b.set(IS_PED_IN_ANY_VEHICLE, Some([0, 0, 0, 0]));
        b.set(rs::K_IS_WEAPON_THROWABLE, Some([0, 0, 0, 0]));
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, Some([0, 0, 0, 0]));
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        assert!(on_with(&mut b, &mut melee, &mut sync));
        b.logs.clear();
        let mut rm = rs::Remote {
            name: "alice".to_string(),
            ped: 20,
            weapon: 0x1234,
            aim_ped: 20,
            ..rs::Remote::default()
        };
        rm.follow.standing = true;
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.shot(&mut host, 7, &mut rm, &[3.0, 4.0, 5.0], 1000));
        }
        assert_eq!(rm.shot_at, [3.0, 4.0, 5.0]);
        assert_eq!(rm.shot_at_when, 1000);
        assert_eq!(rm.aim_state.fired, 1000);
        assert_eq!(sync.counts.fired, 1);
        assert!(melee.on);
        assert_eq!(melee.until, 2000);
        assert_eq!(
            b.logs,
            vec![
                "melee: guard on: a copy fires its own weapon; its bullets cannot hurt us here".to_string(),
                "aim: player 7 (alice): its copy fires its own weapon with the weapon task (1 so far)".to_string(),
            ]
        );
        let (mode, at, dur, pat) = record_of(&b.blocks[0]);
        assert_eq!(mode, aim::MODE_FIRE);
        assert_eq!(at, [3.0, 4.0, 5.0]);
        assert_eq!(dur, aim::FIRE_MS);
        assert_eq!(pat, aim::SINGLE_SHOT);
        assert_eq!(
            b.calls
                .iter()
                .find(|(id, _)| *id == rs::K_IS_WEAPON_THROWABLE)
                .unwrap()
                .1,
            vec![0x1234]
        );

        let mut rm = rs::Remote {
            name: "bob".to_string(),
            ped: 20,
            weapon: 0x1234,
            aim_ped: 20,
            ..rs::Remote::default()
        };
        rm.follow.standing = true;
        let mut g = MeleeGuard {
            broken: true,
            ..MeleeGuard::default()
        };
        let calls = b.count(rs::K_TASK_SHOOT_WITH_WEAPON);
        {
            let mut host = Host::new(&mut b, &mut g);
            assert!(!sync.shot(&mut host, 8, &mut rm, &[1.0, 2.0, 3.0], 1200));
        }
        assert_eq!(b.count(rs::K_TASK_SHOOT_WITH_WEAPON), calls);
        assert_eq!(sync.counts.fired, 1);
        assert_eq!(rm.aim_state.fired, 0);
        assert_eq!(rm.shot_at_when, 1200);

        let mut g = MeleeGuard::default();
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, None);
        let mut host = Host::new(&mut b, &mut g);
        assert!(!sync.shot(&mut host, 8, &mut rm, &[1.0, 2.0, 3.0], 1200));
        assert!(g.on);
        assert_eq!(g.until, 2200);
        assert_eq!(sync.counts.fired, 1);
        assert_eq!(rm.aim_state.fired, 0);

        let mut rm = rs::Remote {
            name: "carol".to_string(),
            ped: 20,
            weapon: 0x1234,
            aim_ped: 20,
            ..rs::Remote::default()
        };
        rm.follow.standing = true;
        rm.aim_state.walking = true;
        rm.aim_state.on = true;
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, Some([0, 0, 0, 0]));
        let calls = b.count(rs::K_TASK_SHOOT_WITH_WEAPON);
        let mut host = Host::new(&mut b, &mut g);
        assert!(!sync.shot(&mut host, 9, &mut rm, &[1.0, 2.0, 3.0], 1300));
        assert_eq!(b.count(rs::K_TASK_SHOOT_WITH_WEAPON), calls);
    }

    #[test]
    fn host_throw_it_throwable_and_guards() {
        let mut b = Mock::new();
        b.add(20, 200);
        b.set(IS_PED_IN_ANY_VEHICLE, Some([0, 0, 0, 0]));
        b.set(rs::K_IS_WEAPON_THROWABLE, Some([1, 0, 0, 0]));
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, Some([0, 0, 0, 0]));
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        assert!(on_with(&mut b, &mut melee, &mut sync));
        b.logs.clear();
        let mut rm = rs::Remote {
            name: "alice".to_string(),
            ped: 20,
            weapon: 0x1234,
            ..rs::Remote::default()
        };
        rm.follow.standing = true;
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.throw_it(&mut host, 7, &mut rm, &[9.0, 8.0, 7.0], 500));
        }
        assert_eq!(rm.throw_ped, 20);
        assert_eq!(rm.throw_at, 500);
        assert_eq!(sync.throw_it, 1);
        assert_eq!(
            b.logs,
            vec!["throw: player 7 (alice): its copy throws (1 so far)".to_string()]
        );
        let (mode, at, dur, pat) = record_of(&b.blocks[0]);
        assert_eq!(mode, aim::MODE_FIRE);
        assert_eq!(at, [9.0, 8.0, 7.0]);
        assert_eq!(dur, aim::FIRE_MS);
        assert_eq!(pat, aim::SINGLE_SHOT);
        let task_calls = b.count(rs::K_TASK_SHOOT_WITH_WEAPON);
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.throw_it(&mut host, 7, &mut rm, &[9.0, 8.0, 7.0], 600));
        }
        assert_eq!(b.count(rs::K_TASK_SHOOT_WITH_WEAPON), task_calls);
        assert_eq!(b.calls.iter().filter(|(id, _)| *id == rs::K_IS_WEAPON_THROWABLE).count(), 1);

        let mut rm = rs::Remote {
            name: "bob".to_string(),
            ped: 20,
            weapon: 0x1234,
            dead: true,
            ..rs::Remote::default()
        };
        rm.follow.standing = true;
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(!sync.throw_it(&mut host, 8, &mut rm, &[1.0, 2.0, 3.0], 700));
        }
        rm.dead = false;
        rm.stance = 9;
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(!sync.throw_it(&mut host, 8, &mut rm, &[1.0, 2.0, 3.0], 700));
        }
        rm.stance = 0;
        b.set(IS_PED_IN_ANY_VEHICLE, Some([1, 0, 0, 0]));
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(!sync.throw_it(&mut host, 8, &mut rm, &[1.0, 2.0, 3.0], 700));
        }
        b.set(IS_PED_IN_ANY_VEHICLE, Some([0, 0, 0, 0]));
        b.set(rs::K_IS_WEAPON_THROWABLE, Some([0, 0, 0, 0]));
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(!sync.throw_it(&mut host, 8, &mut rm, &[1.0, 2.0, 3.0], 700));
        }
        b.set(rs::K_IS_WEAPON_THROWABLE, Some([1, 0, 0, 0]));
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, None);
        let mut host = Host::new(&mut b, &mut melee);
        assert!(!sync.throw_it(&mut host, 8, &mut rm, &[1.0, 2.0, 3.0], 700));
    }

    #[test]
    fn host_muzzle_bone_ahead_missing_and_fault_paths() {
        let mut b = Mock::new();
        b.add(20, 200);
        b.add(50, 500);
        b.set(rs::K_WEAPON_ENTITY, Some([500, 501, 0, 0]));
        b.set(rs::K_BONE_INDEX_BY_NAME, Some([3, 0, 0, 0]));
        b.set(rs::K_BONE_POSITION, Some(pack_vec([1.25, 2.25, 3.25])));
        b.set(GET_ENTITY_COORDS, Some(pack_vec([5.0, 6.0, 7.0])));
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        assert!(on_with(&mut b, &mut melee, &mut sync));
        b.logs.clear();
        let mut from = [0.0f32; 3];
        let mut obj = 0u64;
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.muzzle(
                &mut host,
                20,
                &[1.0, 2.0, 3.0],
                &[10.0, 0.0, 0.0],
                &mut from,
                &mut obj
            ));
        }
        assert_eq!(from, [1.25, 2.25, 3.25]);
        assert_eq!(obj, 50);
        assert_eq!(sync.counts.muzzle_bone, 1);
        assert_eq!(
            b.logs,
            vec!["aim: a copy's bullet leaves its weapon at the muzzle bone (gun_muzzle)".to_string()]
        );
        let calls = b.count(rs::K_BONE_POSITION);
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.muzzle(
                &mut host,
                20,
                &[1.0, 2.0, 3.0],
                &[10.0, 0.0, 0.0],
                &mut from,
                &mut obj
            ));
        }
        assert_eq!(sync.counts.muzzle_bone, 2);
        assert_eq!(b.count(rs::K_BONE_POSITION), calls + 1);
        assert_eq!(b.logs.len(), 1);

        b.set(rs::K_BONE_INDEX_BY_NAME, Some([0xFFFF_FFFF, 0, 0, 0]));
        let mut from = [0.0f32; 3];
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.muzzle(
                &mut host,
                20,
                &[5.3, 6.0, 7.0],
                &[105.0, 6.0, 7.0],
                &mut from,
                &mut obj
            ));
        }
        assert_eq!(sync.counts.muzzle_ahead, 1);
        assert!((from[0] - 5.3).abs() < 1e-4);
        assert!((from[1] - 6.0).abs() < 1e-4);
        assert!((from[2] - 7.0).abs() < 1e-4);
        assert_eq!(
            b.logs.last().unwrap(),
            "aim: a copy's bullet leaves its weapon 0.3 m ahead of the weapon (no muzzle bone)"
        );
        let mut host = Host::new(&mut b, &mut melee);
        assert!(sync.muzzle(
            &mut host,
            20,
            &[5.3, 6.0, 7.0],
            &[105.0, 6.0, 7.0],
            &mut from,
            &mut obj
        ));
        assert_eq!(sync.counts.muzzle_ahead, 2);
        assert_eq!(b.logs.iter().filter(|l| l.contains("0.3 m ahead")).count(), 1);

        b.set(rs::K_WEAPON_ENTITY, Some([0, 0, 0, 0]));
        let mut host = Host::new(&mut b, &mut melee);
        assert!(!sync.muzzle(
            &mut host,
            20,
            &[5.3, 6.0, 7.0],
            &[105.0, 6.0, 7.0],
            &mut from,
            &mut obj
        ));
        assert_eq!(sync.counts.muzzle_none, 1);
        assert_eq!(
            b.logs.last().unwrap(),
            "aim: a copy's weapon object was not found: its bullet starts at the gun hand (1 so far)"
        );

        b.set(rs::K_WEAPON_ENTITY, Some([500, 501, 0, 0]));
        b.set(rs::K_BONE_INDEX_BY_NAME, Some([3, 0, 0, 0]));
        b.set(rs::K_BONE_POSITION, None);
        let mut host = Host::new(&mut b, &mut melee);
        assert!(!sync.muzzle(
            &mut host,
            20,
            &[1.0, 2.0, 3.0],
            &[10.0, 0.0, 0.0],
            &mut from,
            &mut obj
        ));
        assert_eq!(sync.counts.muzzle_none, 2);

        b.aim_sync = false;
        let mut off = rs::AimSync::new();
        let calls = b.calls.len();
        let mut host = Host::new(&mut b, &mut melee);
        assert!(!off.muzzle(
            &mut host,
            20,
            &[1.0, 2.0, 3.0],
            &[10.0, 0.0, 0.0],
            &mut from,
            &mut obj
        ));
        assert_eq!(b.calls.len(), calls);
    }

    #[test]
    fn host_frame_stands_walks_checks_misses_reloads_and_ends() {
        let mut b = Mock::new();
        b.add(20, 200);
        b.set(rs::K_TASK_SHOOT_WITH_WEAPON, Some([0, 0, 0, 0]));
        b.set(rs::K_GO_TO_WHILE_AIMING, Some([0, 0, 0, 0]));
        b.set(CLEAR_PED_TASKS, Some([0, 0, 0, 0]));
        b.set(GET_IS_TASK_ACTIVE, Some([1, 0, 0, 0]));
        b.set(IS_PED_RELOADING, Some([1, 0, 0, 0]));
        b.set(SET_PED_DESIRED_MOVE_BLEND_RATIO, Some([0, 0, 0, 0]));
        b.set(GET_ENTITY_SPEED, Some([u64::from(1.0f32.to_bits()), 0, 0, 0]));
        let mut melee = MeleeGuard::default();
        let mut sync = rs::AimSync::new();
        assert!(on_with(&mut b, &mut melee, &mut sync));
        b.logs.clear();
        let o = follow::Step::default();
        let mut rm = rs::Remote {
            name: "alice".to_string(),
            ped: 20,
            weapon: 0x1234,
            aiming: true,
            aim_at: [20.0, 0.0, 0.0],
            aim_at_when: 900,
            ..rs::Remote::default()
        };
        rm.follow.standing = true;
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.frame(
                &mut host,
                3,
                &mut rm,
                &o,
                [0.0; 3],
                [0.0; 3],
                1000,
                [0.0; 3],
                1.0
            ));
        }
        assert!(rm.aim_state.on);
        assert!(!rm.aim_state.walking);
        assert_eq!(sync.counts.stand, 1);
        assert_eq!(b.bb_calls[0], (3, "aim-stand".to_string(), Some([20.0, 0.0, 0.0]), 0.0));
        let (mode, at, dur, pat) = record_of(&b.blocks[0]);
        assert_eq!(mode, aim::MODE_AIM);
        assert_eq!(at, [20.0, 0.0, 0.0]);
        assert_eq!(dur, -1);
        assert_eq!(pat, 0);
        assert_eq!(
            b.logs.last().unwrap(),
            "aim: player 3 (alice) aims at 20.0 0.0 0.0, standing: weapon task given (1 so far)"
        );

        b.bb_calls.clear();
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.frame(
                &mut host,
                3,
                &mut rm,
                &o,
                [0.0; 3],
                [0.0; 3],
                1500,
                [0.0; 3],
                1.0
            ));
        }
        assert_eq!(sync.counts.checks, 1);
        assert_eq!(sync.counts.misses, 0);
        assert_eq!(rm.sync.gun_misses, 0);
        assert!(!rm.sync.gun_miss);
        assert!(b.bb_calls.is_empty());
        assert_eq!(
            b.logs.last().unwrap(),
            "aim: player 3 (alice): gun task on its copy 1 (1: it aims; standing order, 1 checks so far)"
        );

        b.set(GET_IS_TASK_ACTIVE, Some([0, 0, 0, 0]));
        b.bb_calls.clear();
        b.logs.clear();
        rm.aim_at_when = 3500;
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.frame(
                &mut host,
                3,
                &mut rm,
                &o,
                [0.0; 3],
                [0.0; 3],
                3600,
                [0.0; 3],
                1.0
            ));
        }
        assert_eq!(sync.counts.checks, 2);
        assert_eq!(sync.counts.misses, 1);
        assert_eq!(rm.sync.gun_misses, 1);
        assert!(rm.sync.gun_miss);
        assert_eq!(
            b.bb_calls,
            vec![
                (3, "aim-miss".to_string(), None, 0.0),
                (3, "aim-stand".to_string(), Some([20.0, 0.0, 0.0]), 0.0),
            ]
        );
        assert_eq!(
            b.logs,
            vec![
                "aim: player 3 (alice): gun task on its copy 0 (1: it aims; standing order, 2 checks so far)".to_string(),
                "aim: player 3 (alice) aims at 20.0 0.0 0.0, standing: weapon task given (2 so far)".to_string(),
            ]
        );

        let mut rm2 = rs::Remote {
            name: "bob".to_string(),
            ped: 20,
            weapon: 0x1234,
            ..rs::Remote::default()
        };
        rm2.follow.standing = true;
        rm2.aim_state.on = true;
        rm2.reload_ped = 20;
        rm2.reload_at = 100;
        b.logs.clear();
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(!sync.frame(
                &mut host,
                4,
                &mut rm2,
                &o,
                [0.0; 3],
                [0.0; 3],
                500,
                [0.0; 3],
                1.0
            ));
        }
        assert_eq!(rm2.reload_took, 1);
        assert_eq!(rm2.reload_at, 100);
        assert_eq!(
            b.logs,
            vec!["aim: player 4 (bob) reloads: its copy reloads 400 ms on (standing, aim orders held; 1 so far)".to_string()]
        );
        let walk_step = follow::Step {
            task: true,
            goal: [10.0, 0.0, 0.0],
            blend: 0.5,
            ..follow::Step::default()
        };
        let mut rm3 = rs::Remote {
            name: "carol".to_string(),
            ped: 20,
            weapon: 0x1234,
            aiming: true,
            aim_at: [20.0, 0.0, 0.0],
            aim_at_when: 900,
            ..rs::Remote::default()
        };
        rm3.follow.standing = false;
        b.logs.clear();
        b.bb_calls.clear();
        let walk_calls = b.count(rs::K_GO_TO_WHILE_AIMING);
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.frame(
                &mut host,
                5,
                &mut rm3,
                &walk_step,
                [0.0; 3],
                [1.0, 0.0, 0.0],
                1000,
                [2.0, 0.0, 0.0],
                0.5
            ));
        }
        assert_eq!(b.count(rs::K_GO_TO_WHILE_AIMING), walk_calls + 1);
        assert_eq!(
            b.bb_calls[0],
            (5, "aim-walk".to_string(), Some([5.0, 0.0, 0.0]), 1.0)
        );
        assert_eq!(rm3.aim_walk_class, 1);
        assert_eq!(rm3.aim_walk_goal, [5.0, 0.0]);
        assert!(b.logs.iter().any(|l| l.contains("walking to 5.0 0.0: walk-while-aiming task given")));
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(sync.frame(
                &mut host,
                5,
                &mut rm3,
                &walk_step,
                [0.0; 3],
                [1.0, 0.0, 0.0],
                1016,
                [2.0, 0.0, 0.0],
                0.5
            ));
        }
        assert_eq!(b.count(rs::K_GO_TO_WHILE_AIMING), walk_calls + 1);
        assert!(b
            .calls
            .iter()
            .any(|(id, args)| *id == SET_PED_DESIRED_MOVE_BLEND_RATIO
                && args == &vec![200, 201, u64::from(0.5f32.to_bits())]));

        b.bb_calls.clear();
        b.logs.clear();
        rm.aim_at_when = 900;
        {
            let mut host = Host::new(&mut b, &mut melee);
            assert!(!sync.frame(
                &mut host,
                3,
                &mut rm,
                &o,
                [0.0; 3],
                [0.0; 3],
                3000,
                [0.0; 3],
                1.0
            ));
        }
        assert!(!rm.aim_state.on);
        assert_eq!(rm.follow.last_issued, 0);
        assert_eq!(rm.follow.last_task, 0);
        assert!(!rm.follow.standing);
        assert_eq!(b.bb_calls, vec![(3, "aim-end".to_string(), None, 0.0)]);
        assert_eq!(
            b.last(),
            &(CLEAR_PED_TASKS, vec![200, 201, 0, 0])
        );
        assert_eq!(
            b.logs,
            vec!["aim: player 3 (alice) no longer aims: its copy's tasks cleared (1 so far)".to_string()]
        );
    }
}
