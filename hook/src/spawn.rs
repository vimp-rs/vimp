#![allow(clippy::missing_safety_doc)]

use crate::api::{Entity, Vector3, KNOWN_BUILD};

const PIN_RVA: usize = 0x381A110;
const UNPIN_RVA: usize = 0x205D410;
const TASK_RECORD_HASH_OFFSET: usize = 0x10;
const TYPE_RECORD_SIZE: usize = 136;
const TYPE_PAGE: u32 = 4096;
const MAX_TYPE_RANGES: u32 = 64;
const MAX_FRAMES: usize = 300;

pub const OBJECT_TASK: u64 = 0x5A67_CA80_1EB4_3EC7;
pub const VEHICLE_TASK: u64 = 0xB160_382E_3F59_FF92;
pub const PED_TASK: u64 = 0x50C4_00F3_3D4A_0D55;
pub const CREATE_OBJECT: u64 = 0xB5D9_3148_0F97_5EE7;
pub const CREATE_VEHICLE: u64 = 0xE964_9529_58DE_F7B3;
pub const CREATE_PED: u64 = 0x84FA_C91E_D5FE_7B56;
pub const PED_TASK_CALL_HASH: u32 = -15793149i32 as u32;

pub fn pos_cells(pos: Vector3) -> [u64; 2] {
    [
        (pos.x.to_bits() as u64) | ((pos.y.to_bits() as u64) << 32),
        (pos.z.to_bits() as u64) | ((pos._w.to_bits() as u64) << 32),
    ]
}

pub fn object_cells(model_key: u64, pos: Vector3, token: u32) -> [u64; 11] {
    let p = pos_cells(pos);
    [model_key, p[0], p[1], 0, 1, 0, 0, 0, 0, 0, token as u64]
}

pub fn ped_cells(model_key: u64, pos: Vector3, heading: f32, token: u32) -> [u64; 14] {
    let p = pos_cells(pos);
    [
        model_key,
        p[0],
        p[1],
        heading.to_bits() as u64,
        1,
        0,
        1,
        0,
        0,
        PED_TASK_CALL_HASH as u64,
        1,
        0,
        0,
        token as u64,
    ]
}

pub fn vehicle_cells(model_key: u64, pos: Vector3, heading: f32, token: u32) -> [u64; 14] {
    let p = pos_cells(pos);
    [
        model_key,
        0,
        0,
        0xFFFF_FFFF_0000_0000,
        p[0],
        p[1] & 0xFFFF_FFFF,
        heading.to_bits() as u64,
        0x10100,
        0,
        0,
        0xBF80_0000_0000_0000,
        0,
        0,
        token as u64,
    ]
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::natives::guard_call;
    use crate::session;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::System::Memory::{
        VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS,
    };

    static SLOT: AtomicI32 = AtomicI32::new(-1);
    static TOKEN_CACHE: OnceLock<Mutex<(u64, u64, u32)>> = OnceLock::new();

    fn token_cache() -> &'static Mutex<(u64, u64, u32)> {
        TOKEN_CACHE.get_or_init(|| Mutex::new((0, 0, 0)))
    }

    fn in_game(p: u64) -> bool {
        match session::game_image_range() {
            Some((base, end)) => p >= base && p < end,
            None => false,
        }
    }

    fn readable(p: u64, n: usize) -> bool {
        if p < 0x10000 {
            return false;
        }
        let Some(end) = p.checked_add(n as u64) else {
            return false;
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

    fn rd_bytes(p: u64, out: &mut [u8]) -> bool {
        if out.is_empty() {
            return true;
        }
        if !readable(p, out.len()) {
            return false;
        }
        let dst = out.as_mut_ptr();
        let len = out.len();
        guard_call(move || unsafe {
            std::ptr::copy_nonoverlapping(p as *const u8, dst, len);
        })
        .is_ok()
    }

    fn rd<T: Copy>(p: u64, out: &mut T) -> bool {
        let dst = out as *mut T as *mut u8;
        let len = std::mem::size_of::<T>();
        let slice = unsafe { std::slice::from_raw_parts_mut(dst, len) };
        rd_bytes(p, slice)
    }

    #[cfg(target_arch = "x86_64")]
    unsafe fn tls_base() -> u64 {
        let value: u64;
        std::arch::asm!(
            "mov {}, gs:[0x58]",
            out(reg) value,
            options(nostack, readonly, preserves_flags)
        );
        value
    }

    #[cfg(not(target_arch = "x86_64"))]
    unsafe fn tls_base() -> u64 {
        0
    }

    fn block_at(slot: i32) -> u64 {
        let mut block = 0u64;
        let address = unsafe { tls_base() }.wrapping_add((slot as u64) * 8);
        if rd(address, &mut block) {
            block
        } else {
            0
        }
    }

    fn program_via(slot: i32) -> u64 {
        let block = block_at(slot);
        if block == 0 {
            return 0;
        }
        let mut ctx = 0u64;
        if !rd(block + 0x1478, &mut ctx) || ctx == 0 {
            return 0;
        }
        let mut vtable = 0u64;
        if !rd(ctx, &mut vtable) || !in_game(vtable) {
            return 0;
        }
        let mut f4 = 0u64;
        if !rd(vtable + 0x20, &mut f4) || !in_game(f4) {
            return 0;
        }
        let get_program: unsafe extern "system" fn(u64) -> u64 = unsafe { std::mem::transmute(f4 as usize) };
        let mut prog = 0u64;
        let out = &mut prog;
        if guard_call(move || {
            *out = unsafe { get_program(ctx) };
        })
        .is_err()
        {
            return 0;
        }
        let mut count = 0u32;
        let mut table = 0u64;
        if prog == 0
            || !rd(prog + 0x144, &mut count)
            || count == 0
            || !rd(prog + 0x148, &mut table)
            || !readable(table, 24)
        {
            return 0;
        }
        prog
    }

    pub fn script_program() -> u64 {
        let cached = SLOT.load(Ordering::Acquire);
        if cached >= 0 {
            let prog = program_via(cached);
            if prog != 0 {
                return prog;
            }
        }
        for slot in 0..128 {
            let prog = program_via(slot);
            if prog != 0 {
                if slot != cached {
                    crate::logf!("the game's TLS slot is {slot}");
                }
                SLOT.store(slot, Ordering::Release);
                return prog;
            }
        }
        0
    }

    fn game_block() -> u64 {
        if SLOT.load(Ordering::Acquire) < 0 {
            script_program();
        }
        let slot = SLOT.load(Ordering::Acquire);
        if slot >= 0 {
            block_at(slot)
        } else {
            0
        }
    }

    pub fn token_for(type_hash: u64) -> u32 {
        let prog = script_program();
        if prog == 0 {
            return 0;
        }
        {
            let cache = token_cache().lock().unwrap();
            if cache.0 == prog && cache.1 == type_hash {
                return cache.2;
            }
        }
        let mut table = 0u64;
        let mut count = 0u32;
        if !rd(prog + 0x148, &mut table) || !rd(prog + 0x144, &mut count) {
            return 0;
        }
        let mut buf = vec![0u8; TYPE_RECORD_SIZE * TYPE_PAGE as usize];
        for index in 0..count.min(MAX_TYPE_RANGES) {
            let mut entry = [0u8; 24];
            if !rd_bytes(table + index as u64 * 24, &mut entry) {
                continue;
            }
            let module = u64::from_le_bytes(entry[0..8].try_into().unwrap());
            let base = u32::from_le_bytes(entry[16..20].try_into().unwrap());
            let end = u32::from_le_bytes(entry[20..24].try_into().unwrap());
            let mut recs = 0u64;
            if !rd(module + 0x30, &mut recs) {
                continue;
            }
            let mut first = base;
            while first < end {
                let n = (end - first).min(TYPE_PAGE) as usize;
                let offset = (first - base) as u64 * TYPE_RECORD_SIZE as u64;
                if !rd_bytes(recs + offset, &mut buf[..n * TYPE_RECORD_SIZE]) {
                    break;
                }
                for k in 0..n {
                    let at = k * TYPE_RECORD_SIZE + TASK_RECORD_HASH_OFFSET;
                    let value = u64::from_le_bytes(buf[at..at + 8].try_into().unwrap());
                    if value == type_hash {
                        let token = first + k as u32;
                        *token_cache().lock().unwrap() = (prog, type_hash, token);
                        return token;
                    }
                }
                first += n as u32;
            }
        }
        0
    }

    fn resolve_strong(handle: u32) -> u64 {
        let block = game_block();
        if block == 0 {
            return 0;
        }
        let mut ctx = 0u64;
        if !rd(block + 0x1470, &mut ctx) || ctx == 0 {
            return 0;
        }
        let mut slots = 0u64;
        let mut stride = 0u32;
        if !rd(ctx + 0x1610, &mut slots) || !rd(ctx + 0x161C, &mut stride) {
            return 0;
        }
        let index = ((handle >> 4) & 0xFFFFFF) as u64;
        let mut value = 0u64;
        if !rd(slots + index * stride as u64, &mut value) {
            return 0;
        }
        value & 0x00FF_FFFF_FFFF_FFFF
    }

    fn engine_call(rva: usize, a: *mut c_void, b: *mut c_void) -> u32 {
        let Some((base, _)) = session::game_image_range() else {
            return 1;
        };
        let address = base.wrapping_add(rva as u64) as usize;
        let f: unsafe extern "system" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(address) };
        match guard_call(move || unsafe { f(a, b) }) {
            Ok(()) => 0,
            Err(code) => code,
        }
    }

    fn call_native(id: u64, cells: &[u64]) -> u64 {
        session::native_init(id);
        for &cell in cells {
            session::native_push64(cell);
        }
        let ret = session::native_call();
        if ret.is_null() {
            0
        } else {
            unsafe { *ret }
        }
    }

    fn finish(task: u64, out: *mut Entity, what: &str) -> bool {
        unsafe { *out = Entity::default() };
        let mut holder = [0u64; 4];
        if !readable(task, 0x40)
            || engine_call(PIN_RVA, holder.as_mut_ptr().cast(), task as *mut c_void) != 0
            || holder[0] as u32 == 0
        {
            crate::logf!("{what}: the create native gave no task it could hold");
            return false;
        }
        for _ in 0..MAX_FRAMES {
            let at = resolve_strong(holder[0] as u32);
            let mut q = [0u64; 8];
            if at != 0 && rd(at, &mut q) && ((q[2] >> 16) & 0xFF) == 5 {
                engine_call(UNPIN_RVA, holder.as_mut_ptr().cast(), std::ptr::null_mut());
                if q[4] != 0 {
                    crate::logf!("{what}: the game refused it (error object at +0x20)");
                    return false;
                }
                let entity = Entity { a: q[5], b: q[6] };
                unsafe { *out = entity };
                return entity.valid();
            }
            session::script_wait(0);
        }
        crate::logf!("{what}: not done after {MAX_FRAMES} frames");
        false
    }

    fn ready(what: &str) -> bool {
        if !crate::fiber::in_script() {
            crate::logf!("{what}: only from a script fiber");
            return false;
        }
        if session::game_version() != KNOWN_BUILD {
            crate::logf!("{what}: spawning only knows build 1.0.2.1");
            return false;
        }
        true
    }

    pub unsafe fn spawn_object(model_key: u64, pos: Vector3, out: *mut Entity) -> bool {
        let what = "spawnObject";
        if out.is_null() || !ready(what) {
            return false;
        }
        let token = token_for(OBJECT_TASK);
        if token == 0 {
            crate::logf!("{what}: no object task type in this script program");
            return false;
        }
        let cells = object_cells(model_key, pos, token);
        let task = call_native(CREATE_OBJECT, &cells);
        finish(task, out, what)
    }

    pub unsafe fn spawn_ped(model_key: u64, pos: Vector3, heading: f32, out: *mut Entity) -> bool {
        let what = "spawnPed";
        if out.is_null() || !ready(what) {
            return false;
        }
        let token = token_for(PED_TASK);
        if token == 0 {
            crate::logf!("{what}: no ped task type in this script program");
            return false;
        }
        let cells = ped_cells(model_key, pos, heading, token);
        let task = call_native(CREATE_PED, &cells);
        finish(task, out, what)
    }

    pub unsafe fn spawn_vehicle(model_key: u64, pos: Vector3, heading: f32, out: *mut Entity) -> bool {
        let what = "spawnVehicle";
        if out.is_null() || !ready(what) {
            return false;
        }
        let token = token_for(VEHICLE_TASK);
        if token == 0 {
            crate::logf!("{what}: no vehicle task type in this script program");
            return false;
        }
        let cells = vehicle_cells(model_key, pos, heading, token);
        let task = call_native(CREATE_VEHICLE, &cells);
        finish(task, out, what)
    }
}

#[cfg(windows)]
pub use windows::{script_program, spawn_object, spawn_ped, spawn_vehicle, token_for};

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pos() -> Vector3 {
        Vector3 {
            x: 1.5,
            y: -2.25,
            z: 3.75,
            _w: 0.0,
        }
    }

    #[test]
    fn positions_pack_into_two_cells_like_the_vm_vector() {
        let cells = pos_cells(sample_pos());
        let low = f32::from_bits(cells[0] as u32);
        let high = f32::from_bits((cells[0] >> 32) as u32);
        assert_eq!((low, high), (1.5, -2.25));
        let z = f32::from_bits(cells[1] as u32);
        let w = f32::from_bits((cells[1] >> 32) as u32);
        assert_eq!((z, w), (3.75, 0.0));
        let with_w = pos_cells(Vector3 { x: 0.0, y: 0.0, z: 0.0, _w: 1.0 });
        assert_eq!((with_w[1] >> 32) as u32, 1.0f32.to_bits());
    }

    #[test]
    fn object_cells_match_the_game_call_layout() {
        let cells = object_cells(0xABC, sample_pos(), 0x77);
        assert_eq!(cells[0], 0xABC);
        assert_eq!(cells[1..3], pos_cells(sample_pos()));
        assert_eq!(&cells[3..10], &[0, 1, 0, 0, 0, 0, 0]);
        assert_eq!(cells[10], 0x77);
    }

    #[test]
    fn ped_cells_match_the_game_call_layout() {
        let cells = ped_cells(0xDEF, sample_pos(), 90.0, 0x55);
        assert_eq!(cells[0], 0xDEF);
        assert_eq!(cells[1..3], pos_cells(sample_pos()));
        assert_eq!(cells[3], 90.0f32.to_bits() as u64);
        assert_eq!(cells[4], 1);
        assert_eq!(cells[5], 0);
        assert_eq!(cells[6], 1);
        assert_eq!(cells[7], 0);
        assert_eq!(cells[8], 0);
        assert_eq!(cells[9], PED_TASK_CALL_HASH as u64);
        assert_eq!(&cells[10..13], &[1, 0, 0]);
        assert_eq!(cells[13], 0x55);
    }

    #[test]
    fn vehicle_cells_match_the_game_call_layout() {
        let cells = vehicle_cells(0x123, sample_pos(), 45.0, 0x99);
        assert_eq!(cells[0], 0x123);
        assert_eq!(cells[1], 0);
        assert_eq!(cells[2], 0);
        assert_eq!(cells[3], 0xFFFF_FFFF_0000_0000);
        let p = pos_cells(sample_pos());
        assert_eq!(cells[4], p[0]);
        assert_eq!(cells[5], p[1] & 0xFFFF_FFFF);
        assert_eq!(cells[6], 45.0f32.to_bits() as u64);
        assert_eq!(cells[7], 0x10100);
        assert_eq!(cells[8], 0);
        assert_eq!(cells[9], 0);
        assert_eq!(cells[10], 0xBF80_0000_0000_0000);
        assert_eq!(cells[11], 0);
        assert_eq!(cells[12], 0);
        assert_eq!(cells[13], 0x99);
    }
}
