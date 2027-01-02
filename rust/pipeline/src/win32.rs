//! The Windows half of `game_area`: which window draws under the lobby's button, asked of user32 and dwmapi only.
#![allow(unsafe_code)]

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromPoint, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows::Win32::UI::WindowsAndMessaging::{
    ChildWindowFromPointEx, GetAncestor, GetClientRect, GetCursorPos, GetForegroundWindow, GetTopWindow, GetWindow, GetWindowLongW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT,
    GA_ROOT, GWL_EXSTYLE, GW_HWNDNEXT, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

use super::ScreenRect;

fn handle(value: isize) -> HWND {
    HWND(value as *mut core::ffi::c_void)
}

/// The top-level windows, front to back, as they are now: noted with each screenshot.
pub fn window_order() -> Vec<isize> {
    let mut order = Vec::new();
    // SAFETY: plain window-list queries on handles Windows hands back.
    let mut hwnd = unsafe { GetTopWindow(None) }.ok();
    while let Some(h) = hwnd.filter(|h| !h.is_invalid()) {
        if order.len() >= 4096 {
            break;
        }
        order.push(h.0 as isize);
        hwnd = unsafe { GetWindow(h, GW_HWNDNEXT) }.ok();
    }
    order
}

/// The innermost window of hwnd's own at (x, y), or hwnd itself.
fn innermost_at(mut hwnd: HWND, x: i32, y: i32) -> HWND {
    for _ in 0..16 {
        let mut point = POINT { x, y };
        // SAFETY: each call gets a live handle and pointers to locals.
        let child = unsafe {
            let _ = ScreenToClient(hwnd, &mut point);
            ChildWindowFromPointEx(hwnd, point, CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT)
        };
        if child.is_invalid() || child == hwnd {
            break;
        }
        hwnd = child;
    }
    hwnd
}

fn client_rect(hwnd: HWND) -> Option<ScreenRect> {
    // SAFETY: each call gets a window handle and pointers to locals.
    unsafe {
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client).ok()?;
        let mut corner = POINT { x: 0, y: 0 };
        let _ = ClientToScreen(hwnd, &mut corner);
        let (left, top) = (i64::from(corner.x), i64::from(corner.y));
        let (right, bottom) = (left + i64::from(client.right), top + i64::from(client.bottom));
        (right > left && bottom > top).then_some([left, top, right, bottom])
    }
}

fn cloaked(hwnd: HWND) -> bool {
    let mut value: i32 = 0;
    // SAFETY: DWMWA_CLOAKED writes one i32 into `value`.
    let asked = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut value as *mut i32).cast(), std::mem::size_of::<i32>() as u32)
    };
    asked.is_ok() && value != 0
}

fn takes(hwnd: HWND, x: i32, y: i32, own: u32) -> bool {
    // SAFETY: queries on a window handle; pointers to locals.
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || cloaked(hwnd) {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == own {
            return false;
        }
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if style & WS_EX_TRANSPARENT.0 != 0 && style & WS_EX_LAYERED.0 != 0 {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return false;
        }
        rect.left <= x && x < rect.right && rect.top <= y && y < rect.bottom
    }
}

/// The client area of what draws at (x, y): the innermost window there, this app's passed over. `order`: the
/// windows front to back at the screenshot (window_order); empty, as they are now. `innermost` false stops at the
/// top-level window.
pub fn window_rect_at(x: i32, y: i32, order: &[isize], innermost: bool) -> Option<ScreenRect> {
    let hwnd = top_at(x, y, order)?;
    client_rect(if innermost { innermost_at(hwnd, x, y) } else { hwnd })
}

/// The innermost window that draws at (x, y) now, this app's passed over, to ask `window_rect` about later.
pub fn window_at(x: i32, y: i32) -> Option<isize> {
    top_at(x, y, &[]).map(|hwnd| innermost_at(hwnd, x, y).0 as isize)
}

/// Where a window from `window_at` draws now, wherever it went; None once it is closed, hidden or minimised.
pub fn window_rect(hwnd: isize) -> Option<ScreenRect> {
    let window = handle(hwnd);
    // SAFETY: queries on a handle that may be stale; Windows answers false for those.
    let shown = unsafe { IsWindowVisible(window).as_bool() && !IsIconic(GetAncestor(window, GA_ROOT)).as_bool() };
    if shown { client_rect(window) } else { None }
}

/// The program in front, by its process number: another one each time the game starts. 0 for none.
pub fn front_program() -> u32 {
    let mut pid = 0u32;
    // SAFETY: asks for the window in front and writes its process into a local.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid
}

fn top_at(x: i32, y: i32, order: &[isize]) -> Option<HWND> {
    // SAFETY: as window_order.
    let own = unsafe { GetCurrentProcessId() };
    if order.is_empty() {
        let mut hwnd = unsafe { GetTopWindow(None) }.ok();
        while let Some(h) = hwnd.filter(|h| !h.is_invalid()) {
            if takes(h, x, y, own) {
                break;
            }
            hwnd = unsafe { GetWindow(h, GW_HWNDNEXT) }.ok();
        }
        hwnd.filter(|h| !h.is_invalid())
    } else {
        order.iter().map(|&h| handle(h)).find(|&h| unsafe { IsWindow(Some(h)) }.as_bool() && takes(h, x, y, own))
    }
}

/// The innermost window of hwnd's own that draws at (x, y), or hwnd itself; None when hwnd is not a shown window.
pub fn inner_rect_of(hwnd: isize, x: i32, y: i32) -> Option<ScreenRect> {
    let window = handle(hwnd);
    // SAFETY: queries on a handle that may be stale; Windows answers false for those.
    let shown = hwnd != 0
        && unsafe { IsWindow(Some(window)).as_bool() && IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() };
    if !shown {
        return None;
    }
    client_rect(innermost_at(window, x, y))
}

/// Whether a Direct3D program holds the screen in exclusive full screen, as Windows tells it.
pub fn exclusive_fullscreen() -> bool {
    // SAFETY: a state query with no arguments.
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| state == QUNS_RUNNING_D3D_FULL_SCREEN)
}

/// The whole screen (monitor) at (x, y), or the nearest one, in desktop pixels: what Qt's screenAt().geometry() is.
pub fn monitor_at(x: i32, y: i32) -> Option<ScreenRect> {
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: looks a monitor up by a point and reads its rect into a local.
    let found = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut info) };
    let r = info.rcMonitor;
    (found.as_bool() && r.right > r.left && r.bottom > r.top).then_some([r.left as i64, r.top as i64, r.right as i64, r.bottom as i64])
}

/// Where the pointer is, in desktop pixels.
pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut point = POINT::default();
    // SAFETY: fills a local point.
    unsafe { GetCursorPos(&mut point) }.ok().map(|()| (point.x, point.y))
}
