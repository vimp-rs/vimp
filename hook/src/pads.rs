use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_READWRITE};

pub const ALL: i32 = -2;
pub const NONE: i32 = -1;
pub const ERROR_DEVICE_NOT_CONNECTED: u32 = 1168;
const GET_STATE_ORDINAL: u16 = 2;
const SET_STATE_ORDINAL: u16 = 3;
const REPORT_AFTER_MS: u64 = 60_000;

type XInputFn = unsafe extern "system" fn(u32, *mut c_void) -> u32;

static CHOICE: AtomicI32 = AtomicI32::new(ALL);
static CALLS: AtomicU32 = AtomicU32::new(0);
static GET_REAL: AtomicUsize = AtomicUsize::new(0);
static SET_REAL: AtomicUsize = AtomicUsize::new(0);
static GET_SLOT: AtomicUsize = AtomicUsize::new(0);
static SET_SLOT: AtomicUsize = AtomicUsize::new(0);
static REPORT_SINCE: AtomicU64 = AtomicU64::new(0);
static REPORT_SAID: AtomicBool = AtomicBool::new(false);

pub fn parse(text: &str, choice: &mut i32) -> bool {
    let mut cleaned = String::new();
    for c in text.chars() {
        if c == ' ' || c == '\t' {
            continue;
        }
        cleaned.push(c.to_ascii_lowercase());
    }
    if cleaned.is_empty() || cleaned == "all" || cleaned == "any" {
        *choice = ALL;
    } else if cleaned == "none" || cleaned == "0" || cleaned == "off" || cleaned == "mnk" || cleaned == "keyboard" {
        *choice = NONE;
    } else if cleaned.len() == 1 && ('1'..='4').contains(&cleaned.chars().next().unwrap()) {
        *choice = cleaned.as_bytes()[0] as i32 - '1' as i32;
    } else {
        return false;
    }
    true
}

pub fn route(choice: i32, slot: u32) -> i32 {
    if choice == ALL {
        slot as i32
    } else if choice >= 0 && slot == 0 {
        choice
    } else {
        -1
    }
}

fn read_u16(image: &[u8], at: usize) -> Option<u16> {
    let bytes = image.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(image: &[u8], at: usize) -> Option<u32> {
    let bytes = image.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_u64(image: &[u8], at: usize) -> Option<u64> {
    let bytes = image.get(at..at.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

fn c_string(image: &[u8], at: usize, limit: usize) -> Option<&[u8]> {
    if at >= limit || limit > image.len() {
        return None;
    }
    let end = image.get(at..limit)?.iter().position(|&b| b == 0)? + at;
    image.get(at..end)
}

pub fn import_slot(image: &[u8], dll: &str, func: &str, ordinal: u16) -> Option<usize> {
    const OPTIONAL_IMAGE_SIZE: usize = 56;
    const OPTIONAL_DIR_COUNT: usize = 108;
    const OPTIONAL_DIRS: usize = 112;
    const IMPORT_DIRECTORY: usize = 1;
    if image.len() < 0x40 || !image.starts_with(b"MZ") {
        return None;
    }
    let nt = read_u32(image, 0x3C)? as usize;
    if !image.get(nt..nt.checked_add(24)?)?.starts_with(b"PE\0\0") {
        return None;
    }
    let opt = nt + 24;
    if read_u16(image, opt)? != 0x20B {
        return None;
    }
    let size = read_u32(image, opt + OPTIONAL_IMAGE_SIZE)? as usize;
    if size == 0 || size > image.len() {
        return None;
    }
    let dirs = read_u32(image, opt + OPTIONAL_DIR_COUNT)? as usize;
    if dirs <= IMPORT_DIRECTORY {
        return None;
    }
    let at = read_u32(image, opt + OPTIONAL_DIRS + IMPORT_DIRECTORY * 8)? as usize;
    if at == 0 || at >= size {
        return None;
    }
    let mut descriptor = at;
    loop {
        if descriptor.checked_add(20)? > size {
            return None;
        }
        let name_rva = read_u32(image, descriptor + 12)? as usize;
        if name_rva == 0 || name_rva >= size {
            break;
        }
        if let Some(name) = c_string(image, name_rva, size) {
            let matches_dll = name.len() >= dll.len() && name[..dll.len()].eq_ignore_ascii_case(dll.as_bytes());
            if matches_dll {
                let original = read_u32(image, descriptor)? as usize;
                let first = read_u32(image, descriptor + 16)? as usize;
                let names = if original != 0 { original } else { first };
                if names != 0 && names < size && first < size {
                    let mut i = 0usize;
                    while let Some(entry) = i.checked_mul(8).and_then(|offset| names.checked_add(offset)) {
                        if entry.checked_add(8).is_none_or(|end| end > size) {
                            break;
                        }
                        let Some(value) = read_u64(image, entry) else { break };
                        if value == 0 {
                            break;
                        }
                        let matched = if value >> 63 != 0 {
                            ordinal != 0 && (value & 0xFFFF) == ordinal as u64
                        } else if value < size as u64 {
                            let rva = value as usize;
                            rva.checked_add(2)
                                .and_then(|name_at| c_string(image, name_at, size))
                                .is_some_and(|name| name == func.as_bytes())
                        } else {
                            false
                        };
                        if matched {
                            let slot = first.checked_add(i.checked_mul(8)?)?;
                            if slot.checked_add(8).is_none_or(|end| end > size) {
                                return None;
                            }
                            return Some(slot);
                        }
                        i += 1;
                    }
                }
            }
        }
        descriptor = descriptor.checked_add(20)?;
    }
    None
}

fn pass(real: usize, slot: u32, data: *mut c_void) -> u32 {
    CALLS.fetch_add(1, Ordering::Relaxed);
    let to = route(CHOICE.load(Ordering::Relaxed), slot);
    if to < 0 || real == 0 {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let real: XInputFn = unsafe { std::mem::transmute::<usize, XInputFn>(real) };
    unsafe { real(to as u32, data) }
}

unsafe extern "system" fn get_state(slot: u32, state: *mut c_void) -> u32 {
    pass(GET_REAL.load(Ordering::Relaxed), slot, state)
}

unsafe extern "system" fn set_state(slot: u32, vibration: *mut c_void) -> u32 {
    pass(SET_REAL.load(Ordering::Relaxed), slot, vibration)
}

fn write_slot(slot: usize, value: usize) -> bool {
    if slot == 0 {
        return false;
    }
    let mut old = 0u32;
    let ok = unsafe { VirtualProtect(slot as *const c_void, std::mem::size_of::<usize>(), PAGE_READWRITE, &mut old) };
    if ok == 0 {
        return false;
    }
    unsafe { (slot as *mut usize).write_unaligned(value) };
    unsafe { VirtualProtect(slot as *const c_void, std::mem::size_of::<usize>(), old, &mut old) };
    true
}

pub fn restore() {
    let get = GET_SLOT.swap(0, Ordering::AcqRel);
    if get != 0 {
        write_slot(get, GET_REAL.load(Ordering::Acquire));
    }
    let set = SET_SLOT.swap(0, Ordering::AcqRel);
    if set != 0 {
        write_slot(set, SET_REAL.load(Ordering::Acquire));
    }
    GET_REAL.store(0, Ordering::Relaxed);
    SET_REAL.store(0, Ordering::Relaxed);
    CHOICE.store(ALL, Ordering::Relaxed);
}

pub unsafe fn install(base: *mut u8, len: usize, choice: i32) -> String {
    restore();
    if choice == ALL {
        return "off: pad is empty or all: every controller, nothing changed".to_string();
    }
    CHOICE.store(choice, Ordering::Relaxed);
    REPORT_SINCE.store(0, Ordering::Relaxed);
    REPORT_SAID.store(false, Ordering::Relaxed);
    let (get, set) = {
        let image = unsafe { std::slice::from_raw_parts(base, len) };
        let get = import_slot(image, "xinput", "XInputGetState", 0)
            .or_else(|| import_slot(image, "xinput1_", "XInputGetState", GET_STATE_ORDINAL));
        let set = import_slot(image, "xinput", "XInputSetState", 0)
            .or_else(|| import_slot(image, "xinput1_", "XInputSetState", SET_STATE_ORDINAL));
        (get, set)
    };
    let base_addr = base as usize;
    let mut done: Vec<&'static str> = Vec::new();
    if let Some(offset) = get {
        let slot = base_addr.wrapping_add(offset);
        let real = unsafe { (slot as *const usize).read_unaligned() };
        GET_REAL.store(real, Ordering::Release);
        GET_SLOT.store(slot, Ordering::Release);
        if write_slot(slot, get_state as *const () as usize) {
            done.push("XInputGetState");
        } else {
            GET_SLOT.store(0, Ordering::Release);
            GET_REAL.store(0, Ordering::Release);
        }
    }
    if let Some(offset) = set {
        let slot = base_addr.wrapping_add(offset);
        let real = unsafe { (slot as *const usize).read_unaligned() };
        SET_REAL.store(real, Ordering::Release);
        SET_SLOT.store(slot, Ordering::Release);
        if write_slot(slot, set_state as *const () as usize) {
            done.push("XInputSetState");
        } else {
            SET_SLOT.store(0, Ordering::Release);
            SET_REAL.store(0, Ordering::Release);
        }
    }
    if GET_SLOT.load(Ordering::Acquire) == 0 {
        restore();
        return "off: the game's XInputGetState import was not found; every controller still works".to_string();
    }
    let what = if choice == NONE {
        "no controllers".to_string()
    } else {
        format!("only controller {}", choice + 1)
    };
    format!("on ({what}; filtered: {})", done.join(", "))
}

pub fn main_module() -> Option<(*mut u8, usize)> {
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };
    if module.is_null() {
        return None;
    }
    let base = module as *mut u8;
    let head = unsafe { std::slice::from_raw_parts(base, 0x40) };
    if !head.starts_with(b"MZ") {
        return None;
    }
    let nt = u32::from_le_bytes([head[0x3C], head[0x3D], head[0x3E], head[0x3F]]) as usize;
    let sig = unsafe { std::slice::from_raw_parts(base.add(nt), 24) };
    if !sig.starts_with(b"PE\0\0") {
        return None;
    }
    let opt = unsafe { std::slice::from_raw_parts(base.add(nt + 24), 60) };
    let size = u32::from_le_bytes([opt[56], opt[57], opt[58], opt[59]]) as usize;
    if size == 0 {
        return None;
    }
    Some((base, size))
}

pub fn install_current(choice: i32) -> String {
    match main_module() {
        Some((base, size)) => unsafe { install(base, size, choice) },
        None => {
            restore();
            "off: the game module was not found; every controller still works".to_string()
        }
    }
}

pub fn calls() -> u32 {
    CALLS.load(Ordering::Relaxed)
}

pub fn minute_report(now: u64) -> Option<String> {
    if GET_SLOT.load(Ordering::Acquire) == 0 || REPORT_SAID.load(Ordering::Relaxed) {
        return None;
    }
    let since = REPORT_SINCE.load(Ordering::Relaxed);
    if since == 0 {
        REPORT_SINCE.store(now, Ordering::Relaxed);
        return None;
    }
    if now.saturating_sub(since) < REPORT_AFTER_MS {
        return None;
    }
    REPORT_SAID.store(true, Ordering::Relaxed);
    let count = CALLS.load(Ordering::Relaxed);
    Some(if count != 0 {
        format!("pads: the game made {count} XInput calls through the filter in the last minute")
    } else {
        "pads: the game made 0 XInput calls through the filter in the last minute: it is not reading controllers this way".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u16(image: &mut [u8], at: usize, value: u16) {
        image[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u32(image: &mut [u8], at: usize, value: u32) {
        image[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u64(image: &mut [u8], at: usize, value: u64) {
        image[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn put_name(image: &mut [u8], at: usize, name: &str) {
        image[at..at + name.len()].copy_from_slice(name.as_bytes());
        image[at + name.len()] = 0;
    }

    fn put_thunk_name(image: &mut [u8], at: usize, name: &str) {
        put_u16(image, at, 0);
        put_name(image, at + 2, name);
    }

    fn put_descriptor(image: &mut [u8], at: usize, original: u32, name: u32, first: u32) {
        put_u32(image, at, original);
        put_u32(image, at + 12, name);
        put_u32(image, at + 16, first);
    }

    fn synthetic_image() -> Vec<u8> {
        let mut image = vec![0u8; 0x1000];
        image[0..2].copy_from_slice(b"MZ");
        put_u32(&mut image, 0x3C, 0x80);
        image[0x80..0x84].copy_from_slice(b"PE\0\0");
        let opt = 0x98;
        put_u16(&mut image, opt, 0x20B);
        put_u32(&mut image, opt + 56, 0x1000);
        put_u32(&mut image, opt + 108, 16);
        put_u32(&mut image, opt + 112 + 8, 0x200);
        put_descriptor(&mut image, 0x200, 0x300, 0x400, 0x500);
        put_descriptor(&mut image, 0x214, 0x340, 0x410, 0x520);
        put_name(&mut image, 0x400, "KERNEL32.dll");
        put_name(&mut image, 0x410, "XINPUT1_4.dll");
        put_u64(&mut image, 0x300, 0x600);
        put_thunk_name(&mut image, 0x600, "GetModuleHandleW");
        put_u64(&mut image, 0x340, 0x640);
        put_u64(&mut image, 0x348, 0x8000_0000_0000_0002);
        put_u64(&mut image, 0x350, 0x680);
        put_thunk_name(&mut image, 0x640, "XInputGetState");
        put_thunk_name(&mut image, 0x680, "XInputSetState");
        image
    }

    #[test]
    fn parse_and_route_follow_the_pad_setting_rules() {
        let mut choice = 99;
        assert!(parse("", &mut choice) && choice == ALL);
        assert!(parse("  Any ", &mut choice) && choice == ALL);
        assert!(parse(" None ", &mut choice) && choice == NONE);
        assert!(parse("0", &mut choice) && choice == NONE);
        assert!(parse("OFF", &mut choice) && choice == NONE);
        assert!(parse("mnk", &mut choice) && choice == NONE);
        assert!(parse("Keyboard", &mut choice) && choice == NONE);
        assert!(parse("2", &mut choice) && choice == 1);
        assert!(parse("\t4 ", &mut choice) && choice == 3);
        assert!(!parse("5", &mut choice));
        assert!(!parse("both", &mut choice));
        assert!(!parse("12", &mut choice));
        assert_eq!(route(ALL, 3), 3);
        assert_eq!(route(ALL, 0), 0);
        assert_eq!(route(NONE, 0), -1);
        assert_eq!(route(1, 0), 1);
        assert_eq!(route(1, 1), -1);
        assert_eq!(route(3, 2), -1);
    }

    #[test]
    fn import_slots_match_names_ordinals_and_dll_prefixes() {
        let image = synthetic_image();
        assert_eq!(import_slot(&image, "KERNEL32", "GetModuleHandleW", 0), Some(0x500));
        assert_eq!(import_slot(&image, "xinput1_", "XInputGetState", 2), Some(0x520));
        assert_eq!(import_slot(&image, "xinput1_", "SomeOtherFunction", 2), Some(0x528));
        assert_eq!(import_slot(&image, "xinput1_", "SomeOtherFunction", 9), None);
        assert_eq!(import_slot(&image, "xinput", "XInputGetState", 0), Some(0x520));
        assert_eq!(import_slot(&image, "xinput1_", "XInputSetState", 3), Some(0x530));
        assert_eq!(import_slot(&image, "xinput", "NoSuchFunction", 0), None);
        assert_eq!(import_slot(&image, "nosuchdll", "XInputGetState", 2), None);
        assert_eq!(import_slot(&image, "xinput1_", "XInputGetState", 9), Some(0x520));
        assert_eq!(import_slot(&image[..0x20], "KERNEL32", "GetModuleHandleW", 0), None);
        let mut oversized = synthetic_image();
        put_u32(&mut oversized, 0x98 + 56, 0x2000);
        assert_eq!(import_slot(&oversized, "KERNEL32", "GetModuleHandleW", 0), None);
        let mut by_name_only = synthetic_image();
        put_u32(&mut by_name_only, 0x98 + 108, 1);
        assert_eq!(import_slot(&by_name_only, "KERNEL32", "GetModuleHandleW", 0), None);
        let mut zero_original = synthetic_image();
        put_u32(&mut zero_original, 0x200, 0);
        put_u64(&mut zero_original, 0x500, 0x600);
        assert_eq!(import_slot(&zero_original, "KERNEL32", "GetModuleHandleW", 0), Some(0x500));
    }

    unsafe extern "system" fn fake_get(slot: u32, data: *mut c_void) -> u32 {
        let out = unsafe { &mut *(data as *mut u32) };
        *out = 10_000 + slot;
        slot + 100
    }

    unsafe extern "system" fn fake_set(slot: u32, data: *mut c_void) -> u32 {
        let out = unsafe { &mut *(data as *mut u32) };
        *out = 20_000 + slot;
        slot + 200
    }

    #[test]
    fn install_filters_route_calls_restores_imports_and_reports_minutes() {
        let mut image = synthetic_image();
        let kernel_slot = 0x500;
        put_u64(&mut image, 0x520, fake_get as *const () as usize as u64);
        put_u64(&mut image, 0x530, fake_set as *const () as usize as u64);
        let real_get = fake_get as *const () as usize;
        let real_set = fake_set as *const () as usize;
        let base = image.as_mut_ptr();
        let len = image.len();
        let slot_get = base as usize + 0x520;
        let slot_set = base as usize + 0x530;
        let read = |addr: usize| unsafe { (addr as *const usize).read_unaligned() };
        let kernel_before = read(base as usize + kernel_slot);

        let off = unsafe { install(base, len, ALL) };
        assert!(off.starts_with("off:"), "{off}");
        assert_eq!(read(slot_get), real_get);
        assert_eq!(read(slot_set), real_set);

        let none = unsafe { install(base, len, NONE) };
        assert_eq!(none, "on (no controllers; filtered: XInputGetState, XInputSetState)");
        let patched_get = read(slot_get);
        let patched_set = read(slot_set);
        assert_ne!(patched_get, real_get);
        assert_ne!(patched_set, real_set);
        let filter_get: XInputFn = unsafe { std::mem::transmute(patched_get) };
        let filter_set: XInputFn = unsafe { std::mem::transmute(patched_set) };
        let mut data = 0u32;
        let before = calls();
        assert_eq!(unsafe { filter_get(0, &mut data as *mut u32 as *mut c_void) }, ERROR_DEVICE_NOT_CONNECTED);
        assert_eq!(unsafe { filter_set(0, &mut data as *mut u32 as *mut c_void) }, ERROR_DEVICE_NOT_CONNECTED);
        assert_eq!(calls(), before + 2);
        assert_eq!(data, 0);
        assert_eq!(minute_report(1_000), None);
        assert_eq!(minute_report(60_999), None);
        let report = minute_report(61_000).expect("minute report");
        assert!(report.starts_with("pads: the game made 2 XInput calls through the filter"), "{report}");
        assert_eq!(minute_report(62_000), None);

        let one = unsafe { install(base, len, 0) };
        assert_eq!(one, "on (only controller 1; filtered: XInputGetState, XInputSetState)");
        let patched = read(slot_get);
        let filter_get: XInputFn = unsafe { std::mem::transmute(patched) };
        assert_eq!(unsafe { filter_get(0, &mut data as *mut u32 as *mut c_void) }, 100);
        assert_eq!(data, 10_000);
        assert_eq!(unsafe { filter_get(1, &mut data as *mut u32 as *mut c_void) }, ERROR_DEVICE_NOT_CONNECTED);
        let patched = read(slot_set);
        let filter_set: XInputFn = unsafe { std::mem::transmute(patched) };
        assert_eq!(unsafe { filter_set(0, &mut data as *mut u32 as *mut c_void) }, 200);
        assert_eq!(data, 20_000);

        restore();
        assert_eq!(read(slot_get), real_get);
        assert_eq!(read(slot_set), real_set);
        assert_eq!(read(base as usize + kernel_slot), kernel_before);
        assert!(minute_report(200_000).is_none());

        let missing = {
            let mut plain = vec![0u8; 0x40];
            plain[0..2].copy_from_slice(b"MZ");
            unsafe { install(plain.as_mut_ptr(), plain.len(), NONE) }
        };
        assert_eq!(
            missing,
            "off: the game's XInputGetState import was not found; every controller still works"
        );
    }
}
