//! 批量导入 as the player uses it: typing, 从剪贴板粘贴 (from a clipboard of the test's own), the boxes and the keys.

use std::cell::RefCell;

use slint::platform::{Key, WindowEvent};
use slint::Model;

use super::*;
use data::store::sounds::Scenes;

thread_local! {
    static CLIPBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The clipboard as 从剪贴板粘贴 reads it in tests: never the real one.
pub fn clipboard_text() -> Option<String> {
    CLIPBOARD.with(|held| held.borrow().clone())
}

fn copy(text: Option<&str>) {
    CLIPBOARD.with(|held| *held.borrow_mut() = text.map(str::to_string));
}

/// 批量导入 open over a list with 示例坏人 (挂机) and 夏天的风, and 心动小鹿 on 嘉宾.
fn open() -> (Opened, Bus, tempfile::TempDir) {
    crate::shots::init();
    let dir = tempfile::tempdir().expect("a folder");
    let mut store = Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default());
    store.add("示例坏人", "挂机", &[]).expect("added");
    store.add("夏天的风", "", &[]).expect("added");
    store.add_like("心动小鹿", "", "", &Scenes::any()).expect("added");
    let bus = Bus::default();
    let opened = batch(&store, &bus, "").expect("opens");
    (opened, bus, dir)
}

fn ui(opened: &Opened) -> &BatchAddDialog {
    opened.dialog::<BatchAddDialog>().expect("批量导入")
}

fn press(ui: &BatchAddDialog, text: impl Into<slint::SharedString>) {
    let text = text.into();
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window().dispatch_event(WindowEvent::KeyReleased { text });
}

fn edit(ui: &BatchAddDialog, text: &str) {
    ui.set_text(text.into());
    ui.invoke_edited(text.into());
}

fn ticks(ui: &BatchAddDialog) -> Vec<bool> {
    ui.get_rows().iter().map(|row| row.checked).collect()
}

/// Drawn once, as on screen before a key comes, and left open.
fn drawn(ui: &BatchAddDialog) {
    crate::shots::draw(ui, (900.0, 560.0), 1.0).expect("drawn");
    ui.show().expect("shown");
}

const EVERY_KIND: &str = "路过的猫（骂人）\n摸鱼大师\n示例坏人（开挂）\n夏天的风\n20261016\n心动小鹿";

#[test]
fn the_clipboard_button_pastes_its_text_and_leaves_the_keys_in_the_box() {
    let (opened, _bus, _dir) = open();
    let ui = ui(&opened);
    copy(Some("路过的猫（骂人）\r\n摸鱼大师"));
    drawn(ui);
    press(ui, Key::Tab);
    press(ui, Key::Return);
    assert_eq!(ui.get_text(), "路过的猫（骂人）\n摸鱼大师");
    assert_eq!((ui.get_rows().row_count(), ui.get_count()), (2, 2));
    assert_eq!(ui.get_note(), "");
    // As after Ctrl+V, the cursor is at the end of what was pasted.
    press(ui, "二");
    assert_eq!(ui.get_text(), "路过的猫（骂人）\n摸鱼大师二");
}

#[test]
fn a_clipboard_with_no_text_changes_nothing_and_says_so() {
    let (opened, _bus, _dir) = open();
    let ui = ui(&opened);
    // Not text (a picture) reads as None; empty and blank text have nothing to paste either.
    for held in [None, Some(""), Some(" \r\n ")] {
        copy(held);
        assert_eq!(ui.invoke_clipboard(), "", "{held:?}");
        assert_eq!(ui.get_note(), "剪贴板里没有文字", "{held:?}");
        assert_eq!((ui.get_text().as_str(), ui.get_rows().row_count()), ("", 0), "{held:?}");
    }
    press(ui, "甲");
    assert_eq!((ui.get_text().as_str(), ui.get_note().as_str()), ("甲", ""), "typing takes the line away");
}

#[test]
fn text_brings_the_table_and_clearing_it_brings_the_empty_look_back() {
    let (opened, _bus, _dir) = open();
    let ui = ui(&opened);
    let look = |name: &str| crate::shots::draw(ui, (900.0, 560.0), 1.0).unwrap_or_else(|e| panic!("{name}: {e}"));
    let empty = look("empty");
    edit(ui, "路过的猫（骂人）\n摸鱼大师");
    assert_eq!((ui.get_count(), ui.get_error().as_str()), (2, ""));
    assert_ne!(look("pasted"), empty);
    edit(ui, "？？？");
    assert_eq!((ui.get_text().as_str(), ui.get_rows().row_count()), ("？？？", 0));
    assert_eq!(ui.get_error(), "没有读到名字");
    assert_ne!(look("no names"), empty, "the paste still shows");
    edit(ui, "");
    assert_eq!((ui.get_count(), ui.get_error().as_str(), ui.get_kinds().row_count()), (0, "", 0));
    assert_eq!(look("cleared"), empty);
}

#[test]
fn an_export_file_pasted_in_is_named_and_gives_nobody() {
    let (opened, _bus, dir) = open();
    let ui = ui(&opened);
    let store = Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default());
    edit(ui, &data::export::FullExport::from_store(&store, "v2.0.0", "2026-12-30T12:00:00+08:00").to_json());
    assert_eq!((ui.get_rows().row_count(), ui.get_count()), (0, 0));
    assert_eq!(ui.get_error(), "这是导出的数据文件，不能在这里导入");
    edit(ui, "路过的猫");
    assert_eq!((ui.get_count(), ui.get_error().as_str()), (1, ""));
}

#[test]
fn each_kind_is_counted_and_the_ones_with_nobody_are_left_out() {
    let (opened, _bus, _dir) = open();
    let ui = ui(&opened);
    let kinds = || ui.get_kinds().iter().map(|k| (k.kind.to_string(), k.count)).collect::<Vec<_>>();
    let want = |list: &[(&str, i32)]| list.iter().map(|(kind, count)| (kind.to_string(), *count)).collect::<Vec<_>>();
    edit(ui, EVERY_KIND);
    assert_eq!(kinds(), want(&[("新增", 2), ("合并", 1), ("已在黑名单", 1), ("可能不是名字", 1), ("已在嘉宾列表", 1)]));
    assert_eq!((ui.get_count(), ui.get_free()), (3, 5));
    edit(ui, "路过的猫\n夏天的风");
    assert_eq!(kinds(), want(&[("新增", 1), ("已在黑名单", 1)]));
}

#[test]
fn the_header_box_ticks_everybody_but_the_locked_and_the_ticks_stay_while_editing() {
    let (opened, bus, _dir) = open();
    let ui = ui(&opened);
    edit(ui, EVERY_KIND);
    ui.invoke_toggled_all();
    assert_eq!(ticks(ui), [true, true, true, true, true, false], "心动小鹿 is on 嘉宾: left out");
    ui.invoke_toggled_all();
    assert_eq!(ticks(ui), [false; 6]);
    ui.invoke_toggled(1);
    ui.invoke_toggled(5);
    assert_eq!(ticks(ui), [false, true, false, false, false, false]);
    // A line added on top: it comes in ticked, the others stay as set by hand.
    edit(ui, &format!("柠檬汽水\n{EVERY_KIND}"));
    assert_eq!(ticks(ui), [true, false, true, false, false, false, false]);
    assert_eq!(ui.get_count(), 2);
    ui.invoke_import();
    let sent = bus.drain();
    let [UiEvent::Dialog(DialogAction::ImportChecked(records))] = &sent[..] else { panic!("{sent:?}") };
    assert_eq!(records.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["柠檬汽水", "摸鱼大师"]);
}

/// Tab goes from the paste to the table to 导入; in the table Space ticks the header's box, then the row lit.
#[test]
fn the_keys_reach_the_table_and_import() {
    let (opened, bus, _dir) = open();
    let ui = ui(&opened);
    edit(ui, "路过的猫\n摸鱼大师\n柠檬汽水");
    drawn(ui);
    press(ui, Key::Tab);
    press(ui, " ");
    assert_eq!(ticks(ui), [false; 3], "the header's box");
    press(ui, " ");
    press(ui, Key::DownArrow);
    press(ui, Key::DownArrow);
    press(ui, " ");
    assert_eq!(ticks(ui), [true, false, true], "the second row");
    press(ui, Key::Tab);
    press(ui, Key::Return);
    assert_eq!(ui.get_text(), "路过的猫\n摸鱼大师\n柠檬汽水", "none of it typed into the paste");
    assert!(matches!(&bus.drain()[..], [UiEvent::Dialog(DialogAction::ImportChecked(records))] if records.len() == 2));
}

/// 3,000 people: pasting, ticking all and drawing stay quick.
#[test]
fn three_thousand_people_stay_quick() {
    let (opened, _bus, _dir) = open();
    let ui = ui(&opened);
    let text: String = (0..3000).map(|n| format!("路过的猫{n}（骂人，挂机）\n")).collect();
    let timed = |what: &str, step: &dyn Fn()| {
        let began = std::time::Instant::now();
        step();
        let took = began.elapsed();
        println!("{what}: {took:?}");
        assert!(took.as_secs() < 20, "{what} took {took:?}");
    };
    timed("paste", &|| edit(ui, &text));
    let draw = || {
        crate::shots::draw(ui, (900.0, 560.0), 1.0).expect("drawn");
    };
    timed("first draw", &draw);
    timed("draw again", &draw);
    timed("tick all", &|| ui.invoke_toggled_all());
    timed("draw ticks", &draw);
    assert_eq!((ui.get_rows().row_count(), ui.get_count()), (3000, 0));
}

/// 下一步 only while 导入 would open 确认导入, and the button's words follow the ticks.
#[test]
fn the_button_says_whether_a_tag_step_follows() {
    let (opened, bus, dir) = open();
    let ui = ui(&opened);
    let said = |ui: &BatchAddDialog| {
        let store = Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default());
        ui.invoke_import();
        let sent = bus.drain();
        let [UiEvent::Dialog(DialogAction::ImportChecked(records))] = &sent[..] else { panic!("{sent:?}") };
        (ui.get_tags_next(), crate::ui_dialogs::suggestions(&store, records).is_some())
    };
    edit(ui, "路过的猫\n摸鱼大师");
    assert_eq!(said(ui), (false, false), "no 原因: imported at once");
    edit(ui, "路过的猫（骂人）\n摸鱼大师（骂人）");
    assert_eq!(said(ui), (true, true), "骂人, the 原因 of two, can be a 标签");
    ui.invoke_toggled(0);
    assert_eq!(said(ui), (false, false), "one of the two unticked");
    ui.invoke_toggled_all();
    assert_eq!(said(ui), (true, true));
    // Back from 确认导入: the ticks put back, and the button with them.
    let store = Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default());
    tick(&store, &opened, &[false, true]);
    assert_eq!(said(ui), (false, false));
}
