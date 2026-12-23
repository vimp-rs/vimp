pub const HOOK_VERSION: u32 = 0x000302;
pub const KNOWN_BUILD: u32 = 1_794_606_036;

pub const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
pub const GET_FRAME_COUNT: u64 = 0x030E_FF3E_8820_56A7;
pub const GET_ID_OF_THIS_THREAD: u64 = 0x9410_969F_AAAD_A3CB;

pub const VH_BLOCK_KEYBOARD: u32 = 1;
pub const VH_BLOCK_PAD_NAV: u32 = 2;

pub const MAX_NATIVE_ARGS: usize = 32;
pub const NATIVE_RET_CELLS: usize = 16;

pub type ScriptMain = unsafe extern "C" fn();
pub type KeyboardHandler = unsafe extern "C" fn(u32, u16, u8, i32, i32, i32, i32);

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entity {
    pub a: u64,
    pub b: u64,
}

impl Entity {
    pub fn valid(&self) -> bool {
        self.a != 0 || self.b != 0
    }
}

pub type Ped = Entity;
pub type Vehicle = Entity;
pub type Object = Entity;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub _w: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VhPad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

const _: () = assert!(std::mem::size_of::<Entity>() == 16);
const _: () = assert!(std::mem::size_of::<Vector3>() == 16);
const _: () = assert!(std::mem::size_of::<VhPad>() == 12);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdk_layouts_match_vicehook_headers() {
        assert_eq!(std::mem::size_of::<Entity>(), 16);
        assert_eq!(std::mem::size_of::<Vector3>(), 16);
        assert_eq!(std::mem::size_of::<VhPad>(), 12);
        assert!(!Entity::default().valid());
        assert!(Entity { a: 0, b: 1 }.valid());
        assert_eq!(HOOK_VERSION, 0x000302);
        assert_eq!(KNOWN_BUILD, 1_794_606_036);
    }
}
