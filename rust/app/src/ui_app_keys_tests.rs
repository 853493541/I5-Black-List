//! The lists worked by keys and by dragging, and the text boxes' right-click menu, through the headless window.

use super::*;
use crate::shell::Page;
use slint::platform::{update_timers_and_animations, Key, PointerEventButton, WindowEvent};
use slint::{Global, LogicalPosition, Model};

const SIZE: (f32, f32) = (900.0, 560.0);
/// 嘉宾's rows in the window: the first one's top, the last one's foot, and how tall each is.
const ROWS: (f32, f32) = (155.0, 535.0);
const ROW: f32 = 40.0;

/// 嘉宾 with 30 嘉宾 under the 我 row, 黑名单 with over a hundred names, on `page`.
fn opened(page: Page) -> (MainUi, Shared) {
    crate::shots::init();
    let mut seeded = crate::list::render::seeded("stress");
    seeded.likes = (0..30)
        .map(|i| data::store::Like { name: format!("示例嘉宾{i:02}"), nickname: String::new(), ..crate::history::tests_seed_likes()[0].clone() })
        .collect();
    let store = Rc::new(RefCell::new(seeded));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    ui.window.set_page(page as i32);
    ui.refresh();
    show(&ui.window);
    (ui, store)
}

fn show(ui: &impl ComponentHandle) {
    ui.window().set_size(slint::LogicalSize::new(SIZE.0, SIZE.1));
    ui.show().unwrap();
    settle();
}

fn settle() {
    update_timers_and_animations();
}

fn at(x: f32, y: f32) -> LogicalPosition {
    LogicalPosition::new(x, y)
}

fn press(window: &slint::Window, key: impl Into<slint::SharedString>) {
    let text = key.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
    settle();
}

fn click(window: &slint::Window, x: f32, y: f32, button: PointerEventButton) {
    let position = at(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

fn close(ui: &MainUi) {
    ui.bus.send(UiEvent::GuestEdit(crate::guestedit::GuestAction::Close));
    ui.pump();
}

fn tidy(store: &Shared) {
    let _ = std::fs::remove_dir_all(&store.borrow().root);
}

fn guest_scroll(ui: &MainUi) -> f32 {
    crate::GuestsBridge::get(&ui.window).get_scroll()
}

/// The keys in 嘉宾's list, on the first 嘉宾: a click there, its dialog closed again.
fn guest_keys(ui: &MainUi) {
    click(ui.window.window(), 200.0, ROWS.0 + ROW * 1.5, PointerEventButton::Left);
    ui.pump();
    assert!(matches!(ui.about(), Some(About::Guest(Some(_)))), "{:?}", ui.about());
    close(ui);
}

/// The row picked in 嘉宾 stays in view with ↑ ↓, PageUp, PageDown, Home and End, so Enter and Delete act on one seen.
#[test]
fn the_guests_picked_row_stays_in_view_with_the_keys() {
    let (ui, store) = opened(Page::Guests);
    let window = ui.window.window();
    let last = ui.window.get_guests_rows().row_count() as f32 - 1.0;
    let view = ROWS.1 - ROWS.0;
    guest_keys(&ui);
    let mut row = 1.0;
    let mut seen = |key: Key, by: f32| {
        press(window, key);
        row = (row + by).clamp(0.0, last);
        let top = row * ROW + guest_scroll(&ui);
        assert!(top >= 0.0 && top + ROW <= view, "{key:?}: row {row} is at {top} of {view}");
        row
    };
    for _ in 0..12 {
        seen(Key::DownArrow, 1.0);
    }
    for _ in 0..12 {
        seen(Key::UpArrow, -1.0);
    }
    assert_eq!(seen(Key::PageDown, 9.0), 10.0);
    seen(Key::PageDown, 9.0);
    seen(Key::PageUp, -9.0);
    assert_eq!(seen(Key::End, 99.0), last);
    assert_eq!(guest_scroll(&ui), view - (last + 1.0) * ROW, "the foot of the list");
    press(window, Key::Return);
    ui.pump();
    assert_eq!(ui.about(), Some(About::Guest(Some(0))), "Enter opens the last row's 嘉宾, the first one added");
    close(&ui);
    seen(Key::Home, -99.0);
    assert_eq!(guest_scroll(&ui), 0.0);
    // In the search box they are the box's own.
    click(window, 150.0, 88.0, PointerEventButton::Left);
    for key in [Key::PageDown, Key::End] {
        press(window, key);
    }
    assert_eq!(guest_scroll(&ui), 0.0, "typing in the search box");
    tidy(&store);
}

/// PageUp / PageDown / Home / End in 黑名单, as in 嘉宾.
#[test]
fn the_blacklist_takes_page_and_home_and_end() {
    let (ui, store) = opened(Page::Blacklist);
    let window = ui.window.window();
    let list = crate::ListData::get(&ui.window);
    let rows = list.get_rows().row_count();
    let opens = |ui: &MainUi, row: usize| {
        press(ui.window.window(), Key::Return);
        ui.pump();
        let index = crate::ListData::get(&ui.window).get_rows().row_data(row).unwrap().index as usize;
        assert_eq!(ui.about(), Some(About::Name(Some(index))), "row {row}");
        ui.bus.send(UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
        ui.pump();
    };
    // A click puts the keys in the table, on that row.
    click(window, 400.0, 170.0, PointerEventButton::Left);
    ui.pump();
    ui.bus.send(UiEvent::Dialog(crate::dialogs::DialogAction::Closed));
    ui.pump();
    press(window, Key::End);
    assert!(list.get_table_scroll() < -(rows as f32 - 12.0) * ROW, "{}", list.get_table_scroll());
    opens(&ui, rows - 1);
    press(window, Key::Home);
    assert_eq!(list.get_table_scroll(), 0.0);
    opens(&ui, 0);
    press(window, Key::PageDown);
    press(window, Key::PageDown);
    assert!(list.get_table_scroll() < 0.0);
    press(window, Key::PageUp);
    press(window, Key::PageUp);
    opens(&ui, 0);
    tidy(&store);
}

/// 记录's days and times: the same keys move by a page and to either end, and the line they are on is scrolled into view.
#[test]
fn the_records_take_page_and_home_and_end() {
    let (ui, store) = opened(Page::History);
    let window = ui.window.window();
    let data = crate::HistoryData::get(&ui.window);
    for (day, item) in data.get_items().iter().enumerate().collect::<Vec<_>>().into_iter().rev() {
        if item.kind == "day" && !item.open {
            data.invoke_day_toggled(data.get_items().row_data(day).unwrap().day);
            ui.pump();
        }
    }
    let scans = store.borrow().scans.len() as i32;
    // The first check under the first day.
    click(window, 90.0, 120.0, PointerEventButton::Left);
    ui.pump();
    assert_eq!(data.get_picked(), 0);
    let top = crate::shots::draw(&ui.window, SIZE, 1.0).unwrap();
    show(&ui.window);
    let key = |key: Key| {
        press(window, key);
        ui.pump();
        data.get_picked()
    };
    assert_eq!(key(Key::End), scans - 1);
    show(&ui.window);
    let foot = crate::shots::draw(&ui.window, SIZE, 1.0).unwrap();
    show(&ui.window);
    // The column's first line, a day, is no longer at its top.
    let strip = |p: &crate::shots::Picture| -> Vec<u8> {
        (74..104).flat_map(|y: usize| p.rgb[(y * 900 + 24) * 3..(y * 900 + 190) * 3].to_vec()).collect()
    };
    assert_ne!(strip(&top), strip(&foot), "the column scrolled");
    // A page up can end on a day, which leaves the check shown as it was; the next line down is that day's first check.
    // Where the days fall among the made-up checks changes with the time of day.
    let mut up = key(Key::PageUp);
    if up == scans - 1 {
        up = key(Key::DownArrow);
    }
    assert!(up > 5 && up < scans - 5, "a page up: {up}");
    key(Key::Home);
    assert_eq!(key(Key::DownArrow), 0, "Home is the first day; its first check is under it");
    show(&ui.window);
    assert_eq!(strip(&top), strip(&crate::shots::draw(&ui.window, SIZE, 1.0).unwrap()), "and back at the top");
    tidy(&store);
}

/// Lets the timers run for `ms`.
fn wait(ms: u64) {
    let began = std::time::Instant::now();
    while began.elapsed().as_millis() < u128::from(ms) {
        std::thread::sleep(std::time::Duration::from_millis(5));
        settle();
    }
}

/// A 嘉宾 row dragged near the list's edge scrolls it, and it lands on the row under the pointer, where the mark shows.
#[test]
fn a_guest_row_dragged_to_the_edge_scrolls_the_list_and_lands_there() {
    let (ui, store) = opened(Page::Guests);
    let window = ui.window.window();
    let name = |row: usize| ui.window.get_guests_rows().row_data(row).unwrap().name.to_string();
    let rows = ui.window.get_guests_rows().row_count();
    let row_at = |y: f32| ((y - ROWS.0 - guest_scroll(&ui)) / ROW).floor() as usize;
    let drag = |from: f32, to: f32, ms: u64| {
        window.dispatch_event(WindowEvent::PointerPressed { position: at(200.0, from), button: PointerEventButton::Left });
        for step in 1..=10 {
            window.dispatch_event(WindowEvent::PointerMoved { position: at(200.0, from + (to - from) * step as f32 / 10.0) });
            settle();
        }
        wait(ms);
        let on = row_at(to);
        window.dispatch_event(WindowEvent::PointerReleased { position: at(200.0, to), button: PointerEventButton::Left });
        ui.pump();
        settle();
        on
    };
    // A drag inside the list moves the row, not the list.
    let first = name(1);
    assert_eq!(drag(ROWS.0 + ROW * 1.5, ROWS.0 + ROW * 4.5, 0), 4);
    assert_eq!(guest_scroll(&ui), 0.0);
    assert_eq!(name(4), first);
    assert_eq!(ui.about(), None, "a drag is not a click");
    // A little way down, let go there.
    let first = name(1);
    let on = drag(ROWS.0 + ROW * 1.5, ROWS.1 - 6.0, 300);
    assert!(guest_scroll(&ui) < 0.0, "the list scrolled");
    assert!(on > 9 && on < rows - 1, "{on} of {rows}");
    assert_eq!(name(on), first, "it is on the row under the pointer");
    // To the end, held past the edge; then all the way back, never above the first 嘉宾.
    let on = drag(ROWS.0 + ROW * 1.5, ROWS.1 + 15.0, 2500);
    assert_eq!(guest_scroll(&ui), ROWS.1 - ROWS.0 - rows as f32 * ROW, "at the foot");
    assert!(on >= rows - 1);
    let last = name(rows - 1);
    drag(ROWS.1 - 60.0, ROWS.0 - 5.0, 2500);
    assert_eq!(guest_scroll(&ui), 0.0, "at the top");
    assert_eq!(name(rows - 1), last);
    assert_ne!(name(1), "", "the 我 row keeps its place");
    assert_eq!(ui.window.get_guests_rows().row_data(0).unwrap().kind, 0);
    // With a search on, the rows do not move.
    ui.window.set_guests_search("示例嘉宾".into());
    crate::GuestsBridge::get(&ui.window).invoke_search_edited("示例嘉宾".into());
    settle();
    let before: Vec<String> = store.borrow().likes.iter().map(|like| like.name.clone()).collect();
    drag(ROWS.0 + ROW * 1.5, ROWS.1 - 6.0, 200);
    assert_eq!(guest_scroll(&ui), 0.0);
    assert_eq!(store.borrow().likes.iter().map(|like| like.name.clone()).collect::<Vec<_>>(), before);
    tidy(&store);
}

/// 嘉宾's columns are dragged by their edges: 原因 gives the room, none goes under 72 px, and they stay on a tab switch.
#[test]
fn the_guests_columns_are_dragged_and_stay() {
    let (ui, store) = opened(Page::Guests);
    let window = ui.window.window();
    let widths = |ui: &MainUi| crate::GuestsBridge::get(&ui.window).get_widths().iter().collect::<Vec<f32>>();
    let drag = |x: f32, by: f32| {
        window.dispatch_event(WindowEvent::PointerPressed { position: at(x, 136.0), button: PointerEventButton::Left });
        for step in 1..=5 {
            window.dispatch_event(WindowEvent::PointerMoved { position: at(x + by * step as f32 / 5.0, 136.0) });
            settle();
        }
        window.dispatch_event(WindowEvent::PointerReleased { position: at(x + by, 136.0), button: PointerEventButton::Left });
        settle();
    };
    let left = 25.0;
    drag(left + 198.0, 50.0);
    assert_eq!(widths(&ui)[0], 250.0, "名字 50 px wider");
    drag(left + 248.0, -400.0);
    assert_eq!(widths(&ui)[0], 72.0, "never under 72");
    drag(left + 70.0, 128.0);
    drag(left + 338.0, 700.0);
    let now = widths(&ui);
    assert_eq!(now[0] + now[1] + now[2] + 72.0 + now[4], 850.0, "原因 keeps 72: {now:?}");
    drag(left + now[0] + now[1] - 2.0, 140.0 - now[1]);
    // 原因's edge moves the boundary with 最近遇到.
    drag(left + 850.0 - 122.0, -30.0);
    let now = widths(&ui);
    assert_eq!((now[0], now[1], now[4]), (200.0, 140.0, 150.0), "{now:?}");
    for page in [Page::Settings, Page::Guests] {
        ui.window.set_page(page as i32);
        ui.refresh();
        settle();
    }
    assert_eq!(widths(&ui), now);
    tidy(&store);
}

/// The menu's lines, from where the right button went down.
const CUT: f32 = 20.0;
const COPY: f32 = 52.0;
const PASTE: f32 = 84.0;
const ALL: f32 = 125.0;

/// The box under (x, y) has a right-click menu whose four lines work, and Esc and a click elsewhere close it alone.
/// `words` is what the box holds now.
fn works_by_its_menu<C>(ui: &C, name: &str, (x, y): (f32, f32), words: &dyn Fn() -> String)
where
    C: ComponentHandle + 'static,
    for<'a> crate::Modal<'a>: Global<'a, C>,
{
    let window = ui.window();
    let open = || ui.global::<crate::Modal>().get_menu_open();
    let pick = |line: f32| {
        click(window, x, y, PointerEventButton::Right);
        assert!(open(), "{name}: the menu opens");
        click(window, x + 40.0, y + line, PointerEventButton::Left);
        assert!(!open(), "{name}: and closes");
    };
    crate::shots::set_clipboard("示例坏人");
    pick(ALL);
    pick(PASTE);
    assert_eq!(words(), "示例坏人", "{name}: 粘贴 over what was picked");
    crate::shots::set_clipboard("");
    pick(COPY);
    assert_eq!(crate::shots::clipboard(), "", "{name}: 复制 is grey with nothing picked");
    pick(PASTE);
    assert_eq!(words(), "示例坏人", "{name}: 粘贴 is grey with nothing copied");
    pick(ALL);
    pick(COPY);
    assert_eq!((crate::shots::clipboard().as_str(), words().as_str()), ("示例坏人", "示例坏人"), "{name}: 复制");
    crate::shots::set_clipboard("");
    pick(CUT);
    assert_eq!((crate::shots::clipboard().as_str(), words().as_str()), ("示例坏人", ""), "{name}: 剪切");
    // Esc and a click elsewhere: only the menu goes, and the keys are in the box again.
    click(window, x, y, PointerEventButton::Right);
    press(window, Key::Escape);
    assert!(!open(), "{name}: Esc");
    press(window, "心");
    click(window, x, y, PointerEventButton::Right);
    click(window, 5.0, 555.0, PointerEventButton::Left);
    assert!(!open(), "{name}: a click elsewhere");
    press(window, "动");
    assert_eq!(words(), "心动", "{name}: the box has the keys");
}

/// Where a right click opens a text box's menu, going down the window at `x`.
fn boxes<C>(ui: &C, x: f32) -> Vec<f32>
where
    C: ComponentHandle + 'static,
    for<'a> crate::Modal<'a>: Global<'a, C>,
{
    let mut found: Vec<f32> = Vec::new();
    let mut inside = false;
    for y in (4..556).step_by(4) {
        click(ui.window(), x, y as f32, PointerEventButton::Right);
        let open = ui.global::<crate::Modal>().get_menu_open();
        if open {
            press(ui.window(), Key::Escape);
        }
        if open && !inside {
            found.push(y as f32 + 6.0);
        }
        inside = open;
    }
    found
}

/// Every text box of the main window: both searches, a new tag, a tag's rename and the player's name. The last three end
/// when the focus goes elsewhere; the menu is not elsewhere.
#[test]
fn the_main_windows_text_boxes_have_a_right_click_menu() {
    let (ui, store) = opened(Page::Guests);
    let window = ui.window.window();
    works_by_its_menu(&ui.window, "嘉宾's search", (150.0, 88.0), &|| ui.window.get_guests_search().into());
    ui.window.set_page(Page::Blacklist as i32);
    ui.refresh();
    settle();
    let list = crate::ListData::get(&ui.window);
    works_by_its_menu(&ui.window, "黑名单's search", (300.0, 88.0), &|| list.get_search().into());
    list.set_search("".into());
    list.invoke_search_edited("".into());
    ui.pump();
    settle();
    // 标签's +: a right click and 粘贴 leave the box open; Enter then keeps the tag.
    let added = |tag: &str| store.borrow().tag_catalog().iter().any(|own| own == tag);
    click(window, 176.0, 88.0, PointerEventButton::Left);
    crate::shots::set_clipboard("迟到");
    click(window, 60.0, 88.0, PointerEventButton::Right);
    ui.pump();
    click(window, 100.0, 88.0 + PASTE, PointerEventButton::Left);
    ui.pump();
    assert!(!added("迟到"), "still being typed");
    press(window, "了");
    press(window, Key::Return);
    ui.pump();
    assert!(added("迟到了"), "{:?}", store.borrow().tag_catalog());
    // The player's name.
    let y = 30.0;
    let x = (500..880).step_by(6).map(|x| x as f32).find(|x| {
        click(window, *x, y, PointerEventButton::Left);
        click(window, *x, y, PointerEventButton::Right);
        let open = crate::Modal::get(&ui.window).get_menu_open();
        press(window, Key::Escape);
        open
    });
    let x = x.expect("the name's box has the menu");
    crate::shots::set_clipboard("心动小鹿");
    for line in [ALL, PASTE] {
        click(window, x, y, PointerEventButton::Right);
        click(window, x + 40.0, y + line, PointerEventButton::Left);
    }
    press(window, Key::Return);
    ui.pump();
    assert_eq!(store.borrow().settings.player_name, "心动小鹿");
    tidy(&store);
}

/// The dialogs' boxes: 添加's 名字 and 原因, 批量导入's paste, 游戏词's box, 添加嘉宾's three.
#[test]
fn the_dialogs_text_boxes_have_a_right_click_menu() {
    crate::shots::init();
    let ui = crate::AddNameDialog::new().unwrap();
    show(&ui);
    let found = boxes(&ui, 450.0);
    assert_eq!(found.len(), 2, "名字 and 原因: {found:?}");
    works_by_its_menu(&ui, "名字", (450.0, found[0]), &|| ui.get_name().into());
    works_by_its_menu(&ui, "原因", (450.0, found[1]), &|| ui.get_detail().into());

    let ui = crate::GameWordsDialog::new().unwrap();
    show(&ui);
    assert!(!boxes(&ui, 400.0).is_empty(), "游戏词");

    let ui = crate::BatchAddDialog::new().unwrap();
    show(&ui);
    let found = boxes(&ui, 200.0);
    assert!(!found.is_empty(), "批量导入");
    // Well inside the box: with words in it, it is narrower and starts lower.
    works_by_its_menu(&ui, "批量导入", (200.0, found[0] + 80.0), &|| ui.get_text().into());

    let ui = crate::GuestDialog::new().unwrap();
    show(&ui);
    let left = (100..500).step_by(20).map(|x| (x as f32, boxes(&ui, x as f32))).find(|(_, found)| found.len() == 2);
    let (x, found) = left.expect("名字 and 原因 one over the other");
    works_by_its_menu(&ui, "嘉宾's 名字", (x, found[0]), &|| ui.get_name().into());
    works_by_its_menu(&ui, "嘉宾's 原因", (x, found[1]), &|| ui.get_reason().into());
}
