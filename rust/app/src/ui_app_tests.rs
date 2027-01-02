use super::*;
use crate::list::ListAction;

#[test]
fn a_hotkey_another_program_holds_is_refused_and_the_old_one_kept() {
    // v1.0.1 registers first: the refused key was once saved, the old one lost and 检查's hotkey dead across restarts.
    let folder = tempfile::tempdir().unwrap();
    let open = || Store::open(Some(folder.path().to_path_buf()), data::store::Clock::default());
    let mut store = open();
    store.settings.hotkey = "Alt+1".into();
    assert_eq!(adopt_hotkey(&mut store, "Ctrl+F9".into(), |_| false), "这个键被别的程序占了，换一个");
    assert_eq!(store.settings.hotkey, "Alt+1");
    assert_ne!(open().settings.hotkey, "Ctrl+F9", "the refused key is not saved");
    assert_eq!(adopt_hotkey(&mut store, "Ctrl+F9".into(), |key| key == "Ctrl+F9"), "");
    assert_eq!(open().settings.hotkey, "Ctrl+F9");
}

/// Each tab shows its own page in the main window (pictures in $BLACKLIST_SHOTS/main), and an action that
/// asks first opens its question; a yes comes back as the area's action.
#[test]
fn the_main_window_shows_each_page_and_opens_the_questions() {
    crate::shots::init();
    let mut seeded = crate::list::render::seeded("normal");
    seeded.likes = crate::history::tests_seed_likes();
    let store = Rc::new(RefCell::new(seeded));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    let dir = std::env::var_os("BLACKLIST_SHOTS").map(std::path::PathBuf::from).map(|d| d.join("main"));
    let mut pictures = Vec::new();
    for (page, name) in ["记录", "黑名单", "嘉宾", "设置"].iter().enumerate() {
        ui.window.set_page(page as i32);
        ui.refresh();
        let picture = crate::shots::draw(&ui.window, (900.0, 560.0), 1.5).unwrap();
        if let Some(dir) = &dir {
            crate::shots::save(&dir.join(format!("page_{name}.png")), &picture).unwrap();
        }
        pictures.push(picture);
    }
    for (i, a) in pictures.iter().enumerate() {
        for b in &pictures[i + 1..] {
            assert_ne!(a.rgb, b.rgb, "every page draws differently");
        }
    }
    ui.bus.send(UiEvent::List(ListAction::AskClear));
    assert!(ui.pump().is_empty());
    assert_eq!(ui.dialogs.borrow().len(), 1, "清空黑名单 asks first");
    assert_eq!(*ui.asking.borrow(), Some(Yes::ClearList));
    ui.bus.send(UiEvent::Shell(ShellAction::BeginHotkey));
    assert!(ui.pump().is_empty(), "the hotkey box handles it");
    assert!(ui.hotkey_waiting.get(), "the hotkey box waits for a key");
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

fn ui_with_store() -> (MainUi, Shared) {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    (MainUi::new(store.clone(), "1.2.0").unwrap(), store)
}

fn step(ui: &MainUi, event: UiEvent) -> Vec<UiEvent> {
    ui.bus.send(event);
    ui.pump()
}

/// 添加 opens with the picked tag, 保存 adds the name and closes; 编辑's 删除 removes it.
#[test]
fn add_and_edit_save_through_the_dialog() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    let before = store.borrow().entries.len();
    assert!(step(&ui, UiEvent::List(ListAction::Add { tag: "炸房".into() })).is_empty());
    assert_eq!(ui.about(), Some(About::Name(None)));
    let save = D::SaveName { name: "新来的路人".into(), tags: vec!["炸房".into()], detail: "开局就退".into() };
    assert!(step(&ui, UiEvent::Dialog(save)).is_empty());
    assert_eq!(ui.about(), None, "保存 closes it");
    let added = store.borrow().entries.iter().position(|e| e.name == "新来的路人").expect("added");
    assert_eq!(store.borrow().entries.len(), before + 1);
    step(&ui, UiEvent::List(ListAction::Edit(added)));
    assert_eq!(ui.about(), Some(About::Name(Some(added))));
    step(&ui, UiEvent::Dialog(D::DeleteName));
    assert!(store.borrow().entries.iter().all(|e| e.name != "新来的路人"), "删除 removes it");
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

/// 添加 / 编辑 (AddNameDialog): the 标签 pills stay where they opened as they are clicked, and a
/// problem with the name shows on 保存, not while typing, which clears it.
#[test]
fn the_name_dialogs_pills_stay_put_and_its_name_problem_shows_on_save() {
    use slint::Model;
    let (ui, store) = ui_with_store();
    step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
    let current = ui.current.borrow();
    let dialog = current.as_ref().and_then(|o| o.dialog::<crate::AddNameDialog>()).expect("添加");
    let pills = || -> Vec<(String, bool)> {
        dialog.get_tag_lines().iter().flat_map(|line| line.chips.iter().map(|chip| (chip.text.to_string(), chip.active)).collect::<Vec<_>>()).collect()
    };
    let before: Vec<String> = pills().into_iter().map(|(tag, _)| tag).collect();
    assert!(before.len() >= 3, "{before:?}");
    dialog.invoke_toggled(before[2].as_str().into());
    dialog.invoke_toggled(before[1].as_str().into());
    let after = pills();
    assert_eq!(after.iter().map(|(tag, _)| tag.clone()).collect::<Vec<_>>(), before, "in the same places");
    assert_eq!(after.iter().filter(|(_, on)| *on).count(), 2);
    let taken = store.borrow().entries[0].name.clone();
    dialog.set_name(taken.as_str().into());
    dialog.invoke_name_edited(taken.as_str().into());
    assert_eq!(dialog.get_name_error(), "", "nothing said while typing");
    dialog.invoke_save();
    assert_eq!(dialog.get_name_error(), "已经在黑名单里了", "said on 保存");
    dialog.invoke_name_edited(format!("{taken}2").into());
    assert_eq!(dialog.get_name_error(), "", "typing clears it");
    drop(current);
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// A dialog opens with the keys in its first box: typing goes into
/// 添加's 名字 and 批量导入's paste at once. A 确认's default is 取消 (ConfirmDialog): Enter answers no.
#[test]
fn a_dialog_opens_with_the_keys_in_its_first_box_and_enter_cancels_a_confirm() {
    use slint::platform::{Key, WindowEvent};
    use slint::ComponentHandle;
    let (ui, store) = ui_with_store();
    let typed = |window: &slint::Window, text: &str| {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: text.into() });
    };
    step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
    {
        let current = ui.current.borrow();
        let dialog = current.as_ref().and_then(|o| o.dialog::<crate::AddNameDialog>()).expect("添加");
        typed(dialog.window(), "甲");
        assert_eq!(dialog.get_name(), "甲", "the keys are in 名字");
    }
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    step(&ui, UiEvent::List(ListAction::AddMany));
    {
        let current = ui.current.borrow();
        let dialog = current.as_ref().and_then(|o| o.dialog::<crate::BatchAddDialog>()).expect("批量导入");
        typed(dialog.window(), "乙");
        assert_eq!(dialog.get_text(), "乙", "the keys are in the paste");
    }
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    step(&ui, UiEvent::Guests(crate::guests::GuestAction::AddGuest));
    {
        let current = ui.current.borrow();
        let dialog = current.as_ref().and_then(|o| o.dialog::<crate::GuestDialog>()).expect("添加嘉宾");
        typed(dialog.window(), "丙");
        assert_eq!(dialog.get_name(), "丙", "the keys are in 名字");
    }
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    let before = store.borrow().entries.len();
    step(&ui, UiEvent::List(ListAction::AskClear));
    let asked = ui.dialogs.borrow().last().and_then(|d| d.downcast_ref::<crate::ConfirmDialog>().map(|d| d.as_weak())).expect("清空黑名单 asks");
    let confirm = asked.upgrade().unwrap();
    typed(confirm.window(), &char::from(Key::Return).to_string());
    ui.pump();
    assert_eq!(*ui.asking.borrow(), None, "answered");
    assert_eq!(store.borrow().entries.len(), before, "Enter is 取消: nothing cleared");
    assert!(!confirm.window().is_visible(), "the card is gone");
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// Ctrl+N and Ctrl+I work from any page, and v1.0.1's one toast over the window said 已添加 with
/// 撤销 wherever it was: 记录, 嘉宾 and 设置 show it on their own toast, and its 撤销 takes the name back off.
#[test]
fn an_add_from_another_page_says_so_there_with_undo() {
    use slint::ComponentHandle;
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    let notice = |page: i32| -> (String, bool) {
        match page {
            0 => {
                let data = ui.window.global::<crate::HistoryData>();
                (data.get_notice().to_string(), data.get_notice_undo())
            }
            2 => {
                let data = ui.window.global::<crate::GuestsBridge>();
                (data.get_notice().to_string(), data.get_notice_undo())
            }
            _ => (ui.window.get_settings_notice().to_string(), ui.window.get_settings_notice_undo()),
        }
    };
    let undo = |page: i32| {
        match page {
            0 => ui.window.global::<crate::HistoryData>().invoke_undo(),
            2 => ui.window.global::<crate::GuestsBridge>().invoke_undo(),
            _ => ui.window.invoke_settings_undo(),
        }
        ui.pump();
    };
    for (page, name) in [(0, "记录来的路人"), (2, "嘉宾页的路人"), (3, "设置页的路人")] {
        ui.window.set_page(page);
        step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
        step(&ui, UiEvent::Dialog(D::SaveName { name: name.into(), tags: Vec::new(), detail: String::new() }));
        assert!(store.borrow().entry_index(name).is_some(), "{name} added");
        assert_eq!(notice(page), (format!("已加入黑名单「{name}」"), true), "on page {page}");
        assert_eq!(ui.window.global::<crate::ListData>().get_notice(), "", "not on 黑名单 out of sight");
        undo(page);
        assert!(store.borrow().entry_index(name).is_none(), "撤销 on page {page} takes {name} off");
        assert_eq!(notice(page), ("已撤销".to_string(), false));
    }
    // Ctrl+I on 设置: 批量导入's toast there too.
    ui.window.set_page(3);
    step(&ui, UiEvent::List(ListAction::AddMany));
    let records: Vec<data::import::Record> = ["导入的甲", "导入的乙"].iter().map(|n| (n.to_string(), Vec::new(), String::new(), -1)).collect();
    step(&ui, UiEvent::Dialog(D::ImportChecked(records)));
    let (said, offered) = notice(3);
    assert!(said.starts_with("已添加") && offered, "{said}");
    undo(3);
    assert!(store.borrow().entry_index("导入的甲").is_none());
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// 批量导入 with a shared 原因 goes on to 确认导入; its 导入 adds the people with the 标签 still on.
#[test]
fn batch_import_goes_through_the_tag_question() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    step(&ui, UiEvent::List(ListAction::AddMany));
    assert!(matches!(ui.about(), Some(About::Batch(..))));
    let records: Vec<data::import::Record> =
        ["甲乙丙丁", "戊己庚辛"].iter().map(|n| (n.to_string(), Vec::new(), "开局就退".to_string(), -1)).collect();
    step(&ui, UiEvent::Dialog(D::ImportChecked(records.clone())));
    let Some(About::Suggest(_, found)) = ui.about() else { panic!("确认导入 opens: {:?}", ui.about()) };
    let on: Vec<String> = found.iter().map(|f| f.tag.clone()).collect();
    step(&ui, UiEvent::Dialog(D::ImportWithTags(crate::ui_dialogs::with_tags(&records, &found, &on))));
    assert_eq!(ui.about(), None);
    let store = store.borrow();
    let added = store.entries.iter().find(|e| e.name == "甲乙丙丁").expect("imported");
    assert!(!added.tags.is_empty(), "the suggested 标签 went on: {:?}", added.tags);
    let _ = std::fs::remove_dir_all(&store.root);
}

/// 批量导入: a row unticked by hand stays unticked as the paste is edited around it; a
/// player on 嘉宾 already stays off.
#[test]
fn batch_import_keeps_a_row_unticked_while_the_paste_changes() {
    let (ui, store) = ui_with_store();
    store.borrow_mut().add_like("心动小鹿", "", "", &data::store::sounds::Scenes::any()).unwrap();
    step(&ui, UiEvent::List(ListAction::AddMany));
    let current = ui.current.borrow();
    let dialog = current.as_ref().and_then(|o| o.dialog::<crate::BatchAddDialog>()).expect("批量导入");
    let edit = |text: &str| {
        dialog.set_text(text.into());
        dialog.invoke_edited(text.into());
    };
    edit("甲乙丙丁\n戊己庚辛");
    assert_eq!(dialog.get_count(), 2);
    dialog.invoke_toggled(1);
    assert_eq!(dialog.get_count(), 1);
    edit("壬癸子丑\n甲乙丙丁\n戊己庚辛");
    assert_eq!(dialog.get_count(), 2, "戊己庚辛 still out, 壬癸子丑 in");
    dialog.invoke_toggled(2);
    assert_eq!(dialog.get_count(), 3, "ticked again by hand");
    edit("戊己庚辛\n心动小鹿");
    assert_eq!(dialog.get_count(), 1);
    dialog.invoke_toggled(1);
    assert_eq!(dialog.get_count(), 1, "on 嘉宾 already: stays off");
    drop(current);
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// 确认导入's 返回 brings back 批量导入 as it was left: the whole
/// paste, the row taken out still out, not only the rows that went on.
#[test]
fn back_from_the_tag_question_keeps_the_paste_and_its_ticks() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    step(&ui, UiEvent::List(ListAction::AddMany));
    let paste = "甲乙丙丁：开局就退\n戊己庚辛：开局就退\n壬癸子丑：开局就退";
    let count = || {
        let current = ui.current.borrow();
        let dialog = current.as_ref().and_then(|o| o.dialog::<crate::BatchAddDialog>()).expect("批量导入");
        (dialog.get_text().to_string(), dialog.get_count())
    };
    {
        let current = ui.current.borrow();
        let dialog = current.as_ref().and_then(|o| o.dialog::<crate::BatchAddDialog>()).expect("批量导入");
        dialog.set_text(paste.into());
        dialog.invoke_edited(paste.into());
        assert_eq!(dialog.get_count(), 3);
        dialog.invoke_toggled(2);
        dialog.invoke_import();
    }
    ui.pump();
    assert!(matches!(ui.about(), Some(About::Suggest(..))), "确认导入 opens: {:?}", ui.about());
    step(&ui, UiEvent::Dialog(D::BackToPaste));
    assert!(matches!(ui.about(), Some(About::Batch(..))));
    assert_eq!(count(), (paste.to_string(), 2), "the paste whole, the third row still out");
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// 添加嘉宾, 添加组合, 场景管理 and the guides open; their answers save and close, sounds go to the runner.
#[test]
fn guest_combo_and_scene_dialogs_answer_through_the_bus() {
    use crate::guestedit::{ComboAction as C, GuestAction as G, SceneAction as S, Scenes};
    use crate::guests::GuestAction;
    let (ui, store) = ui_with_store();
    step(&ui, UiEvent::Guests(GuestAction::AddGuest));
    assert_eq!(ui.about(), Some(About::Guest(None)));
    assert!(step(&ui, UiEvent::GuestEdit(G::Replay)).is_empty(), "▶ is the preview's, not the runner's");
    let save = G::Save { name: "心动小鹿".into(), nickname: "小鹿".into(), reason: String::new(), scenes: Scenes::of(&["lace"]) };
    step(&ui, UiEvent::GuestEdit(save));
    assert_eq!(store.borrow().likes.len(), 1);
    assert_eq!(store.borrow().likes[0].scenes.keys, vec!["lace".to_string()]);
    store.borrow_mut().add_like("心动星星", "", "", &Default::default()).unwrap();
    step(&ui, UiEvent::Guests(GuestAction::AddCombo));
    assert_eq!(ui.about(), Some(About::Combo(None)));
    step(&ui, UiEvent::Combo(C::Save { names: vec!["心动小鹿".into(), "心动星星".into()], scenes: Scenes::any() }));
    assert_eq!(store.borrow().combos.len(), 1);
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    assert_eq!(ui.about(), Some(About::Scenes));
    step(&ui, UiEvent::Scenes(S::Close));
    assert_eq!(ui.about(), None);
    step(&ui, UiEvent::Shell(ShellAction::ShowDisplayGuide));
    assert_eq!(ui.about(), Some(About::Info));
    step(&ui, UiEvent::Shell(ShellAction::ShowStreamGuide));
    assert_eq!(ui.about(), Some(About::Info), "one dialog at a time");
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    assert_eq!(ui.about(), None);
    assert_eq!(step(&ui, UiEvent::Shell(ShellAction::OpenUpdate)), vec![UiEvent::Shell(ShellAction::OpenUpdate)]);
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

/// 场景管理's 音量 let go: the 场景 plays that loud from now on, saved, and a moment of it is heard.
#[test]
fn scene_volume_is_saved_and_tasted() {
    use crate::guestedit::SceneAction as S;
    use crate::guests::GuestAction;
    let (ui, store) = ui_with_store();
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    assert!(step(&ui, UiEvent::Scenes(S::Volume("ice".into(), 40))).is_empty(), "set here, not by the runner");
    assert_eq!(store.borrow().scene_sound("ice").1, 40);
    assert_eq!(store.borrow().scene_sound("lace").1, 100, "only the shown 场景's");
    let saved = std::fs::read_to_string(store.borrow().root.join("settings.json")).unwrap();
    assert!(saved.contains("\"volume\": 40"), "{saved}");
    assert_eq!(ui.about(), Some(About::Scenes), "the dialog stays open");
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// Every 播放 / 预览 click in the 嘉宾, 组合 and 场景管理 dialogs plays the scene in the preview (its frames on the
/// dialog's `frame`), and says so for the log; none is left to the runner's "UI:" line.
#[test]
fn every_preview_click_plays_the_scene_in_the_dialog() {
    use crate::guestedit::{ComboAction as C, GuestAction as G, SceneAction as S};
    use crate::guests::GuestAction;
    let (ui, _store) = ui_with_store();
    let opens = [GuestAction::AddGuest, GuestAction::AddCombo, GuestAction::ManageScenes];
    let clicks: [Vec<UiEvent>; 3] = [
        vec![UiEvent::GuestEdit(G::Play("lace".into())), UiEvent::GuestEdit(G::Replay)],
        vec![UiEvent::Combo(C::Play("stars".into())), UiEvent::Combo(C::Replay)],
        vec![UiEvent::Scenes(S::Show("ice".into())), UiEvent::Scenes(S::Play)],
    ];
    for (open, clicks) in opens.into_iter().zip(clicks) {
        step(&ui, UiEvent::Guests(open));
        for click in clicks {
            assert!(step(&ui, click.clone()).is_empty(), "{click:?} went to the runner");
            let notes = ui.notes();
            assert_eq!(notes.len(), 1, "{click:?}: {notes:?}");
            // No adapter at all (no Mesa, no WARP) is the one way it may not play, and it says so.
            assert!(notes[0].contains(": playing,") || notes[0].contains("no GPU") || notes[0].contains("adapter"), "{notes:?}");
        }
    }
    // A picked scene this version does not have says why.
    step(&ui, UiEvent::Guests(GuestAction::AddGuest));
    step(&ui, UiEvent::GuestEdit(G::Play("no-such-scene".into())));
    assert!(ui.notes()[0].contains("not played"));
}

/// 黑名单 › 游戏词 › 管理 (under the 标签 list) opens 游戏词; each word added there is saved at once, the dialog stays
/// open, the list page counts it, and 批量导入 no longer suggests it as a 标签.
#[test]
fn game_words_from_the_list_page_are_saved_and_kept_out_of_the_suggestions() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    let records: Vec<data::import::Record> =
        ["甲乙丙丁", "戊己庚辛"].iter().map(|n| (n.to_string(), Vec::new(), "又是刷分狗".to_string(), -1)).collect();
    let offered = |store: &Shared| {
        let found = crate::ui_dialogs::suggestions(&store.borrow(), &records).unwrap_or_default();
        found.iter().map(|f| f.tag.clone()).collect::<Vec<_>>()
    };
    assert!(offered(&store).contains(&"刷分狗".to_string()), "{:?}", offered(&store));
    assert!(step(&ui, UiEvent::List(ListAction::ManageGameWords)).is_empty());
    assert_eq!(ui.about(), Some(About::GameWords));
    assert!(step(&ui, UiEvent::Dialog(D::SetGameWords(vec!["刷分狗".into()]))).is_empty(), "the pages save it, not the runner");
    assert_eq!(ui.about(), Some(About::GameWords), "the dialog stays open");
    assert_eq!(store.borrow().settings.game_words, ["刷分狗"]);
    let saved = std::fs::read_to_string(store.borrow().settings_path()).unwrap();
    assert!(saved.contains("\"game_words\""), "{saved}");
    assert_eq!(ui.window.global::<crate::ListData>().get_game_words(), 1, "the list page counts it");
    use slint::Model;
    assert!(ui.window.get_settings_general_rows().iter().all(|r| r.key != "game_words"), "not a row of 设置");
    assert!(!offered(&store).iter().any(|t| t.contains("刷分") || t.contains("分狗")), "{:?}", offered(&store));
    step(&ui, UiEvent::Dialog(D::Closed));
    assert_eq!(ui.about(), None);
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

#[test]
fn the_welcome_guide_shows_once_on_a_new_pc() {
    // 2.0.0 had the 欢迎使用 card but never opened it, and never set welcomed, so 开机启动 could not stay in the tray.
    let (ui, store) = ui_with_store();
    store.borrow_mut().settings.welcomed = false;
    assert!(ui.welcome(), "a new PC is welcomed");
    assert_eq!(ui.about(), Some(About::Info));
    assert!(store.borrow().settings.welcomed, "saved first, so it never comes back");
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    assert_eq!(ui.about(), None, "开始使用 closes it");
    assert!(!ui.welcome(), "once only");
}

#[test]
fn the_setup_card_comes_and_goes_with_the_test() {
    use crate::settings::setup::{SetupModel, Step};
    let (ui, _store) = ui_with_store();
    let mut card = SetupModel::default();
    ui.show_setup(&card);
    assert!(ui.setup.borrow().is_none(), "no card while no test runs");
    card.start();
    card.step(0, Step::Run, "");
    ui.show_setup(&card);
    assert!(ui.setup.borrow().is_some(), "the card over the window");
    card.fail(2, "示例图只读对 7 个名字，可能不准");
    ui.show_setup(&card);
    let shown = ui.setup.borrow().as_ref().map(|(window, _)| (window.get_state().to_string(), window.get_message().to_string()));
    assert_eq!(shown, Some(("failed".into(), "示例图只读对 7 个名字，可能不准".into())));
    assert_eq!(step(&ui, UiEvent::Settings(crate::settings::Action::CloseEnvironmentTest)).len(), 1, "关闭 goes to the runner");
    card.dismiss();
    ui.show_setup(&card);
    assert!(ui.setup.borrow().is_none());
}

#[test]
fn the_report_opens_after_a_test_from_settings() {
    let (ui, _store) = ui_with_store();
    ui.flow_report(&data::diag::FlowTest { size: (1920, 1080), right: 12, ..Default::default() });
    assert_eq!(ui.about(), Some(About::Info));
    let out = step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::ExportLog));
    assert_eq!(out, [UiEvent::Dialog(crate::dialogs::DialogAction::ExportLog)], "导出日志 goes to the runner");
}

#[test]
fn settings_says_its_words_in_a_toast() {
    let (ui, _store) = ui_with_store();
    ui.say_settings("开机启动没设置成功，再试一次");
    assert_eq!(ui.window.get_settings_notice(), "开机启动没设置成功，再试一次");
}

#[test]
fn copying_takes_an_older_undo_off_the_toast() {
    // 已复制 takes the toast's place: the toast's 撤销 goes, or pressing it would undo the delete before.
    let (ui, _store) = ui_with_store();
    step(&ui, UiEvent::List(crate::list::ListAction::Delete(0)));
    let data = ui.window.global::<crate::ListData>();
    assert!(data.get_notice_undo(), "删除 offers 撤销");
    step(&ui, UiEvent::List(crate::list::ListAction::Copy { text: "甲".into(), say: "已复制「甲」".into() }));
    assert_eq!(data.get_notice(), "已复制「甲」");
    assert!(!data.get_notice_undo(), "撤销 would put back the name deleted before");
}

#[test]
fn a_column_edge_dragged_and_a_header_moved_are_kept() {
    // The table's header: columns resized (kept in column_widths) and moved (kept in column_order).
    let (ui, store) = ui_with_store();
    let data = ui.window.global::<crate::ListData>();
    let before = store.borrow().settings.column_widths.clone();
    data.invoke_column_resized(0, before[0] as f32 + 40.0);
    data.invoke_column_resize_done();
    ui.pump();
    assert_eq!(store.borrow().settings.column_widths[0], before[0] + 40, "名字 40 px wider, saved");
    // 名字 dragged and let go over the 最近遇到 header: it goes last.
    data.invoke_column_dropped(0, 9999.0);
    ui.pump();
    assert_eq!(store.borrow().settings.column_order, [1, 2, 3, 0]);
}

/// 跟随系统: as Windows turns dark the window does, and so does a dialog open then; one
/// opened after is dark from the start.
#[test]
fn following_the_system_turns_the_window_and_its_dialogs_dark() {
    use slint::Global;
    let (ui, store) = ui_with_store();
    store.borrow_mut().settings.appearance = Appearance::System;
    ui.system_turned(false);
    ui.refresh();
    assert!(!ui.window.get_dark());
    step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
    let staged = |ui: &MainUi| {
        let current = ui.current.borrow();
        current.as_ref().and_then(|o| o.dialog::<crate::AddNameDialog>()).map(|d| crate::Modal::get(d).get_dark()).expect("添加")
    };
    assert!(!staged(&ui));
    ui.system_turned(true);
    assert!(ui.window.get_dark(), "Windows turned dark: so does the window");
    assert!(staged(&ui), "and the dialog open then");
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    step(&ui, UiEvent::Guests(crate::guests::GuestAction::ManageScenes));
    let current = ui.current.borrow();
    assert!(current.as_ref().and_then(|o| o.dialog::<crate::SceneManagerDialog>()).expect("场景管理").get_dark(), "opened dark");
    drop(current);
    store.borrow_mut().settings.appearance = Appearance::Light;
    ui.system_turned(false);
    ui.system_turned(true);
    assert!(!ui.window.get_dark(), "浅色 chosen: Windows' dark does not matter");
}

/// Ctrl+1 to Ctrl+4, Ctrl+F, Ctrl+N and Ctrl+I do what their clicks do.
#[test]
fn the_window_shortcuts_show_pages_and_open_add_and_import() {
    use crate::shortcuts::{run, Shortcut};
    let (ui, _store) = ui_with_store();
    run(&ui.window, Shortcut::Page(crate::shell::Page::Settings));
    assert_eq!(ui.window.get_page(), 3);
    ui.pump();
    run(&ui.window, Shortcut::Search);
    assert_eq!(ui.window.get_page(), 1, "Ctrl+F: 黑名单, its search box wanted");
    ui.pump();
    run(&ui.window, Shortcut::Add);
    ui.pump();
    assert_eq!(ui.about(), Some(About::Name(None)), "Ctrl+N: 添加");
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    run(&ui.window, Shortcut::AddMany);
    ui.pump();
    assert!(matches!(ui.about(), Some(About::Batch(..))), "Ctrl+I: 批量导入");
}

/// On the 标签 picked: F2 or Enter renames it in place, Delete asks to remove it.
#[test]
fn the_picked_tag_is_renamed_with_f2_and_removed_with_delete() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{ComponentHandle, Global, LogicalPosition};
    let (ui, store) = ui_with_store();
    ui.window.set_page(1);
    ui.refresh();
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    let window = ui.window.window();
    let list = crate::ListData::get(&ui.window);
    let first = slint::Model::row_data(&list.get_tags(), 1).expect("a tag under 全部").tag.to_string();
    let click = |x: f32, y: f32| {
        let position = LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    };
    let press = |text: slint::SharedString| {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    // The second row of the 标签 column, wherever the page lays it out.
    let found = (60..300).step_by(4).find(|y| {
        click(60.0, *y as f32);
        list.get_picked_tag() == 1
    });
    assert!(found.is_some(), "a click picks the tag");
    ui.pump();
    press(Key::F2.into());
    for c in "改名".chars() {
        press(c.to_string().into());
    }
    press(Key::Return.into());
    ui.pump();
    assert!(store.borrow().tag_catalog().iter().any(|tag| tag == "改名"), "F2: renamed from {first}");
    assert!(!store.borrow().tag_catalog().contains(&first));
    let asked = ui.dialogs.borrow().len();
    press(Key::Delete.into());
    ui.pump();
    assert_eq!(ui.dialogs.borrow().len(), asked + 1, "Delete asks first");
}

/// 记录 after a check shows that check; a check
/// removed shows the one that takes its place.
#[test]
fn records_show_a_new_check_and_after_a_delete_the_check_in_its_place() {
    use slint::Global;
    crate::shots::init();
    let mut seeded = crate::list::render::seeded("normal");
    let first = seeded.scans[0].clone();
    let at = chrono::DateTime::parse_from_rfc3339(&first.at).unwrap();
    for minutes in 1..5 {
        let at = (at - chrono::Duration::minutes(minutes * 5)).format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        seeded.scans.push(data::store::scans::Scan { at, ..first.clone() });
    }
    let store = Rc::new(RefCell::new(seeded));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    ui.window.set_page(0);
    ui.refresh();
    let data = crate::HistoryData::get(&ui.window);
    data.invoke_picked_scan(3);
    ui.pump();
    assert_eq!(data.get_picked(), 3);
    store.borrow_mut().add_scan(&[data::store::scans::Seat { seat: 1, name: "新来的".into(), unclear: false }], None);
    ui.history_after_check();
    assert_eq!(data.get_picked(), 0, "the new check is shown");
    data.invoke_picked_scan(4);
    ui.pump();
    let later = store.borrow().scans[2].at.clone();
    data.invoke_delete_scan(1);
    ui.pump();
    assert_eq!(data.get_picked(), 1, "the check now in the removed one's place");
    assert_eq!(store.borrow().scans[1].at, later);
}

/// 记录's list of checks: × on a time removes that check; Delete on the time
/// clicked last does too.
#[test]
fn a_check_is_removed_by_its_cross_or_the_delete_key() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{ComponentHandle, Global, LogicalPosition};
    crate::shots::init();
    let mut seeded = crate::list::render::seeded("normal");
    let first = seeded.scans[0].clone();
    let at = chrono::DateTime::parse_from_rfc3339(&first.at).unwrap();
    for minutes in 1..4 {
        let at = (at - chrono::Duration::minutes(minutes * 5)).format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        seeded.scans.push(data::store::scans::Scan { at, ..first.clone() });
    }
    let store = Rc::new(RefCell::new(seeded));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    let before = store.borrow().scans.len();
    assert!(before >= 3, "seeded checks: {before}");
    ui.window.set_page(0);
    ui.refresh();
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    let data = crate::HistoryData::get(&ui.window);
    data.invoke_delete_scan(0);
    ui.pump();
    assert_eq!(store.borrow().scans.len(), before - 1, "×");
    ui.refresh();
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    let window = ui.window.window();
    let click = |y: f32| {
        let position = LogicalPosition::new(70.0, y);
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
        ui.pump();
    };
    // From the foot of the list up, so the day's row (which would fold them away) comes last: a click on a time
    // picks its check.
    let picked = data.get_picked();
    let time = (60..400).rev().step_by(6).find(|y| {
        click(*y as f32);
        data.get_picked() != picked
    });
    assert!(time.is_some(), "a click on a time picks it");
    window.dispatch_event(WindowEvent::KeyPressed { text: Key::Delete.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: Key::Delete.into() });
    ui.pump();
    assert_eq!(store.borrow().scans.len(), before - 2, "Delete");
}

#[test]
fn enter_opens_the_seat_the_arrow_keys_reach_on_the_records() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::LogicalPosition;
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    ui.window.set_page(0);
    ui.refresh();
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    let window = ui.window.window();
    // 小林同学, the first seat: on neither list, so the click itself opens nothing.
    let position = LogicalPosition::new(370.0, 148.0);
    window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    ui.pump();
    assert_eq!(ui.about(), None);
    let press = |key: Key| {
        window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        ui.pump();
    };
    // Two to a row: four rows down is the ninth seat, 示例坏人 on 黑名单.
    for _ in 0..4 {
        press(Key::DownArrow);
    }
    press(Key::Return);
    assert!(matches!(ui.about(), Some(About::Name(Some(_)))), "Enter opens its 编辑: {:?}", ui.about());
}

/// 记录 by keyboard, as v1.0.1's lists: Tab reaches the days and times, where the arrows
/// go line to line and show the check they land on, and Enter folds a day; Tab reaches the seats too, on the first
/// one, with no click first.
#[test]
fn the_records_days_times_and_seats_take_the_keys_without_a_click() {
    use slint::platform::{Key, WindowEvent};
    crate::shots::init();
    let open = || {
        let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
        let scan = store.borrow().scans[0].clone();
        // Three checks: two today, one the day before.
        store.borrow_mut().scans = ["2026-12-05T20:00:00+08:00", "2026-12-05T08:00:00+08:00", "2026-12-04T08:00:00+08:00"]
            .iter()
            .map(|at| {
                let mut scan = scan.clone();
                scan.at = (*at).into();
                scan
            })
            .collect();
        let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
        ui.window.set_page(0);
        ui.refresh();
        crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
        ui
    };
    let press = |ui: &MainUi, key: Key| {
        ui.window.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        ui.pump();
    };
    let picked = |ui: &MainUi| ui.window.global::<crate::HistoryData>().get_picked();
    // The days and times: Tab until ↓ shows another check.
    let days = (1..40).find_map(|tabs| {
        let ui = open();
        (0..tabs).for_each(|_| press(&ui, Key::Tab));
        press(&ui, Key::DownArrow);
        (picked(&ui) == 1).then_some(ui)
    });
    let ui = days.expect("Tab reaches the days and times, and ↓ goes from the check shown to the next");
    press(&ui, Key::DownArrow);
    assert_eq!(picked(&ui), 1, "on the day before's row the check shown stays");
    press(&ui, Key::DownArrow);
    assert_eq!(picked(&ui), 2);
    press(&ui, Key::DownArrow);
    assert_eq!(picked(&ui), 2, "it stays at the foot");
    press(&ui, Key::UpArrow);
    press(&ui, Key::Return);
    let items: Vec<crate::HistoryItem> = slint::Model::iter(&ui.window.global::<crate::HistoryData>().get_items()).collect();
    assert!(items.iter().any(|item| item.kind == "day" && !item.open), "Enter folds the day the keys are on");
    // The seats: Tab until four rows down and Enter opens 示例坏人's 编辑.
    let seats = (1..40).any(|tabs| {
        let ui = open();
        (0..tabs).for_each(|_| press(&ui, Key::Tab));
        (0..4).for_each(|_| press(&ui, Key::DownArrow));
        press(&ui, Key::Return);
        matches!(ui.about(), Some(About::Name(Some(_))))
    });
    assert!(seats, "Tab reaches the seats, starting on the first");
}

/// v1.0.1's 检查 panel was a menu: Esc closed it, and a click on its own ground left it open; a click elsewhere
/// closed it.
#[test]
fn esc_closes_the_check_panel_and_a_click_on_it_keeps_it_open() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::LogicalPosition;
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    let ui = MainUi::new(store, "1.2.0").unwrap();
    ui.window.set_page(0);
    ui.refresh();
    let window = ui.window.window();
    let click = |x: f32, y: f32| {
        let position = LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
        crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    };
    let esc = || {
        window.dispatch_event(WindowEvent::KeyPressed { text: Key::Escape.into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: Key::Escape.into() });
    };
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    ui.window.set_panel_open(true);
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    esc();
    assert!(!ui.window.get_panel_open(), "Esc closes the panel");
    ui.window.set_panel_open(true);
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    click(700.0, 230.0);
    assert!(ui.window.get_panel_open(), "a click on the card's own ground keeps it open");
    click(100.0, 450.0);
    assert!(!ui.window.get_panel_open(), "a click elsewhere closes it");
    ui.window.set_update_open(true);
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    esc();
    assert!(!ui.window.get_update_open(), "Esc closes 发现新版本");
}

/// v1.0.1 kept a new 标签 or a renamed one when the box lost the keys to a click elsewhere,
/// not only on Enter.
#[test]
fn a_tag_typed_is_kept_when_a_click_goes_elsewhere() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{Global, LogicalPosition};
    let (ui, store) = ui_with_store();
    ui.window.set_page(1);
    ui.refresh();
    let draw = || crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    draw();
    let window = ui.window.window();
    let click = |x: f32, y: f32| {
        let position = LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
        draw();
    };
    let type_in = |text: &str| {
        for c in text.chars() {
            window.dispatch_event(WindowEvent::KeyPressed { text: c.to_string().into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: c.to_string().into() });
        }
        draw();
    };
    // 标签's +, then the search box takes the keys.
    click(176.0, 88.0);
    type_in("迟到");
    click(300.0, 88.0);
    ui.pump();
    assert!(store.borrow().tag_catalog().iter().any(|tag| tag == "迟到"), "{:?}", store.borrow().tag_catalog());
    // F2 on the first tag under 全部, then the search box.
    let list = crate::ListData::get(&ui.window);
    let first = slint::Model::row_data(&list.get_tags(), 1).expect("a tag under 全部").tag.to_string();
    let found = (110..300).step_by(4).find(|y| {
        click(60.0, *y as f32);
        list.get_picked_tag() == 1
    });
    assert!(found.is_some(), "a click picks the tag");
    ui.pump();
    window.dispatch_event(WindowEvent::KeyPressed { text: Key::F2.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: Key::F2.into() });
    draw();
    type_in("改个名");
    click(300.0, 88.0);
    ui.pump();
    let catalog = store.borrow().tag_catalog();
    assert!(catalog.iter().any(|tag| tag == "改个名") && !catalog.contains(&first), "{first} -> {catalog:?}");

    // A rename kept by a click on + and by another tag's ✎.
    let key = |key: Key| {
        window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        draw();
    };
    let rename_first = |to: &str| {
        let y = found.unwrap() as f32;
        click(60.0, y);
        assert_eq!(list.get_picked_tag(), 1);
        let was = slint::Model::row_data(&list.get_tags(), 1).unwrap().tag.to_string();
        key(Key::F2);
        type_in(to);
        (was, y)
    };
    let (was, _) = rename_first("第二个");
    click(176.0, 88.0);
    ui.pump();
    let catalog = store.borrow().tag_catalog();
    assert!(catalog.iter().any(|tag| tag == "第二个") && !catalog.contains(&was), "+: {was} -> {catalog:?}");
    key(Key::Escape);
    let (was, y) = rename_first("第三个");
    let other = slint::Model::row_data(&list.get_tags(), 2).expect("a second tag").tag.to_string();
    let pencil = (2..20).map(|step| y + 36.0 - 8.0 + step as f32 * 2.0).find(|y| {
        click(180.0, *y);
        ui.pump();
        store.borrow().tag_catalog().iter().any(|tag| tag == "第三个")
    });
    assert!(pencil.is_some(), "another tag's ✎: {was} -> {:?}", store.borrow().tag_catalog());
    assert!(!store.borrow().tag_catalog().contains(&was));
    assert!(store.borrow().tag_catalog().contains(&other), "the other tag only opens its box");
    key(Key::Escape);
    ui.pump();
    assert!(store.borrow().tag_catalog().contains(&other), "Esc keeps its name");
}

/// 已更新到 2.0.x after an update is said where the player looks: the app opens on 记录, and v1.0.1's toast was over
/// the whole window, not on 黑名单 only.
#[test]
fn a_word_for_the_whole_window_shows_on_the_page_in_view() {
    use slint::Global;
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    let ui = MainUi::new(store, "2.0.0").unwrap();
    ui.window.set_page(0);
    ui.refresh();
    ui.say("已更新到 2.0.0");
    assert_eq!(crate::HistoryData::get(&ui.window).get_notice(), "已更新到 2.0.0", "on 记录");
    ui.window.set_page(3);
    ui.refresh();
    ui.say("已更新到 2.0.1");
    assert_eq!(ui.window.get_settings_notice(), "已更新到 2.0.1", "on 设置");
}

/// A dialog shows the main window through a black wash (72/255 in 浅色, 120/255 in 深色),
/// not a flat grey.
#[test]
fn a_dialog_shows_the_main_window_dimmed_behind_its_card() {
    let (ui, _store) = ui_with_store();
    ui.window.set_page(1);
    ui.refresh();
    // Drawn once at its size and scale 1, then shown as the app shows it.
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    ui.window.show().unwrap();
    for (dark, wash) in [(false, 72.0), (true, 120.0)] {
        ui.window.set_dark(dark);
        let snapshot = ui.window.window().take_snapshot().unwrap();
        let main = crate::shots::Picture {
            width: snapshot.width(),
            height: snapshot.height(),
            rgb: snapshot.as_slice().iter().flat_map(|pixel| [pixel.r, pixel.g, pixel.b]).collect(),
        };
        ui.dialogs.borrow_mut().clear();
        ui.bus.send(UiEvent::List(ListAction::AskClear));
        assert!(ui.pump().is_empty());
        let dialogs = ui.dialogs.borrow();
        let ask = dialogs.last().and_then(|dialog| dialog.downcast_ref::<ConfirmDialog>()).expect("清空黑名单 asks");
        let behind = ask.global::<crate::Modal>().get_behind();
        assert_eq!((behind.size().width, behind.size().height), (900, 560), "the main window as it looks");
        crate::modal::paint(ask, dark);
        let shown = crate::shots::draw(ask, (900.0, 560.0), 1.0).unwrap();
        // Top left, well away from the card: the main window's pixel, darkened by the wash.
        for (x, y) in [(10usize, 10usize), (100, 300), (880, 540)] {
            let at = |picture: &crate::shots::Picture| {
                let i = (y * picture.width as usize + x) * 3;
                [picture.rgb[i], picture.rgb[i + 1], picture.rgb[i + 2]]
            };
            let (under, over) = (at(&main), at(&shown));
            for channel in 0..3 {
                let want = f32::from(under[channel]) * (1.0 - wash / 255.0);
                assert!((f32::from(over[channel]) - want).abs() <= 2.0, "dark {dark} at {x},{y}: {over:?} over {under:?}");
            }
        }
        drop(dialogs);
        ui.window.show().unwrap();
    }
}

/// A click outside the open panel (or 发现新版本) closes it and still does what it
/// was on, so a tab switches at once; on the panel's own pill it only closes it.
#[test]
fn a_click_outside_the_panel_closes_it_and_still_reaches_the_tab() {
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::LogicalPosition;
    let (ui, _store) = ui_with_store();
    ui.window.set_page(1);
    ui.refresh();
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    let window = ui.window.window();
    let click = |x: f32, y: f32| {
        let position = LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    };
    // 记录, the first tab, from 黑名单 with the panel open.
    let tab = (28..300).step_by(4).find(|x| {
        ui.window.set_page(1);
        ui.window.set_panel_open(true);
        click(*x as f32, 42.0);
        ui.window.get_page() == 0
    });
    assert!(tab.is_some(), "the click on 记录 reached the tab");
    assert!(!ui.window.get_panel_open(), "and closed the panel");
    // The 检查 pill: a click opens the panel, the next closes it and leaves it closed.
    ui.window.set_panel_open(false);
    let pill = (500..876).rev().step_by(4).find(|x| {
        click(*x as f32, 42.0);
        ui.window.get_panel_open()
    });
    let pill = pill.expect("the 检查 pill") as f32;
    click(pill, 42.0);
    assert!(!ui.window.get_panel_open(), "the pill closes its own panel");
    // 发现新版本 open: a click on 记录 switches too.
    ui.window.set_has_update(true);
    ui.window.set_page(1);
    ui.window.set_update_open(true);
    click(tab.unwrap() as f32, 42.0);
    assert_eq!(ui.window.get_page(), 0);
    assert!(!ui.window.get_update_open());
}

/// 黑名单 and 嘉宾 are made again on every tab switch; their lists come back where they were scrolled to, as
/// v1.0.1's tabs kept their pages.
#[test]
fn the_lists_keep_their_scroll_when_their_tab_comes_back() {
    use slint::platform::WindowEvent;
    use slint::ComponentHandle;
    crate::shots::init();
    let mut seeded = crate::list::render::seeded("stress");
    let likes = crate::history::tests_seed_likes();
    seeded.likes = (0..6).flat_map(|round| likes.iter().map(move |like| (round, like.clone()))).map(|(round, mut like)| {
        like.name = format!("{}{round}", like.name);
        like
    }).collect();
    let store = Rc::new(RefCell::new(seeded));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    let size = (900.0, 560.0);
    for (page, scroll) in [(1, (|ui: &MainUi| ui.window.global::<crate::ListData>().get_table_scroll()) as fn(&MainUi) -> f32),
        (2, |ui: &MainUi| ui.window.global::<crate::GuestsBridge>().get_scroll())]
    {
        ui.window.set_page(page);
        ui.refresh();
        let top = crate::shots::draw(&ui.window, size, 1.0).unwrap();
        ui.window.show().unwrap();
        ui.window.window().dispatch_event(WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(600.0, 320.0),
            delta_x: 0.0,
            delta_y: -300.0,
        });
        // The pointer leaves, so no row is lit by it.
        ui.window.window().dispatch_event(WindowEvent::PointerExited);
        let scrolled = scroll(&ui);
        assert!(scrolled < 0.0, "page {page} scrolls: {scrolled}");
        let there = crate::shots::draw(&ui.window, size, 1.0).unwrap();
        assert_ne!(there.rgb, top.rgb, "page {page} moved");
        ui.window.set_page(0);
        ui.refresh();
        crate::shots::draw(&ui.window, size, 1.0).unwrap();
        ui.window.set_page(page);
        ui.refresh();
        let back = crate::shots::draw(&ui.window, size, 1.0).unwrap();
        assert_eq!(scroll(&ui), scrolled, "page {page}");
        assert!(back.rgb == there.rgb, "page {page} comes back where it was");
    }
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// 嘉宾's rows: a 昵称 in rose and 最近遇到 in grey, the rest in the text colour.
#[test]
fn guests_show_the_nickname_in_rose_and_when_met_in_grey() {
    crate::shots::init();
    let mut seeded = crate::list::render::seeded("normal");
    seeded.likes = crate::history::tests_seed_likes();
    for like in &mut seeded.likes {
        like.nickname = "小鹿鹿鹿鹿".into();
    }
    let store = Rc::new(RefCell::new(seeded));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    ui.window.set_page(2);
    ui.refresh();
    let picture = crate::shots::draw(&ui.window, (900.0, 560.0), 2.0).unwrap();
    // Pixels at most `near` from `colour`, in the band of x from `left` to `right` of the width, under the header.
    let count = |colour: [u8; 3], left: f32, right: f32| {
        let (w, h) = (picture.width as usize, picture.height as usize);
        (h / 4..h)
            .flat_map(|y| ((w as f32 * left) as usize..(w as f32 * right) as usize).map(move |x| (y * w + x) * 3))
            .filter(|&i| (0..3).all(|c| (picture.rgb[i + c] as i32 - colour[c] as i32).abs() <= 16))
            .count()
    };
    let (rose, text, muted) = ([0xc2, 0x30, 0x6b], [0x17, 0x20, 0x33], [0x5d, 0x6d, 0x82]);
    assert!(count(rose, 0.0, 1.0) > 50, "昵称 in rose");
    assert!(count(muted, 0.82, 0.98) > 50 && count(text, 0.82, 0.98) < 5, "最近遇到 in grey");
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// A question closed is let go (v1.0.1's ConfirmDialog was deleted on close): each kept the main window's picture behind
/// its card, so asking 清空黑名单 again and again grew the app's memory by a picture each time.
#[test]
fn a_question_closed_is_let_go() {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    for _ in 0..5 {
        ui.bus.send(UiEvent::List(ListAction::AskClear));
        assert!(ui.pump().is_empty());
        let asked = ui.dialogs.borrow().last().and_then(|d| d.downcast_ref::<crate::ConfirmDialog>().map(|d| d.as_weak()));
        asked.expect("清空黑名单 asks").upgrade().unwrap().invoke_closed();
    }
    ui.bus.send(UiEvent::List(ListAction::AskClear));
    assert!(ui.pump().is_empty());
    assert_eq!(ui.dialogs.borrow().len(), 1, "only the question open now is kept");
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// The name on the chip is kept the way the next start reads it back: cleaned, at most 64.
#[test]
fn the_players_name_is_saved_cleaned_and_cut_as_the_next_start_reads_it() {
    let (ui, store) = ui_with_store();
    let long: String = "名".repeat(70);
    step(&ui, UiEvent::Shell(ShellAction::RenamePlayer(long)));
    assert_eq!(store.borrow().settings.player_name, "名".repeat(64));
    let root = store.borrow().root.clone();
    let reread = data::store::Store::open(Some(root.clone()), data::store::Clock::default());
    assert_eq!(reread.settings.player_name, store.borrow().settings.player_name, "the same after a restart");
    let _ = std::fs::remove_dir_all(root);
}

/// A 嘉宾 row dragged to another place stays the row picked there: Enter then opens
/// the 嘉宾 dragged, not the one now in its old place.
#[test]
fn a_dragged_guest_row_stays_picked_where_it_was_dropped() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::LogicalPosition;
    let (ui, store) = ui_with_store();
    let mut likes = crate::history::tests_seed_likes();
    likes.push(data::store::Like { name: "一起开黑的朋友".into(), ..likes[1].clone() });
    store.borrow_mut().likes = likes;
    store.borrow_mut().combos.clear();
    ui.window.set_page(crate::shell::Page::Guests as i32);
    ui.refresh();
    let draw = || crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    draw();
    let window = ui.window.window();
    let at = |y: f32| LogicalPosition::new(200.0, y);
    // Where each 嘉宾's row is: a click on it opens 编辑嘉宾 on that 嘉宾.
    let rows: Vec<(f32, usize)> = (0..140)
        .filter_map(|step| {
            let y = step as f32 * 4.0;
            window.dispatch_event(WindowEvent::PointerPressed { position: at(y), button: PointerEventButton::Left });
            window.dispatch_event(WindowEvent::PointerReleased { position: at(y), button: PointerEventButton::Left });
            ui.pump();
            let opened = match ui.about() {
                Some(About::Guest(Some(index))) => Some((y, index)),
                _ => None,
            };
            step_close(&ui);
            draw();
            opened
        })
        .collect();
    let first = |index: usize| rows.iter().find(|(_, i)| *i == index).map(|(y, _)| *y + 8.0).expect("the row");
    let names = |store: &Shared| store.borrow().likes.iter().map(|like| like.name.clone()).collect::<Vec<_>>();
    let before = names(&store);
    // The 嘉宾 on the top 嘉宾 row dragged onto the bottom one.
    let top = rows.iter().map(|(y, i)| (*y, *i)).fold(None, |found: Option<(f32, usize)>, row| match found {
        Some(f) if f.0 <= row.0 => Some(f),
        _ => Some(row),
    });
    let (top_y, top_index) = top.expect("rows");
    let bottom_index = rows.iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
    let dragged = before[top_index].clone();
    window.dispatch_event(WindowEvent::PointerPressed { position: at(top_y + 8.0), button: PointerEventButton::Left });
    for y in (top_y as i32 + 8..=first(bottom_index) as i32).step_by(6) {
        window.dispatch_event(WindowEvent::PointerMoved { position: at(y as f32) });
    }
    window.dispatch_event(WindowEvent::PointerMoved { position: at(first(bottom_index)) });
    window.dispatch_event(WindowEvent::PointerReleased { position: at(first(bottom_index)), button: PointerEventButton::Left });
    ui.pump();
    draw();
    assert_ne!(names(&store), before, "the drag moved the 嘉宾");
    window.dispatch_event(WindowEvent::KeyPressed { text: Key::Return.into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: Key::Return.into() });
    ui.pump();
    let at_now = names(&store).iter().position(|name| *name == dragged).unwrap();
    assert_eq!(ui.about(), Some(About::Guest(Some(at_now))), "Enter opens the 嘉宾 dragged");
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

fn step_close(ui: &MainUi) {
    if ui.about().is_some() {
        step(ui, UiEvent::GuestEdit(crate::guestedit::GuestAction::Close));
    }
}

/// 嘉宾's and 黑名单's search boxes have a × once there are words: a click on it empties
/// the box and the whole list is back.
#[test]
fn the_search_boxes_have_a_clearing_x_once_there_are_words() {
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{Global, LogicalPosition, Model};
    let (ui, store) = ui_with_store();
    store.borrow_mut().likes = crate::history::tests_seed_likes();
    let window = ui.window.window();
    let draw = || crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    // A click along the search box's row, right to left from past its end, until `cleared` says the words went.
    let clear_by_click = |from: i32, to: i32, cleared: &dyn Fn() -> bool| {
        (60..140).step_by(4).any(|y| {
            (from..to).rev().step_by(4).any(|x| {
                let position = LogicalPosition::new(x as f32, y as f32);
                window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
                window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
                ui.pump();
                cleared()
            })
        })
    };

    ui.window.set_page(crate::shell::Page::Guests as i32);
    ui.refresh();
    draw();
    let whole = ui.window.get_guests_rows().row_count();
    ui.window.set_guests_search("星星".into());
    ui.window.global::<crate::GuestsBridge>().invoke_search_edited("星星".into());
    draw();
    assert!(ui.window.get_guests_rows().row_count() < whole, "the search narrows 嘉宾");
    let guests = clear_by_click(0, 300, &|| ui.window.get_guests_search().is_empty());
    assert!(guests, "嘉宾's search has a × that empties it");
    assert_eq!(ui.window.get_guests_rows().row_count(), whole, "and the whole list is back");

    ui.window.set_page(crate::shell::Page::Blacklist as i32);
    ui.refresh();
    draw();
    let data = crate::ListData::get(&ui.window);
    let whole = data.get_rows().row_count();
    data.set_search("示例".into());
    data.invoke_search_edited("示例".into());
    ui.pump();
    draw();
    assert!(data.get_rows().row_count() < whole, "the search narrows 黑名单");
    let list = clear_by_click(200, 580, &|| data.get_search().is_empty());
    assert!(list, "黑名单's search has a × that empties it");
    assert_eq!(data.get_rows().row_count(), whole, "and the whole list is back");
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

/// 黑名单's table by keyboard as in v1.0.1: Tab reaches it, ↑ ↓ light a row (kept in view), Enter opens
/// it and Delete removes it; and its right-click menu has v1.0.1's icons (编辑, 复制名字, 删除).
#[test]
fn the_blacklist_rows_take_the_arrow_keys_and_its_menu_has_icons() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{Global, LogicalPosition, Model};
    crate::shots::init();
    let open = || {
        let store = Rc::new(RefCell::new(crate::list::render::seeded("stress")));
        let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
        ui.window.set_page(crate::shell::Page::Blacklist as i32);
        ui.refresh();
        crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
        (ui, store)
    };
    let press = |ui: &MainUi, key: Key| {
        ui.window.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        ui.pump();
    };
    let index = |ui: &MainUi, row: usize| crate::ListData::get(&ui.window).get_rows().row_data(row).unwrap().index as usize;
    let (ui, store) = (1..30)
        .find_map(|tabs| {
            let (ui, store) = open();
            (0..tabs).for_each(|_| press(&ui, Key::Tab));
            press(&ui, Key::DownArrow);
            press(&ui, Key::Return);
            let first = index(&ui, 0);
            (ui.about() == Some(About::Name(Some(first)))).then_some((ui, store))
        })
        .expect("Tab reaches the table, ↓ lights the first row and Enter opens it");
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    let rows = crate::ListData::get(&ui.window).get_rows().row_count();
    assert!(rows > 12, "seeded rows: {rows}");
    for _ in 0..rows + 2 {
        press(&ui, Key::DownArrow);
    }
    assert!(crate::ListData::get(&ui.window).get_table_scroll() < 0.0, "the last row lit is scrolled into view");
    press(&ui, Key::Return);
    assert_eq!(ui.about(), Some(About::Name(Some(index(&ui, rows - 1)))), "↓ stops on the last row");
    step(&ui, UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    for _ in 0..rows + 2 {
        press(&ui, Key::UpArrow);
    }
    assert_eq!(crate::ListData::get(&ui.window).get_table_scroll(), 0.0, "back at the top");
    press(&ui, Key::DownArrow);
    let second = store.borrow().entries[index(&ui, 1)].name.clone();
    press(&ui, Key::Delete);
    assert!(!store.borrow().entries.iter().any(|entry| entry.name == second), "Delete removes the row lit");
    let _ = std::fs::remove_dir_all(&store.borrow().root);

    // The row menu: 编辑's words start after its icon.
    let (ui, store) = open();
    let window = ui.window.window();
    let (x, y) = (420.0, 215.0);
    let position = LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Right });
    window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Right });
    ui.pump();
    let picture = crate::shots::draw_window(&crate::shots::newest(), 900, 560);
    if let Some(dir) = std::env::var_os("BLACKLIST_MENU_SHOT") {
        let _ = crate::shots::save(&std::path::Path::new(&dir).join("blacklist-row-menu.png"), &picture);
    }
    let pixel = |px: u32, py: u32| {
        let at = ((py * picture.width + px) * 3) as usize;
        (picture.rgb[at], picture.rgb[at + 1], picture.rgb[at + 2])
    };
    // The 编辑 line: 32 px from the card's top padding; its words' right end.
    let card_bg = pixel(x as u32 + 60, y as u32 + 4);
    let line = (y as u32 + 8..y as u32 + 40).collect::<Vec<_>>();
    let right = (x as u32..x as u32 + 120)
        .filter(|px| line.iter().any(|py| pixel(*px, *py) != card_bg))
        .max()
        .expect("the menu is drawn");
    assert!(right >= x as u32 + 50, "编辑 ends {} px in: its icon goes first", right - x as u32);
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

/// The page tabs, the status pill, the name chip and 有更新: Tab reaches each
/// header control and Space or Enter presses it, with a ring only when the keyboard brought the focus; Esc on the
/// panel puts the focus back on its pill.
#[test]
fn the_header_is_reached_by_the_tab_key() {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::LogicalPosition;
    crate::shots::init();
    let open = || {
        let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
        let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
        let release = data::update::Release { version: "2.0.1".into(), ..Default::default() };
        ui.set_update(crate::ui_app::UpdateShown { offered: Some(release), ..Default::default() });
        crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
        (ui, store)
    };
    let press = |ui: &MainUi, key: &str| {
        ui.window.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        ui.pump();
    };
    let tab: slint::SharedString = Key::Tab.into();
    let tab = tab.to_string();
    // The light theme's accent-line, the ring's color, counted along the header.
    let ringed = |ui: &MainUi| {
        let picture = crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
        (20..64u32)
            .flat_map(|y| (0..900u32).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let at = ((y * picture.width + x) * 3) as usize;
                picture.rgb[at..at + 3].iter().zip([0x2c, 0x6c, 0xb3]).all(|(a, b)| a.abs_diff(b) <= 12)
            })
            .count()
    };
    // Tabs pressed until Space does what is wanted.
    let reach = |did: &dyn Fn(&MainUi) -> bool| {
        (1..40).find(|&tabs| {
            let (ui, _) = open();
            (0..tabs).for_each(|_| press(&ui, &tab));
            press(&ui, " ");
            did(&ui)
        })
    };
    let blacklist = reach(&|ui| ui.window.get_page() == crate::shell::Page::Blacklist as i32).expect("Tab reaches the 黑名单 tab");
    let (ui, _) = open();
    (0..blacklist).for_each(|_| press(&ui, &tab));
    if let Some(path) = std::env::var_os("HEADER_RING_SHOT") {
        crate::shots::save(std::path::Path::new(&path), &crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap()).unwrap();
    }
    assert!(ringed(&ui) >= 60, "a tab the keyboard is on has its ring: {} ring pixels", ringed(&ui));
    let return_key: slint::SharedString = Key::Return.into();
    press(&ui, &return_key);
    assert_eq!(ui.window.get_page(), crate::shell::Page::Blacklist as i32, "Enter presses it too");

    let (ui, _) = open();
    let plain = ringed(&ui);
    ui.window.window().dispatch_event(WindowEvent::PointerPressed { position: LogicalPosition::new(150.0, 42.0), button: PointerEventButton::Left });
    ui.window.window().dispatch_event(WindowEvent::PointerReleased { position: LogicalPosition::new(150.0, 42.0), button: PointerEventButton::Left });
    ui.window.window().dispatch_event(WindowEvent::PointerExited);
    ui.pump();
    assert_eq!(ui.window.get_page(), crate::shell::Page::Blacklist as i32);
    assert_eq!(ringed(&ui), plain, "a click leaves no ring");

    let pill = reach(&|ui| ui.window.get_panel_open()).expect("Tab reaches the status pill");
    let (ui, _) = open();
    (0..pill).for_each(|_| press(&ui, &tab));
    press(&ui, " ");
    let escape: slint::SharedString = Key::Escape.into();
    press(&ui, &escape);
    assert!(!ui.window.get_panel_open(), "Esc closes the panel");
    press(&ui, " ");
    assert!(ui.window.get_panel_open(), "the focus went back to the pill: Space opens it again");

    let update = reach(&|ui| ui.window.get_update_open()).expect("Tab reaches 有更新");
    assert!(update < pill, "有更新 comes before the pill, as it stands left of it");

    let renamed = (1..40).find(|&tabs| {
        let (ui, store) = open();
        (0..tabs).for_each(|_| press(&ui, &tab));
        press(&ui, &return_key);
        press(&ui, "新");
        press(&ui, &return_key);
        let named = store.borrow().settings.player_name == "新";
        named
    });
    assert!(renamed.is_some_and(|tabs| tabs > pill), "Tab reaches the player's name: Enter opens its box");
}

/// The player's name is kept cleaned and at most 64 characters, the
/// way the next start reads it back.
#[test]
fn the_players_name_is_cleaned_and_cut_to_64() {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    ui.window.invoke_player_renamed("  心动小鹿…  ".into());
    ui.pump();
    assert_eq!(store.borrow().settings.player_name, "心动小鹿", "a trailing … is no part of the name");
    assert_eq!(ui.window.get_player_name(), "心动小鹿");
    let long = "鹿".repeat(80);
    ui.window.invoke_player_renamed(long.as_str().into());
    ui.pump();
    assert_eq!(store.borrow().settings.player_name.chars().count(), 64);
    assert_eq!(ui.window.invoke_name_cut(long.as_str().into()).chars().count(), 64, "the box takes 64 at most");
    // Read back at the next start, it is the same name.
    let saved = store.borrow().settings.player_name.clone();
    let again = data::store::Store::open(Some(store.borrow().root.clone()), data::store::Clock::default());
    assert_eq!(again.settings.player_name, saved);
}

#[test]
fn settings_is_worked_by_the_keyboard() {
    use crate::settings::Action;
    use slint::platform::{Key, WindowEvent};
    crate::shots::init();
    let open = || {
        let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
        let ui = MainUi::new(store, "1.2.0").unwrap();
        ui.window.set_page(crate::shell::Page::Settings as i32);
        crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
        ui.pump();
        ui
    };
    let named = |key: Key| slint::SharedString::from(key).to_string();
    let press = |ui: &MainUi, key: &str| -> Vec<UiEvent> {
        ui.window.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        ui.pump()
    };
    let (tab, down, enter) = (named(Key::Tab), named(Key::DownArrow), named(Key::Return));
    let picture = |ui: &MainUi| crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    // Pixels that differ between two pictures in the section's part of the page (right of the catalog).
    let changed = |a: &crate::shots::Picture, b: &crate::shots::Picture| {
        (60..560u32).flat_map(|y| (228..900u32).map(move |x| (x, y))).filter(|(x, y)| {
            let at = ((y * a.width + x) * 3) as usize;
            a.rgb[at..at + 3] != b.rgb[at..at + 3]
        }).count()
    };
    // The catalog is a stop of the Tab key: ↓ there goes on to 帮助, as a click on it would.
    let tabs = (1..40)
        .find(|&tabs| {
            let ui = open();
            (0..tabs).for_each(|_| { press(&ui, &tab); });
            press(&ui, &down);
            ui.window.get_settings_section() == "help"
        })
        .expect("Tab reaches 设置's catalog and ↓ moves along it");
    let ui = open();
    (0..tabs).for_each(|_| { press(&ui, &tab); });
    press(&ui, &down);
    let before = picture(&ui);
    // Enter goes on to the section's first control, with its ring: 环境测试's 开始.
    press(&ui, &enter);
    let ringed = picture(&ui);
    assert!(changed(&before, &ringed) >= 60, "Enter in the catalog rings 开始: {} pixels", changed(&before, &ringed));
    assert!(!press(&ui, &enter).contains(&UiEvent::Settings(Action::RunEnvironmentTest)), "Enter does not press a 设置 button");
    assert!(press(&ui, " ").contains(&UiEvent::Settings(Action::RunEnvironmentTest)), "Space presses it");
    // Tab goes on to the next button, 导出.
    press(&ui, &tab);
    assert!(press(&ui, " ").contains(&UiEvent::Settings(Action::ExportLogs)), "Tab goes on to 导出");

    // 常规: Enter goes on to its first dropdown, and ↓ there takes the next choice, as the list would.
    let ui = open();
    (0..tabs).for_each(|_| { press(&ui, &tab); });
    let before = picture(&ui);
    press(&ui, &enter);
    if let Some(path) = std::env::var_os("SETTINGS_RING_SHOT") {
        crate::shots::save(std::path::Path::new(&path), &picture(&ui)).unwrap();
    }
    assert!(changed(&before, &picture(&ui)) >= 40, "the dropdown has its ring");
    // ↓, or ↑ where its choice is already the last: it steps, with no list, and stops at the ends.
    let up = named(Key::UpArrow);
    let first = {
        use slint::Model;
        let rows = ui.window.get_settings_general_rows();
        rows.iter().find(|row| row.lead).expect("a lead row").key.to_string()
    };
    // On Windows the first is 开机启动, which shows what Windows' Run entry says: only the app's runner changes that
    // (ui_wiring::autostart), not these pages alone, so there the keys are tried on the next dropdown, 关闭窗口时.
    let lead = if first == crate::settings::rows::AUTOSTART {
        press(&ui, &tab);
        crate::settings::rows::CLOSE_MODE.to_string()
    } else {
        first
    };
    let shown = |ui: &MainUi| {
        use slint::Model;
        let rows = ui.window.get_settings_general_rows();
        let row = rows.iter().find(|row| row.key == lead.as_str()).expect("the dropdown the keys are on");
        (row.key.to_string(), row.value.to_string())
    };
    let (lead, was) = shown(&ui);
    let (mut toward, mut back) = (&down, &up);
    press(&ui, toward);
    if shown(&ui).1 == was {
        (toward, back) = (&up, &down);
        press(&ui, toward);
    }
    let went = shown(&ui).1;
    assert_ne!(went, was, "↓ or ↑ on the {lead} dropdown takes the next choice");
    press(&ui, toward);
    assert_eq!(shown(&ui).1, went, "it stops at the end of its choices");
    // Its row changed under it, and the keys are still on it: Space opens its list; the other arrow and Enter
    // there take the choice it had.
    press(&ui, " ");
    press(&ui, back);
    press(&ui, &enter);
    assert_eq!(shown(&ui).1, was, "Enter in the open list takes the row the keys are on");
}

/// A file another program holds: a folder in its place, which no write replaces.
fn hold(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
    std::fs::create_dir_all(path.join("held")).unwrap();
}

#[test]
fn a_name_that_cannot_be_saved_stays_on_screen_and_the_player_is_told() {
    use crate::dialogs::DialogAction as D;
    let (ui, store) = ui_with_store();
    store.borrow().save_entries().unwrap();
    hold(&store.borrow().blacklist_path());
    ui.window.set_page(crate::shell::Page::Settings as i32);
    step(&ui, UiEvent::List(ListAction::Add { tag: String::new() }));
    step(&ui, UiEvent::Dialog(D::SaveName { name: "新来的路人".into(), tags: Vec::new(), detail: String::new() }));
    assert!(store.borrow().contains_name("新来的路人"));
    assert_eq!(ui.window.get_settings_notice(), "已加入黑名单「新来的路人」", "not said at once: it may be held for a moment");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    ui.pump();
    assert_eq!(ui.window.get_settings_notice(), "没存上，稍后会再试");
    let notes = ui.notes();
    assert!(notes.iter().any(|note| note.contains("Not saved: blacklist.json")), "{notes:?}");
    assert!(!notes.iter().any(|note| note.contains("新来的路人")), "no name in the log");
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_reset_that_fails_says_so_and_never_reaches_the_runner() {
    let (ui, store) = ui_with_store();
    store.borrow().save_entries().unwrap();
    let before = store.borrow().entries.clone();
    hold(&store.borrow().settings_path());
    let left = step(&ui, UiEvent::Settings(crate::settings::Action::Reset));
    assert!(left.is_empty(), "开机启动 and the rest stay as they are: {left:?}");
    assert_eq!(ui.window.get_settings_notice(), "清空失败，数据都还在，再试一次");
    assert_eq!(store.borrow().entries, before);
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

/// 移到黑名单: the 黑名单 is written first, so the name is never on neither list on disk.
#[test]
fn a_guest_moved_over_stays_a_guest_on_disk_until_the_list_holds_the_name() {
    let (ui, store) = ui_with_store();
    store.borrow_mut().add_like("心动小鹿", "", "", &Default::default()).unwrap();
    store.borrow().save_entries().unwrap();
    let root = store.borrow().root.clone();
    hold(&store.borrow().blacklist_path());
    let save = NameSave { name: "心动小鹿".into(), tags: Vec::new(), detail: String::new(), edit: None };
    step(&ui, UiEvent::SaveMoved(save));
    assert!(store.borrow().contains_name("心动小鹿") && store.borrow().like_index("心动小鹿").is_none());
    let likes = std::fs::read_to_string(root.join("likes.json")).unwrap();
    assert!(likes.contains("心动小鹿"));
    let _ = std::fs::remove_dir_all(root);
}

/// Every "are you sure" in its 400 px card (352 px of room): no line too long, so none wraps and leaves a word alone.
#[test]
fn every_question_breaks_after_a_sentence() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = data::store::Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default());
    // The longest 标签 there is, and a long 嘉宾 name.
    let tag = "一二三四五六七八九十甲乙";
    store.add("示例坏人", "", &[tag.to_string()]).unwrap();
    store.add_like("心动小鹿和她的十二个好朋友", "", "", &data::store::sounds::Scenes::any()).unwrap();
    let save = NameSave { name: "心动小鹿和她的十二个好朋友".into(), tags: Vec::new(), detail: String::new(), edit: None };
    let all = [
        Yes::ClearList, Yes::RemoveTag(tag.into()), Yes::RemoveTag("没有人用的一个长标签".into()), Yes::ClearRecords,
        Yes::ClearGuests, Yes::Reset, Yes::FullMode, Yes::MoveToList(save),
    ];
    for yes in all {
        let shown = crate::dialogs::models::ask_lines(&question(&store, &yes));
        for line in shown.lines() {
            assert!(crate::dialogs::models::text_width(line, 14.0) <= 345.0 && line.chars().count() > 5, "{shown}");
        }
    }
}
