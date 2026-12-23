use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use vimp_client::config::{option_value, Ini};
use vimp_client::serverlist::{list_command, parse, play_command};
use vimp_client::failure_from_dry_run;
use vimp_client::lobby::{
    start_detached_error, REFRESH_ERROR_EMPTY, REFRESH_ERROR_HOST_MISSING, REFRESH_ERROR_NO_START,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, SetHandleInformation, ERROR_SUCCESS, GENERIC_WRITE, HANDLE,
    HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetFileInformationByHandleEx, ReadFile, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL,
    FILE_BASIC_INFO, FILE_ID_INFO, FILE_SHARE_READ, FILE_SHARE_WRITE, FileBasicInfo, FileIdInfo,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Pipes::{CreatePipe, PeekNamedPipe};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess, InitializeProcThreadAttributeList,
    TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject, CREATE_BREAKAWAY_FROM_JOB,
    CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    STARTUPINFOW,
};

const CAPTURE_LIMIT: usize = 1 << 20;
const CAPTURE_TIMEOUT_MS: u64 = 20_000;
pub const WAIT_TIMEOUT_VALUE: u32 = WAIT_TIMEOUT;
pub const WAIT_EXITED_VALUE: u32 = WAIT_OBJECT_0;

#[derive(Debug, Clone)]
pub struct RefreshDone {
    pub list: Vec<vimp_client::serverlist::Server>,
    pub error: String,
}

#[derive(Debug)]
pub struct StartDone {
    pub addr: String,
    pub process: Option<usize>,
    pub why: String,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn host_exe(ini_path: Option<&Path>) -> Option<PathBuf> {
    let ini = ini_path.and_then(Ini::read);
    let raw = option_value(ini.as_ref(), "nui_host")?;
    if raw.is_empty() {
        return None;
    }
    let path = PathBuf::from(raw);
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

pub fn layer_exe() -> String {
    let mut buffer = vec![0u16; 260];
    loop {
        let written = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        if written == 0 {
            return String::new();
        }
        if written < buffer.len() {
            return String::from_utf16_lossy(&buffer[..written]);
        }
        if buffer.len() >= 32768 {
            return String::new();
        }
        buffer.resize(buffer.len() * 2, 0);
    }
}

pub fn capture(cmd: &str) -> Option<(String, i32)> {
    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: 1,
    };
    let mut rd: HANDLE = std::ptr::null_mut();
    let mut wr: HANDLE = std::ptr::null_mut();
    if unsafe { CreatePipe(&mut rd, &mut wr, &sa, 0) } == 0 {
        return None;
    }
    unsafe { SetHandleInformation(rd, HANDLE_FLAG_INHERIT, 0) };
    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    si.dwFlags = STARTF_USESTDHANDLES;
    si.hStdOutput = wr;
    si.hStdError = wr;
    si.hStdInput = std::ptr::null_mut();
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let mut line = wide(cmd);
    let ok = unsafe {
        CreateProcessW(
            std::ptr::null(),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            CREATE_NO_WINDOW,
            std::ptr::null(),
            std::ptr::null(),
            &si,
            &mut pi,
        )
    };
    unsafe { CloseHandle(wr) };
    if ok == 0 {
        unsafe { CloseHandle(rd) };
        return None;
    }
    let until = unsafe { GetTickCount64() } + CAPTURE_TIMEOUT_MS;
    let mut out = String::new();
    let mut buf = [0u8; 4096];
    while unsafe { GetTickCount64() } < until {
        let mut avail: u32 = 0;
        if unsafe { PeekNamedPipe(rd, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut avail, std::ptr::null_mut()) } == 0 {
            break;
        }
        if avail == 0 {
            if unsafe { WaitForSingleObject(pi.hProcess, 50) } == WAIT_OBJECT_0 {
                let more = unsafe {
                    PeekNamedPipe(rd, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut avail, std::ptr::null_mut())
                };
                if more == 0 || avail == 0 {
                    break;
                }
            }
            continue;
        }
        let mut got: u32 = 0;
        let to_read = avail.min(buf.len() as u32);
        let read = unsafe { ReadFile(rd, buf.as_mut_ptr(), to_read, &mut got, std::ptr::null_mut()) };
        if read == 0 || got == 0 {
            break;
        }
        out.push_str(&String::from_utf8_lossy(&buf[..got as usize]));
        if out.len() > CAPTURE_LIMIT {
            break;
        }
    }
    let mut code: u32 = u32::MAX;
    if unsafe { WaitForSingleObject(pi.hProcess, 0) } != WAIT_OBJECT_0 {
        unsafe { TerminateProcess(pi.hProcess, 1) };
    } else {
        unsafe { GetExitCodeProcess(pi.hProcess, &mut code) };
    }
    unsafe {
        CloseHandle(pi.hProcess);
        CloseHandle(pi.hThread);
        CloseHandle(rd);
    }
    Some((out, code as i32))
}

pub fn start_detached(cmd: &str, log_path: &str) -> Result<usize, u32> {
    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: 1,
    };
    let log_path_w = wide(log_path);
    let log = unsafe {
        CreateFileW(
            log_path_w.as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            &sa,
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut attrs: Vec<usize> = Vec::new();
    let mut initialized = false;
    let mut flags = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
    let mut inherit = 0i32;
    if log != INVALID_HANDLE_VALUE {
        let mut size: usize = 0;
        unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut size) };
        let words = size.div_ceil(std::mem::size_of::<usize>()).max(1);
        attrs = vec![0usize; words];
        let list = attrs.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;
        if unsafe { InitializeProcThreadAttributeList(list, 1, 0, &mut size) } != 0 {
            initialized = true;
            let handle_value = log;
            let updated = unsafe {
                UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                    &handle_value as *const HANDLE as *const c_void,
                    std::mem::size_of::<HANDLE>(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                )
            };
            if updated != 0 {
                si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
                si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
                si.StartupInfo.hStdOutput = log;
                si.StartupInfo.hStdError = log;
                si.lpAttributeList = list;
                flags |= EXTENDED_STARTUPINFO_PRESENT;
                inherit = 1;
            }
        }
    }
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let startup = &si as *const STARTUPINFOEXW as *const STARTUPINFOW;
    let mut line = wide(cmd);
    let mut ok = unsafe {
        CreateProcessW(
            std::ptr::null(),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            inherit,
            flags | CREATE_BREAKAWAY_FROM_JOB,
            std::ptr::null(),
            std::ptr::null(),
            startup,
            &mut pi,
        )
    };
    if ok == 0 {
        line = wide(cmd);
        ok = unsafe {
            CreateProcessW(
                std::ptr::null(),
                line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                inherit,
                flags,
                std::ptr::null(),
                std::ptr::null(),
                startup,
                &mut pi,
            )
        };
    }
    let error = if ok != 0 { ERROR_SUCCESS } else { unsafe { GetLastError() } };
    if initialized {
        unsafe { DeleteProcThreadAttributeList(attrs.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST) };
    }
    if log != INVALID_HANDLE_VALUE {
        unsafe { CloseHandle(log) };
    }
    if ok == 0 {
        return Err(error);
    }
    unsafe { CloseHandle(pi.hThread) };
    Ok(pi.hProcess as usize)
}

pub fn close_process(handle: usize) {
    if handle != 0 {
        unsafe { CloseHandle(handle as HANDLE) };
    }
}

pub fn wait_process(handle: usize, timeout_ms: u32) -> u32 {
    if handle == 0 {
        return u32::MAX;
    }
    unsafe { WaitForSingleObject(handle as HANDLE, timeout_ms) }
}

pub fn exit_code(handle: usize) -> Option<u32> {
    if handle == 0 {
        return None;
    }
    let mut code: u32 = 0;
    if unsafe { GetExitCodeProcess(handle as HANDLE, &mut code) } == 0 {
        None
    } else {
        Some(code)
    }
}

pub fn terminate_self() -> Result<(), u32> {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess as Terminate};
    if unsafe { Terminate(GetCurrentProcess(), 0) } == 0 {
        Err(unsafe { GetLastError() })
    } else {
        Ok(())
    }
}

pub fn refresh_worker(ini_path: Option<PathBuf>) -> RefreshDone {
    let Some(host) = host_exe(ini_path.as_deref()) else {
        return RefreshDone {
            list: Vec::new(),
            error: REFRESH_ERROR_HOST_MISSING.to_string(),
        };
    };
    let host = host.to_string_lossy().into_owned();
    let cmd = list_command(&host);
    match capture(&cmd) {
        None => RefreshDone {
            list: Vec::new(),
            error: REFRESH_ERROR_NO_START.to_string(),
        },
        Some((out, _code)) => {
            let list = parse(&out);
            let error = if list.is_empty() {
                REFRESH_ERROR_EMPTY.to_string()
            } else {
                String::new()
            };
            RefreshDone { list, error }
        }
    }
}

pub fn start_worker(host: String, addr: String, layer: String, log_path: String) -> StartDone {
    let cmd = play_command(&host, &addr, &layer, std::process::id());
    let mut why = String::new();
    let mut process = None;
    match capture(&format!("{cmd} --dry-run")) {
        None => why = REFRESH_ERROR_NO_START.to_string(),
        Some((out, code)) => {
            if code != 0 {
                why = failure_from_dry_run(code, &out);
            } else {
                match start_detached(&cmd, &log_path) {
                    Ok(handle) => process = Some(handle),
                    Err(error) => why = start_detached_error(error),
                }
            }
        }
    }
    StartDone { addr, process, why }
}

static OWN_MARKER: AtomicBool = AtomicBool::new(false);

fn log_base(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) => &name[..dot],
        None => name,
    }
}

fn marker_path(log_path: &Path) -> PathBuf {
    let file_name = log_path.file_name().and_then(|n| n.to_str()).unwrap_or("ViceHook.log");
    log_path.with_file_name(format!("{}-sesion.txt", log_base(file_name)))
}

fn log_identity(log_path: &Path) -> Option<(u64, [u8; 16], i64)> {
    let file = OpenOptions::new().read(true).write(true).open(log_path).ok()?;
    let handle = file.as_raw_handle() as HANDLE;
    let mut id: FILE_ID_INFO = unsafe { std::mem::zeroed() };
    let mut basic: FILE_BASIC_INFO = unsafe { std::mem::zeroed() };
    let id_ok = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            &mut id as *mut FILE_ID_INFO as *mut c_void,
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    };
    let basic_ok = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileBasicInfo,
            &mut basic as *mut FILE_BASIC_INFO as *mut c_void,
            std::mem::size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    if id_ok == 0 || basic_ok == 0 || basic.CreationTime <= 0 {
        return None;
    }
    Some((id.VolumeSerialNumber, id.FileId.Identifier, basic.CreationTime))
}

fn identity_line(volume: u64, index: [u8; 16], created: i64) -> Option<String> {
    let mut present = false;
    let mut hex = String::with_capacity(32);
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    for b in index {
        present |= b != 0;
        hex.push(DIGITS[(b >> 4) as usize] as char);
        hex.push(DIGITS[(b & 15) as usize] as char);
    }
    if !present || created <= 0 {
        return None;
    }
    Some(format!("{volume}:{hex}:{created}"))
}

pub fn write_session_marker(log_path: &Path) {
    OWN_MARKER.store(false, Ordering::Release);
    let path = marker_path(log_path);
    if let Ok(mut file) = OpenOptions::new().create(true).write(true).truncate(true).open(&path) {
        if file.write_all(b"VI:MP is running (no log origin available).\n").is_ok() {
            OWN_MARKER.store(true, Ordering::Release);
        }
    }
}

pub fn mark_switch_intent(log_path: &Path) {
    if !OWN_MARKER.load(Ordering::Acquire) {
        return;
    }
    let Some((volume, index, created)) = log_identity(log_path) else {
        return;
    };
    let Some(id) = identity_line(volume, index, created) else {
        return;
    };
    let line = format!("VI:MP switch intent 1 {id}\n");
    if let Ok(mut file) = OpenOptions::new().append(true).open(marker_path(log_path)) {
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_name_strips_the_log_extension() {
        let p = marker_path(Path::new("C:\\mods\\ViceHook.log"));
        assert_eq!(p, PathBuf::from("C:\\mods\\ViceHook-sesion.txt"));
        assert_eq!(marker_path(Path::new("C:\\mods\\vimp")), PathBuf::from("C:\\mods\\vimp-sesion.txt"));
        assert_eq!(log_base("vimp-prototype.log"), "vimp-prototype");
    }

    #[test]
    fn capture_reads_output_and_exit_code() {
        let (out, code) = capture("cmd.exe /C echo lobby-test").expect("capture starts cmd");
        assert_eq!(code, 0);
        assert!(out.contains("lobby-test"), "{out:?}");
        let (_, code) = capture("cmd.exe /C exit 7").expect("capture starts cmd");
        assert_eq!(code, 7);
    }

    #[test]
    fn session_marker_records_switch_intent() {
        let dir = std::env::temp_dir().join(format!("vimp-marker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("ViceHook.log");
        std::fs::write(&log, "[00:00:00.000] test\n").unwrap();
        write_session_marker(&log);
        mark_switch_intent(&log);
        let marker = std::fs::read_to_string(marker_path(&log)).unwrap();
        let lines: Vec<&str> = marker.lines().collect();
        assert_eq!(lines[0], "VI:MP is running (no log origin available).");
        assert!(lines.len() == 2 && lines[1].starts_with("VI:MP switch intent 1 "), "{marker:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
