use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use vimp_client::localplate::{self, Fault, Signature};
use vimp_client::platesync::{self, LocalResult};
use vimp_client::script_env_vehicle;

use crate::api::Entity;
use crate::natives::guard_call;
use crate::session::app;

const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_A_VEHICLE: u64 = 0xA033_13B3_3C26_950B;
const OBJECT_FROM_REF_RVA: u32 = vimp_client::pendingguard::K_OBJECT_FROM_REF_RVA;

pub trait Backend {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool;
    fn write_bytes(&mut self, at: u64, data: &[u8]) -> bool;
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn resolve_entity(&mut self, entity: Entity) -> u64;
    fn call_visual(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn call_mods(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn call_data(&mut self, addr: u64, owner: u64) -> Option<u64>;
    fn call_encode(
        &mut self,
        addr: u64,
        data: u64,
        text: &str,
        start: i32,
        count: i32,
    ) -> Option<i32>;
    fn call_decode(&mut self, addr: u64, data: u64) -> Option<u64>;
    fn call_apply(&mut self, addr: u64, owner: u64, data: u64) -> bool;
    fn shared_vehicle_net(&self, key: u64) -> Option<u16>;
    fn net_owner(&self, net: u16) -> Option<u16>;
    fn my_id(&self) -> u16;
    fn log(&mut self, line: &str);
}

fn head_of(sig: Signature) -> [u8; 16] {
    match sig {
        Signature::ObjectFromRef => [
            0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74,
            0x1E, 0x48,
        ],
        Signature::Visual => [
            0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x3A,
            0x81, 0xE1,
        ],
        Signature::LookComp => [
            0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x3A,
            0x81, 0xE1,
        ],
        Signature::Data => [
            0x48, 0x83, 0xE1, 0xF0, 0x48, 0x8B, 0x41, 0x28, 0x48, 0x85, 0xC0, 0x74, 0x12, 0x8B,
            0x88, 0x54,
        ],
        Signature::Encode => [
            0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xB9, 0x88,
            0x00, 0x00,
        ],
        Signature::Decode => [
            0x48, 0x8B, 0x81, 0x88, 0x00, 0x00, 0x00, 0x48, 0x8D, 0x91, 0x80, 0x00, 0x00, 0x00,
            0x48, 0x89,
        ],
        Signature::Apply => [
            0x48, 0x83, 0xE1, 0xF0, 0x48, 0x8B, 0x41, 0x28, 0x48, 0x85, 0xC0, 0x74, 0x15, 0x49,
            0x89, 0xD0,
        ],
    }
}

pub struct LowHost<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> LowHost<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        LowHost { backend }
    }

    fn cells(&mut self, vehicle: u64) -> (u64, u64) {
        self.backend.entity_of(vehicle)
    }

    fn addr(&mut self, rva: u32) -> Option<u64> {
        let base = self.backend.game_base();
        (base != 0).then(|| base.wrapping_add(u64::from(rva)))
    }
}

impl<B: Backend> localplate::Host for LowHost<'_, B> {
    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn game_version(&mut self) -> u32 {
        self.backend.game_version()
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        self.backend.native_exists(hash)
    }

    fn head_matches(&mut self, base: u64, signature: Signature) -> bool {
        if base == 0 {
            return false;
        }
        let mut got = [0u8; 16];
        self.backend
            .read_bytes(base.wrapping_add(u64::from(signature.rva())), &mut got)
            && got == head_of(signature)
    }

    fn log(&mut self, line: &str) {
        self.backend.log(line);
    }

    fn vehicle_valid(&mut self, vehicle: u64) -> bool {
        vehicle != 0
    }

    fn does_entity_exist(&mut self, vehicle: u64) -> bool {
        let (a, b) = self.cells(vehicle);
        if a == 0 && b == 0 {
            return false;
        }
        self.backend
            .call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn is_entity_vehicle(&mut self, vehicle: u64) -> bool {
        let (a, b) = self.cells(vehicle);
        if a == 0 && b == 0 {
            return false;
        }
        self.backend
            .call_native(IS_ENTITY_A_VEHICLE, &[a, b])
            .is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)> {
        let (a, b) = self.cells(vehicle);
        if a == 0 && b == 0 {
            return None;
        }
        let object = self.backend.resolve_entity(Entity { a, b });
        if object == 0 {
            return None;
        }
        let mut raw = [0u8; 4];
        if !self.backend.read_bytes(object.wrapping_add(0x9C), &mut raw) {
            return None;
        }
        let id = u32::from_le_bytes(raw);
        ((id & 0x3E0000) == 0x40000).then_some((object, id))
    }

    fn vehicle_plate_type(&mut self, vehicle: u64) -> Result<u32, Fault> {
        let (a, b) = self.cells(vehicle);
        self.backend
            .call_native(localplate::K_PLATE_NATIVE, &[a, b])
            .map(|r| r[0] as u32)
            .ok_or(Fault::Game)
    }

    fn visual(&mut self, id: u32) -> Result<u64, Fault> {
        let addr = self.addr(Signature::Visual.rva()).ok_or(Fault::Game)?;
        self.backend.call_visual(addr, id).ok_or(Fault::Game)
    }

    fn mods(&mut self, id: u32) -> Result<u64, Fault> {
        let addr = self.addr(Signature::LookComp.rva()).ok_or(Fault::Game)?;
        self.backend.call_mods(addr, id).ok_or(Fault::Game)
    }

    fn data(&mut self, owner: u64) -> Result<u64, Fault> {
        let addr = self.addr(Signature::Data.rva()).ok_or(Fault::Game)?;
        self.backend.call_data(addr, owner).ok_or(Fault::Game)
    }

    fn encode(&mut self, data: u64, text: &str, start: i32, count: i32) -> Result<i32, Fault> {
        let addr = self.addr(Signature::Encode.rva()).ok_or(Fault::Game)?;
        self.backend
            .call_encode(addr, data, text, start, count)
            .ok_or(Fault::Game)
    }

    fn decode(&mut self, data: u64) -> Result<u64, Fault> {
        let addr = self.addr(Signature::Decode.rva()).ok_or(Fault::Game)?;
        self.backend.call_decode(addr, data).ok_or(Fault::Game)
    }

    fn apply(&mut self, owner: u64, data: u64) -> Result<(), Fault> {
        let addr = self.addr(Signature::Apply.rva()).ok_or(Fault::Game)?;
        if self.backend.call_apply(addr, owner, data) {
            Ok(())
        } else {
            Err(Fault::Game)
        }
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> Result<bool, Fault> {
        Ok(self.backend.read_bytes(addr, out))
    }

    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), Fault> {
        if self.backend.write_bytes(addr, data) {
            Ok(())
        } else {
            Err(Fault::Memory)
        }
    }
}

pub struct EnvHost<'a, B: Backend> {
    backend: &'a mut B,
    local: &'a mut localplate::LocalPlate,
}

impl<B: Backend> platesync::Host for EnvHost<'_, B> {
    fn owner(&self, net: u16) -> Option<u16> {
        self.backend.net_owner(net)
    }

    fn my_id(&self) -> u16 {
        self.backend.my_id()
    }

    fn shared_vehicle_net(&self, v: u64) -> Option<u16> {
        self.backend.shared_vehicle_net(v)
    }

    fn local_set(&mut self, v: u64, text: Option<&str>) -> LocalResult {
        let mut message = String::new();
        let mut actual = String::new();
        let mut pending = false;
        let ok = {
            let mut low = LowHost {
                backend: &mut *self.backend,
            };
            self.local
                .set(&mut low, v, text.unwrap_or(""), &mut message, &mut actual, &mut pending)
        };
        if ok {
            LocalResult::Done { actual }
        } else if pending {
            LocalResult::Pending
        } else {
            LocalResult::Failed { why: message }
        }
    }

    fn log(&mut self, line: &str) {
        self.backend.log(line);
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
        app().game_base.load(Ordering::Acquire) as u64
    }

    fn game_version(&mut self) -> u32 {
        app().game_build.load(Ordering::Acquire)
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        app()
            .invoker
            .lock()
            .ok()
            .is_some_and(|inv| inv.native_exists(hash))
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
        guard_call(move || unsafe {
            std::ptr::copy_nonoverlapping(at as *const u8, dst, len);
        })
        .is_ok()
    }

    fn write_bytes(&mut self, at: u64, data: &[u8]) -> bool {
        if data.is_empty() {
            return true;
        }
        if !readable(at, data.len()) {
            return false;
        }
        let src = data.as_ptr();
        let len = data.len();
        guard_call(move || unsafe {
            std::ptr::copy_nonoverlapping(src, at as *mut u8, len);
        })
        .is_ok()
    }

    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
        let mut inv = app().invoker.lock().ok()?;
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

    fn resolve_entity(&mut self, entity: Entity) -> u64 {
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

    fn call_visual(&mut self, addr: u64, id: u32) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u32) -> u64 = std::mem::transmute(ptr);
            *slot = f(id);
        });
        ok.is_ok().then_some(out)
    }

    fn call_mods(&mut self, addr: u64, id: u32) -> Option<u64> {
        Self::call_visual(self, addr, id)
    }

    fn call_data(&mut self, addr: u64, owner: u64) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64) -> u64 = std::mem::transmute(ptr);
            *slot = f(owner);
        });
        ok.is_ok().then_some(out)
    }

    fn call_encode(
        &mut self,
        addr: u64,
        data: u64,
        text: &str,
        start: i32,
        count: i32,
    ) -> Option<i32> {
        if addr == 0 {
            return None;
        }
        let c = std::ffi::CString::new(text).ok()?;
        let ptr = addr as usize;
        let cp = c.as_ptr() as usize;
        let mut out = 0i32;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, *const u8, i32, i32) -> i32 =
                std::mem::transmute(ptr);
            *slot = f(data, cp as *const u8, start, count);
        });
        ok.ok().map(|_| out)
    }

    fn call_decode(&mut self, addr: u64, data: u64) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64) -> u64 = std::mem::transmute(ptr);
            *slot = f(data);
        });
        ok.is_ok().then_some(out)
    }

    fn call_apply(&mut self, addr: u64, owner: u64, data: u64) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, u64) = std::mem::transmute(ptr);
            f(owner, data);
        })
        .is_ok()
    }

    fn shared_vehicle_net(&self, key: u64) -> Option<u16> {
        crate::script_worker::shared_vehicle_net(key)
    }

    fn net_owner(&self, net: u16) -> Option<u16> {
        crate::script_worker::net_owner(net)
    }

    fn my_id(&self) -> u16 {
        crate::script_worker::world_my_id()
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

thread_local! {
    static LOCAL: RefCell<localplate::LocalPlate> = RefCell::new(localplate::LocalPlate::new());
    static PLATE: RefCell<platesync::State> = RefCell::new(platesync::State::new());
}

static LIVE: AtomicBool = AtomicBool::new(false);

fn will_write<B: Backend>(backend: &B, state: &platesync::State, vehicle: u64, text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let net = backend.shared_vehicle_net(vehicle).unwrap_or(0);
    if net != 0 && backend.net_owner(net) != Some(backend.my_id()) {
        return false;
    }
    if net != 0 && state.active && !state.blanks && text == vimp_client::plate::BLANK {
        return false;
    }
    if state.cars.get(&net).is_some_and(|c| c.pinned) {
        return false;
    }
    true
}

pub fn vehicle_plate_with<B: Backend>(
    backend: &mut B,
    local: &mut localplate::LocalPlate,
    state: &mut platesync::State,
    vehicle: u64,
    text: &str,
    actual: &mut String,
    pending: &mut bool,
) -> bool {
    if will_write(backend, state, vehicle, text) {
        actual.clear();
    }
    let mut host = EnvHost { backend, local };
    script_env_vehicle::vehicle_plate(state, vehicle, text, actual, pending, &mut host)
}

pub fn vehicle_plate(
    vehicle: Entity,
    text: &str,
    actual: &mut String,
    pending: &mut bool,
) -> bool {
    let key = crate::script_worker::key_of(vimp_client::scripts::env::Entity {
        a: vehicle.a,
        b: vehicle.b,
    });
    let mut backend = ProdBackend;
    LOCAL.with(|l| {
        PLATE.with(|p| {
            let mut local = l.borrow_mut();
            let mut state = p.borrow_mut();
            vehicle_plate_with(
                &mut backend,
                &mut local,
                &mut state,
                key,
                text,
                actual,
                pending,
            )
        })
    })
}

pub fn reset() {
    PLATE.with(|p| *p.borrow_mut() = platesync::State::new());
}

pub(crate) fn after_preset(net: u16, now: u64) {
    PLATE.with(|p| p.borrow_mut().after_preset(net, now));
}

pub fn on_server() {
    LIVE.store(true, Ordering::Relaxed);
}

pub fn left_server() {
    if LIVE.swap(false, Ordering::Relaxed) {
        reset();
    }
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    PLATE.with(|p| *p.borrow_mut() = platesync::State::new());
    LOCAL.with(|l| *l.borrow_mut() = localplate::LocalPlate::new());
    LIVE.store(false, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::localplate::Host as _;
    use vimp_client::plate::BLANK;

    const BASE: u64 = 0x1000_0000;
    const PLATE_ADDR: u64 = 0x2000_0000;
    const MODS_ADDR: u64 = 0x2100_0000;
    const VISUAL_ADDR: u64 = 0x2200_0000;
    const FONT_ADDR: u64 = 0x2300_0000;
    const SCRATCH_ADDR: u64 = 0x2400_0000;
    const OBJECT: u64 = 0x2500_0000;
    const OWNER: u64 = 0x12003;
    const ENTITY_A: u64 = 0xAA;
    const ENTITY_B: u64 = 0xBB;
    const KEY: u64 = 7;
    const ID: u32 = 0x0004_0007;
    const VEHICLE_ID: u32 = 0x0004_0007;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        base: u64,
        version: u32,
        natives: BTreeSet<u64>,
        native_ret: BTreeMap<u64, [u64; 4]>,
        native_calls: Vec<(u64, Vec<u64>)>,
        cells: BTreeMap<u64, (u64, u64)>,
        resolved: BTreeMap<(u64, u64), u64>,
        plate_type_ok: bool,
        apply_ok: bool,
        encode_error: bool,
        write_fail: bool,
        shared_net: Option<u16>,
        owner: Option<u16>,
        my_id: u16,
        logs: Vec<String>,
        visual_calls: Vec<u32>,
        encodes: Vec<String>,
        applies: usize,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                mem: BTreeMap::new(),
                base: BASE,
                version: localplate::K_PLATE_BUILD,
                natives: BTreeSet::new(),
                native_ret: BTreeMap::new(),
                native_calls: Vec::new(),
                cells: BTreeMap::new(),
                resolved: BTreeMap::new(),
                plate_type_ok: true,
                apply_ok: true,
                encode_error: false,
                write_fail: false,
                shared_net: None,
                owner: None,
                my_id: 1,
                logs: Vec::new(),
                visual_calls: Vec::new(),
                encodes: Vec::new(),
                applies: 0,
            }
        }

        fn put(&mut self, at: u64, data: &[u8]) {
            for (i, b) in data.iter().enumerate() {
                self.mem.insert(at.wrapping_add(i as u64), *b);
            }
        }

        fn put_u32(&mut self, at: u64, v: u32) {
            self.put(at, &v.to_le_bytes());
        }

        fn put_u64(&mut self, at: u64, v: u64) {
            self.put(at, &v.to_le_bytes());
        }

        fn glyphs(&self) -> [u8; 8] {
            let mut out = [0u8; 8];
            for (i, b) in out.iter_mut().enumerate() {
                *b = self.mem.get(&(PLATE_ADDR + 0x80 + i as u64)).copied().unwrap_or(0);
            }
            out
        }
    }

    impl Backend for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.version
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.cells.get(&key).copied().unwrap_or((0, 0))
        }

        fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
            for (i, b) in out.iter_mut().enumerate() {
                let Some(v) = self.mem.get(&at.wrapping_add(i as u64)) else {
                    return false;
                };
                *b = *v;
            }
            true
        }

        fn write_bytes(&mut self, at: u64, data: &[u8]) -> bool {
            if self.write_fail {
                return false;
            }
            self.put(at, data);
            true
        }

        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.native_calls.push((id, args.to_vec()));
            if id == localplate::K_PLATE_NATIVE && !self.plate_type_ok {
                return None;
            }
            self.native_ret.get(&id).copied()
        }

        fn resolve_entity(&mut self, entity: Entity) -> u64 {
            self.resolved
                .get(&(entity.a, entity.b))
                .copied()
                .unwrap_or(0)
        }

        fn call_visual(&mut self, addr: u64, id: u32) -> Option<u64> {
            let want = self.base.wrapping_add(u64::from(Signature::Visual.rva()));
            if addr != want || id != VEHICLE_ID {
                return None;
            }
            self.visual_calls.push(id);
            Some(VISUAL_ADDR)
        }

        fn call_mods(&mut self, addr: u64, id: u32) -> Option<u64> {
            let want = self.base.wrapping_add(u64::from(Signature::LookComp.rva()));
            if addr != want || id != VEHICLE_ID {
                return None;
            }
            Some(MODS_ADDR)
        }

        fn call_data(&mut self, addr: u64, owner: u64) -> Option<u64> {
            let want = self.base.wrapping_add(u64::from(Signature::Data.rva()));
            if addr != want || owner != OWNER {
                return None;
            }
            Some(PLATE_ADDR)
        }

        fn call_encode(
            &mut self,
            addr: u64,
            data: u64,
            text: &str,
            start: i32,
            count: i32,
        ) -> Option<i32> {
            let want = self.base.wrapping_add(u64::from(Signature::Encode.rva()));
            if addr != want || data != PLATE_ADDR || start != 0 || count != 8 {
                return None;
            }
            self.encodes.push(text.to_string());
            let mut centred = [b' '; 8];
            if !self.encode_error {
                let bytes = text.as_bytes();
                let len = bytes.len().min(8);
                let at = (8 - len) / 2;
                centred[at..at + len].copy_from_slice(&bytes[..len]);
            } else {
                centred = *b"INVALID ";
            }
            self.put(PLATE_ADDR + 0x80, &centred);
            Some(0)
        }

        fn call_decode(&mut self, addr: u64, data: u64) -> Option<u64> {
            let want = self.base.wrapping_add(u64::from(Signature::Decode.rva()));
            if addr != want || data != PLATE_ADDR {
                return None;
            }
            let bytes = self.glyphs();
            self.put(SCRATCH_ADDR, &bytes);
            Some(SCRATCH_ADDR)
        }

        fn call_apply(&mut self, addr: u64, owner: u64, data: u64) -> bool {
            let want = self.base.wrapping_add(u64::from(Signature::Apply.rva()));
            if addr != want || owner != OWNER || data != PLATE_ADDR {
                return false;
            }
            self.applies += 1;
            self.apply_ok
        }

        fn shared_vehicle_net(&self, key: u64) -> Option<u16> {
            if key == KEY {
                self.shared_net
            } else {
                None
            }
        }

        fn net_owner(&self, _net: u16) -> Option<u16> {
            self.owner
        }

        fn my_id(&self) -> u16 {
            self.my_id
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn fixture() -> Mock {
        let mut m = Mock::new();
        for sig in Signature::ALL {
            m.put(BASE + u64::from(sig.rva()), &head_of(sig));
        }
        m.natives.insert(DOES_ENTITY_EXIST);
        m.natives.insert(IS_ENTITY_A_VEHICLE);
        m.natives.insert(localplate::K_PLATE_NATIVE);
        m.native_ret.insert(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
        m.native_ret.insert(IS_ENTITY_A_VEHICLE, [1, 0, 0, 0]);
        m.native_ret.insert(localplate::K_PLATE_NATIVE, [2, 0, 0, 0]);
        m.cells.insert(KEY, (ENTITY_A, ENTITY_B));
        m.resolved.insert((ENTITY_A, ENTITY_B), OBJECT);
        m.put_u32(OBJECT + 0x9C, ID);
        m.put_u64(VISUAL_ADDR + 8, OWNER);
        m.put_u64(PLATE_ADDR + 0x88, FONT_ADDR);
        m.put_u64(FONT_ADDR + 0x10, 0x99);
        m.put(PLATE_ADDR + 0x80, b"OLD     ");
        m.put(MODS_ADDR + 0x508, &[0u8; 9]);
        m
    }

    #[test]
    fn head_checks_match_the_localplate_table() {
        let mut m = fixture();
        let mut host = LowHost::new(&mut m);
        assert!(!host.head_matches(0, Signature::ObjectFromRef));
        for sig in Signature::ALL {
            assert!(host.head_matches(BASE, sig));
        }
        let at = BASE + u64::from(Signature::Data.rva());
        m.mem.remove(&at);
        assert!(!LowHost::new(&mut m).head_matches(BASE, Signature::Data));
    }

    #[test]
    fn local_set_writes_reads_and_clears_a_plate() {
        let mut m = fixture();
        let mut local = localplate::LocalPlate::new();
        let mut state = platesync::State::new();
        let mut actual = String::new();
        let mut pending = false;
        assert!(vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            "NEW",
            &mut actual,
            &mut pending
        ));
        assert_eq!(actual, "NEW");
        assert!(!pending);
        assert_eq!(m.glyphs(), *b"  NEW   ");
        assert_eq!(m.encodes, vec!["NEW"]);
        assert_eq!(m.applies, 1);
        assert!(m.logs.is_empty());
        actual.clear();
        assert!(vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            "",
            &mut actual,
            &mut pending
        ));
        assert_eq!(actual, "NEW");
        assert_eq!(m.encodes, vec!["NEW"]);
        actual.clear();
        assert!(vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            BLANK,
            &mut actual,
            &mut pending
        ));
        assert_eq!(actual, BLANK);
        assert_eq!(m.glyphs(), *b"        ");
        actual.clear();
        assert!(vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            "",
            &mut actual,
            &mut pending
        ));
        assert_eq!(actual, BLANK);
    }

    #[test]
    fn remote_vehicle_requires_ownership_and_queues_the_wanted_text() {
        let mut m = fixture();
        m.shared_net = Some(9);
        m.owner = Some(5);
        m.my_id = 1;
        let mut local = localplate::LocalPlate::new();
        let mut state = platesync::State::new();
        state.active = true;
        let mut actual = String::from("OLD");
        let mut pending = false;
        assert!(!vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            "NEW",
            &mut actual,
            &mut pending
        ));
        assert_eq!(actual, "OLD");
        assert!(m.encodes.is_empty());
        m.owner = Some(1);
        actual.clear();
        assert!(vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            "NEW",
            &mut actual,
            &mut pending
        ));
        assert_eq!(actual, "NEW");
        assert_eq!(state.cars.get(&9).map(|c| c.wanted.as_str()), Some("NEW"));
    }

    #[test]
    fn plate_type_pending_and_apply_failure_paths() {
        let mut m = fixture();
        let mut local = localplate::LocalPlate::new();
        let mut state = platesync::State::new();
        let mut actual = String::new();
        let mut pending = false;
        m.resolved.clear();
        assert!(!vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            "NEW",
            &mut actual,
            &mut pending
        ));
        assert!(pending);
        assert_eq!(actual, "");
        let mut m = fixture();
        m.native_ret.insert(localplate::K_PLATE_NATIVE, [3, 0, 0, 0]);
        let mut local = localplate::LocalPlate::new();
        let mut actual = String::new();
        assert!(!vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            "NEW",
            &mut actual,
            &mut pending
        ));
        assert!(!pending);
        assert!(m
            .logs
            .contains(&"plate: local write failed: This vehicle has no plate.".to_string()));
        let mut m = fixture();
        m.apply_ok = false;
        let mut local = localplate::LocalPlate::new();
        let mut actual = String::new();
        assert!(!vehicle_plate_with(
            &mut m,
            &mut local,
            &mut state,
            KEY,
            "NEW",
            &mut actual,
            &mut pending
        ));
        assert!(m
            .logs
            .iter()
            .any(|l| l == "plate: local write failed: Game plate call failed."));
    }

    #[test]
    fn server_transitions_reset_plate_state() {
        on_server();
        PLATE.with(|p| p.borrow_mut().active = true);
        left_server();
        assert!(!PLATE.with(|p| p.borrow().active));
        PLATE.with(|p| p.borrow_mut().active = true);
        left_server();
        assert!(PLATE.with(|p| p.borrow().active));
        reset_for_tests();
        let mut actual = String::from("old");
        let mut pending = true;
        assert!(!vehicle_plate(
            Entity { a: 0, b: 0 },
            "",
            &mut actual,
            &mut pending
        ));
        assert!(actual.is_empty());
        assert!(!pending);
        reset_for_tests();
    }
}
