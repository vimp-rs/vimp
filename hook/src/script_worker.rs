use std::cell::UnsafeCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;
use std::sync::OnceLock;

use vimp_client::scripts::env::{Attach, Entity as EnvEntity, LoadedModel};
use vimp_client::spawn_flow::SpawnRemote;
use vimp_client::{
    client_settings, jitter, mapper, pendingguard, player_model, props, propsync, remote_cleanup,
    remote_timing, script_env_jobs, script_env_lists, script_env_props, script_jobs, script_world,
    spawn_flow, spawn_order, spawn_try, spawn_worker, wire,
};

use crate::api::{Entity, Vector3};
use crate::natives::guard_call;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const GET_ENTITY_HEALTH: u64 = 0x158C_3F08_7DC9_7878;
const GET_ENTITY_MAX_HEALTH: u64 = 0x92E8_F3C3_EA28_A89F;
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const IS_ENTITY_VISIBLE: u64 = 0x805B_FB35_0036_9134;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const HAS_MODEL_LOADED: u64 = 0x622A_2E49_ED7C_4747;
const REQUEST_MODEL: u64 = 0x9DB9_03CF_05D7_01C5;
const IS_MODEL_VALID: u64 = 0xF848_F103_C6D3_7271;
const IS_MODEL_A_PED: u64 = 0x292E_8225_3C0F_6216;
const IS_MODEL_A_VEHICLE: u64 = 0xD218_24F5_CAB0_9D98;
const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xF7D1_A791_23E6_3D77;
const SET_ENTITY_ROTATION: u64 = 0x0121_BBE1_6337_CEB2;
const SET_ENTITY_COORDS_NO_OFFSET: u64 = 0x53E2_5C7A_DC65_CCAE;
const SET_ENTITY_HEALTH: u64 = 0x7420_54EA_53D8_9812;
const SET_ENTITY_HEADING: u64 = 0xBA3B_9AE4_30D4_63F9;
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
const SET_ENTITY_CAN_BE_DAMAGED: u64 = 0x46F1_79E0_F2F9_2ADD;
const SET_ENTITY_VISIBLE: u64 = 0x37B2_7ED0_E86B_4B03;
const SET_ENTITY_ALPHA: u64 = 0xE261_8458_F208_96D4;
const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: u64 = 0x9268_240B_6075_56B2;
const SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
const SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT: u64 = 0x16F5_45DA_2066_C11A;
const SET_ENTITY_LOD_DIST: u64 = 0x5837_8840_A04B_F80F;
const SET_ENTITY_LOAD_COLLISION_FLAG: u64 = 0x12B7_F8D1_6461_1CE5;
const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
const SET_ENTITY_COLLISION: u64 = 0xF6BA_C473_0990_7DF6;
const DELETE_OBJECT: u64 = 0x78DD_3D9C_6CE6_EBD9;
const DELETE_PED: u64 = 0x066C_9A3A_33F1_0EBF;
const DELETE_ENTITY: u64 = 0x42E6_5B68_B32C_7387;
const DELETE_VEHICLE: u64 = 0x73B5_8F07_1DF5_6F62;
const SET_PED_INTO_VEHICLE: u64 = 0x61E3_F9C2_08A4_F29D;
const GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS: u64 = 0xEA19_D1F9_563A_A0E3;
const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
const GET_VEHICLE_DOOR_LOCK_STATUS: u64 = 0xB0DB_962C_3798_02EB;
const SET_VEHICLE_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595;
const SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS: u64 = 0x56B7_0723_DC7E_6882;
const SET_VEHICLE_ENGINE_ON: u64 = 0x3465_D187_49B3_05EB;
const IS_ENTITY_ATTACHED: u64 = 0x40A6_3F48_1195_29C5;
const GET_ENTITY_ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
const GET_ENTITY_COLLISION_DISABLED: u64 = 0xF0BA_5625_55D0_522C;
const ATTACH_ENTITY_TO_ENTITY: u64 = 0x54F8_6920_9464_42C7;
const DETACH_ENTITY: u64 = 0x4071_352C_9B32_1629;
const IS_ENTITY_ATTACHED_TO_ENTITY: u64 = 0x6B68_FAC1_EAB5_C3AD;
const CHANGE_PLAYER_PED: u64 = 0x0AB7_68C9_0340_657C;
const REMOVE_RVA: u32 = pendingguard::K_REMOVE_RVA;
const OBJECT_FROM_REF_RVA: u32 = 0xC5_1680;
const MODEL_INFO_RVA: u32 = 0x4E9_29D0;

const PED_PARTS: [(u32, [u8; 16], &str); 6] = [
    (
        0x4DA_10F0,
        [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1],
        "tasks",
    ),
    (
        0x4E5_9150,
        [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1],
        "clear tasks",
    ),
    (
        0x4E3_71C0,
        [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x34, 0x81, 0xE1],
        "give task",
    ),
    (
        0x4EF_6280,
        [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1],
        "give task 2",
    ),
    (
        0x4F0_3110,
        [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x23, 0x81, 0xE1],
        "damage",
    ),
    (
        0x50A_16E0,
        [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x34, 0x81, 0xE1],
        "clothes",
    ),
];
const PED_ORDER_PARTS: usize = 4;

pub const WORKER_MODULE_SPAWN: usize = 0x5649_4D50_0000_0001;
pub const WORKER_MODULE_MAP: usize = 0x5649_4D50_0000_0002;

pub trait WorkerBackend {
    fn now_ms(&mut self) -> u64;
    fn wait_ms(&mut self, ms: u32);
    fn game_base(&mut self) -> u64;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn invoke_rva_u32(&mut self, rva: u32, arg: u32) -> u64;
    fn resolve_raw(&mut self, entity: Entity) -> u64;
    fn model_info_of(&mut self, index: u32) -> u64;
    fn guarded_remove(&mut self, manager: u64, object: u64) -> bool;
    fn spawn_object(&mut self, model: u64, pos: [f32; 3]) -> Option<Entity>;
    fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity>;
    fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity>;
    fn log(&mut self, line: &str);
    fn notice(&mut self, strong: &str, rest: &str, colour: u32);
}

pub struct ProdBackend;

fn readable(p: u64, n: usize) -> bool {
    if p < 0x10000 {
        return false;
    }
    let Some(end) = p.checked_add(n as u64) else {
        return false;
    };
    use windows_sys::Win32::System::Memory::{
        VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS,
    };
    let mut q = p & !0xFFF;
    while q < end {
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let got = unsafe {
            VirtualQuery(
                q as *const std::ffi::c_void,
                &mut info,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if got == 0
            || info.State != MEM_COMMIT
            || info.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0
            || info.Protect & 0xEE == 0
        {
            return false;
        }
        q = q.saturating_add(0x1000);
    }
    true
}

impl WorkerBackend for ProdBackend {
    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn wait_ms(&mut self, ms: u32) {
        crate::session::script_wait(ms);
    }

    fn game_base(&mut self) -> u64 {
        crate::session::app().game_base.load(Ordering::Acquire) as u64
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        if out.is_empty() {
            return true;
        }
        if !readable(addr, out.len()) {
            return false;
        }
        let dst = out.as_mut_ptr();
        let len = out.len();
        guard_call(move || unsafe {
            std::ptr::copy_nonoverlapping(addr as *const u8, dst, len);
        })
        .is_ok()
    }

    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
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

    fn invoke_rva_u32(&mut self, rva: u32, arg: u32) -> u64 {
        let base = self.game_base();
        if base == 0 {
            return 0;
        }
        let ptr = base.wrapping_add(u64::from(rva)) as usize;
        let mut out = 0u64;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u32) -> u64 = std::mem::transmute(ptr);
            *slot = f(arg);
        });
        if ok.is_ok() {
            out
        } else {
            0
        }
    }

    fn resolve_raw(&mut self, entity: Entity) -> u64 {
        let base = self.game_base();
        if base == 0 {
            return 0;
        }
        let ptr = base.wrapping_add(u64::from(OBJECT_FROM_REF_RVA)) as usize;
        let handle = entity;
        let mut out = 0u64;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*const Entity) -> u64 = std::mem::transmute(ptr);
            *slot = f(&handle);
        });
        if ok.is_ok() {
            out
        } else {
            0
        }
    }

    fn model_info_of(&mut self, index: u32) -> u64 {
        let base = self.game_base();
        if base == 0 {
            return 0;
        }
        let ptr = base.wrapping_add(u64::from(MODEL_INFO_RVA)) as usize;
        let mut out = 0u64;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u32) -> u64 = std::mem::transmute(ptr);
            *slot = f(index);
        });
        if ok.is_ok() {
            out
        } else {
            0
        }
    }

    fn guarded_remove(&mut self, manager: u64, object: u64) -> bool {
        let base = self.game_base();
        if base == 0 {
            return false;
        }
        let ptr = base.wrapping_add(u64::from(REMOVE_RVA)) as usize;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, u64) = std::mem::transmute(ptr);
            f(manager, object);
        });
        ok.is_ok()
    }

    fn spawn_object(&mut self, model: u64, pos: [f32; 3]) -> Option<Entity> {
        let mut out = Entity::default();
        let ok = unsafe {
            crate::spawn::spawn_object(
                model,
                Vector3 { x: pos[0], y: pos[1], z: pos[2], _w: 0.0 },
                &mut out,
            )
        };
        (ok && out.valid()).then_some(out)
    }

    fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity> {
        let mut out = Entity::default();
        let ok = unsafe {
            crate::spawn::spawn_ped(
                model,
                Vector3 { x: pos[0], y: pos[1], z: pos[2], _w: 0.0 },
                heading,
                &mut out,
            )
        };
        (ok && out.valid()).then_some(out)
    }

    fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity> {
        let mut out = Entity::default();
        let ok = unsafe {
            crate::spawn::spawn_vehicle(
                model,
                Vector3 { x: pos[0], y: pos[1], z: pos[2], _w: 0.0 },
                heading,
                &mut out,
            )
        };
        (ok && out.valid()).then_some(out)
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }

    fn notice(&mut self, strong: &str, rest: &str, colour: u32) {
        crate::session::worker_notice(strong, rest, colour);
    }
}

#[derive(Default)]
pub struct Intern {
    by_key: BTreeMap<u64, Entity>,
    key_of: BTreeMap<(u64, u64), u64>,
    next: u64,
}

impl Intern {
    pub fn key(&mut self, entity: Entity) -> u64 {
        if !entity.valid() {
            return 0;
        }
        let pair = (entity.a, entity.b);
        if let Some(&key) = self.key_of.get(&pair) {
            return key;
        }
        self.next = self.next.wrapping_add(1);
        if self.next == 0 {
            self.next = 1;
        }
        let key = self.next;
        self.by_key.insert(key, entity);
        self.key_of.insert(pair, key);
        key
    }

    pub fn entity(&self, key: u64) -> Entity {
        self.by_key.get(&key).copied().unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RemoteAim {
    pub aiming: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub aim_prev: [f32; 3],
    pub aim_prev_when: u64,
    pub shot_at: [f32; 3],
    pub shot_at_when: u64,
}

pub struct WorkerHostState {
    pub worker: spawn_worker::WorkerState,
    pub propsync: propsync::PropSync,
    pub maps: mapper::Runtime,
    pub map_worker: props::MapWorker,
    pub pending: pendingguard::PendingGuard,
    pub intern: Intern,
    pub ped_guard: i32,
    pub ped_guard_on: bool,
    pub pending_mode: i32,
    pub remotes: BTreeMap<u16, spawn_try::TryRemote>,
    pub try_cfg: spawn_try::TryConfig,
    pub try_flow: spawn_try::TryFlow,
    pub car_copies_max: i32,
    pub lateness: BTreeMap<u16, jitter::Lateness>,
    pub appearances: BTreeMap<u16, (u16, Vec<u8>)>,
    pub remote_veh_net: BTreeMap<u16, u16>,
    pub remote_dead: BTreeMap<u16, bool>,
    pub remote_weapon: BTreeMap<u16, u64>,
    pub remote_aim: BTreeMap<u16, RemoteAim>,
    pub seen_ms: BTreeMap<u16, u64>,
    pub stale_since: BTreeMap<u16, u64>,
    pub player_occurrences: u64,
    pub world: script_world::World,
    pub remote_names: BTreeMap<u16, String>,
    pub my_vehicles: BTreeSet<u64>,
}

impl Default for WorkerHostState {
    fn default() -> Self {
        let settings = client_settings::Settings::default();
        WorkerHostState {
            worker: spawn_worker::WorkerState::default(),
            propsync: propsync::PropSync::new(),
            maps: mapper::Runtime::new(),
            map_worker: props::MapWorker::default(),
            pending: pendingguard::PendingGuard::new(),
            intern: Intern::default(),
            ped_guard: -1,
            ped_guard_on: true,
            pending_mode: 1,
            remotes: BTreeMap::new(),
            try_cfg: try_config_from_settings(&settings),
            try_flow: spawn_try::TryFlow::default(),
            car_copies_max: settings.car_copies_max,
            lateness: BTreeMap::new(),
            appearances: BTreeMap::new(),
            remote_veh_net: BTreeMap::new(),
            remote_dead: BTreeMap::new(),
            remote_weapon: BTreeMap::new(),
            remote_aim: BTreeMap::new(),
            seen_ms: BTreeMap::new(),
            stale_since: BTreeMap::new(),
            player_occurrences: 0,
            world: script_world::World::default(),
            remote_names: BTreeMap::new(),
            my_vehicles: BTreeSet::new(),
        }
    }
}

pub fn try_config_from_settings(s: &client_settings::Settings) -> spawn_try::TryConfig {
    let mut params = jitter::Params::default();
    params.min_ms = s.delay_ms;
    params.max_ms = s.delay_ms.max(s.delay_max_ms);
    params.stall_ms = s.delay_stall_ms;
    params.interval_ms = 33;
    spawn_try::TryConfig {
        model: s.model,
        timing: remote_timing::TimingConfig {
            mirror_delay_ms: s.mirror_delay_ms,
            adaptive_delay: s.adaptive_delay,
            delay_ms: s.delay_ms,
            ahead_cap: s.ahead_cap,
            motion_timeline: s.motion_timeline,
            car_predict_ms: s.car_predict_ms,
            ped_run_on_ms: s.ped_run_on_ms,
            straight_turn_deg: s.straight_turn_deg,
            run_horizon: s.run_horizon,
        },
        params,
    }
}

pub struct WorkerCell(UnsafeCell<WorkerHostState>);
unsafe impl Sync for WorkerCell {}

impl WorkerCell {
    pub fn new() -> Self {
        WorkerCell(UnsafeCell::new(WorkerHostState::default()))
    }

    pub fn get(&self) -> *mut WorkerHostState {
        self.0.get()
    }
}

static WORKER: OnceLock<WorkerCell> = OnceLock::new();

pub fn worker() -> &'static WorkerCell {
    WORKER.get_or_init(WorkerCell::new)
}
pub fn parse_pending_mode(value: &str) -> i32 {
    if value == "0" {
        0
    } else if value == "watch" {
        2
    } else {
        1
    }
}

pub fn parse_ped_guard(value: &str) -> bool {
    value != "0"
}

pub fn configure(pending_mode: i32, ped_guard_on: bool) {
    let state = unsafe { &mut *worker().get() };
    state.pending_mode = pending_mode;
    state.ped_guard_on = ped_guard_on;
}

fn pack_pos(pos: [f32; 3], w: f32) -> [u64; 2] {
    [
        u64::from(pos[0].to_bits()) | (u64::from(pos[1].to_bits()) << 32),
        u64::from(pos[2].to_bits()) | (u64::from(w.to_bits()) << 32),
    ]
}

fn unpack_vec(ret: &[u64; 4]) -> [f32; 3] {
    [
        f32::from_bits(ret[0] as u32),
        f32::from_bits((ret[0] >> 32) as u32),
        f32::from_bits(ret[1] as u32),
    ]
}

fn heading_of(ret: &[u64; 4]) -> f32 {
    f32::from_bits(ret[0] as u32)
}

fn near3(at: [f32; 3], pos: [f32; 3]) -> bool {
    let dx = pos[0] - at[0];
    let dy = pos[1] - at[1];
    let dz = pos[2] - at[2];
    dx * dx + dy * dy + dz * dz < 3.0 * 3.0
}

fn entity_from_ret(ret: &[u64; 4]) -> Entity {
    Entity { a: ret[0], b: ret[1] }
}

pub struct WorkerHost<'a, B: WorkerBackend> {
    state: *mut WorkerHostState,
    pub backend: &'a mut B,
}

impl<'a, B: WorkerBackend> WorkerHost<'a, B> {
    pub fn new(state: *mut WorkerHostState, backend: &'a mut B) -> Self {
        WorkerHost { state, backend }
    }

    fn raw(&self, key: u64) -> Entity {
        unsafe { (*self.state).intern.entity(key) }
    }

    fn intern(&mut self, entity: Entity) -> u64 {
        unsafe { (*self.state).intern.key(entity) }
    }

    fn entity_args(&self, key: u64, tail: &[u64]) -> Option<Vec<u64>> {
        let e = self.raw(key);
        if !e.valid() {
            return None;
        }
        let mut args = Vec::with_capacity(2 + tail.len());
        args.push(e.a);
        args.push(e.b);
        args.extend_from_slice(tail);
        Some(args)
    }

    fn call_entity(&mut self, id: u64, key: u64, tail: &[u64]) -> Option<[u64; 4]> {
        let args = self.entity_args(key, tail)?;
        self.backend.call_native(id, &args)
    }

    fn native_exists_key(&mut self, key: u64) -> bool {
        self.call_entity(DOES_ENTITY_EXIST, key, &[])
            .is_some_and(|r| r[0] != 0)
    }

    fn native_coords(&mut self, key: u64) -> [f32; 3] {
        match self.call_entity(GET_ENTITY_COORDS, key, &[0]) {
            Some(ret) => unpack_vec(&ret),
            None => [0.0; 3],
        }
    }

    fn native_heading(&mut self, key: u64) -> f32 {
        match self.call_entity(GET_ENTITY_HEADING, key, &[]) {
            Some(ret) => heading_of(&ret),
            None => 0.0,
        }
    }

    fn native_model_of(&mut self, key: u64) -> u64 {
        match self.call_entity(GET_ENTITY_MODEL, key, &[]) {
            Some(ret) => ret[0],
            None => 0,
        }
    }

    fn native_set_mission(&mut self, key: u64) {
        let _ = self.call_entity(SET_ENTITY_AS_MISSION_ENTITY, key, &[1, 1]);
    }

    fn native_set_visible(&mut self, key: u64, visible: bool) {
        let _ = self.call_entity(SET_ENTITY_VISIBLE, key, &[u64::from(visible)]);
    }

    fn native_set_collision(&mut self, key: u64, on: bool, keep: bool, p4: bool) {
        let _ = self.call_entity(
            SET_ENTITY_COLLISION,
            key,
            &[u64::from(on), u64::from(keep), u64::from(p4)],
        );
    }

    fn native_freeze(&mut self, key: u64, frozen: bool) {
        let _ = self.call_entity(FREEZE_ENTITY_POSITION, key, &[u64::from(frozen)]);
    }

    fn native_invincible(&mut self, key: u64, on: bool) {
        let _ = self.call_entity(SET_ENTITY_INVINCIBLE, key, &[u64::from(on)]);
    }

    fn native_set_blocking(&mut self, key: u64, block: bool) {
        let _ = self.call_entity(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, key, &[u64::from(block)]);
    }

    fn native_set_ragdoll(&mut self, key: u64, can: bool) {
        let _ = self.call_entity(SET_PED_CAN_RAGDOLL, key, &[u64::from(can)]);
    }

    fn native_set_ragdoll_impact(&mut self, key: u64, can: bool) {
        let _ = self.call_entity(
            SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT,
            key,
            &[u64::from(can)],
        );
    }

    fn native_set_alpha(&mut self, key: u64, alpha: i32, fade: bool) {
        let _ = self.call_entity(
            SET_ENTITY_ALPHA,
            key,
            &[alpha as u32 as u64, u64::from(fade)],
        );
    }

    fn native_is_visible(&mut self, key: u64) -> bool {
        self.call_entity(IS_ENTITY_VISIBLE, key, &[])
            .is_some_and(|r| r[0] != 0)
    }

    fn delete_remote_copy(&mut self, rm: &mut spawn_try::TryRemote) {
        let mut gone = remote_cleanup::CleanupRemote::default();
        gone.player_spawn = rm.spawn.player_spawn;
        gone.kind = rm.spawn.kind;
        gone.ped = rm.spawn.ped as u32 as i32;
        gone.spawned = rm.spawn.spawned;
        remote_cleanup::delete_ped(self, &mut gone);
        rm.spawn.spawned = gone.spawned;
        rm.spawn.ped = gone.ped as u32 as u64;
    }

    fn native_delete_entity(&mut self, key: u64) {
        let _ = self.call_entity(DELETE_ENTITY, key, &[]);
    }

    fn native_delete_ped(&mut self, key: u64) {
        let _ = self.call_entity(DELETE_PED, key, &[]);
    }

    fn native_delete_object(&mut self, key: u64) {
        let _ = self.call_entity(DELETE_OBJECT, key, &[]);
    }

    fn native_delete_vehicle(&mut self, key: u64) {
        let _ = self.call_entity(DELETE_VEHICLE, key, &[]);
    }

    fn native_set_rotation(&mut self, key: u64, rot: [f32; 3], order: i32, dynamic: bool) {
        let p = pack_pos(rot, 0.0);
        let _ = self.call_entity(
            SET_ENTITY_ROTATION,
            key,
            &[p[0], p[1], order as u32 as u64, u64::from(dynamic)],
        );
    }

    fn native_set_coords_no_offset(
        &mut self,
        key: u64,
        pos: [f32; 3],
        a: bool,
        b: bool,
        c: bool,
        heading: f32,
    ) {
        let p = pack_pos(pos, 0.0);
        let _ = self.call_entity(
            SET_ENTITY_COORDS_NO_OFFSET,
            key,
            &[
                p[0],
                p[1],
                u64::from(a),
                u64::from(b),
                u64::from(c),
                u64::from(heading.to_bits()),
            ],
        );
    }

    fn delete_body_key(&mut self, key: u64) {
        if key == 0 || !self.native_exists_key(key) {
            return;
        }
        self.native_set_mission(key);
        self.native_delete_ped(key);
        if self.native_exists_key(key) {
            self.native_delete_entity(key);
        }
    }

    fn delete_prop_key(&mut self, key: u64) {
        if key == 0 || !self.native_exists_key(key) {
            return;
        }
        self.native_set_mission(key);
        self.native_delete_object(key);
        if self.native_exists_key(key) {
            self.native_delete_entity(key);
        }
    }

    fn ped_part(&mut self, index: usize, id: u32) -> u64 {
        self.backend.invoke_rva_u32(PED_PARTS[index].0, id)
    }

    fn ped_id(&mut self, key: u64) -> u32 {
        let raw = self.raw(key);
        if !raw.valid() {
            return 0;
        }
        let e = self.backend.resolve_raw(raw);
        if e == 0 {
            return 0;
        }
        let mut bytes = [0u8; 4];
        if !self.backend.read_bytes(e.wrapping_add(0x9C), &mut bytes) {
            return 0;
        }
        u32::from_le_bytes(bytes)
    }

    fn ped_guard_init_once(&mut self, me: u64) {
        let state = unsafe { &mut *self.state };
        if state.ped_guard >= 0 {
            return;
        }
        if !state.ped_guard_on {
            state.ped_guard = 0;
            self.backend.log("ped guard: off (ped_guard=0)");
            return;
        }
        let base = self.backend.game_base();
        if base == 0 {
            state.ped_guard = 0;
            self.backend.log("ped guard: off (no game image)");
            return;
        }
        for (rva, head, what) in PED_PARTS {
            let mut bytes = [0u8; 16];
            let ok = self
                .backend
                .read_bytes(base.wrapping_add(u64::from(rva)), &mut bytes)
                && bytes == head;
            if !ok {
                state.ped_guard = 0;
                let text = self.head_text(base, rva);
                self.backend.log(&format!(
                    "ped guard: off: the {} lookup at +0x{:X} is not what the dump has ({})",
                    what, rva, text
                ));
                return;
            }
        }
        let id = self.ped_id(me);
        if (id & 0x3E_0000) != 0x6_0000 {
            state.ped_guard = 0;
            self.backend.log(&format!(
                "ped guard: off: our own ped's id 0x{:08X} is no ped id (+0x9C is not the id in this build?)",
                id
            ));
            return;
        }
        let mut parts = String::new();
        for i in 0..PED_PARTS.len() {
            let c = self.ped_part(i, id);
            parts.push(' ');
            parts.push_str(PED_PARTS[i].2);
            parts.push(' ');
            parts.push_str(if c != 0 { "yes" } else { "NO" });
            if i < PED_ORDER_PARTS && c == 0 {
                state.ped_guard = 0;
                self.backend.log(&format!(
                    "ped guard: off: our own ped has no {} part (id 0x{:08X})",
                    PED_PARTS[i].2, id
                ));
                return;
            }
        }
        state.ped_guard = 1;
        self.backend.log(&format!(
            "ped guard: on (6 lookups match the dump; our ped id 0x{:08X}:{})",
            id, parts
        ));
    }

    fn head_text(&mut self, base: u64, rva: u32) -> String {
        let mut out = String::new();
        for i in 0..16u64 {
            let mut b = 0u8;
            if !self
                .backend
                .read_bytes(base.wrapping_add(u64::from(rva)).wrapping_add(i), std::slice::from_mut(&mut b))
            {
                out.push_str("??");
                return out;
            }
            out.push_str(&format!("{:02X} ", b));
        }
        out
    }

    fn ped_orders_check(&mut self, key: u64) -> Result<(), &'static str> {
        let state = unsafe { &*self.state };
        if state.ped_guard != 1 {
            return Ok(());
        }
        let id = self.ped_id(key);
        if id == 0 {
            return Err("it does not resolve");
        }
        if (id & 0x3E_0000) != 0x6_0000 {
            return Err("its id is no ped id");
        }
        for (i, (_, _, what)) in PED_PARTS.iter().enumerate().take(PED_ORDER_PARTS) {
            if self.ped_part(i, id) == 0 {
                return Err(what);
            }
        }
        Ok(())
    }

    fn player_ped_key(&mut self) -> u64 {
        match self.backend.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.intern(entity_from_ret(&ret)),
            None => 0,
        }
    }
}

impl<B: WorkerBackend> vimp_client::remote_timing::Host for WorkerHost<'_, B> {
    fn shared_now(&mut self, now: u64) -> u32 {
        let app = crate::session::app();
        if app.clock_have.load(Ordering::Relaxed) {
            let offset = app.clock_offset.load(Ordering::Relaxed);
            now.wrapping_add(offset as u64) as u32
        } else {
            now as u32
        }
    }

    fn entity_speed(&mut self, _net: u16) -> f32 {
        0.0
    }
}

impl<B: WorkerBackend> spawn_flow::Host for WorkerHost<'_, B> {
    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn wait_frame(&mut self) {
        self.backend.wait_ms(0);
    }

    fn remote(&mut self, id: u16) -> Option<SpawnRemote> {
        unsafe { (*self.state).remotes.get(&id).map(|rm| rm.spawn.clone()) }
    }

    fn has_model(&mut self, model: u64) -> Option<bool> {
        self.backend
            .call_native(HAS_MODEL_LOADED, &[model])
            .map(|ret| ret[0] != 0)
    }

    fn request_model(&mut self, model: u64) -> bool {
        self.backend.call_native(REQUEST_MODEL, &[model, 0]).is_some()
    }

    fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
        match self.backend.spawn_vehicle(model, pos, heading) {
            Some(e) => (true, self.intern(e)),
            None => (false, 0),
        }
    }

    fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
        match self.backend.spawn_ped(model, pos, heading) {
            Some(e) => (true, self.intern(e)),
            None => (false, 0),
        }
    }

    fn spot_taken(&mut self, id: u16, at: [f32; 3]) -> Option<String> {
        let me = self.player_ped_key();
        if me != 0 && near3(at, self.native_coords(me)) {
            return Some("we stand there".to_string());
        }
        let state = self.state;
        let vehicles: Vec<u64> = unsafe {
            (*state)
                .world
                .my_vehicles
                .values()
                .map(|mv| mv.entity)
                .collect()
        };
        for v in vehicles {
            if self.native_exists_key(v) && near3(at, self.native_coords(v)) {
                return Some("our own car is there".to_string());
            }
        }
        let entries: Vec<(u16, u8, bool, u64)> = unsafe {
            (*state)
                .remotes
                .iter()
                .map(|(&net, rm)| (net, rm.spawn.kind, rm.spawn.spawned, rm.spawn.ped))
                .collect()
        };
        for (net, kind, spawned, ped) in entries {
            if net == id || !spawned || !self.native_exists_key(ped) {
                continue;
            }
            if kind == wire::ENTITY_PLAYER {
                let veh_net = unsafe { (*state).remote_veh_net.get(&net).copied() }.unwrap_or(0);
                if veh_net == id {
                    continue;
                }
            }
            if near3(at, self.native_coords(ped)) {
                return Some(
                    if kind == wire::ENTITY_VEHICLE {
                        "another car is there"
                    } else {
                        "a player stands there"
                    }
                    .to_string(),
                );
            }
        }
        None
    }

    fn clear_for_copy(&mut self, _id: u16, _at: [f32; 3]) {}

    fn newcars_room(&mut self, what: &str) -> bool {
        let p: *mut WorkerHostState = self.state;
        let pending = unsafe { &mut (*p).pending };
        pending.room(self, what)
    }

    fn newcars_made(&mut self, v: u64) {
        let p: *mut WorkerHostState = self.state;
        let pending = unsafe { &mut (*p).pending };
        pending.made(self, v);
    }

    fn open_doors(&mut self, v: u64, what: &str) {
        let before = self
            .call_entity(GET_VEHICLE_DOOR_LOCK_STATUS, v, &[])
            .map(|r| r[0] as u32 as i32);
        let before_read = before.is_some();
        let before = before.unwrap_or(-1);
        let unlock1 = self.call_entity(SET_VEHICLE_DOORS_LOCKED, v, &[1]).is_some();
        let unlock2 = self
            .call_entity(SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS, v, &[0])
            .is_some();
        if !(unlock1 && unlock2) {
            self.backend.log(&format!("{}: opening its doors failed (guarded)", what));
            return;
        }
        let after = self
            .call_entity(GET_VEHICLE_DOOR_LOCK_STATUS, v, &[])
            .map(|r| r[0] as u32 as i32)
            .unwrap_or(-1);
        self.backend.log(&format!(
            "{}: doors lock status {}{} -> {} (1: unlocked)",
            what,
            before,
            if before_read { "" } else { " (not read)" },
            after
        ));
    }

    fn does_entity_exist(&mut self, e: u64) -> bool {
        self.native_exists_key(e)
    }

    fn set_mission_entity(&mut self, v: u64) {
        self.native_set_mission(v);
    }

    fn set_invincible(&mut self, v: u64) {
        self.native_invincible(v, true);
    }

    fn set_engine_on(&mut self, v: u64) {
        let _ = self.call_entity(SET_VEHICLE_ENGINE_ON, v, &[1, 1, 0]);
    }

    fn delete_copy(&mut self, gone: &mut remote_cleanup::CleanupRemote) {
        remote_cleanup::delete_ped(self, gone);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

impl<B: WorkerBackend> remote_cleanup::Host for WorkerHost<'_, B> {
    fn remove_blip(&mut self, _blip: i32) -> bool {
        false
    }

    fn release_phone(&mut self, _ped: i32) {}

    fn set_mission_entity(&mut self, ped: i32) {
        self.native_set_mission(ped as u32 as u64);
    }

    fn before_delete_vehicle(&mut self, _ped: i32) {}

    fn delete_vehicle(&mut self, ped: i32) {
        self.native_delete_vehicle(ped as u32 as u64);
    }

    fn delete_ped_native(&mut self, ped: i32) {
        self.native_delete_ped(ped as u32 as u64);
    }

    fn entity_exists(&mut self, ped: i32) -> bool {
        self.native_exists_key(ped as u32 as u64)
    }

    fn delete_entity(&mut self, ped: i32) {
        self.native_delete_entity(ped as u32 as u64);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

impl<B: WorkerBackend> spawn_try::Host for WorkerHost<'_, B> {
    fn forget_injured_body(&mut self, _id: u16) {}

    fn set_blocking_of_non_temporary_events(&mut self, ped: u64, block: bool) {
        self.native_set_blocking(ped, block);
    }

    fn set_ped_can_ragdoll(&mut self, ped: u64, can: bool) {
        self.native_set_ragdoll(ped, can);
    }

    fn set_ped_can_ragdoll_from_player_impact(&mut self, ped: u64, can: bool) {
        self.native_set_ragdoll_impact(ped, can);
    }

    fn set_entity_visible(&mut self, ped: u64, visible: bool) {
        self.native_set_visible(ped, visible);
    }

    fn set_entity_alpha(&mut self, ped: u64, alpha: i32, fade: bool) {
        self.native_set_alpha(ped, alpha, fade);
    }

    fn entity_coords(&mut self, ped: u64) -> [f32; 3] {
        self.native_coords(ped)
    }

    fn is_entity_visible(&mut self, ped: u64) -> bool {
        self.native_is_visible(ped)
    }

    fn npc_may_make(&mut self, _id: u16, _rm: &spawn_try::TryRemote) -> bool {
        false
    }

    fn npc_adopt_ambient(&mut self, _id: u16, _rm: &spawn_try::TryRemote) -> Option<u64> {
        None
    }

    fn combat_tame(&mut self, _id: u16, _rm: &spawn_try::TryRemote) {}

    fn npc_apply_react(&mut self, _id: u16, _rm: &spawn_try::TryRemote) {}
}

impl<B: WorkerBackend> spawn_order::Host for WorkerHost<'_, B> {
    fn spawn_orphans(&mut self) {
        let state = self.state;
        let flow = unsafe { &mut (*state).try_flow.spawn };
        spawn_flow::spawn_orphans(self, flow);
    }

    fn entity_coords(&mut self, me: u64) -> [f32; 3] {
        self.native_coords(me)
    }

    fn reset_order_budget(&mut self) {}

    fn delay_step(&mut self, id: u16, now: u64) {
        let state = self.state;
        let cfg = unsafe { (*state).try_cfg.timing };
        let params = unsafe { (*state).try_cfg.params };
        let lateness = unsafe { &mut (*state).lateness };
        let Some(rm) = (unsafe { (*state).remotes.get_mut(&id) }) else {
            return;
        };
        remote_timing::delay_step(&cfg, &params, &mut rm.spawn.timing, lateness, now);
    }

    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn drive(&mut self, _id: u16, _now: u64, _mine: [f32; 3]) {}

    fn car_copies_max(&mut self) -> i32 {
        unsafe { (*self.state).car_copies_max }
    }

    fn try_spawn(&mut self, id: u16, now: u64) -> bool {
        let state = self.state;
        let cfg = unsafe { (*state).try_cfg };
        let Some(rm) = (unsafe { (*state).remotes.get_mut(&id) }) else {
            return false;
        };
        let flow = unsafe { &mut (*state).try_flow };
        spawn_try::try_spawn(self, &cfg, flow, id, rm, now)
    }
}

impl<B: WorkerBackend> script_jobs::Host for WorkerHost<'_, B> {
    fn is_model_a_vehicle(&mut self, model: u64) -> bool {
        self.backend
            .call_native(IS_MODEL_A_VEHICLE, &[model])
            .is_some_and(|r| r[0] != 0)
    }

    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        self.call_entity(IS_PED_IN_ANY_VEHICLE, ped, &[0, 0, 0])
            .is_some_and(|r| r[0] != 0)
    }

    fn entity_coords(&mut self, ped: u64) -> [f32; 3] {
        self.native_coords(ped)
    }

    fn entity_heading(&mut self, ped: u64) -> f32 {
        self.native_heading(ped)
    }

    fn set_ped_into_vehicle(&mut self, me: u64, v: u64, seat: i32) {
        let (Some(me_raw), Some(v_raw)) = (self.entity_args(me, &[]), self.raw(v).valid().then(|| self.raw(v))) else {
            return;
        };
        let args = [
            me_raw[0],
            me_raw[1],
            v_raw.a,
            v_raw.b,
            seat as u32 as u64,
        ];
        let _ = self.backend.call_native(SET_PED_INTO_VEHICLE, &args);
    }

    fn notice(&mut self, strong: &str, rest: &str, colour: u32) {
        self.backend.notice(strong, rest, colour);
    }

    fn ped_model_ok(&mut self, model: u64) -> Option<bool> {
        let first = self.backend.call_native(IS_MODEL_VALID, &[model])?;
        let second = self.backend.call_native(IS_MODEL_A_PED, &[model])?;
        Some(first[0] != 0 && second[0] != 0)
    }

    fn spawn_ped_guarded(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<u64> {
        let e = self.backend.spawn_ped(model, pos, heading)?;
        e.valid().then(|| self.intern(e))
    }

    fn delete_body(&mut self, ped: u64) {
        self.delete_body_key(ped);
    }

    fn ped_orders_ok(&mut self, ped: u64) -> Result<(), &'static str> {
        self.ped_orders_check(ped)
    }

    fn my_vehicle(&mut self, v: u64) -> bool {
        unsafe { (*self.state).my_vehicles.contains(&v) }
    }

    fn vehicle_max_passengers(&mut self, v: u64) -> Option<i32> {
        self.call_entity(GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS, v, &[])
            .map(|r| r[0] as u32 as i32)
    }

    fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64 {
        match self.call_entity(GET_PED_IN_VEHICLE_SEAT, v, &[seat as u32 as u64]) {
            Some(ret) => {
                let e = entity_from_ret(&ret);
                self.intern(e)
            }
            None => 0,
        }
    }

    fn newcars_before_delete(&mut self, v: u64) {
        let p: *mut WorkerHostState = self.state;
        let pending = unsafe { &mut (*p).pending };
        pending.before_delete(self, v);
    }

    fn invoke_delete_vehicle(&mut self, v: u64) {
        self.native_delete_vehicle(v);
    }

    fn delete_entity(&mut self, v: u64) {
        self.native_delete_entity(v);
    }
}

impl<B: WorkerBackend> props::Host for WorkerHost<'_, B> {
    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn wait_frame(&mut self) {
        self.backend.wait_ms(0);
    }

    fn model_valid(&mut self, model: u64) -> Option<bool> {
        self.backend
            .call_native(IS_MODEL_VALID, &[model])
            .map(|r| r[0] != 0)
    }

    fn has_model(&mut self, model: u64) -> Option<bool> {
        self.backend
            .call_native(HAS_MODEL_LOADED, &[model])
            .map(|r| r[0] != 0)
    }

    fn request_model(&mut self, model: u64) -> bool {
        self.backend.call_native(REQUEST_MODEL, &[model, 0]).is_some()
    }

    fn guarded_spawn_object(&mut self, model: u64, pos: [f32; 3]) -> Option<u64> {
        let e = self.backend.spawn_object(model, pos)?;
        e.valid().then(|| self.intern(e))
    }

    fn invoke_model_hide(
        &mut self,
        native: u64,
        pos: [f32; 3],
        radius: f32,
        model: u64,
        include_scripts: bool,
    ) -> bool {
        let p = pack_pos(pos, 0.0);
        let args = [
            p[0],
            p[1],
            u64::from(radius.to_bits()),
            model,
            u64::from(include_scripts),
        ];
        self.backend.call_native(native, &args).is_some()
    }

    fn set_mission_entity(&mut self, e: u64) {
        self.native_set_mission(e);
    }

    fn set_entity_rotation(&mut self, e: u64, rot: [f32; 3], order: i32, dynamic: bool) {
        self.native_set_rotation(e, rot, order, dynamic);
    }

    fn freeze_entity_position(&mut self, e: u64, frozen: bool) {
        self.native_freeze(e, frozen);
    }

    fn set_entity_collision(&mut self, e: u64, on: bool, keep: bool, p4: bool) {
        self.native_set_collision(e, on, keep, p4);
    }

    fn set_entity_load_collision_flag(&mut self, e: u64, on: bool) {
        let _ = self.call_entity(SET_ENTITY_LOAD_COLLISION_FLAG, e, &[u64::from(on)]);
    }

    fn set_entity_invincible(&mut self, e: u64, on: bool) {
        self.native_invincible(e, on);
    }

    fn set_entity_can_be_damaged(&mut self, e: u64, on: bool) {
        let _ = self.call_entity(SET_ENTITY_CAN_BE_DAMAGED, e, &[u64::from(on)]);
    }

    fn set_entity_visible(&mut self, e: u64, visible: bool) {
        self.native_set_visible(e, visible);
    }

    fn set_entity_lod_dist(&mut self, e: u64, dist: i32) {
        let _ = self.call_entity(SET_ENTITY_LOD_DIST, e, &[dist as u32 as u64]);
    }

    fn does_entity_exist(&mut self, e: u64) -> bool {
        self.native_exists_key(e)
    }

    fn delete_object(&mut self, o: u64) {
        self.native_delete_object(o);
    }

    fn delete_entity(&mut self, e: u64) {
        self.native_delete_entity(e);
    }

    fn propsync_made(&mut self, object: u64, model: u64, ticket: i32) {
        let p: *mut WorkerHostState = self.state;
        let sync = unsafe { &mut (*p).propsync };
        sync.made(self, object, model, ticket);
    }

    fn player_ped(&mut self) -> u64 {
        self.player_ped_key()
    }

    fn entity_coords(&mut self, e: u64) -> [f32; 3] {
        self.native_coords(e)
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

impl<B: WorkerBackend> player_model::Host for WorkerHost<'_, B> {
    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn wait_frame(&mut self) {
        self.backend.wait_ms(0);
    }

    fn wait_ms(&mut self, ms: u64) {
        self.backend.wait_ms(ms as u32);
    }

    fn has_model(&mut self, model: u64) -> Option<bool> {
        self.backend
            .call_native(HAS_MODEL_LOADED, &[model])
            .map(|r| r[0] != 0)
    }

    fn request_model(&mut self, model: u64) -> bool {
        self.backend.call_native(REQUEST_MODEL, &[model, 0]).is_some()
    }

    fn model_of(&mut self, e: u64) -> u64 {
        self.native_model_of(e)
    }

    fn does_entity_exist(&mut self, e: u64) -> bool {
        self.native_exists_key(e)
    }

    fn player_ped(&mut self) -> u64 {
        self.player_ped_key()
    }

    fn player_index(&mut self) -> i32 {
        self.backend
            .call_native(GET_PLAYER_INDEX, &[])
            .map(|r| r[0] as u32 as i32)
            .unwrap_or(0)
    }

    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        self.call_entity(IS_PED_IN_ANY_VEHICLE, ped, &[0, 0, 0])
            .is_some_and(|r| r[0] != 0)
    }

    fn is_entity_dead(&mut self, e: u64) -> bool {
        self.call_entity(IS_ENTITY_DEAD, e, &[])
            .is_some_and(|r| r[0] != 0)
    }

    fn entity_coords(&mut self, e: u64) -> [f32; 3] {
        self.native_coords(e)
    }

    fn entity_heading(&mut self, e: u64) -> f32 {
        self.native_heading(e)
    }

    fn get_entity_health(&mut self, e: u64) -> i32 {
        self.call_entity(GET_ENTITY_HEALTH, e, &[])
            .map(|r| r[0] as u32 as i32)
            .unwrap_or(0)
    }

    fn get_entity_max_health(&mut self, e: u64) -> i32 {
        self.call_entity(GET_ENTITY_MAX_HEALTH, e, &[])
            .map(|r| r[0] as u32 as i32)
            .unwrap_or(0)
    }

    fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
        match self.backend.spawn_ped(model, pos, heading) {
            Some(e) if e.valid() => (true, self.intern(e)),
            _ => (false, 0),
        }
    }

    fn change_player_ped(&mut self, player: i32, ped: u64) -> bool {
        let raw = self.raw(ped);
        if !raw.valid() {
            return false;
        }
        self.backend
            .call_native(
                CHANGE_PLAYER_PED,
                &[player as u32 as u64, raw.a, raw.b, 1, 0, 0],
            )
            .is_some()
    }

    fn set_mission_entity(&mut self, e: u64) {
        self.native_set_mission(e);
    }

    fn set_entity_visible(&mut self, e: u64, visible: bool) {
        self.native_set_visible(e, visible);
    }

    fn set_entity_collision(&mut self, e: u64, on: bool, keep: bool, p4: bool) {
        self.native_set_collision(e, on, keep, p4);
    }

    fn freeze_entity_position(&mut self, e: u64, frozen: bool) {
        self.native_freeze(e, frozen);
    }

    fn set_entity_invincible(&mut self, e: u64, on: bool) {
        self.native_invincible(e, on);
    }

    fn set_entity_coords_no_offset(
        &mut self,
        e: u64,
        pos: [f32; 3],
        a: bool,
        b: bool,
        c: bool,
        heading: f32,
    ) {
        self.native_set_coords_no_offset(e, pos, a, b, c, heading);
    }

    fn set_entity_heading(&mut self, e: u64, heading: f32) {
        let _ = self.call_entity(SET_ENTITY_HEADING, e, &[u64::from(heading.to_bits())]);
    }

    fn is_entity_visible(&mut self, e: u64) -> bool {
        self.call_entity(IS_ENTITY_VISIBLE, e, &[])
            .is_some_and(|r| r[0] != 0)
    }

    fn set_entity_health(&mut self, e: u64, health: i32, source: u64, p4: bool, p5: bool) {
        let src = self.raw(source);
        let _ = self.call_entity(
            SET_ENTITY_HEALTH,
            e,
            &[
                health as u32 as u64,
                src.a,
                src.b,
                u64::from(p4),
                u64::from(p5),
            ],
        );
    }

    fn delete_ped(&mut self, ped: u64) {
        self.native_delete_ped(ped);
    }

    fn delete_entity(&mut self, e: u64) {
        self.native_delete_entity(e);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

impl<B: WorkerBackend> pendingguard::Host for WorkerHost<'_, B> {
    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn head_matches(&mut self, rva: u32) -> bool {
        let base = self.backend.game_base();
        if base == 0 {
            return false;
        }
        let head: &[u8] = if rva == pendingguard::K_OBJECT_FROM_REF_RVA {
            &pendingguard::K_OBJECT_FROM_REF_HEAD
        } else {
            return false;
        };
        let mut bytes = vec![0u8; head.len()];
        self.backend
            .read_bytes(base.wrapping_add(u64::from(rva)), &mut bytes)
            && bytes == head
    }

    fn head_text(&mut self, rva: u32) -> String {
        let base = self.backend.game_base();
        if base == 0 {
            return "??".to_string();
        }
        self.head_text(base, rva)
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        self.backend.read_bytes(addr, out)
    }

    fn pending_guard_mode(&mut self) -> i32 {
        unsafe { (*self.state).pending_mode }
    }

    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }

    fn vehicle_valid(&mut self, v: u64) -> bool {
        self.raw(v).valid()
    }

    fn does_entity_exist(&mut self, v: u64) -> bool {
        self.native_exists_key(v)
    }

    fn resolve_entity(&mut self, v: u64) -> u64 {
        let raw = self.raw(v);
        if !raw.valid() {
            return 0;
        }
        self.backend.resolve_raw(raw)
    }

    fn guarded_remove(&mut self, manager: u64, object: u64) -> bool {
        self.backend.guarded_remove(manager, object)
    }
}

impl<B: WorkerBackend> vimp_client::entity_mem::Host for WorkerHost<'_, B> {
    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn read_u64(&mut self, addr: u64) -> Option<u64> {
        let mut bytes = [0u8; 8];
        if self.backend.read_bytes(addr, &mut bytes) {
            Some(u64::from_le_bytes(bytes))
        } else {
            None
        }
    }

    fn read_u32(&mut self, addr: u64) -> Option<u32> {
        let mut bytes = [0u8; 4];
        if self.backend.read_bytes(addr, &mut bytes) {
            Some(u32::from_le_bytes(bytes))
        } else {
            None
        }
    }

    fn model_info_of(&mut self, index: u32) -> u64 {
        self.backend.model_info_of(index)
    }

    fn resolve_entity(&mut self, entity: u64) -> u64 {
        let raw = self.raw(entity);
        if !raw.valid() {
            return 0;
        }
        self.backend.resolve_raw(raw)
    }

    fn model_of(&mut self, entity: u64) -> u64 {
        self.native_model_of(entity)
    }

    fn is_model_a_vehicle(&mut self, model: u64) -> bool {
        self.backend
            .call_native(IS_MODEL_A_VEHICLE, &[model])
            .is_some_and(|r| r[0] != 0)
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

impl<B: WorkerBackend> propsync::Host for WorkerHost<'_, B> {
    fn my_id(&mut self) -> i32 {
        crate::session::app().my_id.load(Ordering::Relaxed)
    }

    fn now(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn script_prop_ticket(&mut self) -> i32 {
        unsafe { (*self.state).worker.props.prop_ticket }
    }

    fn networked_entities(&mut self) -> Vec<propsync::Networked> {
        let world = unsafe { &(*self.state).world };
        let mut out = Vec::new();
        if world.my_id < 0 {
            return out;
        }
        let me = self.player_ped_key();
        let mut add = |host: &mut Self, entity: u64, net: u16| {
            if net == 0 || net >= 0xFF00 || entity == 0 || !host.native_exists_key(entity) {
                return;
            }
            out.push(propsync::Networked {
                entity,
                net: i32::from(net),
            });
        };
        add(self, me, world.my_id as u16);
        for (net, rm) in &world.remotes {
            if rm.spawned && !rm.left {
                let entity = rm.ped;
                let net = *net;
                add(self, entity, net);
            }
        }
        let vehicles: Vec<(u16, u64)> = world
            .my_vehicles
            .values()
            .chain(world.traffic.values())
            .map(|v| (v.net, v.entity))
            .collect();
        for (net, entity) in vehicles {
            add(self, entity, net);
        }
        let npcs: Vec<(u16, u64)> = world.npcs.values().map(|n| (n.net, n.entity)).collect();
        for (net, entity) in npcs {
            add(self, entity, net);
        }
        out
    }

    fn read_prop(&mut self, object: u64) -> Result<propsync::Raw, ()> {
        let raw = self.raw(object);
        if !raw.valid() {
            return Ok(propsync::Raw::default());
        }
        let exists = self
            .call_entity(DOES_ENTITY_EXIST, object, &[])
            .ok_or(())?[0]
            != 0;
        if !exists {
            return Ok(propsync::Raw::default());
        }
        let attached = self.call_entity(IS_ENTITY_ATTACHED, object, &[]).ok_or(())?[0] != 0;
        let visible = self.call_entity(IS_ENTITY_VISIBLE, object, &[]).ok_or(())?[0] != 0;
        let no_collision = self
            .call_entity(GET_ENTITY_COLLISION_DISABLED, object, &[])
            .ok_or(())?[0]
            != 0;
        let pos = unpack_vec(&self.call_entity(GET_ENTITY_COORDS, object, &[0]).ok_or(())?);
        let rot = unpack_vec(&self.call_entity(GET_ENTITY_ROTATION, object, &[2]).ok_or(())?);
        Ok(propsync::Raw {
            exists,
            attached,
            visible,
            no_collision,
            pos,
            rot,
        })
    }

    fn is_attached_to(&mut self, object: u64, to: u64) -> bool {
        let (Some(a), Some(b)) = (self.entity_args(object, &[]), self.raw(to).valid().then(|| self.raw(to))) else {
            return false;
        };
        let args = [a[0], a[1], b.a, b.b];
        self.backend
            .call_native(IS_ENTITY_ATTACHED_TO_ENTITY, &args)
            .is_some_and(|r| r[0] != 0)
    }

    fn put_on(&mut self, object: u64, to: u64, how: &vimp_client::propshare::Held) -> bool {
        let (Some(a), Some(b)) = (self.entity_args(object, &[]), self.raw(to).valid().then(|| self.raw(to))) else {
            return false;
        };
        self.native_freeze(object, false);
        let off = pack_pos(how.off, 0.0);
        let rot = pack_pos(how.rot, 0.0);
        let args = [
            a[0],
            a[1],
            b.a,
            b.b,
            u64::from(how.bone as u32),
            off[0],
            off[1],
            rot[0],
            rot[1],
            u64::from(how.bits & 1 != 0),
            u64::from(how.bits & 2 != 0),
            u64::from(how.bits & 4 != 0),
            u64::from(how.bits & 8 != 0),
            u64::from(how.order),
        ];
        self.backend.call_native(ATTACH_ENTITY_TO_ENTITY, &args).is_some()
    }

    fn take_off(&mut self, object: u64) -> bool {
        if self.native_exists_key(object) {
            let attached = self
                .call_entity(IS_ENTITY_ATTACHED, object, &[])
                .is_some_and(|r| r[0] != 0);
            if attached {
                if self.call_entity(DETACH_ENTITY, object, &[1, 1]).is_none() {
                    return false;
                }
            }
        }
        self.native_freeze(object, true);
        true
    }

    fn entity_exists(&mut self, entity: u64) -> bool {
        self.native_exists_key(entity)
    }

    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        self.native_coords(entity)
    }

    fn set_visible(&mut self, object: u64, visible: bool) {
        self.native_set_visible(object, visible);
    }

    fn set_collision(&mut self, object: u64, on: bool) {
        self.native_set_collision(object, on, on, false);
    }

    fn set_coords(&mut self, object: u64, pos: [f32; 3]) {
        self.native_set_coords_no_offset(object, pos, false, false, false, -1.0);
    }

    fn set_rotation(&mut self, object: u64, rot: [f32; 3]) {
        self.native_set_rotation(object, rot, 2, true);
    }

    fn delete_prop(&mut self, object: u64) {
        self.delete_prop_key(object);
    }

    fn script_prop_result(&mut self, ticket: i32) -> (i32, u64) {
        let p: *mut WorkerHostState = self.state;
        let props = unsafe { &mut (*p).worker.props };
        let mut out = 0u64;
        let state = props::script_prop_result(props, ticket, &mut out);
        (state, out)
    }

    fn ask_shared_prop(&mut self, model: u64, pos: [f32; 3], rot: [f32; 3], solid: bool) -> i32 {
        let p: *mut WorkerHostState = self.state;
        let props = unsafe { &mut (*p).worker.props };
        props::ask_shared_prop(props, model, pos, rot, solid)
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        if let Ok(mut out) = crate::session::app().script_out.lock() {
            out.push((kind, body.to_vec()));
        }
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

pub fn tick_pre(now: u64) {
    let cell = worker();
    let state = cell.get();
    let mut backend = ProdBackend;
    let mut host = WorkerHost::new(state, &mut backend);
    let me = host.player_ped_key();
    unsafe {
        (*state).worker.car_me = me;
        let model = &mut (*state).worker.model;
        player_model::player_model_keep(&mut host, model, me, now);
    }
    if me != 0 {
        host.ped_guard_init_once(me);
    }
}

pub fn tick_post(now: u64) {
    let cell = worker();
    let state = cell.get();
    let mut backend = ProdBackend;
    let mut host = WorkerHost::new(state, &mut backend);
    let me = unsafe { (*state).worker.car_me };
    let pending = unsafe { &mut (*state).pending };
    pending.step(&mut host, now);
    let sync = unsafe { &mut (*state).propsync };
    sync.step(&mut host, me, now);
}

pub fn sync_remote_world(
    my_id: i32,
    world: &vimp_client::world::RemoteWorld,
    now: u64,
) {
    let state = worker().get();
    let mut backend = ProdBackend;
    let mut host = WorkerHost::new(state, &mut backend);
    sync_remote_world_with(&mut host, my_id, world, now);
}

pub fn sync_remote_world_with<B: WorkerBackend>(
    host: &mut WorkerHost<'_, B>,
    my_id: i32,
    world: &vimp_client::world::RemoteWorld,
    now: u64,
) {
    let raw = host.state;
    {
        let st = unsafe { &mut *raw };
        st.world.my_id = my_id;
        st.world.net_owner.clear();
        st.world.remotes.clear();
        st.remote_names.clear();
        st.remote_veh_net.clear();
        st.remote_dead.clear();
        st.remote_weapon.clear();
        st.remote_aim.clear();
        if my_id < 0 {
            st.remotes.clear();
            st.appearances.clear();
            st.seen_ms.clear();
            st.stale_since.clear();
            return;
        }
    }
    let players: Vec<(
        u16,
        u16,
        u8,
        String,
        u64,
        u16,
        bool,
        u64,
        RemoteAim,
        Option<(u16, Vec<u8>)>,
        Vec<(u32, wire::Pose)>,
    )> = world
        .players()
        .map(|player| {
            let mut samples = Vec::with_capacity(player.timeline.len());
            for i in 0..player.timeline.len() {
                if let Some((t, pose)) = player.timeline.nth(i) {
                    samples.push((
                        t,
                        wire::Pose {
                            pos: pose.pos,
                            heading: pose.heading,
                            vel: pose.vel,
                            flags: pose.flags,
                            rot: pose.rot,
                            has_spin: false,
                            spin: [0.0; 3],
                        },
                    ));
                }
            }
            let seen = if player.last_seen_local_ms != 0 {
                player.last_seen_local_ms
            } else {
                now
            };
            let appearance = player
                .nodes
                .get(&wire::NODE_APPEARANCE)
                .map(|(version, data)| (*version, data.clone()));
            let aim = RemoteAim {
                aiming: player.aiming,
                aim_at: player.aim_at,
                aim_at_when: player.aim_at_when,
                aim_prev: player.aim_prev,
                aim_prev_when: player.aim_prev_when,
                shot_at: player.shot_at,
                shot_at_when: player.shot_at_when,
            };
            (
                player.net,
                player.owner,
                player.kind,
                player.name.clone(),
                seen,
                player.veh_net,
                player.dead,
                player.weapon,
                aim,
                appearance,
                samples,
            )
        })
        .collect();
    let mut present = BTreeSet::new();
    for (net, owner, kind, name, seen, veh_net, dead, weapon, aim, appearance, samples) in players {
        present.insert(net);
        let prev = unsafe { (*raw).remotes.remove(&net) };
        let is_new = prev.as_ref().is_none_or(|old| old.spawn.left);
        let mut rm = if is_new {
            if let Some(mut old) = prev {
                if old.spawn.spawned {
                    host.delete_remote_copy(&mut old);
                }
            }
            let mut rm = spawn_try::TryRemote::default();
            rm.spawn.first_seen = now;
            rm.spawn.state = spawn_try::TryRemote::label(&name);
            rm
        } else {
            prev.unwrap()
        };
        rm.spawn.kind = kind;
        rm.spawn.owner = owner;
        rm.spawn.left = false;
        rm.name = name.clone();
        rm.spawn.state.name = name.clone();
        rm.spawn.state.vehicle = kind == wire::ENTITY_VEHICLE;
        rm.spawn.timing.net = net;
        rm.spawn.timing.owner = owner;
        rm.spawn.timing.kind = kind;
        let prev_seen = unsafe { (*raw).seen_ms.insert(net, seen) };
        unsafe {
            (*raw).remote_veh_net.insert(net, veh_net);
            (*raw).remote_dead.insert(net, dead);
            (*raw).remote_weapon.insert(net, weapon);
            (*raw).remote_aim.insert(net, aim);
            (*raw).world.net_owner.insert(net, owner);
        }
        if kind == wire::ENTITY_PED && rm.name.is_empty() {
            rm.name = "npc".to_string();
            rm.spawn.state.name = rm.name.clone();
        }
        if is_new {
            if kind == wire::ENTITY_PLAYER {
                let occ = unsafe {
                    let st = &mut *raw;
                    st.player_occurrences += 1;
                    st.player_occurrences
                };
                rm.spawn.player_spawn.begin(occ);
            }
            if kind != wire::ENTITY_PED {
                host.backend.log(&format!(
                    "entity {}: kind {}, owner {}",
                    net, kind, owner
                ));
            }
        }
        if rm.spawn.stale && prev_seen.is_some_and(|p| seen > p) {
            let since = unsafe { (*raw).stale_since.remove(&net) }.unwrap_or(now);
            host.backend.log(&format!(
                "player {} ({}): news again after {} s: shown again",
                net,
                rm.name,
                now.saturating_sub(since) / 1000
            ));
            rm.spawn.stale = false;
            rm.spawn.timing.samples.clear();
            rm.spawn.timing.teleports.clear();
            vimp_client::blend::reset(&mut rm.spawn.blend);
            rm.spawn.next_spawn_try = now;
        }
        if !rm.spawn.stale {
            let mut last_t = rm.spawn.timing.samples.back().map(|s| s.0);
            for (t, pose) in samples {
                if last_t.is_some_and(|lt| wire::tdiff(t, lt) <= 0) {
                    continue;
                }
                rm.spawn.timing.samples.push_back((t, pose));
                last_t = Some(t);
            }
            while rm.spawn.timing.samples.len() > 64 {
                rm.spawn.timing.samples.pop_front();
            }
        }
        if let Some((version, data)) = appearance {
            let changed = unsafe {
                (*raw)
                    .appearances
                    .get(&net)
                    .is_none_or(|(v, d)| *v != version || *d != data)
            };
            if changed && data.len() >= 8 {
                let model = u64::from_le_bytes([
                    data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
                ]);
                host.backend.log(&format!(
                    "entity {} ({}): model 0x{:016X}",
                    net, rm.name, model
                ));
                let (bad, cfg_model) = unsafe {
                    let st = &*raw;
                    (st.try_flow.bad_model(model), st.try_cfg.model)
                };
                if rm.spawn.spawned
                    && model != rm.spawn.spawned_model
                    && !(bad && rm.spawn.spawned_model == cfg_model)
                {
                    host.delete_remote_copy(&mut rm);
                    rm.spawn.next_spawn_try = now;
                }
                if rm.spawn.kind == wire::ENTITY_PLAYER
                    && (!rm.spawn.have_info || model != rm.spawn.model)
                {
                    rm.spawn.player_spawn.new_appearance();
                    rm.spawn.next_spawn_try = now;
                    rm.spawn.spawn_fails = 0;
                }
                rm.spawn.model = model;
                rm.spawn.have_info = true;
            }
            if changed {
                unsafe {
                    (*raw).appearances.insert(net, (version, data));
                }
            }
        }
        let name_keep = rm.name.clone();
        unsafe {
            let st = &mut *raw;
            st.remotes.insert(net, rm);
            st.remote_names.insert(net, name_keep);
        }
    }
    let gone: Vec<(u16, String)> = unsafe {
        let st = &mut *raw;
        let mut out = Vec::new();
        for (&net, rm) in st.remotes.iter_mut() {
            if !present.contains(&net) && !rm.spawn.left {
                rm.spawn.left = true;
                out.push((net, rm.name.clone()));
            }
        }
        out
    };
    for (net, name) in gone {
        crate::emotesync::forget(net);
        host.backend.log(&format!("entity {} ({}) gone", net, name));
    }
    write_back_world_remotes(raw);
}

fn write_back_world_remotes(raw: *mut WorkerHostState) {
    let st = unsafe { &mut *raw };
    st.world.remotes.clear();
    for (&net, rm) in &st.remotes {
        st.world.remotes.insert(
            net,
            script_world::WorldRemote {
                ped: rm.spawn.ped,
                kind: rm.spawn.kind,
                spawned: rm.spawn.spawned,
                left: rm.spawn.left,
            },
        );
    }
}

pub fn remotes_tick<B: WorkerBackend>(host: &mut WorkerHost<'_, B>, now: u64) {
    let raw = host.state;
    let nets: Vec<u16> = unsafe { (*raw).remotes.keys().copied().collect() };
    let mut remove: Vec<u16> = Vec::new();
    for net in nets {
        let info = {
            let st = unsafe { &*raw };
            let Some(rm) = st.remotes.get(&net) else {
                continue;
            };
            let last = st.seen_ms.get(&net).copied().unwrap_or(0);
            let stale_now = net != vimp_client::world::MIRROR_ID
                && last != 0
                && now.saturating_sub(last) > 5000;
            let since = st.stale_since.get(&net).copied().unwrap_or(now);
            let kill = rm.spawn.left
                || (rm.spawn.stale && now.saturating_sub(since) > 60000);
            (
                rm.name.clone(),
                rm.spawn.kind,
                rm.spawn.left,
                rm.spawn.stale,
                stale_now,
                kill,
            )
        };
        let (name, kind, left, stale, stale_now, kill) = info;
        if left {
            if let Some(rm) = unsafe { (*raw).remotes.get_mut(&net) } {
                host.delete_remote_copy(rm);
            }
            remove.push(net);
            continue;
        }
        if stale_now && !stale {
            host.backend.log(&format!(
                "player {} ({}): no news for 5 s, removed (kept 60 s in case its news comes again)",
                net, name
            ));
            let occ = if kind == wire::ENTITY_PLAYER {
                unsafe {
                    let st = &mut *raw;
                    st.player_occurrences += 1;
                    Some(st.player_occurrences)
                }
            } else {
                None
            };
            if let Some(rm) = unsafe { (*raw).remotes.get_mut(&net) } {
                host.delete_remote_copy(rm);
                rm.spawn.stale = true;
                if let Some(occ) = occ {
                    rm.spawn.player_spawn.begin(occ);
                }
                rm.spawn.timing.samples.clear();
                rm.spawn.timing.teleports.clear();
                vimp_client::blend::reset(&mut rm.spawn.blend);
            }
            unsafe {
                (*raw).stale_since.insert(net, now);
            }
        } else if kill {
            if let Some(rm) = unsafe { (*raw).remotes.get_mut(&net) } {
                host.delete_remote_copy(rm);
            }
            remove.push(net);
        }
    }
    for net in remove {
        unsafe {
            let st = &mut *raw;
            st.remotes.remove(&net);
            st.appearances.remove(&net);
            st.seen_ms.remove(&net);
            st.remote_veh_net.remove(&net);
            st.remote_aim.remove(&net);
            st.stale_since.remove(&net);
            st.remote_names.remove(&net);
        }
        crate::emotesync::forget(net);
    }
    let mut copies: BTreeMap<u16, spawn_order::CopyRemote> = unsafe {
        (*raw)
            .remotes
            .iter()
            .map(|(&net, rm)| {
                let samples = rm
                    .spawn
                    .timing
                    .samples
                    .back()
                    .map(|s| vec![s.1.pos])
                    .unwrap_or_default();
                (
                    net,
                    spawn_order::CopyRemote {
                        kind: rm.spawn.kind,
                        spawned: rm.spawn.spawned,
                        stale: rm.spawn.stale,
                        samples,
                    },
                )
            })
            .collect()
    };
    let me_key = host.player_ped_key();
    let me = (me_key != 0).then_some(me_key);
    spawn_order::spawn_ordered_copies(host, &mut copies, me, now);
    write_back_world_remotes(raw);
}

pub fn tick_spawn(now: u64) {
    let state = worker().get();
    let mut backend = ProdBackend;
    let mut host = WorkerHost::new(state, &mut backend);
    remotes_tick(&mut host, now);
}

pub fn shared_vehicle_net(key: u64) -> Option<u16> {
    if key == 0 {
        return None;
    }
    let state = unsafe { &*worker().get() };
    for mv in state.world.my_vehicles.values() {
        if mv.entity == key && mv.net != 0 {
            return Some(mv.net);
        }
    }
    for sv in state.world.traffic.values() {
        if sv.entity == key && sv.net != 0 {
            return Some(sv.net);
        }
    }
    for (&net, rm) in &state.world.remotes {
        if rm.kind == vimp_client::wire::ENTITY_VEHICLE
            && rm.spawned
            && !rm.left
            && rm.ped == key
            && net < 0xFF00
        {
            return Some(net);
        }
    }
    None
}

pub fn net_owner(net: u16) -> Option<u16> {
    let state = unsafe { &*worker().get() };
    state.world.net_owner.get(&net).copied()
}

pub fn world_my_id() -> u16 {
    let state = unsafe { &*worker().get() };
    if state.world.my_id >= 0 {
        state.world.my_id as u16
    } else {
        0
    }
}

unsafe extern "C" fn spawn_worker_main() {
    loop {
        let state = worker().get();
        let mut backend = ProdBackend;
        let mut host = WorkerHost::new(state, &mut backend);
        let worker_state = unsafe { &mut (*state).worker };
        spawn_worker::spawn_worker_frame(&mut host, worker_state);
        let flow = unsafe { &mut (*state).try_flow.spawn };
        spawn_flow::spawn_job_step(&mut host, flow);
        backend.wait_ms(0);
    }
}

unsafe extern "C" fn map_worker_main() {
    loop {
        let state = worker().get();
        let mut backend = ProdBackend;
        let mut host = WorkerHost::new(state, &mut backend);
        let maps = unsafe { &(*state).maps };
        let map_worker = unsafe { &mut (*state).map_worker };
        props::map_worker_step(&mut host, maps, map_worker);
        backend.wait_ms(0);
    }
}

pub fn spawn_worker_main_entry() -> crate::api::ScriptMain {
    spawn_worker_main
}

pub fn map_worker_main_entry() -> crate::api::ScriptMain {
    map_worker_main
}

fn with_host<R>(f: impl FnOnce(&mut WorkerHost<'_, ProdBackend>, *mut WorkerHostState) -> R) -> R {
    let state = worker().get();
    let mut backend = ProdBackend;
    let mut host = WorkerHost::new(state, &mut backend);
    f(&mut host, state)
}

pub fn key_of(entity: EnvEntity) -> u64 {
    with_host(|host, _| host.intern(Entity { a: entity.a, b: entity.b }))
}

pub fn ped_id_of(key: u64) -> u32 {
    with_host(|host, _| host.ped_id(key))
}

pub fn player_ped_key() -> u64 {
    with_host(|host, _| host.player_ped_key())
}

pub fn entity_of(key: u64) -> EnvEntity {
    with_host(|host, _| {
        let e = host.raw(key);
        EnvEntity { a: e.a, b: e.b }
    })
}

fn add_networked_key(
    host: &mut WorkerHost<'_, ProdBackend>,
    out: &mut Vec<(u64, u16, u8)>,
    key: u64,
    net: u16,
    kind: u8,
) {
    if net == 0 || net >= 0xFF00 || key == 0 || !host.native_exists_key(key) {
        return;
    }
    out.push((key, net, kind));
}

fn collect_networked(host: &mut WorkerHost<'_, ProdBackend>, world: &script_world::World) -> Vec<(u64, u16, u8)> {
    let mut out = Vec::new();
    if world.my_id < 0 {
        return out;
    }
    let me = host.player_ped_key();
    add_networked_key(host, &mut out, me, world.my_id as u16, vimp_client::wire::ENTITY_PLAYER);
    for (net, rm) in &world.remotes {
        if rm.spawned && !rm.left {
            add_networked_key(host, &mut out, rm.ped, *net, rm.kind);
        }
    }
    for mv in world.my_vehicles.values() {
        add_networked_key(host, &mut out, mv.entity, mv.net, vimp_client::wire::ENTITY_VEHICLE);
    }
    for car in world.traffic.values() {
        add_networked_key(host, &mut out, car.entity, car.net, vimp_client::wire::ENTITY_VEHICLE);
    }
    for person in world.npcs.values() {
        add_networked_key(host, &mut out, person.entity, person.net, vimp_client::wire::ENTITY_PED);
    }
    out
}

struct ListsHost<'a> {
    state: *mut WorkerHostState,
    backend: &'a mut ProdBackend,
}

impl ListsHost<'_> {
    fn raw(&self, key: u64) -> vimp_client::pedbody::Entity {
        let e = unsafe { (*self.state).intern.entity(key) };
        vimp_client::pedbody::Entity { a: e.a, b: e.b }
    }

    fn call(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
        self.backend.call_native(id, args)
    }
}

impl script_env_lists::Host for ListsHost<'_> {
    fn player_ped(&mut self) -> vimp_client::pedbody::Entity {
        match self.call(PLAYER_PED_ID, &[]) {
            Some(r) => vimp_client::pedbody::Entity { a: r[0], b: r[1] },
            None => vimp_client::pedbody::Entity::default(),
        }
    }

    fn entity_exists(&mut self, e: vimp_client::pedbody::Entity) -> bool {
        e.valid()
            && self
                .call(DOES_ENTITY_EXIST, &[e.a, e.b])
                .is_some_and(|r| r[0] != 0)
    }

    fn entity_coords(&mut self, e: vimp_client::pedbody::Entity) -> [f32; 3] {
        self.call(GET_ENTITY_COORDS, &[e.a, e.b, 0])
            .map(|r| unpack_vec(&r))
            .unwrap_or([0.0; 3])
    }

    fn remotes(&mut self) -> Vec<script_env_lists::RemoteRow> {
        let state = unsafe { &*self.state };
        state
            .world
            .remotes
            .iter()
            .map(|(&net, rm)| script_env_lists::RemoteRow {
                net,
                name: state.remote_names.get(&net).cloned().unwrap_or_default(),
                kind: rm.kind,
                spawned: rm.spawned,
                left: rm.left,
                ped: self.raw(rm.ped),
            })
            .collect()
    }

    fn my_vehicles(&mut self) -> Vec<vimp_client::pedbody::Entity> {
        let state = unsafe { &*self.state };
        state
            .world
            .my_vehicles
            .values()
            .map(|e| self.raw(e.entity))
            .collect()
    }

    fn traffic_mine(&mut self) -> Vec<vimp_client::pedbody::Entity> {
        let state = unsafe { &*self.state };
        state
            .world
            .traffic
            .values()
            .map(|e| self.raw(e.entity))
            .collect()
    }

    fn npc_mine(&mut self) -> Vec<vimp_client::pedbody::Entity> {
        let state = unsafe { &*self.state };
        state
            .world
            .npcs
            .values()
            .map(|e| self.raw(e.entity))
            .collect()
    }
}

pub fn env_remotes() -> Vec<vimp_client::scripts::env::Remote> {
    with_host(|host, state| {
        let mut lists = ListsHost {
            state,
            backend: &mut *host.backend,
        };
        script_env_lists::env_remotes(&mut lists)
            .into_iter()
            .map(|r| vimp_client::scripts::env::Remote {
                id: r.id,
                name: r.name,
                ped: EnvEntity {
                    a: r.ped.a,
                    b: r.ped.b,
                },
            })
            .collect()
    })
}

pub fn env_shared() -> Vec<vimp_client::scripts::env::Shared> {
    with_host(|host, state| {
        let mut lists = ListsHost {
            state,
            backend: &mut *host.backend,
        };
        script_env_lists::env_shared(&mut lists)
            .into_iter()
            .map(|s| vimp_client::scripts::env::Shared {
                entity: EnvEntity {
                    a: s.entity.a,
                    b: s.entity.b,
                },
                kind: s.kind,
                pos: s.pos,
            })
            .collect()
    })
}

pub fn env_networked() -> Vec<vimp_client::scripts::env::Networked> {
    with_host(|host, state| {
        let world = unsafe { &(*state).world };
        let list = collect_networked(host, world);
        list.into_iter()
            .map(|(key, net, kind)| {
                let e = host.raw(key);
                let owner = if kind == vimp_client::wire::ENTITY_PLAYER {
                    net as i32
                } else {
                    world.net_owner.get(&net).copied().unwrap_or(0) as i32
                };
                vimp_client::scripts::env::Networked {
                    entity: EnvEntity { a: e.a, b: e.b },
                    net: net as i32,
                    owner,
                    vehicle: kind == vimp_client::wire::ENTITY_VEHICLE,
                }
            })
            .collect()
    })
}

pub fn env_pool(kind: i32) -> Vec<EnvEntity> {
    with_host(|host, state| {
        let world = unsafe { &(*state).world };
        let list = collect_networked(host, world);
        list.into_iter()
            .filter(|(_, _, k)| {
                let vehicle = *k == vimp_client::wire::ENTITY_VEHICLE;
                kind == if vehicle { 2 } else { 3 }
            })
            .map(|(key, _, _)| {
                let e = host.raw(key);
                EnvEntity { a: e.a, b: e.b }
            })
            .collect()
    })
}
pub fn env_ask_vehicle(res: &str, model: u64, x: f32, y: f32, z: f32, heading: f32) -> i32 {
    with_host(|_, state| {
        let jobs = unsafe { &mut (*state).worker.jobs };
        script_env_jobs::ask_vehicle(jobs, res, model, x, y, z, heading)
    })
}

pub fn env_vehicle_result(res: &str, ticket: i32, out: &mut u64, consume: bool) -> i32 {
    with_host(|_, state| {
        let jobs = unsafe { &mut (*state).worker.jobs };
        script_env_jobs::vehicle_result(jobs, res, ticket, out, consume)
    })
}

pub fn env_vehicle_jobs_resource_stopped(res: &str) {
    with_host(|host, state| {
        let jobs = unsafe { &mut (*state).worker.jobs };
        script_env_jobs::vehicle_jobs_resource_stopped(host, jobs, res);
    })
}

pub fn env_ask_ped(
    res: &str,
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    heading: f32,
) -> i32 {
    with_host(|host, state| {
        let jobs = unsafe { &mut (*state).worker.jobs };
        script_env_jobs::ask_ped(host, jobs, res, model, x, y, z, heading)
    })
}

pub fn env_peds_resource_stopped(res: &str) {
    with_host(|host, state| {
        let jobs = unsafe { &mut (*state).worker.jobs };
        script_env_jobs::peds_resource_stopped(host, jobs, res);
    })
}

pub fn env_delete_ped(ped: u64) -> bool {
    with_host(|host, state| {
        let jobs = unsafe { &mut (*state).worker.jobs };
        script_env_jobs::delete_ped(host, jobs, ped)
    })
}

pub fn env_ped_takes_orders(ped: u64) -> bool {
    with_host(|host, state| {
        let jobs = unsafe { &mut (*state).worker.jobs };
        script_env_jobs::ped_takes_orders(host, jobs, ped)
    })
}

pub fn env_ask_object(
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    dynamic: bool,
    shared: bool,
) -> i32 {
    with_host(|_, state| {
        let props = unsafe { &mut (*state).worker.props };
        script_env_props::ask_object(props, model, x, y, z, dynamic, shared)
    })
}

pub fn env_object_result(ticket: i32, out: &mut u64) -> i32 {
    with_host(|_, state| {
        let props = unsafe { &mut (*state).worker.props };
        script_env_props::object_result(props, ticket, out)
    })
}

pub fn env_attached(a: &Attach) {
    let what = key_of(a.what);
    let to = key_of(a.to);
    with_host(|_, state| {
        let sync = unsafe { &mut (*state).propsync };
        let attach = propsync::Attach {
            what,
            to,
            bone: a.bone,
            off: a.off,
            rot: a.rot,
            bits: a.bits,
            order: a.order,
        };
        script_env_props::attached(sync, &attach);
    })
}

pub fn env_map_load(res: &str, path: &str, text: &[u8], why: &mut String) -> bool {
    let text = String::from_utf8_lossy(text);
    with_host(|host, state| {
        let maps = unsafe { &(*state).maps };
        script_env_props::map_load(host, maps, res, path, &text, why)
    })
}

pub fn env_map_unload(res: &str) {
    with_host(|_, state| {
        let maps = unsafe { &(*state).maps };
        script_env_props::map_unload(maps, res);
    })
}

pub fn env_model_name_hash(entity: EnvEntity) -> u32 {
    let key = key_of(entity);
    with_host(|host, _| script_env_props::model_name_hash(host, key))
}

pub fn env_loaded_vehicle_models() -> Vec<LoadedModel> {
    with_host(|host, _| script_env_props::loaded_vehicle_models(host))
}

pub fn env_ask_player_model(model: u64) -> i32 {
    with_host(|_, state| {
        let pm = unsafe { &mut (*state).worker.model };
        player_model::ask_player_model(pm, model)
    })
}

pub fn env_player_model_state() -> i32 {
    with_host(|_, state| {
        let pm = unsafe { &(*state).worker.model };
        player_model::player_model_state(pm)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ScriptMain;
    use vimp_client::spawn_flow::Host;

    struct Mock {
        now: u64,
        base: u64,
        mem: BTreeMap<u64, u8>,
        calls: Vec<(u64, Vec<u64>)>,
        rets: BTreeMap<u64, [u64; 4]>,
        logs: Vec<String>,
        notices: Vec<(String, String, u32)>,
        waits: Vec<u32>,
        rva_parts: BTreeMap<(u32, u32), u64>,
        resolved: BTreeMap<(u64, u64), u64>,
        spawn_objects: Vec<(u64, [f32; 3])>,
        spawn_result: Option<Entity>,
        spawn_ped_result: Option<Entity>,
        spawn_vehicle_result: Option<Entity>,
        spawn_ped_calls: Vec<(u64, [f32; 3], f32)>,
        spawn_vehicle_calls: Vec<(u64, [f32; 3], f32)>,
        entity_coords: BTreeMap<(u64, u64), [f32; 3]>,
        missing: BTreeSet<u64>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                now: 1000,
                base: 0x1000_0000,
                mem: BTreeMap::new(),
                calls: Vec::new(),
                rets: BTreeMap::new(),
                logs: Vec::new(),
                notices: Vec::new(),
                waits: Vec::new(),
                rva_parts: BTreeMap::new(),
                resolved: BTreeMap::new(),
                spawn_objects: Vec::new(),
                spawn_result: None,
                spawn_ped_result: None,
                spawn_vehicle_result: None,
                spawn_ped_calls: Vec::new(),
                spawn_vehicle_calls: Vec::new(),
                entity_coords: BTreeMap::new(),
                missing: BTreeSet::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn ret(&mut self, id: u64, ret: [u64; 4]) {
            self.rets.insert(id, ret);
        }
    }

    impl WorkerBackend for Mock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn wait_ms(&mut self, ms: u32) {
            self.waits.push(ms);
        }

        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            let mut bytes = Vec::with_capacity(out.len());
            for i in 0..out.len() {
                let Some(b) = self.mem.get(&addr.wrapping_add(i as u64)) else {
                    return false;
                };
                bytes.push(*b);
            }
            out.copy_from_slice(&bytes);
            true
        }

        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            if self.missing.contains(&id) {
                return None;
            }
            if id == GET_ENTITY_COORDS && args.len() >= 2 {
                if let Some(p) = self.entity_coords.get(&(args[0], args[1])) {
                    let xy = (p[0].to_bits() as u64) | ((p[1].to_bits() as u64) << 32);
                    return Some([xy, p[2].to_bits() as u64, 0, 0]);
                }
            }
            Some(self.rets.get(&id).copied().unwrap_or([0; 4]))
        }

        fn invoke_rva_u32(&mut self, rva: u32, arg: u32) -> u64 {
            self.rva_parts.get(&(rva, arg)).copied().unwrap_or(0)
        }

        fn resolve_raw(&mut self, entity: Entity) -> u64 {
            self.resolved.get(&(entity.a, entity.b)).copied().unwrap_or(0)
        }

        fn model_info_of(&mut self, _index: u32) -> u64 {
            0
        }

        fn guarded_remove(&mut self, _manager: u64, _object: u64) -> bool {
            true
        }

        fn spawn_object(&mut self, model: u64, pos: [f32; 3]) -> Option<Entity> {
            self.spawn_objects.push((model, pos));
            self.spawn_result
        }

        fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity> {
            self.spawn_ped_calls.push((model, pos, heading));
            self.spawn_ped_result
        }

        fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity> {
            self.spawn_vehicle_calls.push((model, pos, heading));
            self.spawn_vehicle_result
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn notice(&mut self, strong: &str, rest: &str, colour: u32) {
            self.notices.push((strong.to_string(), rest.to_string(), colour));
        }
    }

    fn make_ready_guard(mock: &mut Mock) {
        for (rva, head, _) in PED_PARTS {
            mock.put(mock.base.wrapping_add(u64::from(rva)), &head);
        }
        mock.resolved.insert((0xAA, 0xBB), 0x2000);
        let mut id = 0x0006_0123u32.to_le_bytes().to_vec();
        id.extend_from_slice(&[]);
        mock.put(0x2000 + 0x9C, &id);
        for (i, (rva, _, _)) in PED_PARTS.iter().enumerate() {
            mock.rva_parts.insert((*rva, 0x0006_0123), if i == 5 { 0 } else { 1 });
        }
    }

    #[test]
    fn intern_is_stable_and_rejects_invalid_entities() {
        let mut intern = Intern::default();
        assert_eq!(intern.key(Entity::default()), 0);
        let a = intern.key(Entity { a: 10, b: 20 });
        assert_eq!(a, 1);
        assert_eq!(intern.key(Entity { a: 10, b: 20 }), a);
        let b = intern.key(Entity { a: 30, b: 40 });
        assert_eq!(b, 2);
        assert_eq!(intern.entity(a), Entity { a: 10, b: 20 });
        assert_eq!(intern.entity(99), Entity::default());
    }

    #[test]
    fn config_parsers_match_the_ini_values() {
        assert_eq!(parse_pending_mode("0"), 0);
        assert_eq!(parse_pending_mode("watch"), 2);
        assert_eq!(parse_pending_mode("1"), 1);
        assert_eq!(parse_pending_mode(""), 1);
        assert_eq!(parse_pending_mode("2"), 1);
        assert!(!parse_ped_guard("0"));
        assert!(parse_ped_guard("1"));
        assert!(parse_ped_guard(""));
    }

    #[test]
    fn ped_guard_init_logs_off_when_disabled_or_image_mismatched() {
        let mut state = WorkerHostState::default();
        state.ped_guard_on = false;
        let mut backend = Mock::new();
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            host.ped_guard_init_once(1);
            host.ped_guard_init_once(1);
        }
        assert_eq!(state.ped_guard, 0);
        assert_eq!(backend.logs, vec!["ped guard: off (ped_guard=0)"]);

        let mut state = WorkerHostState::default();
        let mut backend = Mock::new();
        backend.base = 0;
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            host.ped_guard_init_once(1);
        }
        assert_eq!(state.ped_guard, 0);
        assert_eq!(backend.logs, vec!["ped guard: off (no game image)"]);

        let mut state = WorkerHostState::default();
        let mut backend = Mock::new();
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            host.ped_guard_init_once(1);
        }
        assert_eq!(state.ped_guard, 0);
        assert_eq!(
            backend.logs,
            vec!["ped guard: off: the tasks lookup at +0x4DA10F0 is not what the dump has (??)"]
        );
    }

    #[test]
    fn ped_guard_init_checks_own_ped_id_and_all_parts() {
        let mut state = WorkerHostState::default();
        let key = state.intern.key(Entity { a: 0xAA, b: 0xBB });
        let mut backend = Mock::new();
        make_ready_guard(&mut backend);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            host.ped_guard_init_once(key);
            assert_eq!(host.ped_orders_check(key), Ok(()));
        }
        assert_eq!(state.ped_guard, 1);
        let expected = "ped guard: on (6 lookups match the dump; our ped id 0x00060123: tasks yes clear tasks yes give task yes give task 2 yes damage yes clothes NO)";
        assert_eq!(backend.logs, vec![expected]);

        let mut state = WorkerHostState::default();
        let key = state.intern.key(Entity { a: 0xAA, b: 0xBB });
        let mut backend = Mock::new();
        make_ready_guard(&mut backend);
        backend.rva_parts.insert((PED_PARTS[2].0, 0x0006_0123), 0);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            host.ped_guard_init_once(key);
        }
        assert_eq!(state.ped_guard, 0);
        assert_eq!(
            backend.logs,
            vec!["ped guard: off: our own ped has no give task part (id 0x00060123)"]
        );
    }

    #[test]
    fn ped_orders_check_reports_each_refusal_reason() {
        let mut state = WorkerHostState::default();
        state.ped_guard = 1;
        let key = state.intern.key(Entity { a: 0xAA, b: 0xBB });
        let mut backend = Mock::new();
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            assert_eq!(host.ped_orders_check(key), Err("it does not resolve"));
        }
        backend.resolved.insert((0xAA, 0xBB), 0x2000);
        backend.put(0x209C, &0x1234u32.to_le_bytes());
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            assert_eq!(host.ped_orders_check(key), Err("its id is no ped id"));
        }
        let id = 0x0006_0123u32.to_le_bytes();
        backend.put(0x209C, &id);
        backend.rva_parts.insert((PED_PARTS[0].0, 0x0006_0123), 1);
        backend.rva_parts.insert((PED_PARTS[1].0, 0x0006_0123), 1);
        backend.rva_parts.insert((PED_PARTS[2].0, 0x0006_0123), 0);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            assert_eq!(host.ped_orders_check(key), Err("give task"));
        }
        state.ped_guard = 0;
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            assert_eq!(host.ped_orders_check(999), Ok(()));
        }
    }

    #[test]
    fn worker_host_adapts_model_and_entity_natives() {
        let mut state = WorkerHostState::default();
        let key = state.intern.key(Entity { a: 0x11, b: 0x22 });
        let mut backend = Mock::new();
        backend.now = 5555;
        backend.ret(GET_ENTITY_COORDS, [((2.5f32).to_bits() as u64) | ((3.5f32).to_bits() as u64) << 32, (4.5f32).to_bits() as u64, 0, 0]);
        backend.ret(GET_ENTITY_HEADING, [((1.25f32).to_bits()) as u64, 0, 0, 0]);
        backend.ret(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        backend.ret(IS_MODEL_A_VEHICLE, [1, 0, 0, 0]);
        backend.ret(HAS_MODEL_LOADED, [1, 0, 0, 0]);
        backend.ret(REQUEST_MODEL, [1, 0, 0, 0]);
        backend.ret(IS_MODEL_VALID, [1, 0, 0, 0]);
        backend.ret(IS_MODEL_A_PED, [1, 0, 0, 0]);
        backend.spawn_result = Some(Entity { a: 0x55, b: 0x66 });
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            assert_eq!(script_jobs::Host::entity_coords(&mut host, key), [2.5, 3.5, 4.5]);
            assert_eq!(script_jobs::Host::entity_heading(&mut host, key), 1.25);
            assert!(spawn_flow::Host::does_entity_exist(&mut host, key));
            assert!(script_jobs::Host::is_model_a_vehicle(&mut host, 7));
            assert_eq!(script_jobs::Host::ped_model_ok(&mut host, 7), Some(true));
            let obj = props::Host::guarded_spawn_object(&mut host, 7, [1.0, 2.0, 3.0]).unwrap();
            assert_eq!(state.intern.entity(obj), Entity { a: 0x55, b: 0x66 });
        }
        let calls = backend.calls;
        assert_eq!(calls[0], (GET_ENTITY_COORDS, vec![0x11, 0x22, 0]));
        assert_eq!(calls[1], (GET_ENTITY_HEADING, vec![0x11, 0x22]));
        assert!(calls.iter().any(|c| *c == (IS_MODEL_A_PED, vec![7])));
        assert_eq!(backend.spawn_objects, vec![(7, [1.0, 2.0, 3.0])]);
    }

    #[test]
    fn worker_host_spawns_objects_through_the_runtime_prop_step() {
        let mut state = WorkerHostState::default();
        let mut backend = Mock::new();
        backend.spawn_result = Some(Entity { a: 0x77, b: 0x88 });
        backend.ret(IS_MODEL_VALID, [1, 0, 0, 0]);
        backend.ret(HAS_MODEL_LOADED, [1, 0, 0, 0]);
        let ticket = props::ask_script_prop(&mut state.worker.props, 0x1234, 1.0, 2.0, 3.0, true, false);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            props::script_prop_step(&mut host, &mut state.worker.props);
        }
        let mut out = 0u64;
        assert_eq!(props::script_prop_result(&mut state.worker.props, ticket, &mut out), 1);
        assert_eq!(state.intern.entity(out), Entity { a: 0x77, b: 0x88 });
        assert!(backend
            .logs
            .iter()
            .any(|l| l.starts_with(&format!("script prop {}: 0x{:016X} made in", ticket, 0x1234u64))));
    }

    #[test]
    fn open_doors_logs_lock_status_and_reports_refusals() {
        let mut state = WorkerHostState::default();
        let key = state.intern.key(Entity { a: 0x31, b: 0x32 });
        let mut backend = Mock::new();
        backend.ret(GET_VEHICLE_DOOR_LOCK_STATUS, [2, 0, 0, 0]);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            host.open_doors(key, "car command");
        }
        let calls = &backend.calls;
        assert_eq!(calls[0], (GET_VEHICLE_DOOR_LOCK_STATUS, vec![0x31, 0x32]));
        assert_eq!(calls[1], (SET_VEHICLE_DOORS_LOCKED, vec![0x31, 0x32, 1]));
        assert_eq!(calls[2], (SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS, vec![0x31, 0x32, 0]));
        assert_eq!(calls[3], (GET_VEHICLE_DOOR_LOCK_STATUS, vec![0x31, 0x32]));
        assert_eq!(backend.logs, vec!["car command: doors lock status 2 -> 2 (1: unlocked)"]);

        let mut backend = Mock::new();
        backend.missing.insert(SET_VEHICLE_DOORS_LOCKED);
        backend.ret(GET_VEHICLE_DOOR_LOCK_STATUS, [1, 0, 0, 0]);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            host.open_doors(key, "script car 1");
        }
        assert_eq!(backend.logs, vec!["script car 1: opening its doors failed (guarded)"]);

        let mut backend = Mock::new();
        backend.missing.insert(GET_VEHICLE_DOOR_LOCK_STATUS);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            host.open_doors(key, "copy");
        }
        assert_eq!(backend.logs, vec!["copy: doors lock status -1 (not read) -> -1 (1: unlocked)"]);
    }

    #[test]
    fn env_job_providers_bridge_tickets_and_entity_keys() {
        let res = "test-res-worker-roundtrip";
        let ticket = env_ask_vehicle(res, 0x1234, 1.0, 2.0, 3.0, 0.5);
        assert!(ticket > 0);
        let key = with_host(|_, state| {
            let state = unsafe { &mut *state };
            assert!(state.worker.jobs.vehicle_jobs.wanted(ticket));
            let key = state.intern.key(Entity { a: 0x101, b: 0x202 });
            assert!(state.worker.jobs.vehicle_jobs.complete(ticket, key, 50));
            key
        });
        let mut out = 0u64;
        assert_eq!(env_vehicle_result(res, ticket, &mut out, false), 1);
        assert_eq!(out, key);
        let env = entity_of(out);
        assert_eq!((env.a, env.b), (0x101, 0x202));
        assert_eq!(key_of(env), key);
        let mut queued = 0u64;
        assert_eq!(env_vehicle_result(res, ticket + 999, &mut queued, false), -1);
        assert_eq!(queued, 0);
        assert_eq!(env_vehicle_result(res, ticket, &mut out, true), 1);
        assert_eq!(out, key);
        assert_eq!(env_vehicle_result(res, ticket, &mut out, true), -1);
        let peds = env_ask_ped("test-res-worker-ped", 0x222, 0.0, 0.0, 0.0, 1.0);
        assert!(peds > 0);
        env_peds_resource_stopped("test-res-worker-ped");
        env_vehicle_jobs_resource_stopped(res);
    }

    #[test]
    fn env_prop_and_model_providers_track_state() {
        let ticket = env_ask_object(0x4321, 1.0, 2.0, 3.0, false, false);
        assert!(ticket > 0);
        let mut out = 0u64;
        assert_eq!(env_object_result(ticket, &mut out), 0);
        assert_eq!(out, 0);
        assert_eq!(env_object_result(ticket + 5000, &mut out), -1);
        assert_eq!(env_attached(&Attach::default()), ());
        let model = env_ask_player_model(0x55);
        assert_eq!(env_player_model_state(), model);
    }

    #[test]
    fn sync_remote_world_copies_player_metadata() {
        let mut world = vimp_client::world::RemoteWorld::new(5000);
        world.set_entity(9, 9, vimp_client::wire::ENTITY_PLAYER, 10);
        world.apply_node(9, vimp_client::wire::NODE_IDENTITY, 1, b"Ben", 11);
        sync_remote_world(42, &world, 1000);
        let state = unsafe { &mut *worker().get() };
        assert_eq!(state.world.my_id, 42);
        assert_eq!(state.world.remotes.len(), 1);
        assert_eq!(state.remote_names.get(&9).map(String::as_str), Some("Ben"));
        let rm = state.world.remotes.get(&9).unwrap();
        assert_eq!((rm.kind, rm.ped, rm.spawned, rm.left), (vimp_client::wire::ENTITY_PLAYER, 0, false, false));
        assert_eq!(state.world.net_owner.get(&9).copied(), Some(9));
        assert_eq!(net_owner(9), Some(9));
        assert_eq!(world_my_id(), 42);
        state.world.traffic.insert(
            77,
            script_world::NetEntity {
                entity: 500,
                net: 77,
            },
        );
        assert_eq!(shared_vehicle_net(500), Some(77));
        assert_eq!(shared_vehicle_net(501), None);
        state.world.traffic.clear();
        let remotes = env_remotes();
        assert_eq!(
            remotes,
            vec![vimp_client::scripts::env::Remote {
                id: 9,
                name: "Ben".into(),
                ped: EnvEntity::default(),
            }]
        );
        sync_remote_world(-1, &vimp_client::world::RemoteWorld::new(5000), 2000);
        assert!(state.world.remotes.is_empty());
        assert!(state.world.net_owner.is_empty());
        assert_eq!(state.world.my_id, -1);
        assert_eq!(world_my_id(), 0);
        assert_eq!(net_owner(9), None);
        assert!(state.remote_names.is_empty());
        assert!(state.remote_dead.is_empty());
        assert!(state.remote_weapon.is_empty());
        assert!(state.remote_aim.is_empty());
    }
    #[test]
    fn worker_entries_are_script_mains() {
        let spawn: ScriptMain = spawn_worker_main_entry();
        let map: ScriptMain = map_worker_main_entry();
        assert_ne!(spawn as usize, map as usize);
    }

    fn spawnable_remote(
        kind: u8,
        owner: u16,
        name: &str,
        model: u64,
        pos: [f32; 3],
    ) -> spawn_try::TryRemote {
        let mut rm = spawn_try::TryRemote::default();
        rm.name = name.to_string();
        rm.spawn.kind = kind;
        rm.spawn.owner = owner;
        rm.spawn.first_seen = 10;
        rm.spawn.have_info = true;
        rm.spawn.model = model;
        rm.spawn.state = spawn_try::TryRemote::label(name);
        rm.spawn.state.vehicle = kind == wire::ENTITY_VEHICLE;
        rm.spawn.timing.net = owner;
        rm.spawn.timing.owner = owner;
        rm.spawn.timing.kind = kind;
        rm.spawn.timing.samples.push_back((
            100,
            wire::Pose {
                pos,
                heading: 0.0,
                vel: [0.0; 3],
                flags: 0,
                rot: [0.0; 2],
                has_spin: false,
                spin: [0.0; 3],
            },
        ));
        if kind == wire::ENTITY_PLAYER {
            rm.spawn.player_spawn.begin(1);
            rm.spawn.player_spawn.new_appearance();
        }
        rm
    }

    fn pose(pos: [f32; 3], heading: f32) -> vimp_proto::Pose {
        vimp_proto::Pose {
            pos,
            heading,
            vel: [0.0; 3],
            flags: 0,
            rot: [0.0; 2],
            spin: None,
        }
    }

    #[test]
    fn try_config_from_settings_matches_defaults() {
        let settings = vimp_client::client_settings::Settings::default();
        let cfg = try_config_from_settings(&settings);
        assert_eq!(cfg.model, vimp_client::client_settings::K_DEFAULT_MODEL);
        assert_eq!(cfg.timing.mirror_delay_ms, 1500);
        assert!(cfg.timing.adaptive_delay);
        assert_eq!(cfg.timing.delay_ms, 70);
        assert!(cfg.timing.ahead_cap);
        assert!(cfg.timing.motion_timeline);
        assert_eq!(cfg.timing.car_predict_ms, 300);
        assert_eq!(cfg.timing.ped_run_on_ms, 150);
        assert_eq!(cfg.timing.straight_turn_deg, 8.0);
        assert!(cfg.timing.run_horizon);
        let d = jitter::Params::default();
        assert_eq!(cfg.params.min_ms, 70);
        assert_eq!(cfg.params.max_ms, 400);
        assert_eq!(cfg.params.stall_ms, 150);
        assert_eq!(cfg.params.interval_ms, 33);
        assert_eq!(cfg.params.margin_ms, d.margin_ms);
        assert_eq!(cfg.params.pct, d.pct);
        assert_eq!(cfg.params.window, d.window);
        assert_eq!(cfg.params.rise_rate, d.rise_rate);
        assert_eq!(cfg.params.fall_rate, d.fall_rate);
    }

    #[test]
    fn sync_remote_world_builds_try_remotes_and_appearance_state() {
        let mut state = WorkerHostState::default();
        let mut backend = Mock::new();
        let mut world = vimp_client::world::RemoteWorld::new(5000);
        world.set_entity(9, 9, wire::ENTITY_PLAYER, 100);
        world.apply_node(9, wire::NODE_IDENTITY, 1, b"Ben", 100);
        world.apply_node(9, wire::NODE_APPEARANCE, 1, &0x1234u64.to_le_bytes(), 100);
        world.apply_node(9, wire::NODE_HEALTH, 1, &vimp_proto::health(35, true), 100);
        let mut weapon_data = 0xABCDu64.to_le_bytes().to_vec();
        weapon_data.push(1);
        for value in [1.5f32, 2.5, 3.5] {
            weapon_data.extend_from_slice(&value.to_le_bytes());
        }
        world.apply_node(9, wire::NODE_WEAPON, 1, &weapon_data, 100);
        assert!(world.apply_event(9, wire::EVENT_SHOOT, &vimp_proto::shot([7.0, 8.0, 9.0]), 250));
        assert!(world.apply_legacy_pose(9, 100, pose([1.0, 2.0, 3.0], 0.5), 200));
        assert!(world.apply_legacy_pose(9, 133, pose([4.0, 5.0, 6.0], 0.75), 233));
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            sync_remote_world_with(&mut host, 42, &world, 1000);
        }
        assert_eq!(
            backend.logs,
            vec![
                "entity 9: kind 1, owner 9".to_string(),
                "entity 9 (Ben): model 0x0000000000001234".to_string()
            ]
        );
        let rm = state.remotes.get(&9).unwrap();
        assert_eq!(rm.name, "Ben");
        assert_eq!(rm.spawn.first_seen, 1000);
        assert_eq!((rm.spawn.kind, rm.spawn.owner), (wire::ENTITY_PLAYER, 9));
        assert!(rm.spawn.have_info);
        assert_eq!(rm.spawn.model, 0x1234);
        assert_eq!(rm.spawn.spawned_model, 0);
        assert_eq!(rm.spawn.player_spawn.occurrence, 1);
        assert_eq!(rm.spawn.player_spawn.appearance, 1);
        assert_eq!(rm.spawn.timing.samples.len(), 2);
        assert_eq!(rm.spawn.timing.samples[0].1.pos, [1.0, 2.0, 3.0]);
        assert_eq!(rm.spawn.timing.samples[1].1.pos, [4.0, 5.0, 6.0]);
        assert_eq!(state.remote_names.get(&9).map(String::as_str), Some("Ben"));
        assert_eq!(state.remote_dead.get(&9).copied(), Some(true));
        assert_eq!(state.remote_weapon.get(&9).copied(), Some(0xABCD));
        assert_eq!(
            state.remote_aim.get(&9),
            Some(&RemoteAim {
                aiming: true,
                aim_at: [1.5, 2.5, 3.5],
                aim_at_when: 100,
                aim_prev: [0.0; 3],
                aim_prev_when: 0,
                shot_at: [7.0, 8.0, 9.0],
                shot_at_when: 250,
            })
        );
        assert_eq!(state.world.net_owner.get(&9).copied(), Some(9));
        assert_eq!(state.world.remotes.get(&9).unwrap().kind, wire::ENTITY_PLAYER);
        assert!(!state.world.remotes.get(&9).unwrap().spawned);

        backend.logs.clear();
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            sync_remote_world_with(&mut host, 42, &world, 1500);
        }
        assert!(backend.logs.is_empty());
        assert_eq!(state.remotes.get(&9).unwrap().spawn.timing.samples.len(), 2);

        world.apply_node(9, wire::NODE_APPEARANCE, 2, &0x5678u64.to_le_bytes(), 1600);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            sync_remote_world_with(&mut host, 42, &world, 1600);
        }
        assert_eq!(
            backend.logs,
            vec!["entity 9 (Ben): model 0x0000000000005678".to_string()]
        );
        let rm = state.remotes.get(&9).unwrap();
        assert_eq!(rm.spawn.model, 0x5678);
        assert_eq!(rm.spawn.player_spawn.appearance, 2);
        assert_eq!(rm.spawn.next_spawn_try, 1600);

        backend.logs.clear();
        let empty = vimp_client::world::RemoteWorld::new(5000);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            sync_remote_world_with(&mut host, 42, &empty, 2000);
            sync_remote_world_with(&mut host, 42, &empty, 2500);
        }
        assert_eq!(
            backend.logs,
            vec!["entity 9 (Ben) gone".to_string()]
        );
        assert!(state.remotes.get(&9).unwrap().spawn.left);
        assert!(state.world.remotes.get(&9).unwrap().left);

        backend.logs.clear();
        let mut back = vimp_client::world::RemoteWorld::new(5000);
        back.set_entity(9, 9, wire::ENTITY_PLAYER, 2600);
        back.apply_node(9, wire::NODE_IDENTITY, 1, b"Ben", 2600);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            sync_remote_world_with(&mut host, 42, &back, 2600);
        }
        assert_eq!(
            backend.logs,
            vec!["entity 9: kind 1, owner 9".to_string()]
        );
        let rm = state.remotes.get(&9).unwrap();
        assert_eq!(rm.name, "Ben");
        assert!(!rm.spawn.left);
        assert!(!rm.spawn.spawned);
        assert_eq!(rm.spawn.first_seen, 2600);
        assert_eq!(rm.spawn.model, 0);
        assert!(!rm.spawn.have_info);
        assert_eq!(rm.spawn.player_spawn.occurrence, 2);
        assert_eq!(rm.spawn.player_spawn.appearance, 0);
        assert_eq!(rm.spawn.timing.samples.len(), 0);
    }

    #[test]
    fn sync_remote_world_replaces_spawned_copy_on_model_change() {
        let mut state = WorkerHostState::default();
        let mut backend = Mock::new();
        backend.ret(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        let ped_key = state.intern.key(Entity { a: 0x11, b: 0x22 });
        let mut rm = spawn_try::TryRemote::default();
        rm.name = "Bob".to_string();
        rm.spawn.kind = wire::ENTITY_PLAYER;
        rm.spawn.owner = 9;
        rm.spawn.first_seen = 100;
        rm.spawn.spawned = true;
        rm.spawn.ped = ped_key;
        rm.spawn.model = 0x55;
        rm.spawn.spawned_model = 0x55;
        rm.spawn.have_info = true;
        rm.spawn.spawn_fails = 3;
        rm.spawn.state = spawn_try::TryRemote::label("Bob");
        rm.spawn.player_spawn.begin(1);
        rm.spawn.player_spawn.new_appearance();
        rm.spawn.player_spawn.new_appearance();
        state.remotes.insert(9, rm);
        state.player_occurrences = 1;
        let mut world = vimp_client::world::RemoteWorld::new(5000);
        world.set_entity(9, 9, wire::ENTITY_PLAYER, 2000);
        world.apply_node(9, wire::NODE_IDENTITY, 1, b"Bob", 2000);
        world.apply_node(9, wire::NODE_APPEARANCE, 1, &0x7777u64.to_le_bytes(), 2000);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            sync_remote_world_with(&mut host, 42, &world, 3000);
        }
        assert_eq!(
            backend.logs,
            vec![
                "entity 9 (Bob): model 0x0000000000007777".to_string(),
                "player copy: disappearance not confirmed (scope=1)".to_string()
            ]
        );
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_ENTITY_AS_MISSION_ENTITY && args.as_slice() == [0x11, 0x22, 1, 1]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == DELETE_PED && args.as_slice() == [0x11, 0x22]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == DELETE_ENTITY && args.as_slice() == [0x11, 0x22]));
        let rm = state.remotes.get(&9).unwrap();
        assert!(!rm.spawn.spawned);
        assert_eq!(rm.spawn.ped, 0);
        assert_eq!(rm.spawn.spawned_model, 0x55);
        assert_eq!(rm.spawn.model, 0x7777);
        assert_eq!(rm.spawn.player_spawn.appearance, 3);
        assert_eq!(rm.spawn.spawn_fails, 0);
        assert_eq!(rm.spawn.next_spawn_try, 3000);
        let wr = state.world.remotes.get(&9).unwrap();
        assert!(!wr.spawned);
        assert_eq!(wr.ped, 0);
    }

    #[test]
    fn remotes_tick_spawns_nearest_copy_and_writes_back_world() {
        let mut state = WorkerHostState::default();
        let mut backend = Mock::new();
        backend.now = 5000;
        backend.ret(PLAYER_PED_ID, [0xAA, 0xBB, 0, 0]);
        backend.entity_coords.insert((0xAA, 0xBB), [0.0, 0.0, 0.0]);
        backend.entity_coords.insert((0x111, 0x222), [1.0, 0.0, 0.0]);
        backend.ret(HAS_MODEL_LOADED, [1, 0, 0, 0]);
        backend.ret(REQUEST_MODEL, [1, 0, 0, 0]);
        backend.ret(IS_ENTITY_VISIBLE, [1, 0, 0, 0]);
        backend.ret(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        backend.spawn_ped_result = Some(Entity { a: 0x111, b: 0x222 });
        state.remotes.insert(
            7,
            spawnable_remote(wire::ENTITY_PLAYER, 7, "Far", 0x55, [100.0, 0.0, 0.0]),
        );
        state.remotes.insert(
            8,
            spawnable_remote(wire::ENTITY_PLAYER, 8, "Near", 0x55, [1.0, 0.0, 0.0]),
        );
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            remotes_tick(&mut host, 5000);
        }
        assert_eq!(state.remotes.get(&8).unwrap().spawn.state.state, "creating");
        assert_eq!(state.remotes.get(&7).unwrap().spawn.state.state, "");
        assert_eq!(state.try_flow.spawn.job.state, 1);
        assert_eq!(state.try_flow.spawn.job.id, 8);
        assert!(backend.spawn_ped_calls.is_empty());
        assert!(backend
            .logs
            .iter()
            .any(|l| l == "entity 8 (Near):  -> creating"));

        backend.logs.clear();
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            spawn_flow::spawn_job_step(&mut host, &mut state.try_flow.spawn);
        }
        assert_eq!(state.try_flow.spawn.job.state, 3);
        assert_eq!(backend.spawn_ped_calls.len(), 1);
        assert_eq!(backend.spawn_ped_calls[0].0, 0x55);
        assert_eq!(backend.spawn_ped_calls[0].1, [1.0, 0.0, 0.0]);
        assert_eq!(backend.spawn_ped_calls[0].2, 0.0);
        assert_eq!(state.intern.entity(state.try_flow.spawn.job.out), Entity { a: 0x111, b: 0x222 });

        backend.logs.clear();
        backend.calls.clear();
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            remotes_tick(&mut host, 5100);
        }
        let key = state.remotes.get(&8).unwrap().spawn.ped;
        assert_ne!(key, 0);
        assert_eq!(state.intern.entity(key), Entity { a: 0x111, b: 0x222 });
        {
            let rm = state.remotes.get(&8).unwrap();
            assert!(rm.spawn.spawned);
            assert_eq!(rm.spawn.spawned_model, 0x55);
            assert_eq!(rm.spawn.model, 0x55);
            assert_eq!(rm.spawn.state.state, "made");
            assert_eq!(rm.spawn.state.name, "Near");
        }
        assert_eq!(state.remotes.get(&7).unwrap().spawn.state.state, "");
        assert!(!state.remotes.get(&7).unwrap().spawn.spawned);
        assert_eq!(
            state.world.remotes.get(&8).unwrap(),
            &script_world::WorldRemote {
                ped: key,
                kind: wire::ENTITY_PLAYER,
                spawned: true,
                left: false,
            }
        );
        assert!(backend.logs.iter().any(|l| l == "entity 8 (Near): creating -> made"));
        assert!(backend.logs.iter().any(|l| l == "player 8: accepted spawn (scope=1 appearance=1 life=0)"));
        assert!(backend.logs.iter().any(|l| {
            l == "player 8 (Near): ped 0x0000000000000055 created in 0 ms at 1.0 0.0 0.0 (asked 1.0 0.0 0.0), visible 1"
        }));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_ENTITY_AS_MISSION_ENTITY && args.as_slice() == [0x111, 0x222, 1, 1]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_ENTITY_INVINCIBLE && args.as_slice() == [0x111, 0x222, 1]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_BLOCKING_OF_NON_TEMPORARY_EVENTS && args.as_slice() == [0x111, 0x222, 1]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_PED_CAN_RAGDOLL && args.as_slice() == [0x111, 0x222, 0]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT && args.as_slice() == [0x111, 0x222, 0]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_ENTITY_VISIBLE && args.as_slice() == [0x111, 0x222, 1]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_ENTITY_ALPHA && args.as_slice() == [0x111, 0x222, 255, 0]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == IS_ENTITY_VISIBLE && args.as_slice() == [0x111, 0x222]));
    }

    #[test]
    fn spawn_order_skips_vehicles_at_car_copies_max() {
        let mut state = WorkerHostState::default();
        state.car_copies_max = 1;
        let mut backend = Mock::new();
        backend.ret(PLAYER_PED_ID, [0xAA, 0xBB, 0, 0]);
        backend.entity_coords.insert((0xAA, 0xBB), [0.0, 0.0, 0.0]);
        let ped_key = state.intern.key(Entity { a: 0x31, b: 0x32 });
        let mut kept = spawnable_remote(wire::ENTITY_VEHICLE, 3, "Kept", 0x33, [5.0, 0.0, 0.0]);
        kept.spawn.spawned = true;
        kept.spawn.ped = ped_key;
        kept.spawn.spawned_model = 0x33;
        state.remotes.insert(3, kept);
        state.remotes.insert(
            4,
            spawnable_remote(wire::ENTITY_VEHICLE, 4, "Pending", 0x44, [2.0, 0.0, 0.0]),
        );
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            remotes_tick(&mut host, 5000);
        }
        assert_eq!(state.remotes.get(&4).unwrap().spawn.state.state, "");
        assert!(!state.remotes.get(&4).unwrap().spawn.spawned);
        assert!(state.remotes.get(&3).unwrap().spawn.spawned);
        assert!(backend.spawn_vehicle_calls.is_empty());
        assert!(backend.spawn_ped_calls.is_empty());
        assert!(backend.logs.is_empty());
    }

    #[test]
    fn remotes_tick_spawns_vehicle_via_spawn_vehicle_backend() {
        let mut state = WorkerHostState::default();
        state.pending_mode = 0;
        state.car_copies_max = 1;
        let mut backend = Mock::new();
        backend.now = 5000;
        backend.ret(PLAYER_PED_ID, [0xAA, 0xBB, 0, 0]);
        backend.entity_coords.insert((0xAA, 0xBB), [100.0, 0.0, 0.0]);
        backend.entity_coords.insert((0x51, 0x52), [2.0, 0.0, 0.0]);
        backend.ret(HAS_MODEL_LOADED, [1, 0, 0, 0]);
        backend.ret(REQUEST_MODEL, [1, 0, 0, 0]);
        backend.ret(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        backend.spawn_vehicle_result = Some(Entity { a: 0x51, b: 0x52 });
        state.remotes.insert(
            4,
            spawnable_remote(wire::ENTITY_VEHICLE, 4, "Pending", 0x44, [2.0, 0.0, 0.0]),
        );
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            remotes_tick(&mut host, 5000);
        }
        {
            let rm = state.remotes.get(&4).unwrap();
            assert_eq!(rm.spawn.state.state, "creating (try 1)");
            assert_eq!(rm.spawn.spawn_tries, 1);
        }
        assert_eq!(state.try_flow.spawn.job.state, 1);
        assert!(state.try_flow.spawn.job.vehicle);
        assert_eq!(state.try_flow.spawn.job.model, 0x44);
        assert_eq!(state.try_flow.spawn.job.pos, [2.0, 0.0, 0.0]);
        assert!(backend
            .logs
            .iter()
            .any(|l| l == "entity 4 (car):  -> creating (try 1)"));

        backend.logs.clear();
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            spawn_flow::spawn_job_step(&mut host, &mut state.try_flow.spawn);
        }
        assert_eq!(state.try_flow.spawn.job.state, 3);
        assert_eq!(
            backend.spawn_vehicle_calls,
            vec![(0x44, [2.0, 0.0, 0.0], 0.0)]
        );

        backend.logs.clear();
        backend.calls.clear();
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            remotes_tick(&mut host, 5100);
        }
        let key = state.remotes.get(&4).unwrap().spawn.ped;
        assert_ne!(key, 0);
        assert_eq!(state.intern.entity(key), Entity { a: 0x51, b: 0x52 });
        {
            let rm = state.remotes.get(&4).unwrap();
            assert!(rm.spawn.spawned);
            assert_eq!(rm.spawn.spawned_model, 0x44);
            assert_eq!(rm.spawn.state.state, "made");
            assert_eq!(rm.spawn.state.name, "Pending");
            assert_eq!(rm.spawn.spawn_fails, 0);
        }
        assert!(state.world.remotes.get(&4).unwrap().spawned);
        assert_eq!(
            state.world.remotes.get(&4).unwrap().ped,
            key
        );
        assert!(backend
            .logs
            .iter()
            .any(|l| l == "entity 4 (car): creating (try 1) -> made"));
        assert!(backend
            .logs
            .iter()
            .any(|l| l == "vehicle 4 (owner 4): 0x0000000000000044 created in 0 ms"));
        assert!(backend.logs.iter().any(|l| l == "vehicle 4: doors lock status 0 -> 0 (1: unlocked)"));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_ENTITY_AS_MISSION_ENTITY && args.as_slice() == [0x51, 0x52, 1, 1]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_ENTITY_INVINCIBLE && args.as_slice() == [0x51, 0x52, 1]));
        assert!(backend
            .calls
            .iter()
            .any(|(id, args)| *id == SET_VEHICLE_ENGINE_ON && args.as_slice() == [0x51, 0x52, 1, 1, 0]));
    }

    #[test]
    fn spawn_try_host_gates_ped_copies_until_npcsync() {
        let mut state = WorkerHostState::default();
        let mut backend = Mock::new();
        backend.ret(PLAYER_PED_ID, [0xAA, 0xBB, 0, 0]);
        backend.entity_coords.insert((0xAA, 0xBB), [0.0, 0.0, 0.0]);
        backend.ret(HAS_MODEL_LOADED, [1, 0, 0, 0]);
        backend.ret(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        state.remotes.insert(
            5,
            spawnable_remote(wire::ENTITY_PED, 5, "Npc", 0x66, [1.0, 0.0, 0.0]),
        );
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            remotes_tick(&mut host, 5000);
            let rm = state.remotes.get(&5).unwrap().clone();
            assert!(!spawn_try::Host::npc_may_make(&mut host, 5, &rm));
            assert_eq!(spawn_try::Host::npc_adopt_ambient(&mut host, 5, &rm), None);
        }
        assert_eq!(state.remotes.get(&5).unwrap().spawn.state.state, "");
        assert!(!state.remotes.get(&5).unwrap().spawn.spawned);
        assert_eq!(state.try_flow.spawn.job.state, 0);
        assert!(backend.spawn_ped_calls.is_empty());
        assert!(backend.logs.is_empty());
    }

    #[test]
    fn spot_taken_reports_player_own_car_and_remote_copy() {
        let mut state = WorkerHostState::default();
        let mut backend = Mock::new();
        backend.ret(PLAYER_PED_ID, [0xA, 0xB, 0, 0]);
        backend.entity_coords.insert((0xA, 0xB), [0.0, 0.0, 0.0]);
        backend.ret(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        let mv = state.intern.key(Entity { a: 0x20, b: 0x21 });
        state.world.my_vehicles.insert(
            50,
            script_world::NetEntity {
                entity: mv,
                net: 50,
            },
        );
        backend.entity_coords.insert((0x20, 0x21), [10.0, 0.0, 0.0]);
        let ped = state.intern.key(Entity { a: 0x30, b: 0x31 });
        let mut rm = spawn_try::TryRemote::default();
        rm.name = "Car".to_string();
        rm.spawn.kind = wire::ENTITY_VEHICLE;
        rm.spawn.spawned = true;
        rm.spawn.ped = ped;
        state.remotes.insert(9, rm);
        backend.entity_coords.insert((0x30, 0x31), [20.0, 0.0, 0.0]);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            assert_eq!(
                host.spot_taken(99, [2.0, 0.0, 0.0]).as_deref(),
                Some("we stand there")
            );
            assert_eq!(
                host.spot_taken(99, [10.5, 0.0, 0.0]).as_deref(),
                Some("our own car is there")
            );
            assert_eq!(
                host.spot_taken(99, [20.5, 0.0, 0.0]).as_deref(),
                Some("another car is there")
            );
            assert_eq!(host.spot_taken(9, [20.5, 0.0, 0.0]), None);
            assert_eq!(host.spot_taken(99, [50.0, 0.0, 0.0]), None);
        }
        let pkey = state.intern.key(Entity { a: 0x40, b: 0x41 });
        let mut prm = spawn_try::TryRemote::default();
        prm.name = "Pat".to_string();
        prm.spawn.kind = wire::ENTITY_PLAYER;
        prm.spawn.spawned = true;
        prm.spawn.ped = pkey;
        state.remotes.insert(10, prm);
        state.remote_veh_net.insert(10, 77);
        backend.entity_coords.insert((0x40, 0x41), [30.0, 0.0, 0.0]);
        {
            let mut host = WorkerHost::new(&mut state, &mut backend);
            assert_eq!(host.spot_taken(77, [30.5, 0.0, 0.0]), None);
            assert_eq!(
                host.spot_taken(78, [30.5, 0.0, 0.0]).as_deref(),
                Some("a player stands there")
            );
        }
    }
}
