use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;

const CF_UNICODE: u32 = CF_UNICODETEXT.0 as u32;

pub fn clipboard_text() -> String {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODE).is_err() || OpenClipboard(None).is_err() {
            return String::new();
        }
        let text = read_open_clipboard();
        let _ = CloseClipboard();
        text
    }
}

unsafe fn read_open_clipboard() -> String {
    let Ok(handle) = (unsafe { GetClipboardData(CF_UNICODE) }) else {
        return String::new();
    };
    let global = HGLOBAL(handle.0);
    let ptr = unsafe { GlobalLock(global) } as *const u16;
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) });
    let _ = unsafe { GlobalUnlock(global) };
    text
}

pub fn set_clipboard_text(text: &str) -> bool {
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let ok = write_open_clipboard(text);
        let _ = CloseClipboard();
        ok
    }
}

unsafe fn write_open_clipboard(text: &str) -> bool {
    if unsafe { EmptyClipboard() }.is_err() {
        return false;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let Ok(handle) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) }) else {
        return false;
    };
    let ptr = unsafe { GlobalLock(handle) } as *mut u16;
    if ptr.is_null() {
        let _ = unsafe { GlobalFree(Some(handle)) };
        return false;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(handle);
    }
    match unsafe { SetClipboardData(CF_UNICODE, Some(HANDLE(handle.0))) } {
        Ok(_) => true,
        Err(_) => {
            let _ = unsafe { GlobalFree(Some(handle)) };
            false
        }
    }
}
