//! Where the main window opens and what of its place is saved.
//!
//! Windows places a window in physical pixels; v1.0.1's record (data::store::geometry) keeps Qt's device-independent
//! pixels, where each screen keeps its physical corner and its size is divided by its scale. The conversion and the
//! rule that the window never opens off every screen are pure here; [`screens`] and [`window_now`] read Windows.

/// A rect in pixels: corner and size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect { x, y, width, height }
    }

    fn contains(&self, (x, y): (i32, i32)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    /// The width and height of the part both rects share (0 when they do not meet).
    fn overlap(&self, other: &Rect) -> (i32, i32) {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        (width.max(0), height.max(0))
    }
}

/// One screen, in physical pixels: whole and without the taskbar, and its scale (its DPI / 96).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub area: Rect,
    pub work: Rect,
    pub scale: f64,
    pub primary: bool,
}

impl Screen {
    /// The screen in device-independent pixels: the same corner, the size divided by the scale (Qt's high-DPI rule).
    fn dip_area(&self) -> Rect {
        let size = |v: i32| (f64::from(v) / self.scale).round() as i32;
        Rect::new(self.area.x, self.area.y, size(self.area.width), size(self.area.height))
    }

    fn native_of(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let along = |v: i32, origin: i32| origin + (f64::from(v - origin) * self.scale).round() as i32;
        (along(x, self.area.x), along(y, self.area.y))
    }

    fn dip_of(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let along = |v: i32, origin: i32| origin + (f64::from(v - origin) / self.scale).round() as i32;
        (along(x, self.area.x), along(y, self.area.y))
    }
}

/// The window as Windows has it now, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Native {
    /// With the title bar and border (GetWindowRect).
    pub frame: Rect,
    /// The client area on the screen.
    pub client: Rect,
    pub maximized: bool,
}

/// The window's place as v1.0.1's record keeps it, in device-independent pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    pub frame: Rect,
    pub client: Rect,
    /// The screen's place, the primary first (QGuiApplication::screens()).
    pub screen: usize,
    /// That screen's width in device-independent pixels.
    pub screen_width: i32,
    pub maximized: bool,
}

/// How much of the title bar must show on a screen for the window to count as on it, in physical pixels.
const TITLE_SHOWN: (i32, i32) = (100, 20);
const TITLE_HEIGHT: i32 = 30;

/// The primary screen, else the first.
fn primary(screens: &[Screen]) -> Option<&Screen> {
    screens.iter().find(|screen| screen.primary).or(screens.first())
}

/// Where the window's outer corner goes, in physical pixels, for the record's frame corner and client size (both
/// device-independent). A window whose title bar would show on no screen's work area (a screen unplugged, the
/// layout changed) opens centred on the primary screen instead. None without screens: Windows places it.
pub fn restore(screens: &[Screen], corner: (i32, i32), size: (u32, u32)) -> Option<(i32, i32)> {
    let main = primary(screens)?;
    // The screen the corner is on, else the one most under the title bar: a window flush with a screen's left edge
    // has its frame corner just off it, in Windows 10's invisible border.
    let title_dip = Rect::new(corner.0, corner.1, i32::try_from(size.0).unwrap_or(i32::MAX).min(1 << 16), TITLE_HEIGHT);
    let under = |screen: &&Screen| {
        let (w, h) = screen.dip_area().overlap(&title_dip);
        i64::from(w) * i64::from(h)
    };
    let on = screens.iter().find(|screen| screen.dip_area().contains(corner));
    let on = on.or_else(|| screens.iter().filter(|screen| under(screen) > 0).max_by_key(under));
    if let Some(screen) = on {
        let (x, y) = screen.native_of(corner);
        let width = (f64::from(size.0) * screen.scale).round() as i32;
        let title = Rect::new(x, y, width, TITLE_HEIGHT);
        let shown = screens.iter().any(|screen| {
            let (w, h) = screen.work.overlap(&title);
            w >= TITLE_SHOWN.0.min(width) && h >= TITLE_SHOWN.1
        });
        if shown {
            return Some((x, y));
        }
    }
    Some(centred(main, size))
}

/// Where a window with no place saved yet opens: centred on the primary screen. Left to Windows, each new window opens a
/// little lower than the last, and at 150 % on a 1080p screen this one's bottom went under the taskbar (win10-check
/// 53242994020: 104 pixels of it). None without screens: Windows places it.
pub fn fresh(screens: &[Screen], size: (u32, u32)) -> Option<(i32, i32)> {
    primary(screens).map(|screen| centred(screen, size))
}

/// The window centred on the screen's work area (its corner kept on the screen when the window is the larger).
pub fn centred(screen: &Screen, size: (u32, u32)) -> (i32, i32) {
    let along = |start: i32, room: i32, length: u32| {
        let length = (f64::from(length) * screen.scale).round() as i32;
        start + ((room - length) / 2).max(0)
    };
    (along(screen.work.x, screen.work.width, size.0), along(screen.work.y, screen.work.height, size.1))
}

/// What to save of the window's place: in device-independent pixels of the screen it is mostly on.
pub fn record(screens: &[Screen], native: &Native) -> Option<Record> {
    let most = |i: &usize| {
        let (w, h) = screens[*i].area.overlap(&native.frame);
        i64::from(w) * i64::from(h)
    };
    let index = (0..screens.len()).max_by_key(most).filter(|i| most(i) > 0);
    let index = index.or_else(|| screens.iter().position(|screen| screen.primary)).or((!screens.is_empty()).then_some(0))?;
    let screen = &screens[index];
    let dip = |rect: Rect| {
        let (x, y) = screen.dip_of((rect.x, rect.y));
        let size = |v: i32| (f64::from(v) / screen.scale).round() as i32;
        Rect::new(x, y, size(rect.width), size(rect.height))
    };
    Some(Record {
        frame: dip(native.frame),
        client: dip(native.client),
        screen: index,
        screen_width: screen.dip_area().width,
        maximized: native.maximized,
    })
}

/// Every screen, the primary first (Qt's order), in physical pixels; the process is per-monitor DPI aware.
#[cfg(windows)]
pub fn screens() -> Vec<Screen> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

    unsafe extern "system" fn each(monitor: HMONITOR, _dc: HDC, _rect: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: data is the Vec passed to EnumDisplayMonitors below, alive for the whole call.
        let found = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
        found.push(monitor);
        true.into()
    }

    let mut monitors: Vec<HMONITOR> = Vec::new();
    // SAFETY: the callback only pushes into the Vec, which outlives the call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut monitors as *mut Vec<HMONITOR> as isize)) };
    let rect = |r: RECT| Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top);
    let mut screens: Vec<Screen> = monitors
        .into_iter()
        .filter_map(|monitor| {
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            // SAFETY: info is a local MONITORINFO with its size set.
            unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool().then_some(())?;
            let (mut dx, mut dy) = (96u32, 96u32);
            // SAFETY: writes two locals.
            let scale = if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) }.is_ok() {
                f64::from(dx.max(48)) / 96.0
            } else {
                1.0
            };
            // MONITORINFOF_PRIMARY.
            let primary = info.dwFlags & 1 != 0;
            Some(Screen { area: rect(info.rcMonitor), work: rect(info.rcWork), scale, primary })
        })
        .collect();
    screens.sort_by_key(|screen| !screen.primary);
    screens
}

#[cfg(not(windows))]
pub fn screens() -> Vec<Screen> {
    Vec::new()
}

/// The window's place now; None while it is hidden or minimised (v1.0.1 saved only a visible, not minimised window).
#[cfg(windows)]
pub fn window_now(hwnd: isize) -> Option<Native> {
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed};

    let h = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: reads the state and rects of a window handle into locals.
    unsafe {
        if hwnd == 0 || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return None;
        }
        let (mut outer, mut client, mut corner) = (RECT::default(), RECT::default(), POINT::default());
        GetWindowRect(h, &mut outer).ok()?;
        GetClientRect(h, &mut client).ok()?;
        ClientToScreen(h, &mut corner).as_bool().then_some(())?;
        Some(Native {
            frame: Rect::new(outer.left, outer.top, outer.right - outer.left, outer.bottom - outer.top),
            client: Rect::new(corner.x, corner.y, client.right, client.bottom),
            maximized: IsZoomed(h).as_bool(),
        })
    }
}

#[cfg(not(windows))]
pub fn window_now(_hwnd: isize) -> Option<Native> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1920 x 1080 primary screen at 150 % and a 1920 x 1080 screen at 100 % on its right.
    fn two_screens() -> Vec<Screen> {
        vec![
            Screen { area: Rect::new(0, 0, 1920, 1080), work: Rect::new(0, 0, 1920, 1032), scale: 1.5, primary: true },
            Screen { area: Rect::new(1920, 0, 1920, 1080), work: Rect::new(1920, 0, 1920, 1040), scale: 1.0, primary: false },
        ]
    }

    #[test]
    fn restores_on_the_screen_it_was_on() {
        let screens = two_screens();
        // The primary is 1280 wide in device-independent pixels: (100, 80) there is (150, 120) on the screen.
        assert_eq!(restore(&screens, (100, 80), (900, 560)), Some((150, 120)));
        // The second screen keeps its corner and its scale of 1.
        assert_eq!(restore(&screens, (2000, 100), (900, 560)), Some((2000, 100)));
    }

    #[test]
    fn with_no_place_saved_it_opens_whole_above_the_taskbar() {
        let screens = two_screens();
        let (x, y) = fresh(&screens, (900, 560)).unwrap();
        // 900 x 560 at 150 %, and a title bar of 46 pixels (win10-check 53242994020: 1372 x 896 in all).
        assert!(x >= 0 && x + 1350 <= 1920 && y >= 0 && y + 46 + 840 <= 1032, "({x}, {y})");
        assert_eq!(fresh(&[], (900, 560)), None);
    }

    #[test]
    fn off_every_screen_opens_centred_on_the_primary() {
        let screens = two_screens();
        // Saved on a third screen that is gone now.
        let centre = Some(((1920 - 1350) / 2, (1032 - 840) / 2));
        assert_eq!(restore(&screens, (4000, 100), (900, 560)), centre);
        assert_eq!(restore(&screens, (-3000, -2000), (900, 560)), centre);
        // On a screen but with its title bar under the taskbar's edge, past the bottom of the work area.
        assert_eq!(restore(&screens, (2000, 1035), (900, 560)), centre);
        // Its title bar showing only a sliver at the right edge.
        assert_eq!(restore(&[screens[0]], (1260, 100), (900, 560)), centre);
        assert_eq!(restore(&[], (100, 100), (900, 560)), None);
    }

    #[test]
    fn a_window_flush_with_the_left_edge_stays_there() {
        // Windows 10 keeps a 7 px invisible border round a window (11 px at 150 %): a window snapped to the left half
        // (Win+Left) or dragged flush to the left edge has its frame corner just off the screen. Qt kept it there.
        let screens = two_screens();
        let snapped = Native { frame: Rect::new(-11, 0, 982, 1043), client: Rect::new(0, 45, 960, 987), maximized: false };
        let saved = record(&screens, &snapped).unwrap();
        assert_eq!((saved.frame.x, saved.frame.y), (-7, 0));
        let size = (saved.client.width as u32, saved.client.height as u32);
        assert_eq!(restore(&screens, (saved.frame.x, saved.frame.y), size), Some((-11, 0)));
        // The same at 100 %, on the second screen's left edge seen from a single screen.
        assert_eq!(restore(&[screens[1]], (1913, 200), (900, 560)), Some((1913, 200)));
    }

    #[test]
    fn records_what_restore_reads_back() {
        let screens = two_screens();
        let native = Native { frame: Rect::new(138, 74, 1374, 900), client: Rect::new(150, 120, 1350, 840), maximized: false };
        let saved = record(&screens, &native).unwrap();
        assert_eq!(saved.frame, Rect::new(92, 49, 916, 600));
        assert_eq!(saved.client, Rect::new(100, 80, 900, 560));
        assert_eq!((saved.screen, saved.screen_width), (0, 1280));
        assert_eq!(restore(&screens, (saved.frame.x, saved.frame.y), (900, 560)), Some((138, 74)));
        let right = Native { frame: Rect::new(2500, 300, 916, 600), client: Rect::new(2508, 331, 900, 560), maximized: true };
        let saved = record(&screens, &right).unwrap();
        assert_eq!((saved.frame.x, saved.screen, saved.screen_width, saved.maximized), (2500, 1, 1920, true));
    }
}
