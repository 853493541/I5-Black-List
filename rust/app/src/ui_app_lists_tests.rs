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

fn toast(ui: &MainUi) -> (String, bool) {
    let data = ui.window.global::<crate::ListData>();
    (data.get_notice().to_string(), data.get_notice_undo())
}

/// 添加 or 编辑 to a 嘉宾's name asks 移到黑名单 first (a player is on one list); its yes moves the 嘉宾 over, and
/// 添加's 撤销 puts the 嘉宾 back too.
#[test]
fn a_guests_name_moves_to_the_list_only_when_asked() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    store.borrow_mut().likes = crate::history::tests_seed_likes();
    let (entries, likes) = (store.borrow().entries.len(), store.borrow().likes.len());
    step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
    let save = D::SaveName { name: "心动小鹿".into(), tags: Vec::new(), detail: String::new() };
    assert!(step(&ui, UiEvent::Dialog(save)).is_empty());
    let asked = ui.asking.borrow().clone();
    let Some(yes @ Yes::MoveToList(_)) = asked else { panic!("移到黑名单 asks first: {asked:?}") };
    assert_eq!(question(&store.borrow(), &yes), "「心动小鹿」在嘉宾列表中，要移到黑名单吗？");
    assert!(!yes.danger(), "移到黑名单 is not a red button");
    assert_eq!((store.borrow().entries.len(), store.borrow().likes.len()), (entries, likes), "nothing saved before the yes");
    step(&ui, yes.event().unwrap());
    assert!(store.borrow().contains_name("心动小鹿"));
    assert!(store.borrow().like_index("心动小鹿").is_none(), "on one list only");
    assert_eq!(toast(&ui), ("已添加「心动小鹿」".to_string(), true));
    ui.window.global::<crate::ListData>().invoke_undo();
    ui.pump();
    assert!(!store.borrow().contains_name("心动小鹿"));
    assert_eq!(store.borrow().likes.len(), likes, "撤销 puts the 嘉宾 back");
    tidy(&store);
}

/// The 黑名单 toast's 撤销 takes back only the last change: a later 添加 brings its own, a later 编辑 drops it; and the
/// toast goes by itself (eight seconds with 撤销, four without).
#[test]
fn the_list_toast_undoes_only_the_last_change() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    let first = store.borrow().entries[0].name.clone();
    step(&ui, UiEvent::List(ListAction::Delete(0)));
    assert_eq!(toast(&ui), (format!("已删除「{first}」"), true));
    step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
    step(&ui, UiEvent::Dialog(D::SaveName { name: "心动星星".into(), tags: Vec::new(), detail: String::new() }));
    ui.window.global::<crate::ListData>().invoke_undo();
    ui.pump();
    assert!(!store.borrow().contains_name("心动星星"), "撤销 takes back the 添加");
    assert!(!store.borrow().contains_name(&first), "and not the 删除 before it");
    step(&ui, UiEvent::List(ListAction::Delete(0)));
    step(&ui, UiEvent::List(ListAction::Edit(0)));
    let name = store.borrow().entries[0].name.clone();
    step(&ui, UiEvent::Dialog(D::SaveName { name, tags: Vec::new(), detail: "改了原因".into() }));
    assert_eq!(toast(&ui), (String::new(), false), "编辑 drops the older 撤销 (toast.drop)");
    assert!(!ui.undo.borrow().can_undo());
    assert_eq!((crate::list::bind::toast_ms(true), crate::list::bind::toast_ms(false)), (8000, 4000));
    tidy(&store);
}
