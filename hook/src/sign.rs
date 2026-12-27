use std::sync::atomic::{AtomicBool, Ordering};

use vimp_client::script_env_sign::{self, Host as SignHost};
use vimp_client::signtext;
use vimp_client::vehicle_shop;

use crate::api::Entity;
use crate::natives::guard_call;
use crate::session::app;

const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_A_VEHICLE: u64 = 0xA033_13B3_3C26_950B;
const OBJECT_FROM_REF_RVA: u32 = vimp_client::pendingguard::K_OBJECT_FROM_REF_RVA;

pub trait Backend {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool;
    fn write_bytes(&mut self, at: u64, data: &[u8]) -> bool;
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn resolve_entity(&mut self, entity: Entity) -> u64;
    fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn now_ms(&mut self) -> u64;
    fn log(&mut self, line: &str);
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
}

impl<'a, B: Backend> SignHost for Host<'a, B> {
    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn game_version(&mut self) -> u32 {
        self.backend.game_version()
    }

    fn does_entity_exist(&mut self, vehicle: u64) -> bool {
        let Some((a, b)) = self.cells(vehicle) else {
            return false;
        };
        self.backend
            .call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn is_entity_a_vehicle(&mut self, vehicle: u64) -> bool {
        let Some((a, b)) = self.cells(vehicle) else {
            return false;
        };
        self.backend
            .call_native(IS_ENTITY_A_VEHICLE, &[a, b])
            .is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn head_matches(&mut self, base: u64, rva: u32) -> bool {
        let head = if rva == vehicle_shop::K_LOOK_COMP.rva {
            vehicle_shop::K_LOOK_COMP.head
        } else if rva == vehicle_shop::K_OBJECT_FROM_REF.rva {
            vehicle_shop::K_OBJECT_FROM_REF.head
        } else {
            return false;
        };
        let mut got = [0u8; 16];
        self.backend
            .read_bytes(base.wrapping_add(u64::from(rva)), &mut got)
            && got == head
    }

    fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)> {
        let (a, b) = self.cells(vehicle)?;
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

    fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64> {
        self.backend.call_look_comp(addr, id)
    }

    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
        self.backend.read_bytes(at, out)
    }

    fn write_bytes(&mut self, at: u64, data: &[u8]) -> bool {
        self.backend.write_bytes(at, data)
    }

    fn plausible_ptr(&mut self, value: u64) -> bool {
        value > 0x10000 && value < 0x7FFF_FFFF_FFFF && (value & 7) == 0
    }

    fn in_slot(&mut self, vehicle: u64) -> u32 {
        let Some((a, b)) = self.cells(vehicle) else {
            return 0;
        };
        self.backend
            .call_native(
                signtext::K_ITEM_IN_SLOT,
                &[a, b, u64::from(script_env_sign::K_SLOT)],
            )
            .map(|r| r[0] as u32)
            .unwrap_or(0)
    }

    fn fit(&mut self, vehicle: u64, item: u32) {
        if let Some((a, b)) = self.cells(vehicle) {
            let _ = self
                .backend
                .call_native(signtext::K_FIT, &[a, b, u64::from(item)]);
        }
    }

    fn take_off(&mut self, vehicle: u64, item: u32) {
        if let Some((a, b)) = self.cells(vehicle) {
            let _ = self
                .backend
                .call_native(signtext::K_TAKE_OFF, &[a, b, u64::from(item)]);
        }
    }

    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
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

    fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64> {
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

    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

pub fn vehicle_sign(vehicle: Entity, text: &str, actual: &mut String) -> bool {
    let key = crate::script_worker::key_of(vimp_client::scripts::env::Entity {
        a: vehicle.a,
        b: vehicle.b,
    });
    if key == 0 {
        return false;
    }
    let Ok(mut state) = app().signtext.lock() else {
        return false;
    };
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    script_env_sign::vehicle_sign(&mut state, &mut host, key, text, actual)
}

pub fn reset() {
    let Ok(mut state) = app().signtext.lock() else {
        return;
    };
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    let _ = script_env_sign::reset(&mut state, &mut host);
}

static LIVE: AtomicBool = AtomicBool::new(false);

pub fn on_server() {
    LIVE.store(true, Ordering::Relaxed);
}

pub fn left_server() {
    if LIVE.swap(false, Ordering::Relaxed) {
        reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vimp_client::signtext::{Short, State};

    const BASE: u64 = 0x10_0000;
    const LIST: u64 = 0x20_0000;
    const HEAP: u64 = 0x30_0000;
    const OFFSETS: u64 = 0x40_0000;
    const META: u64 = 0x50_0000;
    const COMPONENTS: u64 = 0x60_0000;
    const TRAITS: u64 = 0x70_0000;
    const COMPONENT: u64 = 0x80_0000;
    const RECORD: u64 = 0x90_0000;
    const ITEM: u64 = HEAP + 0x100;
    const STRING_AT: u64 = RECORD + 0x10;
    const HASH: u32 = 0x1122_3344;
    const OBJECT: u64 = 0x1234;
    const VEHICLE_ID: u32 = 0x4_0007;
    const VEHICLE_KEY: u64 = 1;
    const A: u64 = 0xA;
    const B: u64 = 0xB;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        entities: BTreeMap<u64, (u64, u64)>,
        calls: Vec<(u64, Vec<u64>)>,
        native: BTreeMap<u64, [u64; 4]>,
        look: Option<u64>,
        logs: Vec<String>,
        now: u64,
        version: u32,
    }

    impl Mock {
        fn new() -> Mock {
            let mut native = BTreeMap::new();
            native.insert(DOES_ENTITY_EXIST, [1, 0, 0, 0]);
            native.insert(IS_ENTITY_A_VEHICLE, [1, 0, 0, 0]);
            native.insert(signtext::K_ITEM_IN_SLOT, [0x99, 0, 0, 0]);
            let mut m = Mock {
                mem: BTreeMap::new(),
                entities: BTreeMap::new(),
                calls: Vec::new(),
                native,
                look: Some(0x10000),
                logs: Vec::new(),
                now: 500,
                version: script_env_sign::K_BUILD,
            };
            m.entities.insert(VEHICLE_KEY, (A, B));
            m.put(BASE.wrapping_add(u64::from(vehicle_shop::K_LOOK_COMP.rva)), &vehicle_shop::K_LOOK_COMP.head);
            m.put(
                BASE.wrapping_add(u64::from(vehicle_shop::K_OBJECT_FROM_REF.rva)),
                &vehicle_shop::K_OBJECT_FROM_REF.head,
            );
            let mut id = [0u8; 4];
            id.copy_from_slice(&VEHICLE_ID.to_le_bytes());
            m.put(OBJECT + 0x9C, &id);
            m.put_u64(BASE + u64::from(script_env_sign::K_ITEMS), LIST);
            m.put_u64(BASE + u64::from(script_env_sign::K_ITEM_BASE), HEAP);
            m.put_u32(LIST + 0x14, 1);
            m.put_u64(LIST + 0x18, OFFSETS);
            m.put_u32(OFFSETS, 0x100);
            m.put_u64(HEAP + 0x110, META);
            m.put_u32(META + 0x0C, script_env_sign::K_SLOT);
            m.put(ITEM + 0x19, &[1]);
            m.put_u32(ITEM + 0x20, HASH);
            m.put_u32(ITEM + 0x2C, 1);
            m.put_u64(ITEM + 0x30, COMPONENTS);
            m.put_u64(ITEM + 0x50, TRAITS);
            m.put(ITEM + 0x70, &[0, 0]);
            m.put_u32(TRAITS, script_env_sign::K_TEXT_TRAIT);
            m.put_u64(COMPONENTS, COMPONENT);
            m.put_u64(COMPONENT + 0x10, RECORD);
            m.put(STRING_AT, &Short::of(b"AB").raw);
            m
        }

        fn put(&mut self, at: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(at + i as u64, *b);
            }
        }

        fn put_u32(&mut self, at: u64, value: u32) {
            self.put(at, &value.to_le_bytes());
        }

        fn put_u64(&mut self, at: u64, value: u64) {
            self.put(at, &value.to_le_bytes());
        }

        fn string_at(&self, at: u64) -> Short {
            let mut raw = [0u8; 16];
            for i in 0..16 {
                raw[i] = self.mem.get(&(at + i as u64)).copied().unwrap_or(0);
            }
            Short { raw }
        }
    }

    impl Backend for Mock {
        fn game_base(&mut self) -> u64 {
            BASE
        }

        fn game_version(&mut self) -> u32 {
            self.version
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.entities.get(&key).copied().unwrap_or((0, 0))
        }

        fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
            for i in 0..out.len() {
                let Some(b) = self.mem.get(&(at + i as u64)) else {
                    return false;
                };
                out[i] = *b;
            }
            true
        }

        fn write_bytes(&mut self, at: u64, data: &[u8]) -> bool {
            self.put(at, data);
            true
        }

        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            self.native.get(&id).copied()
        }

        fn resolve_entity(&mut self, entity: Entity) -> u64 {
            if entity.a == A && entity.b == B {
                OBJECT
            } else {
                0
            }
        }

        fn call_look_comp(&mut self, _addr: u64, _id: u32) -> Option<u64> {
            self.look
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn head_matches_checks_the_known_heads_exactly() {
        let mut backend = Mock::new();
        let mut host = Host::new(&mut backend);
        assert!(host.head_matches(BASE, vehicle_shop::K_LOOK_COMP.rva));
        assert!(host.head_matches(BASE, vehicle_shop::K_OBJECT_FROM_REF.rva));
        assert!(!host.head_matches(BASE, 0x1234));
        let at = BASE + u64::from(vehicle_shop::K_LOOK_COMP.rva) + 15;
        let old = backend.mem[&at];
        backend.mem.insert(at, old ^ 0xFF);
        let mut host = Host::new(&mut backend);
        assert!(!host.head_matches(BASE, vehicle_shop::K_LOOK_COMP.rva));
    }

    #[test]
    fn entity_queries_and_fit_calls_use_both_entity_cells() {
        let mut backend = Mock::new();
        {
            let mut host = Host::new(&mut backend);
            assert!(host.does_entity_exist(VEHICLE_KEY));
            assert!(host.is_entity_a_vehicle(VEHICLE_KEY));
            assert!(!host.does_entity_exist(99));
            assert_eq!(host.in_slot(VEHICLE_KEY), 0x99);
            host.take_off(VEHICLE_KEY, 0x99);
            host.fit(VEHICLE_KEY, HASH);
            assert_eq!(host.in_slot(99), 0);
            assert!(host.plausible_ptr(0x10008));
            assert!(!host.plausible_ptr(0x10004));
            assert!(!host.plausible_ptr(0x8000));
        }
        assert_eq!(
            backend.calls,
            vec![
                (DOES_ENTITY_EXIST, vec![A, B]),
                (IS_ENTITY_A_VEHICLE, vec![A, B]),
                (
                    signtext::K_ITEM_IN_SLOT,
                    vec![A, B, u64::from(script_env_sign::K_SLOT)]
                ),
                (signtext::K_TAKE_OFF, vec![A, B, 0x99]),
                (signtext::K_FIT, vec![A, B, u64::from(HASH)]),
            ]
        );
    }

    #[test]
    fn vehicle_object_requires_a_vehicle_id_mask() {
        let mut backend = Mock::new();
        {
            let mut host = Host::new(&mut backend);
            assert_eq!(host.vehicle_object(VEHICLE_KEY), Some((OBJECT, VEHICLE_ID)));
            assert_eq!(host.vehicle_object(99), None);
        }
        backend.mem.remove(&(OBJECT + 0x9C));
        let mut host = Host::new(&mut backend);
        assert_eq!(host.vehicle_object(VEHICLE_KEY), None);
        backend.mem.remove(&(OBJECT + 0x9C));
        backend.put_u32(OBJECT + 0x9C, 0x20000);
        let mut host = Host::new(&mut backend);
        assert_eq!(host.vehicle_object(VEHICLE_KEY), None);
    }

    #[test]
    fn vehicle_sign_adapter_runs_the_full_runtime_path() {
        let mut backend = Mock::new();
        let mut state = State::new();
        let mut actual = String::new();
        {
            let mut host = Host::new(&mut backend);
            assert!(script_env_sign::vehicle_sign(
                &mut state,
                &mut host,
                VEHICLE_KEY,
                "ab1",
                &mut actual
            ));
        }
        assert_eq!(actual, "AB1");
        assert_eq!(backend.string_at(STRING_AT), Short::of(b"AB1"));
        assert_eq!(state.worn, vec![(VEHICLE_KEY as i32, HASH)]);
        assert_eq!(backend.logs, vec!["signs: 1 numbers in the game's list"]);
        let ids: Vec<u64> = backend.calls.iter().map(|(id, _)| *id).collect();
        assert_eq!(
            ids,
            vec![
                DOES_ENTITY_EXIST,
                IS_ENTITY_A_VEHICLE,
                signtext::K_ITEM_IN_SLOT,
                signtext::K_TAKE_OFF,
                signtext::K_FIT,
            ]
        );
        assert_eq!(
            backend.calls[3],
            (signtext::K_TAKE_OFF, vec![A, B, 0x99])
        );
        assert_eq!(
            backend.calls[4],
            (signtext::K_FIT, vec![A, B, u64::from(HASH)])
        );
        backend.native.insert(IS_ENTITY_A_VEHICLE, [0, 0, 0, 0]);
        let mut fresh = State::new();
        let mut actual = String::new();
        let mut host = Host::new(&mut backend);
        assert!(!script_env_sign::vehicle_sign(
            &mut fresh,
            &mut host,
            VEHICLE_KEY,
            "AB",
            &mut actual
        ));
    }

    #[test]
    fn reset_restores_borrowed_text_and_logs() {
        let mut backend = Mock::new();
        let mut state = State::new();
        let mut actual = String::new();
        {
            let mut host = Host::new(&mut backend);
            assert!(script_env_sign::vehicle_sign(
                &mut state,
                &mut host,
                VEHICLE_KEY,
                "AB1",
                &mut actual
            ));
            assert_eq!(script_env_sign::reset(&mut state, &mut host), 1);
        }
        assert_eq!(backend.string_at(STRING_AT), Short::of(b"AB"));
        assert!(state.worn.is_empty());
        assert_eq!(
            backend.logs.last().map(String::as_str),
            Some("signs: 1 texts put back")
        );
    }

    #[test]
    fn leaving_server_resets_borrowed_signs_once() {
        {
            let mut state = app().signtext.lock().unwrap();
            *state = State::new();
            state.items.push(vimp_client::signtext::Item {
                hash: HASH,
                own: Short::of(b"AB"),
                text: b"AB1".to_vec(),
                strings: Vec::new(),
                used: 5,
            });
            state.worn.push((1, HASH));
        }
        on_server();
        left_server();
        {
            let state = app().signtext.lock().unwrap();
            assert_eq!(state.items[0].text, b"AB");
            assert_eq!(state.items[0].used, 0);
            assert!(state.worn.is_empty());
        }
        *app().signtext.lock().unwrap() = State::new();
    }
}
