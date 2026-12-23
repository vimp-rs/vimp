use crate::pe::{PeError, PeImage};
use crate::process::Module;
use std::collections::HashMap;
use std::fmt;

pub const MAX_NATIVE_ARGS: usize = 32;
pub const NATIVE_RET_CELLS: usize = 16;
const NATIVE_RET_COUNT_HINT: i32 = 4;
const NATIVE_FUNCTION_SIGNATURE: [u8; 4] = [0x83, 0x79, 0x10, 0x00];
const SIGNATURE_SCAN_LIMIT: usize = 0x50;
const CONDITIONAL_SCAN_LIMIT: usize = 16;
const ID_SCAN_LIMIT: usize = 14;
const MIN_FUNCTION_LEN: u32 = 0x10;
const RUNTIME_FUNCTION_LEN: usize = 12;

#[repr(C)]
pub struct NativeContext {
    pub args: *mut u64,
    pub ret: *mut u64,
    pub argc: i32,
    pub retc: i32,
}

pub type NativeHandler = unsafe extern "system" fn(*mut NativeContext);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanError {
    Pe(PeError),
    MissingTextSection,
    BadExceptionDirectory,
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanError::Pe(err) => write!(f, "PE parse failed: {err}"),
            ScanError::MissingTextSection => f.write_str("image has no .text section"),
            ScanError::BadExceptionDirectory => f.write_str("malformed exception directory"),
        }
    }
}

impl std::error::Error for ScanError {}

impl From<PeError> for ScanError {
    fn from(value: PeError) -> Self {
        ScanError::Pe(value)
    }
}

pub fn scan_native_handlers(image: &[u8]) -> Result<HashMap<u64, u32>, ScanError> {
    let pe = PeImage::parse(image)?;
    let sections = pe.sections()?;
    let text = sections.iter().find(|section| section.name == ".text").ok_or(ScanError::MissingTextSection)?;
    let t0 = text.virtual_address;
    let text_size = if text.virtual_size != 0 { text.virtual_size } else { text.size_of_raw_data };
    let t1 = t0.checked_add(text_size).ok_or(ScanError::BadExceptionDirectory)?;
    if t1 as usize > image.len() {
        return Err(ScanError::BadExceptionDirectory);
    }
    let (rf_rva, rf_size) = pe.exception_directory();
    if rf_rva == 0 || rf_size == 0 {
        return Ok(HashMap::new());
    }
    if !(rf_size as usize).is_multiple_of(RUNTIME_FUNCTION_LEN) {
        return Err(ScanError::BadExceptionDirectory);
    }
    let start = rf_rva as usize;
    let end = start.checked_add(rf_size as usize).ok_or(ScanError::BadExceptionDirectory)?;
    let table = image.get(start..end).ok_or(ScanError::BadExceptionDirectory)?;
    let mut ids: HashMap<u64, (u32, u32)> = HashMap::new();
    for entry in table.as_chunks::<RUNTIME_FUNCTION_LEN>().0 {
        let begin = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
        let finish = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]);
        if begin < t0 || finish > t1 || finish.saturating_sub(begin) < MIN_FUNCTION_LEN {
            continue;
        }
        let body = &image[begin as usize..finish as usize];
        let Some(id) = find_handler_id(body, begin, t0, t1, image) else { continue };
        ids.entry(id).and_modify(|count| count.0 += 1).or_insert((1, begin));
    }
    let mut out = HashMap::new();
    for (id, (count, rva)) in ids {
        if count == 1 {
            out.insert(id, rva);
        }
    }
    Ok(out)
}

fn find_handler_id(body: &[u8], function_start: u32, text_start: u32, text_end: u32, image: &[u8]) -> Option<u64> {
    let scan_len = body.len().min(SIGNATURE_SCAN_LIMIT);
    let mut offset = None;
    let mut cursor = 0;
    while cursor + NATIVE_FUNCTION_SIGNATURE.len() <= scan_len {
        if body[cursor..cursor + NATIVE_FUNCTION_SIGNATURE.len()] == NATIVE_FUNCTION_SIGNATURE {
            offset = Some(cursor);
            break;
        }
        cursor += 1;
    }
    let offset = offset?;
    let mut target: Option<usize> = None;
    let first = offset + NATIVE_FUNCTION_SIGNATURE.len();
    let last = (offset + CONDITIONAL_SCAN_LIMIT).min(body.len());
    let mut k = first;
    while k + 6 <= last {
        if body[k] == 0x78 {
            let rel = body[k + 1] as i8 as i64;
            let address = (function_start as i64) + (k as i64) + 2 + rel;
            if address >= 0 && (address as u64) < image.len() as u64 {
                target = Some(address as usize);
            }
            break;
        }
        if body[k] == 0x0F && body[k + 1] == 0x88 {
            let rel = i32::from_le_bytes([body[k + 2], body[k + 3], body[k + 4], body[k + 5]]) as i64;
            let address = (function_start as i64) + (k as i64) + 6 + rel;
            if address >= 0 && (address as u64) < image.len() as u64 {
                target = Some(address as usize);
            }
            break;
        }
        k += 1;
    }
    let target = target?;
    let target_rva = target as u32;
    if target_rva < text_start || target_rva.checked_add(24)? > text_end {
        return None;
    }
    let cold = image.get(target..target + 24)?;
    for k in 0..ID_SCAN_LIMIT {
        if (cold[k] == 0x48 || cold[k] == 0x49) && (0xB8..=0xBF).contains(&cold[k + 1]) {
            let bytes: [u8; 8] = cold[k + 2..k + 10].try_into().ok()?;
            return Some(u64::from_le_bytes(bytes));
        }
    }
    None
}

impl Module {
    pub fn scan_native_handlers(&self) -> Result<HashMap<u64, NativeHandler>, ScanError> {
        let rvas = scan_native_handlers(self.bytes())?;
        let base = self.base();
        let mut handlers = HashMap::with_capacity(rvas.len());
        for (id, rva) in rvas {
            let address = unsafe { base.add(rva as usize) };
            let handler: NativeHandler = unsafe { std::mem::transmute(address) };
            handlers.insert(id, handler);
        }
        Ok(handlers)
    }
}

#[cfg(windows)]
mod guard {
    use super::NativeHandler;
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicPtr, Ordering};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, RtlCaptureContext, RtlRestoreContext, EXCEPTION_POINTERS, CONTEXT,
    };

    const EXCEPTION_SEVERITY_MASK: u32 = 0xC000_0000;
    const EXCEPTION_SEVERITY_FATAL: u32 = 0xC000_0000;
    const EXCEPTION_CONTINUE_EXECUTION: i32 = -1;
    const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

    thread_local! {
        static ACTIVE_CONTEXT: Cell<*mut CONTEXT> = const { Cell::new(std::ptr::null_mut()) };
        static FAULT_CODE: Cell<u32> = const { Cell::new(0) };
    }

    static HANDLER: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

    pub fn install() -> Result<(), u32> {
        if HANDLER.load(Ordering::Acquire).is_null() {
            let handle = unsafe { AddVectoredExceptionHandler(1, Some(vectored_handler)) };
            if handle.is_null() {
                return Err(0);
            }
            let previous = HANDLER.compare_exchange(std::ptr::null_mut(), handle, Ordering::AcqRel, Ordering::Acquire);
            if previous.is_err() {
                unsafe {
                    windows_sys::Win32::System::Diagnostics::Debug::RemoveVectoredExceptionHandler(handle);
                }
            }
        }
        Ok(())
    }

    pub fn call_guarded<F: FnOnce()>(f: F) -> Result<(), u32> {
        install()?;
        let mut context = Box::<CONTEXT>::default();
        let pointer = context.as_mut() as *mut CONTEXT;
        FAULT_CODE.with(|code| code.set(0));
        unsafe {
            RtlCaptureContext(pointer);
        }
        let code = FAULT_CODE.with(|code| code.replace(0));
        if code != 0 {
            return Err(code);
        }
        ACTIVE_CONTEXT.with(|active| active.set(pointer));
        f();
        ACTIVE_CONTEXT.with(|active| active.set(std::ptr::null_mut()));
        Ok(())
    }

    pub fn call(handler: NativeHandler, ctx: *mut super::NativeContext) -> Result<(), u32> {
        call_guarded(|| unsafe {
            handler(ctx);
        })
    }

    unsafe extern "system" fn vectored_handler(info: *mut EXCEPTION_POINTERS) -> i32 {
        let pointer = ACTIVE_CONTEXT.with(|active| active.get());
        if pointer.is_null() || info.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let record = (*info).ExceptionRecord;
        if record.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let code = (*record).ExceptionCode as u32;
        if code & EXCEPTION_SEVERITY_MASK != EXCEPTION_SEVERITY_FATAL {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        ACTIVE_CONTEXT.with(|active| active.set(std::ptr::null_mut()));
        FAULT_CODE.with(|fault| fault.set(code));
        unsafe {
            RtlRestoreContext(pointer, std::ptr::null());
        }
        EXCEPTION_CONTINUE_EXECUTION
    }
}

#[cfg(not(windows))]
mod guard {
    use super::NativeHandler;

    pub fn call_guarded<F: FnOnce()>(f: F) -> Result<(), u32> {
        f();
        Ok(())
    }

    pub fn call(handler: NativeHandler, ctx: *mut super::NativeContext) -> Result<(), u32> {
        call_guarded(|| unsafe {
            handler(ctx);
        })
    }
}

pub fn invoke_handler(handler: NativeHandler, ctx: *mut NativeContext) -> Result<(), u32> {
    guard::call(handler, ctx)
}

pub fn guard_call<F: FnOnce()>(f: F) -> Result<(), u32> {
    guard::call_guarded(f)
}

pub struct Invoker {
    handlers: HashMap<u64, NativeHandler>,
    owner_thread: Option<u32>,
    pending_id: u64,
    args: [u64; MAX_NATIVE_ARGS],
    argc: usize,
    ret: [u64; NATIVE_RET_CELLS],
    last_fault: u32,
}

impl Invoker {
    pub fn new(owner_thread: Option<u32>) -> Self {
        Invoker {
            handlers: HashMap::new(),
            owner_thread,
            pending_id: 0,
            args: [0; MAX_NATIVE_ARGS],
            argc: 0,
            ret: [0; NATIVE_RET_CELLS],
            last_fault: 0,
        }
    }

    pub fn register(&mut self, id: u64, handler: NativeHandler) {
        self.handlers.insert(id, handler);
    }

    pub fn register_scanned(&mut self, handlers: HashMap<u64, NativeHandler>) {
        self.handlers.extend(handlers);
    }

    pub fn set_owner_thread(&mut self, owner_thread: Option<u32>) {
        self.owner_thread = owner_thread;
    }

    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }

    pub fn native_exists(&self, id: u64) -> bool {
        self.handlers.contains_key(&id)
    }

    pub fn init(&mut self, id: u64) {
        self.pending_id = id;
        self.argc = 0;
    }

    pub fn push64(&mut self, cell: u64) {
        if self.argc < MAX_NATIVE_ARGS {
            self.args[self.argc] = cell;
            self.argc += 1;
        }
    }

    pub fn last_fault(&self) -> u32 {
        self.last_fault
    }

    pub fn last_ret(&self) -> &[u64; NATIVE_RET_CELLS] {
        &self.ret
    }

    pub fn call(&mut self) -> &[u64; NATIVE_RET_CELLS] {
        self.ret = [0; NATIVE_RET_CELLS];
        self.last_fault = 0;
        if let Some(owner) = self.owner_thread {
            if owner != current_thread_id() {
                return &self.ret;
            }
        }
        let Some(&handler) = self.handlers.get(&self.pending_id) else {
            return &self.ret;
        };
        let mut ctx = NativeContext {
            args: self.args.as_mut_ptr(),
            ret: self.ret.as_mut_ptr(),
            argc: self.argc as i32,
            retc: NATIVE_RET_COUNT_HINT,
        };
        if let Err(code) = guard::call(handler, &mut ctx) {
            self.last_fault = code;
            self.ret = [0; NATIVE_RET_CELLS];
        }
        &self.ret
    }

    pub fn invoke(&mut self, id: u64, args: &[u64]) -> [u64; NATIVE_RET_CELLS] {
        self.pending_id = id;
        let count = args.len().min(MAX_NATIVE_ARGS);
        self.args[..count].copy_from_slice(&args[..count]);
        self.argc = count;
        *self.call()
    }
}

#[cfg(windows)]
fn current_thread_id() -> u32 {
    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
}

#[cfg(not(windows))]
fn current_thread_id() -> u32 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_u16(data: &mut [u8], offset: usize, value: u16) {
        data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn write_u32(data: &mut [u8], offset: usize, value: u32) {
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn handler_rel8(data: &mut [u8], at: usize, id: u64) {
        data[at..at + 4].copy_from_slice(&[0x83, 0x79, 0x10, 0x00]);
        data[at + 4] = 0x78;
        data[at + 5] = 0x0A;
        data[at + 0x10] = 0x48;
        data[at + 0x11] = 0xB8;
        data[at + 0x12..at + 0x1A].copy_from_slice(&id.to_le_bytes());
    }

    fn handler_rel32(data: &mut [u8], at: usize, id: u64) {
        data[at..at + 4].copy_from_slice(&[0x83, 0x79, 0x10, 0x00]);
        data[at + 4] = 0x0F;
        data[at + 5] = 0x88;
        data[at + 6..at + 10].copy_from_slice(&0x0Ei32.to_le_bytes());
        data[at + 0x18] = 0x49;
        data[at + 0x19] = 0xBF;
        data[at + 0x1A..at + 0x22].copy_from_slice(&id.to_le_bytes());
    }

    fn synthetic_image() -> (Vec<u8>, u64, u64) {
        let mut data = vec![0u8; 0x3000];
        data[0..2].copy_from_slice(b"MZ");
        let nt = 0x80usize;
        write_u32(&mut data, 0x3C, nt as u32);
        data[nt..nt + 4].copy_from_slice(b"PE\0\0");
        write_u16(&mut data, nt + 4, 0x8664);
        write_u16(&mut data, nt + 6, 1);
        write_u16(&mut data, nt + 20, 0xF0);
        let opt = nt + 24;
        write_u16(&mut data, opt, 0x20B);
        write_u32(&mut data, opt + 56, 0x3000);
        write_u32(&mut data, opt + 108, 16);
        write_u32(&mut data, opt + 112 + 3 * 8, 0x2000);
        write_u32(&mut data, opt + 112 + 3 * 8 + 4, 5 * 12);
        let section = opt + 0xF0;
        data[section..section + 8].copy_from_slice(b".text\0\0\0");
        write_u32(&mut data, section + 8, 0x1000);
        write_u32(&mut data, section + 12, 0x1000);
        write_u32(&mut data, section + 16, 0x1000);
        write_u32(&mut data, section + 20, 0x1000);

        let id_a = 0x1111_2222_3333_4444;
        let id_b = 0x5555_6666_7777_8888;
        let id_dup = 0x9999_AAAA_BBBB_CCCC;
        handler_rel8(&mut data, 0x1000, id_a);
        handler_rel32(&mut data, 0x1040, id_b);
        handler_rel8(&mut data, 0x1080, id_dup);
        handler_rel8(&mut data, 0x10C0, id_dup);
        data[0x1100..0x1104].copy_from_slice(&[0x83, 0x79, 0x10, 0x00]);

        let rf = 0x2000usize;
        let entries = [
            (0x1000u32, 0x1030u32),
            (0x1040, 0x1070),
            (0x1080, 0x10B0),
            (0x10C0, 0x10F0),
            (0x0FF0, 0x1104),
        ];
        for (index, (begin, end)) in entries.iter().enumerate() {
            let base = rf + index * 12;
            write_u32(&mut data, base, *begin);
            write_u32(&mut data, base + 4, *end);
            write_u32(&mut data, base + 8, 0);
        }
        (data, id_a, id_b)
    }

    #[test]
    fn scans_unique_native_ids_from_exception_directory() {
        let (image, id_a, id_b) = synthetic_image();
        let found = scan_native_handlers(&image).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found.get(&id_a), Some(&0x1000));
        assert_eq!(found.get(&id_b), Some(&0x1040));
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn scanner_rejects_bad_images_and_unusual_directories() {
        assert!(matches!(scan_native_handlers(&[0u8; 8]), Err(ScanError::Pe(PeError::Truncated))));
        let (mut image, _, _) = synthetic_image();
        write_u32(&mut image, 0x80 + 24 + 112 + 3 * 8 + 4, 13);
        assert_eq!(scan_native_handlers(&image), Err(ScanError::BadExceptionDirectory));
        let (mut image, _, _) = synthetic_image();
        image[0x80 + 24 + 0xF0] = b'x';
        assert!(matches!(scan_native_handlers(&image), Err(ScanError::MissingTextSection)));
        let (mut image, _, _) = synthetic_image();
        write_u32(&mut image, 0x80 + 24 + 112 + 3 * 8, 0);
        write_u32(&mut image, 0x80 + 24 + 112 + 3 * 8 + 4, 0);
        assert!(scan_native_handlers(&image).unwrap().is_empty());
    }

    unsafe extern "system" fn sum_handler(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        let args = std::slice::from_raw_parts(ctx.args, ctx.argc as usize);
        let total = args.iter().fold(0u64, |acc, &value| acc.wrapping_add(value));
        let ret = std::slice::from_raw_parts_mut(ctx.ret, NATIVE_RET_CELLS);
        ret[0] = total;
        ret[1] = ctx.argc as u64;
        ret[2] = ctx.retc as u64;
    }

    unsafe extern "system" fn fault_handler(_ctx: *mut NativeContext) {
        let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
    }

    unsafe extern "system" fn writes_without_touching_args(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        (*ctx.ret) = 0xABCD;
    }

    #[test]
    fn invoker_pushes_calls_and_reports_cells() {
        let mut invoker = Invoker::new(None);
        invoker.register(10, sum_handler);
        assert!(invoker.native_exists(10));
        assert!(!invoker.native_exists(11));
        invoker.init(10);
        invoker.push64(5);
        invoker.push64(7);
        let result = invoker.call().to_vec();
        assert_eq!(result[0], 12);
        assert_eq!(result[1], 2);
        assert_eq!(result[2], 4);
        assert_eq!(invoker.last_fault(), 0);

        invoker.init(99);
        invoker.push64(1);
        assert_eq!(invoker.call()[0], 0);
        assert_eq!(invoker.last_fault(), 0);
    }

    #[test]
    fn invoker_caps_arguments_at_protocol_limit() {
        let mut invoker = Invoker::new(None);
        invoker.register(10, sum_handler);
        invoker.init(10);
        for i in 0..(MAX_NATIVE_ARGS + 8) {
            invoker.push64(i as u64);
        }
        let result = invoker.call().to_vec();
        assert_eq!(result[1], MAX_NATIVE_ARGS as u64);
        assert_eq!(result[0], (0..MAX_NATIVE_ARGS as u64).sum::<u64>());
    }

    #[test]
    fn invoker_refuses_when_called_from_another_thread() {
        let mut invoker = Invoker::new(Some(current_thread_id().wrapping_add(1)));
        invoker.register(10, sum_handler);
        invoker.init(10);
        invoker.push64(3);
        assert_eq!(invoker.call()[0], 0);
        let mut allowed = Invoker::new(Some(current_thread_id()));
        allowed.register(10, sum_handler);
        allowed.init(10);
        allowed.push64(3);
        assert_eq!(allowed.call()[0], 3);
    }

    #[test]
    fn invoker_invoke_returns_cells_for_known_and_zero_for_missing() {
        let mut invoker = Invoker::new(None);
        invoker.register(10, sum_handler);
        let result = invoker.invoke(10, &[5, 7, 9]);
        assert_eq!(result[0], 21);
        assert_eq!(result[1], 3);
        assert_eq!(result[2], 4);
        assert_eq!(invoker.last_fault(), 0);
        assert_eq!(invoker.invoke(11, &[1, 2]), [0u64; NATIVE_RET_CELLS]);
        assert_eq!(invoker.last_fault(), 0);
    }

    #[test]
    fn invoker_invoke_caps_arguments_and_keeps_pending_state_consistent() {
        let mut invoker = Invoker::new(None);
        invoker.register(10, sum_handler);
        let args: Vec<u64> = (0..(MAX_NATIVE_ARGS as u64 + 8)).collect();
        let result = invoker.invoke(10, &args);
        assert_eq!(result[1], MAX_NATIVE_ARGS as u64);
        assert_eq!(result[0], (0..MAX_NATIVE_ARGS as u64).sum::<u64>());
        invoker.init(10);
        invoker.push64(2);
        assert_eq!(invoker.call()[0], 2);
    }

    #[test]
    fn invoker_invoke_refuses_when_called_from_another_thread() {
        let mut invoker = Invoker::new(Some(current_thread_id().wrapping_add(1)));
        invoker.register(10, sum_handler);
        assert_eq!(invoker.invoke(10, &[3]), [0u64; NATIVE_RET_CELLS]);
        let mut allowed = Invoker::new(Some(current_thread_id()));
        allowed.register(10, sum_handler);
        assert_eq!(allowed.invoke(10, &[3])[0], 3);
    }

    #[cfg(windows)]
    #[test]
    fn invoker_invoke_recovers_from_faults() {
        let mut invoker = Invoker::new(None);
        invoker.register(1, sum_handler);
        invoker.register(2, fault_handler);
        assert_eq!(invoker.invoke(2, &[1]), [0u64; NATIVE_RET_CELLS]);
        assert_eq!(invoker.last_fault(), 0xC000_0005);
        assert_eq!(invoker.invoke(1, &[41])[0], 41);
        assert_eq!(invoker.last_fault(), 0);
    }

    #[test]
    fn unknown_native_does_not_touch_result_cells() {
        let mut invoker = Invoker::new(None);
        invoker.register(1, writes_without_touching_args);
        invoker.init(1);
        assert_eq!(invoker.call()[0], 0xABCD);
        invoker.init(1);
        assert_eq!(invoker.call().to_vec()[1..], [0u64; NATIVE_RET_CELLS - 1]);
        invoker.init(2);
        invoker.push64(8);
        assert_eq!(invoker.call().to_vec(), [0u64; NATIVE_RET_CELLS]);
    }

    #[cfg(windows)]
    #[test]
    fn guarded_call_recovers_from_access_violation_and_clears_state() {
        let mut invoker = Invoker::new(None);
        invoker.register(1, sum_handler);
        invoker.register(2, fault_handler);
        invoker.init(2);
        invoker.push64(1);
        assert_eq!(invoker.call().to_vec(), [0u64; NATIVE_RET_CELLS]);
        assert_eq!(invoker.last_fault(), 0xC000_0005);
        invoker.init(1);
        invoker.push64(41);
        assert_eq!(invoker.call()[0], 41);
        assert_eq!(invoker.last_fault(), 0);
        invoker.init(2);
        assert_eq!(invoker.call()[0], 0);
        assert_eq!(invoker.last_fault(), 0xC000_0005);
    }
}
