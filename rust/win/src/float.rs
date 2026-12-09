//! Small windows that float over the game (ui_notice's cards): topmost, never taking the focus, out of the
//! taskbar, and the screen's free area to place them in.
#![allow(unsafe_code)]

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW, GWLP_HWNDPARENT,
    GWL_EXSTYLE, GWL_STYLE, HWND_TOP, HWND_TOPMOST,
    SPI_GETWORKAREA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WS_BORDER, WS_CAPTION, WS_DLGFRAME, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_SYSMENU, WS_THICKFRAME,
};

/// ui_kit.Modal's window: no caption, border or resize frame (Qt.FramelessWindowHint), at (x, y) and `width` x `height`
/// desktop pixels. The frame change is applied with SWP_FRAMECHANGED, so the client area is the whole window.
pub fn frameless_at(hwnd: isize, x: i32, y: i32, width: i32, height: i32) -> bool {
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    let frame = (WS_CAPTION | WS_THICKFRAME | WS_BORDER | WS_DLGFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX).0 as isize;
    // SAFETY: reads and sets the style of a window handle the caller owns, then moves it.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style & !frame);
        SetWindowPos(hwnd, None, x, y, width, height, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE).is_ok()
    }
}

/// ui_kit.Modal(parent): the dialog `hwnd` belongs to the app's window `owner`, so it stays in front of it, goes with
/// it when it is minimised, and has no taskbar button of its own. True when `hwnd` is owned by `owner` afterwards.
pub fn owned_by(hwnd: isize, owner: isize) -> bool {
    let window = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: sets the owner of a window handle the caller owns to another window of the same app, raises it, reads it back.
    unsafe {
        if GetWindowLongPtrW(window, GWLP_HWNDPARENT) != owner {
            SetWindowLongPtrW(window, GWLP_HWNDPARENT, owner);
            // A new owner pulls the shown dialog down to just above it, behind any other app's window over the main
            // window (CI run 47608021752: the Explorer window 导出日志 opened hid the 使用声明 of the next start), so
            // it is raised again: to the top with its owner, and given the keys as a just-shown window has them.
            if IsWindowVisible(window).as_bool() {
                let _ = SetWindowPos(window, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                let _ = SetForegroundWindow(window);
            }
        }
        GetWindowLongPtrW(window, GWLP_HWNDPARENT) == owner
    }
}

/// Makes the window `hwnd` topmost, never activated, and a tool window (no taskbar button).
pub fn float_window(hwnd: isize) -> bool {
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: reads and sets the extended style of a window handle the caller owns, then raises it.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = (WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW).0 as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | wanted);
        SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).is_ok()
    }
}

/// Brings the app's own window back from the taskbar or the tray (the tray's 显示, a second launch): restored when
/// minimised, shown when hidden, in front. Slint's show() leaves a minimised window minimised, so 显示 did nothing.
/// True when it is on screen and not minimised afterwards.
pub fn bring_back(hwnd: isize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible, ShowWindow, SW_RESTORE, SW_SHOW};
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: shows and raises a window handle the caller owns.
    unsafe {
        let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
        // In front even from the background, as a second launch asks (ui.py _show_from_tray's bring_to_front):
        // a plain SetForegroundWindow only flashes the taskbar button then.
        crate::capture::bring_to_front(hwnd);
        IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool()
    }
}

/// Whether the window in front is one of this app's (Qt's ApplicationActive): false with the game in front.
pub fn foreground_is_ours() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut process = 0u32;
    // SAFETY: reads the foreground window's handle and the process that owns it into a local.
    unsafe {
        let front = GetForegroundWindow();
        if front.0.is_null() {
            return false;
        }
        GetWindowThreadProcessId(front, Some(&mut process));
    }
    process == std::process::id()
}

/// Whether the window is minimised (for the log).
pub fn minimised(hwnd: isize) -> bool {
    // SAFETY: reads the state of a window handle.
    unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(HWND(hwnd as *mut core::ffi::c_void)).as_bool() }
}

/// The primary screen's area without the taskbar, in logical pixels (x, y, width, height).
pub fn work_area() -> Option<(i32, i32, i32, i32)> {
    let mut rect = RECT::default();
    // SAFETY: SPI_GETWORKAREA writes one RECT into the local.
    let read = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut rect as *mut RECT as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    };
    read.ok()?;
    // SAFETY: no arguments.
    let dpi = unsafe { GetDpiForSystem() }.max(96) as f64;
    let logical = |v: i32| (f64::from(v) * 96.0 / dpi).round() as i32;
    Some((logical(rect.left), logical(rect.top), logical(rect.right - rect.left), logical(rect.bottom - rect.top)))
}

/// 直播画面 on Windows 11 (ui_stream: WindowDoesNotAcceptFocus there): never activated, so it has no taskbar button, as
/// in v1.0.1, while 直播姬 still lists and captures it (no tool window: streaming apps leave those out of their list).
/// Hidden and shown again without activating, so a button the taskbar already made goes. True when the style holds.
pub fn no_taskbar_button(hwnd: isize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW};
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: reads and sets the extended style of a window handle the caller owns, then hides and shows it.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = (style | WS_EX_NOACTIVATE.0 as isize) & !(WS_EX_APPWINDOW.0 as isize | WS_EX_TOOLWINDOW.0 as isize);
        if style != wanted {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
        GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_NOACTIVATE.0 as isize != 0
    }
}

/// A window put back behind every other window, without taking the focus (a window set always-on-bottom once comes to
/// the front when it is clicked or switched to, and Windows never sends it back).
pub fn to_bottom(hwnd: isize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::HWND_BOTTOM;
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: moves a window handle the caller owns in the z-order only.
    unsafe { SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).is_ok() }
}

/// 直播画面 on Windows 10, kept from the streamer's eyes while 直播姬 still captures it (Windows 10 keeps a capture up
/// to date only for a window on a screen): `way` is "alpha" (one step above see-through), "cloak" (DWM's cloak) or
/// "region" (an empty window region). True when Windows took it.
pub fn hide_from_screen(hwnd: isize, way: &str) -> bool {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
    use windows::Win32::UI::WindowsAndMessaging::{SetLayeredWindowAttributes, LWA_ALPHA, WS_EX_LAYERED};
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: changes how a window handle the caller owns is shown: its opacity, DWM cloak or region.
    unsafe {
        match way {
            "alpha" => {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
                SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 1, LWA_ALPHA).is_ok()
            }
            "cloak" => {
                let on: i32 = 1;
                DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, (&raw const on).cast(), size_of::<i32>() as u32).is_ok()
            }
            "region" => SetWindowRgn(hwnd, Some(CreateRectRgn(0, 0, 0, 0)), true) != 0,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsIconic, ShowWindow, SW_MINIMIZE, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };

    /// The tray's 显示 on a window the player minimised to go back to the game: it comes back, not left minimised.
    #[test]
    fn a_minimised_window_is_brought_back() {
        // SAFETY: a plain window of the system's STATIC class, made, minimised and destroyed here.
        let hwnd = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("bring back"), WS_OVERLAPPEDWINDOW, 100, 100, 320, 200, None, None, None, None)
        }
        .expect("a window");
        unsafe {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        }
        assert!(minimised(hwnd.0 as isize), "minimised first");
        assert!(bring_back(hwnd.0 as isize), "not brought back");
        assert!(!unsafe { IsIconic(hwnd) }.as_bool());
        // A window already up stays up.
        assert!(bring_back(hwnd.0 as isize));
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}
