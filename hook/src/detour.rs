use crate::process::ThreadFreeze;
use iced_x86::{BlockEncoder, BlockEncoderOptions, Decoder, DecoderOptions, Instruction, InstructionBlock};
use std::ffi::c_void;
use std::fmt;
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{
    VirtualAlloc, VirtualFree, VirtualProtect, VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_FREE,
    MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const ALLOC_SIZE: usize = 0x1000;
const ALLOC_GRANULARITY: usize = 0x10000;
const PAGE_SIZE: usize = 0x1000;
const MAX_REL32_DISTANCE: usize = 0x7000_0000;
const MAX_STOLEN_BYTES: usize = 64;
const MAX_INSTRUCTIONS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetourError {
    NullPointer,
    DecodeFailed,
    RelocateFailed(String),
    AllocationFailed,
    ProtectFailed,
    PatchTooFar,
    TooManyInstructions,
}

impl fmt::Display for DetourError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DetourError::NullPointer => f.write_str("null target or detour pointer"),
            DetourError::DecodeFailed => f.write_str("could not decode target instructions"),
            DetourError::RelocateFailed(err) => write!(f, "instruction relocation failed: {err}"),
            DetourError::AllocationFailed => f.write_str("could not allocate trampoline near target"),
            DetourError::ProtectFailed => f.write_str("VirtualProtect failed"),
            DetourError::PatchTooFar => f.write_str("detour target is out of jump range"),
            DetourError::TooManyInstructions => f.write_str("target prologue spans too many instructions"),
        }
    }
}

impl std::error::Error for DetourError {}

pub struct RawDetour {
    target: *const u8,
    detour: *const u8,
    trampoline: *mut u8,
    original: Vec<u8>,
    patch_len: usize,
    active: bool,
}

unsafe impl Send for RawDetour {}
unsafe impl Sync for RawDetour {}

impl RawDetour {
    #[allow(clippy::missing_safety_doc)]
    pub unsafe fn new(target: *const u8, detour: *const u8) -> Result<Self, DetourError> {
        if target.is_null() || detour.is_null() {
            return Err(DetourError::NullPointer);
        }
        let target_addr = target as usize;
        let detour_addr = detour as usize;
        let rel = detour_addr as i128 - (target_addr as i128 + 5);
        let required = if rel >= i32::MIN as i128 && rel <= i32::MAX as i128 { 5 } else { 14 };
        let (instructions, original) = decode_prologue(target, required)?;
        let trampoline = allocate_near(target_addr, ALLOC_SIZE).ok_or(DetourError::AllocationFailed)?;
        let block = InstructionBlock::new(&instructions, trampoline as u64);
        let encoded = match BlockEncoder::encode(64, block, BlockEncoderOptions::NONE) {
            Ok(result) => result,
            Err(err) => {
                VirtualFree(trampoline as *mut c_void, 0, MEM_RELEASE);
                return Err(DetourError::RelocateFailed(err.to_string()));
            }
        };
        let mut code = encoded.code_buffer;
        append_absolute_jump(&mut code, target_addr.wrapping_add(original.len()) as u64);
        if code.len() > ALLOC_SIZE {
            VirtualFree(trampoline as *mut c_void, 0, MEM_RELEASE);
            return Err(DetourError::RelocateFailed("trampoline exceeds allocation".to_string()));
        }
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), trampoline, code.len());
        }
        let mut old_protect = 0u32;
        let ok = unsafe {
            VirtualProtect(trampoline as *const c_void, ALLOC_SIZE, PAGE_EXECUTE_READ, &mut old_protect)
        };
        if ok == 0 {
            VirtualFree(trampoline as *mut c_void, 0, MEM_RELEASE);
            return Err(DetourError::ProtectFailed);
        }
        unsafe {
            FlushInstructionCache(GetCurrentProcess(), trampoline as *const c_void, code.len());
        }
        Ok(RawDetour {
            target,
            detour,
            trampoline,
            patch_len: original.len(),
            original,
            active: false,
        })
    }

    pub fn target(&self) -> *const u8 {
        self.target
    }

    pub fn detour(&self) -> *const u8 {
        self.detour
    }

    pub fn trampoline(&self) -> *const u8 {
        self.trampoline as *const u8
    }

    pub fn is_enabled(&self) -> bool {
        self.active
    }

    pub fn enable(&mut self) -> Result<(), DetourError> {
        if self.active {
            return Ok(());
        }
        let patch = build_patch(self.target as usize, self.detour as usize, self.patch_len)?;
        let _freeze = ThreadFreeze::suspend_others();
        write_code(self.target, &patch)?;
        self.active = true;
        Ok(())
    }

    pub fn disable(&mut self) -> Result<(), DetourError> {
        if !self.active {
            return Ok(());
        }
        let _freeze = ThreadFreeze::suspend_others();
        write_code(self.target, &self.original)?;
        self.active = false;
        Ok(())
    }
}

impl Drop for RawDetour {
    fn drop(&mut self) {
        if self.active {
            let _ = self.disable();
        }
        if !self.trampoline.is_null() {
            unsafe {
                VirtualFree(self.trampoline as *mut c_void, 0, MEM_RELEASE);
            }
            self.trampoline = std::ptr::null_mut();
        }
    }
}

unsafe fn decode_prologue(target: *const u8, required: usize) -> Result<(Vec<Instruction>, Vec<u8>), DetourError> {
    let bytes = unsafe { std::slice::from_raw_parts(target, MAX_STOLEN_BYTES) };
    let mut decoder = Decoder::with_ip(64, bytes, target as u64, DecoderOptions::NONE);
    let mut instructions = Vec::with_capacity(MAX_INSTRUCTIONS);
    let mut total = 0usize;
    while total < required {
        if !decoder.can_decode() || instructions.len() >= MAX_INSTRUCTIONS {
            return Err(DetourError::TooManyInstructions);
        }
        let instruction = decoder.decode();
        if instruction.is_invalid() || instruction.len() == 0 {
            return Err(DetourError::DecodeFailed);
        }
        total += instruction.len();
        if total > MAX_STOLEN_BYTES {
            return Err(DetourError::TooManyInstructions);
        }
        instructions.push(instruction);
    }
    Ok((instructions, bytes[..total].to_vec()))
}

fn build_patch(target: usize, detour: usize, patch_len: usize) -> Result<Vec<u8>, DetourError> {
    let rel = detour as i128 - (target as i128 + 5);
    if rel >= i32::MIN as i128 && rel <= i32::MAX as i128 && patch_len >= 5 {
        let mut patch = Vec::with_capacity(patch_len);
        patch.push(0xE9);
        patch.extend_from_slice(&(rel as i32).to_le_bytes());
        patch.resize(patch_len, 0x90);
        Ok(patch)
    } else if patch_len >= 14 {
        let mut patch = Vec::with_capacity(patch_len);
        patch.extend_from_slice(&[0xFF, 0x25, 0, 0, 0, 0]);
        patch.extend_from_slice(&(detour as u64).to_le_bytes());
        patch.resize(patch_len, 0x90);
        Ok(patch)
    } else {
        Err(DetourError::PatchTooFar)
    }
}

fn append_absolute_jump(code: &mut Vec<u8>, address: u64) {
    code.extend_from_slice(&[0xFF, 0x25, 0, 0, 0, 0]);
    code.extend_from_slice(&address.to_le_bytes());
}

fn write_code(target: *const u8, bytes: &[u8]) -> Result<(), DetourError> {
    let mut old_protect = 0u32;
    let len = bytes.len();
    let ok = unsafe {
        VirtualProtect(target as *const c_void, len, PAGE_EXECUTE_READWRITE, &mut old_protect)
    };
    if ok == 0 {
        return Err(DetourError::ProtectFailed);
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target as *mut u8, len);
        FlushInstructionCache(GetCurrentProcess(), target as *const c_void, len);
    }
    let mut ignored = 0u32;
    let restored = unsafe { VirtualProtect(target as *const c_void, len, old_protect, &mut ignored) };
    if restored == 0 {
        return Err(DetourError::ProtectFailed);
    }
    Ok(())
}

fn align_up(value: usize, align: usize) -> usize {
    (value + align - 1) & !(align - 1)
}

fn align_down(value: usize, align: usize) -> usize {
    value & !(align - 1)
}

fn try_alloc_at(address: usize, size: usize) -> Option<*mut u8> {
    let ptr = unsafe {
        VirtualAlloc(address as *const c_void, size, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE)
    };
    if ptr.is_null() {
        None
    } else {
        Some(ptr as *mut u8)
    }
}

fn query(address: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let written = unsafe {
        VirtualQuery(address as *const c_void, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>())
    };
    if written == 0 {
        None
    } else {
        Some(info)
    }
}

fn allocate_near(target: usize, size: usize) -> Option<*mut u8> {
    let size = align_up(size.max(PAGE_SIZE), PAGE_SIZE);
    let gran = ALLOC_GRANULARITY;
    let target_aligned = align_down(target, gran);
    let min = target.saturating_sub(MAX_REL32_DISTANCE);
    let max = target.saturating_add(MAX_REL32_DISTANCE);

    let mut cursor = target_aligned;
    for _ in 0..200_000 {
        if cursor < min || cursor > max {
            break;
        }
        let info = query(cursor)?;
        let region_base = info.BaseAddress as usize;
        let region_end = region_base.saturating_add(info.RegionSize);
        if region_end <= cursor {
            break;
        }
        if info.State == MEM_FREE {
            let candidate = align_up(cursor.max(region_base), gran);
            if candidate >= min
                && candidate <= max
                && candidate.checked_add(size).is_some_and(|end| end <= region_end)
            {
                if let Some(ptr) = try_alloc_at(candidate, size) {
                    return Some(ptr);
                }
            }
        }
        let next = align_up(region_end.max(cursor.saturating_add(gran)), gran);
        if next <= cursor {
            break;
        }
        cursor = next;
    }

    let mut cursor = target_aligned;
    for _ in 0..200_000 {
        if cursor < min || cursor > max {
            break;
        }
        let info = query(cursor)?;
        let region_base = info.BaseAddress as usize;
        let region_end = region_base.saturating_add(info.RegionSize);
        if region_end <= region_base {
            break;
        }
        if info.State == MEM_FREE {
            let upper = (cursor.saturating_add(gran)).min(region_end);
            if upper >= region_base.saturating_add(size) {
                let candidate = align_down(upper.saturating_sub(size), gran).max(align_up(region_base, gran));
                if candidate >= min
                    && candidate <= max
                    && candidate >= region_base
                    && candidate.checked_add(size).is_some_and(|end| end <= region_end)
                {
                    if let Some(ptr) = try_alloc_at(candidate, size) {
                        return Some(ptr);
                    }
                }
            }
        }
        if region_base <= cursor.saturating_add(gran) {
            break;
        }
        let prev = align_down(region_base.saturating_sub(gran), gran);
        if prev >= cursor {
            break;
        }
        cursor = prev;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicPtr, Ordering};

    static TRAMPOLINE: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());

    #[inline(never)]
    extern "system" fn target_math(a: i32, b: i32) -> i32 {
        let sum = std::hint::black_box(a).wrapping_add(std::hint::black_box(b));
        let mixed = sum.wrapping_add(0x55);
        std::hint::black_box(mixed).wrapping_sub(0x55)
    }

    extern "system" fn detour_math(a: i32, b: i32) -> i32 {
        let original: extern "system" fn(i32, i32) -> i32 =
            unsafe { std::mem::transmute(TRAMPOLINE.load(Ordering::SeqCst)) };
        original(a, b).wrapping_add(100)
    }

    #[test]
    fn inline_detour_redirects_and_restores() {
        let original: extern "system" fn(i32, i32) -> i32 = target_math;
        assert_eq!(original(2, 3), 5);
        let mut hook = unsafe {
            RawDetour::new(target_math as *const u8, detour_math as *const u8).unwrap()
        };
        TRAMPOLINE.store(hook.trampoline() as *mut (), Ordering::SeqCst);
        hook.enable().unwrap();
        assert!(hook.is_enabled());
        let hooked: extern "system" fn(i32, i32) -> i32 = original;
        assert_eq!(hooked(2, 3), 105);
        assert_eq!(hooked(-10, 4), 94);
        hook.disable().unwrap();
        assert!(!hook.is_enabled());
        assert_eq!(original(2, 3), 5);
        drop(hook);
        assert_eq!(original(2, 3), 5);
    }

    #[test]
    fn patch_builder_uses_relative_jump_when_close() {
        let patch = build_patch(0x1000, 0x2000, 5).unwrap();
        assert_eq!(patch.len(), 5);
        assert_eq!(patch[0], 0xE9);
        let dispatch = i32::from_le_bytes(patch[1..5].try_into().unwrap()) as i64;
        assert_eq!(0x1000i64 + 5 + dispatch, 0x2000);
    }

    #[test]
    fn patch_builder_uses_absolute_jump_when_far() {
        let patch = build_patch(0x1000, 0x1_0000_0000, 14).unwrap();
        assert_eq!(&patch[..6], &[0xFF, 0x25, 0, 0, 0, 0]);
        let addr = u64::from_le_bytes(patch[6..14].try_into().unwrap());
        assert_eq!(addr, 0x1_0000_0000);
    }

    #[test]
    fn patch_builder_rejects_small_stolen_window_for_far_jump() {
        assert_eq!(build_patch(0x1000, 0x1_0000_0000, 5).unwrap_err(), DetourError::PatchTooFar);
    }

    #[test]
    fn trampoline_far_jump_roundtrip() {
        let mut code = Vec::new();
        append_absolute_jump(&mut code, 0x1122_3344_5566_7788);
        assert_eq!(code.len(), 14);
        assert_eq!(&code[..6], &[0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(u64::from_le_bytes(code[6..14].try_into().unwrap()), 0x1122_3344_5566_7788);
    }
}
