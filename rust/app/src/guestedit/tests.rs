//! The dialogs' tests: ScenePane's rules against what the Python pane does (golden/pane.txt, written by
//! golden/pane.py), every dialog drawn, each fitting 672 px of usable height (1080p at 150 %) with its buttons in
//! view (tests/test_dialog_fit.py), and the actions each sends.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use slint::{LogicalSize, Model, ModelRc, VecModel};

use super::dialogs::{self, GuestFields, ManagerState, Person};
use super::pane::Pane;
use super::render::{save, Renderer};
use super::{poster, ComboAction, GuestAction, Scenes, RANDOM, SAME_COMBO, SCENES, TOO_FEW_PICKED};
use crate::GuestSceneItem;

/// tests/test_dialog_fit.py: the usable height of a 1080p screen at 150 %.
const USABLE: f32 = 672.0;
/// The gray margin the renderer leaves round the card (its shadow's room).
const MARGIN: f32 = 22.0;

fn split(field: &str) -> Vec<String> {
    field.split(',').filter(|key| !key.is_empty()).map(str::to_string).collect()
}

#[test]
fn pane_matches_python() {
    let golden = include_str!("golden/pane.txt");
    let mut count = 0;
    for line in golden.lines() {
        let f: Vec<&str> = line.split('|').collect();
        let mut pane = Pane::new(Scenes { keys: split(f[0]), random: f[1] == "true" });
        assert_eq!(pane.selected, f[3], "{line}");
        for step in split(f[2]) {
            match step.strip_prefix("tick:") {
                Some(key) => pane.tick(key),
                None => pane.toggle_play(),
            }
        }
        let ticked: Vec<String> = std::iter::once(RANDOM.0)
            .chain(SCENES.iter().map(|(key, _, _)| *key))
            .filter(|key| pane.ticked(key))
            .map(str::to_string)
            .collect();
        let value = pane.value();
        assert_eq!(pane.playing(), f[4] == "true", "{line}");
        assert_eq!(ticked, split(f[5]), "{line}");
        assert_eq!(value, Scenes { keys: split(f[6]), random: f[7] == "true" }, "{line}");
        assert_eq!(pane.has_changes(), f[8] == "true", "{line}");
        count += 1;
    }
    assert_eq!(count, 55);
}

#[test]
fn every_poster_loads() {
    for (key, _, _) in SCENES {
        assert!(poster::poster(key).size().width > 0, "{key}");
    }
    // One this version does not have shows 经典's.
    assert_eq!(poster::poster("gone").size(), poster::poster("classic").size());
}

#[test]
fn combo_lists_its_own_first() {
    let likes: Vec<Person> = [("心动星星", "心动星星"), ("心动小鹿", "小鹿"), ("一起开黑的朋友", "一起开黑的朋友")]
        .iter()
        .map(|(name, shown)| Person { name: name.to_string(), shown: shown.to_string() })
        .collect();
    let names = vec!["心动星星".to_string(), "示例坏人".to_string()];
    let rows = dialogs::combo_people(&likes, &names);
    let said: Vec<(&str, bool, bool)> = rows.iter().map(|(n, item)| (n.as_str(), item.ticked, item.gone)).collect();
    assert_eq!(said, [("心动星星", true, false), ("示例坏人", true, true), ("一起开黑的朋友", false, false), ("心动小鹿", false, false)]);
}

/// 场景管理's 音量 let go goes out with the 场景 it was on (the caller saves it and fills the dialog again).
#[test]
fn scene_manager_volume_goes_out_with_the_shown_scene() {
    crate::shots::init();
    let state = ManagerState { shown: "classic".into(), ..ManagerState::default() };
    let sent = Rc::new(RefCell::new(Vec::new()));
    let said = sent.clone();
    let ui = dialogs::scene_manager(&state, move |action| said.borrow_mut().push(action)).unwrap();
    ui.invoke_picked("ice".into());
    ui.invoke_volume_set(55);
    assert!(sent.borrow().contains(&super::SceneAction::Volume("ice".into(), 55)));
}

/// 场景管理 by keyboard, as v1.0.1's (QSlider and the 配乐 radios take Tab): on 音量 ← → ↑ ↓ move it by 5, PageUp/
/// PageDown by 10, Home/End to 0/100, each said at once; on 配乐 ↑ ↓ choose the row above or below, and stop at the ends.
#[test]
fn scene_manager_volume_and_songs_take_the_keys() {
    use slint::platform::{Key, WindowEvent};
    use slint::ComponentHandle;
    crate::shots::init();
    let state = ManagerState {
        shown: "ice".into(),
        has_default: true,
        default: "默认 0:05".into(),
        songs: vec!["甲.mp3 0:03".into(), "乙.mp3 0:04".into()],
        volume: 50,
        ..ManagerState::default()
    };
    let open = || {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let said = sent.clone();
        let ui = dialogs::scene_manager(&state, move |action| said.borrow_mut().push(action)).unwrap();
        crate::shots::draw(&ui, (760.0, 640.0), 1.0).unwrap();
        (ui, sent)
    };
    let press = |ui: &crate::SceneManagerDialog, key: Key| {
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    };
    use super::SceneAction as S;
    // 音量: Tab until ← says 45.
    let found = (1..30).find_map(|tabs| {
        let (ui, sent) = open();
        (0..tabs).for_each(|_| press(&ui, Key::Tab));
        press(&ui, Key::LeftArrow);
        let hit = sent.borrow().contains(&S::Volume("ice".into(), 45));
        hit.then_some((ui, sent, tabs))
    });
    let (ui, sent, tabs) = found.expect("Tab reaches 音量, and ← turns it down by 5");
    assert_eq!(ui.get_volume(), 45);
    for (key, volume) in [(Key::UpArrow, 50), (Key::RightArrow, 55), (Key::PageUp, 65), (Key::PageDown, 55), (Key::End, 100), (Key::RightArrow, 100), (Key::Home, 0), (Key::DownArrow, 0)] {
        sent.borrow_mut().clear();
        press(&ui, key);
        assert_eq!(ui.get_volume(), volume, "{key:?}");
        // Said at once, and only when it moved (QSlider.valueChanged).
        let moved = !matches!((key, volume), (Key::RightArrow, 100) | (Key::DownArrow, 0));
        let said: &[S] = if moved { &[S::Volume("ice".into(), volume)] } else { &[] };
        assert_eq!(*sent.borrow(), said, "{key:?}");
    }
    // 配乐: on from 音量 until ↓ chooses the next row.
    let songs = (1..30).find_map(|more| {
        let (ui, sent) = open();
        (0..tabs + more).for_each(|_| press(&ui, Key::Tab));
        press(&ui, Key::DownArrow);
        let hit = sent.borrow().contains(&S::ChooseSong(1));
        hit.then_some((ui, sent))
    });
    let (ui, sent) = songs.expect("Tab reaches the 配乐 rows, and ↓ chooses the one under 默认");
    sent.borrow_mut().clear();
    press(&ui, Key::UpArrow);
    assert!(sent.borrow().is_empty(), "↑ on 默认 stays: {:?}", sent.borrow());
    dialogs::fill_manager(&ui, &ManagerState { chosen_song: 2, ..state.clone() });
    press(&ui, Key::DownArrow);
    assert!(sent.borrow().is_empty(), "↓ on the last stays: {:?}", sent.borrow());
    press(&ui, Key::UpArrow);
    assert_eq!(*sent.borrow(), [S::ChooseSong(1)]);
    // Without 配乐 there is no 音量 to turn.
    let (ui, sent) = open();
    dialogs::fill_manager(&ui, &ManagerState { has_default: false, songs: Vec::new(), ..state.clone() });
    (0..tabs).for_each(|_| press(&ui, Key::Tab));
    press(&ui, Key::LeftArrow);
    assert!(!sent.borrow().iter().any(|a| matches!(a, S::Volume(..))), "{:?}", sent.borrow());
}

fn sixteen(rows: ModelRc<GuestSceneItem>) -> ModelRc<GuestSceneItem> {
    let mut items: Vec<GuestSceneItem> = rows.iter().collect();
    let more: Vec<GuestSceneItem> = items.iter().take(16 + 1 - items.len()).cloned().collect();
    items.extend(more.into_iter().map(|item| GuestSceneItem { key: format!("{}2", item.key).into(), ..item }));
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn people() -> Vec<Person> {
    ["心动星星", "心动小鹿", "一起开黑的朋友"].iter().map(|name| Person { name: name.to_string(), shown: name.to_string() }).collect()
}

/// Every dialog drawn at its own size, scale 1.5; each fits USABLE with its buttons in view, and the 嘉宾 and 组合
/// dialogs keep their height as scenes are added (the list scrolls), while 场景管理 grows with each and holds 16.
/// GUESTEDIT_SHOTS=<dir> keeps the pictures there (rust/app/shots/guestedit for the side-by-side ones).
#[test]
fn dialogs_draw_and_fit() {
    let renderer = Renderer::new().unwrap();
    let dir = std::env::var_os("GUESTEDIT_SHOTS").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("guestedit-shots"));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let fits = |name: &str, height: f32, bottom: f32| {
        assert!(height - 2.0 * MARGIN <= USABLE, "{name}: card {height} tall");
        assert!(bottom <= height - MARGIN + 0.5, "{name}: buttons at {bottom}, window {height}");
    };
    let draw = |name: &str, size: &dyn Fn() -> (f32, f32), handle: &dyn Fn(LogicalSize) -> Result<(), Box<dyn std::error::Error>>| {
        let (w, h) = size();
        handle(LogicalSize::new(w, h)).unwrap();
        println!("{name}: {w} x {h}");
    };
    for (name, editing, me) in [("添加嘉宾", false, false), ("编辑嘉宾", true, false), ("我的场景", true, true)] {
        let fields = GuestFields {
            name: if editing { "心动小鹿".into() } else { String::new() },
            nickname: if editing && !me { "小鹿".into() } else { String::new() },
            reason: if editing && !me { "声音好听".into() } else { String::new() },
            scenes: if editing { Scenes::of(&["stars"]) } else { Scenes::default() },
            editing,
            me,
            ..GuestFields::default()
        };
        let s = seen.clone();
        let ui = dialogs::guest(fields, move |action| s.borrow_mut().push(format!("{action:?}"))).unwrap();
        let size = || (ui.get_natural_width(), ui.get_natural_height());
        draw(name, &size, &|logical| {
            let (pixels, physical) = renderer.draw(&ui, logical)?;
            save(&dir.join(format!("rust-{name}.png")), &pixels, physical)
        });
        fits(name, ui.get_natural_height(), ui.get_buttons_bottom());
        let before = ui.get_natural_height();
        ui.set_scenes(sixteen(ui.get_scenes()));
        assert_eq!(ui.get_natural_height(), before, "{name}: a scene added scrolls the list");
    }
    for (name, editing) in [("添加组合", false), ("编辑组合", true)] {
        let names = ["心动小鹿".to_string(), "心动星星".to_string()];
        let combo = editing.then(|| (&names[..], Scenes::of(&["angel"])));
        let ui = dialogs::combo(&people(), combo, |_| {}).unwrap();
        let size = || (ui.get_natural_width(), ui.get_natural_height());
        draw(name, &size, &|logical| {
            let (pixels, physical) = renderer.draw(&ui, logical)?;
            save(&dir.join(format!("rust-{name}.png")), &pixels, physical)
        });
        fits(name, ui.get_natural_height(), ui.get_buttons_bottom());
        let before = ui.get_natural_height();
        ui.set_scenes(sixteen(ui.get_scenes()));
        assert_eq!(ui.get_natural_height(), before, "{name}: a scene added scrolls the list");
    }
    // 场景管理 at its tallest (test_scene_manager_with_three_songs_fits_a_short_screen_without_scrolling): 默认 and
    // three songs, a note of two lines under the hotkey; drawn as it usually opens, with 默认 alone.
    let mut state = ManagerState {
        shown: "classic".into(),
        hotkey_scene: "classic".into(),
        hotkey: "Alt+F12".into(),
        own: vec!["fluffy".into()],
        ..ManagerState::default()
    };
    let ui = dialogs::scene_manager(&state, |_| {}).unwrap();
    let size = || (ui.get_natural_width(), ui.get_natural_height());
    draw("场景管理", &size, &|logical| {
        let (pixels, physical) = renderer.draw(&ui, logical)?;
        save(&dir.join("rust-场景管理.png"), &pixels, physical)
    });
    state.songs = vec!["一个名字很长很长很长很长很长很长的心动音乐.mp3".into(), "小星星.wav".into(), "心动音乐.mp3".into()];
    let ui = dialogs::scene_manager(&state, |_| {}).unwrap();
    ui.set_note("场景快捷键 Ctrl+Shift+F12 已不能用，换成了 Alt+F12".into());
    assert!(ui.get_natural_height() - 2.0 * MARGIN <= USABLE - 8.0, "场景管理: card {}", ui.get_natural_height());
    fits("场景管理", ui.get_natural_height(), ui.get_buttons_bottom());
    // A song's long name ends in …: the dialog is no wider for it, so its ▶ and ✕ stay in view (ui_effects._SoundName).
    let wide = ui.get_natural_width();
    state.songs[0] = "一个名字很长很长很长很长很长很长很长很长很长很长很长很长很长很长很长很长很长很长的心动音乐.mp3".into();
    let longer = dialogs::scene_manager(&state, |_| {}).unwrap();
    assert_eq!(longer.get_natural_width(), wide, "场景管理 widened for a long song name");
    let size = || (longer.get_natural_width(), longer.get_natural_height());
    draw("场景管理 long song", &size, &|logical| {
        let (pixels, physical) = renderer.draw(&longer, logical)?;
        // Nothing of the name runs past the card into the dimming round it.
        let scale = physical.width as f32 / logical.width;
        let (width, from) = (physical.width as usize, ((logical.width - MARGIN + 4.0) * scale) as usize);
        let mut short = state.clone();
        short.songs[0] = "短.mp3".into();
        let (plain, _) = renderer.draw(&dialogs::scene_manager(&short, |_| {}).unwrap(), logical)?;
        let spilled = (0..physical.height as usize).any(|y| (from..width).any(|x| pixels[y * width + x] != plain[y * width + x]));
        assert!(!spilled, "a long song name runs out of 场景管理");
        save(&dir.join("rust-场景管理-long-song.png"), &pixels, physical)
    });
    // Its left keeps every scene in view: each one added makes it taller.
    let before = ui.get_natural_height();
    ui.set_scenes(sixteen(ui.get_scenes()));
    assert!(ui.get_natural_height() > before, "场景管理 keeps every scene in view");
}

/// test_the_combo_dialogs_fit_a_short_screen_however_many_guests: 60 嘉宾 scroll in their box, with
/// 至少选两位嘉宾 under it, and the dialog keeps its height.
#[test]
fn combo_dialog_keeps_its_height_however_many_guests() {
    let _renderer = Renderer::new().unwrap();
    let mut heights = Vec::new();
    for count in [0, 2, 20, 60] {
        let likes: Vec<Person> = (0..count)
            .map(|index| Person { name: format!("心动小鹿的好朋友{index:04}"), shown: format!("心动小鹿的好朋友{index:04}") })
            .collect();
        let ui = dialogs::combo(&likes, None, |_| {}).unwrap();
        ui.set_people_error("至少选两位嘉宾".into());
        assert!(ui.get_natural_height() - 2.0 * MARGIN <= USABLE, "{count}: {}", ui.get_natural_height());
        heights.push(ui.get_natural_height());
    }
    assert!(heights.iter().all(|height| *height == heights[0]), "{heights:?}");
}

/// ui_kit.Modal keeps the card at its own size in the middle of the window it lies over (the main window's client
/// area, ui_dialogs::place): a bigger window grows the dimming round it, never the card.
#[test]
fn the_cards_keep_their_own_size_over_a_bigger_window() {
    let renderer = Renderer::new().unwrap();
    let big = LogicalSize::new(1400.0, 1000.0);
    // The renderer draws the window made last, so each is drawn as soon as it is made.
    let check = |name: &str, card: (f32, f32, f32, f32), natural: (f32, f32)| {
        let (x, y, width, height) = card;
        assert_eq!((width, height), (natural.0 - 2.0 * MARGIN, natural.1 - 2.0 * MARGIN), "{name}: stretched");
        assert!((x - (big.width - width) / 2.0).abs() < 1.0 && (y - (big.height - height) / 2.0).abs() < 1.0, "{name}: at {x}, {y}");
    };
    let ui = dialogs::guest(GuestFields::default(), |_| {}).unwrap();
    renderer.draw(&ui, big).unwrap();
    check("添加嘉宾", (ui.get_card_x(), ui.get_card_y(), ui.get_card_width(), ui.get_card_height()), (ui.get_natural_width(), ui.get_natural_height()));
    let ui = dialogs::combo(&people(), None, |_| {}).unwrap();
    renderer.draw(&ui, big).unwrap();
    check("添加组合", (ui.get_card_x(), ui.get_card_y(), ui.get_card_width(), ui.get_card_height()), (ui.get_natural_width(), ui.get_natural_height()));
    let ui = dialogs::scene_manager(&ManagerState { volume: 100, ..ManagerState::default() }, |_| {}).unwrap();
    renderer.draw(&ui, big).unwrap();
    check("场景管理", (ui.get_card_x(), ui.get_card_y(), ui.get_card_width(), ui.get_card_height()), (ui.get_natural_width(), ui.get_natural_height()));
}

/// 我的场景 (ui_likes.MeDialog) is not 编辑嘉宾: the player's name shown, no fields, no 删除, only 保存.
#[test]
fn my_scenes_is_its_own_dialog() {
    let _renderer = Renderer::new().unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let fields = GuestFields { name: "心动小鹿".into(), editing: true, me: true, ..GuestFields::default() };
    let ui = dialogs::guest(fields, move |action| s.borrow_mut().push(action)).unwrap();
    assert_eq!(ui.get_heading(), "我的场景");
    assert!(!ui.get_deletable());
    assert_eq!(ui.get_main_button(), "保存");
    let guest = dialogs::guest(GuestFields { editing: true, ..GuestFields::default() }, |_| {}).unwrap();
    assert_eq!((guest.get_heading().as_str(), guest.get_deletable(), guest.get_main_button().as_str()), ("编辑嘉宾", true, "保存"));
    // The scene list beside it sets the height, as in v1.0.1 (both cards 581 px there).
    assert_eq!(ui.get_natural_height(), guest.get_natural_height());
    ui.invoke_save();
    assert!(matches!(seen.borrow().as_slice(), [GuestAction::Save { name, .. }] if name == "心动小鹿"));
}

#[test]
fn guest_dialog_says_what_was_asked() {
    let _renderer = Renderer::new().unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let fields = GuestFields { name: "心动小鹿".into(), scenes: Scenes::default(), editing: true, ..GuestFields::default() };
    let ui = dialogs::guest(fields, move |action| s.borrow_mut().push(action)).unwrap();
    assert!(!ui.get_playing());
    // A scene's box ticked with 播放场景 off: on, with that one alone; its name clicked plays it.
    ui.invoke_ticked("lyre".into());
    ui.invoke_picked("lyre".into());
    ui.set_reason("每次都带我赢".into());
    ui.invoke_save();
    ui.invoke_remove();
    assert!(ui.get_playing());
    let save = GuestAction::Save {
        name: "心动小鹿".into(),
        nickname: String::new(),
        reason: "每次都带我赢".into(),
        scenes: Scenes::of(&["lyre"]),
    };
    assert_eq!(*seen.borrow(), [GuestAction::Play("lyre".into()), save, GuestAction::Delete]);
}

#[test]
fn combo_dialog_saves_those_ticked_in_order() {
    let _renderer = Renderer::new().unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let ui = dialogs::combo(&people(), None, move |action| s.borrow_mut().push(action)).unwrap();
    assert!(!ui.get_editing());
    // The list's top is the store's last: 一起开黑的朋友, then 心动小鹿.
    ui.invoke_person_toggled(0);
    ui.invoke_person_toggled(1);
    ui.invoke_play_toggled();
    ui.invoke_save();
    let save = ComboAction::Save { names: vec!["心动小鹿".into(), "一起开黑的朋友".into()], scenes: Scenes::any() };
    assert_eq!(*seen.borrow(), [save]);
}

/// test_combo_dialog_needs_two_guests / ui_guests.ComboDialog._accept: 添加 with fewer than two 嘉宾 ticked, or with
/// the 嘉宾 of another 组合 (in any order or case), says why under 已添加的嘉宾 and saves nothing; ticking a 嘉宾 clears
/// it, and two others save.
#[test]
fn combo_dialog_refuses_one_guest_or_a_combo_saved() {
    let _renderer = Renderer::new().unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let others = vec![vec!["心动星星".to_string(), "心动小鹿".to_string()]];
    let ui = dialogs::combo_among(&people(), None, &others, move |action| s.borrow_mut().push(action)).unwrap();
    // None ticked, then one: 至少选两位嘉宾.
    ui.invoke_save();
    assert_eq!(ui.get_people_error(), TOO_FEW_PICKED);
    // The list's top is the store's last: 一起开黑的朋友, 心动小鹿, 心动星星.
    ui.invoke_person_toggled(1);
    assert_eq!(ui.get_people_error(), "", "a 嘉宾 ticked clears it");
    ui.invoke_save();
    assert_eq!(ui.get_people_error(), TOO_FEW_PICKED);
    // 心动小鹿 and 心动星星 are the 组合 saved: 已有这几位嘉宾的组合.
    ui.invoke_person_toggled(2);
    ui.invoke_save();
    assert_eq!(ui.get_people_error(), SAME_COMBO);
    assert!(seen.borrow().is_empty(), "nothing saved: {:?}", seen.borrow());
    // 心动小鹿 and 一起开黑的朋友 are new.
    ui.invoke_person_toggled(2);
    ui.invoke_person_toggled(0);
    ui.invoke_save();
    assert_eq!(ui.get_people_error(), "");
    let save = ComboAction::Save { names: vec!["心动小鹿".into(), "一起开黑的朋友".into()], scenes: Scenes::default() };
    assert_eq!(*seen.borrow(), [save]);
    // The same 嘉宾 in another case are the same 组合; 编辑组合 on one guest alone is refused too.
    let latin = vec![Person { name: "Abc".into(), shown: "Abc".into() }, Person { name: "Xyz".into(), shown: "Xyz".into() }];
    let ui = dialogs::combo_among(&latin, None, &[vec!["xyz".into(), "ABC".into()]], |_| {}).unwrap();
    ui.invoke_person_toggled(0);
    ui.invoke_person_toggled(1);
    ui.invoke_save();
    assert_eq!(ui.get_people_error(), SAME_COMBO);
    let names = ["心动小鹿".to_string(), "心动星星".to_string()];
    let ui = dialogs::combo(&people(), Some((&names[..], Scenes::default())), |_| {}).unwrap();
    ui.invoke_person_toggled(0);
    ui.invoke_save();
    assert_eq!(ui.get_people_error(), TOO_FEW_PICKED);
}

/// The sweep driver (UIA) finds 场景管理's ▶ 播放, the preview's ▶ and every 嘉宾 dialog button by name: each is a
/// button with an accessible label and a default action (rust-input found no 播放 button without them).
#[test]
fn the_scene_buttons_are_named_buttons_for_uiautomation() {
    let parts = include_str!("../../ui/guestedit/parts.slint");
    let manager = include_str!("../../ui/guestedit/scene_manager.slint");
    let component = |name: &str| {
        let start = parts.find(&format!("export component {name} ")).unwrap_or_else(|| panic!("{name}"));
        let end = parts[start + 1..].find("\nexport component ").map_or(parts.len(), |at| start + 1 + at);
        &parts[start..end]
    };
    for (name, label) in [("DialogButton", "accessible-label: accessible-name != \"\" ? accessible-name : label;"), ("ScenePreview", "accessible-label: \"播放\";")] {
        let body = component(name);
        assert!(body.contains("accessible-role: button;"), "{name} is not a button to UIA");
        assert!(body.contains(label), "{name} has no name for UIA");
        assert!(body.contains("accessible-action-default =>"), "{name} cannot be invoked by UIA");
    }
    assert!(manager.contains("accessible-name: sounding ? \"暂停\" : \"播放\";"), "场景管理's ▶ 播放 is not named 播放");
}

#[test]
fn the_guest_dialog_refuses_a_name_as_v101_does_and_enter_saves() {
    crate::shots::init();
    let seen = Rc::new(RefCell::new(Vec::<String>::new()));
    let fields = GuestFields {
        taken: vec!["心动小鹿".into()],
        blacklisted: vec!["示例坏人".into()],
        ..GuestFields::default()
    };
    let s = seen.clone();
    let ui = dialogs::guest(fields, move |action| s.borrow_mut().push(format!("{action:?}"))).unwrap();
    for (typed, said) in [("  ", "请填写名字"), ("!!", "名字里要有文字或数字"), ("心动小鹿", "已经是嘉宾了"), ("示例坏人", "已经在黑名单里了")] {
        ui.set_name(typed.into());
        ui.invoke_save();
        assert_eq!(ui.get_name_error(), said, "{typed:?}");
    }
    assert!(seen.borrow().is_empty(), "nothing saved: {:?}", seen.borrow());
    ui.set_name("棉花糖".into());
    ui.invoke_save();
    assert!(seen.borrow().iter().any(|action| action.starts_with("Save")), "{:?}", seen.borrow());
}

/// An installed copy has no checkout beside it: the posters come from its own assets (ui_love_pick.POSTERS), as the
/// sounds do, else every dialog's preview opened blank.
#[test]
fn the_posters_come_from_the_installed_assets() {
    let installed = tempfile::tempdir().unwrap();
    let source = std::path::PathBuf::from("/nowhere/posters");
    assert_eq!(poster::folder_from(None, installed.path(), source.clone()), source, "no posters there: the source's");
    std::fs::create_dir(installed.path().join("posters")).unwrap();
    assert_eq!(poster::folder_from(None, installed.path(), source.clone()), installed.path().join("posters"));
    let named = std::path::PathBuf::from("/named");
    assert_eq!(poster::folder_from(Some(named.clone()), installed.path(), source), named, "the variable still wins");
}

/// ui_effects' note under the 场景 hotkey (rowHint, warn): muted and underlined, as v1.0.1 shows a key another
/// program holds, not red.
#[test]
fn the_scene_hotkey_note_is_muted_and_underlined() {
    let _renderer = Renderer::new().unwrap();
    let state = ManagerState { shown: "classic".into(), hotkey_scene: "classic".into(), hotkey: "Alt+F12".into(), ..ManagerState::default() };
    let ui = dialogs::scene_manager(&state, |_| {}).unwrap();
    let size = (ui.get_natural_width(), ui.get_natural_height());
    let plain = crate::shots::draw(&ui, size, 1.0).unwrap();
    ui.set_note("这个键被别的程序占了，换一个".into());
    let noted = crate::shots::draw(&ui, size, 1.0).unwrap();
    if let Ok(path) = std::env::var("SCENE_NOTE_SHOT") {
        crate::shots::save(std::path::Path::new(&path), &noted).unwrap();
    }
    let area = crate::shots::changed_band(&plain.rgb, &noted.rgb, noted.width, 20).expect("the note shows");
    crate::shots::a_muted_underlined_note(&noted.rgb, noted.width, area, [0x5d, 0x6d, 0x82]);
    // A longer note wraps in its column: the dialog is no wider for it.
    ui.set_note("场景快捷键 Ctrl+Shift+F12 已不能用，换成了 Alt+F12".into());
    assert_eq!((ui.get_natural_width(), ui.get_natural_height()), size, "a two-line note widened 场景管理");
    if let Ok(path) = std::env::var("SCENE_NOTE_SHOT") {
        crate::shots::save(&std::path::Path::new(&path).with_extension("long.png"), &crate::shots::draw(&ui, size, 1.0).unwrap()).unwrap();
    }
}

#[test]
fn a_random_guest_opens_on_a_scene_drawn_at_random() {
    let pane = Pane::new(Scenes { keys: Vec::new(), random: true });
    assert_eq!(pane.selected, RANDOM.0, "随机 is the highlighted row");
    let last = SCENES[SCENES.len() - 1].0;
    assert_eq!(pane.first_scene(|count| count - 1), last, "随机 shows a scene drawn at random, not 经典");
    let picked = Pane::new(Scenes { keys: vec![last.to_string()], random: false });
    assert_eq!(picked.first_scene(|_| 0), last, "a scene ticked shows itself");
}
