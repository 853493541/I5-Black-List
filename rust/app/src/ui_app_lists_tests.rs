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
    // A tag picked on 黑名单, one an emptied store still lists: 清空数据 shows every tag again (ui._reset_data).
    let kept = data::store::settings::Settings::default().tag_catalog();
    let picked = kept.first().cloned().expect("an emptied store still lists its tags");
    ui.list.state.borrow_mut().view.tag = picked.clone();
    ui.refresh();
    assert_eq!(ui.list.state.borrow().view.tag, picked);
    let left = step(&ui, Yes::Reset.event().unwrap());
    assert_eq!(left, vec![UiEvent::Settings(crate::settings::Action::Reset)], "the runner does the app's side");
    assert!(store.borrow().entries.is_empty(), "清空数据");
    ui.refresh();
    assert_eq!(ui.list.state.borrow().view.tag, "", "the 标签 filter goes with the data");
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
    // On 黑名单, where its own toast says it (from another page, that page's toast does).
    ui.window.set_page(1);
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

fn guests_toast(ui: &MainUi) -> (String, bool) {
    let bridge = ui.window.global::<crate::GuestsBridge>();
    (bridge.get_notice().to_string(), bridge.get_notice_undo())
}

fn guests_undo(ui: &MainUi) {
    ui.window.global::<crate::GuestsBridge>().invoke_undo();
    ui.pump();
}

/// 添加嘉宾's save and the 删除 in 编辑嘉宾 / 编辑组合 say what they did, with 撤销 that puts it back (ui_likes._done,
/// delete_combo); they were silent.
#[test]
fn guest_dialog_saves_and_deletes_toast_with_undo() {
    use crate::guestedit::{ComboAction as C, GuestAction as G, Scenes};
    use crate::guests::GuestAction;
    let (ui, store) = ui_with_store();
    step(&ui, UiEvent::Guests(GuestAction::AddGuest));
    let save = G::Save { name: "心动小鹿".into(), nickname: "小鹿".into(), reason: String::new(), scenes: Scenes::of(&["lace"]) };
    step(&ui, UiEvent::GuestEdit(save));
    assert_eq!(guests_toast(&ui), ("「小鹿」加进嘉宾了".to_string(), true));
    guests_undo(&ui);
    assert!(store.borrow().likes.is_empty(), "撤销 takes the 添加 back");
    assert_eq!(guests_toast(&ui), ("已撤销".to_string(), false));

    store.borrow_mut().likes = crate::history::tests_seed_likes();
    step(&ui, UiEvent::Guests(GuestAction::EditGuest(1)));
    step(&ui, UiEvent::GuestEdit(G::Delete));
    assert_eq!(ui.about(), None);
    assert_eq!(guests_toast(&ui), ("已删除「心动星星」".to_string(), true));
    guests_undo(&ui);
    assert_eq!(store.borrow().likes.len(), 2, "撤销 puts the 嘉宾 back");

    store.borrow_mut().set_combos(vec![data::store::Combo { names: vec!["心动小鹿".into(), "心动星星".into()], scenes: Default::default() }]).unwrap();
    step(&ui, UiEvent::Guests(GuestAction::EditCombo(0)));
    step(&ui, UiEvent::Combo(C::Delete));
    assert!(store.borrow().combos.is_empty());
    assert_eq!(guests_toast(&ui), ("已删除组合「小鹿 + 心动星星」".to_string(), true));
    guests_undo(&ui);
    assert_eq!(store.borrow().combos.len(), 1, "撤销 puts the 组合 back");

    // An edit within the eight seconds leaves the toast and its 撤销 (ui_likes.edit says nothing); 撤销 then puts
    // back the list as it was before the 删除, as v1.0.1's did.
    step(&ui, UiEvent::Guests(GuestAction::DeleteGuest(0)));
    let toast = guests_toast(&ui);
    assert!(toast.1, "{toast:?}");
    step(&ui, UiEvent::Guests(GuestAction::EditGuest(0)));
    let edit = G::Save { name: "心动星星".into(), nickname: "星星".into(), reason: String::new(), scenes: Scenes::any() };
    step(&ui, UiEvent::GuestEdit(edit));
    assert_eq!(guests_toast(&ui), toast, "editing leaves 撤销");
    step(&ui, UiEvent::Guests(GuestAction::EditCombo(0)));
    let combo = C::Save { names: vec!["心动小鹿".into(), "心动星星".into()], scenes: Scenes::any() };
    step(&ui, UiEvent::Combo(combo));
    assert_eq!(guests_toast(&ui), toast, "so does saving a 组合");
    guests_undo(&ui);
    assert_eq!(store.borrow().likes.len(), 2, "撤销 puts the 嘉宾 back");
    tidy(&store);
}

fn history_toast(ui: &MainUi) -> (String, bool) {
    let data = ui.window.global::<crate::HistoryData>();
    (data.get_notice().to_string(), data.get_notice_undo())
}

/// 记录's ♥ and 🚫 on a stranger's seat put the player on 嘉宾 or 黑名单 at once, with a toast on 记录 whose 撤销
/// takes it back; 复制名字 says so there too.
#[test]
fn a_strangers_seat_on_the_records_goes_on_a_list_and_back() {
    let (ui, store) = ui_with_store();
    let seat = crate::history::seats(&store.borrow(), 0).iter().position(|(shown, _)| shown == "路过的猫").unwrap();
    let (entries, likes) = (store.borrow().entries.len(), store.borrow().likes.len());
    step(&ui, UiEvent::History(HistoryAction::AddSeat { scan: 0, seat, like: false }));
    assert!(store.borrow().contains_name("路过的猫"), "🚫 adds at once, with no 原因 or 标签");
    assert_eq!(history_toast(&ui), ("已加入黑名单「路过的猫」".to_string(), true));
    step(&ui, UiEvent::History(HistoryAction::Undo));
    assert_eq!(store.borrow().entries.len(), entries, "撤销 takes it back");
    assert_eq!(history_toast(&ui), ("已撤销".to_string(), false));
    step(&ui, UiEvent::History(HistoryAction::AddSeat { scan: 0, seat, like: true }));
    assert!(store.borrow().like_index("路过的猫").is_some(), "♥ adds at once");
    assert_eq!(history_toast(&ui), ("已加入嘉宾「路过的猫」".to_string(), true));
    step(&ui, UiEvent::History(HistoryAction::Undo));
    assert_eq!(store.borrow().likes.len(), likes);
    step(&ui, UiEvent::History(HistoryAction::CopySeat { scan: 0, seat }));
    assert_eq!(history_toast(&ui), ("已复制「路过的猫」".to_string(), false));
    tidy(&store);
}

/// One 撤销 at a time, as v1.0.1's one toast had: a 黑名单 添加 on 记录 takes the 嘉宾 toast's older 撤销 away, which put
/// the whole list back as it was before the 嘉宾 change and so took the new name off too.
#[test]
fn a_later_list_change_takes_the_guests_undo_away() {
    use crate::dialogs::DialogAction as D;
    use crate::guests::GuestAction;
    let (ui, store) = ui_with_store();
    store.borrow_mut().likes = crate::history::tests_seed_likes();
    ui.window.set_page(2);
    step(&ui, UiEvent::Guests(GuestAction::DeleteGuest(0)));
    assert!(guests_toast(&ui).1, "删除 offers 撤销");
    ui.window.set_page(0);
    step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
    step(&ui, UiEvent::Dialog(D::SaveName { name: "后加的路人".into(), tags: Vec::new(), detail: String::new() }));
    assert!(store.borrow().contains_name("后加的路人"));
    ui.window.set_page(2);
    assert!(!guests_toast(&ui).1, "the older 撤销 is gone");
    guests_undo(&ui);
    assert!(store.borrow().contains_name("后加的路人"), "the 添加 stays");
    tidy(&store);
}

/// A 删除 on 黑名单 after a Ctrl+N 添加 on 嘉宾: the 嘉宾 toast's 撤销 goes, since it would take back the 删除 instead.
#[test]
fn a_list_delete_takes_an_add_s_undo_off_the_guests_toast() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    ui.window.set_page(2);
    step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
    step(&ui, UiEvent::Dialog(D::SaveName { name: "嘉宾页的路人".into(), tags: Vec::new(), detail: String::new() }));
    assert_eq!(guests_toast(&ui), ("已添加「嘉宾页的路人」".to_string(), true));
    ui.window.set_page(1);
    let first = store.borrow().entries[0].name.clone();
    step(&ui, UiEvent::List(ListAction::Delete(0)));
    assert_eq!(toast(&ui), (format!("已删除「{first}」"), true), "the 删除 has its own 撤销");
    assert!(!guests_toast(&ui).1, "the 嘉宾 toast's 撤销 is gone");
    ui.window.set_page(2);
    guests_undo(&ui);
    assert!(!store.borrow().contains_name(&first), "the 删除 stays");
    tidy(&store);
}

fn tab_count(ui: &MainUi, page: crate::shell::Page) -> i32 {
    use slint::Model;
    ui.window.get_tabs().row_data(page as usize).map_or(-1, |tab| tab.count)
}

/// 删除 on a 黑名单 row and its toast's 撤销 change the list: the 黑名单 tab's count follows each (ui._refresh_blacklist_tab).
#[test]
fn the_blacklist_tab_counts_a_row_deleted_and_put_back() {
    use crate::shell::Page;
    let (ui, store) = ui_with_store();
    ui.window.set_page(Page::Blacklist as i32);
    ui.refresh();
    let count = store.borrow().entries.len() as i32;
    assert_eq!(tab_count(&ui, Page::Blacklist), count);
    ui.window.global::<crate::ListData>().invoke_delete(0);
    ui.pump();
    assert_eq!(store.borrow().entries.len() as i32, count - 1);
    assert_eq!(tab_count(&ui, Page::Blacklist), count - 1, "the tab counts the row deleted");
    ui.window.global::<crate::ListData>().invoke_undo();
    ui.pump();
    assert_eq!(tab_count(&ui, Page::Blacklist), count, "and the row put back");
    tidy(&store);
}

/// 清空数据 is final: a 嘉宾 or 记录 toast still offering 撤销 for a change made just before it goes with it, so its
/// 撤销 cannot put the old 嘉宾 and the whole old 黑名单 back into the new data (v1.0.1: "清空数据后无法恢复").
#[test]
fn clearing_the_data_takes_the_undo_off_every_toast() {
    use crate::guestedit::{GuestAction as G, Scenes};
    use crate::guests::GuestAction;
    let (ui, store) = ui_with_store();
    ui.window.set_page(2);
    step(&ui, UiEvent::Guests(GuestAction::AddGuest));
    let save = G::Save { name: "心动小鹿".into(), nickname: String::new(), reason: String::new(), scenes: Scenes::any() };
    step(&ui, UiEvent::GuestEdit(save));
    assert!(ui.window.global::<crate::GuestsBridge>().get_notice_undo(), "添加嘉宾 offers 撤销");
    assert!(!store.borrow().entries.is_empty());
    ui.window.set_page(3);
    step(&ui, Yes::Reset.event().unwrap());
    assert!(store.borrow().entries.is_empty() && store.borrow().likes.is_empty(), "清空数据");
    assert!(!ui.window.global::<crate::GuestsBridge>().get_notice_undo(), "the 嘉宾 toast's 撤销 goes");
    ui.window.set_page(2);
    step(&ui, UiEvent::Guests(GuestAction::Undo));
    assert!(store.borrow().entries.is_empty(), "the old 黑名单 is not put back");
    assert!(store.borrow().likes.is_empty(), "nor the old 嘉宾");
    tidy(&store);
}
