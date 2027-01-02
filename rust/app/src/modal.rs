//! A dialog's ways out besides ×: Esc closes a dialog, and so does a click on the dimming round its card, unless
//! closing would throw away something typed or picked; then that click only gives the card a
//! short shake, so it is not a silent no.

use std::rc::{Rc, Weak};

use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::winit::keyboard::{Key, NamedKey};
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Global};

use crate::Modal;

/// How long the shake lasts.
pub const SHAKE_MS: u64 = 320;

/// The card's sideways offset `ms` into a shake: 8 px each way three times, dying away.
pub fn shake_at(ms: u64) -> f32 {
    let progress = (ms as f64 / SHAKE_MS as f64).min(1.0);
    (8.0 * (progress * std::f64::consts::PI * 6.0).sin() * (1.0 - progress)).round() as f32
}

/// Whether a key closes the dialog: Esc, pressed, not held down, and no text box's right-click menu open (it is for that).
pub fn closes(key: &Key, pressed: bool, repeat: bool, menu: bool) -> bool {
    pressed && !repeat && !menu && *key == Key::Named(NamedKey::Escape)
}

/// Wires Esc and the click outside for `ui`: `close` does what its × does; `changed` says whether closing now would lose
/// something.
pub fn ways_out<C>(ui: &C, close: impl Fn() + 'static, changed: impl Fn() -> bool + 'static)
where
    C: ComponentHandle + 'static,
    for<'a> Modal<'a>: Global<'a, C>,
{
    let close: Rc<dyn Fn()> = Rc::new(close);
    let menu = ui.as_weak();
    escape(ui.window(), move || menu.upgrade().is_some_and(|ui| ui.global::<Modal>().get_menu_open()), close.clone());
    let (weak, timer) = (ui.as_weak(), Rc::new(slint::Timer::default()));
    ui.global::<Modal>().on_outside(move || {
        if changed() {
            if let Some(ui) = weak.upgrade() {
                shake(&ui, &timer);
            }
        } else {
            close();
        }
    });
}

/// Esc on the dialog's own window, whatever has the focus in it.
pub fn on_escape(window: &slint::Window, close: Rc<dyn Fn()>) {
    escape(window, || false, close);
}

fn escape(window: &slint::Window, menu: impl Fn() -> bool + 'static, close: Rc<dyn Fn()>) {
    window.on_winit_window_event(move |_, event| match event {
        WindowEvent::KeyboardInput { event, .. } if closes(&event.logical_key, event.state.is_pressed(), event.repeat, menu()) => {
            close();
            EventResult::PreventDefault
        }
        _ => EventResult::Propagate,
    });
}

/// The card shakes once, from where it lies; a click while it shakes starts it again.
pub fn shake<C>(ui: &C, timer: &Rc<slint::Timer>)
where
    C: ComponentHandle + 'static,
    for<'a> Modal<'a>: Global<'a, C>,
{
    let began = std::time::Instant::now();
    let (weak, own): (_, Weak<slint::Timer>) = (ui.as_weak(), Rc::downgrade(timer));
    timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(16), move || {
        let ms = began.elapsed().as_millis() as u64;
        if let Some(ui) = weak.upgrade() {
            ui.global::<Modal>().set_nudge(if ms >= SHAKE_MS { 0.0 } else { shake_at(ms) });
        }
        if ms >= SHAKE_MS {
            if let Some(timer) = own.upgrade() {
                timer.stop();
            }
        }
    });
}

/// 深色 or 浅色 on an open dialog, whichever kind it is (a dialog open as 跟随系统 switches takes the new
/// theme too). Those built on Stage take it through Modal; the others have their own.
pub fn paint(dialog: &dyn std::any::Any, dark: bool) {
    macro_rules! staged {
        ($($kind:ident),*) => {$(
            if let Some(ui) = dialog.downcast_ref::<crate::$kind>() {
                return ui.global::<Modal>().set_dark(dark);
            }
        )*};
    }
    macro_rules! own {
        ($($kind:ident),*) => {$(
            if let Some(ui) = dialog.downcast_ref::<crate::$kind>() {
                return ui.set_dark(dark);
            }
        )*};
    }
    staged!(AddNameDialog, BatchAddDialog, TagSuggestDialog, ConfirmDialog, GameWordsDialog, DisclaimerDialog, GuideDialog, FlowReportDialog, SoundTrimDialog);
    // These keep their own 深色; their dimming reads Modal's.
    macro_rules! dimmed {
        ($($kind:ident),*) => {$(
            if let Some(ui) = dialog.downcast_ref::<crate::$kind>() {
                ui.global::<Modal>().set_dark(dark);
            }
        )*};
    }
    dimmed!(GuestDialog, ComboDialog, SceneManagerDialog);
    own!(GuestDialog, ComboDialog, SceneManagerDialog, SetupWindow);
    if let Some(ui) = dialog.downcast_ref::<crate::PictureGuideDialog>() {
        ui.set_dark_theme(dark);
    }
}

/// The main window as it looked, shown dimmed behind the card of an open dialog of any kind;
/// none leaves the plain backdrop.
pub fn dim(dialog: &dyn std::any::Any, behind: Option<slint::Image>) {
    let behind = behind.unwrap_or_default();
    macro_rules! dimmed {
        ($($kind:ident),*) => {$(
            if let Some(ui) = dialog.downcast_ref::<crate::$kind>() {
                return ui.global::<Modal>().set_behind(behind);
            }
        )*};
    }
    dimmed!(
        AddNameDialog, BatchAddDialog, TagSuggestDialog, ConfirmDialog, GameWordsDialog, DisclaimerDialog, GuideDialog,
        PictureGuideDialog, FlowReportDialog, SoundTrimDialog, GuestDialog, ComboDialog, SceneManagerDialog, UpdateDialogWindow
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn the_shake_goes_both_ways_and_ends_where_it_began() {
        let offsets: Vec<f32> = (0..=SHAKE_MS).step_by(16).map(shake_at).collect();
        assert_eq!(shake_at(0), 0.0);
        assert_eq!(shake_at(SHAKE_MS), 0.0);
        assert!(offsets.iter().any(|x| *x >= 6.0) && offsets.iter().any(|x| *x <= -5.0), "{offsets:?}");
        assert!(offsets.iter().all(|x| x.abs() <= 8.0));
    }

    #[test]
    fn only_esc_pressed_closes() {
        let esc = Key::Named(NamedKey::Escape);
        assert!(closes(&esc, true, false, false));
        assert!(!closes(&esc, true, false, true), "a text box's menu is open");
        assert!(!closes(&esc, false, false, false), "letting go");
        assert!(!closes(&esc, true, true, false), "held down");
        assert!(!closes(&Key::Named(NamedKey::Enter), true, false, false));
    }

    #[test]
    fn a_click_outside_closes_unless_something_would_be_lost() {
        crate::shots::init();
        let ui = crate::GuideDialog::new().unwrap();
        let (shut, typed) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
        let (s, t) = (shut.clone(), typed.clone());
        ways_out(&ui, move || s.set(s.get() + 1), move || t.get());
        ui.global::<Modal>().invoke_outside();
        assert_eq!(shut.get(), 1, "nothing to lose: closed");
        typed.set(true);
        ui.global::<Modal>().invoke_outside();
        assert_eq!(shut.get(), 1, "something typed: it stays, and shakes");
    }
}
