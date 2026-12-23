#![allow(non_snake_case)]
#![allow(clippy::missing_safety_doc)]

use crate::api::{KeyboardHandler, ScriptMain, VhPad};
#[cfg(windows)]
use crate::api::{Object, Ped, Vector3, Vehicle};
use crate::session;
#[cfg(windows)]
use crate::spawn;
use std::ffi::{c_char, c_void, CStr};

unsafe fn text_from(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        None
    } else {
        Some(String::from_utf8_lossy(CStr::from_ptr(ptr).to_bytes()).into_owned())
    }
}

#[no_mangle]
pub unsafe extern "system" fn scriptRegister(module: *mut c_void, main: ScriptMain) {
    session::register_script(module as usize, main);
}

#[no_mangle]
pub unsafe extern "system" fn scriptUnregister(module: *mut c_void) {
    session::unregister_script(module as usize);
}

#[no_mangle]
pub unsafe extern "system" fn scriptWait(ms: u32) {
    session::script_wait(ms);
}

#[no_mangle]
pub unsafe extern "system" fn nativeInit(id: u64) {
    session::native_init(id);
}

#[no_mangle]
pub unsafe extern "system" fn nativePush64(cell: u64) {
    session::native_push64(cell);
}

#[no_mangle]
pub unsafe extern "system" fn nativeCall() -> *mut u64 {
    session::native_call()
}

#[no_mangle]
pub unsafe extern "system" fn nativeExists(id: u64) -> i32 {
    session::native_exists(id)
}

#[no_mangle]
pub unsafe extern "system" fn keyboardHandlerRegister(handler: KeyboardHandler) {
    session::keyboard_register(handler);
}

#[no_mangle]
pub unsafe extern "system" fn keyboardHandlerUnregister(handler: KeyboardHandler) {
    session::keyboard_unregister(handler);
}

#[no_mangle]
pub unsafe extern "system" fn blockGameInput(what: u32) {
    session::block_game_input(what);
}

#[no_mangle]
pub unsafe extern "system" fn getPadState(out: *mut VhPad) -> i32 {
    unsafe { session::get_pad_state(out) }
}

#[no_mangle]
pub unsafe extern "system" fn drawRect(x: f32, y: f32, w: f32, h: f32, rgba: u32) {
    session::draw_rect(x, y, w, h, rgba);
}

#[no_mangle]
pub unsafe extern "system" fn drawText(
    utf8: *const c_char,
    x: f32,
    y: f32,
    size: f32,
    rgba: u32,
    align: i32,
) {
    if let Some(text) = text_from(utf8) {
        session::draw_text(&text, x, y, size, rgba, align);
    }
}

#[no_mangle]
pub unsafe extern "system" fn createTexture(utf8: *const c_char) -> i32 {
    match text_from(utf8) {
        Some(text) => session::create_texture(&text),
        None => -1,
    }
}

#[no_mangle]
pub unsafe extern "system" fn drawImage(
    texture: i32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    opacity: f32,
) {
    session::draw_image(texture, x, y, w, h, opacity);
}

#[no_mangle]
pub unsafe extern "system" fn showNotification(utf8: *const c_char) {
    if let Some(text) = text_from(utf8) {
        session::show_notification(&text);
    }
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn spawnObject(modelKey: u64, pos: Vector3, out: *mut Object) -> i32 {
    i32::from(spawn::spawn_object(modelKey, pos, out))
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn spawnVehicle(
    modelKey: u64,
    pos: Vector3,
    heading: f32,
    out: *mut Vehicle,
) -> i32 {
    i32::from(spawn::spawn_vehicle(modelKey, pos, heading, out))
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn spawnPed(
    modelKey: u64,
    pos: Vector3,
    heading: f32,
    out: *mut Ped,
) -> i32 {
    i32::from(spawn::spawn_ped(modelKey, pos, heading, out))
}

#[no_mangle]
pub unsafe extern "system" fn getGameVersion() -> u32 {
    session::game_version()
}

#[no_mangle]
pub unsafe extern "system" fn getHookVersion() -> u32 {
    session::hook_version()
}

#[no_mangle]
pub unsafe extern "system" fn logLine(utf8: *const c_char) {
    if let Some(text) = text_from(utf8) {
        session::log_line(&text);
    }
}

#[no_mangle]
pub unsafe extern "system" fn getGameBase() -> *mut c_void {
    session::game_base()
}
