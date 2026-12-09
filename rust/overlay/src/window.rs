//! The marks' window on Windows: topmost, click-through, layered, a tool window that never takes focus, per-monitor
//! DPI aware, its pixels given whole with UpdateLayeredWindow (premultiplied BGRA), as Qt's translucent windows
//! over the game were. The thin Win32 edge of the crate: every unsafe call is here.

use std::ffi::c_void;
use std::sync::Once;

use tiny_skia::Pixmap;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, MonitorFromRect, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, RegisterClassExW, SetWindowPos, ShowWindow, UpdateLayeredWindow,
    GWL_EXSTYLE, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WINDOW_EX_STYLE,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::layout::{CheckResult, Extras};
use crate::look::Look;
use crate::marks::{Moment, Style};
use crate::text::Face;

/// Layered (per-pixel alpha), transparent to the mouse, kept off the taskbar and Alt+Tab, never activated, on top.
pub const EX_STYLE: WINDOW_EX_STYLE =
    WINDOW_EX_STYLE(WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOPMOST.0);
const CLASS: PCWSTR = w!("BlacklistDetectMarks");

const INFO_CLASS: PCWSTR = w!("BlacklistDetectInfo");

thread_local! {
    /// The ⓘ shown (name, x, y, w, h in the info window's pixels) and the names whose ⓘ was clicked since last asked.
    static SPOTS: std::cell::RefCell<Vec<(String, [i32; 4])>> = const { std::cell::RefCell::new(Vec::new()) };
    static CLICKED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The names whose ⓘ on the 黑名单 card were clicked since the last call, oldest first (the app opens their 原因).
pub fn take_info_clicks() -> Vec<String> {
    CLICKED.with(|clicked| std::mem::take(&mut *clicked.borrow_mut()))
}

/// The ⓘ under the point (x, y) of the info window, if any.
pub fn spot_at(spots: &[(String, [i32; 4])], x: i32, y: i32) -> Option<&str> {
    spots.iter().find(|(_, [sx, sy, w, h])| x >= *sx && y >= *sy && x < sx + w && y < sy + h).map(|(name, _)| name.as_str())
}

unsafe extern "system" fn info_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{LoadCursorW, SetCursor, IDC_HAND, MA_NOACTIVATE, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_SETCURSOR};
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => {
            if let Ok(hand) = unsafe { LoadCursorW(None, IDC_HAND) } {
                unsafe { SetCursor(Some(hand)) };
            }
            LRESULT(1)
        }
        WM_LBUTTONUP => {
            let (x, y) = ((lparam.0 & 0xffff) as i16 as i32, ((lparam.0 >> 16) & 0xffff) as i16 as i32);
            let name = SPOTS.with(|spots| spot_at(&spots.borrow(), x, y).map(str::to_string));
            if let Some(name) = name {
                CLICKED.with(|clicked| clicked.borrow_mut().push(name));
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Device pixels on every monitor for as long as it lives, and the thread's own DPI awareness back when dropped: the
/// marks are made and placed in each monitor's own pixels, and the app's UI thread (Slint's windows) keeps its own.
pub struct DeviceDpi(DPI_AWARENESS_CONTEXT);

impl DeviceDpi {
    pub fn new() -> DeviceDpi {
        DeviceDpi(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Default for DeviceDpi {
    fn default() -> Self {
        DeviceDpi::new()
    }
}

impl Drop for DeviceDpi {
    fn drop(&mut self) {
        // A null context: the set failed, and nothing was changed.
        if !self.0 .0.is_null() {
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

/// One layered window. Destroyed when dropped.
pub struct LayeredWindow {
    hwnd: HWND,
}

impl LayeredWindow {
    /// The window for the ⓘ on the 黑名单 card: like the marks', but it takes the clicks that land on what it draws
    /// (a layered window lets clicks through where its pixels are fully clear), so a click on an ⓘ reaches the app and
    /// any other click goes on to the game. Never activated: the game keeps the keys.
    pub fn clickable() -> Result<LayeredWindow> {
        static CLASS_ONCE: Once = Once::new();
        let _dpi = DeviceDpi::new();
        unsafe {
            let instance = GetModuleHandleW(None)?;
            CLASS_ONCE.call_once(|| {
                let class = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(info_proc),
                    hInstance: instance.into(),
                    lpszClassName: INFO_CLASS,
                    ..Default::default()
                };
                RegisterClassExW(&class);
            });
            let style = WINDOW_EX_STYLE(WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOPMOST.0);
            let hwnd = CreateWindowExW(style, INFO_CLASS, w!("黑名单检测"), WS_POPUP, -32000, -32000, 1, 1, None, None, Some(instance.into()), None)?;
            Ok(LayeredWindow { hwnd })
        }
    }

    pub fn new() -> Result<LayeredWindow> {
        static CLASS_ONCE: Once = Once::new();
        // Device pixels on every monitor: the marks are drawn at each monitor's own scale, never stretched.
        let _dpi = DeviceDpi::new();
        unsafe {
            let instance = GetModuleHandleW(None)?;
            CLASS_ONCE.call_once(|| {
                let class = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(proc),
                    hInstance: instance.into(),
                    lpszClassName: CLASS,
                    ..Default::default()
                };
                RegisterClassExW(&class);
            });
            let hwnd = CreateWindowExW(EX_STYLE, CLASS, w!("黑名单检测"), WS_POPUP, -32000, -32000, 1, 1, None, None, Some(instance.into()), None)?;
            Ok(LayeredWindow { hwnd })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// The window's extended styles as Windows has them.
    pub fn ex_style(&self) -> u32 {
        unsafe { GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32 }
    }

    /// Show `pixmap` (premultiplied RGBA) with its top-left at (x, y) device pixels, at `opacity` 0..=255.
    pub fn update(&self, x: i32, y: i32, pixmap: &Pixmap, opacity: u8) -> Result<()> {
        let (w, h) = (pixmap.width() as i32, pixmap.height() as i32);
        let _dpi = DeviceDpi::new();
        unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let result = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0).and_then(|bitmap| {
                let out = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
                to_bgra(pixmap.data(), out);
                let old = SelectObject(memory, bitmap.into());
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: opacity,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let shown = UpdateLayeredWindow(
                    self.hwnd,
                    Some(screen),
                    Some(&POINT { x, y }),
                    Some(&SIZE { cx: w, cy: h }),
                    Some(memory),
                    Some(&POINT { x: 0, y: 0 }),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
                SelectObject(memory, old);
                let _ = DeleteObject(bitmap.into());
                shown
            });
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            result?;
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)
        }
    }

    /// The picture shown, at another `opacity`, without sending it again or changing the window's place in the
    /// topmost order (the glow's breath, under the marks).
    pub fn set_alpha(&self, opacity: u8) -> Result<()> {
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: opacity, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe { UpdateLayeredWindow(self.hwnd, None, None, None, None, None, COLORREF(0), Some(&blend), ULW_ALPHA) }
    }

    /// Move without redrawing (the game window moved).
    pub fn move_to(&self, x: i32, y: i32) -> Result<()> {
        let _dpi = DeviceDpi::new();
        unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE) }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for LayeredWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// tiny-skia's premultiplied RGBA to the DIB's premultiplied BGRA.
pub fn to_bgra(rgba: &[u8], out: &mut [u8]) {
    for (s, d) in rgba.as_chunks::<4>().0.iter().zip(out.as_chunks_mut::<4>().0) {
        *d = [s[2], s[1], s[0], s[3]];
    }
}

/// The monitor under `rect` (device pixels): its work area and its scale (1.5 at 150 %).
pub fn monitor(rect: [i32; 4]) -> ([i32; 4], f32) {
    let _dpi = DeviceDpi::new();
    unsafe {
        let r = RECT { left: rect[0], top: rect[1], right: rect[2], bottom: rect[3] };
        let handle = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let work = if GetMonitorInfoW(handle, &mut info).as_bool() { info.rcWork } else { r };
        let (mut dx, mut dy) = (96u32, 96u32);
        let ratio = if GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok() { dx as f32 / 96.0 } else { 1.0 };
        ([work.left, work.top, work.right, work.bottom], ratio)
    }
}

/// The marks over the game: what the app-wiring package calls.
pub struct Overlay {
    window: LayeredWindow,
    face: Option<Face>,
    /// Where the frame is and the game rect it was laid out for, while shown.
    shown: Option<([i32; 2], [i32; 4])>,
    /// The picture shown, kept to fade it in.
    pixmap: Option<Pixmap>,
    /// Marks that move (the 检查中 glint, a scene's moving ring, badge and card), drawn again while they show.
    moving: Option<Moving>,
    /// The window that takes the clicks on the 黑名单 card's ⓘ, made the first time one shows.
    info: Option<LayeredWindow>,
}

/// What marks that move were shown for, so they can be drawn again at a later moment.
struct Moving {
    game_rect: [i32; 4],
    result: CheckResult,
    look: Look,
    checking: Option<String>,
    mine: bool,
    since: std::time::Instant,
    drawn: std::time::Instant,
    opacity: u8,
}

impl Overlay {
    pub fn new() -> Result<Overlay> {
        Ok(Overlay { window: LayeredWindow::new()?, face: Face::system(), shown: None, pixmap: None, moving: None, info: None })
    }

    pub fn window(&self) -> &LayeredWindow {
        &self.window
    }

    /// The marks for a check over the game at `game_rect` (device pixels, virtual desktop): false when there is
    /// nothing to show (no 准备案件还原), and the marks are hidden.
    pub fn show(&mut self, game_rect: [i32; 4], result: &CheckResult, look: &Look) -> Result<bool> {
        self.show_with(game_rect, result, look, Extras::default())
    }

    /// The gold block with `text` (检查中) on 准备案件还原 while a check runs.
    pub fn show_checking(&mut self, game_rect: [i32; 4], button: [i32; 4], text: &str) -> Result<bool> {
        let result = CheckResult { button_box: Some(button), ..CheckResult::default() };
        self.show_with(game_rect, &result, &crate::look::rose(), Extras { checking: Some(text), mine: false })
    }

    pub fn show_with(&mut self, game_rect: [i32; 4], result: &CheckResult, look: &Look, extras: Extras) -> Result<bool> {
        self.show_faded(game_rect, result, look, extras, 255)
    }

    /// As `show_with`, at `opacity` (0 to 255); `set_opacity` then fades it in.
    pub fn show_faded(&mut self, game_rect: [i32; 4], result: &CheckResult, look: &Look, extras: Extras, opacity: u8) -> Result<bool> {
        self.moving = None;
        let (area, ratio) = monitor(game_rect);
        let style = Style { look, face: self.face.as_ref(), at: Moment::default(), ratio };
        let Some(frame) = crate::render(result, extras, area, &style) else {
            self.hide();
            return Ok(false);
        };
        self.window.update(frame.x, frame.y, &frame.pixmap, opacity)?;
        self.show_info([frame.x, frame.y], &frame);
        self.shown = Some(([frame.x, frame.y], game_rect));
        self.pixmap = Some(frame.pixmap);
        if crate::layout::moves(result, extras, look) {
            let now = std::time::Instant::now();
            let (checking, mine) = (extras.checking.map(str::to_string), extras.mine);
            self.moving = Some(Moving { game_rect, result: result.clone(), look: look.clone(), checking, mine, since: now, drawn: now, opacity });
        }
        Ok(true)
    }

    /// Marks that move drawn at this moment (ui_overlay: the glint's 1.6 s loop, _MarkClock's 33 ms repaint), where
    /// the game is now. Call it on the app's timer; marks that do not move are left as they are.
    pub fn step(&mut self) -> Result<()> {
        let (Some(moving), Some((_, now))) = (self.moving.as_mut(), self.shown) else { return Ok(()) };
        if moving.drawn.elapsed().as_millis() < crate::marks::MOVE_MS {
            return Ok(());
        }
        moving.drawn = std::time::Instant::now();
        let (area, ratio) = monitor(moving.game_rect);
        let style = Style { look: &moving.look, face: self.face.as_ref(), at: Moment::after(moving.since.elapsed().as_secs_f32()), ratio };
        let extras = Extras { checking: moving.checking.as_deref(), mine: moving.mine };
        let Some(frame) = crate::render(&moving.result, extras, area, &style) else { return Ok(()) };
        // Laid out where the game was; moved by as much as the game has moved since (follow).
        let (dx, dy) = (now[0] - moving.game_rect[0], now[1] - moving.game_rect[1]);
        let at = [frame.x + dx, frame.y + dy];
        self.window.update(at[0], at[1], &frame.pixmap, moving.opacity)?;
        self.show_info(at, &frame);
        self.shown = Some((at, now));
        self.pixmap = Some(frame.pixmap);
        Ok(())
    }

    /// The picture shown, again at `opacity` (the 120 ms fade-in's steps).
    pub fn set_opacity(&mut self, opacity: u8) -> Result<()> {
        if let Some(moving) = self.moving.as_mut() {
            moving.opacity = opacity;
        }
        if let (Some(([x, y], _)), Some(pixmap)) = (self.shown, self.pixmap.as_ref()) {
            self.window.update(x, y, pixmap, opacity)?;
        }
        Ok(())
    }

    /// The game window is now at `game_rect`: the marks move by as much (call it on the app's 400 ms glance).
    pub fn follow(&mut self, game_rect: [i32; 4]) -> Result<()> {
        if let Some(([x, y], old)) = self.shown {
            let (dx, dy) = (game_rect[0] - old[0], game_rect[1] - old[1]);
            if dx != 0 || dy != 0 {
                self.window.move_to(x + dx, y + dy)?;
                if let Some(info) = self.info.as_ref().filter(|_| SPOTS.with(|spots| !spots.borrow().is_empty())) {
                    info.move_to(x + dx, y + dy)?;
                }
                self.shown = Some(([x + dx, y + dy], game_rect));
            }
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        self.window.hide();
        self.hide_info();
        self.shown = None;
        self.pixmap = None;
        self.moving = None;
    }

    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// The window over the marks at `at` that takes the clicks on the 黑名单 card's ⓘ: as big as the marks' picture,
    /// clear but for a nearly invisible patch on each ⓘ (the marks' own picture draws the ⓘ). Hidden when the card
    /// shows none.
    fn show_info(&mut self, at: [i32; 2], frame: &crate::Frame) {
        if frame.spots.is_empty() {
            return self.hide_info();
        }
        if self.info.is_none() {
            self.info = LayeredWindow::clickable().ok();
        }
        let Some(info) = self.info.as_ref() else { return };
        let Some(mut patches) = Pixmap::new(frame.pixmap.width(), frame.pixmap.height()) else { return };
        let touch = tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, 1).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
        let (width, height) = (patches.width() as i32, patches.height() as i32);
        let pixels = patches.pixels_mut();
        for (_, [x, y, w, h]) in &frame.spots {
            for row in (*y).max(0)..(y + h).min(height) {
                for column in (*x).max(0)..(x + w).min(width) {
                    pixels[(row * width + column) as usize] = touch;
                }
            }
        }
        if info.update(at[0], at[1], &patches, 255).is_ok() {
            SPOTS.with(|spots| *spots.borrow_mut() = frame.spots.clone());
        }
    }

    fn hide_info(&mut self) {
        if let Some(info) = self.info.as_ref() {
            info.hide();
        }
        SPOTS.with(|spots| spots.borrow_mut().clear());
    }
}

/// The red glow round the game's screen while 黑名单 players are shown (ui_alert.AlertGlow): painted once, faded in,
/// then breathing; it leaves with a fade. Shown before the marks, so the ring and the cards stay over it.
pub struct Glow {
    window: LayeredWindow,
    /// Where it is (device pixels, virtual desktop), while shown.
    area: Option<[i32; 4]>,
    since: std::time::Instant,
    /// Leaving: the opacity it left from.
    leaving: Option<f64>,
}

impl Glow {
    pub fn new() -> Result<Glow> {
        Ok(Glow { window: LayeredWindow::new()?, area: None, since: std::time::Instant::now(), leaving: None })
    }

    /// Glow round `area` (left, top, right, bottom). Already up there: nothing changes.
    pub fn show_on(&mut self, area: [i32; 4]) -> Result<()> {
        if self.area == Some(area) && self.leaving.is_none() {
            return Ok(());
        }
        let (_, ratio) = monitor(area);
        let (width, height) = ((area[2] - area[0]).max(1) as u32, (area[3] - area[1]).max(1) as u32);
        let Some(pixmap) = crate::glow::paint(width, height, ratio) else { return Ok(()) };
        self.window.update(area[0], area[1], &pixmap, 0)?;
        self.area = Some(area);
        self.leaving = None;
        self.since = std::time::Instant::now();
        Ok(())
    }

    /// Fade out and hide.
    pub fn leave(&mut self) {
        if self.area.is_none() || self.leaving.is_some() {
            return;
        }
        let now = self.opacity().map_or(0.0, |level| f64::from(level) / 255.0);
        self.leaving = Some(now);
        self.since = std::time::Instant::now();
    }

    /// The game window moved: the glow with it.
    pub fn follow(&mut self, area: [i32; 4]) -> Result<()> {
        match self.area {
            Some(old) if old[..2] != area[..2] => {
                self.window.move_to(area[0], area[1])?;
                self.area = Some(area);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn opacity(&self) -> Option<u8> {
        let ms = u64::try_from(self.since.elapsed().as_millis()).unwrap_or(u64::MAX);
        crate::glow::opacity(ms, self.leaving)
    }

    /// One turn of the app's timer: the fade or the breath.
    pub fn tick(&mut self) -> Result<()> {
        if self.area.is_none() {
            return Ok(());
        }
        match self.opacity() {
            Some(level) => self.window.set_alpha(level),
            None => {
                self.window.hide();
                self.area = None;
                self.leaving = None;
                Ok(())
            }
        }
    }

    pub fn is_shown(&self) -> bool {
        self.area.is_some()
    }
}
