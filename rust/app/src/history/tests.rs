use std::path::PathBuf;

use chrono::DateTime;
use data::store::Store;
use slint::{ComponentHandle, Model};

use super::*;
use crate::{HistoryWindow, MainWindow};

fn at(stamp: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(stamp).unwrap()
}

/// ui_shots' normal data: the list, two 嘉宾 (one with a 昵称), the player's name and one lobby of SEATS.
fn seeded() -> Store {
    let mut store = crate::list::render::seeded("normal");
    store.likes = tests_seed_likes();
    store.settings.player_name = "柠檬汽水".into();
    store
}

#[test]
fn days_read_today_yesterday_or_the_date_and_times_hh_mm() {
    let now = at("2026-11-18T21:30:00+08:00");
    assert_eq!(day_and_clock("2026-11-18T09:05:00+08:00", now), ("今天".into(), "09:05".into()));
    assert_eq!(day_and_clock("2026-11-17T23:59:00+08:00", now), ("昨天".into(), "23:59".into()));
    assert_eq!(day_and_clock("2026-11-03T12:00:00+08:00", now), ("11月3日".into(), "12:00".into()));
    assert_eq!(day_and_clock("not a time", now), (String::new(), "not a time".into()));
}

#[test]
fn checks_group_under_their_day_in_order_with_their_hits() {
    let mut store = seeded();
    let scan = store.scans[0].clone();
    store.scans = ["2026-11-18T20:00:00+08:00", "2026-11-18T08:00:00+08:00", "2026-11-16T08:00:00+08:00"]
        .iter()
        .map(|stamp| {
            let mut scan = scan.clone();
            scan.at = (*stamp).into();
            scan
        })
        .collect();
    let lines = lines(&store, at("2026-11-18T21:30:00+08:00"));
    let shown: Vec<(String, Option<usize>)> = lines.iter().map(|l| (l.day.clone(), l.time.as_ref().map(|t| t.0))).collect();
    assert_eq!(
        shown,
        vec![
            ("今天".into(), None),
            ("今天".into(), Some(0)),
            ("今天".into(), Some(1)),
            ("11月16日".into(), None),
            ("11月16日".into(), Some(2)),
        ]
    );
    assert!(lines.iter().filter(|l| l.time.is_some()).all(|l| l.hits == 1), "示例坏人 is on the list in each");
    let _ = std::fs::remove_dir_all(&store.root);
}

#[test]
fn seats_read_as_hit_like_me_unclear_or_plain() {
    let mut store = seeded();
    let seats = seats(&store, 0);
    let tone = |name: &str| seats.iter().find(|(shown, _)| shown == name).map(|(_, tone)| *tone);
    assert_eq!(tone("示例坏人"), Some(Tone::Hit));
    assert_eq!(tone("小鹿"), Some(Tone::Like), "a 嘉宾 shows by 昵称");
    assert_eq!(tone("心动星星"), Some(Tone::Like));
    assert_eq!(tone("柠檬汽水"), Some(Tone::Me));
    assert_eq!(tone("未识别"), Some(Tone::Unclear), "摸鱼大师 was not read");
    assert_eq!(tone("路过的猫"), Some(Tone::Plain));
    store.settings.stream_mode = "on".into();
    assert!(super::seats(&store, 0).iter().all(|(name, _)| name != "示例坏人"), "直播模式 masks the list's names");
    let _ = std::fs::remove_dir_all(&store.root);
}

/// The page, alone and inside the main window, at Windows 150 %: rust-normal.png and rust-empty.png in
/// shots/history (BLACKLIST_SHOTS=<dir> keeps them elsewhere), and a click on a check and a day reaching the app.
#[test]
fn the_page_draws_and_its_clicks_reach_the_app() {
    crate::shots::init();
    let dir = std::env::var_os("BLACKLIST_SHOTS").map(PathBuf::from).map(|d| d.join("history"));
    let store = seeded();
    let palette = |ui: &HistoryWindow| ui.global::<crate::Palettes>().get_blue_light();
    for (name, store) in [("rust-normal", Some(&store)), ("rust-empty", None)] {
        let ui = HistoryWindow::new().unwrap();
        ui.set_p(palette(&ui));
        let empty = crate::list::render::seeded("empty");
        fill(&ui, store.unwrap_or(&empty), &View::default(), at("2026-11-18T21:30:00+08:00"));
        let picture = crate::shots::draw(&ui, (900.0, 560.0), 1.5).unwrap();
        assert!(picture.rgb.chunks(3).any(|p| p != &picture.rgb[..3]), "{name} draws something");
        if let Some(dir) = &dir {
            crate::shots::save(&dir.join(format!("{name}.png")), &picture).unwrap();
        }
        let _ = std::fs::remove_dir_all(&empty.root);
    }
    let window = MainWindow::new().unwrap();
    fill(&window, &store, &View::default(), at("2026-11-18T21:30:00+08:00"));
    let data = window.global::<crate::HistoryData>();
    assert_eq!(data.get_seats().row_count(), 12);
    assert!(!data.get_empty());
    let got = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = got.clone();
    connect(&window, move |action| kept.borrow_mut().push(action));
    data.invoke_picked_scan(0);
    data.invoke_day_toggled("今天".into());
    data.invoke_seat_clicked(7);
    data.invoke_clear_records();
    let plain = seats(&store, 0).iter().position(|(shown, _)| shown == "路过的猫").unwrap();
    assert!(data.get_seats().row_data(plain).unwrap().adds);
    data.invoke_seat_added(plain as i32, true);
    data.invoke_seat_menu_chosen(plain as i32, "复制名字".into());
    data.invoke_seat_menu_chosen(plain as i32, "编辑".into());
    let got = got.borrow();
    assert_eq!(got[0], HistoryAction::Pick(0));
    assert_eq!(got[1], HistoryAction::ToggleDay("今天".into()));
    assert_eq!(got.len(), 5, "摸鱼大师's 未识别 seat asks nothing, nor a stranger's 编辑: {got:?}");
    assert_eq!(got[2], HistoryAction::AskClear);
    assert_eq!(got[3], HistoryAction::AddSeat { scan: 0, seat: plain, like: true });
    assert_eq!(got[4], HistoryAction::CopySeat { scan: 0, seat: plain });
    let _ = std::fs::remove_dir_all(&store.root);
}

#[test]
fn a_strangers_seat_offers_its_adds_and_each_seat_its_menu() {
    // 记录 had no ♥ / 🚫 and no right-click: a seat on neither list could not be added from it (ui._seat_buttons, _seat_menu).
    let mut store = seeded();
    let read = seats(&store, 0);
    let at = |name: &str| read.iter().position(|(shown, _)| shown == name).unwrap();
    let (plain, bad, deer, me, unclear) = (at("路过的猫"), at("示例坏人"), at("小鹿"), at("柠檬汽水"), at("未识别"));
    let adding: Vec<usize> = read.iter().enumerate().filter(|(_, (_, tone))| adds(*tone)).map(|(i, _)| i).collect();
    assert!(adding.contains(&plain) && ![bad, deer, me, unclear].iter().any(|seat| adding.contains(seat)));
    assert_eq!(stranger(&store, 0, plain).as_deref(), Some("路过的猫"));
    assert_eq!(stranger(&store, 0, bad), None, "a listed seat adds nothing");
    assert_eq!(menu(Tone::Plain), ["加入黑名单", "加入嘉宾列表", "复制名字"]);
    assert_eq!(menu(Tone::Hit), ["编辑", "复制名字"]);
    assert_eq!(menu(Tone::Me), ["复制名字"]);
    assert!(menu(Tone::Unclear).is_empty());
    let pick = |seat, tone, label| menu_action(0, seat, "名", tone, label);
    assert_eq!(pick(plain, Tone::Plain, "加入黑名单"), Some(HistoryAction::AddSeat { scan: 0, seat: plain, like: false }));
    assert_eq!(pick(plain, Tone::Plain, "加入嘉宾列表"), Some(HistoryAction::AddSeat { scan: 0, seat: plain, like: true }));
    assert_eq!(pick(plain, Tone::Plain, "复制名字"), Some(HistoryAction::CopySeat { scan: 0, seat: plain }));
    let edit = HistoryAction::Seat { scan: 0, seat: bad, name: "名".into(), tone: Tone::Hit };
    assert_eq!(pick(bad, Tone::Hit, "编辑"), Some(edit));
    assert_eq!(pick(bad, Tone::Hit, "加入嘉宾列表"), None, "a listed seat is not added again");
    // 复制名字: the name itself, though 直播模式 masks it on the seat and in the toast; a 嘉宾's name, not its 昵称.
    assert_eq!(copy(&store, 0, deer), Some(("心动小鹿".into(), "已复制「心动小鹿」".into())));
    assert_eq!(copy(&store, 0, unclear), None);
    store.settings.stream_mode = "on".into();
    let (text, say) = copy(&store, 0, bad).unwrap();
    assert_eq!(text, "示例坏人");
    assert!(!say.contains("示例坏人"), "{say}");
    // The name as read, without the game's …, not the list's spelling it matched (ui._set_history_seat's title).
    store.settings.stream_mode.clear();
    store.scans[0].names[bad].name = "一个名字特别特别长的…".into();
    assert_eq!(seats(&store, 0)[bad], ("一个名字特别特别长的玩家".to_string(), Tone::Hit), "the seat shows the list's whole name");
    assert_eq!(copy(&store, 0, bad), Some(("一个名字特别特别长的".into(), "已复制「一个名字特别特别长的」".into())));
    let _ = std::fs::remove_dir_all(&store.root);
}

#[test]
fn a_heart_puts_a_stranger_on_the_guests_at_once() {
    let mut store = seeded();
    let read = seats(&store, 0);
    let plain = read.iter().position(|(shown, _)| shown == "路过的猫").unwrap();
    let bad = read.iter().position(|(shown, _)| shown == "示例坏人").unwrap();
    assert_eq!(like_seat(&mut store, 0, plain).unwrap(), Some(("已加入嘉宾「路过的猫」".into(), true)));
    assert!(store.like_index("路过的猫").is_some());
    assert_eq!(seats(&store, 0)[plain].1, Tone::Like, "the seat turns rose where it is");
    assert_eq!(like_seat(&mut store, 0, plain).unwrap(), None, "a 嘉宾 now: no ♥ any more");
    assert_eq!(like_seat(&mut store, 0, bad).unwrap(), None, "a 黑名单 seat has no ♥");
    let _ = std::fs::remove_dir_all(&store.root);
}

#[test]
fn the_empty_page_says_how_a_check_starts_in_this_mode() {
    // ui._how_to_check: 2.0.0 always said 自动 under 还没有记录, while new players start in 手动.
    let mut settings = data::store::settings::Settings { hotkey: "Alt+1".into(), auto_capture: false, ..Default::default() };
    assert_eq!(super::how_to_check(&settings), "在「推演成功」大厅按 Alt+1 检查");
    settings.hotkey.clear();
    assert_eq!(super::how_to_check(&settings), "在「推演成功」大厅按 快捷键 检查");
    settings.auto_capture = true;
    assert_eq!(super::how_to_check(&settings), "进入「推演成功」大厅时自动检查");
}

#[test]
fn a_near_match_says_the_lists_spelling_and_a_cut_name_shows_whole() {
    let mut store = seeded();
    store.scans[0].names[0].name = "一个名字特别…".into();
    store.scans[0].names[1].name = "路过的捣乱".into();
    let seats = seats(&store, 0);
    let notes = listed_notes(&store, 0);
    assert_eq!(seats[0], ("一个名字特别特别长的玩家".to_string(), Tone::Hit), "cut short: the list's name, once");
    assert_eq!(notes[0], "");
    assert_eq!(seats[1], ("路过的捣乱".to_string(), Tone::Hit), "the name as read");
    assert_eq!(notes[1], "路过的捣蛋鬼", "黑名单：the list's spelling beside it");
    let exact = seats.iter().position(|(shown, _)| shown == "示例坏人").unwrap();
    assert_eq!(notes[exact], "", "an exact match needs no note");
    store.settings.stream_mode = "on".into();
    assert!(listed_notes(&store, 0).iter().all(String::is_empty), "直播模式 says no list name");
    let _ = std::fs::remove_dir_all(&store.root);
}

#[test]
fn the_arrow_keys_go_line_to_line_past_a_folded_days_times() {
    let line = |kind: &str, day: &str, scan: i32, open: bool| crate::HistoryItem {
        kind: kind.into(),
        text: "".into(),
        day: day.into(),
        scan,
        hits: 0,
        open,
    };
    // 今天 (two checks), 昨天 folded (one check), 11月3日 (one check).
    let items = [
        line("day", "今天", -1, true),
        line("time", "今天", 0, true),
        line("time", "今天", 1, true),
        line("day", "昨天", -1, false),
        line("time", "昨天", 2, false),
        line("day", "11月3日", -1, true),
        line("time", "11月3日", 3, true),
    ];
    assert_eq!(next_row(&items, 1, -1, 0), 2, "from the check shown");
    assert_eq!(next_row(&items, 1, 2, 1), 3, "onto the folded day");
    assert_eq!(next_row(&items, 1, 3, 1), 5, "past its hidden time");
    assert_eq!(next_row(&items, 1, 5, -1), 3);
    assert_eq!(next_row(&items, 1, 6, 1), 6, "at the foot it stays");
    assert_eq!(next_row(&items, 1, 0, -1), 0, "and at the top");
    assert_eq!(next_row(&items, 2, -1, 0), 0, "a check folded away: the first line");
    assert_eq!(next_row(&[], 0, -1, 1), -1);
}

/// ui_widgets.DayFolderIcon: a day's folder turns into its arrow under the pointer.
#[test]
fn a_days_folder_turns_into_its_arrow_under_the_pointer() {
    use slint::platform::WindowEvent;
    crate::shots::init();
    let store = seeded();
    let ui = HistoryWindow::new().unwrap();
    ui.set_p(ui.global::<crate::Palettes>().get_blue_light());
    fill(&ui, &store, &View::default(), at("2026-11-18T21:30:00+08:00"));
    // The folder's 16 px at (32, 80) in the window: the page at (24, 60), its days 13 px down, 8 px padding, 7 px in the row.
    let icon = |picture: &crate::shots::Picture| {
        let width = picture.width as usize;
        // Where it is inked, whatever the row's background.
        let ground = picture.rgb[(80 * width + 32) * 3];
        (80..96).flat_map(|y| (32..48).map(move |x| (y, x))).map(|(y, x)| ground.abs_diff(picture.rgb[(y * width + x) * 3]) > 60).collect::<Vec<bool>>()
    };
    let rest = icon(&crate::shots::draw(&ui, (900.0, 560.0), 1.0).unwrap());
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(60.0, 88.0) });
    std::thread::sleep(std::time::Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
    let hovered = icon(&crate::shots::draw(&ui, (900.0, 560.0), 1.0).unwrap());
    assert_ne!(rest, hovered, "the folder stays a folder under the pointer");
    let _ = std::fs::remove_dir_all(&store.root);
}

/// A stranger's ♥ and 🚫 show at the right end of its tile under the pointer, not over the name at its left (the
/// player saw them on the left: the pair took the tile's whole width and its x went below zero).
#[test]
fn a_strangers_heart_and_ban_sit_at_the_right_of_its_tile() {
    use slint::platform::WindowEvent;
    crate::shots::init();
    let store = seeded();
    let ui = HistoryWindow::new().unwrap();
    ui.set_p(ui.global::<crate::Palettes>().get_blue_light());
    fill(&ui, &store, &View::default(), at("2026-11-18T21:30:00+08:00"));
    // 路过的猫's tile: 211..534 across, 173..211 down, in the window at 900 x 560 (the left column's second seat).
    crate::shots::draw(&ui, (900.0, 560.0), 1.0).unwrap();
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(300.0, 192.0) });
    slint::platform::update_timers_and_animations();
    let picture = crate::shots::draw(&ui, (900.0, 560.0), 1.0).unwrap();
    if let Ok(path) = std::env::var("HISTORY_SHOT") {
        crate::shots::save(std::path::Path::new(&path), &picture).unwrap();
    }
    let width = picture.width as usize;
    // The two icons' rose and red ink in the tile.
    let inked: Vec<usize> = (178..206)
        .flat_map(|y| (211..534).map(move |x| (y, x)))
        .filter(|&(y, x)| {
            let at = (y * width + x) * 3;
            let (r, g) = (picture.rgb[at] as i32, picture.rgb[at + 1] as i32);
            r - g > 60
        })
        .map(|(_, x)| x)
        .collect();
    assert!(inked.len() > 20, "the ♥ and 🚫 show under the pointer: {} inked pixels", inked.len());
    let leftmost = *inked.iter().min().unwrap();
    assert!(leftmost > 534 - 80, "the pair starts {leftmost} px across, not at the tile's right end");
    let _ = std::fs::remove_dir_all(&store.root);
}
