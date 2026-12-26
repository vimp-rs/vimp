use vimp_client::natives::DOES_ENTITY_EXIST;
use vimp_client::slowmo::{self, Host};

use crate::api::{Entity, PLAYER_PED_ID};
use crate::natives::{guard_call, Invoker, NATIVE_RET_CELLS};
use crate::session::App;

pub const IS_SPECIAL_ABILITY_ENABLED: u64 = 0xA062_B76B_2193_7A68;
pub const IS_SPECIAL_ABILITY_ACTIVE: u64 = 0x8256_9A0F_4E9D_DC34;
pub const SPECIAL_ABILITY_SET_DISABLED: u64 = 0x10FE_878A_519C_8447;
pub const IS_CONTROL_PRESSED: u64 = 0x6A8D_A5B5_0C5D_E432;
pub const DISABLE_CONTROL_ACTION: u64 = 0xF863_0943_0166_4992;
pub const SET_TIME_SCALE: u64 = 0xAF7A_B7A9_697D_509F;

pub struct GameSlowmoHost<'a> {
    inv: &'a mut Invoker,
    base: u64,
    cells: Option<[u64; 2]>,
}

impl<'a> GameSlowmoHost<'a> {
    pub fn new(inv: &'a mut Invoker, base: u64, cells: Option<[u64; 2]>) -> Self {
        GameSlowmoHost { inv, base, cells }
    }

    fn native(&mut self, id: u64, args: &[u64]) -> Option<[u64; NATIVE_RET_CELLS]> {
        if !self.inv.native_exists(id) {
            return None;
        }
        let ret = self.inv.invoke(id, args);
        if self.inv.last_fault() != 0 {
            return None;
        }
        Some(ret)
    }
}

impl Host for GameSlowmoHost<'_> {
    fn entity_exists(&mut self, entity: u64) -> bool {
        if entity == 0 {
            return false;
        }
        let Some(cells) = self.cells else {
            return false;
        };
        match self.native(DOES_ENTITY_EXIST, &cells) {
            Some(ret) => ret[0] != 0,
            None => false,
        }
    }

    fn game_base(&mut self) -> u64 {
        self.base
    }

    fn bytes_match(&mut self, addr: u64, expected: &[u8]) -> bool {
        if expected.is_empty() {
            return true;
        }
        let mut same = false;
        if guard_call(|| unsafe {
            let mut i = 0usize;
            while i < expected.len() {
                let b = std::ptr::read_unaligned(addr.wrapping_add(i as u64) as *const u8);
                if b != expected[i] {
                    break;
                }
                i += 1;
            }
            same = i == expected.len();
        })
        .is_err()
        {
            return false;
        }
        same
    }

    fn read_u32(&mut self, addr: u64) -> Option<u32> {
        let mut out = 0u32;
        guard_call(|| unsafe {
            out = std::ptr::read_unaligned(addr as *const u32);
        })
        .ok()?;
        Some(out)
    }

    fn read_u64(&mut self, addr: u64) -> Option<u64> {
        let mut out = 0u64;
        guard_call(|| unsafe {
            out = std::ptr::read_unaligned(addr as *const u64);
        })
        .ok()?;
        Some(out)
    }

    fn write_u64(&mut self, addr: u64, value: u64) -> bool {
        let mut ok = false;
        if guard_call(|| unsafe {
            std::ptr::write_unaligned(addr as *mut u64, value);
            ok = true;
        })
        .is_err()
        {
            return false;
        }
        ok
    }

    fn read_f32(&mut self, addr: u64) -> Option<f32> {
        let mut out = 0u32;
        guard_call(|| unsafe {
            out = std::ptr::read_unaligned(addr as *const u32);
        })
        .ok()?;
        Some(f32::from_bits(out))
    }

    fn write_f32(&mut self, addr: u64, value: f32) -> bool {
        let mut ok = false;
        let bits = value.to_bits();
        if guard_call(|| unsafe {
            std::ptr::write_unaligned(addr as *mut u32, bits);
            ok = true;
        })
        .is_err()
        {
            return false;
        }
        ok
    }

    fn control_pressed(&mut self, pad: i32, control: u32) -> Option<bool> {
        let args = [pad as u32 as u64, u64::from(control)];
        let ret = self.native(IS_CONTROL_PRESSED, &args)?;
        Some(ret[0] != 0)
    }

    fn disable_control_action(&mut self, group: i32, control: u32) -> bool {
        let args = [group as u32 as u64, u64::from(control), 1];
        self.native(DISABLE_CONTROL_ACTION, &args).is_some()
    }

    fn key_down(&mut self, vk: i32) -> bool {
        crate::input::raw_key_state(vk) < 0
    }

    fn ability_state(&mut self, _ped: u64, slot: i32) -> Option<(bool, bool)> {
        let cells = self.cells?;
        let args = [cells[0], cells[1], slot as u32 as u64];
        let enabled = self.native(IS_SPECIAL_ABILITY_ENABLED, &args)?;
        let active = self.native(IS_SPECIAL_ABILITY_ACTIVE, &args)?;
        Some((enabled[0] != 0, active[0] != 0))
    }

    fn disable_special_ability(&mut self, _ped: u64, slot: i32) -> bool {
        let Some(cells) = self.cells else {
            return false;
        };
        let args = [cells[0], cells[1], slot as u32 as u64, 1];
        self.native(SPECIAL_ABILITY_SET_DISABLED, &args).is_some()
    }

    fn set_time_scale(&mut self, value: f32) -> bool {
        let args = [u64::from(value.to_bits())];
        self.native(SET_TIME_SCALE, &args).is_some()
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{}", line);
    }
}

fn local_ped(inv: &mut Invoker) -> Option<[u64; 2]> {
    if !inv.native_exists(PLAYER_PED_ID) {
        return None;
    }
    let ret = inv.invoke(PLAYER_PED_ID, &[]);
    if inv.last_fault() != 0 {
        return None;
    }
    let entity = Entity {
        a: ret[0],
        b: ret[1],
    };
    if entity.valid() {
        Some([entity.a, entity.b])
    } else {
        None
    }
}

pub fn step_with(inv: &mut Invoker, base: u64, state: &mut slowmo::State, now: u64) {
    let cells = local_ped(inv);
    let me = u64::from(cells.is_some());
    let mut host = GameSlowmoHost::new(inv, base, cells);
    state.step(&mut host, me, now);
}

pub fn step(app: &App, base: u64, now: u64) {
    let Ok(mut state) = app.slowmo.lock() else {
        return;
    };
    let Ok(mut inv) = app.invoker.lock() else {
        return;
    };
    step_with(&mut inv, base, &mut state, now);
}

pub fn restore_cinematics_with(inv: &mut Invoker, base: u64, state: &mut slowmo::State) {
    let mut host = GameSlowmoHost::new(inv, base, None);
    state.restore_cinematics(&mut host);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::natives::NativeContext;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;
    use vimp_client::slowmo::{
        K_CIN_DIR_PTR, K_CTX_UPDATE, K_CTX_UPDATE_BYTES, K_FINAL, K_GET_CIN_DIR, K_GET_CIN_DIR_BYTES,
        K_SCALES, K_SET_SCALE, K_SET_SCALE_BYTES,
    };
    use windows_sys::Win32::System::Memory::{
        VirtualAlloc, VirtualFree, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS,
        PAGE_READWRITE,
    };

    static TEST_LOCK: Mutex<()> = Mutex::new(());
    static CALLS: Mutex<Vec<(u64, Vec<u64>)>> = Mutex::new(Vec::new());
    static ENABLED: AtomicU64 = AtomicU64::new(0);
    static ACTIVE: AtomicU64 = AtomicU64::new(0);
    static EXISTS: AtomicU64 = AtomicU64::new(1);
    static PRESSED: AtomicU64 = AtomicU64::new(0);
    static FAIL_ID: AtomicU64 = AtomicU64::new(u64::MAX);

    struct Ret {
        first: u64,
        second: u64,
    }

    fn record(id: u64, ctx: &NativeContext) -> Vec<u64> {
        let args = (0..ctx.argc.max(0) as usize)
            .map(|i| unsafe { *ctx.args.add(i) })
            .collect::<Vec<_>>();
        CALLS.lock().unwrap().push((id, args.clone()));
        args
    }

    macro_rules! handler {
        ($name:ident, $id:expr, $body:expr) => {
            unsafe extern "system" fn $name(ctx: *mut NativeContext) {
                let ctx = &mut *ctx;
                let id = $id;
                if FAIL_ID.load(Ordering::Relaxed) == id {
                    let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
                }
                record(id, ctx);
                let Ret { first, second } = ($body)(ctx);
                *ctx.ret.add(0) = first;
                *ctx.ret.add(1) = second;
                FAIL_ID.store(u64::MAX, Ordering::Relaxed);
            }
        };
    }

    handler!(h_exists, DOES_ENTITY_EXIST, |_ctx: &mut NativeContext| Ret {
        first: EXISTS.load(Ordering::Relaxed),
        second: 0,
    });
    unsafe extern "system" fn h_enabled(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        if FAIL_ID.load(Ordering::Relaxed) == IS_SPECIAL_ABILITY_ENABLED {
            let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
        }
        record(IS_SPECIAL_ABILITY_ENABLED, ctx);
        let slot = *ctx.args.add(2) as u32;
        *ctx.ret.add(0) = (ENABLED.load(Ordering::Relaxed) >> slot) & 1;
    }

    unsafe extern "system" fn h_active(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        if FAIL_ID.load(Ordering::Relaxed) == IS_SPECIAL_ABILITY_ACTIVE {
            let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
        }
        record(IS_SPECIAL_ABILITY_ACTIVE, ctx);
        let slot = *ctx.args.add(2) as u32;
        *ctx.ret.add(0) = (ACTIVE.load(Ordering::Relaxed) >> slot) & 1;
    }
    handler!(h_pressed, IS_CONTROL_PRESSED, |_ctx: &mut NativeContext| Ret {
        first: PRESSED.load(Ordering::Relaxed),
        second: 0,
    });
    handler!(h_disable_action, DISABLE_CONTROL_ACTION, |_ctx: &mut NativeContext| Ret {
        first: 0,
        second: 0,
    });
    handler!(h_disable_ability, SPECIAL_ABILITY_SET_DISABLED, |_ctx: &mut NativeContext| Ret {
        first: 0,
        second: 0,
    });
    handler!(h_time_scale, SET_TIME_SCALE, |_ctx: &mut NativeContext| Ret {
        first: 0,
        second: 0,
    });

    unsafe extern "system" fn h_ped_cells(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        record(PLAYER_PED_ID, ctx);
        *ctx.ret.add(0) = 0xAA;
        *ctx.ret.add(1) = 0xBB;
    }

    fn registered() -> Invoker {
        CALLS.lock().unwrap().clear();
        FAIL_ID.store(u64::MAX, Ordering::Relaxed);
        EXISTS.store(1, Ordering::Relaxed);
        ENABLED.store(0, Ordering::Relaxed);
        ACTIVE.store(0, Ordering::Relaxed);
        PRESSED.store(0, Ordering::Relaxed);
        let mut inv = Invoker::new(None);
        inv.register(PLAYER_PED_ID, h_ped_cells);
        inv.register(DOES_ENTITY_EXIST, h_exists);
        inv.register(IS_SPECIAL_ABILITY_ENABLED, h_enabled);
        inv.register(IS_SPECIAL_ABILITY_ACTIVE, h_active);
        inv.register(IS_CONTROL_PRESSED, h_pressed);
        inv.register(DISABLE_CONTROL_ACTION, h_disable_action);
        inv.register(SPECIAL_ABILITY_SET_DISABLED, h_disable_ability);
        inv.register(SET_TIME_SCALE, h_time_scale);
        inv
    }

    fn calls_of(id: u64) -> Vec<Vec<u64>> {
        CALLS
            .lock()
            .unwrap()
            .iter()
            .filter(|(call, _)| *call == id)
            .map(|(_, args)| args.clone())
            .collect()
    }

    struct GameMem {
        base: *mut u8,
    }

    const RESERVE_BYTES: usize = K_CIN_DIR_PTR as usize + 0x4000;

    impl GameMem {
        fn reserve(size: usize) -> GameMem {
            let base =
                unsafe { VirtualAlloc(std::ptr::null(), size, MEM_RESERVE, PAGE_NOACCESS) } as *mut u8;
            assert!(!base.is_null());
            GameMem { base }
        }

        fn commit(&self, offset: usize, len: usize) {
            let page = offset & !0xFFF;
            let end = (offset + len + 0xFFF) & !0xFFF;
            let p = unsafe {
                VirtualAlloc(
                    self.base.add(page) as *const core::ffi::c_void,
                    end - page,
                    MEM_COMMIT,
                    PAGE_READWRITE,
                )
            };
            assert!(!p.is_null());
        }

        fn write(&self, offset: usize, bytes: &[u8]) {
            self.commit(offset, bytes.len());
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.base.add(offset), bytes.len());
            }
        }

        fn read_f32(&self, offset: usize) -> f32 {
            f32::from_bits(unsafe { std::ptr::read_unaligned(self.base.add(offset) as *const u32) })
        }

        fn addr(&self, offset: usize) -> u64 {
            self.base as usize as u64 + offset as u64
        }
    }

    impl Drop for GameMem {
        fn drop(&mut self) {
            unsafe {
                VirtualFree(self.base as *mut core::ffi::c_void, 0, MEM_RELEASE);
            }
        }
    }

    fn game_mem() -> GameMem {
        let mem = GameMem::reserve(RESERVE_BYTES);
        mem.write(K_SET_SCALE as usize, &K_SET_SCALE_BYTES);
        mem.write(K_GET_CIN_DIR as usize, &K_GET_CIN_DIR_BYTES);
        mem.write(K_CTX_UPDATE as usize, &K_CTX_UPDATE_BYTES);
        mem.write(K_CIN_DIR_PTR as usize, &0u64.to_le_bytes());
        mem
    }

    #[test]
    fn memory_helpers_read_write_and_catch_faults() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut inv = Invoker::new(None);
        let buf = [0x11u8, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
        let base = buf.as_ptr() as u64;
        let mut host = GameSlowmoHost::new(&mut inv, base, None);
        assert!(host.bytes_match(base, &[0x11, 0x22, 0x33]));
        assert!(!host.bytes_match(base, &[0x11, 0x00, 0x33]));
        assert!(host.bytes_match(base, &[]));
        assert_eq!(host.read_u32(base), Some(0x4433_2211));
        assert_eq!(host.read_u64(base), Some(0x8877_6655_4433_2211));
        let mut floats = [0u32; 2];
        floats[0] = 1.5f32.to_bits();
        host.write_f32(floats.as_mut_ptr() as u64, 2.25);
        assert_eq!(host.read_f32(floats.as_ptr() as u64), Some(2.25));
        host.write_u64(floats.as_mut_ptr() as u64, 0x0102_0304_0506_0708);
        assert_eq!(
            host.read_u64(floats.as_ptr() as u64),
            Some(0x0102_0304_0506_0708)
        );
        let null = 0u64;
        assert_eq!(host.read_u32(null), None);
        assert_eq!(host.read_u64(null), None);
        assert_eq!(host.read_f32(null), None);
        assert!(!host.write_u64(null, 1));
        assert!(!host.write_f32(null, 1.0));
        assert!(!host.bytes_match(null, &[1]));
        assert!(host.bytes_match(null, &[]));
        assert_eq!(host.read_u64(8), None);
    }

    #[test]
    fn control_and_ability_natives_receive_exact_cells() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut inv = registered();
        let mut host = GameSlowmoHost::new(&mut inv, 0, Some([0xAA, 0xBB]));
        PRESSED.store(1, Ordering::Relaxed);
        assert_eq!(host.control_pressed(0, 0x1234), Some(true));
        PRESSED.store(0, Ordering::Relaxed);
        assert_eq!(host.control_pressed(0, 0x1234), Some(false));
        assert!(host.disable_control_action(2, 0x1234));
        ENABLED.store(3, Ordering::Relaxed);
        ACTIVE.store(3, Ordering::Relaxed);
        assert_eq!(host.ability_state(1, 1), Some((true, true)));
        assert!(host.disable_special_ability(1, 1));
        assert!(host.set_time_scale(1.0));
        assert_eq!(
            calls_of(IS_CONTROL_PRESSED),
            vec![vec![0, 0x1234], vec![0, 0x1234]]
        );
        assert_eq!(calls_of(DISABLE_CONTROL_ACTION), vec![vec![2, 0x1234, 1]]);
        assert_eq!(
            calls_of(IS_SPECIAL_ABILITY_ENABLED),
            vec![vec![0xAA, 0xBB, 1]]
        );
        assert_eq!(
            calls_of(IS_SPECIAL_ABILITY_ACTIVE),
            vec![vec![0xAA, 0xBB, 1]]
        );
        assert_eq!(
            calls_of(SPECIAL_ABILITY_SET_DISABLED),
            vec![vec![0xAA, 0xBB, 1, 1]]
        );
        assert_eq!(
            calls_of(SET_TIME_SCALE),
            vec![vec![u64::from(1.0f32.to_bits())]]
        );
        assert!(host.entity_exists(1));
        assert!(!host.entity_exists(0));
        let mut missing = Invoker::new(None);
        let mut bare = GameSlowmoHost::new(&mut missing, 0, Some([0xAA, 0xBB]));
        assert_eq!(bare.control_pressed(0, 1), None);
        assert!(!bare.disable_control_action(0, 1));
        assert_eq!(bare.ability_state(1, 0), None);
        assert!(!bare.disable_special_ability(1, 0));
        assert!(!bare.set_time_scale(1.0));
        assert!(!bare.entity_exists(1));
    }

    #[test]
    fn faulting_native_turns_into_a_failed_result() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut inv = registered();
        FAIL_ID.store(SET_TIME_SCALE, Ordering::Relaxed);
        let mut host = GameSlowmoHost::new(&mut inv, 0, Some([0xAA, 0xBB]));
        assert!(!host.set_time_scale(1.0));
        FAIL_ID.store(IS_CONTROL_PRESSED, Ordering::Relaxed);
        assert_eq!(host.control_pressed(0, 7), None);
        FAIL_ID.store(IS_SPECIAL_ABILITY_ENABLED, Ordering::Relaxed);
        assert_eq!(host.ability_state(1, 0), None);
    }

    #[test]
    fn hidden_invalid_ped_skips_the_whole_step() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut inv = registered();
        EXISTS.store(0, Ordering::Relaxed);
        let mut st = slowmo::State::new();
        let (_, cursor) = crate::log::since(0);
        step_with(&mut inv, 0, &mut st, 1000);
        assert!(CALLS
            .lock()
            .unwrap()
            .iter()
            .all(|(id, _)| *id == PLAYER_PED_ID || *id == DOES_ENTITY_EXIST));
        assert_eq!(st.mem, 0);
        assert_eq!(st.cin_mem, 0);
        let (lines, _) = crate::log::since(cursor);
        assert!(!lines.iter().any(|(_, text)| text.contains("slowmo:")));
        let mut no_ped = Invoker::new(None);
        step_with(&mut no_ped, 0, &mut st, 1000);
        assert_eq!(st.mem, 0);
    }

    #[test]
    fn full_step_detects_the_build_and_resets_slowed_scales() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mem = game_mem();
        let mut scale_bytes = Vec::new();
        let scales = [0.5f32, 0.25, 1.0, 1.0, 1.0, 1.0, 1.0];
        for s in scales {
            scale_bytes.extend_from_slice(&s.to_bits().to_le_bytes());
        }
        mem.write(K_SCALES as usize, &scale_bytes);
        mem.write(K_FINAL as usize, &0.5f32.to_bits().to_le_bytes());
        let mut inv = registered();
        ENABLED.store(1, Ordering::Relaxed);
        ACTIVE.store(0, Ordering::Relaxed);
        let mut st = slowmo::State::new();
        let (_, cursor) = crate::log::since(0);
        step_with(&mut inv, mem.addr(0), &mut st, 2000);
        assert_eq!(st.mem, 1);
        assert_eq!(st.cin_mem, 1);
        assert_eq!(st.scales, mem.addr(K_SCALES as usize));
        assert_eq!(st.fin, mem.addr(K_FINAL as usize));
        assert_eq!(st.cin_dir_slot, mem.addr(K_CIN_DIR_PTR as usize));
        assert!(st.slow);
        assert_eq!(st.blocked, 1);
        assert!(!st.time_broken);
        assert!(!st.buttons_broken);
        assert!(!st.ability_broken);
        assert_eq!(st.slots_said, 1);
        assert_eq!(
            calls_of(SET_TIME_SCALE),
            vec![vec![u64::from(1.0f32.to_bits())]]
        );
        assert_eq!(mem.read_f32(K_SCALES as usize), 1.0);
        assert_eq!(mem.read_f32(K_SCALES as usize + 4), 1.0);
        assert_eq!(mem.read_f32(K_SCALES as usize + 8), 1.0);
        assert_eq!(mem.read_f32(K_FINAL as usize), 0.5);
        assert_eq!(calls_of(DISABLE_CONTROL_ACTION).len(), 9);
        assert_eq!(calls_of(IS_CONTROL_PRESSED).len(), 3);
        let (lines, _) = crate::log::since(cursor);
        let joined: Vec<String> = lines.into_iter().map(|(_, t)| t).collect();
        assert!(joined.iter().any(|t| t
            .contains("block_slowmo on: special abilities disabled, the world's speed held at 1")));
        assert!(joined
            .iter()
            .any(|t| t.contains("ability slots enabled before we disabled them: 1")));
        assert!(joined.iter().any(|t| t.contains("the world slowed to 0.50")));
    }

    #[test]
    fn another_build_skips_scale_reads_and_logs_both_mismatches() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mem = GameMem::reserve(RESERVE_BYTES);
        let mut inv = registered();
        let mut st = slowmo::State::new();
        let (_, cursor) = crate::log::since(0);
        step_with(&mut inv, mem.addr(0), &mut st, 1000);
        assert_eq!(st.mem, -1);
        assert_eq!(st.cin_mem, -1);
        assert!(calls_of(SET_TIME_SCALE).is_empty());
        let (lines, _) = crate::log::since(cursor);
        let joined: Vec<String> = lines.into_iter().map(|(_, t)| t).collect();
        assert!(joined
            .iter()
            .any(|t| t.contains("another build: the time scales are not read")));
        assert!(joined
            .iter()
            .any(|t| t.contains("cinematic contexts not patched (another build)")));
    }

    #[test]
    fn restore_without_cinematics_director_is_a_no_op() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mem = GameMem::reserve(RESERVE_BYTES);
        let mut inv = registered();
        let mut st = slowmo::State::new();
        restore_cinematics_with(&mut inv, mem.addr(0), &mut st);
        assert!(CALLS.lock().unwrap().is_empty());
    }
}
