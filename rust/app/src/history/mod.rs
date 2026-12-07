//! 记录, the checks so far (ui.py `_history_page`, `_reload_history`, `_show_history_scan`, `_set_history_seat`).
//!
//! `ui/history/page.slint` exports `HistoryPage` and the `HistoryData` global it reads. [`model`] works out its lines
//! and seats from the store; [`fill`] puts them in the window; [`connect`] turns the player's clicks into
//! [`HistoryAction`]s for the app (the ones that change the store or open a dialog).

#![allow(dead_code)]

#[cfg(test)]
mod tests;

/// ui_shots' 嘉宾 for the pictures: 心动小鹿 (昵称 小鹿) and 心动星星.
#[cfg(test)]
pub fn tests_seed_likes() -> Vec<data::store::Like> {
    [("心动小鹿", "小鹿"), ("心动星星", "")]
        .iter()
        .map(|(name, nickname)| data::store::Like {
            name: (*name).into(),
            nickname: (*nickname).into(),
            reason: String::new(),
            added_at: String::new(),
            scenes: Default::default(),
        })
        .collect()
}

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, FixedOffset, Timelike};
use data::store::Store;
use lobby::matching::{match_label, NameLabel};
use slint::{ComponentHandle, Global, ModelRc, SharedString, VecModel};

use crate::list::model::local_moment;
use crate::{HistoryData, HistoryItem, HistorySeat};

/// What the player asked for on 记录.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryAction {
    /// A check's time: show its seats.
    Pick(usize),
    /// A day folded or opened.
    ToggleDay(String),
    /// A seat clicked: 编辑 a listed one (the seat's name as read); a stranger's does nothing.
    Seat { scan: usize, seat: usize, name: String, tone: Tone },
    /// A stranger's ♥ or 🚫, or 加入嘉宾列表 / 加入黑名单 on its right-click (ui._like_seat, _ban_seat): on 嘉宾 (`like`)
    /// or 黑名单 at once.
    AddSeat { scan: usize, seat: usize, like: bool },
    /// 复制名字 on a seat's right-click.
    CopySeat { scan: usize, seat: usize },
    /// 撤销 on 记录's toast.
    Undo,
    /// 更多 › 删除: the check shown.
    Delete(usize),
    /// 更多 › 清空记录: ask first.
    AskClear,
    /// 清空记录's 确定: every check goes.
    Clear,
}

/// How a seat reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Hit,
    Like,
    Me,
    Unclear,
    Plain,
}

impl Tone {
    pub fn key(self) -> &'static str {
        match self {
            Tone::Hit => "hit",
            Tone::Like => "like",
            Tone::Me => "me",
            Tone::Unclear => "unclear",
            Tone::Plain => "plain",
        }
    }

    fn from_key(key: &str) -> Tone {
        [Tone::Hit, Tone::Like, Tone::Me, Tone::Unclear].into_iter().find(|tone| tone.key() == key).unwrap_or(Tone::Plain)
    }
}

/// A line of the left column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub day: String,
    /// None for the day itself; the check's index and time for a check.
    pub time: Option<(usize, String)>,
    pub hits: usize,
}

/// ui._day_and_clock: 今天 / 昨天 / 11月3日, and HH:MM; a time that cannot be read is its own day-less line.
pub fn day_and_clock(stamp: &str, now: DateTime<FixedOffset>) -> (String, String) {
    let Ok(moment) = DateTime::parse_from_rfc3339(stamp) else {
        return (String::new(), stamp.to_string());
    };
    let local = local_moment(stamp, now).unwrap_or(moment);
    let days = (now.date_naive() - local.date_naive()).num_days();
    let day = match days {
        0 => "今天".to_string(),
        1 => "昨天".to_string(),
        _ => format!("{}月{}日", chrono::Datelike::month(&moment), chrono::Datelike::day(&moment)),
    };
    (day, format!("{:02}:{:02}", moment.hour(), moment.minute()))
}

/// The left column, newest check first, grouped by day in the order the days first come.
pub fn lines(store: &Store, now: DateTime<FixedOffset>) -> Vec<Line> {
    let hits = crate::list::model::hit_counts(&store.entries, &store.scans);
    let mut days: Vec<(String, Vec<Line>)> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (index, scan) in store.scans.iter().enumerate() {
        let (day, clock) = day_and_clock(&scan.at, now);
        let key = if day.is_empty() { clock.clone() } else { day };
        let slot = *seen.entry(key.clone()).or_insert_with(|| {
            days.push((key.clone(), Vec::new()));
            days.len() - 1
        });
        days[slot].1.push(Line { day: key, time: Some((index, clock)), hits: hits.get(&index).copied().unwrap_or(0) });
    }
    days.into_iter()
        .flat_map(|(day, times)| std::iter::once(Line { day, time: None, hits: 0 }).chain(times))
        .collect()
}

fn label(name: &str) -> NameLabel {
    NameLabel { raw: name.into(), visible: name.into(), truncated: false, unclear: false }
}

fn entries(names: impl Iterator<Item = String>) -> Vec<lobby::model::Entry> {
    names.map(|name| lobby::model::Entry { name, ..Default::default() }).collect()
}

/// The seats of check `scan`, as _set_history_seat shows them: the 嘉宾's 昵称, masked 黑名单 names in 直播模式.
pub fn seats(store: &Store, scan: usize) -> Vec<(String, Tone)> {
    read_seats(store, scan).into_iter().map(|(shown, tone, _, _)| (shown, tone)).collect()
}

/// Each seat's 黑名单：note (_set_history_seat's listed): the list's spelling beside a name read that matched it
/// but differs in more than a cut, so a near match can be told from an exact one; "" for every other seat.
pub fn listed_notes(store: &Store, scan: usize) -> Vec<String> {
    read_seats(store, scan).into_iter().map(|(_, _, _, listed)| listed).collect()
}

/// Seat `seat` of check `scan`: its tone and, on a list, the entry's or 嘉宾's index in the store (what a click
/// opens: the shown name can be masked or a 昵称, so it is never looked up by what shows).
pub fn seat_at(store: &Store, scan: usize, seat: usize) -> Option<(Tone, Option<usize>)> {
    read_seats(store, scan).into_iter().nth(seat).map(|(_, tone, index, _)| (tone, index))
}

/// Each seat: what it shows, its tone, the entry's or 嘉宾's index, and its 黑名单：note.
fn read_seats(store: &Store, scan: usize) -> Vec<(String, Tone, Option<usize>, String)> {
    let Some(scan) = store.scans.get(scan) else {
        return Vec::new();
    };
    let listed = entries(store.entries.iter().map(|entry| entry.name.clone()));
    let likes = entries(store.likes.iter().map(|like| like.name.clone()));
    let me = entries(std::iter::once(store.settings.player_name.clone()).filter(|name| !name.is_empty()));
    let streaming = !store.settings.stream_mode.is_empty() && store.settings.stream_mode != "off";
    scan.names
        .iter()
        .map(|seat| {
            if seat.unclear || seat.name.trim().is_empty() {
                return ("未识别".to_string(), Tone::Unclear, None, String::new());
            }
            let read = label(&seat.name);
            // The name as read off the screen, less the game's …: what the seat shows (_set_history_seat's title).
            let title = match common::text::split_ellipsis(&seat.name).0 {
                cut if cut.is_empty() => seat.name.clone(),
                cut => cut,
            };
            if let Some(hit) = match_label(&read, &listed).first() {
                let stored = &store.entries[hit.index].name;
                let listed = if common::text::fold(stored) != common::text::fold(&title) { stored.clone() } else { String::new() };
                // A name the game cut short shows once, in full as the list has it; only a list name that differs in
                // more than the cut keeps its note beside the name.
                let tail = (!listed.is_empty()).then(|| lobby::matching::listed_tail(&title, &listed)).flatten();
                let (shown, note) = if tail.is_some() { (listed, String::new()) } else { (title, listed) };
                if streaming {
                    return (crate::list::model::masked_name(&shown), Tone::Hit, Some(hit.index), String::new());
                }
                return (shown, Tone::Hit, Some(hit.index), note);
            }
            if let Some(found) = match_label(&read, &likes).first() {
                let like = &store.likes[found.index];
                let shown = if like.nickname.is_empty() { like.name.clone() } else { like.nickname.clone() };
                return (shown, Tone::Like, Some(found.index), String::new());
            }
            if !match_label(&read, &me).is_empty() {
                return (title, Tone::Me, None, String::new());
            }
            (title, Tone::Plain, None, String::new())
        })
        .collect()
}

/// The read name of a seat on neither list (what ♥ and 🚫 add); None for any other seat (ui._seat_name).
pub fn stranger(store: &Store, scan: usize, seat: usize) -> Option<String> {
    let (_, tone, _, _) = read_seats(store, scan).into_iter().nth(seat)?;
    let name = store.scans.get(scan)?.names.get(seat)?.name.clone();
    (tone == Tone::Plain).then_some(name)
}

/// Whether a seat shows ♥ and 🚫 under the pointer: a stranger's alone (ui._seat_buttons).
pub fn adds(tone: Tone) -> bool {
    tone == Tone::Plain
}

/// A seat's right-click (ui._seat_menu): 编辑 for a listed one, 加入黑名单 and 加入嘉宾列表 for a stranger, then
/// 复制名字; none for a seat too unclear to read.
pub fn menu(tone: Tone) -> &'static [&'static str] {
    match tone {
        Tone::Hit | Tone::Like => &["编辑", "复制名字"],
        Tone::Plain => &["加入黑名单", "加入嘉宾列表", "复制名字"],
        Tone::Me => &["复制名字"],
        Tone::Unclear => &[],
    }
}

/// What the right-click item `label` on seat `seat` does.
pub fn menu_action(scan: usize, seat: usize, name: &str, tone: Tone, label: &str) -> Option<HistoryAction> {
    if !menu(tone).contains(&label) {
        return None;
    }
    Some(match label {
        "编辑" => HistoryAction::Seat { scan, seat, name: name.into(), tone },
        "加入黑名单" => HistoryAction::AddSeat { scan, seat, like: false },
        "加入嘉宾列表" => HistoryAction::AddSeat { scan, seat, like: true },
        _ => HistoryAction::CopySeat { scan, seat },
    })
}

/// 复制名字 (ui._copy_text): the name as read off the screen, less the game's … (the seat's title, though it shows a
/// 昵称, the list's spelling or a masked name), and the toast's words, masked as the page masks it.
pub fn copy(store: &Store, scan: usize, seat: usize) -> Option<(String, String)> {
    let (_, tone, _, _) = read_seats(store, scan).into_iter().nth(seat)?;
    if tone == Tone::Unclear {
        return None;
    }
    let read = &store.scans[scan].names[seat].name;
    let text = match common::text::split_ellipsis(read).0 {
        cut if cut.is_empty() => read.clone(),
        cut => cut,
    };
    let streaming = !store.settings.stream_mode.is_empty() && store.settings.stream_mode != "off";
    let say = if tone == Tone::Hit && streaming { crate::list::model::masked_name(&text) } else { text.clone() };
    Some((text, format!("已复制「{say}」")))
}

/// ♥ on a stranger's seat (ui._like_seat): on 嘉宾 at once, on 随机; a 黑名单 name stays there. The toast's words and
/// whether the 嘉宾 changed.
pub fn like_seat(store: &mut Store, scan: usize, seat: usize) -> std::io::Result<Option<(String, bool)>> {
    let Some(name) = stranger(store, scan, seat) else { return Ok(None) };
    if store.entry_index(&name).is_some() {
        return Ok(Some(("已经在黑名单里了".into(), false)));
    }
    let added = store.add_like(&name, "", "", &data::store::sounds::Scenes::any())?;
    Ok(added.map(|like| (format!("已加入嘉宾「{}」", like.name), true)))
}

/// The page's state: which days are folded and which check is shown.
#[derive(Debug, Default)]
pub struct View {
    pub closed: HashSet<String>,
    pub picked: usize,
}

/// Puts the store's checks into the window.
pub fn fill<C: ComponentHandle>(window: &C, store: &Store, view: &View, now: DateTime<FixedOffset>)
where
    for<'a> HistoryData<'a>: Global<'a, C>,
{
    let data = window.global::<HistoryData>();
    let items: Vec<HistoryItem> = lines(store, now)
        .into_iter()
        .map(|line| HistoryItem {
            kind: SharedString::from(if line.time.is_some() { "time" } else { "day" }),
            text: SharedString::from(line.time.as_ref().map(|(_, clock)| clock.as_str()).unwrap_or(&line.day)),
            open: !view.closed.contains(&line.day),
            day: SharedString::from(line.day),
            scan: line.time.as_ref().map(|(index, _)| *index as i32).unwrap_or(-1),
            hits: line.hits as i32,
        })
        .collect();
    let picked = if store.scans.is_empty() { -1 } else { view.picked.min(store.scans.len() - 1) as i32 };
    let shown: Vec<HistorySeat> = if picked < 0 { Vec::new() } else { read_seats(store, picked as usize) }
        .into_iter()
        .map(|(name, tone, _, listed)| HistorySeat {
            name: name.into(),
            listed: listed.into(),
            tone: tone.key().into(),
            adds: adds(tone),
            menu: ModelRc::new(VecModel::from(menu(tone).iter().map(|&label| SharedString::from(label)).collect::<Vec<_>>())),
        })
        .collect();
    data.set_items(ModelRc::new(VecModel::from(items)));
    data.set_seats(ModelRc::new(VecModel::from(shown)));
    data.set_picked(picked);
    data.set_empty(store.scans.is_empty());
    data.set_how(how_to_check(&store.settings).into());
}

/// How a check starts now, for 记录's empty page and the welcome guide (ui._how_to_check): 自动 says so, 手动 names the
/// hotkey.
pub fn how_to_check(settings: &data::store::settings::Settings) -> String {
    if settings.auto_capture {
        return "进入「推演成功」大厅时自动检查".into();
    }
    let key = win::hotkey::parse_hotkey(&settings.hotkey).map(|spec| spec.display).unwrap_or_else(|| "快捷键".into());
    format!("在「推演成功」大厅按 {key} 检查")
}

/// The left column's line the arrow keys reach from line `from` (-1 or gone: the line of check `picked`, else the
/// first), `by` lines on: a folded day's times are skipped, and at either end it stays (a list's current row).
pub fn next_row(items: &[HistoryItem], picked: i32, from: i32, by: i32) -> i32 {
    let shows = |row: usize| items[row].kind == "day" || items[row].open;
    let start = match usize::try_from(from) {
        Ok(row) if row < items.len() && shows(row) => row,
        _ => match items.iter().position(|item| item.kind == "time" && item.scan == picked && item.open) {
            Some(row) => row,
            None => return if items.is_empty() { -1 } else { 0 },
        },
    };
    let mut row = start;
    for _ in 0..by.unsigned_abs() {
        let next = if by < 0 { (0..row).rev().find(|&r| shows(r)) } else { (row + 1..items.len()).find(|&r| shows(r)) };
        match next {
            Some(next) => row = next,
            None => break,
        }
    }
    row as i32
}

/// Sends what the player does on 记录 to `act`.
pub fn connect<C: ComponentHandle + 'static>(window: &C, act: impl Fn(HistoryAction) + 'static)
where
    for<'a> HistoryData<'a>: Global<'a, C>,
{
    let act = std::rc::Rc::new(act);
    let data = window.global::<HistoryData>();
    let a = act.clone();
    data.on_picked_scan(move |scan| a(HistoryAction::Pick(scan.max(0) as usize)));
    let a = act.clone();
    data.on_day_toggled(move |day| a(HistoryAction::ToggleDay(day.to_string())));
    let weak = window.as_weak();
    data.on_next_row(move |from, by| {
        let Some(window) = weak.upgrade() else { return from };
        let data = window.global::<HistoryData>();
        let items: Vec<HistoryItem> = slint::Model::iter(&data.get_items()).collect();
        next_row(&items, data.get_picked(), from, by)
    });
    let a = act.clone();
    data.on_delete_scan(move |scan| {
        if scan >= 0 {
            a(HistoryAction::Delete(scan as usize));
        }
    });
    let (a, weak) = (act.clone(), window.as_weak());
    data.on_seat_clicked(move |seat| {
        let Some(window) = weak.upgrade() else { return };
        let data = window.global::<HistoryData>();
        let Some(shown) = slint::Model::row_data(&data.get_seats(), seat as usize) else { return };
        let tone = Tone::from_key(&shown.tone);
        if tone != Tone::Unclear {
            let scan = data.get_picked().max(0) as usize;
            a(HistoryAction::Seat { scan, seat: seat as usize, name: shown.name.to_string(), tone });
        }
    });
    let (a, weak) = (act.clone(), window.as_weak());
    data.on_seat_added(move |seat, like| {
        let Some(window) = weak.upgrade() else { return };
        let scan = window.global::<HistoryData>().get_picked().max(0) as usize;
        a(HistoryAction::AddSeat { scan, seat: seat.max(0) as usize, like });
    });
    let (a, weak) = (act.clone(), window.as_weak());
    data.on_seat_menu_chosen(move |seat, label| {
        let Some(window) = weak.upgrade() else { return };
        let data = window.global::<HistoryData>();
        let Some(shown) = slint::Model::row_data(&data.get_seats(), seat.max(0) as usize) else { return };
        let scan = data.get_picked().max(0) as usize;
        if let Some(action) = menu_action(scan, seat as usize, &shown.name, Tone::from_key(&shown.tone), &label) {
            a(action);
        }
    });
    let a = act.clone();
    data.on_undo(move || a(HistoryAction::Undo));
    let (a, weak) = (act.clone(), window.as_weak());
    data.on_delete_record(move || {
        if let Some(window) = weak.upgrade() {
            let picked = window.global::<HistoryData>().get_picked();
            if picked >= 0 {
                a(HistoryAction::Delete(picked as usize));
            }
        }
    });
    data.on_clear_records(move || act(HistoryAction::AskClear));
}
