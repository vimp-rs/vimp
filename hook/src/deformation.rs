use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::deformationsync;
use vimp_client::dentpacket;
use vimp_client::dentrestore::{self, GeometryRestore, RestoreBlock};
use vimp_client::dentsample::{self, Array};
use vimp_client::script_env_vehicle;
use vimp_client::scripts::env::Entity as EnvEntity;
use vimp_client::script_world;
use vimp_client::wire;

const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const IS_MODEL_A_VEHICLE: u64 = 0xD218_24F5_CAB0_9D98;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const TAKE_RECORD: u64 = 0x22F7_4E67_0A74_52D6;
const RELEASE_RECORD: u64 = 0x18E5_C220_4FFA_7A1F;
const OBJECT_FROM_REF_RVA: u32 = vimp_client::pendingguard::K_OBJECT_FROM_REF_RVA;
const MODEL_INFO_RVA: u32 = 0x4E9_29D0;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RawArray {
    capacity: u32,
    count: u32,
    data: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RawBlock {
    flags: u16,
    reserved: [u8; 6],
    points: RawArray,
    groups: RawArray,
}

#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RawRestoreBlock {
    geometry: RawBlock,
    extra: RawArray,
    reserved: [u8; 8],
}

const _: [(); 16] = [(); std::mem::size_of::<RawArray>()];
const _: [(); 40] = [(); std::mem::size_of::<RawBlock>()];
const _: [(); 64] = [(); std::mem::size_of::<RawRestoreBlock>()];
const _: [(); 16] = [(); std::mem::align_of::<RawRestoreBlock>()];

fn raw_array(a: &Array) -> RawArray {
    RawArray {
        capacity: a.capacity,
        count: a.count,
        data: a.data,
    }
}

fn raw_restore_block(data: &RestoreBlock) -> RawRestoreBlock {
    RawRestoreBlock {
        geometry: RawBlock {
            flags: data.geometry.flags,
            reserved: data.geometry.reserved,
            points: raw_array(&data.geometry.points),
            groups: raw_array(&data.geometry.groups),
        },
        extra: raw_array(&data.extra),
        reserved: data.reserved,
    }
}

pub trait Backend {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool;
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn resolve_entity(&mut self, a: u64, b: u64) -> u64;
    fn model_info_of(&mut self, index: u32) -> u64;
    fn shared_vehicle_net(&mut self, key: u64) -> Option<u16>;
    fn net_owner(&mut self, net: u16) -> Option<u32>;
    fn my_id(&mut self) -> u32;
    fn now_ms(&mut self) -> u64;
    fn rel_pending(&mut self) -> usize;
    fn tuning_blocked(&mut self, net: u16, now: u64) -> bool;
    fn visits(&mut self) -> Vec<deformationsync::Visit>;
    fn has_remote(&mut self, net: u16) -> bool;
    fn sent_vehicle_net(&mut self) -> u16;
    fn call_lookup(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn call_initialize(&mut self, addr: u64, fragment: u64, full: bool) -> Option<()>;
    fn call_controller_getter(&mut self, addr: u64, fragment: u64) -> Option<u64>;
    fn call_restore(&mut self, addr: u64, controller: u64, data: &RawRestoreBlock) -> Option<()>;
    fn call_refresh_argument(&mut self, addr: u64, tag: u64, arg: u64) -> Option<()>;
    fn call_refresh_fragment(&mut self, addr: u64, tag: u64) -> Option<()>;
    fn log(&mut self, line: &str);
}

fn head_for(rva: u32) -> Option<[u8; 16]> {
    if rva == dentrestore::K_OBJECT_FROM_REF.rva {
        return Some(dentrestore::K_OBJECT_FROM_REF.head);
    }
    if rva == dentrestore::K_REST_SOURCE.rva {
        return Some(dentrestore::K_REST_SOURCE.head);
    }
    for f in dentsample::K_GEOMETRY_FNS {
        if f.rva == rva {
            return Some(f.head);
        }
    }
    for f in dentrestore::K_RESTORE_CHECKS {
        if f.rva == rva {
            return Some(f.head);
        }
    }
    None
}

fn plausible_ptr(value: u64) -> bool {
    value > 0x10000 && value < 0x7FFF_FFFF_FFFF && (value & 7) == 0
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }

    fn cells(&mut self, key: u64) -> Option<(u64, u64)> {
        let (a, b) = self.backend.entity_of(key);
        (a != 0 || b != 0).then_some((a, b))
    }

    fn read_u32_at(&mut self, addr: u64) -> Option<u32> {
        let mut raw = [0u8; 4];
        self.backend
            .read_bytes(addr, &mut raw)
            .then(|| u32::from_le_bytes(raw))
    }

    fn read_u64_at(&mut self, addr: u64) -> Option<u64> {
        let mut raw = [0u8; 8];
        self.backend
            .read_bytes(addr, &mut raw)
            .then(|| u64::from_le_bytes(raw))
    }

    fn head_matches_at(&mut self, base: u64, rva: u32) -> bool {
        if base == 0 {
            return false;
        }
        let Some(head) = head_for(rva) else {
            return false;
        };
        let mut got = [0u8; 16];
        self.backend
            .read_bytes(base.wrapping_add(u64::from(rva)), &mut got)
            && got == head
    }

    fn raw_model_key(&mut self, a: u64, b: u64) -> u64 {
        let e = self.backend.resolve_entity(a, b);
        if e == 0 {
            return 0;
        }
        let dyn_ptr = match self.read_u64_at(e.wrapping_add(0x20)) {
            Some(v) if v != 0 => v,
            _ => return 0,
        };
        let idx = match self.read_u32_at(dyn_ptr.wrapping_add(0x5C)) {
            Some(v) => v,
            None => return 0,
        };
        let mi = self.backend.model_info_of(idx);
        if mi == 0 {
            return 0;
        }
        self.read_u64_at(mi.wrapping_add(0x60)).unwrap_or(0)
    }
}

struct SampleHost<'a, 'b, B: Backend> {
    host: &'a mut Host<'b, B>,
}

impl<'a, 'b, B: Backend> dentsample::Host for SampleHost<'a, 'b, B> {
    fn game_base(&mut self) -> u64 {
        self.host.backend.game_base()
    }

    fn game_version(&mut self) -> u32 {
        self.host.backend.game_version()
    }

    fn head_matches(&mut self, rva: u32) -> bool {
        let base = self.host.backend.game_base();
        self.host.head_matches_at(base, rva)
    }

    fn read_bytes(&mut self, addr: u64, len: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len];
        if self.host.backend.read_bytes(addr, &mut buf) {
            Some(buf)
        } else {
            None
        }
    }

    fn plausible_ptr(&mut self, p: u64) -> bool {
        plausible_ptr(p)
    }
}

impl<'a, B: Backend> dentrestore::Host for Host<'a, B> {
    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn game_version(&mut self) -> u32 {
        self.backend.game_version()
    }

    fn head_matches(&mut self, base: u64, rva: u32) -> bool {
        self.head_matches_at(base, rva)
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        self.backend.read_bytes(addr, out)
    }

    fn plausible_ptr(&mut self, value: u64) -> bool {
        plausible_ptr(value)
    }

    fn entity_valid(&mut self, entity: u64) -> bool {
        self.cells(entity).is_some()
    }

    fn vehicle_object(&mut self, entity: u64) -> Option<(u64, u32)> {
        let (a, b) = self.cells(entity)?;
        let object = self.backend.resolve_entity(a, b);
        if object == 0 {
            return None;
        }
        let id = self.read_u32_at(object.wrapping_add(0x9C))?;
        ((id & 0x3E_0000) == 0x4_0000).then_some((object, id))
    }

    fn does_entity_exist(&mut self, entity: u64) -> bool {
        let Some((a, b)) = self.cells(entity) else {
            return false;
        };
        self.backend
            .call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn vehicle_model_of(&mut self, entity: u64) -> Option<u64> {
        let Some((a, b)) = self.cells(entity) else {
            return Some(0);
        };
        let by_native = self
            .backend
            .call_native(GET_ENTITY_MODEL, &[a, b])
            .map(|r| r[0])
            .unwrap_or(0);
        if by_native != 0 {
            if let Some(r) = self.backend.call_native(IS_MODEL_A_VEHICLE, &[by_native]) {
                if r[0] != 0 {
                    return Some(by_native);
                }
            }
        }
        let by_reader = self.raw_model_key(a, b);
        Some(if by_reader != 0 { by_reader } else { by_native })
    }

    fn take_record(&mut self, entity: u64) -> u32 {
        let Some((a, b)) = self.cells(entity) else {
            return 0;
        };
        self.backend
            .call_native(TAKE_RECORD, &[a, b])
            .map(|r| r[0] as u32)
            .unwrap_or(0)
    }

    fn release_record(&mut self, id: u32) -> bool {
        self.backend
            .call_native(RELEASE_RECORD, &[u64::from(id)])
            .is_some()
    }

    fn sample_record(&mut self, key: u32, out: &mut Vec<u8>) -> Result<(), &'static str> {
        let mut sh = SampleHost { host: self };
        let bytes = dentsample::sample(&mut sh, key)?;
        out.clear();
        out.extend_from_slice(&bytes);
        Ok(())
    }

    fn call_fragment_component(&mut self, base: u64, id: u32) -> Option<u64> {
        let addr = base.wrapping_add(u64::from(dentrestore::K_FRAGMENT_COMPONENT_RVA));
        self.backend.call_lookup(addr, id)
    }

    fn call_initialize(&mut self, addr: u64, fragment: u64, full: bool) -> Option<()> {
        self.backend.call_initialize(addr, fragment, full)
    }

    fn call_controller_getter(&mut self, addr: u64, fragment: u64) -> Option<u64> {
        self.backend.call_controller_getter(addr, fragment)
    }

    fn call_vehicle_component(&mut self, base: u64, id: u32) -> Option<u64> {
        let addr = base.wrapping_add(u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA));
        self.backend.call_lookup(addr, id)
    }

    fn call_restore_geometry(
        &mut self,
        base: u64,
        controller: u64,
        data: &RestoreBlock,
    ) -> Option<()> {
        let raw = raw_restore_block(data);
        let addr = base.wrapping_add(u64::from(dentrestore::K_RESTORE_GEOMETRY_RVA));
        self.backend.call_restore(addr, controller, &raw)
    }

    fn call_refresh_argument(&mut self, base: u64, tag: u64, arg: u64) -> Option<()> {
        let addr = base.wrapping_add(u64::from(dentrestore::K_REFRESH_ARGUMENT_RVA));
        self.backend.call_refresh_argument(addr, tag, arg)
    }

    fn call_refresh_fragment(&mut self, base: u64, tag: u64) -> Option<()> {
        let addr = base.wrapping_add(u64::from(dentrestore::K_REFRESH_FRAGMENT_RVA));
        self.backend.call_refresh_fragment(addr, tag)
    }
}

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

pub struct ProdBackend;

impl Backend for ProdBackend {
    fn game_base(&mut self) -> u64 {
        crate::session::app().game_base.load(Ordering::Acquire) as u64
    }

    fn game_version(&mut self) -> u32 {
        crate::session::app().game_build.load(Ordering::Acquire)
    }

    fn entity_of(&mut self, key: u64) -> (u64, u64) {
        let e = crate::script_worker::entity_of(key);
        (e.a, e.b)
    }

    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
        if out.is_empty() {
            return true;
        }
        if !readable(at, out.len()) {
            return false;
        }
        let dst = out.as_mut_ptr();
        let len = out.len();
        crate::natives::guard_call(move || unsafe {
            std::ptr::copy_nonoverlapping(at as *const u8, dst, len);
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

    fn resolve_entity(&mut self, a: u64, b: u64) -> u64 {
        let base = self.game_base();
        if base == 0 {
            return 0;
        }
        let ptr = base.wrapping_add(u64::from(OBJECT_FROM_REF_RVA)) as usize;
        let handle = crate::api::Entity { a, b };
        let mut out = 0u64;
        let slot = &mut out;
        let ok = crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*const crate::api::Entity) -> u64 =
                std::mem::transmute(ptr);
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
        let ok = crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u32) -> u64 = std::mem::transmute(ptr);
            *slot = f(index);
        });
        if ok.is_ok() {
            out
        } else {
            0
        }
    }

    fn shared_vehicle_net(&mut self, key: u64) -> Option<u16> {
        crate::script_worker::shared_vehicle_net(key)
    }

    fn net_owner(&mut self, net: u16) -> Option<u32> {
        crate::script_worker::net_owner(net).map(u32::from)
    }

    fn my_id(&mut self) -> u32 {
        u32::from(crate::script_worker::world_my_id())
    }

    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn rel_pending(&mut self) -> usize {
        crate::session::app().net_pending.load(Ordering::Relaxed)
    }

    fn tuning_blocked(&mut self, net: u16, now: u64) -> bool {
        crate::tuningsync::blocked(net, now)
    }

    fn visits(&mut self) -> Vec<deformationsync::Visit> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        visits_of(&state.world)
    }

    fn has_remote(&mut self, net: u16) -> bool {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.remotes.contains_key(&net)
    }

    fn sent_vehicle_net(&mut self) -> u16 {
        0
    }

    fn call_lookup(&mut self, addr: u64, id: u32) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u32) -> u64 = std::mem::transmute(ptr);
            *slot = f(id);
        })
        .ok()?;
        Some(out)
    }

    fn call_initialize(&mut self, addr: u64, fragment: u64, full: bool) -> Option<()> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, bool) = std::mem::transmute(ptr);
            f(fragment, full);
        })
        .ok()
    }

    fn call_controller_getter(&mut self, addr: u64, fragment: u64) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64) -> u64 = std::mem::transmute(ptr);
            *slot = f(fragment);
        })
        .ok()?;
        Some(out)
    }

    fn call_restore(&mut self, addr: u64, controller: u64, data: &RawRestoreBlock) -> Option<()> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let data_ptr = data as *const RawRestoreBlock as *mut RawRestoreBlock;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, *mut RawRestoreBlock) =
                std::mem::transmute(ptr);
            f(controller, data_ptr);
        })
        .ok()
    }

    fn call_refresh_argument(&mut self, addr: u64, tag: u64, arg: u64) -> Option<()> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, u64) = std::mem::transmute(ptr);
            f(tag, arg);
        })
        .ok()
    }

    fn call_refresh_fragment(&mut self, addr: u64, tag: u64) -> Option<()> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64) = std::mem::transmute(ptr);
            f(tag);
        })
        .ok()
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

fn visits_of(world: &script_world::World) -> Vec<deformationsync::Visit> {
    let mut out = Vec::new();
    for mv in world.my_vehicles.values() {
        out.push(deformationsync::Visit {
            net: mv.net,
            vehicle: mv.entity,
            local: true,
        });
    }
    for sv in world.traffic.values() {
        out.push(deformationsync::Visit {
            net: sv.net,
            vehicle: sv.entity,
            local: true,
        });
    }
    for (&net, rm) in &world.remotes {
        if rm.kind == wire::ENTITY_VEHICLE && rm.spawned && !rm.left {
            out.push(deformationsync::Visit {
                net,
                vehicle: rm.ped,
                local: false,
            });
        }
    }
    out
}

static GEOMETRY: Mutex<Option<GeometryRestore>> = Mutex::new(None);
static SYNC: Mutex<Option<deformationsync::State>> = Mutex::new(None);

#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn lock_tests() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *GEOMETRY.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *SYNC.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn get_deformation(vehicle: EnvEntity, out: &mut Vec<u8>) -> Option<String> {
    let mut guard = GEOMETRY.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(GeometryRestore::new);
    let key = crate::script_worker::key_of(vehicle);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    script_env_vehicle::get_deformation(state, &mut host, key, out)
}

pub fn set_deformation(vehicle: EnvEntity, data: &[u8]) -> Option<String> {
    let mut guard = SYNC.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(deformationsync::State::default);
    let key = crate::script_worker::key_of(vehicle);
    let mut backend = ProdBackend;
    let mut host = SyncHost::new(&mut backend);
    script_env_vehicle::set_deformation(state, &mut host, key, data)
}

pub(crate) fn invalidate(net: u16, now: u64) {
    let mut guard = SYNC.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(state) = guard.as_mut() {
        state.invalidate(net, now);
    }
}

pub struct SyncHost<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> SyncHost<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        SyncHost { backend }
    }
}

impl<'a, B: Backend> deformationsync::Host for SyncHost<'a, B> {
    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn available(&mut self) -> bool {
        let mut guard = GEOMETRY.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get_or_insert_with(GeometryRestore::new);
        let mut host = Host::new(&mut *self.backend);
        state.available(&mut host)
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        if let Ok(mut out) = crate::session::app().script_out.lock() {
            out.push((kind, body.to_vec()));
        }
    }

    fn decode(&mut self, packet: &[u8], model: u64) -> Result<(), &'static str> {
        let mut shape = dentpacket::Shape::default();
        dentpacket::decode(packet, model, &mut shape)
    }

    fn restore(&mut self, vehicle: u64, data: &[u8]) -> Result<(), &'static str> {
        let mut guard = GEOMETRY.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get_or_insert_with(GeometryRestore::new);
        let mut host = Host::new(&mut *self.backend);
        state.restore(&mut host, vehicle, data)
    }

    fn capture(&mut self, vehicle: u64) -> Result<Vec<u8>, &'static str> {
        let mut guard = GEOMETRY.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get_or_insert_with(GeometryRestore::new);
        let mut host = Host::new(&mut *self.backend);
        let mut out = Vec::new();
        state.capture(&mut host, vehicle, &mut out)?;
        Ok(out)
    }

    fn shared_vehicle_net(&mut self, vehicle: u64) -> (u16, bool) {
        match self.backend.shared_vehicle_net(vehicle) {
            Some(net) => (net, true),
            None => (0, false),
        }
    }

    fn is_owner(&mut self, net: u16) -> bool {
        let me = self.backend.my_id();
        me > 0 && self.backend.net_owner(net) == Some(me)
    }

    fn rel_pending(&mut self) -> usize {
        self.backend.rel_pending()
    }

    fn tuning_blocked(&mut self, net: u16, now: u64) -> bool {
        self.backend.tuning_blocked(net, now)
    }

    fn visits(&mut self) -> Vec<deformationsync::Visit> {
        self.backend.visits()
    }

    fn has_remote(&mut self, net: u16) -> bool {
        self.backend.has_remote(net)
    }

    fn sent_vehicle_net(&mut self) -> u16 {
        self.backend.sent_vehicle_net()
    }

    fn log(&mut self, line: &str) {
        self.backend.log(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::deformationsync::Host as _;
    use vimp_client::dentrestore::Host as _;
    use vimp_client::dentsample::{Block, K_BLOCK_OFFSET, K_CAPTURE_FLAGS, K_COUNT_RVA, K_KEY_OFFSET, K_MASK, K_TABLE_RVA};
    use vimp_client::script_world::{NetEntity, World, WorldRemote};

    const BASE: u64 = 0x1_4000_0000;
    const KEY: u64 = 7;
    const CELL_A: u64 = 0x1111;
    const CELL_B: u64 = 0x2222;
    const OBJECT: u64 = 0x3000_0000;
    const ID: u32 = 0x4_002A;
    const MODEL: u64 = 0xFEDC_BA98_7654_3210;
    const RAW_MODEL: u64 = 0x1122_3344_5566_7788;
    const DYN: u64 = 0x3100_0000;
    const MODEL_INFO: u64 = 0x3200_0000;
    const MODEL_INDEX: u32 = 9;
    const COMPONENT: u64 = 0x4000_0000;
    const FRAGMENT: u64 = 0x4100_0000;
    const TABLE: u64 = 0x4200_0000;
    const BODY: u64 = 0x4300_0000;
    const CONTROLLER: u64 = 0x4400_0000;
    const TOPOLOGY: u64 = 0x4500_0000;
    const DESCRIPTORS: u64 = 0x4600_0000;
    const XYZ: u64 = 0x4700_0000;
    const REST: u64 = 0x4800_0000;
    const INIT_ADDR: u64 = BASE + 0x10_0000;
    const GET_ADDR: u64 = BASE + 0x20_0000;
    const TAG: u64 = OBJECT | 5;
    const RECORD: u64 = 0x5000_0000;
    const REC_KEY: u32 = 0x4242;
    const RECORD_TABLE: u64 = 0x5100_0000;

    fn all_guards() -> Vec<(u32, &'static str, [u8; 16])> {
        let mut out = Vec::new();
        out.push((
            dentrestore::K_OBJECT_FROM_REF.rva,
            dentrestore::K_OBJECT_FROM_REF.what,
            dentrestore::K_OBJECT_FROM_REF.head,
        ));
        for f in dentsample::K_GEOMETRY_FNS {
            out.push((f.rva, f.what, f.head));
        }
        out.push((
            dentrestore::K_REST_SOURCE.rva,
            dentrestore::K_REST_SOURCE.what,
            dentrestore::K_REST_SOURCE.head,
        ));
        for f in dentrestore::K_RESTORE_CHECKS {
            out.push((f.rva, f.what, f.head));
        }
        out
    }

    struct Mock {
        base: u64,
        version: u32,
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        entities: BTreeMap<u64, (u64, u64)>,
        resolve_reply: u64,
        model_info_reply: u64,
        model_info_calls: Vec<u32>,
        resolve_calls: Vec<(u64, u64)>,
        native_replies: BTreeMap<u64, Option<[u64; 4]>>,
        missing_natives: BTreeSet<u64>,
        native_calls: Vec<(u64, Vec<u64>)>,
        lookup_replies: BTreeMap<(u64, u32), Option<u64>>,
        lookup_calls: Vec<(u64, u32)>,
        init_reply: Option<()>,
        init_calls: Vec<(u64, u64, bool)>,
        getter_reply: Option<u64>,
        getter_calls: Vec<(u64, u64)>,
        restore_reply: Option<()>,
        restore_calls: Vec<(u64, u64, RawRestoreBlock)>,
        refresh_arg_reply: Option<()>,
        refresh_arg_calls: Vec<(u64, u64, u64)>,
        refresh_frag_reply: Option<()>,
        refresh_frag_calls: Vec<(u64, u64)>,
        shared: Option<u16>,
        shared_calls: Vec<u64>,
        owner: Option<u32>,
        owner_calls: Vec<u16>,
        my: u32,
        now: u64,
        rel: usize,
        tuning_block: bool,
        visits_reply: Vec<deformationsync::Visit>,
        remotes: BTreeSet<u16>,
        sent: u16,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                base: BASE,
                version: dentrestore::K_BUILD,
                mem: BTreeMap::new(),
                reads: Vec::new(),
                entities: BTreeMap::new(),
                resolve_reply: 0,
                model_info_reply: 0,
                model_info_calls: Vec::new(),
                resolve_calls: Vec::new(),
                native_replies: BTreeMap::new(),
                missing_natives: BTreeSet::new(),
                native_calls: Vec::new(),
                lookup_replies: BTreeMap::new(),
                lookup_calls: Vec::new(),
                init_reply: Some(()),
                init_calls: Vec::new(),
                getter_reply: None,
                getter_calls: Vec::new(),
                restore_reply: Some(()),
                restore_calls: Vec::new(),
                refresh_arg_reply: Some(()),
                refresh_arg_calls: Vec::new(),
                refresh_frag_reply: Some(()),
                refresh_frag_calls: Vec::new(),
                shared: None,
                shared_calls: Vec::new(),
                owner: None,
                owner_calls: Vec::new(),
                my: 0,
                now: 1000,
                rel: 0,
                tuning_block: false,
                visits_reply: Vec::new(),
                remotes: BTreeSet::new(),
                sent: 0,
                logs: Vec::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u16(&mut self, addr: u64, v: u16) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        fn native(&mut self, id: u64, reply: [u64; 4]) {
            self.native_replies.insert(id, Some(reply));
        }

        fn put_heads(&mut self) {
            for (rva, _, head) in all_guards() {
                self.put(BASE.wrapping_add(u64::from(rva)), &head);
            }
        }

        fn put_point(&mut self, addr: u64, p: [f32; 3]) {
            for (i, v) in p.iter().enumerate() {
                self.put(addr + (i * 4) as u64, &v.to_le_bytes());
            }
        }

        fn setup_vehicle(&mut self) {
            self.entities.insert(KEY, (CELL_A, CELL_B));
            self.resolve_reply = OBJECT;
            self.put_u32(OBJECT.wrapping_add(0x9C), ID);
            self.native(GET_ENTITY_MODEL, [MODEL, 0, 0, 0]);
            self.native(IS_MODEL_A_VEHICLE, [1, 0, 0, 0]);
            self.native(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        }

        fn setup_empty_sample(&mut self) {
            self.put_u32(BASE + u64::from(K_COUNT_RVA), 1);
            self.put_u64(BASE + u64::from(K_TABLE_RVA), RECORD_TABLE);
            self.put_u64(RECORD_TABLE, RECORD);
            self.put_u64(RECORD, K_MASK);
            self.put_u32(RECORD + K_KEY_OFFSET, REC_KEY);
            let mut b = [0u8; 40];
            b[0..2].copy_from_slice(&K_CAPTURE_FLAGS.to_le_bytes());
            self.put(RECORD + K_BLOCK_OFFSET, &b);
            self.native(TAKE_RECORD, [u64::from(REC_KEY), 0, 0, 0]);
            self.native(RELEASE_RECORD, [0, 0, 0, 0]);
        }

        fn setup_geometry(&mut self) {
            self.put_heads();
            self.setup_vehicle();
            self.lookup_replies.insert(
                (BASE + u64::from(dentrestore::K_FRAGMENT_COMPONENT_RVA), ID),
                Some(COMPONENT),
            );
            self.lookup_replies.insert(
                (BASE + u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA), ID),
                Some(0),
            );
            self.put_u64(COMPONENT + 0x18, FRAGMENT);
            self.put_u64(FRAGMENT, TABLE);
            self.put_u64(TABLE + 0x180, INIT_ADDR);
            self.put_u64(TABLE + 0x1B0, GET_ADDR);
            self.getter_reply = Some(CONTROLLER);
            self.put_u16(CONTROLLER + 0x98, 0);
            self.put_u64(CONTROLLER + 0x78, TOPOLOGY);
            self.put_u32(CONTROLLER + 0x13C, 2);
            self.put_u64(CONTROLLER + 0x140, XYZ);
            self.put_u64(TOPOLOGY + 0x30, DESCRIPTORS);
            self.put_u16(TOPOLOGY + 0x38, 1);
            self.put_u64(TOPOLOGY + 0x40, REST);
            let mut row = [0u8; 22];
            row[0] = 4;
            row[4..6].copy_from_slice(&2u16.to_le_bytes());
            row[6..8].copy_from_slice(&0u16.to_le_bytes());
            self.put(DESCRIPTORS, &row);
            self.put_point(REST, [1.0, 2.0, 3.0]);
            self.put_point(REST + 12, [4.0, 5.0, 6.0]);
        }
    }

    impl Backend for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.version
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.entities.get(&key).copied().unwrap_or((0, 0))
        }

        fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
            self.reads.push((at, out.len()));
            let mut buf = Vec::with_capacity(out.len());
            for i in 0..out.len() {
                let Some(b) = self.mem.get(&at.wrapping_add(i as u64)) else {
                    return false;
                };
                buf.push(*b);
            }
            out.copy_from_slice(&buf);
            true
        }

        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.native_calls.push((id, args.to_vec()));
            if self.missing_natives.contains(&id) {
                return None;
            }
            self.native_replies.get(&id).copied().flatten()
        }

        fn resolve_entity(&mut self, a: u64, b: u64) -> u64 {
            self.resolve_calls.push((a, b));
            self.resolve_reply
        }

        fn model_info_of(&mut self, index: u32) -> u64 {
            self.model_info_calls.push(index);
            self.model_info_reply
        }

        fn shared_vehicle_net(&mut self, key: u64) -> Option<u16> {
            self.shared_calls.push(key);
            self.shared
        }

        fn net_owner(&mut self, net: u16) -> Option<u32> {
            self.owner_calls.push(net);
            self.owner
        }

        fn my_id(&mut self) -> u32 {
            self.my
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn rel_pending(&mut self) -> usize {
            self.rel
        }

        fn tuning_blocked(&mut self, _net: u16, _now: u64) -> bool {
            self.tuning_block
        }

        fn visits(&mut self) -> Vec<deformationsync::Visit> {
            self.visits_reply.clone()
        }

        fn has_remote(&mut self, net: u16) -> bool {
            self.remotes.contains(&net)
        }

        fn sent_vehicle_net(&mut self) -> u16 {
            self.sent
        }

        fn call_lookup(&mut self, addr: u64, id: u32) -> Option<u64> {
            self.lookup_calls.push((addr, id));
            self.lookup_replies.get(&(addr, id)).copied().flatten()
        }

        fn call_initialize(&mut self, addr: u64, fragment: u64, full: bool) -> Option<()> {
            self.init_calls.push((addr, fragment, full));
            self.init_reply
        }

        fn call_controller_getter(&mut self, addr: u64, fragment: u64) -> Option<u64> {
            self.getter_calls.push((addr, fragment));
            self.getter_reply
        }

        fn call_restore(&mut self, addr: u64, controller: u64, data: &RawRestoreBlock) -> Option<()> {
            self.restore_calls.push((addr, controller, *data));
            self.restore_reply
        }

        fn call_refresh_argument(&mut self, addr: u64, tag: u64, arg: u64) -> Option<()> {
            self.refresh_arg_calls.push((addr, tag, arg));
            self.refresh_arg_reply
        }

        fn call_refresh_fragment(&mut self, addr: u64, tag: u64) -> Option<()> {
            self.refresh_frag_calls.push((addr, tag));
            self.refresh_frag_reply
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn shape_bytes(groups: &[u16], points: &[[f32; 3]], model: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"VDF1");
        out.extend_from_slice(&dentrestore::K_BUILD.to_le_bytes());
        out.extend_from_slice(&model.to_le_bytes());
        out.extend_from_slice(&(groups.len() as u32).to_le_bytes());
        out.extend_from_slice(&(points.len() as u32).to_le_bytes());
        for &g in groups {
            out.extend_from_slice(&g.to_le_bytes());
        }
        for p in points {
            for v in p {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }

    fn shape_sample() -> dentpacket::Shape {
        dentpacket::Shape {
            groups: vec![0],
            points: vec![dentpacket::Point::default(); 2],
        }
    }

    fn block() -> RestoreBlock {
        RestoreBlock {
            geometry: Block {
                flags: 0x10,
                reserved: [1, 2, 3, 4, 5, 6],
                points: Array {
                    capacity: 2,
                    count: 2,
                    data: 0xDEAD_1000,
                },
                groups: Array {
                    capacity: 1,
                    count: 1,
                    data: 0xDEAD_2000,
                },
            },
            extra: Array::default(),
            reserved: [7, 8, 9, 10, 11, 12, 13, 14],
        }
    }

    #[test]
    fn available_checks_every_guard_head_and_build() {
        let _serial = lock_tests();
        let guards = all_guards();
        assert_eq!(guards.len(), 17);
        let mut mock = Mock::new();
        mock.put_heads();
        let mut geo = GeometryRestore::new();
        {
            let mut host = Host::new(&mut mock);
            assert!(geo.available(&mut host));
            assert_eq!(host.backend.reads.len(), 17);
        }
        assert!(mock.logs.is_empty());

        for bad in 0..guards.len() {
            let mut mock = Mock::new();
            mock.put_heads();
            let (rva, what, _) = guards[bad];
            let lo = u64::from(rva);
            let addr = (0..16u64)
                .map(|o| BASE + lo + o)
                .find(|&candidate| {
                    guards.iter().enumerate().all(|(j, &(other, _, _))| {
                        j == bad
                            || candidate < BASE + u64::from(other)
                            || candidate >= BASE + u64::from(other) + 16
                    })
                })
                .expect("unique guard byte");
            mock.mem.remove(&addr);
            let mut geo = GeometryRestore::new();
            let mut host = Host::new(&mut mock);
            assert!(!geo.available(&mut host));
            assert_eq!(
                host.backend.logs,
                vec![format!(
                    "deformation: disabled, {} at +0x{:08X} did not match",
                    what, rva
                )]
            );
        }

        let mut mock = Mock::new();
        mock.put_heads();
        let mut host = Host::new(&mut mock);
        assert!(!host.head_matches(BASE, 0x1234));

        let mut mock = Mock::new();
        mock.base = 0;
        let mut geo = GeometryRestore::new();
        let mut host = Host::new(&mut mock);
        assert!(!geo.available(&mut host));
        assert_eq!(host.backend.logs, vec!["deformation: unsupported game build"]);
        assert!(host.backend.reads.is_empty());

        let mut mock = Mock::new();
        mock.version = dentrestore::K_BUILD + 1;
        mock.put_heads();
        let mut geo = GeometryRestore::new();
        let mut host = Host::new(&mut mock);
        assert!(!geo.available(&mut host));
        assert_eq!(host.backend.logs, vec!["deformation: unsupported game build"]);
        assert!(host.backend.reads.is_empty());
    }

    #[test]
    fn vehicle_model_uses_native_then_reader_fallback() {
        let mut mock = Mock::new();
        mock.setup_vehicle();
        let mut host = Host::new(&mut mock);
        assert_eq!(dentrestore::vehicle_model(&mut host, KEY), (MODEL, OBJECT, ID));
        assert_eq!(
            host.backend.native_calls,
            vec![
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (GET_ENTITY_MODEL, vec![CELL_A, CELL_B]),
                (IS_MODEL_A_VEHICLE, vec![MODEL]),
            ]
        );

        let mut mock = Mock::new();
        mock.setup_vehicle();
        mock.native(GET_ENTITY_MODEL, [0, 0, 0, 0]);
        mock.put_u64(OBJECT.wrapping_add(0x20), 0x3400_0000);
        mock.put_u32(0x3400_0000u64.wrapping_add(0x5C), MODEL_INDEX);
        mock.model_info_reply = MODEL_INFO;
        mock.put_u64(MODEL_INFO.wrapping_add(0x60), RAW_MODEL);
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::vehicle_model(&mut host, KEY),
            (RAW_MODEL, OBJECT, ID)
        );
        assert_eq!(host.backend.model_info_calls, vec![MODEL_INDEX]);

        let mut mock = Mock::new();
        mock.setup_vehicle();
        mock.native(GET_ENTITY_MODEL, [MODEL, 0, 0, 0]);
        mock.native(IS_MODEL_A_VEHICLE, [0, 0, 0, 0]);
        mock.put_u64(OBJECT.wrapping_add(0x20), 0x3400_0000);
        mock.put_u32(0x3400_0000u64.wrapping_add(0x5C), MODEL_INDEX);
        mock.model_info_reply = MODEL_INFO;
        mock.put_u64(MODEL_INFO.wrapping_add(0x60), RAW_MODEL);
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::vehicle_model(&mut host, KEY),
            (RAW_MODEL, OBJECT, ID)
        );

        let mut mock = Mock::new();
        mock.setup_vehicle();
        mock.missing_natives.insert(GET_ENTITY_MODEL);
        mock.put_u64(OBJECT.wrapping_add(0x20), 0x3400_0000);
        mock.put_u32(0x3400_0000u64.wrapping_add(0x5C), MODEL_INDEX);
        mock.model_info_reply = MODEL_INFO;
        mock.put_u64(MODEL_INFO.wrapping_add(0x60), RAW_MODEL);
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::vehicle_model(&mut host, KEY),
            (RAW_MODEL, OBJECT, ID)
        );

        let mut mock = Mock::new();
        mock.setup_vehicle();
        mock.put_u64(OBJECT.wrapping_add(0x20), DYN);
        mock.put_u64(DYN.wrapping_add(0x20), 0);
        let mut host = Host::new(&mut mock);
        assert_eq!(dentrestore::vehicle_model(&mut host, KEY), (MODEL, OBJECT, ID));

        let mut mock = Mock::new();
        mock.setup_vehicle();
        mock.native(GET_ENTITY_MODEL, [0, 0, 0, 0]);
        mock.put_u64(OBJECT.wrapping_add(0x20), 0x3400_0000);
        mock.put_u32(0x3400_0000u64.wrapping_add(0x5C), MODEL_INDEX);
        mock.model_info_reply = 0;
        let mut host = Host::new(&mut mock);
        assert_eq!(dentrestore::vehicle_model(&mut host, KEY), (0, OBJECT, ID));

        let mut mock = Mock::new();
        mock.entities.insert(KEY, (CELL_A, CELL_B));
        mock.resolve_reply = OBJECT;
        mock.put_u32(OBJECT.wrapping_add(0x9C), 0x2_002A);
        let mut host = Host::new(&mut mock);
        assert_eq!(dentrestore::vehicle_model(&mut host, KEY), (0, 0, 0));

        let mut mock = Mock::new();
        let mut host = Host::new(&mut mock);
        assert_eq!(dentrestore::vehicle_model(&mut host, 99), (0, 0, 0));
    }

    #[test]
    fn vehicle_object_and_existence_checks_use_entity_cells() {
        let mut mock = Mock::new();
        mock.setup_vehicle();
        mock.missing_natives.insert(DOES_ENTITY_EXIST);
        let mut host = Host::new(&mut mock);
        assert_eq!(host.vehicle_object(KEY), Some((OBJECT, ID)));
        assert!(!host.does_entity_exist(KEY));
        assert!(!host.does_entity_exist(99));

        let mut mock = Mock::new();
        mock.entities.insert(KEY, (CELL_A, CELL_B));
        mock.resolve_reply = 0;
        let mut host = Host::new(&mut mock);
        assert_eq!(host.vehicle_object(KEY), None);
        assert_eq!(host.take_record(KEY), 0);
        assert_eq!(host.take_record(99), 0);

        let mut mock = Mock::new();
        mock.setup_vehicle();
        mock.native(DOES_ENTITY_EXIST, [0, 0, 0, 0]);
        let mut host = Host::new(&mut mock);
        assert!(!host.does_entity_exist(KEY));

        let mut mock = Mock::new();
        mock.setup_vehicle();
        mock.native(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        let mut host = Host::new(&mut mock);
        assert!(host.does_entity_exist(KEY));
    }

    #[test]
    fn capture_builds_vdf1_from_sampled_record_and_releases_it() {
        let mut mock = Mock::new();
        mock.put_heads();
        mock.setup_vehicle();
        mock.setup_empty_sample();
        let mut geo = GeometryRestore::new();
        let mut out = vec![9u8];
        let mut host = Host::new(&mut mock);
        assert_eq!(
            script_env_vehicle::get_deformation(&mut geo, &mut host, KEY, &mut out),
            None
        );
        let mut want = Vec::new();
        want.extend_from_slice(b"VDF1");
        want.extend_from_slice(&dentrestore::K_BUILD.to_le_bytes());
        want.extend_from_slice(&MODEL.to_le_bytes());
        want.extend_from_slice(&[0u8; 8]);
        assert_eq!(out, want);
        assert_eq!(
            host.backend.native_calls,
            vec![
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (GET_ENTITY_MODEL, vec![CELL_A, CELL_B]),
                (IS_MODEL_A_VEHICLE, vec![MODEL]),
                (TAKE_RECORD, vec![CELL_A, CELL_B]),
                (RELEASE_RECORD, vec![u64::from(REC_KEY)]),
            ]
        );
        assert!(host.backend.logs.is_empty());
    }

    #[test]
    fn capture_reports_gate_model_record_release_and_sample_errors() {
        let mut mock = Mock::new();
        mock.base = 0;
        let mut geo = GeometryRestore::new();
        let mut out = vec![9u8];
        let mut host = Host::new(&mut mock);
        assert_eq!(
            script_env_vehicle::get_deformation(&mut geo, &mut host, KEY, &mut out),
            Some("unverified game build".to_string())
        );
        assert!(out.is_empty());
        assert_eq!(mock.logs, vec!["deformation: unsupported game build"]);

        let mut mock = Mock::new();
        mock.put_heads();
        let mut geo = GeometryRestore::new();
        let mut out = vec![9u8];
        let mut host = Host::new(&mut mock);
        assert_eq!(
            script_env_vehicle::get_deformation(&mut geo, &mut host, KEY, &mut out),
            Some("invalid vehicle".to_string())
        );
        assert!(out.is_empty());

        let mut mock = Mock::new();
        mock.put_heads();
        mock.setup_vehicle();
        mock.missing_natives.insert(TAKE_RECORD);
        let mut geo = GeometryRestore::new();
        let mut out = vec![9u8];
        let mut host = Host::new(&mut mock);
        assert_eq!(
            script_env_vehicle::get_deformation(&mut geo, &mut host, KEY, &mut out),
            Some("capture failed".to_string())
        );
        assert!(out.is_empty());

        let mut mock = Mock::new();
        mock.put_heads();
        mock.setup_vehicle();
        mock.setup_empty_sample();
        mock.missing_natives.insert(RELEASE_RECORD);
        let mut geo = GeometryRestore::new();
        let mut out = vec![9u8];
        let mut host = Host::new(&mut mock);
        assert_eq!(
            script_env_vehicle::get_deformation(&mut geo, &mut host, KEY, &mut out),
            Some("record release failed".to_string())
        );
        assert!(out.is_empty());

        let mut mock = Mock::new();
        mock.put_heads();
        mock.setup_vehicle();
        mock.setup_empty_sample();
        mock.put_u64(RECORD, K_MASK + 1);
        let mut geo = GeometryRestore::new();
        let mut out = vec![9u8];
        let mut host = Host::new(&mut mock);
        assert_eq!(
            script_env_vehicle::get_deformation(&mut geo, &mut host, KEY, &mut out),
            Some("unsupported condition record".to_string())
        );
        assert!(out.is_empty());
        assert_eq!(
            host.backend.native_calls.last(),
            Some(&(RELEASE_RECORD, vec![u64::from(REC_KEY)]))
        );

        let mut mock = Mock::new();
        mock.put_heads();
        mock.setup_vehicle();
        mock.setup_empty_sample();
        mock.put_u32(BASE + u64::from(K_COUNT_RVA), 0);
        let mut geo = GeometryRestore::new();
        let mut out = Vec::new();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            script_env_vehicle::get_deformation(&mut geo, &mut host, KEY, &mut out),
            Some("no record table".to_string())
        );
        assert!(out.is_empty());
    }

    #[test]
    fn ffi_restore_block_layout_conversion_and_pointer_arguments() {
        let _serial = lock_tests();
        let b = block();
        let raw = raw_restore_block(&b);
        assert_eq!(std::mem::size_of::<RawArray>(), 16);
        assert_eq!(std::mem::size_of::<RawBlock>(), 40);
        assert_eq!(std::mem::size_of::<RawRestoreBlock>(), 64);
        assert_eq!(std::mem::align_of::<RawRestoreBlock>(), 16);
        assert_eq!(std::mem::offset_of!(RawArray, data), 8);
        assert_eq!(std::mem::offset_of!(RawBlock, points), 8);
        assert_eq!(std::mem::offset_of!(RawBlock, groups), 24);
        assert_eq!(std::mem::offset_of!(RawRestoreBlock, extra), 40);
        assert_eq!(std::mem::offset_of!(RawRestoreBlock, reserved), 56);
        assert_eq!(raw.geometry.flags, 0x10);
        assert_eq!(raw.geometry.reserved, [1, 2, 3, 4, 5, 6]);
        assert_eq!(raw.geometry.points.capacity, 2);
        assert_eq!(raw.geometry.points.count, 2);
        assert_eq!(raw.geometry.points.data, 0xDEAD_1000);
        assert_eq!(raw.geometry.groups.capacity, 1);
        assert_eq!(raw.geometry.groups.count, 1);
        assert_eq!(raw.geometry.groups.data, 0xDEAD_2000);
        assert_eq!(raw.extra, RawArray::default());
        assert_eq!(raw.reserved, [7, 8, 9, 10, 11, 12, 13, 14]);

        let mut mock = Mock::new();
        let mut host = Host::new(&mut mock);
        assert_eq!(host.call_restore_geometry(BASE, CONTROLLER, &b), Some(()));
        assert_eq!(
            host.backend.restore_calls,
            vec![(
                BASE + u64::from(dentrestore::K_RESTORE_GEOMETRY_RVA),
                CONTROLLER,
                raw
            )]
        );
    }

    #[test]
    fn apply_geometry_forwards_calls_and_refreshes_body() {
        let mut mock = Mock::new();
        mock.setup_geometry();
        let mut shape = shape_sample();
        let b = block();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, false),
            Ok(())
        );
        assert_eq!(
            host.backend.lookup_calls,
            vec![
                (BASE + u64::from(dentrestore::K_FRAGMENT_COMPONENT_RVA), ID),
                (BASE + u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA), ID),
            ]
        );
        assert_eq!(host.backend.init_calls, vec![(INIT_ADDR, FRAGMENT, true)]);
        assert_eq!(host.backend.getter_calls, vec![(GET_ADDR, FRAGMENT)]);
        assert_eq!(
            host.backend.restore_calls,
            vec![(
                BASE + u64::from(dentrestore::K_RESTORE_GEOMETRY_RVA),
                CONTROLLER,
                raw_restore_block(&b)
            )]
        );
        assert!(host.backend.refresh_arg_calls.is_empty());
        assert!(host.backend.refresh_frag_calls.is_empty());

        let mut mock = Mock::new();
        mock.setup_geometry();
        mock.lookup_replies.insert(
            (BASE + u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA), ID),
            Some(BODY),
        );
        mock.put_u64(BODY + 8, TAG);
        let mut shape = shape_sample();
        let b = block();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, false),
            Ok(())
        );
        assert_eq!(
            host.backend.lookup_calls,
            vec![
                (BASE + u64::from(dentrestore::K_FRAGMENT_COMPONENT_RVA), ID),
                (BASE + u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA), ID),
                (BASE + u64::from(dentrestore::K_FRAGMENT_COMPONENT_RVA), ID),
            ]
        );
        assert_eq!(
            host.backend.refresh_arg_calls,
            vec![(
                BASE + u64::from(dentrestore::K_REFRESH_ARGUMENT_RVA),
                TAG,
                BASE + dentrestore::K_REFRESH_ARGUMENT_CONST
            )]
        );
        assert_eq!(
            host.backend.refresh_frag_calls,
            vec![(
                BASE + u64::from(dentrestore::K_REFRESH_FRAGMENT_RVA),
                TAG
            )]
        );
    }

    #[test]
    fn apply_geometry_maps_every_ffi_fault_to_geometry_call_faulted() {
        let cases: Vec<(&str, Box<dyn Fn(&mut Mock)>)> = vec![
            (
                "fragment",
                Box::new(|m| {
                    m.lookup_replies.remove(&(
                        BASE + u64::from(dentrestore::K_FRAGMENT_COMPONENT_RVA),
                        ID,
                    ));
                }),
            ),
            ("init", Box::new(|m| m.init_reply = None)),
            ("getter", Box::new(|m| m.getter_reply = None)),
            (
                "vehicle component",
                Box::new(|m| {
                    m.lookup_replies.remove(&(
                        BASE + u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA),
                        ID,
                    ));
                }),
            ),
            ("restore", Box::new(|m| m.restore_reply = None)),
        ];
        for (name, mutate) in cases {
            let mut mock = Mock::new();
            mock.setup_geometry();
            mutate(&mut mock);
            let mut shape = shape_sample();
            let b = block();
            let mut host = Host::new(&mut mock);
            assert_eq!(
                dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, false),
                Err("geometry call faulted"),
                "{}",
                name
            );
        }

        let mut mock = Mock::new();
        mock.setup_geometry();
        mock.lookup_replies.insert(
            (BASE + u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA), ID),
            Some(BODY),
        );
        mock.put_u64(BODY + 8, TAG);
        mock.refresh_arg_reply = None;
        let mut shape = shape_sample();
        let b = block();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, false),
            Err("geometry call faulted")
        );
        assert_eq!(host.backend.refresh_arg_calls.len(), 1);
        assert!(host.backend.refresh_frag_calls.is_empty());

        let mut mock = Mock::new();
        mock.setup_geometry();
        mock.lookup_replies.insert(
            (BASE + u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA), ID),
            Some(BODY),
        );
        mock.put_u64(BODY + 8, TAG);
        mock.refresh_frag_reply = None;
        let mut shape = shape_sample();
        let b = block();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, false),
            Err("geometry call faulted")
        );
        assert_eq!(host.backend.refresh_arg_calls.len(), 1);
        assert_eq!(host.backend.refresh_frag_calls.len(), 1);
    }

    #[test]
    fn geometry_restore_reads_controller_state_and_rest_points() {
        let mut mock = Mock::new();
        mock.setup_geometry();
        let mut shape = shape_sample();
        let b = block();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, true),
            Ok(())
        );
        assert_eq!(
            shape.points[0],
            dentpacket::Point {
                x: 1.0,
                y: 2.0,
                z: 3.0,
                unused: 1.0
            }
        );
        assert_eq!(
            shape.points[1],
            dentpacket::Point {
                x: 4.0,
                y: 5.0,
                z: 6.0,
                unused: 4.0
            }
        );

        let mut mock = Mock::new();
        mock.setup_geometry();
        mock.put_u16(CONTROLLER + 0x98, 0xFFFF);
        let mut shape = shape_sample();
        let b = block();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, false),
            Err("controller not ready")
        );
        assert!(host.backend.restore_calls.is_empty());

        let mut mock = Mock::new();
        mock.setup_geometry();
        mock.mem.remove(&(CONTROLLER + 0x13C));
        let mut shape = shape_sample();
        let b = block();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, false),
            Err("controller not ready")
        );

        let mut mock = Mock::new();
        mock.setup_geometry();
        mock.put_u64(TOPOLOGY + 0x40, 0x9999);
        let mut shape = shape_sample();
        let b = block();
        let mut host = Host::new(&mut mock);
        assert_eq!(
            dentrestore::apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &b, true),
            Err("missing rest points")
        );
    }

    #[test]
    fn sync_host_set_gates_owner_restores_and_schedules_car() {
        let _serial = lock_tests();
        reset_for_tests();
        let mut st = deformationsync::State::default();
        let data = shape_bytes(&[0], &[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], MODEL);

        let mut mock = Mock::new();
        mock.shared = Some(9);
        mock.my = 1;
        mock.owner = Some(2);
        let mut host = SyncHost::new(&mut mock);
        assert_eq!(
            st.set(KEY, &data, &mut host),
            Err("not vehicle owner")
        );
        assert_eq!(mock.shared_calls, vec![KEY]);
        assert_eq!(mock.owner_calls, vec![9]);
        assert!(mock.lookup_calls.is_empty());

        reset_for_tests();
        let mut mock = Mock::new();
        mock.base = 0;
        mock.shared = None;
        let mut host = SyncHost::new(&mut mock);
        assert_eq!(
            st.set(KEY, &data, &mut host),
            Err("unverified game build")
        );
        assert_eq!(mock.logs, vec!["deformation: unsupported game build"]);

        reset_for_tests();
        let mut mock = Mock::new();
        mock.setup_geometry();
        mock.shared = Some(9);
        mock.my = 1;
        mock.owner = Some(1);
        mock.now = 2000;
        st.cars.insert(9, deformationsync::Car::default());
        let mut host = SyncHost::new(&mut mock);
        assert_eq!(st.set(KEY, &data, &mut host), Ok(()));
        assert_eq!(mock.shared_calls, vec![KEY]);
        assert_eq!(mock.owner_calls, vec![9]);
        assert_eq!(mock.lookup_calls.len(), 2);
        assert_eq!(mock.restore_calls.len(), 1);
        let c = &st.cars[&9];
        assert_eq!(c.vehicle, KEY);
        assert!(!c.apply);
        assert!(c.settling);
        assert_eq!(c.next_read, 2350);
        assert_eq!(c.wanted, data);
        reset_for_tests();
    }

    #[test]
    fn sync_host_capture_available_decode_and_restore_errors() {
        let _serial = lock_tests();
        reset_for_tests();
        let mut mock = Mock::new();
        mock.put_heads();
        mock.setup_vehicle();
        mock.setup_empty_sample();
        {
            let mut host = SyncHost::new(&mut mock);
            assert!(host.available());
            let captured = host.capture(KEY).unwrap();
            assert_eq!(&captured[..4], b"VDF1");
            assert_eq!(&captured[4..8], &dentrestore::K_BUILD.to_le_bytes());
            assert_eq!(&captured[8..16], &MODEL.to_le_bytes());
            assert_eq!(captured.len(), 24);
            assert_eq!(
                host.decode(&captured, MODEL),
                Ok(())
            );
            assert_eq!(host.decode(&captured, MODEL + 1), Err("wrong model or build"));
            assert_eq!(host.decode(&[], MODEL), Err("bad format"));
        }
        reset_for_tests();

        let mut mock = Mock::new();
        mock.shared = Some(9);
        mock.my = 1;
        mock.owner = Some(2);
        let mut host = SyncHost::new(&mut mock);
        assert_eq!(host.shared_vehicle_net(KEY), (9, true));
        assert!(!host.is_owner(9));
        assert_eq!(host.rel_pending(), 0);
        assert!(!host.tuning_blocked(9, 0));
        assert_eq!(host.sent_vehicle_net(), 0);
        assert!(host.visits().is_empty());
        assert!(!host.has_remote(9));
        assert_eq!(host.now_ms(), 1000);

        let mut mock = Mock::new();
        mock.my = 0;
        mock.owner = Some(0);
        let mut host = SyncHost::new(&mut mock);
        assert!(!host.is_owner(9));

        reset_for_tests();
        let mut mock = Mock::new();
        mock.base = 0;
        let mut host = SyncHost::new(&mut mock);
        assert!(!host.available());
        assert_eq!(host.capture(KEY), Err("unverified game build"));
        assert_eq!(host.restore(KEY, &[]), Err("unverified game build"));
        reset_for_tests();
    }

    #[test]
    fn sync_host_restore_full_geometry_and_refresh_through_global() {
        let _serial = lock_tests();
        reset_for_tests();
        let mut mock = Mock::new();
        mock.setup_geometry();
        mock.lookup_replies.insert(
            (BASE + u64::from(dentrestore::K_VEHICLE_COMPONENT_RVA), ID),
            Some(BODY),
        );
        mock.put_u64(BODY + 8, TAG);
        let mut host = SyncHost::new(&mut mock);
        let data = shape_bytes(&[0], &[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], MODEL);
        assert_eq!(host.restore(KEY, &data), Ok(()));
        assert_eq!(mock.lookup_calls.len(), 3);
        assert_eq!(mock.init_calls.len(), 1);
        assert_eq!(mock.getter_calls.len(), 1);
        assert_eq!(mock.restore_calls.len(), 1);
        assert_eq!(mock.refresh_arg_calls.len(), 1);
        assert_eq!(mock.refresh_frag_calls.len(), 1);
        assert_eq!(
            mock.refresh_arg_calls,
            vec![(
                BASE + u64::from(dentrestore::K_REFRESH_ARGUMENT_RVA),
                TAG,
                BASE + dentrestore::K_REFRESH_ARGUMENT_CONST
            )]
        );
        assert_eq!(mock.restore_calls[0].0, BASE + u64::from(dentrestore::K_RESTORE_GEOMETRY_RVA));
        assert_eq!(mock.restore_calls[0].1, CONTROLLER);
        assert_eq!(mock.restore_calls[0].2.geometry.flags, 0x10);
        assert_eq!(mock.restore_calls[0].2.geometry.points.capacity, 2);
        assert_eq!(mock.restore_calls[0].2.geometry.points.count, 2);
        assert_eq!(mock.restore_calls[0].2.geometry.groups.capacity, 1);
        assert_eq!(mock.restore_calls[0].2.geometry.groups.count, 1);
        reset_for_tests();
    }

    #[test]
    fn visits_map_owned_traffic_and_spawned_vehicle_remotes_only() {
        let mut world = World::default();
        world.my_vehicles.insert(
            9,
            NetEntity {
                entity: 100,
                net: 9,
            },
        );
        world.traffic.insert(
            4,
            NetEntity {
                entity: 200,
                net: 4,
            },
        );
        world.npcs.insert(
            5,
            NetEntity {
                entity: 300,
                net: 5,
            },
        );
        world.remotes.insert(
            12,
            WorldRemote {
                ped: 400,
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                left: false,
            },
        );
        world.remotes.insert(
            13,
            WorldRemote {
                ped: 500,
                kind: wire::ENTITY_VEHICLE,
                spawned: false,
                left: false,
            },
        );
        world.remotes.insert(
            14,
            WorldRemote {
                ped: 600,
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                left: true,
            },
        );
        world.remotes.insert(
            15,
            WorldRemote {
                ped: 700,
                kind: wire::ENTITY_PLAYER,
                spawned: true,
                left: false,
            },
        );
        let visits = visits_of(&world);
        assert_eq!(
            visits,
            vec![
                deformationsync::Visit {
                    net: 9,
                    vehicle: 100,
                    local: true
                },
                deformationsync::Visit {
                    net: 4,
                    vehicle: 200,
                    local: true
                },
                deformationsync::Visit {
                    net: 12,
                    vehicle: 400,
                    local: false
                },
            ]
        );
    }
}
