//! Pictures of the gaps fixed on this branch, saved under $GAP_PROOF when it is set (nothing is saved otherwise).
//! Each is drawn by the same software renderer as the other shots.

use super::*;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{Global, LogicalPosition};

fn store() -> Shared {
    crate::shots::init();
    Rc::new(RefCell::new(crate::list::render::seeded("normal")))
}

fn save(name: &str, picture: &crate::shots::Picture) {
    if let Some(dir) = std::env::var_os("GAP_PROOF") {
        crate::shots::save(&std::path::PathBuf::from(dir).join(name), picture).unwrap();
    }
}

fn step(ui: &MainUi, event: UiEvent) {
    ui.bus.send(event);
    ui.pump();
}

#[test]
fn gap_proof_pictures() {
    use crate::guestedit::SceneAction as S;
    // 有更新 in the header, and 发现新版本 open under it (gaps 1, 2).
    let ui = MainUi::new(store(), "2.0.0").unwrap();
    let release = data::update::Release { version: "2.0.1".into(), notes: vec!["修好了几处问题".into()], ..Default::default() };
    ui.set_update(UpdateShown { offered: Some(release), ..Default::default() });
    save("01_update_button.png", &crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap());
    ui.window.set_update_open(true);
    save("02_update_offer.png", &crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap());

    // The 检查 panel with a hotkey an earlier version took (gap 17).
    let shared = store();
    {
        let settings = &mut shared.borrow_mut().settings;
        settings.dropped_hotkey = "Shift+Q".into();
        settings.hotkey = "Alt+1".into();
    }
    let ui = MainUi::new(shared, "2.0.0").unwrap();
    ui.window.set_panel_open(true);
    save("17_dropped_hotkey_note.png", &crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap());

    // 设置's toast (gap 23).
    let ui = MainUi::new(store(), "2.0.0").unwrap();
    ui.window.set_page(3);
    ui.refresh();
    ui.say_settings("开机启动没设置成功，再试一次");
    save("23_settings_toast.png", &crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap());

    // 记录: × on the time under the pointer (gap 21).
    let shared = store();
    {
        let mut seeded = shared.borrow_mut();
        let first = seeded.scans[0].clone();
        let at = chrono::DateTime::parse_from_rfc3339(&first.at).unwrap();
        for minutes in 1..4 {
            let at = (at - chrono::Duration::minutes(minutes * 5)).format("%Y-%m-%dT%H:%M:%S%:z").to_string();
            seeded.scans.push(data::store::scans::Scan { at, ..first.clone() });
        }
    }
    let ui = MainUi::new(shared, "2.0.0").unwrap();
    ui.window.set_page(0);
    ui.refresh();
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    let data = crate::HistoryData::get(&ui.window);
    let window = ui.window.window();
    let picked = data.get_picked();
    let time = (60..400).rev().step_by(6).find(|y| {
        let position = LogicalPosition::new(70.0, *y as f32);
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
        ui.pump();
        data.get_picked() != picked
    });
    let y = time.expect("a time row") as f32;
    window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(70.0, y) });
    save("21_record_cross.png", &crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap());

    // A column's edge dragged wider (gap 15).
    let ui = MainUi::new(store(), "2.0.0").unwrap();
    ui.window.set_page(1);
    ui.refresh();
    crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap();
    let list = crate::ListData::get(&ui.window);
    list.invoke_column_resized(2, 320.0);
    list.invoke_column_resize_done();
    ui.pump();
    save("15_column_wider.png", &crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap());

    // F2 on a 标签: renamed in place (gap 20).
    let window = ui.window.window();
    let found = (60..300).step_by(4).find(|y| {
        let position = LogicalPosition::new(60.0, *y as f32);
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
        list.get_picked_tag() == 1
    });
    assert!(found.is_some());
    window.dispatch_event(WindowEvent::KeyPressed { text: slint::platform::Key::F2.into() });
    save("20_tag_f2.png", &crate::shots::draw(&ui.window, (900.0, 560.0), 1.0).unwrap());

    // 场景管理's hotkey box: waiting, and a key 检查 has refused (gap 4's 快捷键).
    let ui = MainUi::new(store(), "2.0.0").unwrap();
    step(&ui, UiEvent::Guests(crate::guests::GuestAction::ManageScenes));
    step(&ui, UiEvent::Scenes(S::BeginHotkey));
    step(&ui, UiEvent::Scenes(S::HotkeyKey { text: "q".into(), ctrl: false, alt: false, shift: false, win: false }));
    {
        let current = ui.current.borrow();
        let dialog = current.as_ref().and_then(|o| o.dialog::<crate::SceneManagerDialog>()).unwrap();
        save("04_scene_hotkey_box.png", &crate::shots::draw(dialog, (900.0, 560.0), 1.0).unwrap());
    }

    // A dialog in 深色 (gap 18), and mid-shake after a click outside with something typed (gap 11).
    let shared = store();
    shared.borrow_mut().settings.appearance = Appearance::Dark;
    let ui = MainUi::new(shared, "2.0.0").unwrap();
    step(&ui, UiEvent::List(crate::list::ListAction::Add { tag: String::new() }));
    let current = ui.current.borrow();
    let dialog = current.as_ref().and_then(|o| o.dialog::<crate::AddNameDialog>()).unwrap();
    save("18_dialog_dark.png", &crate::shots::draw(dialog, (900.0, 560.0), 1.0).unwrap());
    crate::Modal::get(dialog).set_nudge(8.0);
    save("11_dialog_shake_frame.png", &crate::shots::draw(dialog, (900.0, 560.0), 1.0).unwrap());
    drop(current);

    // 环境测试's card, running (gap 8).
    let ui = MainUi::new(store(), "2.0.0").unwrap();
    let mut model = crate::settings::setup::SetupModel { state: crate::settings::setup::State::Running, ..Default::default() };
    model.value = 0.4;
    model.target = 0.4;
    ui.show_setup(&model);
    let setup = ui.setup.borrow();
    if let Some((card, _)) = setup.as_ref() {
        save("08_setup_card.png", &crate::shots::draw(card, (900.0, 560.0), 1.0).unwrap());
    }
}
