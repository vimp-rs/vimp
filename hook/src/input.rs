use crate::api::VhPad;

pub const BLOCK_LAPSE_MS: u64 = 500;
pub const PAD_TRIGGER_THRESHOLD: u8 = 30;
pub const PAD_NAV: u16 = 0x0001 | 0x0002 | 0x0004 | 0x0008 | 0x1000 | 0x2000;
pub const PAD_SLOTS: usize = 4;
pub const PRESS_MS: u64 = 150;
pub const ESC_HIDE_MS: u64 = 150;
pub const VK_ESCAPE: i32 = 0x1B;

pub fn press_down(vk: i32, now: u64, press_vk: i32, press_until: u64) -> bool {
    vk > 0 && vk == press_vk && now < press_until
}

pub fn escape_hidden(vk: i32, now: u64, until: u64) -> bool {
    vk == VK_ESCAPE && now < until
}

pub const VK_GAMEPAD_A: u32 = 0xC3;
pub const VK_GAMEPAD_B: u32 = 0xC4;
pub const VK_GAMEPAD_X: u32 = 0xC5;
pub const VK_GAMEPAD_Y: u32 = 0xC6;
pub const VK_GAMEPAD_RIGHT_SHOULDER: u32 = 0xC7;
pub const VK_GAMEPAD_LEFT_SHOULDER: u32 = 0xC8;
pub const VK_GAMEPAD_LEFT_TRIGGER: u32 = 0xC9;
pub const VK_GAMEPAD_RIGHT_TRIGGER: u32 = 0xCA;
pub const VK_GAMEPAD_DPAD_UP: u32 = 0xCB;
pub const VK_GAMEPAD_DPAD_DOWN: u32 = 0xCC;
pub const VK_GAMEPAD_DPAD_LEFT: u32 = 0xCD;
pub const VK_GAMEPAD_DPAD_RIGHT: u32 = 0xCE;
pub const VK_GAMEPAD_MENU: u32 = 0xCF;
pub const VK_GAMEPAD_VIEW: u32 = 0xD0;
pub const VK_GAMEPAD_LEFT_THUMBSTICK_BUTTON: u32 = 0xD1;
pub const VK_GAMEPAD_RIGHT_THUMBSTICK_BUTTON: u32 = 0xD2;
pub const VK_GAMEPAD_LEFT_THUMBSTICK_UP: u32 = 0xD3;
pub const VK_GAMEPAD_LEFT_THUMBSTICK_DOWN: u32 = 0xD4;
pub const VK_GAMEPAD_LEFT_THUMBSTICK_RIGHT: u32 = 0xD5;
pub const VK_GAMEPAD_LEFT_THUMBSTICK_LEFT: u32 = 0xD6;
pub const VK_GAMEPAD_RIGHT_THUMBSTICK_UP: u32 = 0xD7;
pub const VK_GAMEPAD_RIGHT_THUMBSTICK_DOWN: u32 = 0xD8;
pub const VK_GAMEPAD_RIGHT_THUMBSTICK_RIGHT: u32 = 0xD9;
pub const VK_GAMEPAD_RIGHT_THUMBSTICK_LEFT: u32 = 0xDA;

pub const XINPUT_DPAD_UP: u16 = 0x0001;
pub const XINPUT_DPAD_DOWN: u16 = 0x0002;
pub const XINPUT_DPAD_LEFT: u16 = 0x0004;
pub const XINPUT_DPAD_RIGHT: u16 = 0x0008;
pub const XINPUT_START: u16 = 0x0010;
pub const XINPUT_BACK: u16 = 0x0020;
pub const XINPUT_LEFT_THUMB: u16 = 0x0040;
pub const XINPUT_RIGHT_THUMB: u16 = 0x0080;
pub const XINPUT_LEFT_SHOULDER: u16 = 0x0100;
pub const XINPUT_RIGHT_SHOULDER: u16 = 0x0200;
pub const XINPUT_A: u16 = 0x1000;
pub const XINPUT_B: u16 = 0x2000;
pub const XINPUT_X: u16 = 0x4000;
pub const XINPUT_Y: u16 = 0x8000;

const PAD_KEYS: &[(u32, u16)] = &[
    (VK_GAMEPAD_A, XINPUT_A),
    (VK_GAMEPAD_B, XINPUT_B),
    (VK_GAMEPAD_X, XINPUT_X),
    (VK_GAMEPAD_Y, XINPUT_Y),
    (VK_GAMEPAD_RIGHT_SHOULDER, XINPUT_RIGHT_SHOULDER),
    (VK_GAMEPAD_LEFT_SHOULDER, XINPUT_LEFT_SHOULDER),
    (VK_GAMEPAD_DPAD_UP, XINPUT_DPAD_UP),
    (VK_GAMEPAD_DPAD_DOWN, XINPUT_DPAD_DOWN),
    (VK_GAMEPAD_DPAD_LEFT, XINPUT_DPAD_LEFT),
    (VK_GAMEPAD_DPAD_RIGHT, XINPUT_DPAD_RIGHT),
    (VK_GAMEPAD_MENU, XINPUT_START),
    (VK_GAMEPAD_VIEW, XINPUT_BACK),
    (VK_GAMEPAD_LEFT_THUMBSTICK_BUTTON, XINPUT_LEFT_THUMB),
    (VK_GAMEPAD_RIGHT_THUMBSTICK_BUTTON, XINPUT_RIGHT_THUMB),
];

pub fn pad_key_down(vk: u32, pad: &VhPad, triggers: u8) -> bool {
    if vk == VK_GAMEPAD_LEFT_TRIGGER {
        return triggers & 1 != 0;
    }
    if vk == VK_GAMEPAD_RIGHT_TRIGGER {
        return triggers & 2 != 0;
    }
    PAD_KEYS
        .iter()
        .any(|&(key, bit)| key == vk && pad.buttons & bit != 0)
}

pub fn pad_trigger_bits(pad: &VhPad) -> u8 {
    let mut bits = 0;
    if pad.left_trigger > PAD_TRIGGER_THRESHOLD {
        bits |= 1;
    }
    if pad.right_trigger > PAD_TRIGGER_THRESHOLD {
        bits |= 2;
    }
    bits
}

pub fn merge_pad(merged: &mut VhPad, pad: &VhPad) {
    merged.buttons |= pad.buttons;
    if pad.left_trigger > merged.left_trigger {
        merged.left_trigger = pad.left_trigger;
    }
    if pad.right_trigger > merged.right_trigger {
        merged.right_trigger = pad.right_trigger;
    }
    stick_into(
        &mut merged.thumb_lx,
        &mut merged.thumb_ly,
        pad.thumb_lx,
        pad.thumb_ly,
    );
    stick_into(
        &mut merged.thumb_rx,
        &mut merged.thumb_ry,
        pad.thumb_rx,
        pad.thumb_ry,
    );
}

fn stick_into(x: &mut i16, y: &mut i16, nx: i16, ny: i16) {
    if (nx as i32).abs() + (ny as i32).abs() > (*x as i32).abs() + (*y as i32).abs() {
        *x = nx;
        *y = ny;
    }
}

#[derive(Debug)]
pub struct BlockState {
    active: std::sync::atomic::AtomicU32,
    since: std::sync::atomic::AtomicU64,
    next: std::sync::atomic::AtomicU32,
}

impl Default for BlockState {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockState {
    pub fn new() -> Self {
        BlockState {
            active: std::sync::atomic::AtomicU32::new(0),
            since: std::sync::atomic::AtomicU64::new(0),
            next: std::sync::atomic::AtomicU32::new(0),
        }
    }

    pub fn request(&self, what: u32) {
        self.next.fetch_or(what, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn end_frame(&self, now: u64) {
        let next = self.next.swap(0, std::sync::atomic::Ordering::Relaxed);
        self.active.store(next, std::sync::atomic::Ordering::Relaxed);
        self.since.store(now, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn blocked(&self, what: u32, now: u64) -> bool {
        let active = self.active.load(std::sync::atomic::Ordering::Relaxed);
        let since = self.since.load(std::sync::atomic::Ordering::Relaxed);
        active & what != 0 && now.wrapping_sub(since) < BLOCK_LAPSE_MS
    }
}

#[derive(Debug)]
pub struct PadPoller {
    state: [VhPad; PAD_SLOTS],
    on: [bool; PAD_SLOTS],
    retry: [u64; PAD_SLOTS],
    polled_at: Option<u64>,
    merged: VhPad,
    any: bool,
}

impl Default for PadPoller {
    fn default() -> Self {
        Self::new()
    }
}

impl PadPoller {
    pub fn new() -> Self {
        PadPoller {
            state: [VhPad::default(); PAD_SLOTS],
            on: [false; PAD_SLOTS],
            retry: [0; PAD_SLOTS],
            polled_at: None,
            merged: VhPad::default(),
            any: false,
        }
    }

    pub fn poll_with<F>(&mut self, now: u64, mut fetch: F)
    where
        F: FnMut(u32, &mut VhPad) -> bool,
    {
        if self.polled_at == Some(now) {
            return;
        }
        self.polled_at = Some(now);
        self.merged = VhPad::default();
        self.any = false;
        for slot in 0..PAD_SLOTS {
            if !self.on[slot] && now < self.retry[slot] {
                continue;
            }
            let mut pad = VhPad::default();
            let ok = fetch(slot as u32, &mut pad);
            self.on[slot] = ok;
            if !ok {
                self.retry[slot] = now.saturating_add(2000);
                continue;
            }
            self.state[slot] = pad;
            merge_pad(&mut self.merged, &pad);
            self.any = true;
        }
    }

    pub fn merged(&self) -> (VhPad, bool) {
        (self.merged, self.any)
    }

    pub fn triggers(&self) -> u8 {
        pad_trigger_bits(&self.merged)
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::api::VhPad;
    use crate::detour::RawDetour;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicI32, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, GetKeyboardLayout, GetKeyState, MapVirtualKeyW, ToUnicodeEx,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    const ERROR_SUCCESS: u32 = 0;
    const VK_MENU: i32 = 0x12;
    const VK_INSERT: u32 = 0x2D;
    const MAPVK_VK_TO_VSC: u32 = 0;

    const VK_CONTROL: i32 = 0x11;
    const VK_CAPITAL: i32 = 0x14;
    const VK_NUMLOCK: i32 = 0x90;
    const VK_SCROLL: i32 = 0x91;
    const KEYSTATE_DOWN: u8 = 0x80;
    const KEYSTATE_TOGGLED: u8 = 0x01;
    const TOUNICODE_NO_STATE_CHANGE: u32 = 0x4;
    const MODIFIER_KEYS: [i32; 10] = [0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B];

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputState {
        packet_number: u32,
        gamepad: VhPad,
    }

    type KeyFn = unsafe extern "system" fn(i32) -> i16;
    type PadFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

    static KEY_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    static PAD_ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    static HOOKS: OnceLock<Mutex<Vec<RawDetour>>> = OnceLock::new();
    static XINPUT: AtomicUsize = AtomicUsize::new(0);
    static PRESS_VK: AtomicI32 = AtomicI32::new(0);
    static PRESS_UNTIL: AtomicU64 = AtomicU64::new(0);
    static ESC_HIDE_UNTIL: AtomicU64 = AtomicU64::new(0);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn store_hook(hook: RawDetour) {
        HOOKS
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .unwrap()
            .push(hook);
    }

    unsafe extern "system" fn hk_key(vk: i32) -> i16 {
        let now = GetTickCount64();
        if press_down(
            vk,
            now,
            PRESS_VK.load(Ordering::Relaxed),
            PRESS_UNTIL.load(Ordering::Relaxed),
        ) {
            return 0x8000u16 as i16;
        }
        if escape_hidden(vk, now, ESC_HIDE_UNTIL.load(Ordering::Relaxed)) {
            return 0;
        }
        let app = crate::session::app();
        if app.block.blocked(crate::api::VH_BLOCK_KEYBOARD, now) {
            return 0;
        }
        let original = KEY_ORIGINAL.load(Ordering::Acquire) as *const c_void;
        if original.is_null() {
            return 0;
        }
        let f: KeyFn = std::mem::transmute(original);
        f(vk)
    }

    pub fn press(vk: i32, ms: u64) -> bool {
        if KEY_ORIGINAL.load(Ordering::Acquire).is_null() {
            return false;
        }
        PRESS_VK.store(vk, Ordering::Relaxed);
        PRESS_UNTIL.store(unsafe { GetTickCount64() }.wrapping_add(ms), Ordering::Relaxed);
        true
    }

    pub fn block_pause() {
        let until = unsafe { GetTickCount64() }.wrapping_add(crate::input::ESC_HIDE_MS);
        ESC_HIDE_UNTIL.store(until, Ordering::Relaxed);
    }

    pub fn escape_hide_until() -> u64 {
        ESC_HIDE_UNTIL.load(Ordering::Relaxed)
    }

    unsafe extern "system" fn hk_pad(slot: u32, state: *mut XInputState) -> u32 {
        let original = PAD_ORIGINAL.load(Ordering::Acquire) as *const c_void;
        if original.is_null() {
            return 1;
        }
        let f: PadFn = std::mem::transmute(original);
        let result = f(slot, state);
        if result == ERROR_SUCCESS
            && !state.is_null()
            && crate::session::app()
                .block
                .blocked(crate::api::VH_BLOCK_PAD_NAV, GetTickCount64())
        {
            (*state).gamepad.buttons &= !PAD_NAV;
        }
        result
    }

    pub fn start() {
        if KEY_ORIGINAL.load(Ordering::Acquire).is_null() {
            let module = unsafe { GetModuleHandleW(wide("user32.dll").as_ptr()) };
            if !module.is_null() {
                let target = unsafe { GetProcAddress(module, c"GetAsyncKeyState".as_ptr().cast()) };
                if let Some(target) = target {
                    let detour = hk_key as *const u8;
                    if let Ok(mut hook) = unsafe { RawDetour::new(target as *const u8, detour) } {
                        KEY_ORIGINAL.store(hook.trampoline() as *mut c_void, Ordering::Release);
                        if hook.enable().is_ok() {
                            store_hook(hook);
                        } else {
                            KEY_ORIGINAL.store(std::ptr::null_mut(), Ordering::Release);
                        }
                    }
                }
            }
        }
        if PAD_ORIGINAL.load(Ordering::Acquire).is_null() {
            let mut module = unsafe { GetModuleHandleW(wide("xinput1_4.dll").as_ptr()) };
            if module.is_null() {
                module = unsafe { LoadLibraryW(wide("xinput1_4.dll").as_ptr()) };
            }
            if !module.is_null() {
                XINPUT.store(module as usize, Ordering::Release);
                let target = unsafe { GetProcAddress(module, c"XInputGetState".as_ptr().cast()) };
                if let Some(target) = target {
                    let detour = hk_pad as *const u8;
                    if let Ok(mut hook) = unsafe { RawDetour::new(target as *const u8, detour) } {
                        PAD_ORIGINAL.store(hook.trampoline() as *mut c_void, Ordering::Release);
                        if hook.enable().is_ok() {
                            store_hook(hook);
                        } else {
                            PAD_ORIGINAL.store(std::ptr::null_mut(), Ordering::Release);
                        }
                    }
                }
            }
        }
    }

    pub fn raw_key_state(vk: i32) -> i16 {
        let original = KEY_ORIGINAL.load(Ordering::Acquire) as *const c_void;
        if !original.is_null() {
            let f: KeyFn = unsafe { std::mem::transmute(original) };
            unsafe { f(vk) }
        } else {
            unsafe { GetAsyncKeyState(vk) }
        }
    }

    pub fn game_focused() -> bool {
        game_has_focus()
    }

    fn key_down_raw(vk: i32) -> bool {
        raw_key_state(vk) < 0
    }

    fn game_has_focus() -> bool {
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_null() {
            return false;
        }
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(fg, &mut pid);
            pid == GetCurrentProcessId()
        }
    }

    fn xinput_fetch(slot: u32, pad: &mut VhPad) -> bool {
        let original = PAD_ORIGINAL.load(Ordering::Acquire);
        if original.is_null() {
            return false;
        }
        let f: PadFn = unsafe { std::mem::transmute(original as *const c_void) };
        let mut state = XInputState::default();
        let result = unsafe { f(slot, &mut state) };
        if result == ERROR_SUCCESS {
            *pad = state.gamepad;
            true
        } else {
            false
        }
    }

    pub fn poll_pads(poller: &mut PadPoller) {
        poller.poll_with(unsafe { GetTickCount64() }, xinput_fetch);
    }

    pub fn end_frame(block: &BlockState) {
        block.end_frame(unsafe { GetTickCount64() });
    }

    pub fn ctrl_down() -> bool {
        raw_key_state(VK_CONTROL) < 0 || raw_key_state(0xA2) < 0 || raw_key_state(0xA3) < 0
    }

    pub fn shift_down() -> bool {
        raw_key_state(0x10) < 0 || raw_key_state(0xA0) < 0 || raw_key_state(0xA1) < 0
    }

    fn keyboard_state() -> [u8; 256] {
        let mut state = [0u8; 256];
        for vk in MODIFIER_KEYS {
            if raw_key_state(vk) < 0 {
                state[vk as usize] |= KEYSTATE_DOWN;
            }
        }
        for vk in [VK_CAPITAL, VK_NUMLOCK, VK_SCROLL] {
            if unsafe { GetKeyState(vk) } & i16::from(KEYSTATE_TOGGLED) != 0 {
                state[vk as usize] |= KEYSTATE_TOGGLED;
            }
        }
        state
    }

    pub fn key_text(vk: u32, scan: u8) -> String {
        let state = keyboard_state();
        let layout = unsafe { GetKeyboardLayout(0) };
        let mut buf = [0u16; 8];
        let written = unsafe {
            ToUnicodeEx(
                vk,
                u32::from(scan),
                state.as_ptr(),
                buf.as_mut_ptr(),
                buf.len() as i32,
                TOUNICODE_NO_STATE_CHANGE,
                layout,
            )
        };
        if written > 0 {
            String::from_utf16_lossy(&buf[..written as usize])
        } else {
            String::new()
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct KeyEdge {
        pub vk: u32,
        pub scan: u8,
        pub alt: bool,
        pub down: bool,
    }

    pub fn poll_edges(was_down: &mut [u8; 256], poller: &mut PadPoller) -> (Vec<KeyEdge>, bool) {
        let focus = game_has_focus();
        let alt = key_down_raw(VK_MENU);
        poll_pads(poller);
        let (merged, _) = poller.merged();
        let pad = if focus { merged } else { VhPad::default() };
        let triggers = if focus { poller.triggers() } else { 0 };
        let mut edges = Vec::new();
        let mut reload = false;
        for vk in 1u32..255 {
            let down = if (VK_GAMEPAD_A..=VK_GAMEPAD_RIGHT_THUMBSTICK_LEFT).contains(&vk) {
                pad_key_down(vk, &pad, triggers)
            } else {
                focus && key_down_raw(vk as i32)
            };
            if down == (was_down[vk as usize] != 0) {
                continue;
            }
            was_down[vk as usize] = down as u8;
            if vk == VK_INSERT {
                if down {
                    reload = true;
                }
                continue;
            }
            let scan = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) } as u8;
            edges.push(KeyEdge {
                vk,
                scan,
                alt,
                down,
            });
        }
        (edges, reload)
    }
}

#[cfg(windows)]
pub use windows::{
    block_pause, ctrl_down, end_frame, escape_hide_until, game_focused, key_text, poll_edges, poll_pads,
    press, raw_key_state, shift_down, start, KeyEdge,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_press_and_escape_hide_match_windows() {
        assert!(press_down(0x26, 100, 0x26, 250));
        assert!(!press_down(0x26, 250, 0x26, 250));
        assert!(!press_down(0x27, 100, 0x26, 250));
        assert!(!press_down(0, 100, 0, 250));
        assert!(escape_hidden(0x1B, 149, 300));
        assert!(!escape_hidden(0x1B, 300, 300));
        assert!(!escape_hidden(0x26, 100, 300));
    }

    #[test]
    fn block_state_lapses_after_ticks_stop() {
        let block = BlockState::new();
        block.request(crate::api::VH_BLOCK_KEYBOARD | crate::api::VH_BLOCK_PAD_NAV);
        block.end_frame(1000);
        assert!(block.blocked(crate::api::VH_BLOCK_KEYBOARD, 1000));
        assert!(block.blocked(crate::api::VH_BLOCK_PAD_NAV, 1499));
        assert!(!block.blocked(crate::api::VH_BLOCK_KEYBOARD, 1500));
        block.end_frame(2000);
        assert!(!block.blocked(crate::api::VH_BLOCK_KEYBOARD, 2001));
    }

    #[test]
    fn pad_merge_ors_buttons_takes_max_triggers_and_furthest_stick() {
        let a = VhPad {
            buttons: XINPUT_A | XINPUT_DPAD_UP,
            left_trigger: 10,
            right_trigger: 40,
            thumb_lx: 3000,
            thumb_ly: -1000,
            thumb_rx: -500,
            thumb_ry: 0,
        };
        let b = VhPad {
            buttons: XINPUT_B | XINPUT_DPAD_UP,
            left_trigger: 50,
            right_trigger: 5,
            thumb_lx: 1000,
            thumb_ly: 1000,
            thumb_rx: -3000,
            thumb_ry: 200,
        };
        let mut merged = VhPad::default();
        merge_pad(&mut merged, &a);
        merge_pad(&mut merged, &b);
        assert_eq!(merged.buttons, XINPUT_A | XINPUT_B | XINPUT_DPAD_UP);
        assert_eq!(merged.left_trigger, 50);
        assert_eq!(merged.right_trigger, 40);
        assert_eq!((merged.thumb_lx, merged.thumb_ly), (3000, -1000));
        assert_eq!((merged.thumb_rx, merged.thumb_ry), (-3000, 200));
        assert_eq!(pad_trigger_bits(&merged), 3);
    }

    #[test]
    fn pad_poller_retries_missing_slots_for_two_seconds() {
        let mut poller = PadPoller::new();
        let calls = std::cell::Cell::new(0u32);
        let fetch = |slot: u32, pad: &mut VhPad| {
            calls.set(calls.get() + 1);
            if slot == 1 {
                pad.buttons = XINPUT_A;
                true
            } else {
                false
            }
        };
        poller.poll_with(0, fetch);
        assert_eq!(calls.get(), 4);
        let (merged, any) = poller.merged();
        assert!(any);
        assert_eq!(merged.buttons, XINPUT_A);
        poller.poll_with(0, fetch);
        assert_eq!(calls.get(), 4);
        poller.poll_with(500, fetch);
        assert_eq!(calls.get(), 5);
        poller.poll_with(600, fetch);
        assert_eq!(calls.get(), 6);
        poller.poll_with(2000, fetch);
        assert_eq!(calls.get(), 10);
    }

    #[test]
    fn pad_keys_map_to_xinput_masks_and_triggers() {
        let pad = VhPad {
            buttons: XINPUT_DPAD_LEFT | XINPUT_A,
            ..VhPad::default()
        };
        assert!(pad_key_down(VK_GAMEPAD_DPAD_LEFT, &pad, 0));
        assert!(pad_key_down(VK_GAMEPAD_A, &pad, 0));
        assert!(!pad_key_down(VK_GAMEPAD_B, &pad, 0));
        assert!(!pad_key_down(VK_GAMEPAD_LEFT_TRIGGER, &pad, 2));
        assert!(pad_key_down(VK_GAMEPAD_LEFT_TRIGGER, &pad, 1));
        assert!(pad_key_down(VK_GAMEPAD_RIGHT_TRIGGER, &pad, 2));
        assert!(!pad_key_down(VK_GAMEPAD_LEFT_THUMBSTICK_LEFT, &pad, 3));
    }
}
