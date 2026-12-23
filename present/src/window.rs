use core::ffi::c_void;
use std::mem::size_of;

use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClassNameW, GetClientRect, GetWindow, GetWindowLongPtrW,
    GetWindowThreadProcessId, IsWindowVisible, RegisterClassExW, SetWindowPos, GWL_EXSTYLE, GW_OWNER, HWND_TOPMOST,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_NCCREATE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

pub type RawHwnd = *mut c_void;

const OVERLAY_CLASS: PCWSTR = w!("ViceHookOverlay");

pub fn rank_window(cls: &str, visible: bool, ex_style: i32, owned: bool, area: i64) -> i64 {
    if !visible || owned || area <= 0 {
        return 0;
    }
    let hidden_flags = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as i32;
    if ex_style & hidden_flags != 0 {
        return 0;
    }
    if cls == "ViceHookOverlay" || cls == "ConsoleWindowClass" || cls == "larp-backdrop" {
        return 0;
    }
    if cls == "sgaWindowClass" {
        area + (1i64 << 40)
    } else {
        area
    }
}

struct Best {
    hwnd: HWND,
    rank: i64,
}

unsafe extern "system" fn look(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != GetCurrentProcessId() {
        return true.into();
    }
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf).max(0) as usize;
    let cls = String::from_utf16_lossy(&buf[..n]);
    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect).is_err() {
        return true.into();
    }
    let area = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
    let visible = IsWindowVisible(hwnd).as_bool();
    let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as i32;
    let owned = GetWindow(hwnd, GW_OWNER).is_ok();
    let rank = rank_window(&cls, visible, ex_style, owned, area);
    let best = &mut *(lparam.0 as *mut Best);
    if rank > best.rank {
        best.hwnd = hwnd;
        best.rank = rank;
    }
    true.into()
}

pub fn find_game_window() -> Option<RawHwnd> {
    let mut best = Best {
        hwnd: HWND::default(),
        rank: 0,
    };
    let lparam = LPARAM((&mut best as *mut Best) as isize);
    if unsafe { windows::Win32::UI::WindowsAndMessaging::EnumWindows(Some(look), lparam) }.is_err() {
        return None;
    }
    if best.rank > 0 && !best.hwnd.0.is_null() {
        Some(best.hwnd.0)
    } else {
        None
    }
}

pub fn game_client_area(raw: RawHwnd) -> Option<(i32, i32, i32, i32)> {
    if raw.is_null() {
        return None;
    }
    let hwnd = HWND(raw);
    let mut rect = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rect) }.ok()?;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 {
        return None;
    }
    let mut origin = POINT { x: 0, y: 0 };
    if !unsafe { ClientToScreen(hwnd, &mut origin) }.as_bool() {
        return None;
    }
    Some((origin.x, origin.y, width, height))
}

pub fn client_size(raw: RawHwnd) -> Option<(i32, i32)> {
    game_client_area(raw).map(|(_, _, w, h)| (w, h))
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        return LRESULT(1);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn create_overlay_window() -> windows::core::Result<HWND> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let instance = windows::Win32::Foundation::HINSTANCE(module.0);
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(overlay_proc);
        wc.hInstance = instance;
        wc.lpszClassName = OVERLAY_CLASS;
        let _ = RegisterClassExW(&wc);
        let ex_style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        CreateWindowExW(
            ex_style,
            OVERLAY_CLASS,
            w!("VI:MP Overlay"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

#[allow(dead_code)]
pub fn place_overlay(hwnd: HWND, x: i32, y: i32, width: i32, height: i32) -> windows::core::Result<()> {
    unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW) }
}

pub fn hide_window(hwnd: HWND) {
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
        );
    }
}

pub fn show_window(hwnd: HWND) {
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_skips_overlay_console_backdrop_owned_and_invisible() {
        assert_eq!(rank_window("ViceHookOverlay", true, 0, false, 1920 * 1080), 0);
        assert_eq!(rank_window("ConsoleWindowClass", true, 0, false, 1920 * 1080), 0);
        assert_eq!(rank_window("larp-backdrop", true, 0, false, 3840 * 2160), 0);
        assert_eq!(rank_window("sgaWindowClass", false, 0, false, 1920 * 1080), 0);
        assert_eq!(rank_window("sgaWindowClass", true, 0, true, 1920 * 1080), 0);
        assert_eq!(rank_window("sgaWindowClass", true, WS_EX_NOACTIVATE.0 as i32, false, 100), 0);
        assert_eq!(rank_window("sgaWindowClass", true, WS_EX_TOOLWINDOW.0 as i32, false, 100), 0);
        assert_eq!(rank_window("Other", true, 0, false, 0), 0);
    }

    #[test]
    fn rank_prefers_the_game_class_over_larger_windows() {
        let game = rank_window("sgaWindowClass", true, 0, false, 1280 * 720);
        let big = rank_window("SomeLauncher", true, 0, false, 2560 * 1440);
        assert!(game > big);
        assert_eq!(game, 1280 * 720 + (1i64 << 40));
        assert_eq!(big, 2560 * 1440);
    }

    #[test]
    fn client_area_rejects_null_windows() {
        assert!(game_client_area(std::ptr::null_mut()).is_none());
        assert!(client_size(std::ptr::null_mut()).is_none());
    }
}
