//! 批量导入: the paste read as it is typed, the ticks, and 从剪贴板粘贴.

use std::cell::RefCell;
use std::rc::Rc;

use data::import::{ImportRow, Record};
use data::store::Store;
use slint::{ComponentHandle, PlatformError};

use super::{note, opened, send, About, Opened};
use crate::dialogs::{models, DialogAction};
use crate::ui_events::{Bus, UiEvent};
use crate::BatchAddDialog;

fn checked(rows: &[ImportRow]) -> Vec<Record> {
    let record = |row: &ImportRow| (row.name.clone(), row.tags.clone(), row.reason.clone(), row.target);
    rows.iter().filter(|row| row.checked).map(record).collect()
}

/// 批量导入's ticks set by hand, by the name's comparison form: they stay as the paste is edited.
pub type Picked = Rc<RefCell<std::collections::HashMap<String, bool>>>;

/// What 从剪贴板粘贴 puts in: the clipboard's text with its line ends as the box keeps them, or None when it has none.
fn clipboard_words() -> Option<String> {
    clipboard_text().map(|text| text.replace("\r\n", "\n")).filter(|text| !text.trim().is_empty())
}

#[cfg(all(windows, not(test)))]
fn clipboard_text() -> Option<String> {
    win::clipboard::get_text()
}

#[cfg(not(any(windows, test)))]
fn clipboard_text() -> Option<String> {
    None
}

#[cfg(test)]
use tests::clipboard_text;

/// Whether 导入 opens 确认导入 first, with 标签 to choose: what the button and the line beside it say.
fn show_step(ui: &BatchAddDialog, rows: &[ImportRow], catalog: &[String], game_words: &[String]) {
    ui.set_tags_next(!data::import::suggest_tags_with(&checked(rows), catalog, game_words).is_empty());
}

/// 批量导入: the paste read as it is typed; 导入 sends the rows left ticked. A row ticked or unticked by hand stays so
/// while the text changes around it.
pub fn batch(store: &Store, bus: &Bus, text: &str) -> Result<Opened, PlatformError> {
    let ui = BatchAddDialog::new()?;
    let rows = Rc::new(RefCell::new(Vec::new()));
    let picked: Picked = Rc::default();
    let paste = Rc::new(RefCell::new(text.to_string()));
    let entries: Vec<data::import::Entry> =
        store.entries.iter().map(|entry| {
            let tags: Vec<&str> = entry.tags.iter().map(String::as_str).collect();
            data::import::Entry::new(&entry.name, &entry.reason, &tags)
        }).collect();
    let elsewhere: Vec<data::import::Entry> =
        store.likes.iter().map(|like| data::import::Entry::new(&like.name, "", &[])).collect();
    let catalog = store.tag_catalog();
    let step = {
        let (catalog, game_words) = (catalog.clone(), store.settings.game_words.clone());
        Rc::new(move |ui: &BatchAddDialog, rows: &[ImportRow]| show_step(ui, rows, &catalog, &game_words))
    };
    let show = {
        let (weak, rows, picked) = (ui.as_weak(), rows.clone(), picked.clone());
        let step = step.clone();
        let timed = std::cell::Cell::new(false);
        move |text: &str| {
            let began = std::time::Instant::now();
            let mut planned = data::import::plan_import(text, &entries, &catalog, &elsewhere);
            let took = began.elapsed().as_secs_f64() * 1000.0;
            // The first read of a paste, and any slow one after an edit, in the log with how long it took.
            if (!timed.replace(true) && !text.trim().is_empty()) || took >= 200.0 {
                note(format!("批量导入: read {} rows against {} names in {took:.0} ms.", planned.len(), entries.len()));
            }
            for row in &mut planned {
                if let Some(&on) = picked.borrow().get(&common::text::fold(&row.name)) {
                    row.checked = on;
                }
            }
            *rows.borrow_mut() = planned;
            if let Some(ui) = weak.upgrade() {
                let rows = rows.borrow();
                models::fill_batch(&ui, &rows);
                step(&ui, &rows);
                let error = if data::import::is_export(text) {
                    "这是导出的数据文件，不能在这里导入"
                } else if rows.is_empty() && !text.trim().is_empty() {
                    "没有读到名字"
                } else {
                    ""
                };
                ui.set_error(error.into());
                ui.set_note("".into());
            }
        }
    };
    ui.set_text(text.into());
    show(text);
    let typed = paste.clone();
    ui.on_edited(move |text| {
        *typed.borrow_mut() = text.to_string();
        show(&text)
    });
    let weak = ui.as_weak();
    ui.on_clipboard(move || {
        let words = clipboard_words();
        if let Some(ui) = weak.upgrade() {
            ui.set_note(if words.is_none() { "剪贴板里没有文字" } else { "" }.into());
        }
        words.unwrap_or_default().into()
    });
    let (weak, held, hand, step_row) = (ui.as_weak(), rows.clone(), picked.clone(), step.clone());
    ui.on_toggled(move |row| {
        let mut rows = held.borrow_mut();
        // On 嘉宾 already: a player is on one list, so the row stays off.
        if let Some(row) = rows.get_mut(row.max(0) as usize).filter(|row| models::can_tick(row)) {
            row.checked = !row.checked;
            hand.borrow_mut().insert(common::text::fold(&row.name), row.checked);
        }
        if let Some(ui) = weak.upgrade() {
            models::fill_ticks(&ui, &rows);
            step_row(&ui, &rows);
        }
    });
    let (weak, held, hand) = (ui.as_weak(), rows.clone(), picked.clone());
    ui.on_toggled_all(move || {
        let mut rows = held.borrow_mut();
        // Everybody who can be ticked is: off with them all. Anybody left out: all in.
        let on = rows.iter().any(|row| models::can_tick(row) && !row.checked);
        for row in rows.iter_mut().filter(|row| models::can_tick(row)) {
            row.checked = on;
            hand.borrow_mut().insert(common::text::fold(&row.name), on);
        }
        if let Some(ui) = weak.upgrade() {
            models::fill_ticks(&ui, &rows);
            step(&ui, &rows);
        }
    });
    let (held, bus_import) = (rows.clone(), bus.clone());
    ui.on_import(move || bus_import.send(UiEvent::Dialog(DialogAction::ImportChecked(checked(&held.borrow())))));
    ui.on_closed(send(bus, DialogAction::Closed));
    // Anything pasted.
    let pasted = paste.clone();
    crate::modal::ways_out(&ui, send(bus, DialogAction::Closed), move || !pasted.borrow().trim().is_empty());
    opened(ui, bus, About::Batch(rows, paste, picked))
}

/// 批量导入 opened again on its own paste: the ticks as they were (a row per line, in order; extra ticks are left).
pub fn tick(store: &Store, opened: &Opened, ticks: &[bool]) {
    let (About::Batch(rows, _, picked), Some(ui)) = (&opened.about, opened.dialog::<BatchAddDialog>()) else { return };
    let mut rows = rows.borrow_mut();
    if rows.len() != ticks.len() {
        return;
    }
    for (row, on) in rows.iter_mut().zip(ticks) {
        if row.checked != *on {
            picked.borrow_mut().insert(common::text::fold(&row.name), *on);
        }
        row.checked = *on;
    }
    models::fill_ticks(ui, &rows);
    show_step(ui, &rows, &store.tag_catalog(), &store.settings.game_words);
}

#[cfg(test)]
#[path = "batch_tests.rs"]
mod tests;
