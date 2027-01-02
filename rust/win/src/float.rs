//! Small windows that float over the game (the notice cards): topmost, never taking the focus, out of the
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

/// A dialog's window: no caption, border or resize frame, at (x, y) and `width` x `height` desktop pixels.
/// The frame change is applied with SWP_FRAMECHANGED, so the client area is the whole window.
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

/// The dialog `hwnd` belongs to the app's window `owner`, so it stays in front of it, goes with
/// it when it is minimised, and has no taskbar button of its own. True when `hwnd` is owned by `owner` afterwards.
pub fn owned_by(hwnd: isize, owner: isize) -> bool {
    let window = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: sets the owner of a window handle the caller owns to another window of the same app, raises it, reads it back.
    unsafe {
        if GetWindowLongPtrW(window, GWLP_HWNDPARENT) != owner {
            SetWindowLongPtrW(window, GWLP_HWNDPARENT, owner);
            // A new owner pulls the shown dialog down to just above it, behind any other app's window over the main
            // window (CI run 47608021752: the Explorer window 导出日志 opened hid the 使用声明 of the next start), so
            // it is raised again: to the top with its owner, and given the keys as a just-shown window has them. Only
            // while this app is in front: a dialog owned a frame after it opened (ui_dialogs::into_sight) took the
            // front from the game, and from the window the player had just raised over it.
            if IsWindowVisible(window).as_bool() {
                let _ = SetWindowPos(window, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                if ours_in_front() {
                    let _ = SetForegroundWindow(window);
                }
            }
        }
        GetWindowLongPtrW(window, GWLP_HWNDPARENT) == owner
    }
}

/// The main window takes clicks and keys, or none while a dialog lies over it. Windows is asked how it is now: its
/// own dialogs (上传's open-file one) turn their owner on again as they close.
pub fn enable(hwnd: isize, on: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled};
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: reads and sets whether a window handle the caller owns takes input.
    unsafe {
        if IsWindowEnabled(hwnd).as_bool() != on {
            let _ = EnableWindow(hwnd, on);
        }
    }
}

/// The front goes from the window `from`, about to close, to the app's window `to`; nothing when `from` has not got it.
pub fn pass_front(from: isize, to: isize) {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: reads which window is in front and raises a window handle the caller owns.
    unsafe {
        if GetForegroundWindow().0 as isize == from {
            let _ = SetForegroundWindow(HWND(to as *mut core::ffi::c_void));
        }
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
        // In front even from the background, as a second launch asks:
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

/// 直播画面 with its taskbar button or without one: without, it is made never to take the focus, as in v1.0.1, and
/// streaming apps still list it (no tool window: they leave those out of their list). Hidden and shown again without
/// activating, so the taskbar looks at it anew. True when the style holds.
pub fn taskbar_button(hwnd: isize, button: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW};
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: reads and sets the extended style of a window handle the caller owns, then hides and shows it.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let never = if button { style & !(WS_EX_NOACTIVATE.0 as isize) } else { style | WS_EX_NOACTIVATE.0 as isize };
        let wanted = never & !(WS_EX_APPWINDOW.0 as isize | WS_EX_TOOLWINDOW.0 as isize);
        if style != wanted {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
        (GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_NOACTIVATE.0 as isize == 0) == button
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

/// A minimised window shown again behind every other one, without taking the focus; true when it was minimised.
pub fn back_behind(hwnd: isize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
    if !minimised(hwnd) {
        return false;
    }
    // SAFETY: shows a window handle the caller owns.
    let _ = unsafe { ShowWindow(HWND(hwnd as *mut core::ffi::c_void), SW_SHOWNOACTIVATE) };
    to_bottom(hwnd);
    true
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

/// A dialog stays out of sight until it is laid over the main window and drawn there. Windows played its open
/// animation (the gray growing from the middle) on the dialog's first, unplaced frame, then the dialog jumped into place
/// and showed a second time. `hide_next_window` arms a hook on this thread: every top-level window made on it until
/// `reveal` is cloaked (DWM keeps it off the screen while it is shown, moved and drawn) with no open animation. Not only
/// the next one: other windows can be made in the same step, and every one is shown again with the dialog. A window whose
/// title starts with `spared` (the main window, made at the first start in the same step as its first dialog) is never
/// cloaked: hidden only until the dialog came, Windows 10 still let clicks on its tabs go nowhere (CI runs 48033293763,
/// 48045193718).
pub fn hide_next_window(spared: &str) {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowsHookExW, WH_CBT};
    SPARED.with(|kept| *kept.borrow_mut() = spared.encode_utf16().collect());
    if HOOK.with(|kept| kept.get()) != 0 {
        return;
    }
    // SAFETY: a thread-local CBT hook on this thread's own windows (no module), removed by `unhook`.
    if let Ok(hook) = unsafe { SetWindowsHookExW(WH_CBT, Some(on_create), None, GetCurrentThreadId()) } {
        HOOK.with(|kept| kept.set(hook.0 as isize));
    }
}

fn unhook() {
    use windows::Win32::UI::WindowsAndMessaging::{UnhookWindowsHookEx, HHOOK};
    let hook = HOOK.with(|kept| kept.replace(0));
    if hook != 0 {
        // SAFETY: removes the hook this thread set.
        let _ = unsafe { UnhookWindowsHookEx(HHOOK(hook as *mut core::ffi::c_void)) };
    }
}

/// Cloaks the window `hwnd` (already made) and turns its open animation off, as `hide_next_window` does for a new one.
pub fn hide(hwnd: isize) {
    keep_out_of_sight(HWND(hwnd as *mut core::ffi::c_void), true, true);
    CLOAKED.with(|kept| kept.borrow_mut().push(hwnd));
}

/// Shows the cloaked dialog `hwnd` as it is now, at once, with no animation, and every other window cloaked while it
/// was readied, with its animations back.
pub fn reveal(hwnd: isize) {
    unhook();
    let cloaked = CLOAKED.with(|kept| std::mem::take(&mut *kept.borrow_mut()));
    keep_out_of_sight(HWND(hwnd as *mut core::ffi::c_void), false, true);
    if hwnd != 0 {
        take_the_front(HWND(hwnd as *mut core::ffi::c_void));
    }
    for other in cloaked.into_iter().filter(|&other| other != hwnd) {
        keep_out_of_sight(HWND(other as *mut core::ffi::c_void), false, false);
    }
}

/// Shows every window cloaked by `hide` or `hide_next_window` as it is, with its animations back: a dialog whose window
/// never came, or one still being readied when the next opens, is never left hidden.
pub fn reveal_all() {
    reveal(0);
}

/// Makes the dialog just shown the active window, as showing it uncloaked would have. Windows does not seem to activate a
/// cloaked window as it does a plain one (likely why, on Windows 10, the first click on the main window's tabs after the
/// dialog closed went nowhere: CI run 48055269185). Only while this app is in front: it never takes the front from the game.
fn take_the_front(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindowVisible, SetForegroundWindow};
    // SAFETY: reads and sets the front window; hwnd is a window of this thread.
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return;
        }
        if ours_in_front() && GetForegroundWindow() != hwnd {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Whether the window in front is one of this thread's (the app's windows), or none is: then a dialog of the app may take
/// the front, and never from the game or another app.
fn ours_in_front() -> bool {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    // SAFETY: reads which window is in front and the thread that made it.
    unsafe {
        let front = GetForegroundWindow();
        front.0.is_null() || GetWindowThreadProcessId(front, None) == GetCurrentThreadId()
    }
}

thread_local! {
    static HOOK: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static CLOAKED: std::cell::RefCell<Vec<isize>> = const { std::cell::RefCell::new(Vec::new()) };
    static SPARED: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn keep_out_of_sight(hwnd: HWND, hidden: bool, still: bool) {
    use windows::core::BOOL;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK, DWMWA_TRANSITIONS_FORCEDISABLED};
    let size = std::mem::size_of::<BOOL>() as u32;
    // SAFETY: each call reads one BOOL from a local, for a window handle of this app (a closed one only fails).
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, (&BOOL(still.into()) as *const BOOL).cast(), size);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, (&BOOL(hidden.into()) as *const BOOL).cast(), size);
    }
}

unsafe extern "system" fn on_create(code: i32, wparam: windows::Win32::Foundation::WPARAM, lparam: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, CBT_CREATEWNDW, HCBT_CREATEWND, WS_CHILD};
    if code >= 0 && code as u32 == HCBT_CREATEWND {
        // SAFETY: for HCBT_CREATEWND, lparam is a CBT_CREATEWNDW whose lpcs points at the window's CREATESTRUCTW.
        // SAFETY: as above; lpszName is a NUL-terminated string when it is not a resource number (below 0x10000).
        let (child, spared) = unsafe {
            let made = &*(lparam.0 as *const CBT_CREATEWNDW);
            if made.lpcs.is_null() {
                (false, false)
            } else {
                let create = &*made.lpcs;
                let name = create.lpszName.0;
                let spared = name as usize > 0xFFFF
                    && SPARED.with(|kept| {
                        let kept = kept.borrow();
                        !kept.is_empty() && (0..kept.len()).all(|i| *name.add(i) == kept[i])
                    });
                ((create.style as u32) & WS_CHILD.0 != 0, spared)
            }
        };
        if !child && !spared {
            keep_out_of_sight(HWND(wparam.0 as *mut core::ffi::c_void), true, true);
            CLOAKED.with(|kept| {
                if let Ok(mut kept) = kept.try_borrow_mut() {
                    kept.push(wparam.0 as isize);
                }
            });
        }
    }
    // SAFETY: passes the event on, as every hook must.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsIconic, ShowWindow, SW_MINIMIZE, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };

    /// The tests with a window on the screen take turns: one that closes the window in front hands the front to another
    /// test's window, which then looks as if it had taken it (rust run 53251354574).
    fn desktop() -> std::sync::MutexGuard<'static, ()> {
        static DESKTOP: std::sync::Mutex<()> = std::sync::Mutex::new(());
        DESKTOP.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The tray's 显示 on a window the player minimised to go back to the game: it comes back, not left minimised.
    #[test]
    fn a_minimised_window_is_brought_back() {
        let _turn = desktop();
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

    /// 直播画面 minimised from its taskbar button: up again, without taking the front from the game.
    #[test]
    fn a_minimised_window_comes_back_behind_the_others() {
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SW_SHOWNOACTIVATE};
        let _turn = desktop();
        // SAFETY: a plain window of the system's STATIC class, made, shown and minimised here, destroyed below.
        let hwnd = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("behind"), WS_OVERLAPPEDWINDOW, 100, 100, 320, 200, None, None, None, None)
        }
        .expect("a window");
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        assert!(!back_behind(hwnd.0 as isize), "it was up");
        let _ = unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
        assert!(back_behind(hwnd.0 as isize), "it was minimised");
        assert!(!minimised(hwnd.0 as isize));
        assert_ne!(unsafe { GetForegroundWindow() }, hwnd, "it took the front");
        let _ = unsafe { DestroyWindow(hwnd) };
    }

    /// 直播画面's taskbar button taken away and given back, the window shown all along.
    #[test]
    fn a_taskbar_button_goes_and_comes_back() {
        use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SW_SHOWNOACTIVATE};
        let _turn = desktop();
        // SAFETY: a plain window of the system's STATIC class, made and shown here, destroyed below.
        let hwnd = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("button"), WS_OVERLAPPEDWINDOW, 100, 100, 320, 200, None, None, None, None)
        }
        .expect("a window");
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        for button in [false, true, true] {
            assert!(taskbar_button(hwnd.0 as isize, button), "the style did not hold: {button}");
            // SAFETY: reads the window's style and state.
            let never = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } & WS_EX_NOACTIVATE.0 as isize != 0;
            assert_eq!(never, !button);
            assert!(unsafe { IsWindowVisible(hwnd) }.as_bool());
        }
        let _ = unsafe { DestroyWindow(hwnd) };
    }

    /// The main window is off while a dialog is open and on again after, also when it was already so.
    #[test]
    fn a_window_is_turned_off_and_on_again() {
        use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
        let _turn = desktop();
        // SAFETY: a plain window of the system's STATIC class, made here and destroyed below.
        let hwnd = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("main"), WS_OVERLAPPEDWINDOW, 100, 100, 320, 200, None, None, None, None)
        }
        .expect("a window");
        for on in [false, false, true, true] {
            enable(hwnd.0 as isize, on);
            assert_eq!(unsafe { IsWindowEnabled(hwnd) }.as_bool(), on);
        }
        let _ = unsafe { DestroyWindow(hwnd) };
    }

    /// A dialog given the main window as its owner a frame after it opened: owned, and the window in front stays in front
    /// when it is not one of the app's (the game), instead of the dialog taking it.
    #[test]
    fn an_owned_dialog_never_takes_the_front_from_another_app() {
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindow, GW_OWNER, SW_SHOWNOACTIVATE};
        let _turn = desktop();
        let make = |title| {
            // SAFETY: a plain window of the system's STATIC class, made here and destroyed below.
            unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), title, WS_OVERLAPPEDWINDOW, 100, 100, 320, 200, None, None, None, None) }
                .expect("a window")
        };
        let (main, dialog) = (make(w!("main")), make(w!("dialog")));
        // SAFETY: shows the windows made above without activating them.
        unsafe {
            let _ = ShowWindow(main, SW_SHOWNOACTIVATE);
            let _ = ShowWindow(dialog, SW_SHOWNOACTIVATE);
        }
        let (front, theirs) = (unsafe { GetForegroundWindow() }, !ours_in_front());
        assert!(owned_by(dialog.0 as isize, main.0 as isize), "not owned");
        assert_eq!(unsafe { GetWindow(dialog, GW_OWNER) }.ok(), Some(main));
        if theirs {
            assert_eq!(unsafe { GetForegroundWindow() }, front, "the dialog took the front from another app's window");
        }
        let _ = unsafe { DestroyWindow(dialog) };
        let _ = unsafe { DestroyWindow(main) };
    }
}
