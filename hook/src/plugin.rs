use std::fs;
use std::path::{Path, PathBuf};

pub fn discover_asi(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("asi"))
        })
        .collect();
    found.sort_by_key(|path| path.file_name().map(|name| name.to_string_lossy().to_ascii_lowercase()));
    found
}

pub fn shadow_dir_for(root: &Path, pid: u32, generation: u32) -> PathBuf {
    root.join(format!("{pid}-{generation}"))
}

pub fn prepare_plugins(
    dir: &Path,
    shadow_root: Option<&Path>,
    pid: u32,
    generation: u32,
) -> Vec<(String, PathBuf)> {
    let copies = shadow_root.map(|root| {
        let target = shadow_dir_for(root, pid, generation);
        let _ = fs::create_dir_all(&target);
        target
    });
    let mut prepared = Vec::new();
    for path in discover_asi(dir) {
        let name = path
            .file_name()
            .map(|part| part.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut load_path = path.clone();
        if let Some(copies) = &copies {
            let copy = copies.join(&name);
            if fs::copy(&path, &copy).is_ok() {
                load_path = copy;
            }
        }
        prepared.push((name, load_path));
    }
    prepared
}

pub fn sweep_shadows(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let file_type = entry.file_type();
        if !file_type.map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if text.starts_with('.') {
            continue;
        }
        let dir = entry.path();
        if let Ok(files) = fs::read_dir(&dir) {
            for file in files.flatten() {
                if file.file_type().map(|kind| kind.is_file()).unwrap_or(false) {
                    let _ = fs::remove_file(file.path());
                }
            }
        }
        let _ = fs::remove_dir(&dir);
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::detour::RawDetour;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicPtr, Ordering};
    use std::sync::{Mutex, OnceLock, RwLock};
    use windows_sys::Win32::Foundation::{
        FreeLibrary, SetLastError, ERROR_INSUFFICIENT_BUFFER, HMODULE,
    };
    use windows_sys::Win32::Globalization::{WideCharToMultiByte, CP_ACP};
    use windows_sys::Win32::System::LibraryLoader::{
        AddDllDirectory, GetModuleHandleW, GetProcAddress, LoadLibraryExW,
        LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
    };
    use windows_sys::Win32::System::ProcessStatus::{GetModuleInformation, MODULEINFO};

    #[derive(Debug, Clone)]
    pub struct Plugin {
        pub module: HMODULE,
        pub name: String,
        pub lo: usize,
        pub hi: usize,
    }

    unsafe impl Send for Plugin {}
    unsafe impl Sync for Plugin {}

    struct ShadowInfo {
        hook_dir: Vec<u16>,
        shadow_root: Vec<u16>,
    }

    static SHADOW: RwLock<Option<ShadowInfo>> = RwLock::new(None);
    static MODW_ORIG: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    static MODA_ORIG: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    static MOD_HOOKS: OnceLock<Mutex<Vec<RawDetour>>> = OnceLock::new();

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn wide_no_nul(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn wide_starts_with_ignore_case(path: &[u16], prefix: &[u16]) -> bool {
        path.len() >= prefix.len()
            && path
                .iter()
                .zip(prefix.iter())
                .all(|(&a, &b)| a == b || (a < 128 && b < 128 && (a as u8).eq_ignore_ascii_case(&(b as u8))))
    }

    fn unshadow_wide(path: &[u16]) -> Option<Vec<u16>> {
        let guard = SHADOW.read().ok()?;
        let info = guard.as_ref()?;
        if !wide_starts_with_ignore_case(path, &info.shadow_root) {
            return None;
        }
        let slash = path.iter().rposition(|&unit| unit == b'\\' as u16 || unit == b'/' as u16)?;
        let mut out = info.hook_dir.clone();
        out.extend_from_slice(&path[slash..]);
        Some(out)
    }

    fn copy_out_wide(source: &[u16], buffer: *mut u16, size: u32) -> u32 {
        if size == 0 {
            unsafe { SetLastError(ERROR_INSUFFICIENT_BUFFER) };
            return 0;
        }
        let size = size as usize;
        if source.len() < size {
            unsafe {
                std::ptr::copy_nonoverlapping(source.as_ptr(), buffer, source.len());
                *buffer.add(source.len()) = 0;
            }
            source.len() as u32
        } else {
            unsafe {
                std::ptr::copy_nonoverlapping(source.as_ptr(), buffer, size - 1);
                *buffer.add(size - 1) = 0;
                SetLastError(ERROR_INSUFFICIENT_BUFFER);
            }
            size as u32
        }
    }

    fn copy_out_ansi(source: &[u8], buffer: *mut u8, size: u32) -> u32 {
        if size == 0 {
            unsafe { SetLastError(ERROR_INSUFFICIENT_BUFFER) };
            return 0;
        }
        let size = size as usize;
        if source.len() < size {
            unsafe {
                std::ptr::copy_nonoverlapping(source.as_ptr(), buffer, source.len());
                *buffer.add(source.len()) = 0;
            }
            source.len() as u32
        } else {
            unsafe {
                std::ptr::copy_nonoverlapping(source.as_ptr(), buffer, size - 1);
                *buffer.add(size - 1) = 0;
                SetLastError(ERROR_INSUFFICIENT_BUFFER);
            }
            size as u32
        }
    }

    type ModuleNameW = unsafe extern "system" fn(HMODULE, *mut u16, u32) -> u32;
    type ModuleNameA = unsafe extern "system" fn(HMODULE, *mut u8, u32) -> u32;

    fn shadowed_wide(module: HMODULE) -> Option<Vec<u16>> {
        let original = MODW_ORIG.load(Ordering::Acquire);
        if original.is_null() {
            return None;
        }
        let f: ModuleNameW = unsafe { std::mem::transmute(original) };
        let mut tmp = [0u16; 1024];
        let n = unsafe { f(module, tmp.as_mut_ptr(), tmp.len() as u32) } as usize;
        if n == 0 || n >= tmp.len() {
            return None;
        }
        unshadow_wide(&tmp[..n])
    }

    unsafe extern "system" fn hk_module_name_w(module: HMODULE, buffer: *mut u16, size: u32) -> u32 {
        if let Some(real) = shadowed_wide(module) {
            return copy_out_wide(&real, buffer, size);
        }
        let original = MODW_ORIG.load(Ordering::Acquire);
        if original.is_null() {
            return 0;
        }
        let f: ModuleNameW = std::mem::transmute(original);
        f(module, buffer, size)
    }

    unsafe extern "system" fn hk_module_name_a(module: HMODULE, buffer: *mut u8, size: u32) -> u32 {
        if let Some(real) = shadowed_wide(module) {
            let units: Vec<u16> = real
                .iter()
                .copied()
                .chain(std::iter::once(0))
                .collect();
            let mut ansi = vec![0u8; units.len() * 4 + 4];
            let n = WideCharToMultiByte(
                CP_ACP,
                0,
                units.as_ptr(),
                -1,
                ansi.as_mut_ptr(),
                ansi.len() as i32,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            if n > 0 {
                let bytes = &ansi[..(n as usize).saturating_sub(1)];
                return copy_out_ansi(bytes, buffer, size);
            }
        }
        let original = MODA_ORIG.load(Ordering::Acquire);
        if original.is_null() {
            return 0;
        }
        let f: ModuleNameA = std::mem::transmute(original);
        f(module, buffer, size)
    }

    pub fn install_shadow_hook(hook_dir: &Path, shadow_root: &Path) -> bool {
        let kernelbase = unsafe { GetModuleHandleW(wide("kernelbase.dll").as_ptr()) };
        if kernelbase.is_null() {
            crate::logf!("plugin: kernelbase.dll is not loaded; plugins load in place");
            return false;
        }
        let target_w = unsafe { GetProcAddress(kernelbase, c"GetModuleFileNameW".as_ptr().cast()) };
        let target_a = unsafe { GetProcAddress(kernelbase, c"GetModuleFileNameA".as_ptr().cast()) };
        let (Some(target_w), Some(target_a)) = (target_w, target_a) else {
            crate::logf!("plugin: GetModuleFileName exports not found; plugins load in place");
            return false;
        };
        let Ok(mut hook_w) = (unsafe { RawDetour::new(target_w as *const u8, hk_module_name_w as *const u8) }) else {
            crate::logf!("plugin: could not prepare GetModuleFileNameW detour");
            return false;
        };
        let Ok(mut hook_a) = (unsafe { RawDetour::new(target_a as *const u8, hk_module_name_a as *const u8) }) else {
            crate::logf!("plugin: could not prepare GetModuleFileNameA detour");
            return false;
        };
        MODW_ORIG.store(hook_w.trampoline() as *mut c_void, Ordering::Release);
        MODA_ORIG.store(hook_a.trampoline() as *mut c_void, Ordering::Release);
        if hook_w.enable().is_err() || hook_a.enable().is_err() {
            crate::logf!("plugin: GetModuleFileName detour did not enable; plugins load in place");
            MODW_ORIG.store(std::ptr::null_mut(), Ordering::Release);
            MODA_ORIG.store(std::ptr::null_mut(), Ordering::Release);
            return false;
        }
        let hook_dir_wide = wide_no_nul(&hook_dir.to_string_lossy());
        let shadow_root_wide = wide_no_nul(&shadow_root.to_string_lossy());
        if let Ok(mut guard) = SHADOW.write() {
            *guard = Some(ShadowInfo {
                hook_dir: hook_dir_wide,
                shadow_root: shadow_root_wide,
            });
        }
        if let Ok(mut hooks) = MOD_HOOKS.get_or_init(|| Mutex::new(Vec::new())).lock() {
            hooks.push(hook_w);
            hooks.push(hook_a);
        }
        true
    }

    pub fn add_search_directory(dir: &Path) {
        let path = wide(&dir.to_string_lossy());
        unsafe {
            AddDllDirectory(path.as_ptr());
        }
    }

    pub fn load_one(name: &str, path: &Path) -> Option<Plugin> {
        let load_path = wide(&path.to_string_lossy());
        let module = unsafe {
            LoadLibraryExW(
                load_path.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        };
        if module.is_null() {
            crate::logf!(
                "plugin {name} did not load (Windows error {})",
                unsafe { windows_sys::Win32::Foundation::GetLastError() }
            );
            return None;
        }
        let mut info = MODULEINFO {
            lpBaseOfDll: std::ptr::null_mut(),
            SizeOfImage: 0,
            EntryPoint: std::ptr::null_mut(),
        };
        let lo = if unsafe {
            GetModuleInformation(
                windows_sys::Win32::System::Threading::GetCurrentProcess(),
                module,
                &mut info,
                std::mem::size_of::<MODULEINFO>() as u32,
            )
        } != 0
        {
            let lo = info.lpBaseOfDll as usize;
            Some((lo, lo + info.SizeOfImage as usize))
        } else {
            None
        };
        let (lo, hi) = lo.unwrap_or((0, 0));
        crate::logf!("plugin {name} loaded at 0x{lo:X}");
        Some(Plugin { module, name: name.to_string(), lo, hi })
    }

    pub fn free_one(plugin: Plugin) {
        unsafe {
            FreeLibrary(plugin.module);
        }
    }

    pub fn prepare_with_shadow(
        dir: &Path,
        shadow_root: Option<&Path>,
        pid: u32,
        generation: u32,
    ) -> Vec<(String, PathBuf)> {
        prepare_plugins(dir, shadow_root, pid, generation)
    }
}

#[cfg(windows)]
pub use windows::{
    add_search_directory, free_one, install_shadow_hook, load_one, prepare_with_shadow, Plugin,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vimp-hook-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discover_finds_only_asi_sorted() {
        let dir = temp_dir("discover");
        let other = dir.join("nested");
        fs::create_dir_all(&other).unwrap();
        fs::write(dir.join("b.ASI"), b"b").unwrap();
        fs::write(dir.join("a.asi"), b"a").unwrap();
        fs::write(dir.join("c.dll"), b"c").unwrap();
        fs::write(dir.join("d.asi.bak"), b"d").unwrap();
        let found = discover_asi(&dir);
        let names: Vec<String> = found
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.asi".to_string(), "b.ASI".to_string()]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn prepare_copies_plugins_to_shadow_folder_and_falls_back() {
        let dir = temp_dir("prepare");
        let root = temp_dir("shadow");
        fs::write(dir.join("one.asi"), b"payload").unwrap();
        let prepared = prepare_plugins(&dir, Some(&root), 42, 3);
        assert_eq!(prepared.len(), 1);
        assert_eq!(prepared[0].0, "one.asi");
        let target = shadow_dir_for(&root, 42, 3).join("one.asi");
        assert_eq!(prepared[0].1, target);
        assert_eq!(fs::read(&target).unwrap(), b"payload");
        let in_place = prepare_plugins(&dir, None, 42, 4);
        assert_eq!(in_place[0].1, dir.join("one.asi"));
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn sweep_removes_old_shadow_dirs_and_keeps_files() {
        let root = temp_dir("sweep");
        let old = shadow_dir_for(&root, 1, 1);
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("x.asi"), b"x").unwrap();
        let current = shadow_dir_for(&root, 1, 2);
        fs::create_dir_all(&current).unwrap();
        fs::write(current.join("y.asi"), b"y").unwrap();
        fs::write(root.join("loose.txt"), b"keep").unwrap();
        sweep_shadows(&root);
        assert!(!old.exists());
        assert!(!current.exists());
        assert!(root.join("loose.txt").exists());
        let _ = fs::remove_dir_all(root);
    }
}
