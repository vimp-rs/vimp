use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use vimp_client::outfit_metaped::GameFn;
use vimp_client::scripts::env::Entity as EnvEntity;
use vimp_client::vehicle_shop::{self as vs, GameList, Remote};

const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const IS_MODEL_A_VEHICLE: u64 = 0xD218_24F5_CAB0_9D98;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const OBJECT_FROM_REF_RVA: u32 = vimp_client::pendingguard::K_OBJECT_FROM_REF_RVA;
const MODEL_INFO_RVA: u32 = 0x4E9_29D0;
const FAULT_LOG: &str = "vehicle tuning: engine call faulted, disabled for this process";

static FAULTED: AtomicBool = AtomicBool::new(false);

pub trait Backend {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool;
    fn write_byte(&mut self, at: u64, value: u8) -> bool;
    fn native_exists(&mut self, id: u64) -> bool;
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn resolve_entity(&mut self, a: u64, b: u64) -> u64;
    fn model_info_of(&mut self, index: u32) -> u64;
    fn remote_copy(&mut self, net: u16) -> Option<(u8, bool, bool, u64)>;
    fn shared_vehicle_net(&mut self, key: u64) -> Option<u16>;
    fn net_owner(&mut self, net: u16) -> Option<u32>;
    fn my_id(&mut self) -> u32;
    fn now_ms(&mut self) -> u64;
    fn flag_usable(&mut self, definition: u64) -> Option<bool>;
    fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn lock_call(&mut self, addr: u64, guard: u64) -> bool;
    fn remove_call(&mut self, addr: u64, component: u64, hash: u32) -> bool;
    fn install_call(&mut self, addr: u64, component: u64, definition: u64, expand: u8) -> bool;
    fn call_slots(&mut self, addr: u64, id: u32, items: &mut GameList) -> bool;
    fn call_options(
        &mut self,
        addr: u64,
        id: u32,
        slot: u32,
        items: &mut GameList,
    ) -> bool;
    fn call_free(&mut self, addr: u64, data: u64) -> bool;
    fn call_read(&mut self, addr: u64, item: &mut u32, id: u32, hash: u32) -> bool;
    fn fit_mod(&mut self, key: u64, item: u32) -> bool;
    fn remove_mod(&mut self, key: u64, old: u32) -> bool;
    fn call_get_item_slot(&mut self, hash: u64, item: u32) -> Option<u32>;
    fn faulted(&mut self) -> bool;
    fn fault(&mut self) -> &'static str;
    fn log(&mut self, line: &str);
}

fn head_for(rva: u32) -> Option<[u8; 16]> {
    let f: GameFn = if rva == vs::K_OBJECT_FROM_REF.rva {
        vs::K_OBJECT_FROM_REF
    } else if rva == vs::K_LOOK_COMP.rva {
        vs::K_LOOK_COMP
    } else if rva == vs::K_SLOTS.rva {
        vs::K_SLOTS
    } else if rva == vs::K_OPTIONS.rva {
        vs::K_OPTIONS
    } else if rva == vs::K_FREE.rva {
        vs::K_FREE
    } else if rva == vs::K_READ.rva {
        vs::K_READ
    } else if rva == vs::K_INSTALL.rva {
        vs::K_INSTALL
    } else if rva == vs::K_REMOVE.rva {
        vs::K_REMOVE
    } else if rva == vs::K_ENTER.rva {
        vs::K_ENTER
    } else if rva == vs::K_LEAVE.rva {
        vs::K_LEAVE
    } else {
        return None;
    };
    Some(f.head)
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }

    fn cells(&mut self, vehicle: u64) -> Option<(u64, u64)> {
        let (a, b) = self.backend.entity_of(vehicle);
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

impl<B: Backend> vs::Host for Host<'_, B> {
    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn game_version(&mut self) -> u32 {
        self.backend.game_version()
    }

    fn head_matches(&mut self, base: u64, rva: u32) -> bool {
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

    fn log(&mut self, line: &str) {
        self.backend.log(line);
    }

    fn fault(&mut self) -> &'static str {
        self.backend.fault()
    }

    fn faulted(&mut self) -> bool {
        self.backend.faulted()
    }

    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn vehicle_valid(&mut self, vehicle: u64) -> bool {
        self.cells(vehicle).is_some()
    }

    fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)> {
        let (a, b) = self.cells(vehicle)?;
        let object = self.backend.resolve_entity(a, b);
        if object == 0 {
            return None;
        }
        let id = self.read_u32_at(object.wrapping_add(0x9C))?;
        ((id & 0x3E_0000) == 0x4_0000).then_some((object, id))
    }

    fn does_entity_exist(&mut self, vehicle: u64) -> bool {
        let Some((a, b)) = self.cells(vehicle) else {
            return false;
        };
        self.backend
            .call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn vehicle_model_of(&mut self, vehicle: u64) -> Option<u64> {
        let Some((a, b)) = self.cells(vehicle) else {
            return Some(0);
        };
        let by_native = match self.backend.call_native(GET_ENTITY_MODEL, &[a, b]) {
            Some(r) => r[0],
            None => return None,
        };
        if by_native != 0 {
            match self.backend.call_native(IS_MODEL_A_VEHICLE, &[by_native]) {
                Some(r) if r[0] != 0 => return Some(by_native),
                Some(_) => {}
                None => return None,
            }
        }
        let by_reader = self.raw_model_key(a, b);
        Some(if by_reader != 0 { by_reader } else { by_native })
    }

    fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64> {
        self.backend.call_look_comp(addr, id)
    }

    fn remote(&mut self, copy_net: u16) -> Option<Remote> {
        self.backend
            .remote_copy(copy_net)
            .map(|(kind, left, spawned, ped)| Remote {
                kind,
                left,
                spawned,
                ped,
            })
    }

    fn shared_vehicle_net(&mut self, vehicle: u64) -> (u16, bool) {
        match self.backend.shared_vehicle_net(vehicle) {
            Some(net) => (net, true),
            None => (0, false),
        }
    }

    fn net_owner(&mut self, net: u16) -> Option<u32> {
        self.backend.net_owner(net)
    }

    fn my_id(&mut self) -> u32 {
        self.backend.my_id()
    }

    fn read_u8(&mut self, addr: u64) -> Option<u8> {
        let mut raw = [0u8; 1];
        self.backend
            .read_bytes(addr, &mut raw)
            .then_some(raw[0])
    }

    fn read_u32(&mut self, addr: u64) -> Option<u32> {
        self.read_u32_at(addr)
    }

    fn read_u64(&mut self, addr: u64) -> Option<u64> {
        self.read_u64_at(addr)
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        self.backend.read_bytes(addr, out)
    }

    fn write_u8(&mut self, addr: u64, value: u8) -> bool {
        self.backend.write_byte(addr, value)
    }

    fn flag_usable(&mut self, definition: u64) -> Option<bool> {
        self.backend.flag_usable(definition)
    }

    fn lock_enter(&mut self, guard: u64) -> bool {
        let addr = self
            .backend
            .game_base()
            .wrapping_add(u64::from(vs::K_ENTER.rva));
        self.backend.lock_call(addr, guard)
    }

    fn lock_leave(&mut self, guard: u64) -> bool {
        let addr = self
            .backend
            .game_base()
            .wrapping_add(u64::from(vs::K_LEAVE.rva));
        self.backend.lock_call(addr, guard)
    }

    fn remove(&mut self, component: u64, hash: u32) -> bool {
        let addr = self
            .backend
            .game_base()
            .wrapping_add(u64::from(vs::K_REMOVE.rva));
        self.backend.remove_call(addr, component, hash)
    }

    fn install(&mut self, component: u64, definition: u64, expand: u8) -> bool {
        let addr = self
            .backend
            .game_base()
            .wrapping_add(u64::from(vs::K_INSTALL.rva));
        self.backend
            .install_call(addr, component, definition, expand)
    }

    fn call_slots(&mut self, addr: u64, id: u32, items: &mut GameList) -> bool {
        self.backend.call_slots(addr, id, items)
    }

    fn call_options(&mut self, addr: u64, id: u32, slot: u32, items: &mut GameList) -> bool {
        self.backend.call_options(addr, id, slot, items)
    }

    fn call_free(&mut self, addr: u64, data: u64) -> bool {
        self.backend.call_free(addr, data)
    }

    fn call_read(&mut self, addr: u64, item: &mut u32, id: u32, hash: u32) -> bool {
        self.backend.call_read(addr, item, id, hash)
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        self.backend.native_exists(hash)
    }

    fn fit_mod(&mut self, vehicle: u64, item: u32) -> bool {
        self.backend.fit_mod(vehicle, item)
    }

    fn remove_mod(&mut self, vehicle: u64, old: u32) -> bool {
        self.backend.remove_mod(vehicle, old)
    }

    fn call_get_item_slot(&mut self, hash: u64, item: u32) -> Option<u32> {
        self.backend.call_get_item_slot(hash, item)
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

impl ProdBackend {
    fn read_u8_at(&mut self, addr: u64) -> Option<u8> {
        let mut raw = [0u8; 1];
        self.read_bytes(addr, &mut raw).then_some(raw[0])
    }
}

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

    fn write_byte(&mut self, at: u64, value: u8) -> bool {
        if !readable(at, 1) {
            return false;
        }
        crate::natives::guard_call(move || unsafe {
            *(at as *mut u8) = value;
        })
        .is_ok()
    }

    fn native_exists(&mut self, id: u64) -> bool {
        crate::session::app()
            .invoker
            .lock()
            .map(|inv| inv.native_exists(id))
            .unwrap_or(false)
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

    fn remote_copy(&mut self, net: u16) -> Option<(u8, bool, bool, u64)> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.remotes.get(&net).map(|rm| {
            (
                rm.spawn.kind,
                rm.spawn.left,
                rm.spawn.spawned,
                rm.spawn.ped,
            )
        })
    }

    fn shared_vehicle_net(&mut self, key: u64) -> Option<u16> {
        crate::script_worker::shared_vehicle_net(key)
    }

    fn net_owner(&mut self, net: u16) -> Option<u32> {
        crate::script_worker::net_owner(net).map(u32::from)
    }

    fn my_id(&mut self) -> u32 {
        let id = crate::script_worker::world_my_id();
        if id > 0 {
            u32::from(id)
        } else {
            0
        }
    }

    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn flag_usable(&mut self, definition: u64) -> Option<bool> {
        let addr = definition.wrapping_add(vs::K_STANDALONE);
        let flag = self.read_u8_at(addr)?;
        if flag == 1 {
            return Some(true);
        }
        if flag != 0 {
            return Some(false);
        }
        use windows_sys::Win32::System::Memory::{
            VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_EXECUTE_READWRITE,
            PAGE_READWRITE,
        };
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let got = unsafe {
            VirtualQuery(
                addr as *const std::ffi::c_void,
                &mut info,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        Some(
            got != 0
                && info.State == MEM_COMMIT
                && (info.Protect == PAGE_READWRITE || info.Protect == PAGE_EXECUTE_READWRITE),
        )
    }

    fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64> {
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

    fn lock_call(&mut self, addr: u64, guard: u64) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*mut std::ffi::c_void) = std::mem::transmute(ptr);
            f(guard as *mut std::ffi::c_void);
        })
        .is_ok()
    }

    fn remove_call(&mut self, addr: u64, component: u64, hash: u32) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, u32, u32) = std::mem::transmute(ptr);
            f(component, hash, 0);
        })
        .is_ok()
    }

    fn install_call(&mut self, addr: u64, component: u64, definition: u64, expand: u8) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, u64, u32, u8) = std::mem::transmute(ptr);
            f(component, definition, 0, expand);
        })
        .is_ok()
    }

    fn call_slots(&mut self, addr: u64, id: u32, items: &mut GameList) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        let out = items as *mut GameList;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u32, *mut GameList) = std::mem::transmute(ptr);
            f(id, out);
        })
        .is_ok()
    }

    fn call_options(&mut self, addr: u64, id: u32, slot: u32, items: &mut GameList) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        let out = items as *mut GameList;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u32, u32, *mut GameList) = std::mem::transmute(ptr);
            f(id, slot, out);
        })
        .is_ok()
    }

    fn call_free(&mut self, addr: u64, data: u64) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64) = std::mem::transmute(ptr);
            f(data);
        })
        .is_ok()
    }

    fn call_read(&mut self, addr: u64, item: &mut u32, id: u32, hash: u32) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        let out = item as *mut u32;
        crate::natives::guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*mut u32, u32, u32) = std::mem::transmute(ptr);
            f(out, id, hash);
        })
        .is_ok()
    }

    fn fit_mod(&mut self, key: u64, item: u32) -> bool {
        let (a, b) = self.entity_of(key);
        if a == 0 && b == 0 {
            return false;
        }
        let args = [a, b, u64::from(item), 0];
        self.call_native(vs::K_FIT_MOD_ITEM, &args).is_some()
    }

    fn remove_mod(&mut self, key: u64, old: u32) -> bool {
        let (a, b) = self.entity_of(key);
        if a == 0 && b == 0 {
            return false;
        }
        let args = [a, b, u64::from(old)];
        self.call_native(vs::K_REMOVE_MOD_ITEM, &args).is_some()
    }

    fn call_get_item_slot(&mut self, hash: u64, item: u32) -> Option<u32> {
        self.call_native(hash, &[u64::from(item)])
            .map(|r| r[0] as u32)
    }

    fn faulted(&mut self) -> bool {
        FAULTED.load(Ordering::SeqCst)
    }

    fn fault(&mut self) -> &'static str {
        if !FAULTED.swap(true, Ordering::SeqCst) {
            crate::logf!("{FAULT_LOG}");
        }
        "tuning engine fault"
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

static STATE: Mutex<Option<vs::VehicleShop>> = Mutex::new(None);

pub fn get_tuning(vehicle: EnvEntity, out: &mut vimp_client::scripts::env::TuningSnapshot) -> Option<String> {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(vs::VehicleShop::new);
    let key = crate::script_worker::key_of(vehicle);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    vimp_client::script_env_tuning::get_tuning(state, &mut host, key, out)
}

pub fn restore_tuning(
    vehicle: EnvEntity,
    saved: &vimp_client::scripts::env::TuningEquipment,
) -> Option<String> {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(vs::VehicleShop::new);
    let key = crate::script_worker::key_of(vehicle);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    vimp_client::script_env_tuning::restore_tuning(state, &mut host, key, saved)
}

pub fn get_tuning_slot(vehicle: EnvEntity, slot: u32, item: &mut u32) -> Option<String> {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(vs::VehicleShop::new);
    let key = crate::script_worker::key_of(vehicle);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    vimp_client::script_env_tuning::get_tuning_slot(state, &mut host, key, slot, item)
}

pub fn set_tuning_part(vehicle: EnvEntity, slot: u32, item: u32) -> Option<String> {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(vs::VehicleShop::new);
    let key = crate::script_worker::key_of(vehicle);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    vimp_client::script_env_tuning::set_tuning_part(state, &mut host, key, slot, item)
}

pub fn tuning_part_slot(item: u32) -> u32 {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(vs::VehicleShop::new);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    vimp_client::script_env_tuning::tuning_part_slot(state, &mut host, item)
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    FAULTED.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vimp_client::scripts::env::{TuningEquipment, TuningSlot, TuningSnapshot};
    use vimp_client::vehicle_shop::{
        GameList, Host as ShopHost, Remote, K_BUILD, K_CATALOGUE, K_COUNT_AT, K_ENTER,
        K_FIT_MOD_ITEM, K_FREE, K_GUARD, K_GET_ITEM_SLOT, K_HASH_AT, K_INSTALL, K_ITEMS_AT,
        K_KIT_AT, K_LEAVE, K_LOOK_COMP, K_OBJECT_FROM_REF, K_OPTIONS, K_PRESET_AT, K_READ,
        K_RECORDS, K_REMOVE, K_SLOTS, K_STANDALONE,
    };

    const BASE: u64 = 0x1_4000_0000;
    const VKEY: u64 = 7;
    const CELL_A: u64 = 0x100;
    const CELL_B: u64 = 0x200;
    const OBJECT: u64 = 0x3000_0000;
    const ID: u32 = 0x4002A;
    const COMP: u64 = 0x4000_0000;
    const MODEL: u64 = 0xFEDC_BA98_7654_3210;
    const KIT: u32 = 0xABCD;
    const PRESET: u32 = 7;
    const RECORDS_BASE: u64 = 0x5000_0000;
    const DEF1: u64 = RECORDS_BASE + 0x100;
    const DEF2: u64 = RECORDS_BASE + 0x200;
    const DEF3: u64 = RECORDS_BASE + 0x300;
    const LIST: u64 = 0x6000_0000;
    const CATALOGUE: u64 = 0x7000_0000;
    const OFFSETS: u64 = 0x7100_0000;
    const SLOT_LIST: u64 = 0x8000_0000;
    const OPTIONS_LIST: u64 = 0x8000_0100;
    const SLOT_HASH: u32 = 0x5555_AAAA;
    const ITEM: u32 = 0x4444_4444;
    const OLD: u32 = 0x9999_9999;
    const H1: u32 = 0x1111_1111;
    const H2: u32 = 0x2222_2222;
    const H3: u32 = 0x3333_3333;

    struct Mock {
        base: u64,
        version: u32,
        mem: BTreeMap<u64, u8>,
        entities: BTreeMap<u64, (u64, u64)>,
        bad_reads: Vec<(u64, u64)>,
        bad_writes: Vec<(u64, u64)>,
        resolve_reply: u64,
        model_info_reply: u64,
        native_replies: BTreeMap<u64, Option<[u64; 4]>>,
        missing_natives: Vec<u64>,
        remote_reply: Option<(u8, bool, bool, u64)>,
        shared_reply: Option<u16>,
        owner_reply: Option<u32>,
        my: u32,
        now: u64,
        flag_reply: Option<bool>,
        look_reply: Option<u64>,
        lock_ok: bool,
        remove_ok: bool,
        install_ok: bool,
        slots_reply: GameList,
        options_reply: BTreeMap<u32, GameList>,
        slots_fault: bool,
        options_fault: bool,
        free_fault: bool,
        read_fault: bool,
        read_replies: BTreeMap<u32, u32>,
        read_default: u32,
        fit_fault: bool,
        remove_fault: bool,
        item_slot_reply: Option<u32>,
        faulted: bool,
        fault_calls: usize,
        logs: Vec<String>,
        resolve_calls: Vec<(u64, u64)>,
        model_info_calls: Vec<u32>,
        native_calls: Vec<(u64, Vec<u64>)>,
        remote_calls: Vec<u16>,
        shared_calls: Vec<u64>,
        owner_calls: Vec<u16>,
        flag_calls: Vec<u64>,
        look_calls: Vec<(u64, u32)>,
        lock_calls: Vec<(u64, u64)>,
        remove_calls: Vec<(u64, u64, u32)>,
        install_calls: Vec<(u64, u64, u64, u8)>,
        slots_calls: Vec<(u64, u32)>,
        options_calls: Vec<(u64, u32, u32)>,
        free_calls: Vec<(u64, u64)>,
        read_calls: Vec<(u64, u32, u32)>,
        fit_calls: Vec<(u64, u32)>,
        remove_mod_calls: Vec<(u64, u32)>,
        item_slot_calls: Vec<(u64, u32)>,
        now_calls: usize,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                base: BASE,
                version: K_BUILD,
                mem: BTreeMap::new(),
                entities: BTreeMap::new(),
                bad_reads: Vec::new(),
                bad_writes: Vec::new(),
                resolve_reply: 0,
                model_info_reply: 0,
                native_replies: BTreeMap::new(),
                missing_natives: Vec::new(),
                remote_reply: None,
                shared_reply: None,
                owner_reply: None,
                my: 0,
                now: 1000,
                flag_reply: Some(true),
                look_reply: None,
                lock_ok: true,
                remove_ok: true,
                install_ok: true,
                slots_reply: GameList::default(),
                options_reply: BTreeMap::new(),
                slots_fault: false,
                options_fault: false,
                free_fault: false,
                read_fault: false,
                read_replies: BTreeMap::new(),
                read_default: 0,
                fit_fault: false,
                remove_fault: false,
                item_slot_reply: None,
                faulted: false,
                fault_calls: 0,
                logs: Vec::new(),
                resolve_calls: Vec::new(),
                model_info_calls: Vec::new(),
                native_calls: Vec::new(),
                remote_calls: Vec::new(),
                shared_calls: Vec::new(),
                owner_calls: Vec::new(),
                flag_calls: Vec::new(),
                look_calls: Vec::new(),
                lock_calls: Vec::new(),
                remove_calls: Vec::new(),
                install_calls: Vec::new(),
                slots_calls: Vec::new(),
                options_calls: Vec::new(),
                free_calls: Vec::new(),
                read_calls: Vec::new(),
                fit_calls: Vec::new(),
                remove_mod_calls: Vec::new(),
                item_slot_calls: Vec::new(),
                now_calls: 0,
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        fn blocked(&self, addr: u64, len: usize) -> bool {
            let end = addr.wrapping_add(len as u64);
            self.bad_reads
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }

        fn native(&mut self, id: u64, reply: Option<[u64; 4]>) {
            self.native_replies.insert(id, reply);
        }

        fn fixture() -> Self {
            let mut m = Mock::new();
            for f in [
                K_OBJECT_FROM_REF,
                K_LOOK_COMP,
                K_READ,
                K_SLOTS,
                K_OPTIONS,
                K_FREE,
                K_INSTALL,
                K_REMOVE,
                K_ENTER,
                K_LEAVE,
            ] {
                m.put(BASE.wrapping_add(u64::from(f.rva)), &f.head);
            }
            m.entities.insert(VKEY, (CELL_A, CELL_B));
            m.resolve_reply = OBJECT;
            m.put_u32(OBJECT.wrapping_add(0x9C), ID);
            m.look_reply = Some(COMP);
            m.native(GET_ENTITY_MODEL, Some([MODEL, 0, 0, 0]));
            m.native(IS_MODEL_A_VEHICLE, Some([1, 0, 0, 0]));
            m.native(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
            m.put_u32(COMP.wrapping_add(K_KIT_AT), KIT);
            m.put_u32(COMP.wrapping_add(u64::from(K_PRESET_AT)), PRESET);
            m.put_u32(COMP.wrapping_add(K_COUNT_AT), 2);
            m.put_u64(COMP.wrapping_add(K_ITEMS_AT), LIST);
            m.put_u64(LIST, DEF1);
            m.put_u64(LIST.wrapping_add(8), DEF2);
            for (def, hash) in [(DEF1, H1), (DEF2, H2), (DEF3, H3)] {
                m.put_u32(def.wrapping_add(K_HASH_AT), hash);
                m.put(def.wrapping_add(K_STANDALONE), &[0]);
            }
            m.put_u64(BASE.wrapping_add(K_CATALOGUE), CATALOGUE);
            m.put_u64(BASE.wrapping_add(K_RECORDS), RECORDS_BASE);
            m.put_u32(CATALOGUE.wrapping_add(0x14), 3);
            m.put_u64(CATALOGUE.wrapping_add(0x18), OFFSETS);
            m.put_u32(OFFSETS, 0x100);
            m.put_u32(OFFSETS.wrapping_add(4), 0x200);
            m.put_u32(OFFSETS.wrapping_add(8), 0x300);
            m.slots_reply = GameList {
                capacity: 1,
                count: 1,
                data: SLOT_LIST,
                reserved: [0; 2],
            };
            m.put_u32(SLOT_LIST, SLOT_HASH);
            m.put_u32(OPTIONS_LIST, ITEM);
            m.options_reply.insert(
                SLOT_HASH,
                GameList {
                    capacity: 1,
                    count: 1,
                    data: OPTIONS_LIST,
                    reserved: [0; 2],
                },
            );
            m.read_replies.insert(SLOT_HASH, OLD);
            m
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
            if self.blocked(at, out.len()) {
                return false;
            }
            for (i, b) in out.iter_mut().enumerate() {
                *b = self
                    .mem
                    .get(&at.wrapping_add(i as u64))
                    .copied()
                    .unwrap_or(0);
            }
            true
        }

        fn write_byte(&mut self, at: u64, value: u8) -> bool {
            let end = at.wrapping_add(1);
            if self
                .bad_writes
                .iter()
                .any(|&(lo, hi)| at < hi && end > lo)
            {
                return false;
            }
            self.mem.insert(at, value);
            true
        }

        fn native_exists(&mut self, id: u64) -> bool {
            !self.missing_natives.contains(&id)
        }

        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.native_calls.push((id, args.to_vec()));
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

        fn remote_copy(&mut self, net: u16) -> Option<(u8, bool, bool, u64)> {
            self.remote_calls.push(net);
            self.remote_reply
        }

        fn shared_vehicle_net(&mut self, key: u64) -> Option<u16> {
            self.shared_calls.push(key);
            self.shared_reply
        }

        fn net_owner(&mut self, net: u16) -> Option<u32> {
            self.owner_calls.push(net);
            self.owner_reply
        }

        fn my_id(&mut self) -> u32 {
            self.my
        }

        fn now_ms(&mut self) -> u64 {
            self.now_calls += 1;
            self.now
        }

        fn flag_usable(&mut self, definition: u64) -> Option<bool> {
            self.flag_calls.push(definition);
            self.flag_reply
        }

        fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64> {
            self.look_calls.push((addr, id));
            self.look_reply
        }

        fn lock_call(&mut self, addr: u64, guard: u64) -> bool {
            self.lock_calls.push((addr, guard));
            self.lock_ok
        }

        fn remove_call(&mut self, addr: u64, component: u64, hash: u32) -> bool {
            self.remove_calls.push((addr, component, hash));
            self.remove_ok
        }

        fn install_call(&mut self, addr: u64, component: u64, definition: u64, expand: u8) -> bool {
            self.install_calls
                .push((addr, component, definition, expand));
            self.install_ok
        }

        fn call_slots(&mut self, addr: u64, id: u32, items: &mut GameList) -> bool {
            self.slots_calls.push((addr, id));
            if self.slots_fault {
                return false;
            }
            *items = self.slots_reply;
            true
        }

        fn call_options(
            &mut self,
            addr: u64,
            id: u32,
            slot: u32,
            items: &mut GameList,
        ) -> bool {
            self.options_calls.push((addr, id, slot));
            if self.options_fault {
                return false;
            }
            *items = self
                .options_reply
                .get(&slot)
                .copied()
                .unwrap_or_default();
            true
        }

        fn call_free(&mut self, addr: u64, data: u64) -> bool {
            self.free_calls.push((addr, data));
            !self.free_fault
        }

        fn call_read(&mut self, addr: u64, item: &mut u32, id: u32, hash: u32) -> bool {
            self.read_calls.push((addr, id, hash));
            if self.read_fault {
                return false;
            }
            *item = self.read_replies.get(&hash).copied().unwrap_or(self.read_default);
            true
        }

        fn fit_mod(&mut self, key: u64, item: u32) -> bool {
            self.fit_calls.push((key, item));
            !self.fit_fault
        }

        fn remove_mod(&mut self, key: u64, old: u32) -> bool {
            self.remove_mod_calls.push((key, old));
            !self.remove_fault
        }

        fn call_get_item_slot(&mut self, hash: u64, item: u32) -> Option<u32> {
            self.item_slot_calls.push((hash, item));
            self.item_slot_reply
        }

        fn faulted(&mut self) -> bool {
            self.faulted
        }

        fn fault(&mut self) -> &'static str {
            self.fault_calls += 1;
            if !self.faulted {
                self.faulted = true;
                self.logs.push(FAULT_LOG.to_string());
            }
            "tuning engine fault"
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn head_matches_accepts_only_known_signatures_with_exact_bytes() {
        let mut m = Mock::fixture();
        let mut h = Host::new(&mut m);
        for f in [
            K_OBJECT_FROM_REF,
            K_LOOK_COMP,
            K_READ,
            K_SLOTS,
            K_OPTIONS,
            K_FREE,
            K_INSTALL,
            K_REMOVE,
            K_ENTER,
            K_LEAVE,
        ] {
            assert!(h.head_matches(BASE, f.rva), "{:X}", f.rva);
            assert!(!h.head_matches(0, f.rva));
        }
        assert!(!h.head_matches(BASE, 0x1234));
        let at = BASE.wrapping_add(u64::from(K_LOOK_COMP.rva)).wrapping_add(15);
        h.backend.mem.insert(at, K_LOOK_COMP.head[15] ^ 0xFF);
        assert!(!h.head_matches(BASE, K_LOOK_COMP.rva));
        for f in [K_READ, K_SLOTS, K_OPTIONS] {
            assert!(h.head_matches(BASE, f.rva));
            h.backend
                .bad_reads
                .push((BASE.wrapping_add(u64::from(f.rva)), BASE.wrapping_add(u64::from(f.rva)) + 16));
            assert!(!h.head_matches(BASE, f.rva));
        }
    }

    #[test]
    fn vehicle_object_and_existence_require_entity_cells_and_id_mask() {
        let mut m = Mock::fixture();
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_object(VKEY), Some((OBJECT, ID)));
        assert_eq!(h.backend.resolve_calls, vec![(CELL_A, CELL_B)]);
        assert!(h.vehicle_valid(VKEY));
        assert!(!h.vehicle_valid(99));
        assert_eq!(h.vehicle_object(99), None);
        assert_eq!(h.backend.resolve_calls.len(), 1);
        assert!(h.does_entity_exist(VKEY));
        assert!(!h.does_entity_exist(99));
        assert_eq!(
            h.backend.native_calls,
            vec![(DOES_ENTITY_EXIST, vec![CELL_A, CELL_B])]
        );

        let mut m = Mock::fixture();
        m.put_u32(OBJECT.wrapping_add(0x9C), ID ^ 0x20000);
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_object(VKEY), None);

        let mut m = Mock::fixture();
        m.resolve_reply = 0;
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_object(VKEY), None);

        let mut m = Mock::fixture();
        m.bad_reads.push((OBJECT.wrapping_add(0x9C), OBJECT.wrapping_add(0xA0)));
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_object(VKEY), None);

        let mut m = Mock::fixture();
        m.native(DOES_ENTITY_EXIST, Some([0, 0, 0, 0]));
        let mut h = Host::new(&mut m);
        assert!(!h.does_entity_exist(VKEY));

        let mut m = Mock::fixture();
        m.native(DOES_ENTITY_EXIST, None);
        let mut h = Host::new(&mut m);
        assert!(!h.does_entity_exist(VKEY));
    }

    #[test]
    fn vehicle_model_uses_vehicle_native_then_entity_reader_with_faults() {
        let mut m = Mock::fixture();
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_model_of(VKEY), Some(MODEL));
        assert_eq!(h.vehicle_model_of(99), Some(0));

        let mut m = Mock::fixture();
        m.native(IS_MODEL_A_VEHICLE, Some([0, 0, 0, 0]));
        let dyn_ptr = 0x9000_0000u64;
        let model_info = 0x9100_0000u64;
        let reader_key = 0xDEAD_BEEF_CAFE_F00Du64;
        m.put_u64(OBJECT.wrapping_add(0x20), dyn_ptr);
        m.put_u32(dyn_ptr.wrapping_add(0x5C), 42);
        m.model_info_reply = model_info;
        m.put_u64(model_info.wrapping_add(0x60), reader_key);
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_model_of(VKEY), Some(reader_key));
        assert_eq!(h.backend.model_info_calls, vec![42]);
        assert_eq!(h.backend.resolve_calls, vec![(CELL_A, CELL_B)]);
        assert_eq!(
            h.backend.native_calls,
            vec![
                (GET_ENTITY_MODEL, vec![CELL_A, CELL_B]),
                (IS_MODEL_A_VEHICLE, vec![MODEL]),
            ]
        );

        let mut m = Mock::fixture();
        m.native(IS_MODEL_A_VEHICLE, Some([0, 0, 0, 0]));
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_model_of(VKEY), Some(MODEL));

        let mut m = Mock::fixture();
        m.native(IS_MODEL_A_VEHICLE, Some([0, 0, 0, 0]));
        m.resolve_reply = 0;
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_model_of(VKEY), Some(MODEL));

        let mut m = Mock::fixture();
        m.native(GET_ENTITY_MODEL, None);
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_model_of(VKEY), None);

        let mut m = Mock::fixture();
        m.native(IS_MODEL_A_VEHICLE, None);
        let mut h = Host::new(&mut m);
        assert_eq!(h.vehicle_model_of(VKEY), None);
    }

    #[test]
    fn shared_net_owner_remote_and_accessors_map_through_backend() {
        let mut m = Mock::new();
        m.shared_reply = Some(77);
        m.owner_reply = Some(42);
        m.my = 9;
        m.remote_reply = Some((2, false, true, 0x55));
        let mut h = Host::new(&mut m);
        assert_eq!(h.shared_vehicle_net(VKEY), (77, true));
        assert_eq!(h.net_owner(77), Some(42));
        assert_eq!(h.my_id(), 9);
        assert_eq!(h.remote(77), Some(Remote {
            kind: 2,
            left: false,
            spawned: true,
            ped: 0x55,
        }));
        assert_eq!(h.game_base(), BASE);
        assert_eq!(h.game_version(), K_BUILD);
        assert_eq!(h.now_ms(), 1000);
        assert_eq!(h.backend.shared_calls, vec![VKEY]);
        assert_eq!(h.backend.owner_calls, vec![77]);
        assert_eq!(h.backend.remote_calls, vec![77]);

        let mut m = Mock::new();
        let mut h = Host::new(&mut m);
        assert_eq!(h.shared_vehicle_net(VKEY), (0, false));
        assert_eq!(h.net_owner(1), None);
        assert_eq!(h.remote(1), None);
        assert_eq!(h.my_id(), 0);
    }

    #[test]
    fn memory_reads_writes_and_engine_call_wrappers_forward_exact_arguments() {
        let mut m = Mock::new();
        m.entities.insert(VKEY, (CELL_A, CELL_B));
        m.put(0x1000, &[0xAB, 0xCD, 0xEF, 0x01, 0x23, 0x45, 0x67, 0x89]);
        let mut h = Host::new(&mut m);
        assert_eq!(h.read_u8(0x1000), Some(0xAB));
        assert_eq!(h.read_u32(0x1000), Some(0x01EF_CDAB));
        assert_eq!(h.read_u64(0x1000), Some(0x8967_4523_01EF_CDAB));
        let mut buf = [0u8; 2];
        assert!(h.read_bytes(0x1000, &mut buf));
        assert_eq!(buf, [0xAB, 0xCD]);
        h.backend.bad_reads.push((0x1000, 0x1004));
        assert_eq!(h.read_u8(0x1000), None);
        assert_eq!(h.read_u32(0x1000), None);
        assert_eq!(h.read_u64(0x1000), None);
        assert!(!h.read_bytes(0x1000, &mut buf));

        assert!(h.write_u8(0x2000, 0x5A));
        assert_eq!(h.backend.mem.get(&0x2000), Some(&0x5A));
        h.backend.bad_writes.push((0x2000, 0x2001));
        assert!(!h.write_u8(0x2000, 0x11));
        assert_eq!(h.backend.mem.get(&0x2000), Some(&0x5A));

        let guard = BASE + K_GUARD;
        assert!(h.lock_enter(guard));
        assert!(h.lock_leave(guard));
        assert_eq!(
            h.backend.lock_calls,
            vec![
                (BASE + u64::from(K_ENTER.rva), guard),
                (BASE + u64::from(K_LEAVE.rva), guard),
            ]
        );
        assert!(h.remove(COMP, H1));
        assert_eq!(
            h.backend.remove_calls,
            vec![(BASE + u64::from(K_REMOVE.rva), COMP, H1)]
        );
        assert!(h.install(COMP, DEF3, 1));
        assert_eq!(
            h.backend.install_calls,
            vec![(BASE + u64::from(K_INSTALL.rva), COMP, DEF3, 1)]
        );
        h.backend.lock_ok = false;
        assert!(!h.lock_enter(guard));
        h.backend.remove_ok = false;
        assert!(!h.remove(COMP, H1));
        h.backend.install_ok = false;
        assert!(!h.install(COMP, DEF3, 1));

        let slots_addr = BASE.wrapping_add(u64::from(K_SLOTS.rva));
        let options_addr = BASE.wrapping_add(u64::from(K_OPTIONS.rva));
        let free_addr = BASE.wrapping_add(u64::from(K_FREE.rva));
        let read_addr = BASE.wrapping_add(u64::from(K_READ.rva));
        let mut items = GameList::default();
        h.backend.slots_reply = GameList {
            capacity: 2,
            count: 1,
            data: LIST,
            reserved: [0; 2],
        };
        assert!(h.call_slots(slots_addr, 17, &mut items));
        assert_eq!(items.count, 1);
        h.backend.options_reply.insert(
            5,
            GameList {
                capacity: 1,
                count: 1,
                data: OPTIONS_LIST,
                reserved: [0; 2],
            },
        );
        let mut opts = GameList::default();
        assert!(h.call_options(options_addr, 17, 5, &mut opts));
        assert_eq!(opts.data, OPTIONS_LIST);
        assert!(h.call_free(free_addr, LIST));
        let mut item = 0u32;
        h.backend.read_replies.insert(SLOT_HASH, ITEM);
        assert!(h.call_read(read_addr, &mut item, 17, SLOT_HASH));
        assert_eq!(item, ITEM);
        assert_eq!(
            h.backend.slots_calls,
            vec![(slots_addr, 17)]
        );
        assert_eq!(
            h.backend.options_calls,
            vec![(options_addr, 17, 5)]
        );
        assert_eq!(h.backend.free_calls, vec![(free_addr, LIST)]);
        assert_eq!(h.backend.read_calls, vec![(read_addr, 17, SLOT_HASH)]);
        h.backend.slots_fault = true;
        assert!(!h.call_slots(slots_addr, 17, &mut items));
        h.backend.options_fault = true;
        assert!(!h.call_options(options_addr, 17, 5, &mut opts));
        h.backend.free_fault = true;
        assert!(!h.call_free(free_addr, LIST));
        h.backend.read_fault = true;
        assert!(!h.call_read(read_addr, &mut item, 17, SLOT_HASH));

        assert!(h.native_exists(K_FIT_MOD_ITEM));
        h.backend.missing_natives.push(K_FIT_MOD_ITEM);
        assert!(!h.native_exists(K_FIT_MOD_ITEM));
        assert!(h.fit_mod(VKEY, ITEM));
        assert_eq!(h.backend.fit_calls, vec![(VKEY, ITEM)]);
        assert!(h.remove_mod(VKEY, OLD));
        assert_eq!(h.backend.remove_mod_calls, vec![(VKEY, OLD)]);
        h.backend.fit_fault = true;
        assert!(!h.fit_mod(VKEY, ITEM));
        h.backend.remove_fault = true;
        assert!(!h.remove_mod(VKEY, OLD));
        h.backend.item_slot_reply = Some(12);
        assert_eq!(h.call_get_item_slot(K_GET_ITEM_SLOT, ITEM), Some(12));
        assert_eq!(h.backend.item_slot_calls, vec![(K_GET_ITEM_SLOT, ITEM)]);

        assert_eq!(h.flag_usable(DEF1), Some(true));
        assert_eq!(h.backend.flag_calls, vec![DEF1]);
        h.backend.flag_reply = None;
        assert_eq!(h.flag_usable(DEF1), None);
        assert!(!h.faulted());
        assert_eq!(h.fault(), "tuning engine fault");
        assert!(h.faulted());
        assert_eq!(h.backend.fault_calls, 1);
        assert_eq!(h.backend.logs, vec![FAULT_LOG.to_string()]);
        h.log("hello");
        assert_eq!(h.backend.logs.last().map(String::as_str), Some("hello"));
        assert_eq!(h.now_ms(), 1000);
    }

    #[test]
    fn script_env_tuning_flows_through_adapter_host() {
        let mut backend = Mock::fixture();
        let mut state = vs::VehicleShop::new();
        let mut out = TuningSnapshot::default();
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::get_tuning(&mut state, &mut host, VKEY, &mut out),
                None
            );
        }
        assert_eq!(out.equipment.model, MODEL);
        assert_eq!(out.equipment.kit, KIT);
        assert_eq!(out.equipment.preset, PRESET);
        assert_eq!(out.equipment.installed, vec![H1, H2]);
        assert!(!out.pending);
        assert!(out.links_known);
        assert_eq!(out.linked_only, vec![H1, H2, H3]);
        assert_eq!(
            out.slots,
            vec![TuningSlot {
                hash: SLOT_HASH,
                item: OLD,
                options: vec![ITEM],
            }]
        );
        assert!(backend.logs.is_empty());
        assert!(backend.fit_calls.is_empty());
        assert!(backend.remove_mod_calls.is_empty());
        assert_eq!(backend.free_calls.len(), 2);
        assert_eq!(
            backend.free_calls,
            vec![
                (BASE + u64::from(K_FREE.rva), SLOT_LIST),
                (BASE + u64::from(K_FREE.rva), OPTIONS_LIST),
            ]
        );

        let mut item = 0u32;
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::get_tuning_slot(
                    &mut state,
                    &mut host,
                    VKEY,
                    SLOT_HASH,
                    &mut item
                ),
                None
            );
        }
        assert_eq!(item, OLD);
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::set_tuning_part(
                    &mut state,
                    &mut host,
                    VKEY,
                    SLOT_HASH,
                    ITEM
                ),
                None
            );
        }
        assert!(state.pace.waiting(VKEY));
        let mut after = TuningSnapshot::default();
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::get_tuning(&mut state, &mut host, VKEY, &mut after),
                None
            );
        }
        assert!(after.pending);
        assert_eq!(after.slots[0].item, OLD);

        let saved = TuningEquipment {
            model: MODEL,
            kit: KIT,
            preset: PRESET,
            installed: vec![H1, H2],
        };
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::restore_tuning(
                    &mut state,
                    &mut host,
                    VKEY,
                    &saved
                ),
                None
            );
        }
        assert!(state.pace.recent(VKEY, 1000));
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::restore_tuning(
                    &mut state,
                    &mut host,
                    VKEY,
                    &saved
                ),
                Some("tuning pending".to_string())
            );
        }
        assert!(backend.fit_calls.is_empty());
        assert!(backend.remove_mod_calls.is_empty());
        assert_eq!(
            backend.native_calls,
            vec![
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (GET_ENTITY_MODEL, vec![CELL_A, CELL_B]),
                (IS_MODEL_A_VEHICLE, vec![MODEL]),
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (GET_ENTITY_MODEL, vec![CELL_A, CELL_B]),
                (IS_MODEL_A_VEHICLE, vec![MODEL]),
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (GET_ENTITY_MODEL, vec![CELL_A, CELL_B]),
                (IS_MODEL_A_VEHICLE, vec![MODEL]),
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (GET_ENTITY_MODEL, vec![CELL_A, CELL_B]),
                (IS_MODEL_A_VEHICLE, vec![MODEL]),
                (DOES_ENTITY_EXIST, vec![CELL_A, CELL_B]),
                (GET_ENTITY_MODEL, vec![CELL_A, CELL_B]),
                (IS_MODEL_A_VEHICLE, vec![MODEL]),
            ]
        );

        let mut slot_state = vs::VehicleShop::new();
        backend.item_slot_reply = None;
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::tuning_part_slot(&mut slot_state, &mut host, 0),
                0
            );
        }
        assert!(backend.item_slot_calls.is_empty());
        backend.item_slot_reply = Some(12);
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::tuning_part_slot(&mut slot_state, &mut host, ITEM),
                12
            );
        }
        assert_eq!(backend.item_slot_calls, vec![(K_GET_ITEM_SLOT, ITEM)]);
        backend.item_slot_reply = Some(u32::MAX);
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::tuning_part_slot(&mut slot_state, &mut host, ITEM),
                0
            );
        }
        backend.item_slot_reply = None;
        let before = backend.fault_calls;
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::tuning_part_slot(&mut slot_state, &mut host, ITEM),
                0
            );
        }
        assert_eq!(backend.fault_calls, before + 1);
        assert!(backend.faulted);
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(
                vimp_client::script_env_tuning::tuning_part_slot(&mut slot_state, &mut host, ITEM),
                0
            );
        }
    }
}
