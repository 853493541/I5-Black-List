//! The main window's own keys: Ctrl+1 to Ctrl+4 the pages (记录, 黑名单, 嘉宾, 设置), Ctrl+F
//! 黑名单's search, Ctrl+N 添加, Ctrl+I 批量导入. Not while the hotkey box waits: the key is for it. Nor with a dialog open.

use std::cell::Cell;
use std::rc::Rc;

use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Global};

use crate::shell::Page;
use crate::{ListData, MainWindow};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Page(Page),
    Search,
    Add,
    AddMany,
}

/// The shortcut a key is with these modifiers held: Ctrl alone with it.
pub fn shortcut(key: KeyCode, modifiers: ModifiersState) -> Option<Shortcut> {
    if modifiers != ModifiersState::CONTROL {
        return None;
    }
    Some(match key {
        KeyCode::Digit1 | KeyCode::Numpad1 => Shortcut::Page(Page::History),
        KeyCode::Digit2 | KeyCode::Numpad2 => Shortcut::Page(Page::Blacklist),
        KeyCode::Digit3 | KeyCode::Numpad3 => Shortcut::Page(Page::Guests),
        KeyCode::Digit4 | KeyCode::Numpad4 => Shortcut::Page(Page::Settings),
        KeyCode::KeyF => Shortcut::Search,
        KeyCode::KeyN => Shortcut::Add,
        KeyCode::KeyI => Shortcut::AddMany,
        _ => return None,
    })
}

/// Does what the shortcut does, as the click it stands for would.
pub fn run(window: &MainWindow, shortcut: Shortcut) {
    let show = |page: Page| {
        if window.get_page() != page as i32 {
            // A tab's click (shell/main.slint): the page, the panel and 发现新版本 closed, the app told.
            window.set_page(page as i32);
            window.set_panel_open(false);
            window.set_update_open(false);
            window.invoke_page_changed(page as i32);
        }
    };
    let list = ListData::get(window);
    match shortcut {
        Shortcut::Page(page) => show(page),
        Shortcut::Search => {
            show(Page::Blacklist);
            list.set_search_wanted(true);
        }
        Shortcut::Add => list.invoke_add(),
        Shortcut::AddMany => list.invoke_add_many(),
    }
}

thread_local! {
    /// The main window came to the front since the last look.
    static ACTIVATED: Cell<bool> = const { Cell::new(false) };
    /// A mouse button is down on the main window.
    static MOUSE_DOWN: Cell<bool> = const { Cell::new(false) };
}

/// Whether a click or a drag is under way on the main window: rows drawn again in the middle of it would lose it.
pub fn mouse_down() -> bool {
    MOUSE_DOWN.with(Cell::get)
}

/// Whether the main window came to the front since this was last asked: the look for an update on return
/// happens on any activation, not only from the tray.
pub fn take_activated() -> bool {
    ACTIVATED.with(Cell::take)
}

/// The shortcuts on the main window, ahead of whatever has the focus in it; and its coming to the front, noted.
pub fn listen(window: &MainWindow) {
    let (weak, held) = (window.as_weak(), Rc::new(Cell::new(ModifiersState::empty())));
    window.window().on_winit_window_event(move |_, event| {
        match event {
            WindowEvent::ModifiersChanged(modifiers) => held.set(modifiers.state()),
            WindowEvent::Focused(true) => ACTIVATED.with(|activated| activated.set(true)),
            WindowEvent::Focused(false) => MOUSE_DOWN.with(|down| down.set(false)),
            WindowEvent::MouseInput { state, .. } => MOUSE_DOWN.with(|down| down.set(state.is_pressed())),
            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() && !event.repeat => {
                let PhysicalKey::Code(code) = event.physical_key else { return EventResult::Propagate };
                if let (Some(found), Some(window)) = (shortcut(code, held.get()), weak.upgrade()) {
                    if !window.get_hotkey_waiting() && !crate::ui_dialogs::dialog_open() {
                        run(&window, found);
                        return EventResult::PreventDefault;
                    }
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_alone_with_the_key() {
        let ctrl = ModifiersState::CONTROL;
        assert_eq!(shortcut(KeyCode::Digit1, ctrl), Some(Shortcut::Page(Page::History)));
        assert_eq!(shortcut(KeyCode::Digit4, ctrl), Some(Shortcut::Page(Page::Settings)));
        assert_eq!(shortcut(KeyCode::KeyF, ctrl), Some(Shortcut::Search));
        assert_eq!(shortcut(KeyCode::KeyN, ctrl), Some(Shortcut::Add));
        assert_eq!(shortcut(KeyCode::KeyI, ctrl), Some(Shortcut::AddMany));
        assert_eq!(shortcut(KeyCode::KeyF, ModifiersState::empty()), None, "typing f");
        assert_eq!(shortcut(KeyCode::Digit1, ctrl | ModifiersState::ALT), None, "Ctrl+Alt+1 is not Ctrl+1");
        assert_eq!(shortcut(KeyCode::KeyQ, ctrl), None);
    }
}
