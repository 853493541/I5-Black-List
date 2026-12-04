//! 直播模式's marks (ui_stream.StreamMirror): the marks a check shows, copied into 直播画面 where they are over the
//! game, for 直播姬 to capture; on the screen too in 完整模式, only there in 基础模式.

use crate::stream::mirror::{fit, place, to_window, Follows, Rect as MirrorRect, Spot};
use crate::{MirrorMark, StreamMirrorWindow};
use app::wiring::marks::{look_of, ltrb, overlay_result};
use app::wiring::startup::AppLog;
use app::wiring::stubs::{CheckResult, Look, Overlay, Rect, Target};
use data::store::Store;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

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
}

/// Where 直播画面 sits for `area`: as wide as area's screen, 16:9, at the first spot Windows captures there. On
/// Windows 10 that touches the rightmost screen by a pixel, because Windows 10 shows 直播姬 a blank picture of a
/// window wholly off the screen; on Windows 11 it is just right of every screen. With no screens known (not
/// Windows), area stands in for the screen.
pub fn spot_for(area: MirrorRect, screens: &[MirrorRect], windows_10: bool) -> MirrorRect {
    let fallback = [area];
    let screens = if screens.is_empty() { &fallback[..] } else { screens };
    place(area, Spot::to_try(windows_10)[0], screens)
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
    pub fn new(screen: Box<dyn Overlay>, store: Rc<RefCell<Store>>, log: AppLog) -> WithStream {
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
        }
    }

    fn streaming(&self) -> bool {
        !self.store.borrow().settings.stream_mode.is_empty()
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
        // Never in the way: clicks go through it to what is under it, and it stays behind every window.
        use slint::winit_030::{winit::window::WindowLevel, WinitWindowAccessor};
        let through = window.window().with_winit_window(|winit| {
            winit.set_window_level(WindowLevel::AlwaysOnBottom);
            winit.set_cursor_hittest(false).is_ok()
        });
        let spot = self.spot;
        self.log.info(&format!(
            "直播画面 opened at ({}, {}) {}x{}, click-through: {}.",
            spot.x,
            spot.y,
            spot.width,
            spot.height,
            through.unwrap_or(false)
        ));
    }

    fn close_window(&mut self) {
        self.open = false;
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

    /// The marks into 直播画面, where 直播姬 shows the game.
    fn mirror(&mut self, game: Rect, result: &CheckResult, look: Look) {
        let extras = overlay::Extras { checking: None, mine: look == Look::Liked && result.likes.is_empty() };
        let style = overlay::Style { look: &self.look, face: self.face.as_ref(), at: overlay::Moment::default(), ratio: 1.0 };
        // Never the card with the 黑名单 names: viewers see the marks, not who is on the list.
        let Some(frame) = overlay::render_without(&overlay_result(result), extras, ltrb(game), &style, &["hit_card"]) else { return self.hide_mirror() };
        if !self.open {
            self.open_window();
        }
        let area = MirrorRect::new(game.x, game.y, game.w, game.h);
        if self.area != Some(area) {
            self.place_at(area);
        }
        let follows = self.follows();
        let Some(window) = self.window.as_ref() else { return };
        let (width, height) = (frame.pixmap.width(), frame.pixmap.height());
        let ratio = window.window().scale_factor();
        let [x, y, w, h] = mark_at((frame.x, frame.y), (width, height), area, (self.spot.width, self.spot.height), follows, ratio);
        let picture = slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&straight(frame.pixmap.data()), width, height));
        window.set_marks(ModelRc::new(VecModel::from(vec![MirrorMark { picture, x, y, width: w, height: h }])));
    }

    fn hide_mirror(&mut self) {
        if let Some(window) = self.window.as_ref() {
            if window.get_marks().row_count() > 0 {
                window.set_marks(ModelRc::default());
            }
        }
    }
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
        self.screen.tick();
    }
    fn checking(&mut self, button: Rect) {
        self.screen.checking(button);
    }
    fn follow(&mut self) {
        self.screen.follow();
    }
    fn show(&mut self, game_rect: Rect, result: &CheckResult, look: Look, target: Target) {
        if target == Target::Screen {
            self.screen.show(game_rect, result, look, target);
        }
        if self.streaming() {
            self.mirror(result.game_box.unwrap_or(game_rect), result, look);
        }
    }
    fn hide(&mut self) {
        self.screen.hide();
        self.hide_mirror();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Her setup (docs/dev/research/her-flow-2026-10-18.md): Windows 10, one 1920x1080 screen, MuMu windowed.
    const HER_SCREEN: MirrorRect = MirrorRect::new(0, 0, 1920, 1080);
    const HER_GAME: MirrorRect = MirrorRect::new(191, 83, 1538, 914);

    #[test]
    fn on_windows_10_the_mirror_touches_the_screen_by_one_pixel_and_covers_nothing() {
        let spot = spot_for(HER_GAME, &[HER_SCREEN], true);
        assert_eq!(spot, MirrorRect::new(1919, 0, 1920, 1080));
        // One column on the screen, the rest past its right edge.
        assert_eq!(spot.x, HER_SCREEN.right());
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

    #[test]
    fn premultiplied_pixels_become_straight() {
        assert_eq!(straight(&[100, 50, 0, 128, 0, 0, 0, 0, 10, 20, 30, 255]), vec![199, 100, 0, 128, 0, 0, 0, 0, 10, 20, 30, 255]);
    }
}
