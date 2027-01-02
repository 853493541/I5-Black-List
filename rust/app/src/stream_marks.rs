//! 直播模式's marks: the marks a check shows, copied into 直播画面 where they are over the
//! game, for 直播姬 to capture; on the screen too in 完整模式, only there in 基础模式.

use crate::stream::mirror::{fit, place, to_window, Follows, Rect as MirrorRect, Spot};
use crate::{MirrorMark, StreamMirrorWindow};
use app::wiring::marks::{glows, look_of, ltrb, overlay_result};
use app::wiring::scene_feed::{Feed, SceneShot};
use app::wiring::startup::AppLog;
use app::wiring::stubs::{CheckResult, Look, Overlay, Rect, Target};
use data::store::Store;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

/// 直播画面's title: 直播姬's 窗口捕获 finds it by this, and its scene file names it so.
#[cfg_attr(not(windows), allow(dead_code))]
pub const TITLE: &str = "模仿者小工具·直播画面";

pub struct WithStream {
    pub screen: Box<dyn Overlay>,
    store: Rc<RefCell<Store>>,
    log: AppLog,
    window: Option<StreamMirrorWindow>,
    /// Whether 直播画面 is up now: it opens when 直播模式 is turned on and closes when it is turned off.
    open: bool,
    /// What it mirrors (the game's window once a check found it) and where it sits, in screen pixels.
    area: Option<MirrorRect>,
    spot: MirrorRect,
    /// What the log last said of 直播姬's layout, so the same line is not written again.
    follow_note: String,
    look: overlay::Look,
    face: Option<overlay::text::Face>,
    /// Where 直播姬 has the game, as read at the last check.
    follows: Option<Follows>,
    /// When 直播姬's layout was last read (every FOLLOW_MS): a capture moved there shows
    /// at once, not at the next check.
    followed: Option<Instant>,
    /// The lobby's marks as last shown, 直播模式 on or not: mirrored as soon as 直播画面 opens.
    shown: Option<Shown>,
    /// The marks the last check showed (the ring, the badge, the 嘉宾 card), as on the screen.
    marks: Vec<Drawn>,
    /// What they were drawn for, while they move (a scene's moving ring, badge and card), and when they were drawn.
    moving: Option<MovingMarks>,
    /// The red glow round the game's screen while 黑名单 players are shown.
    glow: Option<MirrorGlow>,
    /// The 嘉宾 scene's frames, the number of the one taken last, and it placed.
    feed: Feed,
    taken: u64,
    border: Option<Drawn>,
}

/// What a check showed, for 直播画面 to mirror.
#[derive(Clone)]
struct Shown {
    game: Rect,
    screen: Rect,
    frame: Rect,
    result: CheckResult,
    look: Look,
}

/// A picture as it is on the screen: its corner and size in screen pixels. Placed in 直播画面 as 直播姬 shows the game
/// now (compose), so a move there moves it.
#[derive(Clone)]
struct Drawn {
    at: (i32, i32),
    size: (u32, u32),
    picture: slint::Image,
}

/// How often 直播姬's layout is read again.
const FOLLOW_MS: u128 = 3_000;

/// Marks that move, as shown: drawn again every 45 ms, as they are on the screen.
struct MovingMarks {
    game: Rect,
    result: overlay::CheckResult,
    mine: bool,
    since: Instant,
    drawn: Instant,
}

/// The glow in 直播画面: painted once for the game's screen, faded in, breathing, faded out (overlay::glow::opacity),
/// as on the screen.
struct MirrorGlow {
    area: MirrorRect,
    picture: slint::Image,
    since: Instant,
    leaving: Option<f64>,
}

impl MirrorGlow {
    fn opacity(&self) -> Option<f32> {
        let ms = u64::try_from(self.since.elapsed().as_millis()).unwrap_or(u64::MAX);
        overlay::glow::opacity(ms, self.leaving).map(|level| f32::from(level) / 255.0)
    }
}

/// The scale of the screen under `area` (1.5 at 150 %), which the glow is painted for, as on the screen.
#[cfg(windows)]
fn screen_ratio(area: MirrorRect) -> f32 {
    overlay::window::monitor([area.x, area.y, area.right(), area.y + area.height]).1
}

#[cfg(not(windows))]
fn screen_ratio(_area: MirrorRect) -> f32 {
    1.0
}

/// Where 直播画面 sits for `area`: as wide as area's screen, 16:9. On Windows 11 it is just right of every screen. On
/// Windows 10 it is on the game's screen, behind every window: Windows 10 keeps a capture up to date only for the
/// part of a window that is on a screen, so at the rightmost screen's edge (v1.0.1's spot) 直播姬 got one column of
/// the marks (win10-check 48031625185, 48034917221). With no screens known (not Windows), area stands in for the screen.
pub fn spot_for(area: MirrorRect, screens: &[MirrorRect], windows_10: bool) -> MirrorRect {
    let fallback = [area];
    let screens = if screens.is_empty() { &fallback[..] } else { screens };
    place(area, first_spot(windows_10), screens)
}

/// The spot 直播画面 takes first: on the screen on Windows 10 (the last of v1.0.1's spots there), off it on Windows 11.
pub fn first_spot(windows_10: bool) -> Spot {
    if windows_10 {
        Spot::On
    } else {
        Spot::to_try(false)[0]
    }
}

/// A mark's place in 直播画面 in Slint's logical units: the mark (`at`, `size` in screen pixels) drawn where
/// 直播姬 shows the game (`follows`) or fitted, in a window `window` screen pixels big on a screen scaled `ratio`.
pub fn mark_at(at: (i32, i32), size: (u32, u32), area: MirrorRect, window: (i32, i32), follows: Option<Follows>, ratio: f32) -> [f32; 4] {
    let (scale, _) = fit(area, window, follows);
    let (x, y) = to_window(at, area, window, follows);
    let ratio = if ratio > 0.0 { f64::from(ratio) } else { 1.0 };
    let logical = |v: f64| (v / ratio) as f32;
    [logical(x), logical(y), logical(f64::from(size.0) * scale), logical(f64::from(size.1) * scale)]
}

impl WithStream {
    pub fn new(screen: Box<dyn Overlay>, store: Rc<RefCell<Store>>, log: AppLog, feed: Feed) -> WithStream {
        WithStream {
            screen,
            store,
            log,
            window: None,
            open: false,
            area: None,
            spot: MirrorRect::default(),
            follow_note: String::new(),
            look: overlay::rose(),
            face: overlay::text::Face::system(),
            follows: None,
            followed: None,
            shown: None,
            marks: Vec::new(),
            moving: None,
            glow: None,
            feed,
            taken: 0,
            border: None,
        }
    }

    fn streaming(&self) -> bool {
        self.store.borrow().settings.stream_mode
    }

    /// 直播画面 up while 直播模式 is on, so 直播姬 can find it before the first check, and gone once it is off.
    fn sync(&mut self) {
        match (self.streaming(), self.open) {
            (true, false) => self.open_window(),
            (false, true) => self.close_window(),
            _ => {}
        }
    }

    fn open_window(&mut self) {
        if self.window.is_none() {
            self.window = StreamMirrorWindow::new().ok();
            if let Some(window) = self.window.as_ref() {
                // Closed from its taskbar button (Windows 10 keeps one, the price of being captured there): it stays,
                // since 直播姬 would show a blank picture without it; 直播模式 关闭 is what closes it.
                let log = self.log.copy();
                window.window().on_close_requested(move || {
                    log.info("直播画面: asked to close; it stays while 直播模式 is on (直播模式 关闭 closes it).");
                    slint::CloseRequestResponse::KeepWindowShown
                });
            }
        }
        let Some(window) = self.window.as_ref() else { return };
        window.set_marks(ModelRc::default());
        self.open = true;
        let area = self.area.unwrap_or_else(|| screens().first().copied().unwrap_or(MirrorRect::new(0, 0, 1920, 1080)));
        self.place_at(area);
        let Some(window) = self.window.as_ref() else { return };
        if let Err(error) = window.show() {
            self.log.warn(&format!("直播画面: could not open ({error})."));
            return;
        }
        let spot = self.spot;
        self.log.info(&format!(
            "直播画面 opened at ({}, {}) {}x{} ({}).",
            spot.x,
            spot.y,
            spot.width,
            spot.height,
            first_spot(windows_10()).words(),
        ));
        keep_out_of_the_way(window.as_weak(), self.log.copy(), BEHIND_TRIES);
        // Turned on with marks up: they show in it now, not at the next check.
        if let Some(shown) = self.shown.clone() {
            self.mirror(&shown);
        }
    }

    fn close_window(&mut self) {
        self.open = false;
        self.marks.clear();
        self.moving = None;
        self.glow = None;
        self.border = None;
        if let Some(window) = self.window.as_ref() {
            window.set_marks(ModelRc::default());
            let _ = window.hide();
        }
        self.log.info("直播画面 closed: 直播模式 is off.");
    }

    /// Mirror `area` from now on, moving 直播画面 to where it belongs for it.
    fn place_at(&mut self, area: MirrorRect) {
        self.area = Some(area);
        self.spot = spot_for(area, &screens(), windows_10());
        if let Some(window) = self.window.as_ref() {
            window.window().set_position(slint::PhysicalPosition::new(self.spot.x, self.spot.y));
            window.window().set_size(slint::PhysicalSize::new(self.spot.width.max(1) as u32, self.spot.height.max(1) as u32));
        }
    }

    /// 直播画面 back when it was minimised (its taskbar button clicked, 显示桌面): Windows gives a capture no picture of a
    /// minimised window, so viewers would see no mark from then on. Only when there is something to show them: 显示桌面
    /// pressed twice brings the windows back as they were only while none of them came back by itself.
    fn bring_back(&self) {
        if self.window.as_ref().is_some_and(back_behind) {
            self.log.info("直播画面: it was minimised; shown again behind every window.");
        }
    }

    /// Where 直播姬 has the game in its scene, so the marks land on the game in the stream; None for the fit 直播姬
    /// gives a new capture. A change goes to the log.
    fn follows(&mut self) -> Option<Follows> {
        let (follows, note) = livehime_follows(self.spot);
        if note != self.follow_note {
            self.log.info(&format!("直播画面: {note}."));
            self.follow_note = note;
        }
        follows
    }

    /// The marks into 直播画面, where 直播姬 shows the game, over the red glow while 黑名单 players are shown. Nothing
    /// for a lobby with no one listed and no 场景 (the ring only with a 嘉宾, a 黑名单 player or
    /// 我's 场景 there).
    fn mirror(&mut self, shown: &Shown) {
        // First: opening mirrors the lobby shown before, and this one's marks then take its place.
        if !self.open {
            self.open_window();
        }
        let Shown { game, screen, frame, ref result, look } = *shown;
        let mine = look == Look::Liked && result.likes.is_empty();
        let marked = look != Look::Clear;
        let shown = overlay_result(result);
        let now = Instant::now();
        self.moving = (marked && overlay::layout::moves(&shown, overlay::Extras { checking: None, mine }, &self.look))
            .then_some(MovingMarks { game, result: shown, mine, since: now, drawn: now });
        self.bring_back();
        // The game's whole window, what 直播姬's 窗口捕捉 shows.
        let area = MirrorRect::new(frame.x, frame.y, frame.w, frame.h);
        if self.area != Some(area) {
            self.place_at(area);
        }
        self.follows = self.follows();
        self.followed = Some(now);
        if marked {
            self.draw_marks(game, &overlay_result(result), mine, overlay::Moment::default());
        } else {
            self.marks.clear();
        }
        // After the marks are drawn, so the glow's fade starts as it shows.
        if glows(result) {
            self.show_glow(MirrorRect::new(screen.x, screen.y, screen.w, screen.h));
        } else {
            self.leave_glow();
        }
        self.compose();
    }

    /// A check runs (the ring turns into 检查中, the cards go, the glow fades): 直播画面
    /// shows none of the last lobby's marks meanwhile.
    fn checking_mirror(&mut self) {
        self.shown = None;
        self.marks.clear();
        self.moving = None;
        self.leave_glow();
        self.compose();
    }

    /// The marks at moment `at`, placed in 直播画面.
    fn draw_marks(&mut self, game: Rect, result: &overlay::CheckResult, mine: bool, at: overlay::Moment) {
        let extras = overlay::Extras { checking: None, mine };
        // As big as on the game's screen: at 150 % the marks there are drawn half as big again.
        let ratio = screen_ratio(MirrorRect::new(game.x, game.y, game.w, game.h));
        let style = overlay::Style { look: &self.look, face: self.face.as_ref(), at, ratio };
        // Never the 黑名单 names: viewers see 玩家一, 玩家二 and the tags on the card, or no card (设置 › 直播黑名单 不显示).
        let card_off = self.store.borrow().settings.stream_card_off;
        let left_out: &[&str] = if card_off { &["hit_card"] } else { &[] };
        let frame = overlay::render_without(&for_viewers(result), extras, ltrb(game), &style, left_out);
        self.marks.clear();
        if let Some(frame) = frame {
            let (width, height) = (frame.pixmap.width(), frame.pixmap.height());
            let picture = slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&straight(frame.pixmap.data()), width, height));
            self.marks.push(Drawn { at: (frame.x, frame.y), size: (width, height), picture });
        }
    }

    /// Marks that move, drawn again at this moment, 45 ms apart; true when they were.
    fn move_marks(&mut self) -> bool {
        let Some(moving) = self.moving.as_mut() else { return false };
        if moving.drawn.elapsed().as_millis() < app::wiring::scene_feed::EVERY_MS {
            return false;
        }
        moving.drawn = Instant::now();
        let (game, result, mine) = (moving.game, moving.result.clone(), moving.mine);
        let at = overlay::Moment::after(moving.since.elapsed().as_secs_f32());
        self.draw_marks(game, &result, mine, at);
        true
    }

    /// `picture` (`size` screen pixels at `at` on the screen) where 直播姬 shows that spot of the game.
    fn placed(&self, at: (i32, i32), size: (u32, u32), picture: slint::Image, opacity: f32) -> Option<MirrorMark> {
        let (window, area) = (self.window.as_ref()?, self.area?);
        let ratio = window.window().scale_factor();
        let [x, y, width, height] = mark_at(at, size, area, (self.spot.width, self.spot.height), self.follows, ratio);
        Some(MirrorMark { picture, x, y, width, height, opacity })
    }

    /// The glow round the game's screen, as on the screen: already there, it goes on breathing.
    fn show_glow(&mut self, area: MirrorRect) {
        if self.glow.as_ref().is_some_and(|glow| glow.area == area && glow.leaving.is_none()) {
            return;
        }
        let (width, height) = (area.width.max(1) as u32, area.height.max(1) as u32);
        let Some(pixmap) = overlay::glow::paint(width, height, screen_ratio(area)) else { return };
        let picture = slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(pixmap.data(), width, height));
        self.glow = Some(MirrorGlow { area, picture, since: Instant::now(), leaving: None });
    }

    /// The glow away with a fade.
    fn leave_glow(&mut self) {
        let Some(glow) = self.glow.as_mut() else { return };
        if glow.leaving.is_none() {
            let now = glow.opacity().map_or(0.0, f64::from);
            glow.leaving = Some(now);
            glow.since = Instant::now();
        }
    }

    /// The 嘉宾 scene's latest frame, placed, or none once it has stopped.
    fn take_border(&mut self) -> bool {
        let (number, shot) = self.feed.borrow().shot();
        if number == self.taken {
            return false;
        }
        self.taken = number;
        self.border = shot.map(|shot| border_from(&shot));
        true
    }

    /// 直播画面 as it is now: the glow under the border, the border under the marks.
    fn compose(&mut self) {
        let glow = self.glow.as_ref().and_then(|glow| {
            let opacity = glow.opacity()?;
            let size = (glow.area.width.max(1) as u32, glow.area.height.max(1) as u32);
            self.placed((glow.area.x, glow.area.y), size, glow.picture.clone(), opacity)
        });
        let drawn = self.border.iter().chain(&self.marks);
        let placed: Vec<MirrorMark> = drawn.filter_map(|d| self.placed(d.at, d.size, d.picture.clone(), 1.0)).collect();
        let all: Vec<MirrorMark> = glow.into_iter().chain(placed).collect();
        let Some(window) = self.window.as_ref() else { return };
        if all.is_empty() {
            if window.get_marks().row_count() > 0 {
                window.set_marks(ModelRc::default());
            }
        } else {
            window.set_marks(ModelRc::new(VecModel::from(all)));
        }
    }

    /// One turn of the timer while 直播画面 is up (every 45 ms there): the glow breathes or fades,
    /// and the scene's next frame is taken.
    fn step(&mut self) {
        self.feed.borrow_mut().wanted = self.open;
        if !self.open {
            return;
        }
        let breathing = self.glow.is_some();
        if self.glow.as_ref().is_some_and(|glow| glow.opacity().is_none()) {
            self.glow = None;
        }
        let moved = self.move_marks();
        // 直播姬's layout read again now and then: a capture moved or added there is followed at once.
        let refollowed = self.followed.is_none_or(|at| at.elapsed().as_millis() >= FOLLOW_MS) && {
            self.followed = Some(Instant::now());
            // Behind every window again: clicked on its taskbar button or switched to, it came to the front.
            if let Some(window) = self.window.as_ref() {
                send_behind(window);
            }
            if self.glow.is_some() || self.border.is_some() || !self.marks.is_empty() {
                self.bring_back();
            }
            let follows = self.follows();
            std::mem::replace(&mut self.follows, follows) != self.follows
        };
        if self.take_border() || breathing || moved || refollowed {
            self.compose();
        }
    }

    fn hide_mirror(&mut self) {
        self.shown = None;
        self.marks.clear();
        self.moving = None;
        self.leave_glow();
        self.compose();
    }
}

/// How often, 100 ms apart, 直播画面's window is looked for to put it behind every window: opened as the app starts, it
/// is made only once the event loop runs.
const BEHIND_TRIES: u32 = 50;

/// 直播画面 never in the way: clicks go through it to what is under it, and it stays behind every window. On Windows 10
/// it sits on the game's screen, so without this it would cover the screen and take every click. Its window is made
/// once the event loop runs (the log said "click-through: false" for one opened as the app starts), so it is looked for
/// again until it is there; so is its taskbar button, which needs the window too.
fn keep_out_of_the_way(window: slint::Weak<StreamMirrorWindow>, log: AppLog, tries: u32) {
    use slint::winit_030::{winit::window::WindowLevel, WinitWindowAccessor};
    let Some(strong) = window.upgrade() else { return };
    let through = strong.window().with_winit_window(|winit| {
        winit.set_window_level(WindowLevel::AlwaysOnBottom);
        winit.set_cursor_hittest(false).is_ok()
    });
    match through {
        Some(through) => {
            // The taskbar button too, only now: before its window is made there is no handle to change (opened as the app
            // starts, it said "unknown" and kept its button on Windows 11).
            log.info(&format!("直播画面 taskbar button: {}.", taskbar_button(&strong, windows_10())));
            log.info(&format!("直播画面: behind every window, click-through: {through}."));
            hide_from_screen(&strong, &log);
        }
        None if tries > 0 => slint::Timer::single_shot(std::time::Duration::from_millis(100), move || {
            keep_out_of_the_way(window, log, tries - 1);
        }),
        None => log.warn("直播画面: its window never came up, so it could not be put behind every window."),
    }
}

/// 直播画面 kept from the streamer's eyes on Windows 10, where it sits on the game's screen behind every window and so
/// showed its marks wherever the desktop is bare (win10-check 48204080760: the 黑名单 box and a red line round the
/// screen on the desktop the moment the game turned see-through): one step above see-through (alpha 1 of 255). Windows
/// Graphics Capture, as 直播姬 captures, still takes the window's own picture, marks and all, with its clear
/// background (win10-check 48171169366). DWM's cloak hid it too but streaming apps leave cloaked windows out of their
/// window lists, and an empty region left nothing to capture. BLACKLIST_DETECT_STREAM_HIDE=none leaves it as it was,
/// for the stream check's control.
#[cfg(windows)]
fn hide_from_screen(window: &StreamMirrorWindow, log: &AppLog) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if !windows_10() {
        return;
    }
    let way = std::env::var("BLACKLIST_DETECT_STREAM_HIDE").unwrap_or_else(|_| "alpha".into());
    if way == "none" {
        return;
    }
    let handle = window.window().window_handle();
    let Ok(RawWindowHandle::Win32(raw)) = handle.window_handle().map(|h| h.as_raw()) else { return };
    let taken = win::float::hide_from_screen(raw.hwnd.get(), &way);
    log.info(&format!("直播画面: kept from the screen ({way}): {taken}."));
}

#[cfg(not(windows))]
fn hide_from_screen(_window: &StreamMirrorWindow, _log: &AppLog) {}

/// 直播画面 behind every window on Windows 10, where it sits on the game's screen.
#[cfg(windows)]
fn send_behind(window: &StreamMirrorWindow) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if !windows_10() {
        return;
    }
    let handle = window.window().window_handle();
    if let Ok(RawWindowHandle::Win32(raw)) = handle.window_handle().map(|h| h.as_raw()) {
        win::float::to_bottom(raw.hwnd.get());
    }
}

#[cfg(not(windows))]
fn send_behind(_window: &StreamMirrorWindow) {}

/// 直播画面 shown again behind every window where it is minimised; true when it was.
#[cfg(windows)]
fn back_behind(window: &StreamMirrorWindow) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window.window().window_handle();
    let Ok(RawWindowHandle::Win32(raw)) = handle.window_handle().map(|h| h.as_raw()) else { return false };
    win::float::back_behind(raw.hwnd.get())
}

#[cfg(not(windows))]
fn back_behind(_window: &StreamMirrorWindow) -> bool {
    false
}

/// The 嘉宾 scene's frame as it is on the screen.
fn border_from(shot: &SceneShot) -> Drawn {
    let picture = slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(&shot.rgba, shot.width, shot.height));
    Drawn { at: (shot.area[0], shot.area[1]), size: (shot.width, shot.height), picture }
}

/// Whether 直播画面 keeps its taskbar button, what it has now for the log ("kept ...", "none ...", or "unknown" off
/// Windows). On Windows 10 it must: Windows 10 captures no window that never takes the focus (ui_stream: no-focus left
/// out there). Windows 11 took one without (v1.0.1 made it so) until its build 26100 (24H2), which refuses it as Windows
/// 10 does, and viewers got no mark at all (stream-probe 53238405630: 0x80070057 at every place; with the button, all of
/// them, 53239010059). So there Windows is asked, as a streaming app asks it, and gets the button back when it refuses.
#[cfg(windows)]
fn taskbar_button(window: &StreamMirrorWindow, windows_10: bool) -> &'static str {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if windows_10 {
        return "kept (Windows 10 captures it only with one)";
    }
    let handle = window.window().window_handle();
    let Ok(RawWindowHandle::Win32(raw)) = handle.window_handle().map(|h| h.as_raw()) else { return "unknown" };
    let hwnd = raw.hwnd.get();
    button_for(win::float::taskbar_button(hwnd, false), || win::wgc::capture::answer(hwnd), || win::float::taskbar_button(hwnd, true))
}

/// The taskbar button of 直播画面 on Windows 11, tried without one (`off`: the style held): what Windows answers when a
/// streaming app asks to capture it (`ask`, wgc::capture::answer; None: it cannot be asked), and the button given back
/// (`back`) when it refuses.
#[cfg_attr(not(windows), allow(dead_code))]
fn button_for(off: bool, ask: impl Fn() -> Option<u32>, back: impl Fn() -> bool) -> &'static str {
    let taken = |answer: Option<u32>| matches!(answer, None | Some(win::wgc::ACCEPTED));
    match (off, taken(ask())) {
        (true, true) => "none (Windows 11)",
        (false, true) => "kept (the style did not hold)",
        (_, false) if back() && taken(ask()) => "kept (this Windows 11 captures it only with one)",
        (_, false) => "kept (Windows refuses to let it be captured even with one)",
    }
}

#[cfg(not(windows))]
fn taskbar_button(_window: &StreamMirrorWindow, _windows_10: bool) -> &'static str {
    "unknown"
}

/// The monitors in screen pixels, the primary first; none off Windows.
fn screens() -> Vec<MirrorRect> {
    win::placement::screens().iter().map(|s| MirrorRect::new(s.area.x, s.area.y, s.area.width, s.area.height)).collect()
}

#[cfg(windows)]
fn windows_10() -> bool {
    win::machine::build() < 22000
}

#[cfg(not(windows))]
fn windows_10() -> bool {
    false
}

/// Where 直播姬's scene has the game and 直播画面 (win::livehime::follow), all in screen pixels: this app sees
/// the screen unscaled, so no scale stands between them.
#[cfg(windows)]
fn livehime_follows(spot: MirrorRect) -> (Option<Follows>, String) {
    use win::livehime::{desktop, follow, layout};
    let text = layout::collection_path(None).and_then(|path| std::fs::read_to_string(path).ok());
    let parsed = text.as_deref().and_then(|text| layout::placements(text).ok());
    let scene = parsed.as_ref().map(|(current, placed)| (current.as_str(), placed.as_slice()));
    let (x, y, w, h) = (i64::from(spot.x), i64::from(spot.y), i64::from(spot.width), i64::from(spot.height));
    let mirror = follow::Mirror { mine: (x, y, x + w, y + h), width: w, height: h };
    let (found, note) = follow::where_livehime_has_it(scene, TITLE, &desktop::captured_rect, &mirror, &|x, y| (x, y, 1.0));
    (found.map(|f| Follows { scale: f.scale, start: f.start, corner: (f.corner.0 as i32, f.corner.1 as i32) }), note)
}

#[cfg(not(windows))]
fn livehime_follows(_spot: MirrorRect) -> (Option<Follows>, String) {
    (None, "draws the game fitted and centered (no 直播姬 here)".into())
}

/// tiny-skia's premultiplied RGBA as straight RGBA (Slint's images are straight).
pub fn straight(premultiplied: &[u8]) -> Vec<u8> {
    let mut out = premultiplied.to_vec();
    for pixel in out.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    out
}

impl Overlay for WithStream {
    fn dress(&mut self, scene: &str) {
        self.look = look_of(scene);
        self.screen.dress(scene);
    }
    fn tick(&mut self) {
        self.sync();
        self.step();
        self.screen.tick();
    }
    fn checking(&mut self, button: Rect, target: Target) {
        self.screen.checking(button, target);
        self.checking_mirror();
    }
    fn follow(&mut self) -> app::wiring::stubs::Followed {
        self.screen.follow()
    }
    fn show(&mut self, game_rect: Rect, result: &CheckResult, look: Look, target: Target) {
        if target == Target::Screen {
            self.screen.show(game_rect, result, look, target);
        }
        let game = result.game_box.unwrap_or(game_rect);
        let shown = Shown { game, screen: result.game_area.unwrap_or(game), frame: result.window_frame.unwrap_or(game), result: result.clone(), look };
        if self.streaming() {
            self.mirror(&shown);
        }
        self.shown = Some(shown);
    }
    fn hide(&mut self) {
        self.screen.hide();
        self.hide_mirror();
    }
}

/// The check as viewers may see it: each 黑名单 player's name turned into 玩家一, 玩家二 ... in the order they are
/// listed (the same name keeps its number); 嘉宾 and the rest as they are.
fn for_viewers(result: &overlay::CheckResult) -> overlay::CheckResult {
    let mut named: Vec<String> = Vec::new();
    let mut out = result.clone();
    for seat in &mut out.seats {
        if matches!(seat.kind, overlay::SeatKind::Blacklist { .. }) {
            let number = match named.iter().position(|name| *name == seat.name) {
                Some(at) => at + 1,
                None => {
                    named.push(seat.name.clone());
                    named.len()
                }
            };
            seat.name = format!("玩家{}", chinese_number(number));
        }
    }
    out
}

/// 1 to 99 in Chinese numerals: 一, 十, 十二, 二十三.
fn chinese_number(n: usize) -> String {
    const DIGITS: [&str; 10] = ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
    match n {
        0..=9 => DIGITS[n].to_string(),
        10..=19 => format!("十{}", if n == 10 { "" } else { DIGITS[n - 10] }),
        _ => format!("{}十{}", DIGITS[(n / 10) % 10], if n.is_multiple_of(10) { "" } else { DIGITS[n % 10] }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Her setup (docs/dev/research/her-flow-2026-10-18.md): Windows 10, one 1920x1080 screen, MuMu windowed.
    const HER_SCREEN: MirrorRect = MirrorRect::new(0, 0, 1920, 1080);
    const HER_GAME: MirrorRect = MirrorRect::new(191, 83, 1538, 914);

    #[test]
    fn on_windows_10_the_mirror_is_wholly_on_the_games_screen() {
        // At the screen's edge Windows 10 captured one column of the marks; on the screen it captures all of them.
        let spot = spot_for(HER_GAME, &[HER_SCREEN], true);
        assert_eq!(spot, MirrorRect::new(0, 0, 1920, 1080));
        assert_eq!(first_spot(true), Spot::On);
        // A second screen on the right: still on the game's screen, not at the rightmost one's edge.
        let right = MirrorRect::new(1920, 0, 2560, 1440);
        assert_eq!(spot_for(HER_GAME, &[HER_SCREEN, right], true), MirrorRect::new(0, 0, 1920, 1080));
        let on_right = MirrorRect::new(2100, 100, 1600, 900);
        assert_eq!(spot_for(on_right, &[HER_SCREEN, right], true), MirrorRect::new(1920, 0, 2560, 1440));
        // A 21:9 screen: 16:9 inside it, not as wide as it and a quarter below it.
        let wide = MirrorRect::new(0, 0, 2560, 1080);
        assert_eq!(spot_for(MirrorRect::new(320, 0, 1920, 1080), &[wide], true), MirrorRect::new(0, 0, 1920, 1080));
        let wider = MirrorRect::new(0, 0, 3440, 1440);
        assert_eq!(spot_for(MirrorRect::new(0, 0, 3440, 1440), &[wider], true), MirrorRect::new(0, 0, 2560, 1440));
        // A 16:10 screen keeps the full width: 1920x1080 fits in 1920x1200.
        let tall = MirrorRect::new(0, 0, 1920, 1200);
        assert_eq!(spot_for(MirrorRect::new(0, 0, 1920, 1200), &[tall], true), MirrorRect::new(0, 0, 1920, 1080));
        // On Windows 11, off the screen, it stays as wide as the game's screen.
        assert_eq!(spot_for(MirrorRect::new(320, 0, 1920, 1080), &[wide], false).width, 2560);
    }

    #[test]
    fn a_windows_11_that_captures_no_window_without_a_button_gets_it_back() {
        use std::cell::Cell;
        const REFUSED: Option<u32> = Some(0x8007_0057);
        let says = |without: Option<u32>, with: Option<u32>| {
            let button = Cell::new(false);
            let words = button_for(true, || if button.get() { with } else { without }, || {
                button.set(true);
                true
            });
            (words, button.get())
        };
        // Up to 23H2 it is captured without one, and has none, as in v1.0.1; so where Windows cannot be asked.
        assert_eq!(says(Some(win::wgc::ACCEPTED), Some(win::wgc::ACCEPTED)), ("none (Windows 11)", false));
        assert_eq!(says(None, None), ("none (Windows 11)", false));
        // From build 26100 (24H2) on it is refused until it has its button again.
        assert_eq!(says(REFUSED, Some(win::wgc::ACCEPTED)), ("kept (this Windows 11 captures it only with one)", true));
        assert_eq!(says(REFUSED, REFUSED), ("kept (Windows refuses to let it be captured even with one)", true));
    }

    #[test]
    fn on_windows_11_the_mirror_sits_right_of_every_screen() {
        let left = MirrorRect::new(-2560, 0, 2560, 1440);
        let spot = spot_for(HER_GAME, &[HER_SCREEN, left], false);
        assert_eq!((spot.x, spot.y, spot.width), (1919 + 64, 0, 1920));
    }

    #[test]
    fn marks_in_the_mirror_are_in_logical_units_at_125_percent() {
        // Full-screen game, mirror as big as the screen: a mark at (100, 200) 50x40 screen pixels.
        let at_100 = mark_at((100, 200), (50, 40), HER_SCREEN, (1920, 1080), None, 1.0);
        assert_eq!(at_100, [100.0, 200.0, 50.0, 40.0]);
        // At 125 % Slint multiplies by 1.25 again, so it is handed the screen pixels divided by 1.25.
        let at_125 = mark_at((100, 200), (50, 40), HER_SCREEN, (1920, 1080), None, 1.25);
        assert_eq!(at_125, [80.0, 160.0, 40.0, 32.0]);
    }

    #[test]
    fn marks_go_where_livehime_shows_the_game() {
        // 直播姬 shows the game at half size from (40, 30) in 直播画面's capture.
        let follows = Follows { scale: 0.5, start: (40.0, 30.0), corner: (HER_GAME.x, HER_GAME.y) };
        let mark = mark_at((HER_GAME.x + 200, HER_GAME.y + 100), (60, 20), HER_GAME, (1920, 1080), Some(follows), 1.0);
        assert_eq!(mark, [140.0, 80.0, 30.0, 10.0]);
    }

    use app::wiring::stubs::{MarkKind, Quiet, SeatMark};

    fn streaming() -> (WithStream, Feed) {
        crate::shots::init();
        let mut store = crate::list::render::seeded("normal");
        store.settings.stream_mode = true;
        let feed = Feed::default();
        let stream = WithStream::new(Box::new(Quiet), Rc::new(RefCell::new(store)), AppLog::none(), feed.clone());
        (stream, feed)
    }

    /// A lobby with a 黑名单 player, the game filling a 1920x1080 screen.
    fn hit_lobby(hits: bool) -> CheckResult {
        let kind = if hits { MarkKind::Blacklist { tags: vec!["挂机".into()] } } else { MarkKind::Guest };
        CheckResult {
            seats: vec![SeatMark { name: "示例坏人".into(), rect: Rect { x: 600, y: 300, w: 200, h: 40 }, kind }],
            button_box: Some(Rect { x: 700, y: 900, w: 500, h: 90 }),
            game_box: Some(Rect { x: 0, y: 0, w: 1920, h: 1080 }),
            ..CheckResult::default()
        }
    }

    fn marks(stream: &WithStream) -> Vec<MirrorMark> {
        stream.window.as_ref().map(|window| window.get_marks().iter().collect()).unwrap_or_default()
    }

    /// 直播画面's size in Slint's units: off Windows 1920x1080 (no screens known); on Windows as wide as the
    /// machine's own first screen (a CI runner's is 1024 wide), so the game filling the screen fills it.
    fn mirror_size(stream: &WithStream) -> (f32, f32) {
        let ratio = screen_ratio(MirrorRect::new(0, 0, 1920, 1080));
        (stream.spot.width as f32 / ratio, stream.spot.height as f32 / ratio)
    }

    #[test]
    fn the_stream_shows_the_red_glow_under_the_marks_breathing_and_fading_out() {
        let (mut stream, feed) = streaming();
        stream.tick();
        assert!(stream.open && feed.borrow().wanted, "直播画面 is up and wants the scene's frames");
        let lobby = hit_lobby(true);
        let started = std::time::Instant::now();
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &lobby, Look::Hit, Target::Stream);
        let shown = marks(&stream);
        let waited = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        assert_eq!(shown.len(), 2, "the glow and the ring");
        let glow = &shown[0];
        // Round the whole game, under the ring; it fades in from nothing. The fade runs on the clock, so it is held
        // to where it can be after the time this took (a loaded runner took 70 ms, a quarter of the fade).
        let (width, height) = mirror_size(&stream);
        assert_eq!((glow.x, glow.y, glow.width, glow.height), (0.0, 0.0, width, height));
        if waited < overlay::glow::FADE_MS {
            let most = f32::from(overlay::glow::opacity(waited, None).unwrap()) / 255.0;
            assert!(glow.opacity <= most + 0.01 && glow.opacity < 1.0, "fading in: {} after {waited} ms", glow.opacity);
        }
        assert_eq!(shown[1].opacity, 1.0);
        std::thread::sleep(std::time::Duration::from_millis(400));
        stream.tick();
        let breathing = marks(&stream)[0].opacity;
        assert!(breathing > 0.68 && breathing <= 1.0, "breathing: {breathing}");
        // The same lobby checked again: it goes on breathing, not from nothing.
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &lobby, Look::Hit, Target::Stream);
        assert!(marks(&stream)[0].opacity > 0.6);
        // A lobby with nobody on the 黑名单: the glow fades out and is gone.
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &hit_lobby(false), Look::Liked, Target::Stream);
        assert!(marks(&stream)[0].opacity <= breathing + 0.01, "fading out");
        std::thread::sleep(std::time::Duration::from_millis(300));
        stream.tick();
        assert!(marks(&stream).iter().all(|mark| mark.opacity == 1.0), "the glow is gone, the marks stay");
        // Everything down: nothing left.
        stream.hide();
        assert!(marks(&stream).is_empty());
    }

    #[test]
    fn the_stream_shows_the_guest_scene_as_it_plays_and_not_after() {
        let (mut stream, feed) = streaming();
        stream.tick();
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &hit_lobby(false), Look::Liked, Target::Stream);
        assert_eq!(marks(&stream).len(), 1, "the ring");
        // The scene plays over the game's lower half.
        feed.borrow_mut().put(SceneShot { area: [0, 540, 1920, 540], width: 1920, height: 540, rgba: [200, 40, 90, 255].repeat(1920 * 540) });
        stream.tick();
        let shown = marks(&stream);
        assert_eq!(shown.len(), 2, "the border under the ring");
        let (width, height) = mirror_size(&stream);
        assert_eq!((shown[0].x, shown[0].y, shown[0].width, shown[0].height), (0.0, height / 2.0, width, height / 2.0));
        assert_eq!(shown[0].opacity, 1.0);
        // Its next frame takes the place of the last.
        feed.borrow_mut().put(SceneShot { area: [0, 540, 1920, 540], width: 1920, height: 540, rgba: [0; 4].repeat(1920 * 540) });
        stream.tick();
        assert_eq!(marks(&stream).len(), 2);
        // Stopped: gone from 直播画面.
        feed.borrow_mut().clear();
        stream.tick();
        assert_eq!(marks(&stream).len(), 1, "only the ring");
    }

    fn pixels(mark: &MirrorMark) -> Vec<u8> {
        mark.picture.to_rgba8().map(|buffer| buffer.as_bytes().to_vec()).unwrap_or_default()
    }

    #[test]
    fn a_scenes_moving_marks_move_in_the_stream_too() {
        let (mut stream, _feed) = streaming();
        stream.tick();
        // 竖琴清风 draws its ring, badge and 嘉宾 card moving.
        stream.dress("lyre");
        let mut guest = hit_lobby(false);
        guest.likes = vec!["示例坏人".into()];
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &guest, Look::Liked, Target::Stream);
        let first = pixels(&marks(&stream)[0]);
        assert!(!first.is_empty());
        std::thread::sleep(std::time::Duration::from_millis(300));
        stream.tick();
        assert_ne!(pixels(&marks(&stream)[0]), first, "the marks stand still");
        // 玫瑰花边's look only colours the marks: they stand still.
        stream.dress("lace");
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &guest, Look::Liked, Target::Stream);
        let still = pixels(&marks(&stream)[0]);
        std::thread::sleep(std::time::Duration::from_millis(100));
        stream.tick();
        assert_eq!(pixels(&marks(&stream)[0]), still);
    }

    #[test]
    fn a_lobby_that_opens_the_stream_window_moves_its_own_marks() {
        // Opening 直播画面 mirrored the lobby before, and its moving marks stayed in place of the new lobby's.
        let (mut stream, _feed) = streaming();
        stream.dress("lyre");
        let mut guest = hit_lobby(false);
        guest.likes = vec!["示例坏人".into()];
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &guest, Look::Liked, Target::Stream);
        stream.open = false;
        let moved = Rect { x: 100, y: 50, w: 1600, h: 900 };
        let newer = CheckResult { game_box: Some(moved), ..guest };
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &newer, Look::Liked, Target::Stream);
        assert_eq!(stream.moving.as_ref().map(|moving| moving.game), Some(moved));
    }

    #[test]
    fn a_clean_lobby_puts_nothing_in_the_stream() {
        let (mut stream, _feed) = streaming();
        stream.tick();
        let mut clean = hit_lobby(false);
        clean.seats.clear();
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &clean, Look::Clear, Target::Stream);
        assert!(marks(&stream).is_empty(), "no 未发现黑名单 ring or badge in 直播画面");
        // 我's 场景 greets it: the rose ring and the heart.
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &clean, Look::Liked, Target::Stream);
        assert_eq!(marks(&stream).len(), 1);
        // A 黑名单 player there: the ring and the card with 玩家一 (one picture), never the names.
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &hit_lobby(true), Look::Hit, Target::Stream);
        assert_eq!(marks(&stream).len(), 2, "the glow and the marks");
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &clean, Look::Clear, Target::Stream);
        assert!(marks(&stream).iter().all(|mark| mark.opacity < 1.0), "only the glow fading out: {}", marks(&stream).len());
    }

    #[test]
    fn viewers_see_players_numbered_with_their_tags_never_names() {
        let seat = |name: &str, kind: overlay::SeatKind| overlay::Seat { name: name.into(), rect: [0, 0, 10, 10], kind };
        let hit = |tags: &[&str]| overlay::SeatKind::Blacklist { tags: tags.iter().map(|t| t.to_string()).collect() };
        let result = overlay::CheckResult {
            seats: vec![
                seat("示例坏人", hit(&["挂机"])),
                seat("心动小鹿", overlay::SeatKind::Guest),
                seat("坏人二号", hit(&["骂人", "演员"])),
                seat("示例坏人", hit(&["挂机"])),
            ],
            ..Default::default()
        };
        let seen = for_viewers(&result);
        let names: Vec<&str> = seen.seats.iter().map(|seat| seat.name.as_str()).collect();
        assert_eq!(names, ["玩家一", "心动小鹿", "玩家二", "玩家一"]);
        assert_eq!(seen.seats[2].kind, hit(&["骂人", "演员"]), "the tags stay");
        assert_eq!([1, 2, 9, 10, 11, 12, 20, 23].map(chinese_number), ["一", "二", "九", "十", "十一", "十二", "二十", "二十三"]);
    }

    #[test]
    fn the_card_shows_on_stream_unless_set_to_show_none() {
        let (mut stream, _feed) = streaming();
        stream.tick();
        let button = Rect { x: 700, y: 900, w: 500, h: 90 };
        stream.show(button, &hit_lobby(true), Look::Hit, Target::Stream);
        // The marks' picture, not the glow round the whole screen.
        let width = |stream: &WithStream| marks(stream).iter().map(|mark| mark.width).fold(f32::MAX, f32::min);
        let with_card = width(&stream);
        // 设置 › 直播黑名单 不显示: v1.0.1's way, the ring alone.
        stream.store.borrow_mut().settings.stream_card_off = true;
        stream.show(button, &hit_lobby(true), Look::Hit, Target::Stream);
        let ring_only = width(&stream);
        assert!(with_card > ring_only + 50.0, "the card beside the ring: {with_card} vs {ring_only}");
    }

    #[test]
    fn a_check_takes_the_last_lobbys_marks_out_of_the_stream() {
        let (mut stream, _feed) = streaming();
        stream.tick();
        let button = Rect { x: 700, y: 900, w: 500, h: 90 };
        stream.show(button, &hit_lobby(true), Look::Hit, Target::Stream);
        assert_eq!(marks(&stream).len(), 2, "the glow and the ring");
        // The next check starts: the ring turns into 检查中 on the screen, and 直播画面 shows none of the old lobby.
        stream.checking(button, Target::Stream);
        assert!(marks(&stream).iter().all(|mark| mark.opacity < 1.0), "only the glow fading out");
        std::thread::sleep(std::time::Duration::from_millis(300));
        stream.tick();
        assert!(marks(&stream).is_empty());
    }

    #[test]
    fn turning_on_the_stream_mirrors_the_marks_already_up() {
        let (mut stream, _feed) = streaming();
        stream.store.borrow_mut().settings.stream_mode = false;
        stream.tick();
        assert!(!stream.open);
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &hit_lobby(false), Look::Liked, Target::Screen);
        // 直播模式 turned on with the marks still up: they show at once, not at the next check.
        stream.store.borrow_mut().settings.stream_mode = true;
        stream.tick();
        assert!(stream.open);
        assert_eq!(marks(&stream).len(), 1, "the ring");
        // Taken down meanwhile: nothing to mirror next time.
        stream.store.borrow_mut().settings.stream_mode = false;
        stream.tick();
        stream.hide();
        stream.store.borrow_mut().settings.stream_mode = true;
        stream.tick();
        assert!(marks(&stream).is_empty());
    }

    #[test]
    fn the_stream_covers_the_games_whole_window_not_just_its_picture() {
        let (mut stream, _feed) = streaming();
        stream.tick();
        // MuMu's window with its title bar and side bar; the game's picture inside it.
        let mut lobby = hit_lobby(false);
        lobby.game_box = Some(Rect { x: 191, y: 120, w: 1500, h: 844 });
        lobby.window_frame = Some(Rect { x: 191, y: 83, w: 1538, h: 914 });
        stream.show(Rect { x: 700, y: 900, w: 500, h: 90 }, &lobby, Look::Liked, Target::Stream);
        assert_eq!(stream.area, Some(HER_GAME));
    }

    #[test]
    fn premultiplied_pixels_become_straight() {
        assert_eq!(straight(&[100, 50, 0, 128, 0, 0, 0, 0, 10, 20, 30, 255]), vec![199, 100, 0, 128, 0, 0, 0, 0, 10, 20, 30, 255]);
    }
}
