//! The lists' part of the main window: the clear questions, 黑名单 against 嘉宾, the toasts and their 撤销, and 记录's
//! seats.

use super::*;

fn ui_with_store() -> (MainUi, Shared) {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    (MainUi::new(store.clone(), "1.2.0").unwrap(), store)
}

fn step(ui: &MainUi, event: UiEvent) -> Vec<UiEvent> {
    ui.bus.send(event);
    ui.pump()
}

fn tidy(store: &Shared) {
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

/// 清空记录, 清空嘉宾 and 清空数据: each 确定 empties what it says (they did nothing), and 清空数据 also goes to the runner.
#[test]
fn the_clear_questions_clear_after_yes() {
    let (ui, store) = ui_with_store();
    store.borrow_mut().likes = crate::history::tests_seed_likes();
    store.borrow_mut().add_scan(&[data::store::scans::Seat { seat: 1, name: "示例坏人".into(), unclear: false }], None);
    assert!(!store.borrow().scans.is_empty());
    for yes in [Yes::ClearRecords, Yes::ClearGuests] {
        assert!(step(&ui, yes.event().unwrap()).is_empty(), "{yes:?} is done by the pages");
    }
    assert!(store.borrow().scans.is_empty(), "清空记录");
    assert!(store.borrow().likes.is_empty(), "清空嘉宾");
    assert!(!store.borrow().entries.is_empty());
    let left = step(&ui, Yes::Reset.event().unwrap());
    assert_eq!(left, vec![UiEvent::Settings(crate::settings::Action::Reset)], "the runner does the app's side");
    assert!(store.borrow().entries.is_empty(), "清空数据");
    tidy(&store);
}
