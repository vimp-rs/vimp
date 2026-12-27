use std::cell::RefCell;
use std::rc::Rc;

use vimp_client::bodyshape::Control;
use vimp_client::outfit_metaped::GameFn;
use vimp_client::{pedbody, script_env_body};

use crate::natives::guard_call;
use crate::session::app;

const OBJECT_FROM_REF_RVA: u32 = vimp_client::pendingguard::K_OBJECT_FROM_REF_RVA;

pub trait Backend {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool;
    fn write_float(&mut self, at: u64, value: f32) -> bool;
    fn call_entity_from_id(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn call_set_float_param(&mut self, addr: u64, store: u64, id: u32, value: f32) -> bool;
    fn resolve_entity(&mut self, entity: pedbody::Entity) -> u64;
    fn log(&mut self, line: &str);
}

pub struct Host<B: Backend> {
    backend: B,
}

impl<B: Backend> Host<B> {
    pub fn new(backend: B) -> Self {
        Host { backend }
    }
}

impl<B: Backend> pedbody::Host for Host<B> {
    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn game_version(&mut self) -> u32 {
        self.backend.game_version()
    }

    fn head_matches(&mut self, base: u64, f: GameFn) -> bool {
        if base == 0 {
            return false;
        }
        let mut got = [0u8; 16];
        self.backend
            .read_bytes(base.wrapping_add(u64::from(f.rva)), &mut got)
            && got == f.head
    }

    fn head_text(&mut self, base: u64, rva: u32) -> String {
        let mut out = String::new();
        for i in 0..16u64 {
            let mut b = 0u8;
            if !self.backend.read_bytes(
                base.wrapping_add(u64::from(rva)).wrapping_add(i),
                std::slice::from_mut(&mut b),
            ) {
                out.push_str("??");
                return out;
            }
            out.push_str(&format!("{:02X} ", b));
        }
        out
    }

    fn log(&mut self, line: &str) {
        self.backend.log(line);
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        self.backend.read_bytes(addr, out)
    }

    fn write_float(&mut self, addr: u64, value: f32) -> bool {
        self.backend.write_float(addr, value)
    }

    fn call_entity_from_id(&mut self, addr: u64, id: u32) -> Option<u64> {
        self.backend.call_entity_from_id(addr, id)
    }

    fn call_set_float_param(&mut self, addr: u64, store: u64, id: u32, value: f32) -> bool {
        self.backend.call_set_float_param(addr, store, id, value)
    }

    fn resolve_entity(&mut self, a: u64, b: u64) -> u64 {
        self.backend.resolve_entity(pedbody::Entity { a, b })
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
        app().game_base.load(std::sync::atomic::Ordering::Acquire) as u64
    }

    fn game_version(&mut self) -> u32 {
        app().game_build.load(std::sync::atomic::Ordering::Acquire)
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

    fn write_float(&mut self, at: u64, value: f32) -> bool {
        if !readable(at, 4) {
            return false;
        }
        guard_call(move || unsafe {
            std::ptr::write_volatile(at as *mut f32, value);
        })
        .is_ok()
    }

    fn call_entity_from_id(&mut self, addr: u64, id: u32) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u32) -> u64 = std::mem::transmute(ptr);
            *slot = f(id);
        })
        .ok()?;
        Some(out)
    }

    fn call_set_float_param(&mut self, addr: u64, store: u64, id: u32, value: f32) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, u32, f32) = std::mem::transmute(ptr);
            f(store, id, value);
        })
        .is_ok()
    }

    fn resolve_entity(&mut self, entity: pedbody::Entity) -> u64 {
        let base = self.game_base();
        if base == 0 {
            return 0;
        }
        let ptr = base.wrapping_add(u64::from(OBJECT_FROM_REF_RVA)) as usize;
        let mut out = 0u64;
        let slot = &mut out;
        let ok = guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*const pedbody::Entity) -> u64 = std::mem::transmute(ptr);
            *slot = f(&entity);
        });
        if ok.is_ok() {
            out
        } else {
            0
        }
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

thread_local! {
    static PED_BODY: RefCell<Option<pedbody::PedBody<Host<ProdBackend>>>> = RefCell::new(None);
}

fn with_body<R>(f: impl FnOnce(&mut pedbody::PedBody<Host<ProdBackend>>) -> R) -> R {
    PED_BODY.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let host = Rc::new(RefCell::new(Host::new(ProdBackend)));
            *slot = Some(pedbody::PedBody::new(host));
        }
        f(slot.as_mut().unwrap())
    })
}

struct EnvHost;

impl script_env_body::Host for EnvHost {
    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn set_shape(
        &mut self,
        a: u64,
        b: u64,
        asked: &[Control],
        owner: &str,
        now: u64,
    ) -> Result<(), &'static str> {
        with_body(|pb| pb.peds().set_shape(a, b, asked, owner, now))
    }

    fn shape(&mut self, a: u64, b: u64, out: &mut Vec<Control>) -> bool {
        with_body(|pb| pb.peds().shape(a, b, out))
    }

    fn controls(&mut self, a: u64, b: u64, out: &mut Vec<Control>) -> Result<(), &'static str> {
        with_body(|pb| pb.peds().controls(a, b, out))
    }

    fn set_scale(
        &mut self,
        a: u64,
        b: u64,
        scale: f32,
        owner: &str,
    ) -> Result<(), &'static str> {
        with_body(|pb| pb.peds().set_scale(a, b, scale, owner))
    }

    fn reset(&mut self, a: u64, b: u64) -> Result<(), &'static str> {
        with_body(|pb| pb.peds().reset(a, b))
    }

    fn resource_stopped(&mut self, resource: &str) {
        with_body(|pb| pb.peds().resource_stopped(resource));
    }
}

pub fn set_shape(
    a: u64,
    b: u64,
    offsets: &[Control],
    resource: &str,
) -> Result<(), &'static str> {
    let mut host = EnvHost;
    script_env_body::set_body_shape(&mut host, pedbody::Entity { a, b }, offsets, resource)
}

pub fn shape(a: u64, b: u64, out: &mut Vec<Control>) -> bool {
    let mut host = EnvHost;
    script_env_body::body_shape(&mut host, pedbody::Entity { a, b }, out)
}

pub fn controls(a: u64, b: u64, out: &mut Vec<Control>) -> Result<(), &'static str> {
    let mut host = EnvHost;
    script_env_body::body_controls(&mut host, pedbody::Entity { a, b }, out)
}

pub fn set_scale(a: u64, b: u64, scale: f32, resource: &str) -> Result<(), &'static str> {
    let mut host = EnvHost;
    script_env_body::set_body_scale(&mut host, pedbody::Entity { a, b }, scale, resource)
}

pub fn reset(a: u64, b: u64) -> Result<(), &'static str> {
    let mut host = EnvHost;
    script_env_body::reset_body(&mut host, pedbody::Entity { a, b })
}

pub fn resource_stopped(resource: &str) {
    let mut host = EnvHost;
    script_env_body::body_resource_stopped(&mut host, resource);
}

pub fn step(now: u64) {
    with_body(|pb| pb.peds().step(now));
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    PED_BODY.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vimp_client::pedbody::Host as _;
    use vimp_client::pedbody::{
        Entity, K_BODY_CONTROL, K_BUILD, K_ENTITY_FROM_ID, K_NO_SLOT,
        K_SET_FLOAT_PARAM, K_TYPE1_RVA, K_TYPE2_RVA, K_TYPE3_RVA,
    };

    const BASE: u64 = 0x1000_0000;
    const PED: u64 = 0x2000_0000;
    const ID: u32 = 0x0006_0001;
    const OBJECT: u64 = 0x3000_0000;
    const PART3: u64 = 0x3100_0000;
    const INNER: u64 = 0x3200_0000;
    const PART1: u64 = 0x3300_0000;
    const CONTROLS: u64 = 0x3400_0000;
    const STORE: u64 = 0x3500_0000;
    const VALUES: u64 = 0x3600_0000;
    const LIST: u64 = 0x3700_0000;
    const C1: u32 = 0xAAAA_0001;
    const C3: u32 = 0xAAAA_0003;
    const OTHER_ID: u32 = 0xAAAA_0002;

    struct Mem {
        bytes: BTreeMap<u64, u8>,
        base: u64,
        version: u32,
        entity_calls: Vec<(u64, u32)>,
        entity_out: Option<u64>,
        set_calls: Vec<(u64, u64, u32, f32)>,
        set_ok: bool,
        resolve_calls: Vec<(u64, u64)>,
        resolved: u64,
        write_calls: Vec<(u64, f32)>,
        logs: Vec<String>,
    }

    impl Mem {
        fn new() -> Mem {
            Mem {
                bytes: BTreeMap::new(),
                base: BASE,
                version: K_BUILD,
                entity_calls: Vec::new(),
                entity_out: Some(OBJECT),
                set_calls: Vec::new(),
                set_ok: true,
                resolve_calls: Vec::new(),
                resolved: PED,
                write_calls: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn put(&mut self, at: u64, data: &[u8]) {
            for (i, b) in data.iter().enumerate() {
                self.bytes.insert(at.wrapping_add(i as u64), *b);
            }
        }

        fn put_u8(&mut self, at: u64, v: u8) {
            self.bytes.insert(at, v);
        }

        fn put_u32(&mut self, at: u64, v: u32) {
            self.put(at, &v.to_le_bytes());
        }

        fn put_u64(&mut self, at: u64, v: u64) {
            self.put(at, &v.to_le_bytes());
        }

        fn put_f32(&mut self, at: u64, v: f32) {
            self.put(at, &v.to_le_bytes());
        }

        fn put_matrix(&mut self, at: u64, less1: f32, x: f32, y: f32, z: f32) {
            let mut m = [0f32; 16];
            m[7] = less1;
            m[11] = less1;
            m[12] = x;
            m[13] = y;
            m[14] = z;
            m[15] = 1.0;
            for (i, v) in m.iter().enumerate() {
                self.put_f32(at + i as u64 * 4, *v);
            }
        }
    }

    struct MockBackend {
        mem: Rc<RefCell<Mem>>,
    }

    impl Backend for MockBackend {
        fn game_base(&mut self) -> u64 {
            self.mem.borrow().base
        }

        fn game_version(&mut self) -> u32 {
            self.mem.borrow().version
        }

        fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
            let mem = self.mem.borrow();
            for (i, b) in out.iter_mut().enumerate() {
                let Some(v) = mem.bytes.get(&at.wrapping_add(i as u64)) else {
                    return false;
                };
                *b = *v;
            }
            true
        }

        fn write_float(&mut self, at: u64, value: f32) -> bool {
            let mut mem = self.mem.borrow_mut();
            mem.write_calls.push((at, value));
            mem.put(at, &value.to_le_bytes());
            true
        }

        fn call_entity_from_id(&mut self, addr: u64, id: u32) -> Option<u64> {
            let mut mem = self.mem.borrow_mut();
            mem.entity_calls.push((addr, id));
            mem.entity_out
        }

        fn call_set_float_param(&mut self, addr: u64, store: u64, id: u32, value: f32) -> bool {
            let mut mem = self.mem.borrow_mut();
            mem.set_calls.push((addr, store, id, value));
            mem.set_ok
        }

        fn resolve_entity(&mut self, entity: Entity) -> u64 {
            let mut mem = self.mem.borrow_mut();
            mem.resolve_calls.push((entity.a, entity.b));
            mem.resolved
        }

        fn log(&mut self, line: &str) {
            self.mem.borrow_mut().logs.push(line.to_string());
        }
    }

    fn record(id: u32, ty: u32, slot: u16) -> [u8; 12] {
        let mut b = [0u8; 12];
        b[0..4].copy_from_slice(&id.to_le_bytes());
        b[4..8].copy_from_slice(&ty.to_le_bytes());
        b[10..12].copy_from_slice(&slot.to_le_bytes());
        b
    }

    fn fixture() -> Mem {
        let mut m = Mem::new();
        m.put(BASE + u64::from(K_ENTITY_FROM_ID.rva), &K_ENTITY_FROM_ID.head);
        m.put(BASE + u64::from(K_SET_FLOAT_PARAM.rva), &K_SET_FLOAT_PARAM.head);
        m.put(
            BASE + u64::from(vimp_client::pendingguard::K_OBJECT_FROM_REF_RVA),
            &vimp_client::pendingguard::K_OBJECT_FROM_REF_HEAD,
        );
        m.put_u8(BASE + u64::from(K_TYPE3_RVA), 2);
        m.put_u8(BASE + u64::from(K_TYPE1_RVA), 1);
        m.put_u8(BASE + u64::from(K_TYPE2_RVA), 3);
        m.put_u8(OBJECT + 0x24, K_NO_SLOT);
        m.put_u8(OBJECT + 0x25, 5);
        m.put_u8(OBJECT + 0x26, K_NO_SLOT);
        m.put_u8(OBJECT + 0x27, K_NO_SLOT);
        m.put_u8(OBJECT + 0x28, K_NO_SLOT);
        m.put_u8(OBJECT + 0x29, K_NO_SLOT);
        m.put_u64(OBJECT + 0xA0 + 5 * 8, PART3);
        m.put_u64(PART3 + 8, INNER);
        m.put_u8(INNER + 0x1E, K_NO_SLOT);
        m.put_u8(INNER + 0x1F, K_NO_SLOT);
        m.put_u8(INNER + 0x20, 3);
        m.put_u8(INNER + 0x21, K_NO_SLOT);
        m.put_u8(INNER + 0x22, K_NO_SLOT);
        m.put_u8(INNER + 0x23, K_NO_SLOT);
        m.put_u64(INNER + 0xA0 + 3 * 8, PART1);
        m.put_u64(PART1 + 0x18, CONTROLS);
        m.put_u8(CONTROLS + 0xC0 + 3, 1);
        m.put_u64(CONTROLS + 0x10 + 8, STORE);
        m.put_u64(STORE + 0x68, VALUES);
        m.put_u32(STORE + 0x50, 3);
        m.put_u64(STORE + 0x20, LIST);
        m.put(LIST, &record(C1, K_BODY_CONTROL, 2));
        m.put(LIST + 12, &record(OTHER_ID, 0x1234, 0));
        m.put(LIST + 24, &record(C3, K_BODY_CONTROL, 5));
        m.put_f32(VALUES + 8, 0.25);
        m.put_f32(VALUES + 20, -0.5);
        m.put_u32(PED + 0x9C, ID);
        m.put_matrix(PED + 0x40, 0.1, 10.0, 20.0, 30.0);
        m
    }

    fn open_body(mem: &Rc<RefCell<Mem>>) -> pedbody::PedBody<Host<MockBackend>> {
        let host = Host::new(MockBackend {
            mem: Rc::clone(mem),
        });
        pedbody::PedBody::new(Rc::new(RefCell::new(host)))
    }

    #[test]
    fn host_checks_heads_and_formats_head_text() {
        let mem = Rc::new(RefCell::new(fixture()));
        let mut host = Host::new(MockBackend {
            mem: Rc::clone(&mem),
        });
        assert!(!host.head_matches(0, K_ENTITY_FROM_ID));
        assert!(host.head_matches(BASE, K_ENTITY_FROM_ID));
        assert!(host.head_matches(BASE, K_SET_FLOAT_PARAM));
        assert!(host.head_matches(BASE, vimp_client::pedbody::K_OBJECT_FROM_REF));
        let expected = "48 83 EC 28 E8 17 00 00 00 48 85 C0 74 09 48 8B ";
        assert_eq!(host.head_text(BASE, K_ENTITY_FROM_ID.rva), expected);
        let at = BASE + u64::from(K_ENTITY_FROM_ID.rva) + 2;
        mem.borrow_mut().bytes.remove(&at);
        assert_eq!(host.head_text(BASE, K_ENTITY_FROM_ID.rva), "48 83 ??");
        mem.borrow_mut().bytes.remove(&(BASE + u64::from(K_ENTITY_FROM_ID.rva)));
        assert_eq!(host.head_text(BASE, K_ENTITY_FROM_ID.rva), "??");
        let mut buf = [0u8; 1];
        assert!(host.read_bytes(BASE + u64::from(K_TYPE3_RVA), &mut buf));
        assert_eq!(buf[0], 2);
        let mut buf = [0u8; 4];
        assert!(!host.read_bytes(BASE + 0x7777_7777, &mut buf));
    }

    #[test]
    fn host_forwards_engine_calls_and_writes_floats() {
        let mem = Rc::new(RefCell::new(fixture()));
        let mut host = Host::new(MockBackend {
            mem: Rc::clone(&mem),
        });
        assert_eq!(host.game_base(), BASE);
        assert_eq!(host.game_version(), K_BUILD);
        assert_eq!(
            host.call_entity_from_id(BASE + u64::from(K_ENTITY_FROM_ID.rva), ID),
            Some(OBJECT)
        );
        mem.borrow_mut().entity_out = None;
        assert_eq!(
            host.call_entity_from_id(BASE + u64::from(K_ENTITY_FROM_ID.rva), ID),
            None
        );
        assert!(host.call_set_float_param(
            BASE + u64::from(K_SET_FLOAT_PARAM.rva),
            STORE,
            C1,
            0.75
        ));
        mem.borrow_mut().set_ok = false;
        assert!(!host.call_set_float_param(
            BASE + u64::from(K_SET_FLOAT_PARAM.rva),
            STORE,
            C1,
            0.75
        ));
        assert_eq!(host.resolve_entity(11, 22), PED);
        assert!(host.write_float(VALUES + 8, 0.5));
        host.log("body shape: test");
        drop(host);
        let m = mem.borrow();
        assert_eq!(
            m.entity_calls,
            vec![
                (BASE + u64::from(K_ENTITY_FROM_ID.rva), ID),
                (BASE + u64::from(K_ENTITY_FROM_ID.rva), ID),
            ]
        );
        assert_eq!(
            m.set_calls,
            vec![
                (BASE + u64::from(K_SET_FLOAT_PARAM.rva), STORE, C1, 0.75),
                (BASE + u64::from(K_SET_FLOAT_PARAM.rva), STORE, C1, 0.75),
            ]
        );
        assert_eq!(m.resolve_calls, vec![(11, 22)]);
        assert_eq!(m.write_calls, vec![(VALUES + 8, 0.5)]);
        assert_eq!(m.logs, vec!["body shape: test"]);
        let mut raw = [0u8; 4];
        for (i, b) in raw.iter_mut().enumerate() {
            *b = *m.bytes.get(&(VALUES + 8 + i as u64)).unwrap();
        }
        assert_eq!(f32::from_le_bytes(raw), 0.5);
    }

    #[test]
    fn host_drives_pedbody_through_shape_controls_scale_and_stop() {
        let mem = Rc::new(RefCell::new(fixture()));
        let mut pb = open_body(&mem);
        let asked = [Control { id: C1, value: 0.5 }];
        assert_eq!(pb.peds().set_shape(1, 2, &asked, "res-a", 100), Ok(()));
        assert_eq!(
            mem.borrow().logs,
            vec!["body shape: on (the three functions match the dump)"]
        );
        let mut out = Vec::new();
        assert!(pb.peds().shape(1, 2, &mut out));
        assert_eq!(out, asked.to_vec());
        let mut own = Vec::new();
        assert_eq!(pb.peds().controls(1, 2, &mut own), Ok(()));
        assert_eq!(
            own,
            vec![
                Control { id: C1, value: 0.25 },
                Control { id: C3, value: -0.5 },
            ]
        );
        let want = vimp_client::bodyshape::control_for(0.25, 0.5);
        assert_eq!(
            mem.borrow().set_calls,
            vec![(BASE + u64::from(K_SET_FLOAT_PARAM.rva), STORE, C1, want)]
        );
        assert_eq!(
            pb.peds().set_scale(1, 2, 1.25, "res-b"),
            Ok(())
        );
        assert_eq!(pb.peds().count(), 1);
        let want_size = 1.15f32 - 1.0f32;
        assert_eq!(
            mem.borrow().write_calls,
            vec![
                (PED + 0x40 + 7 * 4, want_size),
                (PED + 0x40 + 11 * 4, want_size),
            ]
        );
        pb.peds().step(200);
        pb.peds().resource_stopped("other");
        assert_eq!(pb.peds().count(), 1);
        pb.peds().resource_stopped("res-a");
        assert_eq!(pb.peds().count(), 1);
        pb.peds().resource_stopped("res-b");
        assert_eq!(pb.peds().count(), 0);
    }

    #[test]
    fn serverless_provider_reports_unsupported_without_touching_the_game() {
        reset_for_tests();
        let ped = [1u64, 2u64];
        assert!(!shape(ped[0], ped[1], &mut Vec::new()));
        assert_eq!(
            set_shape(ped[0], ped[1], &[], "res"),
            Err("unsupported")
        );
        assert_eq!(
            controls(ped[0], ped[1], &mut Vec::new()),
            Err("unsupported")
        );
        assert_eq!(
            set_scale(ped[0], ped[1], 1.0, "res"),
            Err("unsupported")
        );
        assert_eq!(reset(ped[0], ped[1]), Err("unsupported"));
        resource_stopped("res");
        step(0);
        reset_for_tests();
    }
}
