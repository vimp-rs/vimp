use std::ffi::c_void;
use std::sync::Mutex;

use vimp_client::pedbody;
use vimp_client::script_env_weapon;
use vimp_client::scripts::env::Entity as EnvEntity;
use vimp_client::weaponsync as ws;

use crate::api::{Entity, PLAYER_PED_ID};
use crate::natives::guard_call;
use crate::session::app;

const K_CURRENT_PED_WEAPON: u64 = 0x465F_E2AB_C578_1BB4;
const K_ENDLESS_AMMO: u64 = 0xB974_9640_0434_A90C;
const K_SET_CURRENT_PED_WEAPON: u64 = 0xAB68_83F3_5209_6D4D;
const GIVE_BLOCK_SIZE: usize = 0x140;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, align(32))]
pub struct GiveBlock(pub [u8; GIVE_BLOCK_SIZE]);

impl GiveBlock {
    fn zeroed() -> Self {
        GiveBlock([0u8; GIVE_BLOCK_SIZE])
    }
}

#[repr(C, align(16))]
struct Align16<const N: usize>([u8; N]);

#[repr(C, align(16))]
struct Align4([u32; 16]);

#[repr(C, align(16))]
struct NativeOut([u64; 4]);

pub trait Backend {
    fn game_base(&mut self) -> u64;
    fn entity_of(&mut self, key: u64) -> Entity;
    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool;
    fn native_exists(&mut self, id: u64) -> bool;
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn call_u64(&mut self, addr: u64, a: u64) -> Option<u64>;
    fn item_def_find(&mut self, addr: u64, registry: u64, hash: u32) -> Option<u64>;
    fn ask_find_item(&mut self, addr: u64, query: u64, hash: u32) -> Option<u64>;
    fn add_weapon_item(
        &mut self,
        addr: u64,
        query: u64,
        req: &[u8; ws::K_GIVE_SIZE as usize],
        cb: &[u8; ws::K_CALLBACK_SIZE as usize],
    ) -> Option<u32>;
    fn set_weapons_enabled(&mut self, addr: u64, ped: Entity, on: u64) -> bool;
    fn ask_equip(
        &mut self,
        addr: u64,
        target: u64,
        key: u64,
        req: &[u8; ws::K_EQUIP_REQ_SIZE],
    ) -> Option<u8>;
    fn ask_equip_weapon(&mut self, addr: u64, ped_object: u64, key4: &[u32; 4]) -> bool;
    fn resolve_entity(&mut self, addr: u64, ped: Entity) -> Option<u64>;
    fn lock_enter(&mut self, addr: u64, lock: u64) -> bool;
    fn give_parse(
        &mut self,
        addr: u64,
        who: &GiveBlock,
        opts: &GiveBlock,
        out: &mut GiveBlock,
    ) -> Option<bool>;
    fn give_call(
        &mut self,
        addr: u64,
        res: &mut GiveBlock,
        who: &GiveBlock,
        other: &mut i32,
        req: &GiveBlock,
    ) -> bool;
    fn lock_leave(&mut self, addr: u64, lock: u64) -> bool;
    fn log(&mut self, line: &str);
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }
}

fn expected_head(rva: u32) -> Option<[u8; 16]> {
    ws::ON_FUNCTIONS
        .iter()
        .chain(ws::INTERNAL_FUNCTIONS.iter())
        .find(|f| f.rva == rva)
        .map(|f| f.head)
}

impl<B: Backend> ws::Host for Host<'_, B> {
    fn game_base(&mut self) -> u64 {
        self.backend.game_base()
    }

    fn head_matches(&mut self, rva: u32) -> bool {
        let base = self.backend.game_base();
        if base == 0 {
            return false;
        }
        let Some(head) = expected_head(rva) else {
            return false;
        };
        let mut got = [0u8; 16];
        self.backend
            .read_bytes(base.wrapping_add(u64::from(rva)), &mut got)
            && got == head
    }

    fn head_text(&mut self, rva: u32) -> String {
        let base = self.backend.game_base();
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

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        self.backend.read_bytes(addr, out)
    }

    fn read_u8(&mut self, addr: u64) -> Option<u8> {
        let mut b = [0u8; 1];
        if self.backend.read_bytes(addr, &mut b) {
            Some(b[0])
        } else {
            None
        }
    }

    fn read_u32(&mut self, addr: u64) -> Option<u32> {
        let mut b = [0u8; 4];
        if self.backend.read_bytes(addr, &mut b) {
            Some(u32::from_le_bytes(b))
        } else {
            None
        }
    }

    fn read_u64(&mut self, addr: u64) -> Option<u64> {
        let mut b = [0u8; 8];
        if self.backend.read_bytes(addr, &mut b) {
            Some(u64::from_le_bytes(b))
        } else {
            None
        }
    }

    fn plausible(&self, addr: u64) -> bool {
        addr > 0x10000 && addr < 0x0000_7FFF_FFFF_FFFF && (addr & 7) == 0
    }

    fn native_exists(&mut self, hash: u64) -> bool {
        self.backend.native_exists(hash)
    }

    fn item_def_find(&mut self, registry: u64, hash: u32) -> Option<u64> {
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(ws::K_ITEM_DEF_FIND.rva));
        self.backend.item_def_find(addr, registry, hash)
    }

    fn call1(&mut self, rva: u32, a: u64) -> u64 {
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(rva));
        self.backend.call_u64(addr, a).unwrap_or(0)
    }

    fn ask_find_item(&mut self, inv: u64, hash: u32) -> u64 {
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(ws::K_FIND_ITEM.rva));
        let query = inv.wrapping_add(u64::from(ws::K_QUERY));
        self.backend.ask_find_item(addr, query, hash).unwrap_or(0)
    }

    fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool {
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(ws::K_ADD_WEAPON.rva));
        let mut req = [0u8; ws::K_GIVE_SIZE as usize];
        let cb = [0u8; ws::K_CALLBACK_SIZE as usize];
        let h = ws::K_GIVE_HASH as usize;
        let r = ws::K_GIVE_REASON as usize;
        let a = ws::K_GIVE_AMMO as usize;
        let s = ws::K_GIVE_SLOT as usize;
        req[h..h + 4].copy_from_slice(&hash.to_le_bytes());
        req[r..r + 4].copy_from_slice(&ws::K_REASON_PICKUP.to_le_bytes());
        req[a..a + 4].copy_from_slice(&(ammo as i32).to_le_bytes());
        req[s..s + 4].copy_from_slice(&ws::K_SLOT_NONE.to_le_bytes());
        let query = inv.wrapping_add(u64::from(ws::K_QUERY));
        self.backend
            .add_weapon_item(addr, query, &req, &cb)
            .is_some_and(|txn| txn != 0)
    }

    fn set_weapons_enabled(&mut self, ped: ws::Ped, on: u64) -> bool {
        let e = self.backend.entity_of(ped);
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(ws::K_SET_WEAPONS_ENABLED.rva));
        self.backend.set_weapons_enabled(addr, e, on)
    }

    fn ask_equip(&mut self, target: u64, key: u64, req: &[u8; ws::K_EQUIP_REQ_SIZE]) -> u8 {
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(ws::K_EQUIP_REQUEST.rva));
        self.backend
            .ask_equip(addr, target, key, req)
            .unwrap_or(0)
    }

    fn ask_equip_weapon(&mut self, ped_object: u64, key4: &[u32; 4]) -> bool {
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(ws::K_EQUIP_WEAPON.rva));
        self.backend.ask_equip_weapon(addr, ped_object, key4)
    }

    fn ask_remove(&mut self, ped: ws::Ped, guid: &[u32; 16]) -> bool {
        let e = self.backend.entity_of(ped);
        let block = Align4(*guid);
        let ptr = block.0.as_ptr() as u64;
        self.backend
            .call_native(
                ws::K_REMOVE_WEAPON_BY_GUID,
                &[e.a, e.b, ptr, u64::from(ws::K_REMOVE_REASON)],
            )
            .is_some()
    }

    fn current_weapon(&mut self, ped: ws::Ped) -> u64 {
        let e = self.backend.entity_of(ped);
        if !e.valid() {
            return 0;
        }
        let mut out = NativeOut([0u64; 4]);
        let ptr = out.0.as_mut_ptr() as u64;
        match self
            .backend
            .call_native(K_CURRENT_PED_WEAPON, &[e.a, e.b, ptr, 0, 1])
        {
            Some(ret) if ret[0] != 0 => u64::from(out.0[0] as u32),
            _ => 0,
        }
    }

    fn ped_id(&mut self, ped: ws::Ped) -> u32 {
        let e = self.backend.entity_of(ped);
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(ws::K_OBJECT_FROM_REF.rva));
        let obj = self.backend.resolve_entity(addr, e).unwrap_or(0);
        if obj == 0 {
            return 0;
        }
        self.read_u32(obj.wrapping_add(0x9C)).unwrap_or(0)
    }

    fn resolve_entity(&mut self, ped: ws::Ped) -> u64 {
        let e = self.backend.entity_of(ped);
        let base = self.backend.game_base();
        let addr = base.wrapping_add(u64::from(ws::K_OBJECT_FROM_REF.rva));
        self.backend.resolve_entity(addr, e).unwrap_or(0)
    }

    fn guarded_set_weapon(&mut self, ped: ws::Ped, weapon: u32) {
        let e = self.backend.entity_of(ped);
        let _ = self.backend.call_native(
            K_SET_CURRENT_PED_WEAPON,
            &[e.a, e.b, u64::from(weapon), 1, 0, 0, 0, 0],
        );
    }

    fn hide_ped_weapons(&mut self, ped: ws::Ped) -> bool {
        let e = self.backend.entity_of(ped);
        self.backend
            .call_native(ws::K_HIDE_PED_WEAPONS, &[e.a, e.b, 2, 1])
            .is_some()
    }

    fn endless_ammo(&mut self, ped: ws::Ped) -> bool {
        let e = self.backend.entity_of(ped);
        self.backend
            .call_native(K_ENDLESS_AMMO, &[e.a, e.b, 1])
            .is_some()
    }

    fn give_internal_call(&mut self, ped: ws::Ped, item: u32, ammo: i32) -> i32 {
        let e = self.backend.entity_of(ped);
        let base = self.backend.game_base();
        let mut who = GiveBlock::zeroed();
        let mut opts = GiveBlock::zeroed();
        let mut out = GiveBlock::zeroed();
        let mut req = GiveBlock::zeroed();
        let mut res = GiveBlock::zeroed();
        who.0[0..8].copy_from_slice(&e.a.to_le_bytes());
        who.0[8..16].copy_from_slice(&e.b.to_le_bytes());
        let ow = ws::K_OPT_WEAPON as usize;
        let om = ws::K_OPT_MODE as usize;
        let oa = ws::K_OPT_AMMO as usize;
        let ot = ws::K_OUT_TAG as usize;
        opts.0[ow..ow + 4].copy_from_slice(&item.to_le_bytes());
        opts.0[om..om + 4].copy_from_slice(&1i32.to_le_bytes());
        opts.0[oa..oa + 4].copy_from_slice(&ammo.to_le_bytes());
        out.0[ot..ot + 8].copy_from_slice(&ws::K_OUT_TAG_VALUE.to_le_bytes());
        let enter = base.wrapping_add(u64::from(ws::K_GIVE_LOCK_ENTER.rva));
        let leave = base.wrapping_add(u64::from(ws::K_GIVE_LOCK_LEAVE.rva));
        let parse = base.wrapping_add(u64::from(ws::K_GIVE_PARSE.rva));
        let give = base.wrapping_add(u64::from(ws::K_GIVE_CALL.rva));
        let lock = base.wrapping_add(u64::from(ws::K_GIVE_LOCK));
        if !self.backend.lock_enter(enter, lock) {
            return -20;
        }
        let result;
        match self.backend.give_parse(parse, &who, &opts, &mut out) {
            None => return -20,
            Some(false) => result = -11,
            Some(true) => {
                if out.0[0] == 1 {
                    result = -12;
                } else {
                    let copy = ws::K_REQ_COPY as usize;
                    let len = ws::K_REQ_COPY_LEN as usize;
                    req.0[0] = out.0[0];
                    req.0[copy..copy + len].copy_from_slice(&out.0[copy..copy + len]);
                    res.0[0..4].copy_from_slice(&(-1i32).to_le_bytes());
                    let mut other = -1i32;
                    if !self
                        .backend
                        .give_call(give, &mut res, &who, &mut other, &req)
                    {
                        return -20;
                    }
                    let mut got = i32::from_le_bytes(res.0[0..4].try_into().unwrap());
                    if got <= 0 {
                        got = -13;
                    }
                    result = got;
                }
            }
        }
        if !self.backend.lock_leave(leave, lock) {
            return -20;
        }
        result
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

pub struct ProdBackend;

impl Backend for ProdBackend {
    fn game_base(&mut self) -> u64 {
        app().game_base.load(std::sync::atomic::Ordering::Acquire) as u64
    }

    fn entity_of(&mut self, key: u64) -> Entity {
        let e = crate::script_worker::entity_of(key);
        Entity { a: e.a, b: e.b }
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

    fn native_exists(&mut self, id: u64) -> bool {
        app()
            .invoker
            .lock()
            .map(|inv| inv.native_exists(id))
            .unwrap_or(false)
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

    fn call_u64(&mut self, addr: u64, a: u64) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64) -> u64 = std::mem::transmute(ptr);
            *slot = f(a);
        })
        .ok()?;
        Some(out)
    }

    fn item_def_find(&mut self, addr: u64, registry: u64, hash: u32) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, u32) -> u64 = std::mem::transmute(ptr);
            *slot = f(registry, hash);
        })
        .ok()?;
        Some(out)
    }

    fn ask_find_item(&mut self, addr: u64, query: u64, hash: u32) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let h = hash;
        let mut slot = -1i32;
        let mut mode = -1i32;
        let slot_ptr = &mut slot;
        let mode_ptr = &mut mode;
        let mut out = 0u64;
        let out_slot = &mut out;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(
                u64,
                *const u32,
                *mut i32,
                *mut i32,
            ) -> u64 = std::mem::transmute(ptr);
            *out_slot = f(query, &h, slot_ptr, mode_ptr);
        })
        .ok()?;
        Some(out)
    }

    fn add_weapon_item(
        &mut self,
        addr: u64,
        query: u64,
        req: &[u8; ws::K_GIVE_SIZE as usize],
        cb: &[u8; ws::K_CALLBACK_SIZE as usize],
    ) -> Option<u32> {
        if addr == 0 {
            return None;
        }
        let r = Align16(*req);
        let b = Align16(*cb);
        let mut txn = 0u32;
        let txn_ptr = &mut txn;
        let r_ptr = r.0.as_ptr();
        let b_ptr = b.0.as_ptr();
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(
                u64,
                *mut u32,
                *const u8,
                *const u8,
            ) = std::mem::transmute(ptr);
            f(query, txn_ptr, r_ptr, b_ptr);
        })
        .ok()?;
        Some(txn)
    }

    fn set_weapons_enabled(&mut self, addr: u64, ped: Entity, on: u64) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*const Entity, u64) = std::mem::transmute(ptr);
            f(&ped, on);
        })
        .is_ok()
    }

    fn ask_equip(
        &mut self,
        addr: u64,
        target: u64,
        key: u64,
        req: &[u8; ws::K_EQUIP_REQ_SIZE],
    ) -> Option<u8> {
        if addr == 0 {
            return None;
        }
        let buf = Align16(*req);
        let req_ptr = buf.0.as_ptr();
        let mut out = 0u8;
        let slot = &mut out;
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, u64, u32, *const u8) -> u8 =
                std::mem::transmute(ptr);
            *slot = f(target, key, 0, req_ptr);
        })
        .ok()?;
        Some(out)
    }

    fn ask_equip_weapon(&mut self, addr: u64, ped_object: u64, key4: &[u32; 4]) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(u64, *const u32, i32, i32, u8, u8, i32) =
                std::mem::transmute(ptr);
            f(ped_object, key4.as_ptr(), 0, 0, 0, 1, 0);
        })
        .is_ok()
    }

    fn resolve_entity(&mut self, addr: u64, ped: Entity) -> Option<u64> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let mut out = 0u64;
        let slot = &mut out;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*const Entity) -> u64 = std::mem::transmute(ptr);
            *slot = f(&ped);
        })
        .ok()?;
        Some(out)
    }

    fn lock_enter(&mut self, addr: u64, lock: u64) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*mut c_void) = std::mem::transmute(ptr);
            f(lock as *mut c_void);
        })
        .is_ok()
    }

    fn give_parse(
        &mut self,
        addr: u64,
        who: &GiveBlock,
        opts: &GiveBlock,
        out: &mut GiveBlock,
    ) -> Option<bool> {
        if addr == 0 {
            return None;
        }
        let ptr = addr as usize;
        let who_ptr = who.0.as_ptr() as *mut c_void;
        let opts_ptr = opts.0.as_ptr() as *mut c_void;
        let out_ptr = out.0.as_mut_ptr() as *mut c_void;
        let mut ok = false;
        let slot = &mut ok;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> u8 =
                std::mem::transmute(ptr);
            *slot = f(who_ptr, opts_ptr, out_ptr) != 0;
        })
        .ok()?;
        Some(ok)
    }

    fn give_call(
        &mut self,
        addr: u64,
        res: &mut GiveBlock,
        who: &GiveBlock,
        other: &mut i32,
        req: &GiveBlock,
    ) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        let res_ptr = res.0.as_mut_ptr() as *mut c_void;
        let who_ptr = who.0.as_ptr() as *mut c_void;
        let other_ptr = other as *mut i32 as *mut c_void;
        let req_ptr = req.0.as_ptr() as *mut c_void;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut c_void,
            ) = std::mem::transmute(ptr);
            f(res_ptr, who_ptr, other_ptr, req_ptr);
        })
        .is_ok()
    }

    fn lock_leave(&mut self, addr: u64, lock: u64) -> bool {
        if addr == 0 {
            return false;
        }
        let ptr = addr as usize;
        guard_call(move || unsafe {
            let f: unsafe extern "system" fn(*mut c_void) = std::mem::transmute(ptr);
            f(lock as *mut c_void);
        })
        .is_ok()
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

struct EnvHost<'a, B: Backend> {
    sync: &'a mut ws::WeaponSync,
    backend: &'a mut B,
}

impl<B: Backend> script_env_weapon::Host for EnvHost<'_, B> {
    fn player_ped(&mut self) -> pedbody::Entity {
        match self.backend.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => pedbody::Entity {
                a: ret[0],
                b: ret[1],
            },
            None => pedbody::Entity::default(),
        }
    }

    fn wsync_on(&mut self) -> bool {
        let mut host = Host::new(&mut *self.backend);
        self.sync.on(&mut host)
    }

    fn weapon_exists(&mut self, hash: u32) -> bool {
        let mut host = Host::new(&mut *self.backend);
        self.sync.weapon_exists(&mut host, hash)
    }

    fn ped_id(&mut self, p: pedbody::Entity) -> u32 {
        let key = crate::script_worker::key_of(EnvEntity { a: p.a, b: p.b });
        let mut host = Host::new(&mut *self.backend);
        ws::Host::ped_id(&mut host, key)
    }

    fn inventory_of(&mut self, id: u32) -> u64 {
        let mut host = Host::new(&mut *self.backend);
        self.sync.inventory_of(&mut host, id)
    }

    fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool {
        let mut host = Host::new(&mut *self.backend);
        ws::Host::add_weapon_item(&mut host, inv, hash, ammo)
    }

    fn remove_weapon_items(&mut self, p: pedbody::Entity, inv: u64, hash: u32) -> i32 {
        let key = crate::script_worker::key_of(EnvEntity { a: p.a, b: p.b });
        let mut host = Host::new(&mut *self.backend);
        self.sync.remove_weapon_items(&mut host, key, inv, hash)
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

static STATE: Mutex<Option<ws::WeaponSync>> = Mutex::new(None);

fn give_weapon_with<B: Backend>(
    sync: &mut ws::WeaponSync,
    backend: &mut B,
    ped: EnvEntity,
    item: u32,
    ammo: u32,
) -> i32 {
    let mut host = EnvHost { sync, backend };
    script_env_weapon::give_weapon(
        &mut host,
        pedbody::Entity { a: ped.a, b: ped.b },
        item,
        ammo,
    )
}

fn remove_weapon_with<B: Backend>(
    sync: &mut ws::WeaponSync,
    backend: &mut B,
    ped: EnvEntity,
    item: u32,
) -> i32 {
    let mut host = EnvHost { sync, backend };
    script_env_weapon::remove_weapon(
        &mut host,
        pedbody::Entity { a: ped.a, b: ped.b },
        item,
    )
}

pub fn give_weapon(ped: EnvEntity, item: u32, ammo: u32) -> i32 {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let sync = guard.get_or_insert_with(ws::WeaponSync::new);
    let mut backend = ProdBackend;
    give_weapon_with(sync, &mut backend, ped, item, ammo)
}

pub fn remove_weapon(ped: EnvEntity, item: u32) -> i32 {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let sync = guard.get_or_insert_with(ws::WeaponSync::new);
    let mut backend = ProdBackend;
    remove_weapon_with(sync, &mut backend, ped, item)
}

fn with_live_sync<R>(f: impl FnOnce(&mut ws::WeaponSync, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let sync = guard.get_or_insert_with(ws::WeaponSync::new);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(sync, &mut host)
}

pub(crate) fn live_on() -> bool {
    with_live_sync(|sync, host| sync.on(host))
}

pub(crate) fn live_inventory_of(id: u32) -> u64 {
    with_live_sync(|sync, host| sync.inventory_of(host, id))
}

pub(crate) fn live_weapon_exists(hash: u32) -> bool {
    with_live_sync(|sync, host| sync.weapon_exists(host, hash))
}

pub(crate) fn live_each_item_hashes(inv: u64) -> Option<Vec<u32>> {
    with_live_sync(|_, host| {
        let mut out = Vec::new();
        let ok = ws::each_item(host, inv, &mut |_, _, hash| {
            out.push(hash);
            true
        });
        if ok {
            Some(out)
        } else {
            None
        }
    })
}

pub(crate) fn live_find_item(inv: u64, hash: u32) -> bool {
    with_live_sync(|sync, host| sync.find_item(host, inv, hash) != 0)
}

pub(crate) fn live_add_weapon_item(inv: u64, hash: u32, ammo: u32) -> bool {
    with_live_sync(|sync, host| sync.add_weapon_item(host, inv, hash, ammo))
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::arm;
    use vimp_client::weaponsync as ws;
    use vimp_client::weaponsync::Host as _;

    const BASE: u64 = 0x1_4000_0000;
    const REG: u64 = 0x4_0000_0000;
    const INV: u64 = 0x2_0000_0100;
    const ITEM: u64 = 0x3_0000_0100;
    const OBJ: u64 = 0x6_0000_0000;
    const REC: u64 = 0x4_1000_0000;
    const WM: u64 = 0x7_0000_0000;
    const EQUIP: u64 = 0x7_0000_1000;
    const PED_KEY: u64 = 7;
    const OTHER_KEY: u64 = 9;
    const PED: Entity = Entity {
        a: 0x1111_2222,
        b: 0x3333_4444,
    };
    const OTHER_PED: Entity = Entity {
        a: 0x5555_6666,
        b: 0x7777_8888,
    };
    const PID: u32 = 0x1234;
    const PISTOL: u32 = 0x362C_337E;

    struct Mock {
        base: u64,
        entities: BTreeMap<u64, Entity>,
        mem: BTreeMap<u64, u8>,
        natives: BTreeSet<u64>,
        native_faults: BTreeSet<u64>,
        native_returns: BTreeMap<u64, [u64; 4]>,
        native_calls: Vec<(u64, Vec<u64>)>,
        native_exists_calls: Vec<u64>,
        remove_guid_seen: Option<[u32; 16]>,
        current_out_value: u64,
        read_sizes: Vec<(u64, usize)>,
        call_u64_calls: Vec<(u64, u64)>,
        call_u64_map: BTreeMap<(u64, u64), u64>,
        call_u64_faults: BTreeSet<(u64, u64)>,
        item_def_calls: Vec<(u64, u64, u32)>,
        item_def_result: Option<u64>,
        ask_find_calls: Vec<(u64, u64, u32)>,
        ask_find_result: Option<u64>,
        add_calls: Vec<(
            u64,
            u64,
            [u8; ws::K_GIVE_SIZE as usize],
            [u8; ws::K_CALLBACK_SIZE as usize],
        )>,
        add_result: Option<u32>,
        set_enabled_calls: Vec<(u64, Entity, u64)>,
        set_enabled_result: bool,
        ask_equip_calls: Vec<(u64, u64, u64, [u8; ws::K_EQUIP_REQ_SIZE])>,
        ask_equip_result: Option<u8>,
        ask_equip_weapon_calls: Vec<(u64, u64, [u32; 4])>,
        ask_equip_weapon_result: bool,
        resolve_calls: Vec<(u64, Entity)>,
        resolve_result: Option<u64>,
        lock_enter_calls: Vec<(u64, u64)>,
        lock_enter_result: bool,
        lock_leave_calls: Vec<(u64, u64)>,
        lock_leave_result: bool,
        parse_calls: Vec<(u64, GiveBlock, GiveBlock, GiveBlock)>,
        parse_result: Option<bool>,
        parse_out0: u8,
        parse_copy: [u8; ws::K_REQ_COPY_LEN as usize],
        give_calls: Vec<(u64, GiveBlock, GiveBlock, i32, GiveBlock)>,
        give_call_ok: bool,
        give_call_result: Option<i32>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                base: BASE,
                entities: BTreeMap::new(),
                mem: BTreeMap::new(),
                natives: BTreeSet::new(),
                native_faults: BTreeSet::new(),
                native_returns: BTreeMap::new(),
                native_calls: Vec::new(),
                native_exists_calls: Vec::new(),
                remove_guid_seen: None,
                current_out_value: 0,
                read_sizes: Vec::new(),
                call_u64_calls: Vec::new(),
                call_u64_map: BTreeMap::new(),
                call_u64_faults: BTreeSet::new(),
                item_def_calls: Vec::new(),
                item_def_result: Some(0),
                ask_find_calls: Vec::new(),
                ask_find_result: Some(0),
                add_calls: Vec::new(),
                add_result: Some(0),
                set_enabled_calls: Vec::new(),
                set_enabled_result: true,
                ask_equip_calls: Vec::new(),
                ask_equip_result: Some(0),
                ask_equip_weapon_calls: Vec::new(),
                ask_equip_weapon_result: true,
                resolve_calls: Vec::new(),
                resolve_result: Some(0),
                lock_enter_calls: Vec::new(),
                lock_enter_result: true,
                lock_leave_calls: Vec::new(),
                lock_leave_result: true,
                parse_calls: Vec::new(),
                parse_result: Some(true),
                parse_out0: 0,
                parse_copy: [0u8; ws::K_REQ_COPY_LEN as usize],
                give_calls: Vec::new(),
                give_call_ok: true,
                give_call_result: Some(0),
                logs: Vec::new(),
            }
        }

        fn ready() -> Mock {
            let mut h = Mock::new();
            for f in ws::ON_FUNCTIONS.iter().chain(ws::INTERNAL_FUNCTIONS.iter()) {
                h.put_bytes(BASE + u64::from(f.rva), &f.head);
            }
            h.put_bytes(BASE + u64::from(ws::K_REGISTRY_READ), &ws::K_REGISTRY_READ_HEAD);
            h.put_u64(BASE + u64::from(ws::K_REGISTRY), REG);
            h.entities.insert(PED_KEY, PED);
            h.entities.insert(OTHER_KEY, OTHER_PED);
            h
        }

        fn put_u8(&mut self, addr: u64, v: u8) {
            self.mem.insert(addr, v);
        }

        fn put_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put_bytes(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put_bytes(addr, &v.to_le_bytes());
        }
    }

    impl Backend for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn entity_of(&mut self, key: u64) -> Entity {
            self.entities.get(&key).copied().unwrap_or_default()
        }

        fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
            self.read_sizes.push((at, out.len()));
            if out.is_empty() {
                return true;
            }
            let mut tmp = Vec::with_capacity(out.len());
            for i in 0..out.len() {
                let Some(v) = self.mem.get(&at.wrapping_add(i as u64)) else {
                    return false;
                };
                tmp.push(*v);
            }
            out.copy_from_slice(&tmp);
            true
        }

        fn native_exists(&mut self, id: u64) -> bool {
            self.native_exists_calls.push(id);
            self.natives.contains(&id)
        }

        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.native_calls.push((id, args.to_vec()));
            if self.native_faults.contains(&id) || !self.natives.contains(&id) {
                return None;
            }
            if id == K_CURRENT_PED_WEAPON && args.len() >= 3 && args[2] != 0 {
                unsafe {
                    *(args[2] as *mut u64) = self.current_out_value;
                }
            }
            if id == ws::K_REMOVE_WEAPON_BY_GUID && args.len() >= 3 && args[2] != 0 {
                let mut g = [0u32; 16];
                for i in 0..16 {
                    g[i] = unsafe { *(args[2] as *const u32).add(i) };
                }
                self.remove_guid_seen = Some(g);
            }
            Some(self.native_returns.get(&id).copied().unwrap_or([0; 4]))
        }

        fn call_u64(&mut self, addr: u64, a: u64) -> Option<u64> {
            self.call_u64_calls.push((addr, a));
            if self.call_u64_faults.contains(&(addr, a)) {
                None
            } else {
                Some(self.call_u64_map.get(&(addr, a)).copied().unwrap_or(0))
            }
        }

        fn item_def_find(&mut self, addr: u64, registry: u64, hash: u32) -> Option<u64> {
            self.item_def_calls.push((addr, registry, hash));
            self.item_def_result
        }

        fn ask_find_item(&mut self, addr: u64, query: u64, hash: u32) -> Option<u64> {
            self.ask_find_calls.push((addr, query, hash));
            self.ask_find_result
        }

        fn add_weapon_item(
            &mut self,
            addr: u64,
            query: u64,
            req: &[u8; ws::K_GIVE_SIZE as usize],
            cb: &[u8; ws::K_CALLBACK_SIZE as usize],
        ) -> Option<u32> {
            self.add_calls.push((addr, query, *req, *cb));
            self.add_result
        }

        fn set_weapons_enabled(&mut self, addr: u64, ped: Entity, on: u64) -> bool {
            self.set_enabled_calls.push((addr, ped, on));
            self.set_enabled_result
        }

        fn ask_equip(
            &mut self,
            addr: u64,
            target: u64,
            key: u64,
            req: &[u8; ws::K_EQUIP_REQ_SIZE],
        ) -> Option<u8> {
            self.ask_equip_calls.push((addr, target, key, *req));
            self.ask_equip_result
        }

        fn ask_equip_weapon(&mut self, addr: u64, ped_object: u64, key4: &[u32; 4]) -> bool {
            self.ask_equip_weapon_calls
                .push((addr, ped_object, *key4));
            self.ask_equip_weapon_result
        }

        fn resolve_entity(&mut self, addr: u64, ped: Entity) -> Option<u64> {
            self.resolve_calls.push((addr, ped));
            self.resolve_result
        }

        fn lock_enter(&mut self, addr: u64, lock: u64) -> bool {
            self.lock_enter_calls.push((addr, lock));
            self.lock_enter_result
        }

        fn give_parse(
            &mut self,
            addr: u64,
            who: &GiveBlock,
            opts: &GiveBlock,
            out: &mut GiveBlock,
        ) -> Option<bool> {
            self.parse_calls.push((addr, *who, *opts, *out));
            match self.parse_result {
                None => None,
                Some(ok) => {
                    if ok {
                        out.0[0] = self.parse_out0;
                        let copy = ws::K_REQ_COPY as usize;
                        out.0[copy..copy + self.parse_copy.len()]
                            .copy_from_slice(&self.parse_copy);
                    }
                    Some(ok)
                }
            }
        }

        fn give_call(
            &mut self,
            addr: u64,
            res: &mut GiveBlock,
            who: &GiveBlock,
            other: &mut i32,
            req: &GiveBlock,
        ) -> bool {
            self.give_calls
                .push((addr, *res, *who, *other, *req));
            if !self.give_call_ok {
                return false;
            }
            if let Some(v) = self.give_call_result {
                res.0[0..4].copy_from_slice(&v.to_le_bytes());
            }
            true
        }

        fn lock_leave(&mut self, addr: u64, lock: u64) -> bool {
            self.lock_leave_calls.push((addr, lock));
            self.lock_leave_result
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn head_text_of(head: &[u8; 16]) -> String {
        let mut text = String::new();
        for b in head {
            text.push_str(&format!("{b:02X} "));
        }
        text
    }

    fn internal_opts(item: u32, ammo: i32) -> GiveBlock {
        let mut b = GiveBlock([0u8; GIVE_BLOCK_SIZE]);
        let ow = ws::K_OPT_WEAPON as usize;
        let om = ws::K_OPT_MODE as usize;
        let oa = ws::K_OPT_AMMO as usize;
        b.0[ow..ow + 4].copy_from_slice(&item.to_le_bytes());
        b.0[om..om + 4].copy_from_slice(&1i32.to_le_bytes());
        b.0[oa..oa + 4].copy_from_slice(&ammo.to_le_bytes());
        b
    }

    fn run_give_internal(
        parse_result: Option<bool>,
        parse_out0: u8,
        give_ok: bool,
        give_result: Option<i32>,
    ) -> (i32, Mock) {
        let mut h = Mock::ready();
        h.parse_result = parse_result;
        h.parse_out0 = parse_out0;
        h.give_call_ok = give_ok;
        h.give_call_result = give_result;
        let mut host = Host::new(&mut h);
        let r = host.give_internal_call(PED_KEY, 0x2A, 30);
        drop(host);
        (r, h)
    }

    #[test]
    fn head_matches_and_head_text_follow_the_dump_format() {
        let mut h = Mock::new();
        let f = ws::K_ITEM_DEF_FIND;
        h.put_bytes(BASE + u64::from(f.rva), &f.head);
        let mut host = Host::new(&mut h);
        assert!(host.head_matches(f.rva));
        assert!(!host.head_matches(0x1234));
        drop(host);
        h.mem.remove(&(BASE + u64::from(f.rva) + 15));
        let mut host = Host::new(&mut h);
        assert!(!host.head_matches(f.rva));
        drop(host);
        h.base = 0;
        let mut host = Host::new(&mut h);
        assert!(!host.head_matches(f.rva));
        drop(host);
        h.base = BASE;
        let a = BASE + 0x200;
        for i in 0..16u64 {
            h.put_u8(a + i, i as u8);
        }
        let mut host = Host::new(&mut h);
        assert_eq!(
            host.head_text(0x200),
            "00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F "
        );
        drop(host);
        h.mem.remove(&(a + 3));
        let mut host = Host::new(&mut h);
        assert_eq!(host.head_text(0x200), "00 01 02 ??");
        drop(host);
        h.base = 0;
        let mut host = Host::new(&mut h);
        assert_eq!(host.head_text(0x200), "??");
    }

    #[test]
    fn plausible_and_primitive_reads_match_c_bounds() {
        let mut h = Mock::new();
        let host = Host::new(&mut h);
        assert!(!host.plausible(0));
        assert!(!host.plausible(0x10000));
        assert!(!host.plausible(0x10001));
        assert!(host.plausible(0x10008));
        assert!(host.plausible(0x0000_7FFF_FFFF_FFF8));
        assert!(!host.plausible(0x0000_7FFF_FFFF_FFFF));
        assert!(!host.plausible(0x0000_8000_0000_0000));
        drop(host);
        h.put_u32(0x20000, 0x1122_3344);
        h.put_u64(0x30000, 0x0102_0304_0506_0708);
        let mut host = Host::new(&mut h);
        assert_eq!(host.read_u8(0x20000), Some(0x44));
        assert_eq!(host.read_u32(0x20000), Some(0x1122_3344));
        assert_eq!(host.read_u64(0x30000), Some(0x0102_0304_0506_0708));
        assert_eq!(host.read_u8(0x20004), None);
        assert_eq!(host.read_u32(0x30006), None);
        assert_eq!(host.read_u64(0x30001), None);
        let mut out = [0xFFu8; 4];
        assert!(host.read_bytes(0x20000, &mut out));
        assert_eq!(out, [0x44, 0x33, 0x22, 0x11]);
        let mut out2 = [0xAAu8; 2];
        assert!(!host.read_bytes(0x20003, &mut out2));
        assert_eq!(out2, [0xAA, 0xAA]);
    }

    #[test]
    fn on_checks_base_heads_registry_and_hide_native() {
        let mut h = Mock::new();
        h.base = 0;
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert!(!c.on(&mut host));
        drop(host);
        assert_eq!(h.logs, vec!["weapon: off: no game image".to_string()]);
        assert!(h.read_sizes.is_empty());

        let mut h = Mock::ready();
        let f = ws::ON_FUNCTIONS[3];
        h.put_u8(BASE + u64::from(f.rva) + 2, 0x99);
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert!(!c.on(&mut host));
        drop(host);
        let mut mutated = f.head;
        mutated[2] = 0x99;
        assert_eq!(
            h.logs,
            vec![format!(
                "weapon: off: the {} at +0x{:X} is not what the dump has ({})",
                f.what,
                f.rva,
                head_text_of(&mutated)
            )]
        );
        assert_eq!(h.read_sizes.iter().filter(|(_, n)| *n == 16).count(), 4);
        assert_eq!(h.read_sizes.iter().filter(|(_, n)| *n == 1).count(), 16);

        let mut h = Mock::ready();
        let reg = BASE + u64::from(ws::K_REGISTRY_READ);
        let mut bytes = [0xAAu8; 16];
        bytes[..7].copy_from_slice(&ws::K_REGISTRY_READ_HEAD);
        h.put_bytes(reg, &bytes);
        bytes[6] = 0x00;
        h.put_u8(reg + 6, 0x00);
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert!(!c.on(&mut host));
        drop(host);
        assert_eq!(
            h.logs,
            vec![format!(
                "weapon: off: the read of the item registry at +0x{:X} is not what the dump has ({})",
                ws::K_REGISTRY_READ,
                head_text_of(&bytes)
            )]
        );

        let mut h = Mock::ready();
        h.natives.insert(ws::K_HIDE_PED_WEAPONS);
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert!(c.on(&mut host));
        assert!(c.on(&mut host));
        drop(host);
        assert_eq!(
            h.logs,
            vec!["weapon: on (11 functions match the dump; a copy is given its player's weapon (120 rounds), draws it and puts it away; _HIDE_PED_WEAPONS found)".to_string()]
        );
        assert_eq!(h.native_exists_calls, vec![ws::K_HIDE_PED_WEAPONS]);
        assert_eq!(h.read_sizes.iter().filter(|(_, n)| *n == 16).count(), 11);

        let mut h = Mock::ready();
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert!(c.on(&mut host));
        drop(host);
        assert_eq!(
            h.logs,
            vec!["weapon: on (11 functions match the dump; a copy is given its player's weapon (120 rounds), draws it and puts it away; _HIDE_PED_WEAPONS not in this game: put away by SET_CURRENT_PED_WEAPON only)".to_string()]
        );
    }

    #[test]
    fn internal_on_checks_four_signatures_and_caches() {
        let mut h = Mock::ready();
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert!(!c.internal_on(&mut host));
        drop(host);
        assert!(h.logs.is_empty());
        assert!(h.read_sizes.is_empty());

        let mut h = Mock::ready();
        let f = ws::K_GIVE_PARSE;
        h.put_u8(BASE + u64::from(f.rva) + 1, 0x77);
        let mut c = ws::WeaponSync::new();
        c.base = BASE;
        let mut host = Host::new(&mut h);
        assert!(!c.internal_on(&mut host));
        drop(host);
        let mut mutated = f.head;
        mutated[1] = 0x77;
        assert_eq!(
            h.logs,
            vec![format!(
                "weapon: the second way of giving is off: the {} at +0x{:X} is not what the dump has ({})",
                f.what,
                f.rva,
                head_text_of(&mutated)
            )]
        );
        assert_eq!(h.read_sizes.iter().filter(|(_, n)| *n == 16).count(), 3);
        assert_eq!(h.read_sizes.iter().filter(|(_, n)| *n == 1).count(), 16);

        let mut h = Mock::ready();
        let mut c = ws::WeaponSync::new();
        c.base = BASE;
        let mut host = Host::new(&mut h);
        assert!(c.internal_on(&mut host));
        assert!(c.internal_on(&mut host));
        drop(host);
        assert_eq!(
            h.logs,
            vec!["weapon: the second way of giving is on (its 4 functions match the dump): used when the inventory refuses a weapon or it does not show up".to_string()]
        );
        assert_eq!(h.read_sizes.len(), 4);
    }

    #[test]
    fn weapon_exists_checks_registry_definition_type_and_faults() {
        let mut h = Mock::ready();
        h.item_def_result = Some(REC);
        h.put_u32(REC + u64::from(ws::K_REC_TYPE), ws::K_TYPE_WEAPON);
        let mut c = ws::WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        let mut host = Host::new(&mut h);
        assert!(c.weapon_exists(&mut host, PISTOL));
        drop(host);
        assert_eq!(
            h.item_def_calls,
            vec![(BASE + u64::from(ws::K_ITEM_DEF_FIND.rva), REG, PISTOL)]
        );

        let mut h = Mock::ready();
        h.item_def_result = Some(REC);
        h.put_u32(REC + u64::from(ws::K_REC_TYPE), 0x1234);
        let mut c = ws::WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        let mut host = Host::new(&mut h);
        assert!(!c.weapon_exists(&mut host, PISTOL));
        drop(host);

        let mut h = Mock::ready();
        h.item_def_result = Some(0);
        let mut c = ws::WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        let mut host = Host::new(&mut h);
        assert!(!c.weapon_exists(&mut host, PISTOL));
        drop(host);

        let mut h = Mock::ready();
        h.item_def_result = None;
        let mut c = ws::WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        let mut host = Host::new(&mut h);
        assert!(!c.weapon_exists(&mut host, PISTOL));
        drop(host);

        let mut h = Mock::ready();
        h.put_u64(BASE + u64::from(ws::K_REGISTRY), 0x100);
        h.item_def_result = Some(REC);
        let mut c = ws::WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        let mut host = Host::new(&mut h);
        assert!(!c.weapon_exists(&mut host, PISTOL));
        assert!(!c.weapon_exists(&mut host, 0));
        drop(host);
        assert!(h.item_def_calls.is_empty());
    }

    #[test]
    fn lookups_and_native_calls_translate_keys_and_arguments() {
        let mut h = Mock::ready();
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_INVENTORY_GET.rva), PID as u64),
            INV,
        );
        h.ask_find_result = Some(ITEM);
        h.resolve_result = Some(OBJ);
        h.put_u32(OBJ + 0x9C, PID);
        h.natives.insert(K_CURRENT_PED_WEAPON);
        h.native_returns
            .insert(K_CURRENT_PED_WEAPON, [1, 0, 0, 0]);
        h.current_out_value = 0xDEAD_BEEF;
        h.natives.insert(ws::K_REMOVE_WEAPON_BY_GUID);
        h.natives.insert(ws::K_HIDE_PED_WEAPONS);
        h.natives.insert(K_ENDLESS_AMMO);
        h.natives.insert(K_SET_CURRENT_PED_WEAPON);
        h.ask_equip_result = Some(1);
        let req = [0x5Au8; ws::K_EQUIP_REQ_SIZE];
        let key4 = [0x11u32, 0x22, 0x33, 0x44];
        let guid = [7u32; 16];
        let mut host = Host::new(&mut h);
        assert_eq!(host.call1(ws::K_INVENTORY_GET.rva, PID as u64), INV);
        assert_eq!(host.ask_find_item(INV, PISTOL), ITEM);
        assert_eq!(host.ask_equip(0x1000, 0x2000, &req), 1);
        assert!(host.set_weapons_enabled(PED_KEY, 1));
        assert!(host.ask_equip_weapon(OBJ, &key4));
        assert_eq!(host.resolve_entity(PED_KEY), OBJ);
        assert_eq!(host.ped_id(PED_KEY), PID);
        assert_eq!(host.current_weapon(PED_KEY), 0xDEAD_BEEF);
        let calls_before = 1usize;
        assert_eq!(host.current_weapon(999), 0);
        host.guarded_set_weapon(PED_KEY, 0xCAFE);
        assert!(host.hide_ped_weapons(PED_KEY));
        assert!(host.endless_ammo(PED_KEY));
        assert!(host.ask_remove(PED_KEY, &guid));
        host.log("note".to_string());
        drop(host);
        assert_eq!(h.logs, vec!["note".to_string()]);
        assert!(h.native_calls[calls_before].0 != K_CURRENT_PED_WEAPON);
        assert_eq!(
            h.call_u64_calls,
            vec![(BASE + u64::from(ws::K_INVENTORY_GET.rva), PID as u64)]
        );
        assert_eq!(
            h.ask_find_calls,
            vec![(
                BASE + u64::from(ws::K_FIND_ITEM.rva),
                INV + u64::from(ws::K_QUERY),
                PISTOL
            )]
        );
        assert_eq!(
            h.ask_equip_calls,
            vec![(
                BASE + u64::from(ws::K_EQUIP_REQUEST.rva),
                0x1000,
                0x2000,
                req
            )]
        );
        assert_eq!(
            h.set_enabled_calls,
            vec![(
                BASE + u64::from(ws::K_SET_WEAPONS_ENABLED.rva),
                PED,
                1
            )]
        );
        assert_eq!(
            h.ask_equip_weapon_calls,
            vec![(BASE + u64::from(ws::K_EQUIP_WEAPON.rva), OBJ, key4)]
        );
        assert_eq!(
            h.resolve_calls,
            vec![
                (BASE + u64::from(ws::K_OBJECT_FROM_REF.rva), PED),
                (BASE + u64::from(ws::K_OBJECT_FROM_REF.rva), PED)
            ]
        );
        assert_eq!(h.native_calls.len(), 5);
        let cw = &h.native_calls[0];
        assert_eq!(cw.0, K_CURRENT_PED_WEAPON);
        assert_eq!(cw.1.len(), 5);
        assert_eq!(cw.1[0], PED.a);
        assert_eq!(cw.1[1], PED.b);
        assert_ne!(cw.1[2], 0);
        assert_eq!(cw.1[2] % 16, 0);
        assert_eq!(&cw.1[3..], &[0, 1]);
        assert_eq!(
            h.native_calls[1],
            (
                K_SET_CURRENT_PED_WEAPON,
                vec![PED.a, PED.b, 0xCAFE, 1, 0, 0, 0, 0]
            )
        );
        assert_eq!(
            h.native_calls[2],
            (ws::K_HIDE_PED_WEAPONS, vec![PED.a, PED.b, 2, 1])
        );
        assert_eq!(
            h.native_calls[3],
            (K_ENDLESS_AMMO, vec![PED.a, PED.b, 1])
        );
        let rm = &h.native_calls[4];
        assert_eq!(rm.0, ws::K_REMOVE_WEAPON_BY_GUID);
        assert_eq!(rm.1.len(), 4);
        assert_eq!(rm.1[0], PED.a);
        assert_eq!(rm.1[1], PED.b);
        assert_ne!(rm.1[2], 0);
        assert_eq!(rm.1[2] % 16, 0);
        assert_eq!(rm.1[3], u64::from(ws::K_REMOVE_REASON));
        assert_eq!(h.remove_guid_seen, Some(guid));
    }

    #[test]
    fn lookups_and_native_calls_default_on_faults() {
        let mut h = Mock::new();
        h.base = 0;
        h.call_u64_faults.insert((ws::K_INVENTORY_GET.rva as u64, 5));
        h.ask_find_result = None;
        h.ask_equip_result = None;
        h.ask_equip_weapon_result = false;
        h.resolve_result = None;
        h.item_def_result = None;
        h.set_enabled_result = false;
        let mut host = Host::new(&mut h);
        assert_eq!(host.call1(ws::K_INVENTORY_GET.rva, 5), 0);
        assert_eq!(host.ask_find_item(INV, PISTOL), 0);
        assert_eq!(host.ask_equip(1, 2, &[0; ws::K_EQUIP_REQ_SIZE]), 0);
        assert!(!host.ask_equip_weapon(1, &[0; 4]));
        assert!(!host.set_weapons_enabled(PED_KEY, 0));
        assert_eq!(host.resolve_entity(PED_KEY), 0);
        assert_eq!(host.ped_id(PED_KEY), 0);
        assert_eq!(host.current_weapon(PED_KEY), 0);
        assert!(!host.hide_ped_weapons(PED_KEY));
        assert!(!host.endless_ammo(PED_KEY));
        assert!(!host.ask_remove(PED_KEY, &[0; 16]));
        assert!(host.item_def_find(REG, PISTOL).is_none());
    }

    #[test]
    fn add_weapon_item_builds_request_and_callback_blocks() {
        for (ammo, expected_rounds, txn, ok) in [
            (30u32, 30i32, 7u32, true),
            (0xFFFF_FFFF, -1, 0, false),
        ] {
            let mut h = Mock::ready();
            h.add_result = Some(txn);
            let mut host = Host::new(&mut h);
            assert_eq!(host.add_weapon_item(INV, PISTOL, ammo), ok);
            drop(host);
            assert_eq!(h.add_calls.len(), 1);
            let (addr, query, req, cb) = &h.add_calls[0];
            assert_eq!(*addr, BASE + u64::from(ws::K_ADD_WEAPON.rva));
            assert_eq!(*query, INV + u64::from(ws::K_QUERY));
            let mut expected = [0u8; ws::K_GIVE_SIZE as usize];
            let hoff = ws::K_GIVE_HASH as usize;
            let roff = ws::K_GIVE_REASON as usize;
            let aoff = ws::K_GIVE_AMMO as usize;
            let soff = ws::K_GIVE_SLOT as usize;
            expected[hoff..hoff + 4].copy_from_slice(&PISTOL.to_le_bytes());
            expected[roff..roff + 4].copy_from_slice(&ws::K_REASON_PICKUP.to_le_bytes());
            expected[aoff..aoff + 4].copy_from_slice(&expected_rounds.to_le_bytes());
            expected[soff..soff + 4].copy_from_slice(&ws::K_SLOT_NONE.to_le_bytes());
            assert_eq!(req, &expected);
            assert_eq!(cb, &[0u8; ws::K_CALLBACK_SIZE as usize]);
        }
        let mut h = Mock::ready();
        h.add_result = None;
        let mut host = Host::new(&mut h);
        assert!(!host.add_weapon_item(INV, PISTOL, 30));
    }

    #[test]
    fn give_internal_call_builds_exact_blocks_and_returns_result() {
        let mut h = Mock::ready();
        h.parse_result = Some(true);
        h.parse_out0 = 0x42;
        let mut copy = [0u8; ws::K_REQ_COPY_LEN as usize];
        for i in 0..copy.len() {
            copy[i] = (i as u8).wrapping_mul(3).wrapping_add(1);
        }
        h.parse_copy = copy;
        h.give_call_ok = true;
        h.give_call_result = Some(9);
        let mut host = Host::new(&mut h);
        assert_eq!(host.give_internal_call(PED_KEY, 0x2A, 30), 9);
        drop(host);
        let lock = BASE + u64::from(ws::K_GIVE_LOCK);
        assert_eq!(
            h.lock_enter_calls,
            vec![(BASE + u64::from(ws::K_GIVE_LOCK_ENTER.rva), lock)]
        );
        assert_eq!(
            h.lock_leave_calls,
            vec![(BASE + u64::from(ws::K_GIVE_LOCK_LEAVE.rva), lock)]
        );
        let mut expected_who = GiveBlock([0u8; GIVE_BLOCK_SIZE]);
        expected_who.0[0..8].copy_from_slice(&PED.a.to_le_bytes());
        expected_who.0[8..16].copy_from_slice(&PED.b.to_le_bytes());
        let expected_opts = internal_opts(0x2A, 30);
        let mut expected_out = GiveBlock([0u8; GIVE_BLOCK_SIZE]);
        let ot = ws::K_OUT_TAG as usize;
        expected_out.0[ot..ot + 8].copy_from_slice(&ws::K_OUT_TAG_VALUE.to_le_bytes());
        assert_eq!(h.parse_calls.len(), 1);
        let (addr, who, opts, out) = &h.parse_calls[0];
        assert_eq!(*addr, BASE + u64::from(ws::K_GIVE_PARSE.rva));
        assert_eq!(who, &expected_who);
        assert_eq!(opts, &expected_opts);
        assert_eq!(out, &expected_out);
        let mut expected_res = GiveBlock([0u8; GIVE_BLOCK_SIZE]);
        expected_res.0[0..4].copy_from_slice(&(-1i32).to_le_bytes());
        let mut expected_req = GiveBlock([0u8; GIVE_BLOCK_SIZE]);
        expected_req.0[0] = 0x42;
        let rc = ws::K_REQ_COPY as usize;
        expected_req.0[rc..rc + copy.len()].copy_from_slice(&copy);
        assert_eq!(h.give_calls.len(), 1);
        let (gaddr, res, gwho, other, req) = &h.give_calls[0];
        assert_eq!(*gaddr, BASE + u64::from(ws::K_GIVE_CALL.rva));
        assert_eq!(res, &expected_res);
        assert_eq!(gwho, &expected_who);
        assert_eq!(*other, -1);
        assert_eq!(req, &expected_req);
    }

    #[test]
    fn give_internal_call_maps_refusals_faults_and_lock_paths() {
        let (r, h) = run_give_internal(None, 0, true, Some(5));
        assert_eq!(r, -20);
        assert_eq!(h.lock_enter_calls.len(), 1);
        assert_eq!(h.parse_calls.len(), 1);
        assert!(h.lock_leave_calls.is_empty());

        let (r, h) = run_give_internal(Some(false), 0, true, Some(5));
        assert_eq!(r, -11);
        assert!(h.give_calls.is_empty());
        assert_eq!(h.lock_leave_calls.len(), 1);

        let (r, h) = run_give_internal(Some(true), 1, true, Some(5));
        assert_eq!(r, -12);
        assert!(h.give_calls.is_empty());
        assert_eq!(h.lock_leave_calls.len(), 1);

        let (r, h) = run_give_internal(Some(true), 0, false, Some(5));
        assert_eq!(r, -20);
        assert_eq!(h.give_calls.len(), 1);
        assert!(h.lock_leave_calls.is_empty());

        for result in [Some(0), Some(-7), None] {
            let (r, h) = run_give_internal(Some(true), 0, true, result);
            assert_eq!(r, -13);
            assert_eq!(h.give_calls.len(), 1);
            assert_eq!(h.lock_leave_calls.len(), 1);
        }

        let (r, h) = run_give_internal(Some(true), 0, true, Some(1));
        assert_eq!(r, 1);
        assert_eq!(h.lock_leave_calls.len(), 1);

        let mut h = Mock::ready();
        h.lock_enter_result = false;
        let mut host = Host::new(&mut h);
        assert_eq!(host.give_internal_call(PED_KEY, 0x2A, 30), -20);
        drop(host);
        assert_eq!(h.lock_enter_calls.len(), 1);
        assert!(h.parse_calls.is_empty());
        assert!(h.lock_leave_calls.is_empty());

        let mut h = Mock::ready();
        h.parse_result = Some(true);
        h.parse_out0 = 0;
        h.give_call_result = Some(5);
        h.lock_leave_result = false;
        let mut host = Host::new(&mut h);
        assert_eq!(host.give_internal_call(PED_KEY, 0x2A, 30), -20);
        drop(host);
        assert_eq!(h.give_calls.len(), 1);
        assert_eq!(h.lock_leave_calls.len(), 1);
    }

    #[test]
    fn draw_item_through_adapter_uses_equip_request_then_equip_function() {
        let mut h = Mock::ready();
        h.put_u64(ITEM + u64::from(ws::K_ITEM_KEY), 0x0000_0002_0000_0001);
        h.put_u64(
            ITEM + u64::from(ws::K_ITEM_KEY) + 8,
            0x0000_0004_0000_0003,
        );
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_EQUIP_COMP.rva), PID as u64),
            EQUIP,
        );
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_WEAPON_MGR.rva), PID as u64),
            WM,
        );
        h.ask_equip_result = Some(1);
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert_eq!(c.draw_item(&mut host, OBJ, PID, ITEM), 1);
        drop(host);
        assert_eq!(h.ask_equip_calls.len(), 1);
        assert!(h.ask_equip_weapon_calls.is_empty());
        let (addr, target, key, req) = &h.ask_equip_calls[0];
        assert_eq!(*addr, BASE + u64::from(ws::K_EQUIP_REQUEST.rva));
        assert_eq!(*target, EQUIP + u64::from(ws::K_EQUIP_TARGET));
        assert_eq!(*key, ITEM + u64::from(ws::K_ITEM_KEY));
        let mut expected = [0u8; ws::K_EQUIP_REQ_SIZE];
        expected[0..4].copy_from_slice(&2u32.to_le_bytes());
        expected[4..8].copy_from_slice(&3u32.to_le_bytes());
        expected[0x0D] = 1;
        expected[0x0E] = 1;
        assert_eq!(req, &expected);

        let mut h = Mock::ready();
        h.put_u64(ITEM + u64::from(ws::K_ITEM_KEY), 0x0000_0002_0000_0001);
        h.put_u64(
            ITEM + u64::from(ws::K_ITEM_KEY) + 8,
            0x0000_0004_0000_0003,
        );
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_EQUIP_COMP.rva), PID as u64),
            EQUIP,
        );
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_WEAPON_MGR.rva), PID as u64),
            WM,
        );
        h.ask_equip_result = Some(0);
        h.ask_equip_weapon_result = true;
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert_eq!(c.draw_item(&mut host, OBJ, PID, ITEM), 2);
        drop(host);
        assert_eq!(h.ask_equip_calls.len(), 1);
        assert_eq!(
            h.ask_equip_weapon_calls,
            vec![(BASE + u64::from(ws::K_EQUIP_WEAPON.rva), OBJ, [2, 1, 4, 3])]
        );
    }

    #[test]
    fn remove_weapon_items_through_adapter_sends_guid_native() {
        let mut h = Mock::ready();
        h.natives.insert(ws::K_REMOVE_WEAPON_BY_GUID);
        h.ask_find_result = Some(ITEM);
        h.put_u64(ITEM + u64::from(ws::K_ITEM_KEY), 0x0000_0002_0000_0001);
        h.put_u64(
            ITEM + u64::from(ws::K_ITEM_KEY) + 8,
            0x0000_0004_0000_0003,
        );
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert_eq!(c.remove_weapon_items(&mut host, PED_KEY, INV, PISTOL), 1);
        drop(host);
        assert_eq!(
            h.ask_find_calls,
            vec![(
                BASE + u64::from(ws::K_FIND_ITEM.rva),
                INV + u64::from(ws::K_QUERY),
                PISTOL
            )]
        );
        let mut expected_guid = [0u32; 16];
        expected_guid[..4].copy_from_slice(&[2, 1, 4, 3]);
        assert_eq!(h.remove_guid_seen, Some(expected_guid));
        assert_eq!(h.native_calls.len(), 1);
        assert_eq!(h.native_calls[0].0, ws::K_REMOVE_WEAPON_BY_GUID);
        assert_eq!(h.native_calls[0].1[0], PED.a);
        assert_eq!(h.native_calls[0].1[1], PED.b);
        assert_eq!(h.native_calls[0].1[3], u64::from(ws::K_REMOVE_REASON));

        let mut h = Mock::ready();
        h.ask_find_result = Some(ITEM);
        let mut c = ws::WeaponSync::new();
        let mut host = Host::new(&mut h);
        assert_eq!(c.remove_weapon_items(&mut host, PED_KEY, INV, PISTOL), -1);
    }

    #[test]
    fn provider_give_weapon_runs_through_env_host_and_logs() {
        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let ped_key = crate::script_worker::key_of(EnvEntity {
            a: PED.a,
            b: PED.b,
        });
        h.entities.insert(ped_key, PED);
        h.item_def_result = Some(REC);
        h.put_u32(REC + u64::from(ws::K_REC_TYPE), ws::K_TYPE_WEAPON);
        h.resolve_result = Some(OBJ);
        h.put_u32(OBJ + 0x9C, PID);
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_INVENTORY_GET.rva), PID as u64),
            INV,
        );
        h.add_result = Some(1);
        let mut sync = ws::WeaponSync::new();
        let r = give_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a,
                b: PED.b,
            },
            PISTOL,
            30,
        );
        assert_eq!(r, 1);
        assert_eq!(sync.on_state, 1);
        assert_eq!(
            h.logs,
            vec![
                "weapon: on (11 functions match the dump; a copy is given its player's weapon (120 rounds), draws it and puts it away; _HIDE_PED_WEAPONS not in this game: put away by SET_CURRENT_PED_WEAPON only)".to_string(),
                "weapon: a resource gave us 0x362C337E with 30 rounds: asked".to_string()
            ]
        );
        assert_eq!(h.add_calls.len(), 1);
        assert_eq!(h.add_calls[0].1, INV + u64::from(ws::K_QUERY));

        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let mut sync = ws::WeaponSync::new();
        let r = give_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a + 1,
                b: PED.b,
            },
            PISTOL,
            30,
        );
        assert_eq!(r, -2);
        assert!(h.logs.is_empty());
        assert!(h.add_calls.is_empty());

        let mut h = Mock::new();
        h.base = 0;
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let mut sync = ws::WeaponSync::new();
        let r = give_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a,
                b: PED.b,
            },
            PISTOL,
            30,
        );
        assert_eq!(r, -2);
        assert_eq!(h.logs, vec!["weapon: off: no game image".to_string()]);
        assert!(h.add_calls.is_empty());

        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        h.item_def_result = Some(0);
        let mut sync = ws::WeaponSync::new();
        let r = give_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a,
                b: PED.b,
            },
            PISTOL,
            30,
        );
        assert_eq!(r, -1);
        assert_eq!(h.logs.len(), 1);
        assert!(h.add_calls.is_empty());

        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let ped_key = crate::script_worker::key_of(EnvEntity {
            a: PED.a,
            b: PED.b,
        });
        h.entities.insert(ped_key, PED);
        h.item_def_result = Some(REC);
        h.put_u32(REC + u64::from(ws::K_REC_TYPE), ws::K_TYPE_WEAPON);
        h.resolve_result = Some(OBJ);
        h.put_u32(OBJ + 0x9C, PID);
        let mut sync = ws::WeaponSync::new();
        let r = give_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a,
                b: PED.b,
            },
            PISTOL,
            5,
        );
        assert_eq!(r, 0);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("weapon: a resource gave us 0x362C337E with 5 rounds: no inventory")
        );
        assert!(h.add_calls.is_empty());

        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let ped_key = crate::script_worker::key_of(EnvEntity {
            a: PED.a,
            b: PED.b,
        });
        h.entities.insert(ped_key, PED);
        h.item_def_result = Some(REC);
        h.put_u32(REC + u64::from(ws::K_REC_TYPE), ws::K_TYPE_WEAPON);
        h.resolve_result = Some(OBJ);
        h.put_u32(OBJ + 0x9C, PID);
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_INVENTORY_GET.rva), PID as u64),
            INV,
        );
        h.add_result = Some(0);
        let mut sync = ws::WeaponSync::new();
        let r = give_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a,
                b: PED.b,
            },
            PISTOL,
            30,
        );
        assert_eq!(r, 0);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("weapon: a resource gave us 0x362C337E with 30 rounds: refused")
        );
        assert_eq!(h.add_calls.len(), 1);
    }

    #[test]
    fn provider_remove_weapon_runs_through_env_host_and_logs() {
        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let ped_key = crate::script_worker::key_of(EnvEntity {
            a: PED.a,
            b: PED.b,
        });
        h.entities.insert(ped_key, PED);
        h.resolve_result = Some(OBJ);
        h.put_u32(OBJ + 0x9C, PID);
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_INVENTORY_GET.rva), PID as u64),
            INV,
        );
        h.natives.insert(ws::K_REMOVE_WEAPON_BY_GUID);
        h.ask_find_result = Some(ITEM);
        h.put_u64(ITEM + u64::from(ws::K_ITEM_KEY), 0x0000_0002_0000_0001);
        h.put_u64(
            ITEM + u64::from(ws::K_ITEM_KEY) + 8,
            0x0000_0004_0000_0003,
        );
        let mut sync = ws::WeaponSync::new();
        let r = remove_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a,
                b: PED.b,
            },
            0x99,
        );
        assert_eq!(r, 1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("weapon: a resource took 0x00000099 from us: asked (1 items)")
        );
        let mut expected_guid = [0u32; 16];
        expected_guid[..4].copy_from_slice(&[2, 1, 4, 3]);
        assert_eq!(h.remove_guid_seen, Some(expected_guid));

        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let ped_key = crate::script_worker::key_of(EnvEntity {
            a: PED.a,
            b: PED.b,
        });
        h.entities.insert(ped_key, PED);
        h.resolve_result = Some(OBJ);
        h.put_u32(OBJ + 0x9C, PID);
        let mut sync = ws::WeaponSync::new();
        let r = remove_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a,
                b: PED.b,
            },
            0x99,
        );
        assert_eq!(r, -1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("weapon: a resource took 0x00000099 from us: refused (0 items)")
        );

        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let ped_key = crate::script_worker::key_of(EnvEntity {
            a: PED.a,
            b: PED.b,
        });
        h.entities.insert(ped_key, PED);
        h.resolve_result = Some(OBJ);
        h.put_u32(OBJ + 0x9C, PID);
        h.call_u64_map.insert(
            (BASE + u64::from(ws::K_INVENTORY_GET.rva), PID as u64),
            INV,
        );
        let mut sync = ws::WeaponSync::new();
        let r = remove_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a,
                b: PED.b,
            },
            0,
        );
        assert_eq!(r, 0);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("weapon: a resource took all our weapons: asked (0 items)")
        );

        let mut h = Mock::ready();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns
            .insert(PLAYER_PED_ID, [PED.a, PED.b, 0, 0]);
        let mut sync = ws::WeaponSync::new();
        let r = remove_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity {
                a: PED.a + 1,
                b: PED.b,
            },
            0x99,
        );
        assert_eq!(r, -2);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn give_internal_state_counts_use_arm_rounds() {
        let mut h = Mock::ready();
        h.parse_result = Some(true);
        h.parse_out0 = 0;
        h.give_call_result = Some(4);
        let mut c = ws::WeaponSync::new();
        c.base = BASE;
        c.internal = 1;
        let mut host = Host::new(&mut h);
        let (r, asked) = c.give_internal_any(&mut host, PED_KEY, 0x2A);
        drop(host);
        assert_eq!((r, asked), (4, 0));
        assert_eq!(c.internal_given, 1);
        assert_eq!(c.internal_failed, 0);
        assert_eq!(
            h.parse_calls[0].2,
            internal_opts(0x2A, arm::GIVE_AMMO[0] as i32)
        );

        let mut h = Mock::ready();
        h.parse_result = Some(false);
        let mut c = ws::WeaponSync::new();
        c.base = BASE;
        c.internal = 1;
        let mut host = Host::new(&mut h);
        let (r, asked) = c.give_internal_any(&mut host, PED_KEY, 0x2A);
        drop(host);
        assert_eq!((r, asked), (-11, 2));
        assert_eq!(c.internal_given, 0);
        assert_eq!(c.internal_failed, 1);
        assert_eq!(h.parse_calls.len(), 3);
        assert_eq!(
            h.parse_calls[0].2,
            internal_opts(0x2A, arm::GIVE_AMMO[0] as i32)
        );
        assert_eq!(
            h.parse_calls[1].2,
            internal_opts(0x2A, arm::GIVE_AMMO[1] as i32)
        );
        assert_eq!(
            h.parse_calls[2].2,
            internal_opts(0x2A, arm::GIVE_AMMO[2] as i32)
        );

        let mut h = Mock::ready();
        let mut c = ws::WeaponSync::new();
        c.base = 0;
        let mut host = Host::new(&mut h);
        let (r, asked) = c.give_internal_any(&mut host, PED_KEY, 0x2A);
        drop(host);
        assert_eq!((r, asked), (-100, 0));
        assert_eq!(c.internal_given, 0);
        assert_eq!(c.internal_failed, 0);
        assert!(h.parse_calls.is_empty());
    }

    #[test]
    fn prod_wrappers_fail_closed_without_native_player() {
        let mut h = Mock::new();
        h.natives.insert(PLAYER_PED_ID);
        h.native_returns.insert(PLAYER_PED_ID, [0, 0, 0, 0]);
        let mut sync = ws::WeaponSync::new();
        let r = give_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity { a: 0xDEAD, b: 0xBEEF },
            0x2A,
            30,
        );
        assert_eq!(r, -2);
        assert!(h.logs.is_empty());
        let r = remove_weapon_with(
            &mut sync,
            &mut h,
            EnvEntity { a: 0xDEAD, b: 0xBEEF },
            0x2A,
        );
        assert_eq!(r, -2);
        assert!(h.logs.is_empty());
    }
}
