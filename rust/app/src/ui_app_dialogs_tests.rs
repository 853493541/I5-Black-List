//! Dialogs over the main window: it takes no clicks while one is open, each closes on Alt+F4 as on its ×, 编辑 saves
//! over nobody else, 使用声明 comes back after 清空数据, and the pages' 今天 and 5分钟前 follow the time.

use super::*;
use crate::ui_dialogs::main_held;
use slint::platform::WindowEvent;

fn ui_with_store() -> (MainUi, Shared) {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    store.borrow_mut().likes = crate::history::tests_seed_likes();
    (MainUi::new(store.clone(), "1.2.0").unwrap(), store)
}

fn step(ui: &MainUi, event: UiEvent) -> Vec<UiEvent> {
    ui.bus.send(event);
    ui.pump()
}

/// Alt+F4 on the open dialog, a `C`.
fn alt_f4<C: ComponentHandle + 'static>(ui: &MainUi) {
    let dialog = ui.current.borrow().as_ref().and_then(|o| o.dialog::<C>()).expect("the dialog").clone_strong();
    dialog.window().dispatch_event(WindowEvent::CloseRequested);
}

fn asked<C: ComponentHandle + 'static>(ui: &MainUi) -> C {
    ui.dialogs.borrow().last().and_then(|dialog| dialog.downcast_ref::<C>()).expect("the question").clone_strong()
}

#[test]
fn after_the_data_is_cleared_the_disclaimer_is_asked_again_and_a_yes_lets_checks_run() {
    let (ui, store) = ui_with_store();
    store.borrow_mut().settings.disclaimer_accepted = true;
    let mut runner = crate::update_port::tests::runner_on(store.clone());
    let turn = |runner: &mut _| {
        for event in ui.pump() {
            crate::ui_wiring::handle(runner, &event);
        }
    };
    ui.bus.send(Yes::Reset.event().unwrap());
    turn(&mut runner);
    assert_eq!(runner.flow.hotkey(1.0), None, "not agreed to: no check");
    turn(&mut runner);
    let card = asked::<DisclaimerDialog>(&ui);
    assert!(card.window().is_visible() && card.get_asking(), "使用声明 at once, not at the next start");
    card.invoke_answered(true);
    turn(&mut runner);
    assert!(store.borrow().settings.disclaimer_accepted);
    assert_eq!(runner.flow.hotkey(2.0), Some(app::wiring::flow::Job::Check));
    turn(&mut runner);
    assert!(!card.window().is_visible(), "asked once");
}

#[test]
fn the_main_window_takes_no_clicks_while_any_dialog_is_open() {
    use crate::dialogs::DialogAction as D;
    let (ui, _store) = ui_with_store();
    assert!(!main_held());
    step(&ui, UiEvent::List(ListAction::Edit(0)));
    assert!(main_held(), "编辑");
    // One dialog in the place of another.
    step(&ui, UiEvent::Guests(crate::guests::GuestAction::ManageScenes));
    assert!(main_held(), "场景管理 opened in its place");
    // One over another: the main window stays off until both are gone.
    ui.open(Dialog::Disclaimer);
    asked::<DisclaimerDialog>(&ui).invoke_closed();
    assert!(main_held(), "场景管理 is still open");
    // On again as the dialog goes, not a turn later: Windows would have brought another program to the front.
    ui.close_current();
    assert!(!main_held());
    // A dialog gone without its close (an error in it): the next turn finds out.
    step(&ui, UiEvent::List(ListAction::Edit(0)));
    let dialog = ui.current.borrow().as_ref().and_then(|o| o.dialog::<crate::AddNameDialog>()).unwrap().clone_strong();
    dialog.hide().unwrap();
    ui.pump();
    assert!(!main_held(), "never off with no dialog open");
    step(&ui, UiEvent::Dialog(D::Closed));
    // The app in the tray and back with a dialog open.
    ui.window.show().unwrap();
    step(&ui, UiEvent::List(ListAction::AskClear));
    ui.window.hide().unwrap();
    ui.pump();
    ui.window.show().unwrap();
    assert!(main_held(), "清空黑名单 is still asked");
    asked::<ConfirmDialog>(&ui).invoke_answered(false);
    assert!(!main_held());
}

#[test]
fn alt_f4_does_what_a_dialogs_x_does() {
    use crate::guests::GuestAction as G;
    let (ui, store) = ui_with_store();
    let names = vec!["心动小鹿".to_string(), "心动星星".to_string()];
    store.borrow_mut().set_combos(vec![data::store::Combo { names, scenes: Default::default() }]).unwrap();
    let gone = |what: &str| {
        assert!(ui.pump().is_empty());
        assert_eq!(ui.about(), None, "{what}");
        assert!(!main_held(), "{what}");
    };
    step(&ui, UiEvent::List(ListAction::Edit(0)));
    alt_f4::<crate::AddNameDialog>(&ui);
    gone("编辑");
    step(&ui, UiEvent::List(ListAction::AddMany));
    alt_f4::<crate::BatchAddDialog>(&ui);
    gone("批量导入");
    step(&ui, UiEvent::Guests(G::AddGuest));
    alt_f4::<crate::GuestDialog>(&ui);
    gone("添加嘉宾");
    step(&ui, UiEvent::Guests(G::EditCombo(0)));
    alt_f4::<crate::ComboDialog>(&ui);
    gone("编辑组合");
    step(&ui, UiEvent::Guests(G::ManageScenes));
    alt_f4::<crate::SceneManagerDialog>(&ui);
    gone("场景管理");
    // A question: its safe answer, and nothing left waiting on it.
    step(&ui, UiEvent::List(ListAction::AskClear));
    asked::<ConfirmDialog>(&ui).window().dispatch_event(WindowEvent::CloseRequested);
    gone("清空黑名单");
    assert!(!store.borrow().entries.is_empty());
    // 使用声明 to agree to: 不同意.
    store.borrow_mut().settings.disclaimer_accepted = false;
    assert!(ui.ask_disclaimer());
    asked::<DisclaimerDialog>(&ui).window().dispatch_event(WindowEvent::CloseRequested);
    assert_eq!(ui.pump(), [UiEvent::Shell(ShellAction::AnswerDisclaimer(false))]);
    assert!(!main_held());
}

/// 环境测试's card has its 关闭 only once the test failed.
#[test]
fn alt_f4_on_the_setup_card_waits_for_its_close_button() {
    use crate::settings::setup::{SetupModel, Step};
    let (ui, _store) = ui_with_store();
    let alt_f4 = || ui.setup.borrow().as_ref().unwrap().0.window().dispatch_event(WindowEvent::CloseRequested);
    let mut card = SetupModel::default();
    card.start();
    card.step(0, Step::Run, "");
    ui.show_setup(&card);
    assert!(main_held());
    alt_f4();
    assert!(ui.pump().is_empty(), "the test goes on in view");
    card.fail(2, "示例图只读对 7 个名字，可能不准");
    ui.show_setup(&card);
    alt_f4();
    assert_eq!(ui.pump(), [UiEvent::Settings(crate::settings::Action::CloseEnvironmentTest)]);
    card.dismiss();
    ui.show_setup(&card);
    assert!(!main_held());
}

/// The list changed under an open 编辑: 保存 and 删除 find the person by name, and touch nobody when they are gone.
#[test]
fn an_edit_never_lands_on_somebody_else() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    ui.window.set_page(1);
    let name = |at: usize| store.borrow().entries[at].name.clone();
    let save = |name: &str| UiEvent::Dialog(D::SaveName { name: name.into(), tags: Vec::new(), detail: "改过".into() });
    let edited = || store.borrow().entries.iter().filter(|e| e.reason == "改过").map(|e| e.name.clone()).collect::<Vec<_>>();
    let said = || ui.window.global::<crate::ListData>().get_notice().to_string();
    let third = name(2);
    // Somebody above removed: 编辑 still saves over the third.
    step(&ui, UiEvent::List(ListAction::Edit(2)));
    store.borrow_mut().remove_at(0).unwrap();
    step(&ui, save(&third));
    assert_eq!(edited(), [third.clone()]);
    // 删除 the same way.
    step(&ui, UiEvent::List(ListAction::Edit(1)));
    store.borrow_mut().remove_at(0).unwrap();
    let left = store.borrow().entries.len();
    step(&ui, UiEvent::Dialog(D::DeleteName));
    assert!(store.borrow().entries.len() == left - 1 && edited().is_empty(), "the third alone is gone");
    // Gone from the list meanwhile: nobody is changed, and it is said.
    for answer in [save("别人"), UiEvent::Dialog(D::DeleteName)] {
        step(&ui, UiEvent::List(ListAction::Edit(0)));
        store.borrow_mut().remove_at(0).unwrap();
        let before = store.borrow().entries.clone();
        step(&ui, answer);
        assert!(!before.is_empty() && store.borrow().entries == before);
        assert_eq!((said().as_str(), ui.about()), (GONE, None));
    }
}

#[test]
fn an_edited_guest_or_combo_never_lands_on_another() {
    use crate::guestedit::{ComboAction as C, GuestAction as E, Scenes};
    use crate::guests::GuestAction as G;
    let (ui, store) = ui_with_store();
    ui.window.set_page(2);
    let said = || ui.window.global::<crate::GuestsBridge>().get_notice().to_string();
    let save = |name: &str| UiEvent::GuestEdit(E::Save { name: name.into(), nickname: "改过".into(), reason: String::new(), scenes: Scenes::any() });
    let combo = |a: &str, b: &str| data::store::Combo { names: vec![a.into(), b.into()], scenes: Default::default() };
    let likes = store.borrow().likes.clone();
    // Gone: the other 嘉宾 is not saved over or deleted.
    for answer in [save("别人"), UiEvent::GuestEdit(E::Delete)] {
        store.borrow_mut().likes = likes.clone();
        step(&ui, UiEvent::Guests(G::EditGuest(0)));
        store.borrow_mut().remove_like(0).unwrap();
        step(&ui, answer);
        assert_eq!(store.borrow().likes, likes[1..]);
        assert_eq!((said().as_str(), ui.about()), (GONE, None));
    }
    // Moved: found again.
    store.borrow_mut().likes = likes.clone();
    step(&ui, UiEvent::Guests(G::EditGuest(1)));
    store.borrow_mut().remove_like(0).unwrap();
    step(&ui, save("心动星星"));
    assert_eq!(store.borrow().likes[0].nickname, "改过");
    let (first, second) = (combo("心动小鹿", "心动星星"), combo("心动星星", "示例坏人"));
    let changed = || UiEvent::Combo(C::Save { names: vec!["心动小鹿".into(), "示例坏人".into()], scenes: Scenes::any() });
    for answer in [changed(), UiEvent::Combo(C::Delete)] {
        store.borrow_mut().combos = vec![first.clone(), second.clone()];
        step(&ui, UiEvent::Guests(G::EditCombo(0)));
        store.borrow_mut().set_combos(vec![second.clone()]).unwrap();
        step(&ui, answer);
        assert_eq!(store.borrow().combos, [second.clone()]);
        assert_eq!((said().as_str(), ui.about()), (GONE, None));
    }
    store.borrow_mut().combos = vec![first.clone(), second.clone()];
    step(&ui, UiEvent::Guests(G::EditCombo(1)));
    store.borrow_mut().set_combos(vec![second]).unwrap();
    step(&ui, changed());
    assert_eq!(store.borrow().combos[0].names, ["心动小鹿", "示例坏人"]);
}

#[test]
fn today_and_minutes_ago_follow_the_time_and_nothing_else_is_drawn_again() {
    use chrono::TimeZone;
    use slint::Model;
    let (ui, store) = ui_with_store();
    let zone = FixedOffset::east_opt(8 * 3600).unwrap();
    let night = zone.with_ymd_and_hms(2026, 11, 18, 23, 50, 0).unwrap();
    let seat = data::store::scans::Seat { seat: 1, name: "示例坏人".into(), unclear: false };
    store.borrow_mut().scans = vec![data::store::scans::Scan { at: "2026-11-18T23:49:30+08:00".into(), elapsed: None, names: vec![seat] }];
    ui.refresh_at(night);
    let items = || ui.window.global::<crate::HistoryData>().get_items();
    let day = || items().row_data(0).unwrap().text.to_string();
    let minutes = |n| night + chrono::Duration::minutes(n);
    let drawn = items();
    // The words unchanged, or nobody looking: nothing is drawn again (the same rows, not equal ones).
    ui.time_passed_at(true, false, night);
    ui.time_passed_at(false, false, minutes(5));
    assert!(items() == drawn && day() == "今天");
    // Back in front: 5分钟前, once the click that brought it there is over.
    ui.time_passed_at(true, true, minutes(6));
    assert!(items() == drawn, "not in the middle of a click");
    ui.time_passed_at(false, false, minutes(6));
    assert!(items() != drawn);
    // Midnight, with the window left open.
    ui.time_passed_at(false, false, minutes(11));
    assert_eq!(day(), "昨天");
    let drawn = items();
    ui.time_passed_at(false, false, minutes(12));
    assert!(items() == drawn, "once");
}
