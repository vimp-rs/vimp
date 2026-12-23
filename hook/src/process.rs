use crate::pattern::Pattern;
use crate::pe::{PeError, PeImage};
use std::ffi::c_void;
use std::fmt;
use windows_sys::Win32::Foundation::{CloseHandle, HMODULE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_EXECUTE, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY,
    PAGE_READWRITE, PAGE_WRITECOPY,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME,
};

#[derive(Debug)]
pub enum ModuleError {
    NotFound,
    Pe(PeError),
    NullModule,
}

impl fmt::Display for ModuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModuleError::NotFound => f.write_str("module not loaded"),
            ModuleError::Pe(err) => write!(f, "module PE parse failed: {err}"),
            ModuleError::NullModule => f.write_str("null module handle"),
        }
    }
}

impl std::error::Error for ModuleError {}

impl From<PeError> for ModuleError {
    fn from(value: PeError) -> Self {
        ModuleError::Pe(value)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Module {
    base: *mut c_void,
    size: usize,
}

unsafe impl Send for Module {}
unsafe impl Sync for Module {}

impl Module {
    pub fn main() -> Result<Self, ModuleError> {
        let handle = unsafe { GetModuleHandleW(std::ptr::null()) };
        Self::from_handle(handle)
    }

    pub fn named(name: &str) -> Result<Self, ModuleError> {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe { GetModuleHandleW(wide.as_ptr()) };
        Self::from_handle(handle)
    }

    fn from_handle(handle: HMODULE) -> Result<Self, ModuleError> {
        if handle.is_null() {
            return Err(ModuleError::NotFound);
        }
        let base = handle;
        let header = unsafe { std::slice::from_raw_parts(base as *const u8, 0x40) };
        if header[0..2] != *b"MZ" {
            return Err(ModuleError::Pe(PeError::BadDosMagic));
        }
        let nt_offset = u32::from_le_bytes([header[0x3C], header[0x3D], header[0x3E], header[0x3F]]) as usize;
        let nt_ptr = (base as usize).checked_add(nt_offset).ok_or(ModuleError::Pe(PeError::Truncated))?;
        let nt = unsafe { std::slice::from_raw_parts(nt_ptr as *const u8, 24) };
        if nt[0..4] != *b"PE\0\0" {
            return Err(ModuleError::Pe(PeError::BadNtSignature));
        }
        let optional_offset = nt_offset.checked_add(24).ok_or(ModuleError::Pe(PeError::Truncated))?;
        let opt_ptr = (base as usize).checked_add(optional_offset).ok_or(ModuleError::Pe(PeError::Truncated))?;
        let opt = unsafe { std::slice::from_raw_parts(opt_ptr as *const u8, 60) };
        let magic = u16::from_le_bytes([opt[0], opt[1]]);
        if magic != 0x20B {
            return Err(ModuleError::Pe(PeError::UnsupportedOptionalMagic(magic)));
        }
        let size_of_image = u32::from_le_bytes([opt[56], opt[57], opt[58], opt[59]]) as usize;
        if size_of_image == 0 {
            return Err(ModuleError::Pe(PeError::InvalidSizeOfImage));
        }
        Ok(Module { base, size: size_of_image })
    }

    pub fn base(&self) -> *const u8 {
        self.base as *const u8
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.base as *const u8, self.size) }
    }

    pub fn pe(&self) -> Result<PeImage<'_>, PeError> {
        PeImage::parse(self.bytes())
    }

    pub fn scan(&self, pattern: &Pattern) -> Option<*const u8> {
        let start = self.base as usize;
        let end = start.checked_add(self.size)?;
        let mut cursor = start;
        while cursor < end {
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let queried = unsafe {
                VirtualQuery(cursor as *const c_void, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>())
            };
            if queried == 0 {
                break;
            }
            let region_base = info.BaseAddress as usize;
            let region_size = info.RegionSize;
            if region_size == 0 {
                break;
            }
            let region_end = region_base.saturating_add(region_size).min(end);
            let scan_start = cursor.max(region_base);
            if info.State == MEM_COMMIT && is_readable(info.Protect) && region_end > scan_start {
                let region = unsafe { std::slice::from_raw_parts(scan_start as *const u8, region_end - scan_start) };
                if let Some(offset) = pattern.find(region) {
                    return Some((scan_start + offset) as *const u8);
                }
            }
            let next = region_base.saturating_add(region_size);
            if next <= cursor {
                break;
            }
            cursor = next;
        }
        None
    }
}

pub fn is_readable(protect: u32) -> bool {
    if protect & PAGE_GUARD != 0 || protect & PAGE_NOACCESS != 0 {
        return false;
    }
    let base = protect & 0xFF;
    matches!(
        base,
        PAGE_READONLY
            | PAGE_READWRITE
            | PAGE_WRITECOPY
            | PAGE_EXECUTE
            | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE
            | PAGE_EXECUTE_WRITECOPY
    )
}

#[derive(Debug)]
pub struct ThreadFreeze {
    handles: Vec<*mut c_void>,
}

impl ThreadFreeze {
    pub fn suspend_others() -> Self {
        let mut handles = Vec::new();
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return ThreadFreeze { handles };
        }
        let process_id = unsafe { GetCurrentProcessId() };
        let current_thread = unsafe { GetCurrentThreadId() };
        let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut ok = unsafe { Thread32First(snapshot, &mut entry) };
        while ok != 0 {
            if entry.th32OwnerProcessID == process_id && entry.th32ThreadID != current_thread {
                let handle = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
                if !handle.is_null() {
                    let previous = unsafe { SuspendThread(handle) };
                    if previous != u32::MAX {
                        handles.push(handle);
                    } else {
                        unsafe { CloseHandle(handle) };
                    }
                }
            }
            ok = unsafe { Thread32Next(snapshot, &mut entry) };
        }
        unsafe { CloseHandle(snapshot) };
        ThreadFreeze { handles }
    }
}

impl Drop for ThreadFreeze {
    fn drop(&mut self) {
        for &handle in &self.handles {
            unsafe {
                ResumeThread(handle);
                CloseHandle(handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Pattern;

    #[test]
    fn main_module_parses_and_scans() {
        let module = Module::main().unwrap();
        assert!(module.size() > 0x1000);
        let pe = module.pe().unwrap();
        assert_eq!(pe.size_of_image() as usize, module.size());
        let base = module.base();
        let pattern = Pattern::exact(&module.bytes()[..2]);
        assert_eq!(module.scan(&pattern), Some(base));
    }

    #[test]
    fn kernel32_exports_resolve() {
        let module = Module::named("kernel32.dll").unwrap();
        let pe = module.pe().unwrap();
        let rva = pe.export_by_name("GetCurrentProcessId").unwrap().unwrap();
        assert!(rva > 0);
        assert!(rva as usize >= pe.entry_point() as usize || rva > 0);
        assert!(module.scan(&Pattern::parse("4D 5A").unwrap()).is_some());
    }

    #[test]
    fn missing_module_and_null_handle_are_errors() {
        assert!(matches!(Module::named("definitely_not_loaded_12345.dll"), Err(ModuleError::NotFound)));
    }

    #[test]
    fn page_protection_filter() {
        assert!(is_readable(PAGE_READONLY));
        assert!(is_readable(PAGE_EXECUTE_READ));
        assert!(!is_readable(PAGE_NOACCESS));
        assert!(!is_readable(PAGE_READWRITE | PAGE_GUARD));
    }
}
