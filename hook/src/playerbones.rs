use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use vimp_client::bonepreview::{Batch, Scan};
use vimp_client::playerbones::{self, MhInit, PlayerBones};
use vimp_client::script_env_bone;
use vimp_client::scripts::env::{BoneBatch, BoneScan};

use crate::api::{Entity, PLAYER_PED_ID};
use crate::detour::RawDetour;
use crate::natives::guard_call;
use crate::session::app;

const IS_PED_HUMAN: u64 = 0x566D_8862_467F_F9E2;

pub trait Backend {
    fn tick_ms(&mut self) -> u64;
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool;
    fn resolve(&mut self, base: u64) -> Option<(u64, u64)>;
    fn parent(&mut self, base: u64, state: u64, id: i32) -> i32;
    fn tag_bone(&mut self, base: u64, ped: u64, tag: u32) -> i32;
    fn apply_state(&mut self, base: u64, state: u64) -> bool;
    fn write_bones(&mut self, base: u64, dest: u64, values: &[f32; 11]) -> bool;
    fn mh_initialize(&mut self) -> MhInit;
    fn mh_create_hook(&mut self, target: u64) -> Option<u64>;
    fn mh_enable_hook(&mut self, target: u64) -> bool;
    fn mh_remove_hook(&mut self, target: u64);
    fn mh_disable_hook(&mut self, target: u64);
    fn try_lock_gate(&mut self) -> bool;
    fn lock_gate(&mut self);
    fn unlock_gate(&mut self);
    fn original_eval(
        &mut self,
        original: u64,
        state: u64,
        frame: u64,
        records: u64,
        defaults: u64,
    ) -> u64;
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }
}

impl<B: Backend> playerbones::Host for Host<'_, B> {
    fn tick_ms(&mut self) -> u64 {
        self.backend.tick_ms()
    }

    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn game_version(&mut self) -> u32 {
        self.backend.game_version()
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        self.backend.read_bytes(addr, out)
    }

    fn resolve(&mut self, base: u64) -> Option<(u64, u64)> {
        self.backend.resolve(base)
    }

    fn parent(&mut self, base: u64, state: u64, id: i32) -> i32 {
        self.backend.parent(base, state, id)
    }

    fn tag_bone(&mut self, base: u64, ped: u64, tag: u32) -> i32 {
        self.backend.tag_bone(base, ped, tag)
    }

    fn apply_state(&mut self, base: u64, state: u64) -> bool {
        self.backend.apply_state(base, state)
    }

    fn write_bones(&mut self, base: u64, dest: u64, values: &[f32; 11]) -> bool {
        self.backend.write_bones(base, dest, values)
    }

    fn mh_initialize(&mut self) -> MhInit {
        self.backend.mh_initialize()
    }

    fn mh_create_hook(&mut self, target: u64) -> Option<u64> {
        self.backend.mh_create_hook(target)
    }

    fn mh_enable_hook(&mut self, target: u64) -> bool {
        self.backend.mh_enable_hook(target)
    }

    fn mh_remove_hook(&mut self, target: u64) {
        self.backend.mh_remove_hook(target);
    }

    fn mh_disable_hook(&mut self, target: u64) {
        self.backend.mh_disable_hook(target);
    }

    fn try_lock_gate(&mut self) -> bool {
        self.backend.try_lock_gate()
    }

    fn lock_gate(&mut self) {
        self.backend.lock_gate();
    }

    fn unlock_gate(&mut self) {
        self.backend.unlock_gate();
    }

    fn original_eval(
        &mut self,
        original: u64,
        state: u64,
        frame: u64,
        records: u64,
        defaults: u64,
    ) -> u64 {
        self.backend
            .original_eval(original, state, frame, records, defaults)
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
                q as *const c_void,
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

type EvalFn = unsafe extern "system" fn(*mut c_void, *mut f32, *mut u8, usize) -> usize;

fn call_eval(
    original: u64,
    state: *mut c_void,
    frame: *mut f32,
    records: *mut u8,
    defaults: usize,
) -> usize {
    if original == 0 {
        return 0;
    }
    let f: EvalFn = unsafe { std::mem::transmute(original as usize) };
    let mut out = 0usize;
    let slot = &mut out;
    let _ = guard_call(move || unsafe {
        *slot = f(state, frame, records, defaults);
    });
    out
}

static STATE: Mutex<Option<PlayerBones>> = Mutex::new(None);
static HOOK: Mutex<Option<RawDetour>> = Mutex::new(None);
static ORIGINAL: AtomicU64 = AtomicU64::new(0);
static MH_INIT: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn eval_hook(
    state: *mut c_void,
    frame: *mut f32,
    records: *mut u8,
    defaults: usize,
) -> usize {
    let state_u = state as usize as u64;
    if let Ok(mut guard) = STATE.try_lock() {
        let bones = guard.get_or_insert_with(PlayerBones::new);
        let mut backend = ProdBackend;
        let mut host = Host::new(&mut backend);
        return bones.evaluate(
            &mut host,
            state_u,
            frame as usize as u64,
            records as usize as u64,
            defaults as u64,
        ) as usize;
    }
    call_eval(
        ORIGINAL.load(Ordering::Acquire),
        state,
        frame,
        records,
        defaults,
    )
}

fn native_call(id: u64, args: &[u64]) -> Option<[u64; 4]> {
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

fn call_i32_at(addr: u64, arg0: u64, arg1: i32) -> Option<i32> {
    if addr == 0 {
        return None;
    }
    let ptr = addr as usize;
    let mut out = 0i32;
    let slot = &mut out;
    let ok = guard_call(move || unsafe {
        let f: unsafe extern "system" fn(*mut c_void, i32) -> i32 = std::mem::transmute(ptr);
        *slot = f(arg0 as *mut c_void, arg1);
    });
    ok.ok().map(|_| out)
}

fn call_u64_in_at(addr: u64, arg: u64) -> Option<u64> {
    if addr == 0 {
        return None;
    }
    let ptr = addr as usize;
    let mut out = 0u64;
    let slot = &mut out;
    let ok = guard_call(move || unsafe {
        let f: unsafe extern "system" fn(*mut c_void) -> u64 = std::mem::transmute(ptr);
        *slot = f(arg as *mut c_void);
    });
    ok.ok().map(|_| out)
}

pub struct ProdBackend;

impl Backend for ProdBackend {
    fn tick_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn game_base(&mut self) -> u64 {
        app().game_base.load(Ordering::Acquire) as u64
    }

    fn game_version(&mut self) -> u32 {
        app().game_build.load(Ordering::Acquire)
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

    fn resolve(&mut self, base: u64) -> Option<(u64, u64)> {
        if base == 0 {
            return None;
        }
        let ped_ret = native_call(PLAYER_PED_ID, &[])?;
        let entity = Entity {
            a: ped_ret[0],
            b: ped_ret[1],
        };
        if !entity.valid() {
            return None;
        }
        let human = native_call(IS_PED_HUMAN, &[entity.a, entity.b])?;
        if human[0] & 0xFF == 0 {
            return None;
        }
        let resolve_ped = base.wrapping_add(playerbones::K_RESOLVE_PED_RVA);
        let ptr = resolve_ped as usize;
        let handle = entity;
        let mut ped = 0u64;
        let slot = &mut ped;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*const Entity) -> u64 = std::mem::transmute(ptr);
            *slot = f(&handle);
        })
        .ok()?;
        if ped == 0 {
            return None;
        }
        let resolve_state = base.wrapping_add(playerbones::K_RESOLVE_STATE_RVA);
        let state = call_u64_in_at(resolve_state, ped)?;
        if state == 0 {
            None
        } else {
            Some((ped, state))
        }
    }

    fn parent(&mut self, base: u64, state: u64, id: i32) -> i32 {
        let addr = base.wrapping_add(playerbones::K_PARENT_RVA);
        call_i32_at(addr, state, id).unwrap_or(i32::MIN)
    }

    fn tag_bone(&mut self, base: u64, ped: u64, tag: u32) -> i32 {
        let addr = base.wrapping_add(playerbones::K_TAG_BONE_RVA);
        if addr == 0 {
            return -1;
        }
        let ptr = addr as usize;
        let mut out = 0i32;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*mut c_void, u32) -> i32 = std::mem::transmute(ptr);
            *slot = f(ped as *mut c_void, tag);
        });
        if ok.is_ok() {
            out
        } else {
            -1
        }
    }

    fn apply_state(&mut self, base: u64, state: u64) -> bool {
        let addr = base.wrapping_add(playerbones::K_APPLY_STATE_RVA);
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*mut c_void) = std::mem::transmute(ptr);
            f(state as *mut c_void);
        })
        .is_ok()
    }

    fn write_bones(&mut self, _base: u64, dest: u64, values: &[f32; 11]) -> bool {
        if dest == 0 || !readable(dest, 44) {
            return false;
        }
        let vals = *values;
        guard_call(move || unsafe {
            for j in 0..11 {
                if j != 7 {
                    std::ptr::write_volatile(dest.wrapping_add((j * 4) as u64) as *mut f32, vals[j]);
                }
            }
        })
        .is_ok()
    }

    fn mh_initialize(&mut self) -> MhInit {
        if MH_INIT.swap(true, Ordering::AcqRel) {
            MhInit::AlreadyInitialized
        } else {
            MhInit::Ok
        }
    }

    fn mh_create_hook(&mut self, target: u64) -> Option<u64> {
        let mut guard = HOOK.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            return None;
        }
        let detour = unsafe { RawDetour::new(target as *const u8, eval_hook as *const u8) }.ok()?;
        let trampoline = detour.trampoline() as usize as u64;
        ORIGINAL.store(trampoline, Ordering::Release);
        *guard = Some(detour);
        Some(trampoline)
    }

    fn mh_enable_hook(&mut self, target: u64) -> bool {
        let mut guard = HOOK.lock().unwrap_or_else(|e| e.into_inner());
        let Some(detour) = guard.as_mut() else {
            return false;
        };
        if detour.target() as usize as u64 != target {
            return false;
        }
        detour.enable().is_ok()
    }

    fn mh_remove_hook(&mut self, target: u64) {
        let taken = {
            let mut guard = HOOK.lock().unwrap_or_else(|e| e.into_inner());
            let matches = guard
                .as_ref()
                .is_some_and(|d| d.target() as usize as u64 == target);
            if matches {
                guard.take()
            } else {
                None
            }
        };
        if taken.is_some() {
            ORIGINAL.store(0, Ordering::Release);
        }
        drop(taken);
    }

    fn mh_disable_hook(&mut self, target: u64) {
        let mut guard = HOOK.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(detour) = guard.as_mut() {
            if detour.target() as usize as u64 == target {
                let _ = detour.disable();
            }
        }
    }

    fn try_lock_gate(&mut self) -> bool {
        true
    }

    fn lock_gate(&mut self) {}

    fn unlock_gate(&mut self) {}

    fn original_eval(
        &mut self,
        original: u64,
        state: u64,
        frame: u64,
        records: u64,
        defaults: u64,
    ) -> u64 {
        let ptr = if original != 0 {
            original
        } else {
            ORIGINAL.load(Ordering::Acquire)
        };
        call_eval(
            ptr,
            state as usize as *mut c_void,
            frame as usize as *mut f32,
            records as usize as *mut u8,
            defaults as usize,
        ) as u64
    }
}

fn with_bones<R>(f: impl FnOnce(&mut PlayerBones, &mut ProdBackend) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let bones = guard.get_or_insert_with(PlayerBones::new);
    let mut backend = ProdBackend;
    f(bones, &mut backend)
}

pub fn scan(name: &str, out: &mut Scan) -> u32 {
    with_bones(|bones, backend| {
        let mut host = Host::new(backend);
        bones.scan(&mut host, name, out)
    })
}

pub fn preview(name: &str, token: u32, next: &Batch, passes: &mut u32) -> bool {
    with_bones(|bones, backend| {
        let mut host = Host::new(backend);
        bones.preview(&mut host, name, token, next, passes)
    })
}

pub fn clear(name: &str) {
    with_bones(|bones, backend| {
        let mut host = Host::new(backend);
        bones.clear(&mut host, name);
    });
}

pub fn tick() {
    with_bones(|bones, backend| {
        let mut host = Host::new(backend);
        bones.tick(&mut host);
    });
}

pub fn shutdown() {
    with_bones(|bones, backend| {
        let mut host = Host::new(backend);
        bones.shutdown(&mut host);
    });
}

struct EnvBridge;

impl script_env_bone::Host for EnvBridge {
    fn scan(&mut self, resource: &str, out: &mut Scan) -> u32 {
        scan(resource, out)
    }

    fn preview(&mut self, resource: &str, token: u32, batch: &Batch, passes: &mut u32) -> bool {
        preview(resource, token, batch, passes)
    }

    fn clear(&mut self, resource: &str) {
        clear(resource);
    }
}

pub fn scan_bones(resource: &str, out: &mut BoneScan) -> u32 {
    let mut host = EnvBridge;
    script_env_bone::scan_bones(&mut host, resource, out)
}

pub fn preview_bones(resource: &str, token: u32, batch: &BoneBatch, frames: &mut u32) -> bool {
    let mut host = EnvBridge;
    script_env_bone::preview_bones(&mut host, resource, token, batch, frames)
}

pub fn clear_bones(resource: &str) {
    let mut host = EnvBridge;
    script_env_bone::clear_bones(&mut host, resource);
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }
    let taken = {
        let mut guard = HOOK.lock().unwrap_or_else(|e| e.into_inner());
        guard.take()
    };
    drop(taken);
    ORIGINAL.store(0, Ordering::Release);
    MH_INIT.store(false, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vimp_client::bonepreview::Edit;
    use vimp_client::playerbones::{K_BUILD, K_EVAL_RVA, K_HEADS, K_LEASE_MS, K_TAG_BONE_RVA};

    const BASE: u64 = 0x1_4000_0000;
    const STATE: u64 = 0x2_0000;
    const PED: u64 = 0x3_0000;
    const DATA: u64 = 0x4_0000;

    struct Mock {
        now: u64,
        base: u64,
        version: u32,
        mem: BTreeMap<u64, u8>,
        resolve_result: Option<(u64, u64)>,
        parents: BTreeMap<i32, i32>,
        parent_calls: Vec<(u64, i32)>,
        tags: BTreeMap<u32, i32>,
        tag_calls: Vec<(u64, u32)>,
        apply_ok: bool,
        applies: Vec<u64>,
        write_ok: bool,
        writes: Vec<(u64, [f32; 11])>,
        mh_init: MhInit,
        mh_create: Option<u64>,
        mh_enabled: bool,
        mh_create_calls: Vec<u64>,
        mh_enable_calls: Vec<u64>,
        mh_remove_calls: Vec<u64>,
        mh_disable_calls: Vec<u64>,
        try_lock_result: bool,
        lock_calls: usize,
        unlock_calls: usize,
        eval_original: u64,
        eval_args: Option<(u64, u64, u64, u64, u64)>,
        eval_result: u64,
        events: Vec<&'static str>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                now: 1000,
                base: BASE,
                version: K_BUILD,
                mem: BTreeMap::new(),
                resolve_result: Some((PED, STATE)),
                parents: BTreeMap::new(),
                parent_calls: Vec::new(),
                tags: BTreeMap::new(),
                tag_calls: Vec::new(),
                apply_ok: true,
                applies: Vec::new(),
                write_ok: true,
                writes: Vec::new(),
                mh_init: MhInit::Ok,
                mh_create: Some(0xABCD),
                mh_enabled: true,
                mh_create_calls: Vec::new(),
                mh_enable_calls: Vec::new(),
                mh_remove_calls: Vec::new(),
                mh_disable_calls: Vec::new(),
                try_lock_result: true,
                lock_calls: 0,
                unlock_calls: 0,
                eval_original: 0,
                eval_args: None,
                eval_result: 77,
                events: Vec::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_i32(&mut self, addr: u64, v: i32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_i16(&mut self, addr: u64, v: i16) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_f32s(&mut self, addr: u64, values: &[f32]) {
            for (i, v) in values.iter().enumerate() {
                self.put(addr.wrapping_add((i * 4) as u64), &v.to_le_bytes());
            }
        }

        fn with_heads() -> Self {
            let mut host = Mock::new();
            for (offset, bytes) in K_HEADS {
                host.put(BASE.wrapping_add(offset), &bytes);
            }
            host
        }

        fn object_addr(&self, n: i32, slot: i32) -> u64 {
            DATA.wrapping_add(48 * (n as u64 + 1 + slot as u64))
        }

        fn map_addr(&self, n: i32) -> u64 {
            DATA.wrapping_add(48 * (2 * n as u64 + 1))
        }

        fn layout(&mut self, n: i32, count: i32, map: &[i16]) {
            self.put_u64(STATE, DATA);
            self.put_i32(STATE + 0x1D8, n);
            self.put_i32(STATE + 0x1D4, count);
            let base = self.map_addr(n);
            for (i, v) in map.iter().enumerate() {
                self.put_i16(base.wrapping_add((i * 2) as u64), *v);
            }
        }

        fn pose(&mut self, n: i32, slot: i32, rot: [f32; 4], pos: [f32; 3]) {
            let addr = self.object_addr(n, slot);
            let values = [
                rot[0], rot[1], rot[2], rot[3], pos[0], pos[1], pos[2], 0.0, 1.0, 1.0, 1.0,
            ];
            self.put_f32s(addr, &values);
        }
    }

    impl Backend for Mock {
        fn tick_ms(&mut self) -> u64 {
            self.events.push("tick");
            self.now
        }

        fn game_base(&mut self) -> u64 {
            self.events.push("base");
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.events.push("version");
            self.version
        }

        fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
            self.events.push("read");
            let mut bytes = Vec::with_capacity(out.len());
            for i in 0..out.len() {
                let Some(b) = self.mem.get(&at.wrapping_add(i as u64)) else {
                    return false;
                };
                bytes.push(*b);
            }
            out.copy_from_slice(&bytes);
            true
        }

        fn resolve(&mut self, base: u64) -> Option<(u64, u64)> {
            self.events.push("resolve");
            assert_eq!(base, self.base);
            self.resolve_result
        }

        fn parent(&mut self, base: u64, state: u64, id: i32) -> i32 {
            self.events.push("parent");
            assert_eq!(base, self.base);
            self.parent_calls.push((state, id));
            self.parents.get(&id).copied().unwrap_or(0)
        }

        fn tag_bone(&mut self, base: u64, ped: u64, tag: u32) -> i32 {
            self.events.push("tag");
            assert_eq!(base, self.base);
            self.tag_calls.push((ped, tag));
            self.tags.get(&tag).copied().unwrap_or(-1)
        }

        fn apply_state(&mut self, base: u64, state: u64) -> bool {
            self.events.push("apply");
            assert_eq!(base, self.base);
            self.applies.push(state);
            self.apply_ok
        }

        fn write_bones(&mut self, base: u64, dest: u64, values: &[f32; 11]) -> bool {
            self.events.push("write");
            assert_eq!(base, self.base);
            if !self.write_ok {
                return false;
            }
            self.writes.push((dest, *values));
            true
        }

        fn mh_initialize(&mut self) -> MhInit {
            self.events.push("mh_init");
            self.mh_init
        }

        fn mh_create_hook(&mut self, target: u64) -> Option<u64> {
            self.events.push("mh_create");
            self.mh_create_calls.push(target);
            self.mh_create
        }

        fn mh_enable_hook(&mut self, target: u64) -> bool {
            self.events.push("mh_enable");
            self.mh_enable_calls.push(target);
            self.mh_enabled
        }

        fn mh_remove_hook(&mut self, target: u64) {
            self.events.push("mh_remove");
            self.mh_remove_calls.push(target);
        }

        fn mh_disable_hook(&mut self, target: u64) {
            self.events.push("mh_disable");
            self.mh_disable_calls.push(target);
        }

        fn try_lock_gate(&mut self) -> bool {
            self.events.push("try_lock");
            self.try_lock_result
        }

        fn lock_gate(&mut self) {
            self.events.push("lock");
            self.lock_calls += 1;
        }

        fn unlock_gate(&mut self) {
            self.events.push("unlock");
            self.unlock_calls += 1;
        }

        fn original_eval(
            &mut self,
            original: u64,
            state: u64,
            frame: u64,
            records: u64,
            defaults: u64,
        ) -> u64 {
            self.events.push("original");
            self.eval_original = original;
            self.eval_args = Some((original, state, frame, records, defaults));
            self.eval_result
        }
    }

    fn fixture() -> Mock {
        let mut m = Mock::with_heads();
        m.layout(2, 2, &[0, 1]);
        m.pose(2, 0, [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0]);
        m.pose(2, 1, [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0]);
        m.parents.insert(0, 0);
        m.parents.insert(1, 0);
        m.tags.insert(10, 0);
        m.tags.insert(11, 1);
        m.put_f32s(
            DATA + 48,
            &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0],
        );
        m
    }

    fn one_batch() -> Batch {
        Batch {
            count: 1,
            rows: vec![Edit {
                bone: 1,
                delta: [0.1, -0.12, 0.05],
                scale: [1.0, 2.0, 1.0],
                rotation: [0.0, 1.0, 0.0, 0.0],
            }],
        }
    }

    #[test]
    fn host_installs_scans_previews_evaluates_and_shuts_down() {
        let mut m = fixture();
        let mut host = Host::new(&mut m);
        let mut bones = PlayerBones::new();
        assert!(bones.install(&mut host));
        assert_eq!(host.backend.mh_create_calls, vec![BASE + K_EVAL_RVA]);
        assert_eq!(host.backend.mh_enable_calls, vec![BASE + K_EVAL_RVA]);
        assert_eq!(bones.original(), Some(0xABCD));
        let mut out = Scan {
            tag_count: 2,
            tags: vec![10, 11],
            ..Scan::default()
        };
        assert_eq!(bones.scan(&mut host, "ped", &mut out), 1);
        assert_eq!(out.count, 2);
        assert_eq!(out.slots, 2);
        assert_eq!(out.indices, vec![0, 1]);
        assert_eq!(out.bones[0].slot, 0);
        assert_eq!(out.bones[1].slot, 1);
        assert_eq!(host.backend.tag_calls, vec![(PED, 10), (PED, 11)]);
        let batch = one_batch();
        let mut passes = 9;
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        assert_eq!(passes, 0);
        assert_eq!(bones.active(), STATE);
        assert_eq!(bones.lease(), 1000 + K_LEASE_MS);
        assert!(host.backend.writes.is_empty());
        assert!(host.backend.applies.is_empty());
        host.backend.events.clear();
        host.backend.eval_result = 99;
        assert_eq!(bones.evaluate(&mut host, STATE, 7, 8, 9), 99);
        assert_eq!(host.backend.eval_args, Some((0xABCD, STATE, 7, 8, 9)));
        assert_eq!(bones.frames(), 1);
        assert_eq!(bones.active(), STATE);
        assert_eq!(host.backend.applies, vec![STATE]);
        assert_eq!(host.backend.writes.len(), 2);
        assert_eq!(host.backend.writes[0].0, DATA + 48);
        assert_eq!(
            &host.backend.writes[0].1[..4],
            &[0.0, 1.0, 0.0, 0.0]
        );
        assert_eq!(host.backend.writes[0].1[7], 0.5);
        assert_eq!(
            &host.backend.writes[1].1[..4],
            &[0.0, 0.0, 0.0, 1.0]
        );
        assert!(host.backend.events.contains(&"try_lock"));
        assert!(host.backend.events.contains(&"unlock"));
        host.backend.lock_calls = 0;
        host.backend.unlock_calls = 0;
        bones.clear(&mut host, "ped");
        assert_eq!(bones.skeleton(), 0);
        assert_eq!(bones.owner(), 0);
        assert_eq!(bones.active(), 0);
        assert_eq!(host.backend.lock_calls, 1);
        assert_eq!(host.backend.unlock_calls, 1);
        bones.shutdown(&mut host);
        assert_eq!(host.backend.mh_disable_calls, vec![BASE + K_EVAL_RVA]);
    }

    #[test]
    fn host_install_refuses_wrong_build_and_missing_heads() {
        let mut m = Mock::with_heads();
        m.version = K_BUILD + 1;
        let mut host = Host::new(&mut m);
        let mut bones = PlayerBones::new();
        assert!(!bones.install(&mut host));
        assert!(host.backend.mh_create_calls.is_empty());

        let mut m = Mock::with_heads();
        let at = BASE + K_TAG_BONE_RVA;
        m.mem.remove(&(at + 4));
        let mut host = Host::new(&mut m);
        let mut bones = PlayerBones::new();
        assert!(!bones.install(&mut host));
        assert!(host.backend.mh_create_calls.is_empty());
    }

    #[test]
    fn tick_clears_stale_or_changed_skeleton_and_keeps_live_one() {
        let mut m = fixture();
        let mut host = Host::new(&mut m);
        let mut bones = PlayerBones::new();
        assert!(bones.install(&mut host));
        let mut out = Scan::default();
        assert_eq!(bones.scan(&mut host, "ped", &mut out), 1);
        host.backend.now = 1000 + K_LEASE_MS;
        bones.tick(&mut host);
        assert_eq!(bones.skeleton(), 0);
        assert_eq!(bones.resource(), "");

        let mut m = fixture();
        let mut host = Host::new(&mut m);
        let mut bones = PlayerBones::new();
        assert!(bones.install(&mut host));
        host.backend.resolve_result = None;
        assert_eq!(bones.scan(&mut host, "ped", &mut out), 0);
        assert_eq!(bones.skeleton(), 0);
    }

    #[test]
    fn prod_write_bones_skips_channel_seven() {
        let mut buf = [0.0f32; 11];
        for (i, v) in buf.iter_mut().enumerate() {
            *v = i as f32;
        }
        let values = [
            1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 99.0, 9.0, 10.0, 11.0,
        ];
        let mut backend = ProdBackend;
        assert!(backend.write_bones(0, buf.as_mut_ptr() as u64, &values));
        assert_eq!(buf[7], 7.0);
        for (j, v) in buf.iter().enumerate() {
            if j != 7 {
                assert_eq!(*v, values[j]);
            }
        }
        assert!(!backend.write_bones(0, 0, &values));
    }

    #[test]
    fn env_bridge_reports_unsupported_without_the_game() {
        reset_for_tests();
        let mut scan = BoneScan {
            tag_count: 2,
            tags: vec![5, 6],
            ..BoneScan::default()
        };
        assert_eq!(scan_bones("res", &mut scan), 0);
        assert_eq!(scan.count, 0);
        assert_eq!(scan.tags, vec![5, 6]);
        assert!(scan.indices.is_empty());
        assert!(scan.bones.is_empty());
        let batch = BoneBatch {
            count: 0,
            rows: Vec::new(),
        };
        let mut frames = 7;
        assert!(!preview_bones("res", 1, &batch, &mut frames));
        assert_eq!(frames, 7);
        clear_bones("res");
        reset_for_tests();
    }
}
