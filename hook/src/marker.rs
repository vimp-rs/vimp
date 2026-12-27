use vimp_client::script_env_marker::{self, EnvMarkerState};
use vimp_client::scripts::env::WorldMarkerSpec;
use vimp_client::world_marker::{self, MarkerObj, K_CREATE, K_REMOVE, K_TYPE_HASH};

use crate::api::{Entity, PLAYER_PED_ID};
use crate::natives::{Invoker, NATIVE_RET_CELLS};

#[repr(C)]
struct TypeRecord {
    pad0: u64,
    pad8: u64,
    hash: u64,
}

static K_TYPE: TypeRecord = TypeRecord {
    pad0: 0,
    pad8: 0,
    hash: K_TYPE_HASH,
};

#[repr(C)]
struct Obj {
    ty: *const TypeRecord,
    marker_type: u32,
    pad0c: [u32; 3],
    pos: [f32; 4],
    colour: u32,
    pad2c: [u32; 3],
    rot: [f32; 4],
    scale: [f32; 4],
    opacity: f32,
    pad5c: u32,
}

#[repr(C, align(16))]
struct Block {
    head: [u8; 8],
    obj: Obj,
}

const _: () = {
    assert!(std::mem::size_of::<TypeRecord>() == 0x18);
    assert!(std::mem::size_of::<Obj>() == 0x60);
    assert!(std::mem::size_of::<Block>() == 0x70);
    assert!(std::mem::offset_of!(Block, obj) == 8);
    assert!(std::mem::offset_of!(Obj, marker_type) == 0x08);
    assert!(std::mem::offset_of!(Obj, pos) == 0x18);
    assert!(std::mem::offset_of!(Obj, colour) == 0x28);
    assert!(std::mem::offset_of!(Obj, rot) == 0x38);
    assert!(std::mem::offset_of!(Obj, scale) == 0x48);
    assert!(std::mem::offset_of!(Obj, opacity) == 0x58);
};

pub struct GameMarkerHost<'a> {
    inv: &'a mut Invoker,
}

impl<'a> GameMarkerHost<'a> {
    pub fn new(inv: &'a mut Invoker) -> Self {
        GameMarkerHost { inv }
    }

    fn call(&mut self, id: u64, args: &[u64]) -> Option<[u64; NATIVE_RET_CELLS]> {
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

impl world_marker::Host for GameMarkerHost<'_> {
    fn log(&mut self, line: String) {
        crate::logf!("{}", line);
    }

    fn ready(&mut self) -> bool {
        let Some(ret) = self.call(PLAYER_PED_ID, &[]) else {
            return false;
        };
        Entity {
            a: ret[0],
            b: ret[1],
        }
        .valid()
    }

    fn create_marker(&mut self, obj: &MarkerObj) -> Option<i32> {
        let mut block = Block {
            head: [0u8; 8],
            obj: Obj {
                ty: &K_TYPE,
                marker_type: obj.ty,
                pad0c: [0u32; 3],
                pos: [obj.pos[0], obj.pos[1], obj.pos[2], 0.0],
                colour: obj.colour,
                pad2c: [0u32; 3],
                rot: [obj.rot[0], obj.rot[1], obj.rot[2], 0.0],
                scale: [obj.scale[0], obj.scale[1], obj.scale[2], 0.0],
                opacity: obj.opacity,
                pad5c: 0,
            },
        };
        let arg = (&mut block.obj as *mut Obj) as usize as u64;
        let ret = self.call(K_CREATE, &[arg])?;
        Some(ret[0] as u32 as i32)
    }

    fn remove_marker(&mut self, id: i32) -> Option<i32> {
        let ret = self.call(K_REMOVE, &[id as u32 as u64])?;
        Some(ret[0] as u32 as i32)
    }
}

pub fn create(inv: &mut Invoker, st: &mut EnvMarkerState, spec: &WorldMarkerSpec) -> i32 {
    let mut host = GameMarkerHost::new(inv);
    script_env_marker::create_marker(&mut host, st, spec)
}

pub fn remove(inv: &mut Invoker, st: &mut EnvMarkerState, id: i32) -> bool {
    let mut host = GameMarkerHost::new(inv);
    script_env_marker::remove_marker(&mut host, st, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::natives::{guard_call, NativeContext};
    use std::sync::Mutex;

    #[derive(Clone, Debug, PartialEq)]
    struct Seen {
        ty_mod16: usize,
        type_hash: u64,
        marker_type: u32,
        pos: [f32; 3],
        colour: u32,
        rot: [f32; 3],
        scale: [f32; 3],
        opacity: f32,
        zero_pads: bool,
    }

    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    static REMOVE_ARGS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    static TESTS: Mutex<()> = Mutex::new(());

    fn serial() -> std::sync::MutexGuard<'static, ()> {
        TESTS.lock().unwrap_or_else(|e| e.into_inner())
    }

    unsafe extern "system" fn h_ped(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 0x11;
        *ctx.ret.add(1) = 0x22;
    }

    unsafe extern "system" fn h_ped_zero(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 0;
        *ctx.ret.add(1) = 0;
    }

    unsafe extern "system" fn h_create(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        let ptr = *ctx.args as usize;
        let obj = &*(ptr as *const Obj);
        let record = &*obj.ty;
        let seen = Seen {
            ty_mod16: ptr % 16,
            type_hash: record.hash,
            marker_type: obj.marker_type,
            pos: [obj.pos[0], obj.pos[1], obj.pos[2]],
            colour: obj.colour,
            rot: [obj.rot[0], obj.rot[1], obj.rot[2]],
            scale: [obj.scale[0], obj.scale[1], obj.scale[2]],
            opacity: obj.opacity,
            zero_pads: record.pad0 == 0
                && record.pad8 == 0
                && obj.pad0c == [0; 3]
                && obj.pad2c == [0; 3]
                && obj.pad5c == 0
                && obj.pos[3] == 0.0
                && obj.rot[3] == 0.0
                && obj.scale[3] == 0.0,
        };
        *SEEN.lock().unwrap() = Some(seen);
        *ctx.ret.add(0) = 7;
    }

    unsafe extern "system" fn h_create_refused(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = (-1i32) as u32 as u64;
    }

    unsafe extern "system" fn h_create_fault(_ctx: *mut NativeContext) {
        let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
    }

    unsafe extern "system" fn h_remove(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        REMOVE_ARGS.lock().unwrap().push(*ctx.args);
        *ctx.ret.add(0) = 1;
    }

    fn spec() -> WorldMarkerSpec {
        WorldMarkerSpec {
            kind: 0x0C5B_4035,
            colour: 0x1122_3344,
            pos: [1.5, -2.25, 3.0],
            rot: [0.1, 0.2, 0.3],
            scale: [1.0, 2.0, 3.0],
            opacity: 0.75,
        }
    }

    fn fresh() -> (Invoker, EnvMarkerState) {
        *SEEN.lock().unwrap() = None;
        REMOVE_ARGS.lock().unwrap().clear();
        let mut inv = Invoker::new(None);
        inv.register(PLAYER_PED_ID, h_ped);
        inv.register(K_CREATE, h_create);
        inv.register(K_REMOVE, h_remove);
        (inv, EnvMarkerState::default())
    }

    #[test]
    fn create_passes_the_c_layout_block_at_eight_mod_sixteen() {
        let _serial = serial();
        let (mut inv, mut st) = fresh();
        assert_eq!(create(&mut inv, &mut st, &spec()), 7);
        assert_eq!(st.counters.made, 1);
        assert_eq!(st.counters.failed, 0);
        let seen = SEEN.lock().unwrap().clone().expect("create native ran");
        assert_eq!(seen.ty_mod16, 8);
        assert_eq!(seen.type_hash, K_TYPE_HASH);
        assert_eq!(seen.marker_type, 0x0C5B_4035);
        assert_eq!(seen.pos, [1.5, -2.25, 3.0]);
        assert_eq!(seen.colour, 0x1122_3344);
        assert_eq!(seen.rot, [0.1, 0.2, 0.3]);
        assert_eq!(seen.scale, [1.0, 2.0, 3.0]);
        assert_eq!(seen.opacity, 0.75);
        assert!(seen.zero_pads);
    }

    #[test]
    fn missing_player_ped_reports_not_ready_and_never_calls_create() {
        let _serial = serial();
        let (mut inv, mut st) = fresh();
        inv.register(PLAYER_PED_ID, h_ped_zero);
        assert_eq!(create(&mut inv, &mut st, &spec()), -2);
        assert!(SEEN.lock().unwrap().is_none());
        assert_eq!(st.counters, world_marker::Counters::default());
    }

    #[test]
    fn game_refusal_returns_minus_one_and_counts_failure() {
        let _serial = serial();
        let (mut inv, mut st) = fresh();
        inv.register(K_CREATE, h_create_refused);
        assert_eq!(create(&mut inv, &mut st, &spec()), -1);
        assert_eq!(st.counters.failed, 1);
        assert_eq!(st.counters.made, 0);
    }

    #[test]
    fn faulting_create_native_logs_the_fault_line_and_counts_failure() {
        let _serial = serial();
        let (mut inv, mut st) = fresh();
        inv.register(K_CREATE, h_create_fault);
        let (_, cursor) = crate::log::since(0);
        match guard_call(|| {
            assert_eq!(create(&mut inv, &mut st, &spec()), -1);
        }) {
            Ok(()) => {}
            Err(code) => panic!("fault escaped the invoker: {code:#x}"),
        }
        assert_eq!(st.counters.failed, 1);
        assert_eq!(st.counters.made, 0);
        let (lines, _) = crate::log::since(cursor);
        let wanted = "marker: the game faulted making type 0x0C5B4035 (caught); nothing was made";
        let hits: Vec<_> = lines.iter().filter(|(_, text)| text.contains(wanted)).collect();
        assert!(!hits.is_empty());
    }

    #[test]
    fn missing_game_native_is_treated_as_a_fault() {
        let _serial = serial();
        let mut st = EnvMarkerState::default();
        let mut bare = Invoker::new(None);
        bare.register(PLAYER_PED_ID, h_ped);
        assert_eq!(create(&mut bare, &mut st, &spec()), -1);
        assert_eq!(st.counters.failed, 1);
        let mut no_remove = Invoker::new(None);
        assert!(!remove(&mut no_remove, &mut st, 5));
    }

    #[test]
    fn remove_forwards_the_id_and_counts_removal() {
        let _serial = serial();
        let (mut inv, mut st) = fresh();
        assert!(remove(&mut inv, &mut st, 42));
        assert_eq!(*REMOVE_ARGS.lock().unwrap(), vec![42u64]);
        assert_eq!(st.counters.removed, 1);
    }
}
