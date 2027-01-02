use super::render::{draw, render_all, shots, Shot};
use super::*;
use data::store::settings::Appearance;

#[test]
fn pages_in_header_order() {
    let labels: Vec<_> = Page::ALL.iter().map(|page| page.label()).collect();
    assert_eq!(labels, ["记录", "黑名单", "嘉宾", "设置"]);
    assert_eq!(Page::from_index(3), Some(Page::Settings));
    assert_eq!(Page::from_index(4), None);
    assert_eq!(Page::from_index(-1), None);
}

#[test]
fn initial_is_first_letter_upper() {
    assert_eq!(initial("  测试主播"), "测");
    assert_eq!(initial("abc"), "A");
    assert_eq!(initial("   "), "");
}

#[test]
fn the_stream_row_says_what_live_hime_shows() {
    // The row stayed empty: nothing ever looked at 直播姬.
    use crate::stream::LivehimeState;
    use win::livehime::Status;
    let behind = LivehimeState::from_status(Some(Status::Behind));
    let said = stream_state(true, Some(&behind)).expect("said while 直播模式 is on");
    assert_eq!((said.words.as_str(), said.ok), ("「直播画面」要放在游戏上面", false));
    let ok = LivehimeState::from_status(Some(Status::Ok));
    assert_eq!(stream_state(true, Some(&ok)).map(|s| s.ok), Some(true));
    assert_eq!(stream_state(false, Some(&ok)), None, "nothing while 直播模式 is off");
    assert_eq!(stream_state(true, Some(&LivehimeState::from_status(None))), None, "nothing while not known");
    assert_eq!(stream_state(true, None), None);
}

#[test]
fn system_theme_is_read_for_follow_system_only() {
    let settings = Settings { appearance: Appearance::Dark, ..Default::default() };
    assert!(ShellModel::from_settings(&settings).dark);
    let settings = Settings { appearance: Appearance::System, ..Default::default() };
    assert_eq!(ShellModel::from_settings(&settings).dark, win::theme::system_is_dark());
}

#[test]
fn window_size_never_under_minimum() {
    let mut settings = Settings::default();
    assert_eq!(window_size(&settings), (900, 560));
    settings.window_size = Some((1200, 700));
    assert_eq!(window_size(&settings), (1200, 700));
    settings.window_size = Some((300, -5));
    assert_eq!(window_size(&settings), (900, 560));
}

#[test]
fn close_hides_to_tray_only_when_asked_and_a_tray_is_there() {
    assert_eq!(close_outcome(true, true, true), CloseOutcome::HideToTray);
    assert_eq!(close_outcome(true, true, false), CloseOutcome::Quit);
    assert_eq!(close_outcome(true, false, true), CloseOutcome::Quit);
    // 退出 in the tray menu, or an update: always quits.
    assert_eq!(close_outcome(false, true, true), CloseOutcome::Quit);
}

#[test]
fn model_from_settings_follows_the_store() {
    let mut settings = Settings::default();
    let model = ShellModel::from_settings(&settings);
    assert_eq!((model.status_text.as_str(), model.tone), ("手动检查", Tone::WatchOff));
    assert_eq!(model.status_key, "Alt+1");
    assert!(model.safe_mode && !model.stream_on);
    settings.auto_capture = true;
    settings.safe_mode = false;
    settings.stream_mode = true;
    let model = ShellModel::from_settings(&settings);
    assert_eq!((model.status_text.as_str(), model.tone, model.status_key.as_str()), ("自动检查中", Tone::WatchOn, ""));
    assert!(model.stream_on);
    // A hotkey that is none shows no key.
    assert_eq!(status_key(""), "");
}

/// Renders every page and the panel, light and dark, without error, and checks the panel draws over the page.
/// SHELL_SHOTS=<dir> keeps the pictures.
#[test]
fn every_shot_renders() {
    for shot in shots() {
        for dark in [false, true] {
            let shot = Shot { model: ShellModel { dark, ..shot.model.clone() }, ..shot };
            let picture = draw(&shot, 1.5, MIN_SIZE).expect(shot.name);
            assert_eq!((picture.width, picture.height), (1350, 840), "{}", shot.name);
            break_if_blank(&picture, shot.name);
            if let Some(dir) = std::env::var_os("SHELL_SHOTS").map(std::path::PathBuf::from) {
                std::fs::create_dir_all(&dir).unwrap();
                render::save(&dir.join(format!("{}{}.png", shot.name, if dark { "-dark" } else { "" })), &picture).unwrap();
            }
        }
    }
    let closed = draw(&shots().remove(0), 1.5, MIN_SIZE).unwrap();
    let open = draw(&shots().into_iter().find(|s| s.panel_open).unwrap(), 1.5, MIN_SIZE).unwrap();
    // The card's empty right of 方式 (logical 700, 150) is surface white over the page's background.
    let at = |p: &render::Picture| {
        let i = ((225 * p.width + 1050) * 3) as usize;
        [p.rgb[i], p.rgb[i + 1], p.rgb[i + 2]]
    };
    assert_ne!(at(&closed), at(&open));
    assert_eq!(at(&open), [0xff, 0xff, 0xff]);
}

fn break_if_blank(picture: &render::Picture, name: &str) {
    let first = &picture.rgb[..3];
    assert!(picture.rgb.chunks(3).any(|px| px != first), "{name} is one colour");
}

/// The side-by-side pictures: SHELL_PY_SHOTS=<ui_shots.py 150-normal folder> writes them into shots/shell/.
#[test]
fn side_by_side_pictures() {
    let Some(python) = std::env::var_os("SHELL_PY_SHOTS") else { return };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shots/shell");
    let written = render_all(&dir, Some(std::path::Path::new(&python))).unwrap();
    assert!(written.iter().any(|path| path.to_string_lossy().ends_with("_side.png")));
}

/// The panel fits: it opens over the window, so it fits the 900 x 560 window, and its
/// controls are in view (the card ends above the window's bottom).
#[test]
fn panel_fits_the_smallest_window() {
    let shot = shots().into_iter().find(|s| s.name == "header_检查_直播模式").unwrap();
    let picture = draw(&Shot { model: ShellModel { hotkey_note: "这个快捷键已被其他程序占用".into(), ..shot.model }, ..shot }, 1.0, MIN_SIZE).unwrap();
    // Logical 900 x 560 at 100%: the window's bottom rows are the page's background, not the card.
    let bottom = (559 * picture.width * 3) as usize;
    let background: &[u8] = &[0xf2, 0xf6, 0xfb];
    assert!(picture.rgb[bottom..bottom + 900 * 3].chunks(3).all(|px| px == background));
    // The card ends well above the window's bottom: column 700 is back to the page under it by y = 300.
    let at = |y: u32| &picture.rgb[((y * picture.width + 700) * 3) as usize..][..3];
    assert_eq!(at(150), [0xff, 0xff, 0xff]);
    assert_ne!(at(300), [0xff, 0xff, 0xff]);
}

#[test]
fn a_key_in_the_hotkey_box_is_read_as_python_reads_it() {
    use slint::platform::Key;
    assert_eq!(pressed_key("a"), Pressed::Key(Some("A".into())));
    assert_eq!(pressed_key("1"), Pressed::Key(Some("1".into())));
    assert_eq!(pressed_key(&char::from(Key::F12).to_string()), Pressed::Key(Some("F12".into())));
    assert_eq!(pressed_key(&char::from(Key::Escape).to_string()), Pressed::Escape);
    assert_eq!(pressed_key("\u{1b}"), Pressed::Escape);
    assert_eq!(pressed_key(&char::from(Key::Alt).to_string()), Pressed::Modifier);
    assert_eq!(pressed_key(" "), Pressed::Key(None));
}

#[test]
fn a_check_problem_turns_the_pill_red_and_clearing_it_brings_back_the_idle_words() {
    use app::wiring::flow::Problem;
    use app::wiring::stubs::CheckError;
    let settings = Settings { hotkey: "F8".into(), ..Settings::default() };
    let errors = [
        (CheckError { message: "OSError".into(), step: "read", ..CheckError::default() }, "检查失败：没读出名字", "检查失败，等会儿再试"),
        (CheckError { message: "识别功能没装好".into(), models: true, plain: true, ..CheckError::default() }, "识别还没准备好", "识别功能没装好"),
        (CheckError { message: "截屏失败，再试一次".into(), plain: true, capture: true, ..CheckError::default() }, "截屏失败", "截屏失败，再试一次"),
    ];
    for (error, label, tip) in errors {
        let mut model = ShellModel::from_settings(&settings);
        model.show_problem(Some(&Problem::of(&error)));
        assert_eq!((model.status_text.as_str(), model.tone, model.status_key.as_str(), model.status_tip.as_str()), (label, Tone::Hit, "", tip));
    }
    let mut model = ShellModel::from_settings(&settings);
    model.show_problem(None);
    assert_eq!((model.status_text.as_str(), model.tone, model.status_key.as_str()), ("手动检查", Tone::WatchOff, "F8"));
    let auto = Settings { auto_capture: true, ..settings };
    let mut model = ShellModel::from_settings(&auto);
    model.show_problem(None);
    assert_eq!((model.status_text.as_str(), model.tone), ("自动检查中", Tone::WatchOn));
}

#[test]
fn the_pill_says_it_prepares_while_the_models_load_and_a_problem_wins() {
    use app::wiring::flow::Problem;
    use app::wiring::stubs::CheckError;
    let settings = Settings { hotkey: "F8".into(), ..Settings::default() };
    let mut model = ShellModel::from_settings(&settings);
    model.show_warming(true);
    model.show_problem(None);
    assert_eq!((model.status_text.as_str(), model.tone, model.status_key.as_str()), ("正在准备识别", Tone::Idle, ""));
    let mut model = ShellModel::from_settings(&settings);
    model.show_warming(false);
    assert_eq!((model.status_text.as_str(), model.tone), ("手动检查", Tone::WatchOff));
    let failed = CheckError { message: "识别功能没装好".into(), models: true, plain: true, ..CheckError::default() };
    let mut model = ShellModel::from_settings(&settings);
    model.show_warming(true);
    model.show_problem(Some(&Problem::of(&failed)));
    assert_eq!((model.status_text.as_str(), model.tone), ("识别还没准备好", Tone::Hit));
}

/// A v1.0.1 record (Qt 6.7 saveGeometry) of a 1000 x 600 window whose frame corner is at (300, 200).
fn qt_record(maximized: bool) -> String {
    let record = Geometry {
        frame: QRect::new(300, 200, 1016, 640),
        normal: QRect::new(308, 231, 1000, 600),
        screen: 0,
        maximized,
        full_screen: false,
        screen_width: 1280,
        client: QRect::new(308, 231, 1000, 600),
    };
    geometry::encode(&record)
}

#[test]
fn first_place_reads_what_v101_saved() {
    let mut settings = Settings { window_size: Some((1000, 600)), window_geometry: qt_record(false), ..Default::default() };
    assert_eq!(first_place(&settings), Place { size: (1000, 600), corner: Some((300, 200)), maximized: false });
    settings.window_geometry = qt_record(true);
    assert!(first_place(&settings).maximized);
    // Only the size (or a record that does not read): Windows places it.
    settings.window_geometry = "broken".into();
    assert_eq!(first_place(&settings), Place { size: (1000, 600), corner: None, maximized: false });
    assert_eq!(first_place(&Settings::default()).size, MIN_SIZE);
}

#[test]
fn remember_writes_what_v101_reads() {
    use win::placement::{Rect, Record};
    let mut settings = Settings::default();
    let moved = Record {
        frame: Rect::new(92, 49, 1216, 740),
        client: Rect::new(100, 80, 1200, 700),
        screen: 0,
        screen_width: 1280,
        maximized: false,
    };
    assert!(remember(&mut settings, &moved));
    assert_eq!(settings.window_size, Some((1200, 700)));
    let saved = geometry::decode(&settings.window_geometry).unwrap();
    assert_eq!((saved.frame, saved.normal), (QRect::new(92, 49, 1216, 740), QRect::new(100, 80, 1200, 700)));
    assert_eq!(first_place(&settings), Place { size: (1200, 700), corner: Some((92, 49)), maximized: false });
    assert!(!remember(&mut settings, &moved), "the same place saves nothing");
    // Maximised: the record keeps where it goes back to, and window_size stays.
    let big = Record { frame: Rect::new(-8, -8, 1296, 712), client: Rect::new(0, 0, 1280, 688), maximized: true, ..moved };
    assert!(remember(&mut settings, &big));
    assert_eq!(settings.window_size, Some((1200, 700)));
    assert_eq!(first_place(&settings), Place { size: (1200, 700), corner: Some((92, 49)), maximized: true });
    // Under the minimum the size is not kept (900 x 560).
    let small = Record { client: Rect::new(0, 0, 800, 500), maximized: false, ..moved };
    remember(&mut settings, &small);
    assert_eq!(settings.window_size, Some((1200, 700)));
}

#[test]
fn settle_saves_once_the_window_stops() {
    let mut settle = Settle::default();
    assert_eq!(settle.see(Some(1), 0), None, "where it opened is not saved again");
    assert_eq!(settle.see(Some(1), 5000), None);
    // A drag: every step restarts the wait.
    assert_eq!(settle.see(Some(2), 5050), None);
    assert_eq!(settle.see(Some(3), 5400), None);
    assert_eq!(settle.see(Some(3), 5900), None);
    assert_eq!(settle.see(None, 6000), None, "hidden or minimised saves nothing");
    assert_eq!(settle.see(Some(3), 6000), Some(3));
    assert_eq!(settle.see(Some(3), 9000), None, "saved once");
    // Moved away and back before it settled: nothing new to save.
    assert_eq!(settle.see(Some(4), 9050), None);
    assert_eq!(settle.see(Some(3), 9100), None);
    assert_eq!(settle.see(Some(3), 9800), None);
}

/// A window left maximised opens maximised when first shown from the tray after a hidden start, and only that once.
#[test]
fn a_maximised_window_started_in_the_tray_is_maximised_when_first_shown() {
    let big = Place { size: (1000, 600), corner: None, maximized: true };
    let mut later = MaximizeLater::new(&big, true);
    assert!(later.take());
    assert!(!later.take(), "a later 显示 leaves the window as the player left it");
    assert!(!MaximizeLater::new(&big, false).take(), "shown at start, it was maximised there");
    assert!(!MaximizeLater::new(&Place { maximized: false, ..big }, true).take());
}

#[test]
fn the_hotkey_note_is_muted_and_underlined() {
    let shot = shots().into_iter().find(|s| s.name == "header_检查_直播模式").unwrap();
    let plain = draw(&shot, 1.0, MIN_SIZE).unwrap();
    let note = ShellModel { hotkey_note: "这个键被别的程序占了，换一个".into(), ..shot.model.clone() };
    let noted = draw(&Shot { model: note, name: shot.name, panel_open: shot.panel_open }, 1.0, MIN_SIZE).unwrap();
    if let Ok(path) = std::env::var("HOTKEY_NOTE_SHOT") {
        super::render::save(std::path::Path::new(&path), &noted).unwrap();
    }
    let area = crate::shots::changed_band(&plain.rgb, &noted.rgb, noted.width, 20).expect("the note shows");
    crate::shots::a_muted_underlined_note(&noted.rgb, noted.width, area, [0x5d, 0x6d, 0x82]);
    // A longer note wraps under the box: nothing of it runs past the panel's right edge (x 737).
    let long = ShellModel { hotkey_note: "快捷键 Ctrl+Shift+F12 已不能用，换成了 Alt+F12，按了没反应的话换一个".into(), ..shot.model.clone() };
    let wrapped = draw(&Shot { model: long, ..shot }, 1.0, MIN_SIZE).unwrap();
    if let Ok(path) = std::env::var("HOTKEY_NOTE_SHOT") {
        super::render::save(&std::path::Path::new(&path).with_extension("long.png"), &wrapped).unwrap();
    }
    let (_, y0, _, _) = crate::shots::changed_band(&plain.rgb, &wrapped.rgb, wrapped.width, 1).unwrap();
    for y in y0..y0 + 30 {
        for x in 718..736 {
            let at = ((y * wrapped.width + x) * 3) as usize;
            assert_eq!(wrapped.rgb[at..at + 3], [0xff, 0xff, 0xff], "the long note runs into the panel's margin at ({x}, {y})");
        }
    }
}
