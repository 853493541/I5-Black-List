//! The flow's corner message on the real cards: the queue in notices::queue, one
//! NoticeWindow per card, measured by a hidden card of its own.

use crate::notices::corner::Message;
use crate::notices::queue::{CornerNotice, Measure};
use crate::notices::view::fill_notice;
use crate::NoticeWindow;
use app::wiring::stubs::{CheckResult, Notice, NoticeKind, SeatMark};
use slint::winit_030::winit::window::WindowAttributes;
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

/// A hidden card that says how big a message makes it.
struct Measurer(NoticeWindow);

impl Measure for Measurer {
    fn natural_width(&self, message: &Message) -> i32 {
        fill_notice(&self.0, message, None, 0.0);
        self.0.get_natural_width().round() as i32
    }
    fn height(&self, message: &Message, width: i32) -> i32 {
        fill_notice(&self.0, message, None, 0.0);
        self.0.set_card_width(width as f32);
        self.0.get_natural_height().round() as i32
    }
}

/// What the pointer did on a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pointer {
    Click,
    Hover(bool),
}

/// The screen the cards go on: its free area (without the taskbar) in desktop pixels, x, y, width, height, and its
/// scale (1.5 at 150 %). The cards are laid out in its logical pixels, from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub work: [i32; 4],
    pub scale: f32,
}

impl Screen {
    /// The free area in the screen's own logical pixels, where the queue stacks the cards.
    fn area(self) -> crate::notices::corner::Area {
        let logical = |v: i32| (v as f32 / self.scale).round() as i32;
        crate::notices::corner::Area { x: 0, y: 0, width: logical(self.work[2]), height: logical(self.work[3]) }
    }

    /// A card's place (the queue's logical pixels) on the desktop.
    fn place(self, pos: (i32, i32)) -> slint::PhysicalPosition {
        let device = |v: i32| (v as f32 * self.scale).round() as i32;
        slint::PhysicalPosition::new(self.work[0] + device(pos.0), self.work[1] + device(pos.1))
    }
}

/// The point whose screen a message goes on: the result on the screen of the lobby's button
/// when it was found, everything else (and a result without one) on the screen the check was asked on.
fn point_for(kind: &NoticeKind, press: Option<(i32, i32)>, button: Option<(i32, i32)>) -> Option<(i32, i32)> {
    match kind {
        NoticeKind::Result { .. } => button.or(press),
        _ => press,
    }
}

pub struct CornerPort {
    queue: CornerNotice,
    windows: Vec<NoticeWindow>,
    /// Which of them float since they were shown: a window shown the first time has no handle until the next turn.
    floating: Vec<bool>,
    measurer: Option<Measurer>,
    started: Instant,
    /// The 黑名单 players (name, tags) and 嘉宾 of the result about to be shown.
    people: (Vec<(String, Vec<String>)>, Vec<String>),
    /// Where the pointer was when the check was asked for, and the middle of the result's button, in desktop pixels.
    press: Option<(i32, i32)>,
    button: Option<(i32, i32)>,
    /// The screen the cards showing now are on; none off Windows (the cards stand in plain logical pixels).
    screen: Option<Screen>,
    /// Clicks and hovers on the cards, taken on the next turn of the timer.
    pointer: Rc<RefCell<Vec<Pointer>>>,
}

impl CornerPort {
    /// Made before the app's first window: the cards' windows need Slint set up for them.
    pub fn new() -> CornerPort {
        // Set up already (tests, screenshots): those have no real windows to keep from the focus.
        let _ = slint::BackendSelector::new().with_winit_window_attributes_hook(attributes).select();
        CornerPort {
            queue: CornerNotice::new(),
            windows: Vec::new(),
            floating: Vec::new(),
            measurer: None,
            started: Instant::now(),
            people: Default::default(),
            press: None,
            button: None,
            screen: None,
            pointer: Rc::default(),
        }
    }

    fn now(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// The free area the cards rise in, on the screen they go on now.
    fn area(&self) -> Option<crate::notices::corner::Area> {
        self.screen.map(Screen::area)
    }

    /// A click on a card hides them both; the pointer over one holds them until it leaves.
    fn take_pointer(&mut self) {
        let taken = std::mem::take(&mut *self.pointer.borrow_mut());
        for pointer in taken {
            match pointer {
                Pointer::Click => self.queue.click(),
                Pointer::Hover(inside) => {
                    let now = self.now();
                    self.queue.hover(now, inside);
                }
            }
        }
    }

    fn draw(&mut self) {
        let cards = self.queue.cards().to_vec();
        while self.windows.len() < cards.len() {
            match quiet_window() {
                Ok(window) => {
                    let clicks = self.pointer.clone();
                    window.on_clicked(move || clicks.borrow_mut().push(Pointer::Click));
                    let hovers = self.pointer.clone();
                    window.on_hovered(move |inside| hovers.borrow_mut().push(Pointer::Hover(inside)));
                    self.windows.push(window);
                    self.floating.push(false);
                }
                Err(_) => return,
            }
        }
        for ((index, window), floating) in self.windows.iter().enumerate().zip(&mut self.floating) {
            match cards.get(index).filter(|card| card.visible) {
                Some(card) => {
                    fill_notice(window, &card.message, card.left, card.spin);
                    window.set_card_width(card.width as f32);
                    match self.screen {
                        Some(screen) => window.window().set_position(screen.place(card.pos)),
                        None => window.window().set_position(slint::LogicalPosition::new(card.pos.0 as f32, card.pos.1 as f32)),
                    }
                    let _ = window.show();
                    if !*floating {
                        *floating = float(window);
                    }
                }
                None => {
                    let _ = window.hide();
                    // winit writes the window's style anew each time it is shown or hidden.
                    *floating = false;
                }
            }
        }
    }
}

impl Notice for CornerPort {
    fn pressed(&mut self) {
        self.press = pipeline::game_area::cursor_pos();
    }

    fn people(&mut self, result: &CheckResult, likes: &[String]) {
        self.button = result.button_box.map(|b| (b.x + b.w / 2, b.y + b.h / 2));
        let hits = result.seats.iter().filter_map(|SeatMark { name, kind, .. }| match kind {
            app::wiring::stubs::MarkKind::Blacklist { tags } => Some((name.clone(), tags.clone())),
            _ => None,
        });
        self.people = (hits.collect(), likes.to_vec());
    }

    fn show(&mut self, kind: NoticeKind) {
        if self.measurer.is_none() {
            self.measurer = quiet_window().ok().map(Measurer);
        }
        let Some(measure) = self.measurer.take() else { return };
        let now = self.now();
        self.screen = screen_at(point_for(&kind, self.press, self.button.take()));
        let area = self.area();
        match kind {
            NoticeKind::Checking => self.queue.show_checking(now, area, &measure),
            NoticeKind::Missing => self.queue.show_missing(now, area, &measure),
            NoticeKind::Failed(detail) => self.queue.show_error(now, &detail, area, &measure),
            NoticeKind::Result { unclear, .. } => {
                let (hits, likes) = std::mem::take(&mut self.people);
                self.queue.show_result(now, &hits, &likes, unclear, area, &measure);
            }
        }
        self.measurer = Some(measure);
        self.draw();
    }

    fn hide(&mut self) {
        self.queue.hide();
        self.draw();
    }

    fn tick(&mut self) {
        self.take_pointer();
        if self.queue.visible() || self.windows.iter().any(|window| window.window().is_visible()) {
            let now = self.now();
            self.queue.tick(now);
            self.draw();
        }
    }
}

thread_local! {
    /// The window being made is a card's.
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// A card's window, which never takes the focus from the game as it is shown.
fn quiet_window() -> Result<NoticeWindow, slint::PlatformError> {
    QUIET.set(true);
    let made = NoticeWindow::new();
    if let Ok(window) = &made {
        // Its real window is asked for here at the latest.
        let _ = window.window();
    }
    QUIET.set(false);
    made
}

/// What winit makes a window with: a card's not active, so winit shows it with SW_SHOWNOACTIVATE, the first time and
/// each later one (0.30.13, WindowFlags::apply_diff: a plain window is shown with SW_SHOW, which takes the front).
fn attributes(made: WindowAttributes) -> WindowAttributes {
    if !QUIET.get() {
        return made;
    }
    #[cfg(windows)]
    let made = slint::winit_030::winit::platform::windows::WindowAttributesExtWindows::with_skip_taskbar(made, true);
    made.with_active(false)
}

/// Topmost, never taking the focus when clicked either, out of the taskbar. False: its real window is not made yet.
#[cfg(windows)]
fn float(window: &NoticeWindow) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window.window().window_handle();
    let Ok(RawWindowHandle::Win32(handle)) = handle.window_handle().map(|handle| handle.as_raw()) else { return false };
    win::float::float_window(handle.hwnd.get())
}

#[cfg(not(windows))]
fn float(_window: &NoticeWindow) -> bool {
    true
}

/// The screen at a point of the desktop, or the main one when there is no point.
#[cfg(windows)]
fn screen_at(point: Option<(i32, i32)>) -> Option<Screen> {
    let (x, y) = point.unwrap_or((0, 0));
    let ([left, top, right, bottom], scale) = overlay::window::monitor([x, y, x + 1, y + 1]);
    (right > left && bottom > top).then_some(Screen { work: [left, top, right - left, bottom - top], scale: scale.max(0.5) })
}

#[cfg(not(windows))]
fn screen_at(_point: Option<(i32, i32)>) -> Option<Screen> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use app::wiring::stubs::{MarkKind, Rect};

    #[test]
    fn the_result_goes_on_the_buttons_screen_and_the_rest_where_the_check_was_asked() {
        let (press, button) = (Some((100, 100)), Some((2900, 600)));
        let result = NoticeKind::Result { hits: 1, unclear: 0 };
        assert_eq!(point_for(&result, press, button), button);
        assert_eq!(point_for(&result, press, None), press, "a result with no button: the press's screen");
        assert_eq!(point_for(&NoticeKind::Checking, press, button), press);
        assert_eq!(point_for(&NoticeKind::Missing, press, None), press);
        assert_eq!(point_for(&NoticeKind::Failed("x".into()), press, None), press);
    }

    #[test]
    fn only_the_cards_windows_are_made_without_taking_the_focus() {
        crate::shots::init();
        assert!(attributes(WindowAttributes::default()).active, "the main window and the dialogs come to the front");
        QUIET.set(true);
        assert!(!attributes(WindowAttributes::default()).active);
        let _ = quiet_window();
        assert!(!QUIET.get(), "the next window is a plain one again");
    }

    /// A second screen at 150 % right of a 1920 one: the cards stack in its logical pixels and land on it.
    #[test]
    fn the_cards_stand_in_the_corner_of_their_own_screen_at_its_scale() {
        let screen = Screen { work: [1920, 0, 2560, 1400], scale: 1.5 };
        let area = screen.area();
        assert_eq!((area.width, area.height), (1707, 933));
        let spots = crate::notices::corner::places(Some(area), 300, &[80]);
        assert_eq!(spots, vec![(1707 - 20 - 300, 933 - 20 - 80)]);
        let placed = screen.place(spots[0]);
        assert_eq!((placed.x, placed.y), (1920 + 2081, 1250), "bottom right of the second screen");
        assert!(placed.x + (300.0 * 1.5) as i32 <= 1920 + 2560, "inside it");
    }

    fn hit() -> CheckResult {
        CheckResult {
            button_box: Some(Rect { x: 2800, y: 560, w: 200, h: 80 }),
            seats: vec![SeatMark { name: "张三".into(), kind: MarkKind::Blacklist { tags: vec!["挂".into()] }, ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn a_click_on_a_card_hides_them_and_the_pointer_over_one_holds_them() {
        crate::shots::init();
        let mut port = CornerPort::new();
        port.people(&hit(), &["小美".to_string()]);
        assert_eq!(port.button, Some((2900, 600)), "the result's button is kept for its screen");
        port.show(NoticeKind::Result { hits: 1, unclear: 0 });
        assert!(port.windows[0].window().is_visible());
        port.windows[0].invoke_hovered(true);
        port.tick();
        assert!(port.queue.paused(), "the pointer over a card holds them");
        port.windows[1].invoke_hovered(false);
        port.tick();
        assert!(!port.queue.paused(), "and lets them go when it leaves");
        port.windows[1].invoke_clicked();
        port.tick();
        assert!(!port.queue.visible());
        assert!(port.windows.iter().all(|window| !window.window().is_visible()), "a click hides both cards");
    }
}
