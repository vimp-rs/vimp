use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::Mutex;

use vimp_client::gear;
use vimp_client::gearsync as gs;
use vimp_client::scripts::env::Entity as EnvEntity;

use crate::natives::guard_call;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const IS_PLAYER_FREE_AIMING: u64 = 0xB41E_3162_6C90_6982;
const GET_FINAL_RENDERED_CAM_COORD: u64 = 0x13D4_BE90_ACAD_1FDA;
const GET_FINAL_RENDERED_CAM_ROT: u64 = 0x7A22_D935_9FD9_7A42;
const OBJECT_FROM_REF_RVA: u32 = vimp_client::pendingguard::K_OBJECT_FROM_REF_RVA;

static BODY_WEAPONS: AtomicBool = AtomicBool::new(true);
static BODY_POINTS_ALL: AtomicBool = AtomicBool::new(true);
static POINT_KEY: AtomicI32 = AtomicI32::new(b'B' as i32);
static HELD_ITEM: AtomicU64 = AtomicU64::new(0);

#[repr(C, align(16))]
struct Align16([u8; 32]);

#[repr(C, align(16))]
struct PointBlock([u8; gear::K_POINT_BLOCK]);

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
    fn my_id(&mut self) -> i32;
    fn now_ms(&mut self) -> u64;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn ped_id(&mut self, ped: gs::Ped) -> u32;
    fn resolve_entity(&mut self, ped: gs::Ped) -> u64;
    fn push_node(&mut self, to: u16, node: u8, data: &[u8]);
    fn log(&mut self, line: &str);

    fn body_weapons(&mut self) -> bool {
        true
    }

    fn body_points_all(&mut self) -> bool {
        true
    }

    fn point_key(&mut self) -> i32 {
        0
    }

    fn game_in_front(&mut self) -> bool {
        false
    }

    fn ui_typing(&mut self) -> bool {
        false
    }

    fn menu_open(&mut self) -> bool {
        false
    }

    fn key_down(&mut self, _vk: i32) -> bool {
        false
    }

    fn wsync_on(&mut self) -> bool {
        false
    }

    fn inventory_of(&mut self, _ped_id: u32) -> u64 {
        0
    }

    fn each_item_hashes(&mut self, _inv: u64) -> Option<Vec<u32>> {
        None
    }

    fn weapon_exists(&mut self, _hash: u32) -> bool {
        false
    }

    fn find_item(&mut self, _inv: u64, _hash: u32) -> bool {
        false
    }

    fn add_weapon_item(&mut self, _inv: u64, _hash: u32, _ammo: u32) -> bool {
        false
    }

    fn remotes(&mut self) -> Vec<(u16, gs::Remote)> {
        Vec::new()
    }

    fn native_bool(&mut self, id: u64, args: &[u64]) -> bool {
        self.call_native(id, args).is_some_and(|ret| ret[0] != 0)
    }

    fn player_ped(&mut self) -> gs::Ped {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn ped_exists(&mut self, ped: gs::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(DOES_ENTITY_EXIST, &[a, b])
    }

    fn ped_valid(&mut self, ped: gs::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        cells_valid(a, b)
    }

    fn entity_dead(&mut self, entity: gs::Ped) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_ENTITY_DEAD, &[a, b])
    }

    fn ped_in_any_vehicle(&mut self, ped: gs::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_PED_IN_ANY_VEHICLE, &[a, b, 0, 0, 0])
    }

    fn ped_ragdoll(&mut self, ped: gs::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_PED_RAGDOLL, &[a, b])
    }

    fn model_of(&mut self, ped: gs::Ped) -> u64 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return 0;
        }
        match self.call_native(GET_ENTITY_MODEL, &[a, b]) {
            Some(ret) => ret[0],
            None => 0,
        }
    }

    fn player_index(&mut self) -> i32 {
        match self.call_native(GET_PLAYER_INDEX, &[]) {
            Some(ret) => (ret[0] as u32) as i32,
            None => 0,
        }
    }

    fn is_player_free_aiming(&mut self, player: i32) -> bool {
        self.native_bool(IS_PLAYER_FREE_AIMING, &[player as u32 as u64])
    }

    fn aim_point(&mut self) -> [f32; 3] {
        let Some(cam) = self.call_native(GET_FINAL_RENDERED_CAM_COORD, &[]) else {
            return [f32::NAN, 0.0, 0.0];
        };
        let Some(rot) = self.call_native(GET_FINAL_RENDERED_CAM_ROT, &[2]) else {
            return [f32::NAN, 0.0, 0.0];
        };
        let c = unpack_vec(&cam);
        let r = unpack_vec(&rot);
        let yaw = r[2];
        let pitch = r[0];
        [
            c[0] - yaw.sin() * pitch.cos() * 60.0,
            c[1] + yaw.cos() * pitch.cos() * 60.0,
            c[2] + pitch.sin() * 60.0,
        ]
    }

    fn call_bool_ped(&mut self, hash: u64, ped: gs::Ped) -> i32 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return -1;
        }
        match self.call_native(hash, &[a, b]) {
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

    fn weapon_object(&mut self, ped: gs::Ped) -> Option<u64> {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return None;
        }
        let ret = self.call_native(gear::K_WEAPON_ENTITY, &[a, b, 0])?;
        Some(self.key_of(ret[0], ret[1]))
    }

    fn entity_valid(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        cells_valid(a, b)
    }

    fn light_read(&mut self, entity: u64) -> i32 {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return -1;
        }
        match self.call_native(gear::K_LIGHT_ON, &[a, b]) {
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

    fn light_write(&mut self, entity: u64, on: bool) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(gear::K_SET_LIGHT, &[a, b, u64::from(on)]).is_some()
    }

    fn item_state(&mut self, ped: gs::Ped) -> u32 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return 0;
        }
        match self.call_native(gear::K_ITEM_STATE, &[a, b]) {
            Some(ret) => ret[0] as u32,
            None => 0,
        }
    }

    fn item_running(&mut self, ped: gs::Ped) -> i32 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return -1;
        }
        match self.call_native(gear::K_ITEM_RUNNING, &[a, b, 0]) {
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

    fn set_item_state(&mut self, ped: gs::Ped, state: u32) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(
            gear::K_SET_ITEM_STATE,
            &[
                a,
                b,
                u64::from(state),
                u64::from(gear::K_ITEM_BLEND.to_bits()),
            ],
        )
        .is_some()
    }

    fn guarded_guid_at(&mut self, ped: gs::Ped, point: i32, which: bool) -> Option<bool> {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return None;
        }
        let mut guid = Align16([0u8; 32]);
        let ptr = guid.0.as_mut_ptr() as usize as u64;
        let ret = self.call_native(
            gs::K_GUID_AT_ATTACH_POINT,
            &[a, b, ptr, point as u32 as u64, u64::from(which)],
        )?;
        Some(ret[0] != 0)
    }

    fn show_attach_point(&mut self, ped: gs::Ped, point: i32) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(
            gs::K_SHOW_ATTACH_POINT,
            &[a, b, point as u32 as u64, 1],
        )
        .is_some()
    }

    fn request_dict(&mut self, dict: u32) -> bool {
        self.call_native(gear::K_REQUEST_DICT, &[u64::from(dict)])
            .is_some()
    }

    fn dict_loaded(&mut self, dict: u32) -> bool {
        self.call_native(gear::K_DICT_LOADED, &[u64::from(dict)])
            .is_some_and(|ret| ret[0] != 0)
    }

    fn play_scripted(&mut self, ped: gs::Ped, block: &[u8; gear::K_POINT_BLOCK]) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        let mut aligned = PointBlock([0u8; gear::K_POINT_BLOCK]);
        aligned.0.copy_from_slice(block);
        let ptr = aligned.0.as_ptr() as usize as u64;
        self.call_native(gear::K_PLAY_SCRIPTED, &[a, b, ptr]).is_some()
    }

    fn playing_anim(&mut self, ped: gs::Ped, dict: u32, clip: u32) -> i32 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return -1;
        }
        match self.call_native(
            gear::K_PLAYING_ANIM,
            &[a, b, u64::from(dict), u64::from(clip), 1],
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

    fn stop_anim(&mut self, ped: gs::Ped, dict: u32, clip: u32) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(
            gear::K_STOP_ANIM,
            &[
                a,
                b,
                u64::from(dict),
                u64::from(clip),
                u64::from(gear::K_POINT_BLEND_OUT.to_bits()),
            ],
        )
        .is_some()
    }

    fn arm_at(&mut self, ped: gs::Ped, x: f32, y: f32, z: f32) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        let v = vec_arg([x, y, z]);
        let minus_one = (-1i32) as u32 as u64;
        self.call_native(
            gear::K_IK_TARGET,
            &[
                a,
                b,
                gear::K_IK_ARM_RIGHT as u32 as u64,
                0,
                0,
                minus_one,
                v[0],
                v[1],
                0,
                minus_one,
                minus_one,
            ],
        )
        .is_some()
    }
}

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

    fn my_id(&mut self) -> i32 {
        crate::session::app().my_id.load(Ordering::Relaxed)
    }

    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        crate::session::app()
            .invoker
            .lock()
            .map(|inv| inv.native_exists(hash))
            .unwrap_or(false)
    }

    fn ped_id(&mut self, ped: gs::Ped) -> u32 {
        crate::script_worker::ped_id_of(ped)
    }

    fn resolve_entity(&mut self, ped: gs::Ped) -> u64 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return 0;
        }
        let base = crate::session::app().game_base.load(Ordering::Acquire) as u64;
        if base == 0 {
            return 0;
        }
        let ptr = base.wrapping_add(u64::from(OBJECT_FROM_REF_RVA)) as usize;
        let cells = [a, b];
        let mut out = 0u64;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*const [u64; 2]) -> u64 = std::mem::transmute(ptr);
            *slot = f(&cells);
        });
        if ok.is_ok() {
            out
        } else {
            0
        }
    }

    fn push_node(&mut self, to: u16, node: u8, data: &[u8]) {
        crate::session::push_node(to, node, data);
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }

    fn body_weapons(&mut self) -> bool {
        BODY_WEAPONS.load(Ordering::Relaxed)
    }

    fn body_points_all(&mut self) -> bool {
        BODY_POINTS_ALL.load(Ordering::Relaxed)
    }

    fn point_key(&mut self) -> i32 {
        POINT_KEY.load(Ordering::Relaxed)
    }

    fn game_in_front(&mut self) -> bool {
        crate::input::game_focused()
    }

    fn ui_typing(&mut self) -> bool {
        crate::session::app().typing.load(Ordering::Relaxed)
    }

    fn menu_open(&mut self) -> bool {
        crate::session::app().menu_open.load(Ordering::Relaxed)
    }

    fn key_down(&mut self, vk: i32) -> bool {
        crate::input::raw_key_state(vk) < 0
    }

    fn wsync_on(&mut self) -> bool {
        crate::weaponsync::live_on()
    }

    fn inventory_of(&mut self, id: u32) -> u64 {
        crate::weaponsync::live_inventory_of(id)
    }

    fn each_item_hashes(&mut self, inv: u64) -> Option<Vec<u32>> {
        crate::weaponsync::live_each_item_hashes(inv)
    }

    fn weapon_exists(&mut self, hash: u32) -> bool {
        crate::weaponsync::live_weapon_exists(hash)
    }

    fn find_item(&mut self, inv: u64, hash: u32) -> bool {
        crate::weaponsync::live_find_item(inv, hash)
    }

    fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool {
        crate::weaponsync::live_add_weapon_item(inv, hash, ammo)
    }

    fn remotes(&mut self) -> Vec<(u16, gs::Remote)> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .remotes
            .iter()
            .filter(|(_, rm)| !rm.spawn.left)
            .map(|(&id, rm)| {
                (
                    id,
                    gs::Remote {
                        kind: rm.spawn.kind,
                        spawned: rm.spawn.spawned,
                        stale: rm.spawn.stale,
                        dead: state.remote_dead.get(&id).copied().unwrap_or(false),
                        ped: rm.spawn.ped,
                        name: state.remote_names.get(&id).cloned().unwrap_or_default(),
                        model: rm.spawn.model,
                        weapon: state.remote_weapon.get(&id).copied().unwrap_or(0),
                        veh_net: state.remote_veh_net.get(&id).copied().unwrap_or(0),
                    },
                )
            })
            .collect()
    }
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }

    pub fn player_ped(&mut self) -> gs::Ped {
        self.backend.player_ped()
    }
}

impl<B: Backend> gs::Host for Host<'_, B> {
    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }

    fn push_node(&mut self, to: u16, node: u8, data: Vec<u8>) {
        self.backend.push_node(to, node, &data);
    }

    fn body_weapons(&mut self) -> bool {
        self.backend.body_weapons()
    }

    fn body_points_all(&mut self) -> bool {
        self.backend.body_points_all()
    }

    fn point_key(&mut self) -> i32 {
        self.backend.point_key()
    }

    fn game_in_front(&mut self) -> bool {
        self.backend.game_in_front()
    }

    fn ui_typing(&mut self) -> bool {
        self.backend.ui_typing()
    }

    fn menu_open(&mut self) -> bool {
        self.backend.menu_open()
    }

    fn key_down(&mut self, vk: i32) -> bool {
        self.backend.key_down(vk)
    }

    fn player_index(&mut self) -> i32 {
        self.backend.player_index()
    }

    fn is_player_free_aiming(&mut self, player: i32) -> bool {
        self.backend.is_player_free_aiming(player)
    }

    fn aim_point(&mut self) -> [f32; 3] {
        self.backend.aim_point()
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        self.backend.native_exists(hash)
    }

    fn ped_exists(&mut self, ped: gs::Ped) -> bool {
        self.backend.ped_exists(ped)
    }

    fn ped_valid(&mut self, ped: gs::Ped) -> bool {
        self.backend.ped_valid(ped)
    }

    fn entity_dead(&mut self, entity: gs::Ped) -> bool {
        self.backend.entity_dead(entity)
    }

    fn ped_in_any_vehicle(&mut self, ped: gs::Ped) -> bool {
        self.backend.ped_in_any_vehicle(ped)
    }

    fn ped_ragdoll(&mut self, ped: gs::Ped) -> bool {
        self.backend.ped_ragdoll(ped)
    }

    fn model_of(&mut self, ped: gs::Ped) -> u64 {
        self.backend.model_of(ped)
    }

    fn ped_id(&mut self, ped: gs::Ped) -> u32 {
        self.backend.ped_id(ped)
    }

    fn call_bool_ped(&mut self, hash: u64, ped: gs::Ped) -> i32 {
        self.backend.call_bool_ped(hash, ped)
    }

    fn weapon_object(&mut self, ped: gs::Ped) -> Option<u64> {
        self.backend.weapon_object(ped)
    }

    fn entity_valid(&mut self, entity: u64) -> bool {
        self.backend.entity_valid(entity)
    }

    fn resolve_entity(&mut self, entity: u64) -> u64 {
        self.backend.resolve_entity(entity)
    }

    fn light_read(&mut self, entity: u64) -> i32 {
        self.backend.light_read(entity)
    }

    fn light_write(&mut self, entity: u64, on: bool) -> bool {
        self.backend.light_write(entity, on)
    }

    fn item_state(&mut self, ped: gs::Ped) -> u32 {
        self.backend.item_state(ped)
    }

    fn item_running(&mut self, ped: gs::Ped) -> i32 {
        self.backend.item_running(ped)
    }

    fn set_item_state(&mut self, ped: gs::Ped, state: u32) -> bool {
        self.backend.set_item_state(ped, state)
    }

    fn guarded_guid_at(&mut self, ped: gs::Ped, point: i32, which: bool) -> Option<bool> {
        self.backend.guarded_guid_at(ped, point, which)
    }

    fn show_attach_point(&mut self, ped: gs::Ped, point: i32) -> bool {
        self.backend.show_attach_point(ped, point)
    }

    fn request_dict(&mut self, dict: u32) -> bool {
        self.backend.request_dict(dict)
    }

    fn dict_loaded(&mut self, dict: u32) -> bool {
        self.backend.dict_loaded(dict)
    }

    fn play_scripted(&mut self, ped: gs::Ped, block: &[u8; gear::K_POINT_BLOCK]) -> bool {
        self.backend.play_scripted(ped, block)
    }

    fn playing_anim(&mut self, ped: gs::Ped, dict: u32, clip: u32) -> i32 {
        self.backend.playing_anim(ped, dict, clip)
    }

    fn stop_anim(&mut self, ped: gs::Ped, dict: u32, clip: u32) -> bool {
        self.backend.stop_anim(ped, dict, clip)
    }

    fn arm_at(&mut self, ped: gs::Ped, x: f32, y: f32, z: f32) -> bool {
        self.backend.arm_at(ped, x, y, z)
    }

    fn wsync_on(&mut self) -> bool {
        self.backend.wsync_on()
    }

    fn inventory_of(&mut self, ped_id: u32) -> u64 {
        self.backend.inventory_of(ped_id)
    }

    fn each_item_hashes(&mut self, inv: u64) -> Option<Vec<u32>> {
        self.backend.each_item_hashes(inv)
    }

    fn weapon_exists(&mut self, hash: u32) -> bool {
        self.backend.weapon_exists(hash)
    }

    fn find_item(&mut self, inv: u64, hash: u32) -> bool {
        self.backend.find_item(inv, hash)
    }

    fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool {
        self.backend.add_weapon_item(inv, hash, ammo)
    }

    fn remotes(&mut self) -> Vec<(u16, gs::Remote)> {
        self.backend.remotes()
    }
}

static STATE: Mutex<Option<gs::GearSync>> = Mutex::new(None);

#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn lock_tests() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    BODY_WEAPONS.store(true, Ordering::Relaxed);
    BODY_POINTS_ALL.store(true, Ordering::Relaxed);
    POINT_KEY.store(b'B' as i32, Ordering::Relaxed);
    HELD_ITEM.store(0, Ordering::Relaxed);
}

fn with_state<R>(f: impl FnOnce(&mut gs::GearSync, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(gs::GearSync::new);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(state, &mut host)
}

pub fn configure(body_weapons: bool, body_points_all: bool, point_key: i32) {
    BODY_WEAPONS.store(body_weapons, Ordering::Relaxed);
    BODY_POINTS_ALL.store(body_points_all, Ordering::Relaxed);
    POINT_KEY.store(point_key, Ordering::Relaxed);
}

pub fn set_held_item(weapon: u64) {
    HELD_ITEM.store(weapon, Ordering::Relaxed);
}

pub fn held_item() -> u64 {
    HELD_ITEM.load(Ordering::Relaxed)
}

pub fn step(now: u64) {
    with_state(|sync, host| {
        let me = host.player_ped();
        sync.step(host, me, held_item(), now);
    });
}

pub fn on_node(from: u16, node: u8, data: &[u8]) -> bool {
    with_state(|sync, host| sync.on_node(host, from, node, data))
}

pub fn hello() {
    with_state(|sync, _| sync.hello());
}

pub fn reset() {
    with_state(|sync, _| sync.hello());
}

pub fn binoculars_up(me: gs::Ped, weapon: u64) -> bool {
    with_state(|sync, host| sync.binoculars_up(host, me, weapon))
}

pub fn theirs_count() -> usize {
    with_state(|sync, _| sync.theirs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_client::gearsync::Host as _;

    struct NativeMock {
        calls: Vec<(u64, Vec<u64>)>,
        native: std::collections::BTreeMap<u64, Option<[u64; 4]>>,
        cells: std::collections::BTreeMap<u64, (u64, u64)>,
        keys: std::collections::BTreeMap<(u64, u64), u64>,
        logs: Vec<String>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        ped_ids: std::collections::BTreeMap<u64, u32>,
        resolved: std::collections::BTreeMap<u64, u64>,
    }

    impl NativeMock {
        fn new() -> Self {
            NativeMock {
                calls: Vec::new(),
                native: std::collections::BTreeMap::new(),
                cells: std::collections::BTreeMap::new(),
                keys: std::collections::BTreeMap::new(),
                logs: Vec::new(),
                nodes: Vec::new(),
                ped_ids: std::collections::BTreeMap::new(),
                resolved: std::collections::BTreeMap::new(),
            }
        }

        fn add(&mut self, key: u64, base: u64) {
            let cells = (base, base + 1);
            self.cells.insert(key, cells);
            self.keys.insert(cells, key);
        }

        fn set(&mut self, id: u64, ret: Option<[u64; 4]>) {
            self.native.insert(id, ret);
        }

        fn last(&self) -> &(u64, Vec<u64>) {
            self.calls.last().unwrap()
        }
    }

    impl Backend for NativeMock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            match self.native.get(&id) {
                Some(v) => *v,
                None => None,
            }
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

        fn my_id(&mut self) -> i32 {
            7
        }

        fn now_ms(&mut self) -> u64 {
            1234
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.native.contains_key(&hash)
        }

        fn ped_id(&mut self, ped: gs::Ped) -> u32 {
            self.ped_ids.get(&ped).copied().unwrap_or(0)
        }

        fn resolve_entity(&mut self, ped: gs::Ped) -> u64 {
            self.resolved.get(&ped).copied().unwrap_or(0)
        }

        fn push_node(&mut self, to: u16, node: u8, data: &[u8]) {
            self.nodes.push((to, node, data.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn pack(p: [f32; 3]) -> [u64; 4] {
        [
            u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32),
            u64::from(p[2].to_bits()),
            0,
            0,
        ]
    }

    #[test]
    fn default_backend_maps_natives_args_and_faults() {
        let mut b = NativeMock::new();
        b.add(10, 0x100);
        b.add(20, 0x200);
        b.add(30, 0x300);

        b.set(PLAYER_PED_ID, Some([0x100, 0x101, 0, 0]));
        assert_eq!(b.player_ped(), 10);
        assert_eq!(b.last(), &(PLAYER_PED_ID, vec![]));
        b.set(PLAYER_PED_ID, None);
        assert_eq!(b.player_ped(), 0);
        b.set(PLAYER_PED_ID, Some([0, 0, 0, 0]));
        assert_eq!(b.player_ped(), 0);

        assert!(b.ped_valid(10));
        assert!(!b.ped_valid(0));
        assert!(!b.ped_valid(99));
        assert!(b.entity_valid(10));
        assert!(!b.entity_valid(0));

        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        assert!(b.ped_exists(10));
        assert_eq!(b.last(), &(DOES_ENTITY_EXIST, vec![0x100, 0x101]));
        b.set(DOES_ENTITY_EXIST, Some([0, 0, 0, 0]));
        assert!(!b.ped_exists(10));
        b.set(DOES_ENTITY_EXIST, None);
        assert!(!b.ped_exists(10));
        let before = b.calls.len();
        assert!(!b.ped_exists(99));
        assert_eq!(b.calls.len(), before);

        b.set(IS_ENTITY_DEAD, Some([1, 0, 0, 0]));
        assert!(b.entity_dead(10));
        assert_eq!(b.last(), &(IS_ENTITY_DEAD, vec![0x100, 0x101]));
        b.set(IS_ENTITY_DEAD, None);
        assert!(!b.entity_dead(10));
        let before = b.calls.len();
        assert!(!b.entity_dead(99));
        assert_eq!(b.calls.len(), before);

        b.set(IS_PED_IN_ANY_VEHICLE, Some([1, 0, 0, 0]));
        assert!(b.ped_in_any_vehicle(10));
        assert_eq!(b.last(), &(IS_PED_IN_ANY_VEHICLE, vec![0x100, 0x101, 0, 0, 0]));
        b.set(IS_PED_IN_ANY_VEHICLE, Some([0, 0, 0, 0]));
        assert!(!b.ped_in_any_vehicle(10));
        b.set(IS_PED_IN_ANY_VEHICLE, None);
        assert!(!b.ped_in_any_vehicle(10));

        b.set(IS_PED_RAGDOLL, Some([1, 0, 0, 0]));
        assert!(b.ped_ragdoll(10));
        assert_eq!(b.last(), &(IS_PED_RAGDOLL, vec![0x100, 0x101]));
        b.set(IS_PED_RAGDOLL, None);
        assert!(!b.ped_ragdoll(10));

        b.set(GET_ENTITY_MODEL, Some([0x1234_5678, 0, 0, 0]));
        assert_eq!(b.model_of(10), 0x1234_5678);
        assert_eq!(b.last(), &(GET_ENTITY_MODEL, vec![0x100, 0x101]));
        b.set(GET_ENTITY_MODEL, None);
        assert_eq!(b.model_of(10), 0);
        assert_eq!(b.model_of(99), 0);

        b.set(GET_PLAYER_INDEX, Some([3, 0, 0, 0]));
        assert_eq!(b.player_index(), 3);
        b.set(GET_PLAYER_INDEX, None);
        assert_eq!(b.player_index(), 0);
        b.set(IS_PLAYER_FREE_AIMING, Some([1, 0, 0, 0]));
        assert!(b.is_player_free_aiming(3));
        assert_eq!(b.last(), &(IS_PLAYER_FREE_AIMING, vec![3]));
        b.set(IS_PLAYER_FREE_AIMING, None);
        assert!(!b.is_player_free_aiming(3));

        b.set(GET_FINAL_RENDERED_CAM_COORD, Some(pack([1.0, 2.0, 3.0])));
        b.set(GET_FINAL_RENDERED_CAM_ROT, Some(pack([0.5, 0.0, 1.0])));
        let ap = b.aim_point();
        assert!((ap[0] - (1.0 - 1.0f32.sin() * 0.5f32.cos() * 60.0)).abs() < 1e-4);
        assert!((ap[1] - (2.0 + 1.0f32.cos() * 0.5f32.cos() * 60.0)).abs() < 1e-4);
        assert!((ap[2] - (3.0 + 0.5f32.sin() * 60.0)).abs() < 1e-4);
        b.set(GET_FINAL_RENDERED_CAM_COORD, None);
        assert!(b.aim_point()[0].is_nan());
        b.set(GET_FINAL_RENDERED_CAM_COORD, Some(pack([1.0, 2.0, 3.0])));
        b.set(GET_FINAL_RENDERED_CAM_ROT, None);
        assert!(b.aim_point()[0].is_nan());

        b.set(gear::K_AIM_RAISED, Some([1, 0, 0, 0]));
        assert_eq!(b.call_bool_ped(gear::K_AIM_RAISED, 10), 1);
        assert_eq!(b.last(), &(gear::K_AIM_RAISED, vec![0x100, 0x101]));
        b.set(gear::K_AIM_RAISED, Some([0, 0, 0, 0]));
        assert_eq!(b.call_bool_ped(gear::K_AIM_RAISED, 10), 0);
        b.set(gear::K_AIM_RAISED, None);
        assert_eq!(b.call_bool_ped(gear::K_AIM_RAISED, 10), -1);
        let before = b.calls.len();
        assert_eq!(b.call_bool_ped(gear::K_AIM_RAISED, 99), -1);
        assert_eq!(b.calls.len(), before);

        b.set(gear::K_WEAPON_ENTITY, Some([0x200, 0x201, 0, 0]));
        assert_eq!(b.weapon_object(10), Some(20));
        assert_eq!(b.last(), &(gear::K_WEAPON_ENTITY, vec![0x100, 0x101, 0]));
        b.set(gear::K_WEAPON_ENTITY, Some([0, 0, 0, 0]));
        assert_eq!(b.weapon_object(10), Some(0));
        b.set(gear::K_WEAPON_ENTITY, None);
        assert_eq!(b.weapon_object(10), None);
        let before = b.calls.len();
        assert_eq!(b.weapon_object(99), None);
        assert_eq!(b.calls.len(), before);

        b.set(gear::K_LIGHT_ON, Some([1, 0, 0, 0]));
        assert_eq!(b.light_read(20), 1);
        assert_eq!(b.last(), &(gear::K_LIGHT_ON, vec![0x200, 0x201]));
        b.set(gear::K_LIGHT_ON, Some([0, 0, 0, 0]));
        assert_eq!(b.light_read(20), 0);
        b.set(gear::K_LIGHT_ON, None);
        assert_eq!(b.light_read(20), -1);
        assert_eq!(b.light_read(99), -1);

        b.set(gear::K_SET_LIGHT, Some([0, 0, 0, 0]));
        assert!(b.light_write(20, true));
        assert_eq!(b.last(), &(gear::K_SET_LIGHT, vec![0x200, 0x201, 1]));
        assert!(b.light_write(20, false));
        assert_eq!(b.last(), &(gear::K_SET_LIGHT, vec![0x200, 0x201, 0]));
        b.set(gear::K_SET_LIGHT, None);
        assert!(!b.light_write(20, true));
        let before = b.calls.len();
        assert!(!b.light_write(99, true));
        assert_eq!(b.calls.len(), before);

        b.set(gear::K_ITEM_STATE, Some([0xDEAD_BEEF, 0, 0, 0]));
        assert_eq!(b.item_state(10), 0xDEAD_BEEF);
        assert_eq!(b.last(), &(gear::K_ITEM_STATE, vec![0x100, 0x101]));
        b.set(gear::K_ITEM_STATE, None);
        assert_eq!(b.item_state(10), 0);
        assert_eq!(b.item_state(99), 0);

        b.set(gear::K_ITEM_RUNNING, Some([1, 0, 0, 0]));
        assert_eq!(b.item_running(10), 1);
        assert_eq!(b.last(), &(gear::K_ITEM_RUNNING, vec![0x100, 0x101, 0]));
        b.set(gear::K_ITEM_RUNNING, Some([0, 0, 0, 0]));
        assert_eq!(b.item_running(10), 0);
        b.set(gear::K_ITEM_RUNNING, None);
        assert_eq!(b.item_running(10), -1);
        assert_eq!(b.item_running(99), -1);

        b.set(gear::K_SET_ITEM_STATE, Some([0, 0, 0, 0]));
        assert!(b.set_item_state(10, 0xCAFE));
        assert_eq!(
            b.last(),
            &(
                gear::K_SET_ITEM_STATE,
                vec![0x100, 0x101, 0xCAFE, u64::from(gear::K_ITEM_BLEND.to_bits())]
            )
        );
        b.set(gear::K_SET_ITEM_STATE, None);
        assert!(!b.set_item_state(10, 0xCAFE));
        let before = b.calls.len();
        assert!(!b.set_item_state(99, 0xCAFE));
        assert_eq!(b.calls.len(), before);

        b.set(gs::K_GUID_AT_ATTACH_POINT, Some([1, 0, 0, 0]));
        assert_eq!(b.guarded_guid_at(10, 3, true), Some(true));
        let (id, args) = b.last();
        assert_eq!(*id, gs::K_GUID_AT_ATTACH_POINT);
        assert_eq!(args[0], 0x100);
        assert_eq!(args[1], 0x101);
        assert_ne!(args[2], 0);
        assert_eq!(args[3], 3);
        assert_eq!(args[4], 1);
        b.set(gs::K_GUID_AT_ATTACH_POINT, Some([0, 0, 0, 0]));
        assert_eq!(b.guarded_guid_at(10, 3, false), Some(false));
        assert_eq!(b.last().1[4], 0);
        b.set(gs::K_GUID_AT_ATTACH_POINT, None);
        assert_eq!(b.guarded_guid_at(10, 3, false), None);
        let before = b.calls.len();
        assert_eq!(b.guarded_guid_at(99, 3, false), None);
        assert_eq!(b.calls.len(), before);

        b.set(gs::K_SHOW_ATTACH_POINT, Some([0, 0, 0, 0]));
        assert!(b.show_attach_point(10, 7));
        assert_eq!(b.last(), &(gs::K_SHOW_ATTACH_POINT, vec![0x100, 0x101, 7, 1]));
        b.set(gs::K_SHOW_ATTACH_POINT, None);
        assert!(!b.show_attach_point(10, 7));
        assert!(!b.show_attach_point(99, 7));

        b.set(gear::K_REQUEST_DICT, Some([0, 0, 0, 0]));
        assert!(b.request_dict(0x1234));
        assert_eq!(b.last(), &(gear::K_REQUEST_DICT, vec![0x1234]));
        b.set(gear::K_REQUEST_DICT, None);
        assert!(!b.request_dict(0x1234));

        b.set(gear::K_DICT_LOADED, Some([1, 0, 0, 0]));
        assert!(b.dict_loaded(0x1234));
        assert_eq!(b.last(), &(gear::K_DICT_LOADED, vec![0x1234]));
        b.set(gear::K_DICT_LOADED, Some([0, 0, 0, 0]));
        assert!(!b.dict_loaded(0x1234));
        b.set(gear::K_DICT_LOADED, None);
        assert!(!b.dict_loaded(0x1234));

        let block = gear::point_params(0x1111, 0x2222);
        b.set(gear::K_PLAY_SCRIPTED, Some([0, 0, 0, 0]));
        assert!(b.play_scripted(10, &block));
        let (id, args) = b.last();
        assert_eq!(*id, gear::K_PLAY_SCRIPTED);
        assert_eq!(&args[..2], &[0x100, 0x101]);
        assert_ne!(args[2], 0);
        assert_eq!(args[2] % 16, 0);
        b.set(gear::K_PLAY_SCRIPTED, None);
        assert!(!b.play_scripted(10, &block));
        assert!(!b.play_scripted(99, &block));

        b.set(gear::K_PLAYING_ANIM, Some([1, 0, 0, 0]));
        assert_eq!(b.playing_anim(10, 0x1111, 0x2222), 1);
        assert_eq!(
            b.last(),
            &(gear::K_PLAYING_ANIM, vec![0x100, 0x101, 0x1111, 0x2222, 1])
        );
        b.set(gear::K_PLAYING_ANIM, Some([0, 0, 0, 0]));
        assert_eq!(b.playing_anim(10, 0x1111, 0x2222), 0);
        b.set(gear::K_PLAYING_ANIM, None);
        assert_eq!(b.playing_anim(10, 0x1111, 0x2222), -1);
        assert_eq!(b.playing_anim(99, 0x1111, 0x2222), -1);

        b.set(gear::K_STOP_ANIM, Some([0, 0, 0, 0]));
        assert!(b.stop_anim(10, 0x1111, 0x2222));
        assert_eq!(
            b.last(),
            &(
                gear::K_STOP_ANIM,
                vec![
                    0x100,
                    0x101,
                    0x1111,
                    0x2222,
                    u64::from(gear::K_POINT_BLEND_OUT.to_bits())
                ]
            )
        );
        b.set(gear::K_STOP_ANIM, None);
        assert!(!b.stop_anim(10, 0x1111, 0x2222));
        assert!(!b.stop_anim(99, 0x1111, 0x2222));

        let v = vec_arg([1.5, -2.5, 3.5]);
        let minus_one = (-1i32) as u32 as u64;
        b.set(gear::K_IK_TARGET, Some([0, 0, 0, 0]));
        assert!(b.arm_at(10, 1.5, -2.5, 3.5));
        assert_eq!(
            b.last(),
            &(
                gear::K_IK_TARGET,
                vec![
                    0x100,
                    0x101,
                    4,
                    0,
                    0,
                    minus_one,
                    v[0],
                    v[1],
                    0,
                    minus_one,
                    minus_one
                ]
            )
        );
        b.set(gear::K_IK_TARGET, None);
        assert!(!b.arm_at(10, 1.5, -2.5, 3.5));
        assert!(!b.arm_at(99, 1.5, -2.5, 3.5));

        assert!(b.body_weapons());
        assert!(b.body_points_all());
        assert_eq!(b.point_key(), 0);
        assert!(!b.game_in_front());
        assert!(!b.ui_typing());
        assert!(!b.menu_open());
        assert!(!b.key_down(66));
        assert!(!b.wsync_on());
        assert_eq!(b.inventory_of(1), 0);
        assert_eq!(b.each_item_hashes(1), None);
        assert!(!b.weapon_exists(1));
        assert!(!b.find_item(1, 2));
        assert!(!b.add_weapon_item(1, 2, 3));
        assert!(b.remotes().is_empty());

        b.ped_ids.insert(10, 42);
        b.resolved.insert(10, 0x9999);
        assert_eq!(b.ped_id(10), 42);
        assert_eq!(b.resolve_entity(10), 0x9999);
        b.push_node(1, 2, &[3]);
        b.log("x");
        assert_eq!(b.nodes, vec![(1, 2, vec![3])]);
        assert_eq!(b.logs, vec!["x".to_string()]);
    }

    struct Mock {
        id: i32,
        now: u64,
        body_weapons: bool,
        body_points_all: bool,
        point_key: i32,
        game_in_front: bool,
        typing: bool,
        menu_open: bool,
        key_down: bool,
        player_index: i32,
        free_aiming: bool,
        aim: [f32; 3],
        native_exists: bool,
        exists: bool,
        valid: bool,
        dead: bool,
        in_vehicle: bool,
        ragdoll: bool,
        model: u64,
        ped_id: u32,
        resolved: u64,
        call_bool: i32,
        weapon_obj: Option<u64>,
        entity_valid: bool,
        light: i32,
        light_write: bool,
        item_state: u32,
        item_running: i32,
        set_item_ok: bool,
        guid: Option<bool>,
        show: bool,
        request: bool,
        loaded: bool,
        play: bool,
        playing: i32,
        stop: bool,
        arm: bool,
        wsync: bool,
        inv: u64,
        hashes: Option<Vec<u32>>,
        weapon_exists: bool,
        found: bool,
        added: bool,
        remotes: Vec<(u16, gs::Remote)>,
        logs: Vec<String>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        calls: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 7,
                now: 9000,
                body_weapons: true,
                body_points_all: true,
                point_key: 66,
                game_in_front: true,
                typing: false,
                menu_open: false,
                key_down: false,
                player_index: 1,
                free_aiming: false,
                aim: [10.0, 20.0, 30.0],
                native_exists: false,
                exists: true,
                valid: true,
                dead: false,
                in_vehicle: false,
                ragdoll: false,
                model: gear::K_JASON,
                ped_id: 42,
                resolved: 0x7777,
                call_bool: 0,
                weapon_obj: Some(77),
                entity_valid: true,
                light: 0,
                light_write: true,
                item_state: 0,
                item_running: 0,
                set_item_ok: true,
                guid: Some(false),
                show: true,
                request: true,
                loaded: false,
                play: true,
                playing: 1,
                stop: true,
                arm: true,
                wsync: false,
                inv: 0,
                hashes: None,
                weapon_exists: false,
                found: false,
                added: true,
                remotes: Vec::new(),
                logs: Vec::new(),
                nodes: Vec::new(),
                calls: Vec::new(),
            }
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, _id: u64, _args: &[u64]) -> Option<[u64; 4]> {
            None
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            if key == 0 {
                (0, 0)
            } else {
                (key, key + 1)
            }
        }

        fn key_of(&mut self, a: u64, _b: u64) -> u64 {
            a
        }

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.calls.push(format!("native_exists:{hash:X}"));
            self.native_exists
        }

        fn ped_id(&mut self, _ped: gs::Ped) -> u32 {
            self.calls.push("ped_id".to_string());
            self.ped_id
        }

        fn resolve_entity(&mut self, _ped: gs::Ped) -> u64 {
            self.calls.push("resolve_entity".to_string());
            self.resolved
        }

        fn push_node(&mut self, to: u16, node: u8, data: &[u8]) {
            self.nodes.push((to, node, data.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn body_weapons(&mut self) -> bool {
            self.calls.push("body_weapons".to_string());
            self.body_weapons
        }

        fn body_points_all(&mut self) -> bool {
            self.calls.push("body_points_all".to_string());
            self.body_points_all
        }

        fn point_key(&mut self) -> i32 {
            self.calls.push("point_key".to_string());
            self.point_key
        }

        fn game_in_front(&mut self) -> bool {
            self.calls.push("game_in_front".to_string());
            self.game_in_front
        }

        fn ui_typing(&mut self) -> bool {
            self.calls.push("ui_typing".to_string());
            self.typing
        }

        fn menu_open(&mut self) -> bool {
            self.calls.push("menu_open".to_string());
            self.menu_open
        }

        fn key_down(&mut self, vk: i32) -> bool {
            self.calls.push(format!("key_down:{vk}"));
            self.key_down
        }

        fn player_index(&mut self) -> i32 {
            self.calls.push("player_index".to_string());
            self.player_index
        }

        fn is_player_free_aiming(&mut self, player: i32) -> bool {
            self.calls.push(format!("free_aim:{player}"));
            self.free_aiming
        }

        fn aim_point(&mut self) -> [f32; 3] {
            self.calls.push("aim_point".to_string());
            self.aim
        }

        fn ped_exists(&mut self, _ped: gs::Ped) -> bool {
            self.calls.push("ped_exists".to_string());
            self.exists
        }

        fn ped_valid(&mut self, _ped: gs::Ped) -> bool {
            self.calls.push("ped_valid".to_string());
            self.valid
        }

        fn entity_dead(&mut self, _entity: gs::Ped) -> bool {
            self.calls.push("entity_dead".to_string());
            self.dead
        }

        fn ped_in_any_vehicle(&mut self, _ped: gs::Ped) -> bool {
            self.calls.push("ped_in_any_vehicle".to_string());
            self.in_vehicle
        }

        fn ped_ragdoll(&mut self, _ped: gs::Ped) -> bool {
            self.calls.push("ped_ragdoll".to_string());
            self.ragdoll
        }

        fn model_of(&mut self, _ped: gs::Ped) -> u64 {
            self.calls.push("model_of".to_string());
            self.model
        }

        fn call_bool_ped(&mut self, hash: u64, _ped: gs::Ped) -> i32 {
            self.calls.push(format!("call_bool:{hash:X}"));
            self.call_bool
        }

        fn weapon_object(&mut self, _ped: gs::Ped) -> Option<u64> {
            self.calls.push("weapon_object".to_string());
            self.weapon_obj
        }

        fn entity_valid(&mut self, _entity: u64) -> bool {
            self.calls.push("entity_valid".to_string());
            self.entity_valid
        }

        fn light_read(&mut self, _entity: u64) -> i32 {
            self.calls.push("light_read".to_string());
            self.light
        }

        fn light_write(&mut self, _entity: u64, on: bool) -> bool {
            self.calls.push(format!("light_write:{on}"));
            self.light_write
        }

        fn item_state(&mut self, _ped: gs::Ped) -> u32 {
            self.calls.push("item_state".to_string());
            self.item_state
        }

        fn item_running(&mut self, _ped: gs::Ped) -> i32 {
            self.calls.push("item_running".to_string());
            self.item_running
        }

        fn set_item_state(&mut self, _ped: gs::Ped, state: u32) -> bool {
            self.calls.push(format!("set_item_state:{state:X}"));
            self.set_item_ok
        }

        fn guarded_guid_at(&mut self, _ped: gs::Ped, point: i32, which: bool) -> Option<bool> {
            self.calls.push(format!("guid:{point}:{which}"));
            self.guid
        }

        fn show_attach_point(&mut self, _ped: gs::Ped, point: i32) -> bool {
            self.calls.push(format!("show:{point}"));
            self.show
        }

        fn request_dict(&mut self, dict: u32) -> bool {
            self.calls.push(format!("request_dict:{dict:X}"));
            self.request
        }

        fn dict_loaded(&mut self, _dict: u32) -> bool {
            self.calls.push("dict_loaded".to_string());
            self.loaded
        }

        fn play_scripted(&mut self, _ped: gs::Ped, _block: &[u8; gear::K_POINT_BLOCK]) -> bool {
            self.calls.push("play_scripted".to_string());
            self.play
        }

        fn playing_anim(&mut self, _ped: gs::Ped, _dict: u32, _clip: u32) -> i32 {
            self.calls.push("playing_anim".to_string());
            self.playing
        }

        fn stop_anim(&mut self, _ped: gs::Ped, _dict: u32, _clip: u32) -> bool {
            self.calls.push("stop_anim".to_string());
            self.stop
        }

        fn arm_at(&mut self, _ped: gs::Ped, x: f32, y: f32, z: f32) -> bool {
            self.calls.push(format!("arm:{x}:{y}:{z}"));
            self.arm
        }

        fn wsync_on(&mut self) -> bool {
            self.calls.push("wsync_on".to_string());
            self.wsync
        }

        fn inventory_of(&mut self, id: u32) -> u64 {
            self.calls.push(format!("inventory:{id}"));
            self.inv
        }

        fn each_item_hashes(&mut self, _inv: u64) -> Option<Vec<u32>> {
            self.calls.push("each_item".to_string());
            self.hashes.clone()
        }

        fn weapon_exists(&mut self, hash: u32) -> bool {
            self.calls.push(format!("weapon_exists:{hash:08X}"));
            self.weapon_exists
        }

        fn find_item(&mut self, _inv: u64, _hash: u32) -> bool {
            self.calls.push("find_item".to_string());
            self.found
        }

        fn add_weapon_item(&mut self, _inv: u64, _hash: u32, ammo: u32) -> bool {
            self.calls.push(format!("add:{ammo}"));
            self.added
        }

        fn remotes(&mut self) -> Vec<(u16, gs::Remote)> {
            self.calls.push("remotes".to_string());
            self.remotes.clone()
        }
    }

    #[test]
    fn host_delegates_every_call() {
        let mut m = Mock::new();
        let me = 10u64;
        let block = [0u8; gear::K_POINT_BLOCK];
        {
            let mut h = Host::new(&mut m);
            assert_eq!(h.player_ped(), 0);
            assert_eq!(h.my_id(), 7);
            assert_eq!(h.now_ms(), 9000);
            assert!(h.body_weapons());
            assert!(h.body_points_all());
            assert_eq!(h.point_key(), 66);
            assert!(h.game_in_front());
            assert!(!h.ui_typing());
            assert!(!h.menu_open());
            assert!(!h.key_down(66));
            assert_eq!(h.player_index(), 1);
            assert!(!h.is_player_free_aiming(1));
            assert_eq!(h.aim_point(), [10.0, 20.0, 30.0]);
            assert!(!h.native_exists(0xABCD));
            assert!(h.ped_exists(me));
            assert!(h.ped_valid(me));
            assert!(!h.entity_dead(me));
            assert!(!h.ped_in_any_vehicle(me));
            assert!(!h.ped_ragdoll(me));
            assert_eq!(h.model_of(me), gear::K_JASON);
            assert_eq!(h.ped_id(me), 42);
            assert_eq!(h.call_bool_ped(0x1234, me), 0);
            assert_eq!(h.weapon_object(me), Some(77));
            assert!(h.entity_valid(77));
            assert_eq!(h.resolve_entity(me), 0x7777);
            assert_eq!(h.light_read(77), 0);
            assert!(h.light_write(77, true));
            assert_eq!(h.item_state(me), 0);
            assert_eq!(h.item_running(me), 0);
            assert!(h.set_item_state(me, 0xCAFE));
            assert_eq!(h.guarded_guid_at(me, 3, true), Some(false));
            assert!(h.show_attach_point(me, 4));
            assert!(h.request_dict(0x1111));
            assert!(!h.dict_loaded(0x1111));
            assert!(h.play_scripted(me, &block));
            assert_eq!(h.playing_anim(me, 0x1111, 0x2222), 1);
            assert!(h.stop_anim(me, 0x1111, 0x2222));
            assert!(h.arm_at(me, 1.0, 2.0, 3.0));
            assert!(!h.wsync_on());
            assert_eq!(h.inventory_of(42), 0);
            assert_eq!(h.each_item_hashes(1), None);
            assert!(!h.weapon_exists(1));
            assert!(!h.find_item(1, 2));
            assert!(h.add_weapon_item(1, 2, 3));
            assert!(h.remotes().is_empty());
            h.log("line".to_string());
            h.push_node(1, 2, vec![3, 4]);
        }
        assert!(m.calls.contains(&"call_bool:1234".to_string()));
        assert!(m.calls.contains(&"key_down:66".to_string()));
        assert!(m.calls.contains(&"free_aim:1".to_string()));
        assert!(m.calls.contains(&"guid:3:true".to_string()));
        assert!(m.calls.contains(&"show:4".to_string()));
        assert!(m.calls.contains(&"light_write:true".to_string()));
        assert!(m.calls.contains(&"set_item_state:CAFE".to_string()));
        assert_eq!(m.logs, vec!["line".to_string()]);
        assert_eq!(m.nodes, vec![(1, 2, vec![3, 4])]);
    }

    #[test]
    fn host_runs_loadout_gadget_and_point_flows() {
        let mut m = Mock::new();
        m.id = 5;
        m.wsync = true;
        m.ped_id = 42;
        m.inv = 0x5000;
        m.hashes = Some(vec![0, 0x100, 0x200, 0x999]);
        m.weapon_exists = true;
        let me = 10u64;
        let mut sync = gs::GearSync::new();
        {
            let mut h = Host::new(&mut m);
            sync.step(&mut h, me, 0, 1000);
        }
        assert_eq!(m.nodes.len(), 2);
        assert_eq!(m.nodes[0].0, 5);
        assert_eq!(m.nodes[0].1, gear::NODE_LOADOUT);
        let w = gear::read_loadout(&m.nodes[0].2).unwrap();
        assert_eq!(w, vec![0x100, 0x200, 0x999]);
        assert_eq!(m.nodes[1].1, gear::NODE_GADGET);
        assert_eq!(
            m.logs[0],
            "gear: we carry 3 weapons: 0x00000100 0x00000200 0x00000999; sent"
        );

        let mut m2 = Mock::new();
        m2.id = 5;
        m2.point_key = i32::from(b'B');
        m2.key_down = true;
        m2.model = gear::K_JASON;
        m2.aim = [1.0, 2.0, 3.0];
        m2.loaded = true;
        let mut sync2 = gs::GearSync::new();
        {
            let mut h = Host::new(&mut m2);
            sync2.step(&mut h, 10, 0, 0);
            assert!(h.backend.calls.iter().any(|c| c.starts_with("request_dict:")));
            sync2.step(&mut h, 10, 0, 300);
            assert!(h.backend.calls.iter().any(|c| c == "play_scripted"));
        }
        assert!(m2.nodes.iter().any(|(_, node, _)| *node == gear::NODE_POINT));
        assert!(m2.logs.iter().any(|l| l.starts_with("gear: we points (gesture 0x")));
        assert!(m2.calls.iter().any(|c| c.starts_with("request_dict:")));
        assert!(m2.nodes.iter().any(|(_, node, _)| *node == gear::NODE_GADGET));
        assert_eq!(
            m2.nodes.iter().filter(|(_, node, _)| *node == gear::NODE_POINT).count(),
            1
        );

        let mut m3 = Mock::new();
        m3.wsync = false;
        let mut sync3 = gs::GearSync::new();
        {
            let mut h = Host::new(&mut m3);
            sync3.step(&mut h, 10, 0, 1000);
        }
        assert!(m3
            .logs
            .contains(&"gear: our weapons cannot be read (this build's inventory is not the dump's): no LOADOUT sent".to_string()));
        assert_eq!(m3.nodes.len(), 1);
        assert_eq!(m3.nodes[0].1, gear::NODE_GADGET);
    }

    #[test]
    fn host_on_node_and_binoculars_use_host_values() {
        let mut m = Mock::new();
        m.now = 5000;
        m.call_bool = 1;
        {
            let mut h = Host::new(&mut m);
            let mut sync = gs::GearSync::new();
            assert!(!sync.on_node(&mut h, 3, 99, &[]));
            assert!(sync.on_node(&mut h, 3, gear::NODE_LOADOUT, &gear::write_loadout(&[0xAA, 0xBB])));
            assert_eq!(sync.theirs[&3].stow.want, vec![0xAA, 0xBB]);
            assert!(sync.on_node(&mut h, 3, gear::NODE_GADGET, &gear::write_gadget(&gear::Use {
                weapon: gear::K_FLASHLIGHT,
                light: true,
                item_state: 0,
            })));
            assert_eq!(sync.theirs[&3].gadget.checked, 0);
            assert!(sync.theirs[&3].have_gadget);
            assert!(sync.on_node(&mut h, 3, gear::NODE_POINT, &gear::write_point(true, [4.0, 5.0, 6.0])));
            assert!(sync.theirs[&3].point_wanted);
            assert_eq!(sync.theirs[&3].point_at, [4.0, 5.0, 6.0]);
            assert!(sync.binoculars_up(&mut h, 10, u64::from(gear::K_BINOCULARS)));
            assert!(!sync.binoculars_up(&mut h, 10, 0));
        }
        assert!(m.logs.contains(&"gear: player 3 carries 2 weapons: 0x000000AA 0x000000BB".to_string()));
        assert!(m.logs.contains(&"gear: player 3's flashlight: lit, item state 0x00000000".to_string()));
    }

    #[test]
    fn host_gadget_theirs_flashlight_and_item_paths() {
        let mut m = Mock::new();
        m.weapon_obj = Some(77);
        m.entity_valid = true;
        m.light = 0;
        m.light_write = true;
        m.item_running = 1;
        m.set_item_ok = true;
        let mut sync = gs::GearSync::new();
        let mut t = gs::Theirs::default();
        t.have_gadget = true;
        t.gadget.set(
            gear::Use {
                weapon: gear::K_FLASHLIGHT,
                light: true,
                item_state: 0,
            },
            100,
        );
        let rm = gs::Remote {
            kind: 1,
            spawned: true,
            stale: false,
            dead: false,
            ped: 10,
            name: "Ben".to_string(),
            model: 0,
            weapon: u64::from(gear::K_FLASHLIGHT),
            veh_net: 0,
        };
        {
            let mut h = Host::new(&mut m);
            sync.gadget_theirs(&mut h, 3, &rm, &mut t, 200);
        }
        assert!(m.calls.contains(&"light_write:true".to_string()));
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 3 (Ben): its copy's flashlight lit"
        );

        let mut m2 = Mock::new();
        m2.weapon_obj = Some(77);
        m2.entity_valid = true;
        m2.item_running = 1;
        m2.set_item_ok = true;
        let mut sync2 = gs::GearSync::new();
        let mut t2 = gs::Theirs::default();
        t2.have_gadget = true;
        t2.gadget.set(
            gear::Use {
                weapon: gear::K_ROD,
                light: false,
                item_state: 0x1234,
            },
            100,
        );
        let rm2 = gs::Remote {
            weapon: u64::from(gear::K_ROD),
            ..rm
        };
        {
            let mut h = Host::new(&mut m2);
            sync2.gadget_theirs(&mut h, 3, &rm2, &mut t2, 300);
        }
        assert_eq!(t2.gadget.item_applied, 0x1234);
        assert_eq!(
            m2.logs.last().unwrap(),
            "gear: player 3 (Ben): its copy's fishing rod set to item state 0x00001234"
        );
    }

    #[test]
    fn host_point_step_and_theirs_use_host_values() {
        let mut m = Mock::new();
        m.loaded = true;
        m.playing = 0;
        m.arm = false;
        let mut sync = gs::GearSync::new();
        let mut p = gear::Pointing { on: true, ..gear::Pointing::default() };
        {
            let mut h = Host::new(&mut m);
            assert!(sync.point_step(&mut h, 10, &mut p, gear::K_LUCIA, 0, "we"));
            assert_eq!(p.dict, gear::joaat("gameplay@gestures@amb@lucia@standing"));
            assert!(h.backend.calls.iter().any(|c| c.starts_with("request_dict:")));
            p.dict = 0x1111;
            p.clip = 0x2222;
            p.asked = true;
            p.started = true;
            p.on = true;
            p.at = [1.0, 2.0, 3.0];
            p.checked = 0;
            assert!(sync.point_step(&mut h, 10, &mut p, gear::K_LUCIA, 300, "we"));
            assert!(h.backend.calls.iter().any(|c| c == "play_scripted"));
            assert!(h.backend.calls.iter().any(|c| c == "playing_anim"));
            assert!(h.backend.calls.iter().any(|c| c == "arm:1:2:3"));
        }
        assert!(m.logs.iter().any(|l| l == "gear: a pointing gesture stopped playing (a walk order, a weapon): played again (said once)"));
        assert!(m.logs.iter().any(|l| l == "gear: SET_IK_TARGET faulted (guarded): the pointing arm is not turned to the spot"));
        assert_eq!(sync.point_replays, 1);
    }

    #[test]
    fn host_attach_report_uses_attach_masks_and_remotes() {
        let mut m = Mock::new();
        m.body_weapons = true;
        m.guid = Some(false);
        m.remotes = vec![(
            3,
            gs::Remote {
                kind: vimp_client::wire::ENTITY_PLAYER,
                spawned: true,
                stale: false,
                dead: false,
                ped: 20,
                name: "Ben".to_string(),
                model: 0,
                weapon: 0,
                veh_net: 0,
            },
        )];
        let mut sync = gs::GearSync::new();
        {
            let mut h = Host::new(&mut m);
            sync.attach_report(&mut h, 10, 1000);
        }
        assert_eq!(
            m.logs,
            vec!["gear: attach points holding a weapon (slot 0 / slot 1): ours none / none; Ben's copy none / none".to_string()]
        );
        assert!(m.calls.iter().any(|c| c == "guid:0:false"));
        assert!(m.calls.iter().any(|c| c == "remotes"));
    }

    #[test]
    fn global_state_nodes_config_hello_and_binoculars() {
        let _guard = lock_tests();
        reset_for_tests();
        assert!(!on_node(3, 99, &[]));
        assert_eq!(theirs_count(), 0);
        assert!(on_node(3, gear::NODE_POINT, &gear::write_point(true, [1.0, 2.0, 3.0])));
        assert_eq!(theirs_count(), 1);
        assert!(on_node(4, gear::NODE_LOADOUT, &gear::write_loadout(&[1, 2])));
        assert_eq!(theirs_count(), 2);
        hello();
        assert_eq!(theirs_count(), 0);
        assert!(on_node(3, gear::NODE_GADGET, &gear::write_gadget(&gear::Use::default())));
        assert_eq!(theirs_count(), 1);
        reset();
        assert_eq!(theirs_count(), 0);
        configure(false, false, 0);
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let sync = guard.get_or_insert_with(gs::GearSync::new);
            sync.gadget_ours(&mut Host::new(&mut ProdBackend), 10, 0, 0, false);
        }
        {
            let mut backend = ProdBackend;
            assert!(!backend.body_weapons());
            assert!(!backend.body_points_all());
            assert_eq!(backend.point_key(), 0);
        }
        configure(true, true, i32::from(b'B'));
        set_held_item(u64::from(gear::K_BINOCULARS));
        assert_eq!(held_item(), u64::from(gear::K_BINOCULARS));
        set_held_item(0);
        assert_eq!(held_item(), 0);
        {
            let mut backend = ProdBackend;
            assert!(backend.body_weapons());
            assert!(backend.body_points_all());
            assert_eq!(backend.point_key(), i32::from(b'B'));
        }
        assert!(!binoculars_up(0, 0));
        reset_for_tests();
    }
}
