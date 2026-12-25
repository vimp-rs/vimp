use crate::bodyshape::{self, Body, Control, Engine, Peds};
use crate::outfit_metaped::GameFn;
use crate::pendingguard::{
    K_OBJECT_FROM_REF_HEAD, K_OBJECT_FROM_REF_RVA, K_OBJECT_FROM_REF_WHAT,
};
use crate::vehicle_refit::plausible_ptr;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

pub const K_BUILD: u32 = 1_794_606_036;
pub const K_TYPE3_RVA: u32 = 0x0ABC_3B18;
pub const K_TYPE1_RVA: u32 = 0x099A_9FE8;
pub const K_TYPE2_RVA: u32 = 0x0A95_DF30;
pub const K_BODY_CONTROL: u32 = 0x2DEE_FADD;
pub const K_TYPES: u32 = 22;
pub const K_NO_SLOT: u8 = 0x1E;
pub const K_MAX_LISTED: u32 = 50_000;
pub const K_LISTED_LEN: usize = 12;
pub const K_LIST_BATCH: usize = 256;
pub const K_LIST_STRIDE: u64 = 16;
pub const K_LIST_MAX: u64 = 0x7FFF_FFFF_FFFF;

pub const K_OBJECT_FROM_REF: GameFn = GameFn {
    rva: K_OBJECT_FROM_REF_RVA,
    head: K_OBJECT_FROM_REF_HEAD,
    what: K_OBJECT_FROM_REF_WHAT,
};

pub const K_ENTITY_FROM_ID: GameFn = GameFn {
    rva: 0x04D9_FA40,
    head: [
        0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x09, 0x48, 0x8B,
    ],
    what: "entity from id",
};

pub const K_SET_FLOAT_PARAM: GameFn = GameFn {
    rva: 0x04F9_5310,
    head: [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x58,
    ],
    what: "body control setter",
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Entity {
    pub a: u64,
    pub b: u64,
}

impl Entity {
    pub fn valid(&self) -> bool {
        self.a != 0 || self.b != 0
    }
}

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn head_matches(&mut self, base: u64, f: GameFn) -> bool;
    fn head_text(&mut self, base: u64, rva: u32) -> String;
    fn log(&mut self, line: &str);
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn write_float(&mut self, addr: u64, value: f32) -> bool;
    fn call_entity_from_id(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn call_set_float_param(&mut self, addr: u64, store: u64, id: u32, value: f32) -> bool;
    fn resolve_entity(&mut self, a: u64, b: u64) -> u64;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shared {
    state: i32,
    base: u64,
    leaving: bool,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            state: -1,
            base: 0,
            leaving: false,
        }
    }
}

fn rd_bytes<H: Host + ?Sized>(host: &mut H, addr: u64, out: &mut [u8]) -> bool {
    addr > 0x10000 && host.read_bytes(addr, out)
}

fn rd_u8<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u8> {
    let mut b = [0u8; 1];
    if !rd_bytes(host, addr, &mut b) {
        return None;
    }
    Some(b[0])
}

fn rd_u32<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u32> {
    let mut b = [0u8; 4];
    if !rd_bytes(host, addr, &mut b) {
        return None;
    }
    Some(u32::from_le_bytes(b))
}

fn rd_u64<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let mut b = [0u8; 8];
    if !rd_bytes(host, addr, &mut b) {
        return None;
    }
    Some(u64::from_le_bytes(b))
}

fn rd_ptr<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let v = rd_u64(host, addr)?;
    if !plausible_ptr(v) {
        return None;
    }
    Some(v)
}

fn rd_f32<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<f32> {
    let mut b = [0u8; 4];
    if !rd_bytes(host, addr, &mut b) {
        return None;
    }
    Some(f32::from_le_bytes(b))
}

fn read_matrix<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<[f32; 16]> {
    let mut raw = [0u8; 64];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    let mut m = [0f32; 16];
    for (i, chunk) in raw.chunks_exact(4).enumerate() {
        m[i] = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Some(m)
}

fn head_order() -> [GameFn; 3] {
    [K_OBJECT_FROM_REF, K_ENTITY_FROM_ID, K_SET_FLOAT_PARAM]
}

fn supported<H: Host + ?Sized>(host: &mut H, shared: &mut Shared) -> bool {
    if shared.state >= 0 {
        return shared.state == 1;
    }
    shared.state = 0;
    let base = host.game_base();
    shared.base = base;
    if base == 0 || host.game_version() != K_BUILD {
        host.log("body shape: off: only game build 1.0.2.1 is known");
        return false;
    }
    for f in head_order() {
        if !host.head_matches(base, f) {
            let text = host.head_text(base, f.rva);
            host.log(&format!(
                "body shape: off: the {} at +0x{:X} is not what the dump has ({})",
                f.what, f.rva, text
            ));
            return false;
        }
    }
    shared.state = 1;
    host.log("body shape: on (the three functions match the dump)");
    true
}

fn fault<H: Host + ?Sized>(host: &mut H, shared: &mut Shared, what: &str) {
    if shared.state == 1 {
        host.log(&format!("body shape: off: the {} failed", what));
    }
    shared.state = 0;
}

fn part_of<H: Host + ?Sized>(host: &mut H, object: u64, t: u8) -> Option<u64> {
    if u32::from(t) >= K_TYPES {
        return None;
    }
    let mut slots = [0u8; 6];
    let at = object
        .wrapping_add(0x18)
        .wrapping_add(u64::from(t) * 6);
    if !host.read_bytes(at, &mut slots) {
        return None;
    }
    for s in slots {
        if s != K_NO_SLOT {
            if s >= 0x40 {
                return None;
            }
            let ptr_at = object
                .wrapping_add(0xA0)
                .wrapping_add(u64::from(s) * 8);
            return rd_ptr(host, ptr_at);
        }
    }
    None
}

pub struct GameBody<H: Host + 'static> {
    host: Rc<RefCell<H>>,
    shared: Rc<RefCell<Shared>>,
    e: Entity,
    ped: u64,
    id: u32,
    store: u64,
    values: u64,
    list_store: u64,
    list: u64,
    listed: u32,
    index: BTreeMap<u32, u32>,
}

impl<H: Host + 'static> GameBody<H> {
    fn new(
        host: Rc<RefCell<H>>,
        shared: Rc<RefCell<Shared>>,
        e: Entity,
        ped: u64,
        id: u32,
    ) -> Self {
        GameBody {
            host,
            shared,
            e,
            ped,
            id,
            store: 0,
            values: 0,
            list_store: 0,
            list: 0,
            listed: 0,
            index: BTreeMap::new(),
        }
    }

    fn find_store(&mut self, host: &mut H, shared: &mut Shared, store: &mut u64) -> bool {
        let addr = shared.base.wrapping_add(u64::from(K_ENTITY_FROM_ID.rva));
        let Some(object) = host.call_entity_from_id(addr, self.id) else {
            fault(host, shared, "entity from id");
            return false;
        };
        if !plausible_ptr(object) {
            return false;
        }
        let Some(t3) = rd_u8(host, shared.base.wrapping_add(u64::from(K_TYPE3_RVA))) else {
            return false;
        };
        let Some(t1) = rd_u8(host, shared.base.wrapping_add(u64::from(K_TYPE1_RVA))) else {
            return false;
        };
        let Some(t2) = rd_u8(host, shared.base.wrapping_add(u64::from(K_TYPE2_RVA))) else {
            return false;
        };
        let Some(part) = part_of(host, object, t3) else {
            return false;
        };
        let Some(inner) = rd_ptr(host, part.wrapping_add(8)) else {
            return false;
        };
        let Some(part) = part_of(host, inner, t1) else {
            return false;
        };
        let Some(controls) = rd_ptr(host, part.wrapping_add(0x18)) else {
            return false;
        };
        let Some(i) = rd_u8(
            host,
            controls.wrapping_add(0xC0).wrapping_add(u64::from(t2)),
        ) else {
            return false;
        };
        if u32::from(i) >= K_TYPES {
            return false;
        }
        let Some(found) = rd_ptr(
            host,
            controls
                .wrapping_add(0x10)
                .wrapping_add(u64::from(i) * 8),
        ) else {
            return false;
        };
        *store = found;
        true
    }

    fn read_list(&mut self, host: &mut H, list: u64, n: u32) -> bool {
        self.index.clear();
        self.list_store = 0;
        let mut k = 0u32;
        while k < n {
            let take = (n - k).min(K_LIST_BATCH as u32);
            let mut raw = vec![0u8; take as usize * K_LISTED_LEN];
            let at = list
                .wrapping_add(u64::from(k) * K_LISTED_LEN as u64);
            if !host.read_bytes(at, &mut raw) {
                return false;
            }
            for j in 0..take as usize {
                let base = j * K_LISTED_LEN;
                let id = u32::from_le_bytes([
                    raw[base],
                    raw[base + 1],
                    raw[base + 2],
                    raw[base + 3],
                ]);
                let ty = u32::from_le_bytes([
                    raw[base + 4],
                    raw[base + 5],
                    raw[base + 6],
                    raw[base + 7],
                ]);
                if ty == K_BODY_CONTROL && id != 0 {
                    self.index.insert(id, k + j as u32);
                }
            }
            k += take;
        }
        !self.index.is_empty()
    }

    fn value_at(&mut self, host: &mut H, id: u32, at: &mut u64) -> bool {
        let f = if self.store != 0 {
            self.index.get(&id).copied()
        } else {
            None
        };
        let Some(pos) = f else {
            return false;
        };
        let addr = self
            .list
            .wrapping_add(u64::from(pos) * K_LISTED_LEN as u64);
        let mut raw = [0u8; K_LISTED_LEN];
        if !rd_bytes(host, addr, &mut raw) {
            self.list_store = 0;
            return false;
        }
        let rec_id = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let rec_type = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
        let slot = u16::from_le_bytes([raw[10], raw[11]]);
        if rec_id != id || rec_type != K_BODY_CONTROL {
            self.list_store = 0;
            return false;
        }
        *at = self
            .values
            .wrapping_add(u64::from(slot) * 4);
        true
    }

    fn store_impl(&mut self, host: &mut H, shared: &mut Shared) -> u64 {
        if !shared.leaving {
            self.store = 0;
            let mut found = 0u64;
            if !self.find_store(host, shared, &mut found) {
                return 0;
            }
            self.store = found;
        }
        if self.store == 0 {
            return 0;
        }
        let Some(values) = rd_ptr(host, self.store.wrapping_add(0x68)) else {
            self.store = 0;
            return 0;
        };
        let Some(n) = rd_u32(host, self.store.wrapping_add(0x50)) else {
            self.store = 0;
            return 0;
        };
        if n == 0 || n > K_MAX_LISTED {
            self.store = 0;
            return 0;
        }
        let Some(l) = rd_u64(host, self.store.wrapping_add(0x20)) else {
            self.store = 0;
            return 0;
        };
        if l < 0x10000 || l >= K_LIST_MAX || (l & 3) != 0 {
            self.store = 0;
            return 0;
        }
        let list = l;
        self.values = values;
        if self.store != self.list_store || list != self.list || n != self.listed {
            if shared.leaving || !self.read_list(host, list, n) {
                self.store = 0;
                return 0;
            }
            self.list_store = self.store;
            self.list = list;
            self.listed = n;
        }
        self.store
    }

    fn read_impl(&mut self, host: &mut H, id: u32, value: &mut f32) -> bool {
        let mut at = 0u64;
        if !self.value_at(host, id, &mut at) {
            return false;
        }
        let Some(v) = rd_f32(host, at) else {
            return false;
        };
        *value = v;
        v.is_finite()
    }

    fn write_impl(
        &mut self,
        host: &mut H,
        shared: &mut Shared,
        id: u32,
        value: f32,
    ) -> bool {
        if !value.is_finite() {
            return false;
        }
        let mut at = 0u64;
        if !self.value_at(host, id, &mut at) {
            return false;
        }
        if shared.leaving {
            return host.write_float(at, value);
        }
        if shared.state != 1 {
            return false;
        }
        let addr = shared.base.wrapping_add(u64::from(K_SET_FLOAT_PARAM.rva));
        if host.call_set_float_param(addr, self.store, id, value) {
            return true;
        }
        fault(host, shared, "body control setter");
        false
    }

    fn read_size_impl(&mut self, host: &mut H, size: &mut f32) -> bool {
        let Some(m) = read_matrix(host, self.ped.wrapping_add(0x40)) else {
            return false;
        };
        let mut less1 = 0f32;
        if !bodyshape::size_pair(&m, &mut less1) {
            return false;
        }
        *size = 1.0 + less1;
        true
    }

    fn write_size_impl(&mut self, host: &mut H, size: f32) -> bool {
        if !size.is_finite() || (size - 1.0).abs() > 0.3 {
            return false;
        }
        let Some(own) = read_matrix(host, self.ped.wrapping_add(0x40)) else {
            return false;
        };
        let mut less1 = 0f32;
        if !bodyshape::size_pair(&own, &mut less1) {
            return false;
        }
        let a = rd_ptr(host, self.ped.wrapping_add(0x28)).unwrap_or(0);
        let b = rd_ptr(host, self.ped.wrapping_add(0x38)).unwrap_or(0);
        let at = [
            self.ped.wrapping_add(0x40),
            if a != 0 { a.wrapping_add(0x160) } else { 0 },
            if a != 0 { a.wrapping_add(0x1E0) } else { 0 },
            if b != 0 { b.wrapping_add(0x50) } else { 0 },
        ];
        let want = size - 1.0;
        let mut ok = true;
        for (i, &addr) in at.iter().enumerate() {
            if addr == 0 {
                continue;
            }
            let Some(m) = read_matrix(host, addr) else {
                continue;
            };
            let mut here = 0f32;
            if !bodyshape::size_pair(&m, &mut here) {
                continue;
            }
            if !bodyshape::same_place(&m, &own) {
                continue;
            }
            if (here - want).abs() < 1e-5 {
                continue;
            }
            let wrote = host.write_float(addr.wrapping_add(7 * 4), want)
                && host.write_float(addr.wrapping_add(11 * 4), want);
            if i == 0 {
                ok = wrote;
            }
        }
        ok
    }
}

impl<H: Host + 'static> Body for GameBody<H> {
    fn ped(&self) -> u64 {
        self.ped
    }

    fn alive(&mut self) -> bool {
        let host_rc = Rc::clone(&self.host);
        let shared_rc = Rc::clone(&self.shared);
        let mut host = host_rc.borrow_mut();
        let shared = shared_rc.borrow();
        let same = if shared.leaving {
            true
        } else {
            host.resolve_entity(self.e.a, self.e.b) == self.ped
        };
        if !same {
            return false;
        }
        let Some(id) = rd_u32(&mut *host, self.ped.wrapping_add(0x9C)) else {
            return false;
        };
        id == self.id
    }

    fn store(&mut self) -> u64 {
        let host_rc = Rc::clone(&self.host);
        let shared_rc = Rc::clone(&self.shared);
        let mut host = host_rc.borrow_mut();
        let mut shared = shared_rc.borrow_mut();
        self.store_impl(&mut *host, &mut shared)
    }

    fn read(&mut self, id: u32, value: &mut f32) -> bool {
        let host_rc = Rc::clone(&self.host);
        let mut host = host_rc.borrow_mut();
        self.read_impl(&mut *host, id, value)
    }

    fn write(&mut self, id: u32, value: f32) -> bool {
        let host_rc = Rc::clone(&self.host);
        let shared_rc = Rc::clone(&self.shared);
        let mut host = host_rc.borrow_mut();
        let mut shared = shared_rc.borrow_mut();
        self.write_impl(&mut *host, &mut shared, id, value)
    }

    fn list(&mut self, out: &mut Vec<Control>) {
        let ids: Vec<u32> = self.index.keys().copied().collect();
        for id in ids {
            let mut value = 0f32;
            if self.read(id, &mut value) {
                out.push(Control { id, value });
            }
        }
    }

    fn read_size(&mut self, size: &mut f32) -> bool {
        let host_rc = Rc::clone(&self.host);
        let mut host = host_rc.borrow_mut();
        self.read_size_impl(&mut *host, size)
    }

    fn write_size(&mut self, size: f32) -> bool {
        let host_rc = Rc::clone(&self.host);
        let mut host = host_rc.borrow_mut();
        self.write_size_impl(&mut *host, size)
    }
}

pub struct GameEngine<H: Host + 'static> {
    host: Rc<RefCell<H>>,
    shared: Rc<RefCell<Shared>>,
}

impl<H: Host + 'static> GameEngine<H> {
    pub fn new(host: Rc<RefCell<H>>) -> Self {
        GameEngine {
            host,
            shared: Rc::new(RefCell::new(Shared::default())),
        }
    }

    fn from_parts(host: Rc<RefCell<H>>, shared: Rc<RefCell<Shared>>) -> Self {
        GameEngine { host, shared }
    }
}

impl<H: Host + 'static> Engine for GameEngine<H> {
    fn supported(&mut self) -> bool {
        let host_rc = Rc::clone(&self.host);
        let shared_rc = Rc::clone(&self.shared);
        let mut host = host_rc.borrow_mut();
        let mut shared = shared_rc.borrow_mut();
        if shared.leaving {
            return shared.state == 1;
        }
        supported(&mut *host, &mut shared)
    }

    fn open(&mut self, a: u64, b: u64) -> Option<Box<dyn Body>> {
        let host_rc = Rc::clone(&self.host);
        let mut host = host_rc.borrow_mut();
        let e = Entity { a, b };
        let p = if e.valid() {
            host.resolve_entity(a, b)
        } else {
            0
        };
        if !plausible_ptr(p) {
            return None;
        }
        let id = rd_u32(&mut *host, p.wrapping_add(0x9C))?;
        if (id & 0x003E_0000) != 0x0006_0000 {
            return None;
        }
        Some(Box::new(GameBody::new(
            Rc::clone(&self.host),
            Rc::clone(&self.shared),
            e,
            p,
            id,
        )))
    }
}

pub struct PedBody<H: Host + 'static> {
    shared: Rc<RefCell<Shared>>,
    peds: Peds<GameEngine<H>>,
}

impl<H: Host + 'static> PedBody<H> {
    pub fn new(host: Rc<RefCell<H>>) -> Self {
        let shared = Rc::new(RefCell::new(Shared::default()));
        let engine = GameEngine::from_parts(Rc::clone(&host), Rc::clone(&shared));
        PedBody {
            shared,
            peds: Peds::new(engine),
        }
    }

    pub fn peds(&mut self) -> &mut Peds<GameEngine<H>> {
        &mut self.peds
    }

    pub fn state(&self) -> i32 {
        self.shared.borrow().state
    }

    pub fn base(&self) -> u64 {
        self.shared.borrow().base
    }

    pub fn leaving(&self) -> bool {
        self.shared.borrow().leaving
    }

    pub fn leave(&mut self) {
        self.shared.borrow_mut().leaving = true;
        self.peds.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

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

    struct Mock {
        mem: BTreeMap<u64, u8>,
        bad_reads: Vec<(u64, u64)>,
        bad_writes: Vec<(u64, u64)>,
        base: u64,
        version: u32,
        base_calls: usize,
        version_calls: usize,
        bad_heads: BTreeSet<u32>,
        head_calls: Vec<(u64, GameFn)>,
        head_text_calls: Vec<(u64, u32)>,
        head_text_value: String,
        logs: Vec<String>,
        read_calls: Vec<(u64, usize)>,
        write_calls: Vec<(u64, f32)>,
        entity_fault: bool,
        entity_out: u64,
        entity_from_id_calls: Vec<(u64, u32)>,
        set_float_calls: Vec<(u64, u64, u32, f32)>,
        set_float_ok: bool,
        resolve_calls: Vec<(u64, u64)>,
        resolved: u64,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                bad_reads: Vec::new(),
                bad_writes: Vec::new(),
                base: BASE,
                version: K_BUILD,
                base_calls: 0,
                version_calls: 0,
                bad_heads: BTreeSet::new(),
                head_calls: Vec::new(),
                head_text_calls: Vec::new(),
                head_text_value: "00 11 22".to_string(),
                logs: Vec::new(),
                read_calls: Vec::new(),
                write_calls: Vec::new(),
                entity_fault: false,
                entity_out: OBJECT,
                entity_from_id_calls: Vec::new(),
                set_float_calls: Vec::new(),
                set_float_ok: true,
                resolve_calls: Vec::new(),
                resolved: PED,
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u8(&mut self, addr: u64, v: u8) {
            self.mem.insert(addr, v);
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_f32(&mut self, addr: u64, v: f32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_f32s(&mut self, addr: u64, values: &[f32]) {
            for (i, v) in values.iter().enumerate() {
                self.put_f32(addr + i as u64 * 4, *v);
            }
        }

        fn put_matrix(&mut self, addr: u64, less1: f32, x: f32, y: f32, z: f32) {
            let mut m = [0f32; 16];
            m[7] = less1;
            m[11] = less1;
            m[12] = x;
            m[13] = y;
            m[14] = z;
            m[15] = 1.0;
            self.put_f32s(addr, &m);
        }

        fn f32_at(&self, addr: u64) -> f32 {
            let mut b = [0u8; 4];
            for i in 0..4 {
                b[i] = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            f32::from_le_bytes(b)
        }

        fn blocked_read(&self, addr: u64, len: usize) -> bool {
            let end = addr.saturating_add(len as u64);
            self.bad_reads
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }

        fn blocked_write(&self, addr: u64, len: usize) -> bool {
            let end = addr.saturating_add(len as u64);
            self.bad_writes
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }

        fn block_read(&mut self, addr: u64, len: usize) {
            self.bad_reads.push((addr, addr.saturating_add(len as u64)));
        }

        fn block_write(&mut self, addr: u64, len: usize) {
            self.bad_writes
                .push((addr, addr.saturating_add(len as u64)));
        }
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            self.base_calls += 1;
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.version_calls += 1;
            self.version
        }

        fn head_matches(&mut self, base: u64, f: GameFn) -> bool {
            self.head_calls.push((base, f));
            !self.bad_heads.contains(&f.rva)
        }

        fn head_text(&mut self, base: u64, rva: u32) -> String {
            self.head_text_calls.push((base, rva));
            self.head_text_value.clone()
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.read_calls.push((addr, out.len()));
            if self.blocked_read(addr, out.len()) {
                return false;
            }
            for (i, b) in out.iter_mut().enumerate() {
                *b = self
                    .mem
                    .get(&addr.wrapping_add(i as u64))
                    .copied()
                    .unwrap_or(0);
            }
            true
        }

        fn write_float(&mut self, addr: u64, value: f32) -> bool {
            self.write_calls.push((addr, value));
            if self.blocked_write(addr, 4) {
                return false;
            }
            self.put(addr, &value.to_le_bytes());
            true
        }

        fn call_entity_from_id(&mut self, addr: u64, id: u32) -> Option<u64> {
            self.entity_from_id_calls.push((addr, id));
            if self.entity_fault {
                None
            } else {
                Some(self.entity_out)
            }
        }

        fn call_set_float_param(&mut self, addr: u64, store: u64, id: u32, value: f32) -> bool {
            self.set_float_calls.push((addr, store, id, value));
            self.set_float_ok
        }

        fn resolve_entity(&mut self, a: u64, b: u64) -> u64 {
            self.resolve_calls.push((a, b));
            self.resolved
        }
    }

    fn record(id: u32, ty: u32, slot: u16) -> [u8; 12] {
        let mut b = [0u8; 12];
        b[0..4].copy_from_slice(&id.to_le_bytes());
        b[4..8].copy_from_slice(&ty.to_le_bytes());
        b[10..12].copy_from_slice(&slot.to_le_bytes());
        b
    }

    fn fixture() -> Mock {
        let mut h = Mock::new();
        h.put_u8(BASE + u64::from(K_TYPE3_RVA), 2);
        h.put_u8(BASE + u64::from(K_TYPE1_RVA), 1);
        h.put_u8(BASE + u64::from(K_TYPE2_RVA), 3);
        h.put_u8(OBJECT + 0x24, K_NO_SLOT);
        h.put_u8(OBJECT + 0x25, 5);
        h.put_u8(OBJECT + 0x26, K_NO_SLOT);
        h.put_u8(OBJECT + 0x27, K_NO_SLOT);
        h.put_u8(OBJECT + 0x28, K_NO_SLOT);
        h.put_u8(OBJECT + 0x29, K_NO_SLOT);
        h.put_u64(OBJECT + 0xA0 + 5 * 8, PART3);
        h.put_u64(PART3 + 8, INNER);
        h.put_u8(INNER + 0x1E, K_NO_SLOT);
        h.put_u8(INNER + 0x1F, K_NO_SLOT);
        h.put_u8(INNER + 0x20, 3);
        h.put_u8(INNER + 0x21, K_NO_SLOT);
        h.put_u8(INNER + 0x22, K_NO_SLOT);
        h.put_u8(INNER + 0x23, K_NO_SLOT);
        h.put_u64(INNER + 0xA0 + 3 * 8, PART1);
        h.put_u64(PART1 + 0x18, CONTROLS);
        h.put_u8(CONTROLS + 0xC0 + 3, 1);
        h.put_u64(CONTROLS + 0x10 + 8, STORE);
        h.put_u64(STORE + 0x68, VALUES);
        h.put_u32(STORE + 0x50, 3);
        h.put_u64(STORE + 0x20, LIST);
        h.put(LIST, &record(C1, K_BODY_CONTROL, 2));
        h.put(LIST + 12, &record(OTHER_ID, 0x1234, 0));
        h.put(LIST + 24, &record(C3, K_BODY_CONTROL, 5));
        h.put_f32(VALUES + 8, 0.25);
        h.put_f32(VALUES + 20, -0.5);
        h.put_u32(PED + 0x9C, ID);
        h.put_matrix(PED + 0x40, 0.1, 10.0, 20.0, 30.0);
        h
    }

    fn open_engine(host: &Rc<RefCell<Mock>>) -> (GameEngine<Mock>, Box<dyn Body>) {
        let mut engine = GameEngine::new(Rc::clone(host));
        let body = engine.open(1, 2).expect("open");
        (engine, body)
    }

    fn reads_at(host: &Rc<RefCell<Mock>>, addr: u64, len: usize) -> usize {
        host.borrow()
            .read_calls
            .iter()
            .filter(|&&(a, l)| a == addr && l == len)
            .count()
    }

    #[test]
    fn constants_match_client_tables() {
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_OBJECT_FROM_REF.rva, 0xC5_1680);
        assert_eq!(K_OBJECT_FROM_REF.what, "object lookup");
        assert_eq!(
            K_OBJECT_FROM_REF.head,
            [
                0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74,
                0x1E, 0x48
            ]
        );
        assert_eq!(K_ENTITY_FROM_ID.rva, 0x04D9_FA40);
        assert_eq!(K_ENTITY_FROM_ID.what, "entity from id");
        assert_eq!(
            K_ENTITY_FROM_ID.head,
            [
                0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x09,
                0x48, 0x8B
            ]
        );
        assert_eq!(K_SET_FLOAT_PARAM.rva, 0x04F9_5310);
        assert_eq!(K_SET_FLOAT_PARAM.what, "body control setter");
        assert_eq!(
            K_SET_FLOAT_PARAM.head,
            [
                0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83,
                0xEC, 0x58
            ]
        );
        assert_eq!(K_TYPE3_RVA, 0x0ABC_3B18);
        assert_eq!(K_TYPE1_RVA, 0x099A_9FE8);
        assert_eq!(K_TYPE2_RVA, 0x0A95_DF30);
        assert_eq!(K_BODY_CONTROL, 0x2DEE_FADD);
        assert_eq!(K_TYPES, 22);
        assert_eq!(K_NO_SLOT, 0x1E);
        assert_eq!(K_MAX_LISTED, 50_000);
        assert_eq!(K_LISTED_LEN, 12);
        assert_eq!(K_LIST_MAX, 0x7FFF_FFFF_FFFF);
        assert_eq!(Entity::default().valid(), false);
        assert_eq!(Entity { a: 1, b: 0 }.valid(), true);
        assert_eq!(Entity { a: 0, b: 1 }.valid(), true);
    }

    #[test]
    fn supported_checks_build_heads_and_caches() {
        let host = Rc::new(RefCell::new(Mock::new()));
        host.borrow_mut().base = 0;
        let mut engine = GameEngine::new(Rc::clone(&host));
        assert!(!engine.supported());
        assert_eq!(engine.shared.borrow().state, 0);
        assert_eq!(engine.shared.borrow().base, 0);
        assert_eq!(host.borrow().base_calls, 1);
        assert_eq!(host.borrow().version_calls, 0);
        assert_eq!(
            host.borrow().logs,
            vec!["body shape: off: only game build 1.0.2.1 is known"]
        );
        assert!(!engine.supported());
        assert_eq!(host.borrow().base_calls, 1);
        assert_eq!(host.borrow().logs.len(), 1);

        let host = Rc::new(RefCell::new(fixture()));
        host.borrow_mut().version = K_BUILD + 1;
        let mut engine = GameEngine::new(Rc::clone(&host));
        assert!(!engine.supported());
        assert_eq!(engine.shared.borrow().state, 0);
        assert_eq!(engine.shared.borrow().base, BASE);
        assert_eq!(host.borrow().version_calls, 1);
        assert!(host.borrow().head_calls.is_empty());
        assert_eq!(
            host.borrow().logs,
            vec!["body shape: off: only game build 1.0.2.1 is known"]
        );

        for (i, f) in head_order().iter().enumerate() {
            let host = Rc::new(RefCell::new(fixture()));
            host.borrow_mut().bad_heads.insert(f.rva);
            let mut engine = GameEngine::new(Rc::clone(&host));
            assert!(!engine.supported());
            assert_eq!(engine.shared.borrow().state, 0);
            assert_eq!(engine.shared.borrow().base, BASE);
            assert_eq!(host.borrow().head_calls.len(), i + 1);
            assert_eq!(host.borrow().head_calls.last(), Some(&(BASE, *f)));
            assert_eq!(host.borrow().head_text_calls, vec![(BASE, f.rva)]);
            assert_eq!(
                host.borrow().logs,
                vec![format!(
                    "body shape: off: the {} at +0x{:X} is not what the dump has (00 11 22)",
                    f.what, f.rva
                )]
            );
            assert!(!engine.supported());
            assert_eq!(host.borrow().head_calls.len(), i + 1);
            assert_eq!(host.borrow().logs.len(), 1);
        }

        let host = Rc::new(RefCell::new(fixture()));
        let mut engine = GameEngine::new(Rc::clone(&host));
        assert!(engine.supported());
        assert_eq!(engine.shared.borrow().state, 1);
        assert_eq!(engine.shared.borrow().base, BASE);
        assert_eq!(
            host.borrow().logs,
            vec!["body shape: on (the three functions match the dump)"]
        );
        assert_eq!(
            host.borrow().head_calls,
            head_order()
                .iter()
                .map(|&f| (BASE, f))
                .collect::<Vec<_>>()
        );
        assert_eq!(host.borrow().base_calls, 1);
        assert_eq!(host.borrow().version_calls, 1);
        assert!(engine.supported());
        assert_eq!(host.borrow().head_calls.len(), 3);
        assert_eq!(host.borrow().logs.len(), 1);

        engine.shared.borrow_mut().leaving = true;
        assert!(engine.supported());
        engine.shared.borrow_mut().state = 0;
        assert!(!engine.supported());
        assert_eq!(host.borrow().logs.len(), 1);
    }

    #[test]
    fn engine_open_validates_entity_and_id() {
        let host = Rc::new(RefCell::new(fixture()));
        let mut engine = GameEngine::new(Rc::clone(&host));
        assert!(engine.open(0, 0).is_none());
        assert!(host.borrow().resolve_calls.is_empty());

        for (a, b) in [(7u64, 0u64), (0, 9), (11, 13)] {
            let body = engine.open(a, b).expect("open");
            assert_eq!(body.ped(), PED);
            assert_eq!(host.borrow().resolve_calls.last(), Some(&(a, b)));
        }

        for resolved in [0u64, 0x1234, PED + 1, 0x7FFF_FFFF_FFFF, u64::MAX] {
            let host = Rc::new(RefCell::new(fixture()));
            host.borrow_mut().resolved = resolved;
            let mut engine = GameEngine::new(Rc::clone(&host));
            assert!(engine.open(1, 2).is_none());
        }

        let host = Rc::new(RefCell::new(fixture()));
        host.borrow_mut().block_read(PED + 0x9C, 4);
        let mut engine = GameEngine::new(Rc::clone(&host));
        assert!(engine.open(1, 2).is_none());

        for bad_id in [0x0002_0001u32, 0u32, 0x003E_0000, 0x003F_0000] {
            let host = Rc::new(RefCell::new(fixture()));
            host.borrow_mut().put_u32(PED + 0x9C, bad_id);
            let mut engine = GameEngine::new(Rc::clone(&host));
            assert!(engine.open(1, 2).is_none());
        }
        for good_id in [0x0006_0000u32, 0x0007_FFFF, 0x0006_1234] {
            let host = Rc::new(RefCell::new(fixture()));
            host.borrow_mut().put_u32(PED + 0x9C, good_id);
            let mut engine = GameEngine::new(Rc::clone(&host));
            assert!(engine.open(1, 2).is_some());
        }
    }

    #[test]
    fn body_alive_resolves_entity_and_checks_id() {
        let host = Rc::new(RefCell::new(fixture()));
        let (_engine, mut body) = open_engine(&host);
        assert!(body.alive());
        assert_eq!(host.borrow().resolve_calls, vec![(1, 2), (1, 2)]);

        host.borrow_mut().resolved = 0;
        host.borrow_mut().read_calls.clear();
        assert!(!body.alive());
        assert!(host.borrow().read_calls.is_empty());

        host.borrow_mut().resolved = PED;
        host.borrow_mut().put_u32(PED + 0x9C, ID + 1);
        assert!(!body.alive());

        host.borrow_mut().put_u32(PED + 0x9C, ID);
        host.borrow_mut().block_read(PED + 0x9C, 4);
        assert!(!body.alive());

        let host = Rc::new(RefCell::new(fixture()));
        let (engine, mut body) = open_engine(&host);
        engine.shared.borrow_mut().leaving = true;
        host.borrow_mut().resolved = 0;
        host.borrow_mut().resolve_calls.clear();
        assert!(body.alive());
        assert!(host.borrow().resolve_calls.is_empty());
        host.borrow_mut().put_u32(PED + 0x9C, 0);
        assert!(!body.alive());
    }

    #[test]
    fn body_store_walks_chain_reads_list_and_reloads() {
        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        assert_eq!(body.store(), STORE);
        assert_eq!(
            host.borrow().entity_from_id_calls,
            vec![(BASE + u64::from(K_ENTITY_FROM_ID.rva), ID)]
        );
        let mut v = 0.0f32;
        assert!(body.read(C1, &mut v));
        assert_eq!(v, 0.25);
        assert!(body.read(C3, &mut v));
        assert_eq!(v, -0.5);
        assert!(!body.read(OTHER_ID, &mut v));
        assert!(!body.read(0xDEAD, &mut v));
        let mut listed = vec![Control { id: 1, value: 1.5 }];
        body.list(&mut listed);
        assert_eq!(
            listed,
            vec![
                Control { id: 1, value: 1.5 },
                Control { id: C1, value: 0.25 },
                Control { id: C3, value: -0.5 },
            ]
        );
        assert_eq!(reads_at(&host, LIST, 36), 1);
        assert_eq!(body.store(), STORE);
        assert_eq!(host.borrow().entity_from_id_calls.len(), 2);
        assert_eq!(reads_at(&host, LIST, 36), 1);

        host.borrow_mut().put_u32(STORE + 0x50, 2);
        assert_eq!(body.store(), STORE);
        assert_eq!(reads_at(&host, LIST, 24), 1);
        assert!(body.read(C1, &mut v));
        assert!(!body.read(C3, &mut v));
        host.borrow_mut().put_u32(STORE + 0x50, 3);
        assert_eq!(body.store(), STORE);
        assert_eq!(reads_at(&host, LIST, 36), 2);
        assert!(body.read(C3, &mut v));
        assert_eq!(v, -0.5);

        const LIST2: u64 = 0x3800_0000;
        {
            let mut h = host.borrow_mut();
            h.put(LIST2, &record(C1, K_BODY_CONTROL, 0));
            h.put(LIST2 + 12, &record(0, K_BODY_CONTROL, 0));
            h.put(LIST2 + 24, &record(C3, 0x1111, 0));
            h.put_f32(VALUES, 0.75);
            h.put_u64(STORE + 0x20, LIST2);
        }
        assert_eq!(body.store(), STORE);
        assert_eq!(reads_at(&host, LIST2, 36), 1);
        assert!(body.read(C1, &mut v));
        assert_eq!(v, 0.75);
        assert!(!body.read(C3, &mut v));

        const STORE2: u64 = 0x3900_0000;
        {
            let mut h = host.borrow_mut();
            h.put_u64(STORE2 + 0x68, VALUES);
            h.put_u32(STORE2 + 0x50, 3);
            h.put_u64(STORE2 + 0x20, LIST);
            h.put_u64(CONTROLS + 0x18, STORE2);
        }
        assert_eq!(body.store(), STORE2);
        assert_eq!(reads_at(&host, LIST, 36), 3);
        assert!(body.read(C3, &mut v));
        assert_eq!(v, -0.5);
    }

    #[test]
    fn body_store_rejects_bad_fields_and_recovers() {
        let cases: Vec<(&str, Box<dyn Fn(&mut Mock)>)> = vec![
            (
                "values implausible",
                Box::new(|h| h.put_u64(STORE + 0x68, 0x1234)),
            ),
            (
                "values unreadable",
                Box::new(|h| h.block_read(STORE + 0x68, 8)),
            ),
            (
                "count unreadable",
                Box::new(|h| h.block_read(STORE + 0x50, 4)),
            ),
            ("count zero", Box::new(|h| h.put_u32(STORE + 0x50, 0))),
            (
                "count too large",
                Box::new(|h| h.put_u32(STORE + 0x50, K_MAX_LISTED + 1)),
            ),
            (
                "list pointer unreadable",
                Box::new(|h| h.block_read(STORE + 0x20, 8)),
            ),
            (
                "list pointer low",
                Box::new(|h| h.put_u64(STORE + 0x20, 0xFFFF)),
            ),
            (
                "list pointer high",
                Box::new(|h| h.put_u64(STORE + 0x20, K_LIST_MAX)),
            ),
            (
                "list pointer unaligned",
                Box::new(|h| h.put_u64(STORE + 0x20, LIST + 1)),
            ),
        ];
        for (name, mutate) in cases {
            let host = Rc::new(RefCell::new(fixture()));
            mutate(&mut host.borrow_mut());
            let (mut engine, mut body) = open_engine(&host);
            assert!(engine.supported(), "{name}");
            assert_eq!(body.store(), 0, "{name}");
            let mut v = 99.0f32;
            assert!(!body.read(C1, &mut v), "{name}");
            assert_eq!(v, 99.0, "{name}");
        }

        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        assert_eq!(body.store(), STORE);
        host.borrow_mut().put_u64(STORE + 0x20, K_LIST_MAX);
        assert_eq!(body.store(), 0);
        let mut v = 0.0f32;
        assert!(!body.read(C1, &mut v));
        assert_eq!(host.borrow().entity_from_id_calls.len(), 2);
        host.borrow_mut().put_u64(STORE + 0x20, LIST);
        assert_eq!(body.store(), STORE);
        assert!(body.read(C1, &mut v));
        assert_eq!(v, 0.25);
    }

    #[test]
    fn body_store_rejects_bad_chain_links() {
        let cases: Vec<(&str, Box<dyn Fn(&mut Mock)>)> = vec![
            ("object implausible", Box::new(|h| h.entity_out = 0x1234)),
            (
                "type3 unreadable",
                Box::new(|h| h.block_read(BASE + u64::from(K_TYPE3_RVA), 1)),
            ),
            (
                "type1 unreadable",
                Box::new(|h| h.block_read(BASE + u64::from(K_TYPE1_RVA), 1)),
            ),
            (
                "type2 unreadable",
                Box::new(|h| h.block_read(BASE + u64::from(K_TYPE2_RVA), 1)),
            ),
            (
                "type3 out of range",
                Box::new(|h| h.put_u8(BASE + u64::from(K_TYPE3_RVA), K_TYPES as u8)),
            ),
            (
                "object slots unreadable",
                Box::new(|h| h.block_read(OBJECT + 0x24, 6)),
            ),
            (
                "object slots empty",
                Box::new(|h| {
                    for i in 0..6 {
                        h.put_u8(OBJECT + 0x24 + i, K_NO_SLOT);
                    }
                }),
            ),
            (
                "object slot high",
                Box::new(|h| h.put_u8(OBJECT + 0x24, 0x40)),
            ),
            (
                "object part bad",
                Box::new(|h| h.put_u64(OBJECT + 0xA0 + 5 * 8, 0x1234)),
            ),
            (
                "inner pointer bad",
                Box::new(|h| h.put_u64(PART3 + 8, 0x1234)),
            ),
            (
                "inner slots unreadable",
                Box::new(|h| h.block_read(INNER + 0x1E, 6)),
            ),
            (
                "inner slots empty",
                Box::new(|h| {
                    for i in 0..6 {
                        h.put_u8(INNER + 0x1E + i, K_NO_SLOT);
                    }
                }),
            ),
            (
                "controls pointer bad",
                Box::new(|h| h.put_u64(PART1 + 0x18, 0x1234)),
            ),
            (
                "controls index unreadable",
                Box::new(|h| h.block_read(CONTROLS + 0xC0 + 3, 1)),
            ),
            (
                "controls index high",
                Box::new(|h| h.put_u8(CONTROLS + 0xC0 + 3, K_TYPES as u8)),
            ),
            (
                "store pointer bad",
                Box::new(|h| h.put_u64(CONTROLS + 0x18, 0x1234)),
            ),
        ];
        for (name, mutate) in cases {
            let host = Rc::new(RefCell::new(fixture()));
            mutate(&mut host.borrow_mut());
            let (_engine, mut body) = open_engine(&host);
            assert_eq!(body.store(), 0, "{name}");
            assert_eq!(host.borrow().logs.len(), 0, "{name}");
        }
    }

    #[test]
    fn store_entity_fault_logs_and_leaving_rules() {
        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        host.borrow_mut().entity_fault = true;
        assert_eq!(body.store(), 0);
        assert_eq!(engine.shared.borrow().state, 0);
        assert_eq!(
            host.borrow().logs,
            vec![
                "body shape: on (the three functions match the dump)".to_string(),
                "body shape: off: the entity from id failed".to_string(),
            ]
        );
        assert_eq!(
            host.borrow().entity_from_id_calls,
            vec![(BASE + u64::from(K_ENTITY_FROM_ID.rva), ID)]
        );
        assert_eq!(body.store(), 0);
        assert_eq!(host.borrow().logs.len(), 2);
        assert_eq!(host.borrow().entity_from_id_calls.len(), 2);
        host.borrow_mut().entity_fault = false;
        assert_eq!(body.store(), STORE);
        let mut v = 0.0f32;
        assert!(body.read(C1, &mut v));
        assert_eq!(engine.shared.borrow().state, 0);

        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        assert_eq!(body.store(), STORE);
        assert_eq!(host.borrow().entity_from_id_calls.len(), 1);
        assert_eq!(reads_at(&host, LIST, 36), 1);
        engine.shared.borrow_mut().leaving = true;
        assert_eq!(body.store(), STORE);
        assert_eq!(host.borrow().entity_from_id_calls.len(), 1);
        assert_eq!(reads_at(&host, LIST, 36), 1);
        host.borrow_mut().put_u32(STORE + 0x50, 2);
        assert_eq!(body.store(), 0);
        assert_eq!(reads_at(&host, LIST, 24), 0);
        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        engine.shared.borrow_mut().leaving = true;
        assert_eq!(body.store(), 0);
        assert!(host.borrow().entity_from_id_calls.is_empty());
    }

    #[test]
    fn body_read_checks_records_values_and_reloads() {
        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        assert_eq!(body.store(), STORE);
        let mut v = 0.0f32;
        assert!(body.read(C1, &mut v));
        assert_eq!(v, 0.25);
        assert!(body.read(C3, &mut v));
        assert_eq!(v, -0.5);

        host.borrow_mut().put_f32(VALUES + 8, f32::NAN);
        v = 99.0;
        assert!(!body.read(C1, &mut v));
        assert!(v.is_nan());
        host.borrow_mut().put_f32(VALUES + 8, f32::INFINITY);
        v = 99.0;
        assert!(!body.read(C1, &mut v));
        assert!(v.is_infinite());
        host.borrow_mut().put_f32(VALUES + 8, 0.25);
        host.borrow_mut().block_read(VALUES + 8, 4);
        v = 7.0;
        assert!(!body.read(C1, &mut v));
        assert_eq!(v, 7.0);
        host.borrow_mut().bad_reads.clear();
        assert!(body.read(C1, &mut v));
        assert_eq!(v, 0.25);

        assert_eq!(reads_at(&host, LIST, 36), 1);
        host.borrow_mut().put_u32(LIST, 0x9999);
        assert!(!body.read(C1, &mut v));
        host.borrow_mut().put(LIST, &record(C1, K_BODY_CONTROL, 2));
        assert_eq!(body.store(), STORE);
        assert_eq!(reads_at(&host, LIST, 36), 2);
        assert!(body.read(C1, &mut v));
        assert_eq!(v, 0.25);

        host.borrow_mut().put_u32(LIST + 4, 0x1234);
        assert!(!body.read(C1, &mut v));
        host.borrow_mut().put_u32(LIST + 4, K_BODY_CONTROL);
        assert_eq!(body.store(), STORE);
        assert_eq!(reads_at(&host, LIST, 36), 3);
        assert!(body.read(C1, &mut v));

        host.borrow_mut().block_read(LIST, 12);
        assert!(!body.read(C1, &mut v));
        host.borrow_mut().bad_reads.clear();
        assert_eq!(body.store(), STORE);
        assert_eq!(reads_at(&host, LIST, 36), 4);
        assert!(body.read(C1, &mut v));

        host.borrow_mut().put_f32(VALUES + 20, f32::NAN);
        let mut out = Vec::new();
        body.list(&mut out);
        assert_eq!(out, vec![Control { id: C1, value: 0.25 }]);
        host.borrow_mut().put_f32(VALUES + 20, -0.5);
        let mut out = Vec::new();
        body.list(&mut out);
        assert_eq!(
            out,
            vec![
                Control { id: C1, value: 0.25 },
                Control { id: C3, value: -0.5 },
            ]
        );
    }

    #[test]
    fn body_write_checks_state_leaving_and_setter_fault() {
        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        assert_eq!(body.store(), STORE);
        engine.shared.borrow_mut().state = 0;
        assert!(!body.write(C1, f32::NAN));
        assert!(!body.write(C1, f32::INFINITY));
        assert!(!body.write(0xDEAD, 0.5));
        assert!(host.borrow().set_float_calls.is_empty());
        assert!(host.borrow().write_calls.is_empty());
        assert!(!body.write(C1, 0.5));
        assert!(host.borrow().set_float_calls.is_empty());
        assert!(host.borrow().write_calls.is_empty());
        assert_eq!(host.borrow().logs.len(), 1);

        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        assert_eq!(body.store(), STORE);
        assert!(body.write(C1, 0.75));
        assert_eq!(
            host.borrow().set_float_calls,
            vec![(BASE + u64::from(K_SET_FLOAT_PARAM.rva), STORE, C1, 0.75)]
        );
        assert!(host.borrow().write_calls.is_empty());
        assert_eq!(engine.shared.borrow().state, 1);

        host.borrow_mut().set_float_ok = false;
        assert!(!body.write(C1, 0.6));
        assert_eq!(engine.shared.borrow().state, 0);
        assert_eq!(
            host.borrow().logs,
            vec![
                "body shape: on (the three functions match the dump)".to_string(),
                "body shape: off: the body control setter failed".to_string(),
            ]
        );
        assert_eq!(host.borrow().set_float_calls.len(), 2);
        assert!(!body.write(C1, 0.6));
        assert_eq!(host.borrow().set_float_calls.len(), 2);
        assert_eq!(host.borrow().logs.len(), 2);

        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        assert_eq!(body.store(), STORE);
        engine.shared.borrow_mut().leaving = true;
        assert!(body.write(C1, 0.6));
        assert_eq!(host.borrow().write_calls, vec![(VALUES + 8, 0.6)]);
        assert_eq!(host.borrow().f32_at(VALUES + 8), 0.6);
        assert!(host.borrow().set_float_calls.is_empty());
        assert!(!body.write(C1, f32::NAN));
        assert_eq!(host.borrow().write_calls.len(), 1);
        assert!(!body.write(0xDEAD, 0.5));
        assert_eq!(host.borrow().write_calls.len(), 1);
        host.borrow_mut().block_write(VALUES + 8, 4);
        assert!(!body.write(C1, 0.7));
        assert_eq!(host.borrow().f32_at(VALUES + 8), 0.6);
        assert_eq!(host.borrow().write_calls.len(), 2);

        let host = Rc::new(RefCell::new(fixture()));
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        engine.shared.borrow_mut().leaving = true;
        assert!(!body.write(C1, 0.5));
        assert!(host.borrow().write_calls.is_empty());
        assert!(host.borrow().set_float_calls.is_empty());
    }

    const OWN: u64 = PED + 0x40;
    const COPY_A1: u64 = 0x4000_0160;
    const COPY_A2: u64 = 0x4000_01E0;
    const COPY_B: u64 = 0x5000_0050;
    const A: u64 = 0x4000_0000;
    const B: u64 = 0x5000_0000;

    #[test]
    fn body_read_size_validates_matrix_and_pair() {
        let host = Rc::new(RefCell::new(fixture()));
        let (_engine, mut body) = open_engine(&host);
        let mut size = 0.0f32;
        assert!(body.read_size(&mut size));
        assert!((size - 1.1).abs() < 1e-6);

        size = 99.0;
        host.borrow_mut().block_read(OWN, 64);
        assert!(!body.read_size(&mut size));
        assert_eq!(size, 99.0);
        host.borrow_mut().bad_reads.clear();

        for mutate in [
            Box::new(|h: &mut Mock| {
                h.put_f32(OWN + 7 * 4, 0.4);
                h.put_f32(OWN + 11 * 4, 0.4);
            }) as Box<dyn Fn(&mut Mock)>,
            Box::new(|h: &mut Mock| h.put_f32(OWN + 11 * 4, 0.11)),
            Box::new(|h: &mut Mock| h.put_f32(OWN + 7 * 4, f32::NAN)),
            Box::new(|h: &mut Mock| h.put_f32(OWN + 11 * 4, f32::INFINITY)),
            Box::new(|h: &mut Mock| h.put_f32(OWN + 7 * 4, -0.3000001)),
        ] {
            let host = Rc::new(RefCell::new(fixture()));
            mutate(&mut host.borrow_mut());
            let (_engine, mut body) = open_engine(&host);
            let mut size = 77.0f32;
            assert!(!body.read_size(&mut size));
            assert_eq!(size, 77.0);
        }
    }

    #[test]
    fn body_write_size_updates_own_and_matching_copies() {
        let host = Rc::new(RefCell::new(fixture()));
        {
            let mut h = host.borrow_mut();
            h.put_u64(PED + 0x28, A);
            h.put_u64(PED + 0x38, B);
            h.put_matrix(OWN, 0.05, 10.0, 20.0, 30.0);
            h.put_matrix(COPY_A1, 0.07, 10.0, 20.0, 30.0);
            h.put_matrix(COPY_A2, 0.1, 10.0, 20.0, 30.0);
            h.put_matrix(COPY_B, 0.2, 100.0, 20.0, 30.0);
        }
        let (_engine, mut body) = open_engine(&host);
        assert!(body.write_size(1.1));
        let want = 1.1f32 - 1.0;
        assert_eq!(
            host.borrow().write_calls,
            vec![
                (OWN + 28, want),
                (OWN + 44, want),
                (COPY_A1 + 28, want),
                (COPY_A1 + 44, want),
            ]
        );
        assert_eq!(host.borrow().f32_at(OWN + 28), want);
        assert_eq!(host.borrow().f32_at(OWN + 44), want);
        assert_eq!(host.borrow().f32_at(COPY_A2 + 28), 0.1);
        assert_eq!(host.borrow().f32_at(COPY_B + 28), 0.2);
        let mut size = 0.0f32;
        assert!(body.read_size(&mut size));
        assert!((size - (1.0 + want)).abs() < 1e-6);

        let host = Rc::new(RefCell::new(fixture()));
        {
            let mut h = host.borrow_mut();
            h.put_u64(PED + 0x28, A);
            h.put_u64(PED + 0x38, B);
            h.put_matrix(OWN, 0.05, 10.0, 20.0, 30.0);
            h.put_matrix(COPY_A1, 0.4, 10.0, 20.0, 30.0);
            h.put_matrix(COPY_B, 0.07, 10.0, 20.0, 30.0);
            h.block_read(COPY_A2, 64);
        }
        let (_engine, mut body) = open_engine(&host);
        assert!(body.write_size(1.1));
        let want = 1.1f32 - 1.0;
        assert_eq!(
            host.borrow().write_calls,
            vec![
                (OWN + 28, want),
                (OWN + 44, want),
                (COPY_B + 28, want),
                (COPY_B + 44, want),
            ]
        );

        let host = Rc::new(RefCell::new(fixture()));
        {
            let mut h = host.borrow_mut();
            h.put_u64(PED + 0x28, 0x1234);
            h.put_u64(PED + 0x38, B);
            h.put_matrix(OWN, 0.05, 10.0, 20.0, 30.0);
            h.put_matrix(COPY_B, 0.07, 10.0, 20.0, 30.0);
        }
        let (_engine, mut body) = open_engine(&host);
        assert!(body.write_size(1.1));
        let want = 1.1f32 - 1.0;
        assert_eq!(
            host.borrow().write_calls,
            vec![
                (OWN + 28, want),
                (OWN + 44, want),
                (COPY_B + 28, want),
                (COPY_B + 44, want),
            ]
        );
    }

    #[test]
    fn body_write_size_rejects_bad_size_and_handles_write_faults() {
        let host = Rc::new(RefCell::new(fixture()));
        let (_engine, mut body) = open_engine(&host);
        host.borrow_mut().read_calls.clear();
        host.borrow_mut().write_calls.clear();
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.31, 0.69] {
            assert!(!body.write_size(bad));
        }
        assert!(host.borrow().write_calls.is_empty());
        assert!(host.borrow().read_calls.is_empty());
        assert!(body.write_size(0.8));
        let want = 0.8f32 - 1.0;
        assert_eq!(
            host.borrow().write_calls,
            vec![(OWN + 28, want), (OWN + 44, want)]
        );

        let host = Rc::new(RefCell::new(fixture()));
        let (_engine, mut body) = open_engine(&host);
        host.borrow_mut().block_read(OWN, 64);
        host.borrow_mut().read_calls.clear();
        assert!(!body.write_size(1.1));
        assert!(host.borrow().write_calls.is_empty());
        assert!(host
            .borrow()
            .read_calls
            .iter()
            .all(|&(a, _)| a != PED + 0x28 && a != PED + 0x38));

        let host = Rc::new(RefCell::new(fixture()));
        host.borrow_mut().put_f32(OWN + 11 * 4, 0.3);
        let (_engine, mut body) = open_engine(&host);
        host.borrow_mut().read_calls.clear();
        assert!(!body.write_size(1.1));
        assert!(host.borrow().write_calls.is_empty());
        assert!(host
            .borrow()
            .read_calls
            .iter()
            .all(|&(a, _)| a != PED + 0x28 && a != PED + 0x38));

        let host = Rc::new(RefCell::new(fixture()));
        let (_engine, mut body) = open_engine(&host);
        host.borrow_mut().block_write(OWN + 28, 4);
        assert!(!body.write_size(1.2));
        let want = 1.2f32 - 1.0;
        assert_eq!(host.borrow().write_calls, vec![(OWN + 28, want)]);

        let host = Rc::new(RefCell::new(fixture()));
        {
            let mut h = host.borrow_mut();
            h.put_u64(PED + 0x28, A);
            h.put_matrix(OWN, 0.05, 10.0, 20.0, 30.0);
            h.put_matrix(COPY_A1, 0.07, 10.0, 20.0, 30.0);
            h.block_write(OWN + 28, 4);
        }
        let (_engine, mut body) = open_engine(&host);
        assert!(!body.write_size(1.1));
        let want = 1.1f32 - 1.0;
        assert_eq!(
            host.borrow().write_calls,
            vec![
                (OWN + 28, want),
                (COPY_A1 + 28, want),
                (COPY_A1 + 44, want),
            ]
        );

        let host = Rc::new(RefCell::new(fixture()));
        {
            let mut h = host.borrow_mut();
            h.put_u64(PED + 0x28, A);
            h.put_matrix(OWN, 0.05, 10.0, 20.0, 30.0);
            h.put_matrix(COPY_A1, 0.07, 10.0, 20.0, 30.0);
            h.block_write(COPY_A1 + 28, 4);
        }
        let (_engine, mut body) = open_engine(&host);
        assert!(body.write_size(1.1));
        let want = 1.1f32 - 1.0;
        assert_eq!(
            host.borrow().write_calls,
            vec![
                (OWN + 28, want),
                (OWN + 44, want),
                (COPY_A1 + 28, want),
            ]
        );
    }

    const BIGLIST: u64 = 0x3A00_0000;
    const EMPTY: u64 = 0x3B00_0000;

    #[test]
    fn list_reads_in_batches_dedupes_and_rejects_empty() {
        let host = Rc::new(RefCell::new(fixture()));
        {
            let mut h = host.borrow_mut();
            h.put(BIGLIST, &record(0x10, K_BODY_CONTROL, 0));
            h.put(
                BIGLIST + 100 * K_LISTED_LEN as u64,
                &record(0, K_BODY_CONTROL, 0),
            );
            h.put(
                BIGLIST + 260 * K_LISTED_LEN as u64,
                &record(0x10, K_BODY_CONTROL, 2),
            );
            h.put(
                BIGLIST + 297 * K_LISTED_LEN as u64,
                &record(0x30, 0x55, 0),
            );
            h.put(
                BIGLIST + 299 * K_LISTED_LEN as u64,
                &record(0x20, K_BODY_CONTROL, 1),
            );
            h.put_f32(VALUES, 0.1);
            h.put_f32(VALUES + 4, 0.5);
            h.put_f32(VALUES + 8, 0.9);
            h.put_u32(STORE + 0x50, 300);
            h.put_u64(STORE + 0x20, BIGLIST);
        }
        let (mut engine, mut body) = open_engine(&host);
        assert!(engine.supported());
        assert_eq!(body.store(), STORE);
        assert_eq!(reads_at(&host, BIGLIST, 3072), 1);
        assert_eq!(reads_at(&host, BIGLIST + 3072, 528), 1);
        let mut v = 0.0f32;
        assert!(body.read(0x10, &mut v));
        assert_eq!(v, 0.9);
        assert!(body.read(0x20, &mut v));
        assert_eq!(v, 0.5);
        assert!(!body.read(0x30, &mut v));
        let mut out = Vec::new();
        body.list(&mut out);
        assert_eq!(
            out,
            vec![
                Control { id: 0x10, value: 0.9 },
                Control { id: 0x20, value: 0.5 },
            ]
        );

        {
            let mut h = host.borrow_mut();
            h.put_u32(STORE + 0x50, 299);
            h.block_read(BIGLIST + 3072, 528);
        }
        assert_eq!(body.store(), 0);
        assert!(!body.read(0x10, &mut v));
        assert_eq!(reads_at(&host, BIGLIST + 3072, 516), 1);
        host.borrow_mut().bad_reads.clear();
        assert_eq!(body.store(), STORE);
        assert_eq!(reads_at(&host, BIGLIST + 3072, 516), 2);
        assert!(body.read(0x10, &mut v));
        assert_eq!(v, 0.9);
        assert!(!body.read(0x20, &mut v));

        {
            let mut h = host.borrow_mut();
            h.put_u32(STORE + 0x50, 3);
            h.put_u64(STORE + 0x20, EMPTY);
        }
        assert_eq!(body.store(), 0);
        assert_eq!(reads_at(&host, EMPTY, 36), 1);
        assert!(!body.read(0x10, &mut v));
        {
            let mut h = host.borrow_mut();
            h.put_u32(STORE + 0x50, 3);
            h.put_u64(STORE + 0x20, LIST);
            h.put_f32(VALUES + 8, 0.25);
        }
        assert_eq!(body.store(), STORE);
        assert!(body.read(C1, &mut v));
        assert_eq!(v, 0.25);
    }

    #[test]
    fn pedbody_wrapper_runs_peds_and_leave() {
        let host = Rc::new(RefCell::new(fixture()));
        let mut pb = PedBody::new(Rc::clone(&host));
        assert_eq!(pb.state(), -1);
        assert_eq!(pb.base(), 0);
        assert!(!pb.leaving());
        assert_eq!(pb.peds().set_scale(1, 2, 1.25, "owner"), Ok(()));
        assert_eq!(pb.state(), 1);
        assert_eq!(pb.base(), BASE);
        assert!(!pb.leaving());
        assert_eq!(pb.peds().count(), 1);
        assert_eq!(
            host.borrow().logs,
            vec!["body shape: on (the three functions match the dump)"]
        );
        let want = 1.15f32 - 1.0f32;
        assert_eq!(
            host.borrow().write_calls,
            vec![(OWN + 28, want), (OWN + 44, want)]
        );
        pb.peds().step(0);
        assert_eq!(pb.peds().count(), 1);

        pb.leave();
        assert!(pb.leaving());
        assert_eq!(pb.state(), 1);
        assert_eq!(pb.peds().count(), 0);
        assert_eq!(host.borrow().resolve_calls.len(), 3);
        let restore = (1.0f32 + 0.1f32) - 1.0f32;
        assert_eq!(
            host.borrow().write_calls,
            vec![
                (OWN + 28, want),
                (OWN + 44, want),
                (OWN + 28, restore),
                (OWN + 44, restore),
            ]
        );

        let host = Rc::new(RefCell::new(Mock::new()));
        host.borrow_mut().base = 0;
        let mut pb = PedBody::new(Rc::clone(&host));
        assert_eq!(
            pb.peds().set_scale(1, 2, 1.1, "owner"),
            Err("unsupported")
        );
        assert_eq!(pb.state(), 0);
        assert_eq!(pb.base(), 0);
        assert_eq!(pb.peds().count(), 0);
        assert_eq!(
            host.borrow().logs,
            vec!["body shape: off: only game build 1.0.2.1 is known"]
        );
    }
}
