//! The main window with its pages, filled from data::Store, and what the player does there turned into
//! [`UiEvent`]s: the store-side ones done here, the dialogs opened here, the rest handed to the runner.

#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use chrono::{DateTime, FixedOffset, Local};
use data::store::Store;
use slint::ComponentHandle;

use app::wiring::preview_play::{self, ScenePreview};

use crate::guests::model::{Lists, Page as GuestsModel};
use crate::guests::view::GuestsView;
use crate::history::{self, HistoryAction};
use crate::list::{bind, ops, ListAction};
use crate::settings::rows::SettingsState;
use crate::shell::{ShellAction, ShellModel};
use crate::ui_dialogs::{self, About, Opened};
use crate::ui_events::{dialog_for, Bus, Dialog, NameSave, UiEvent, Yes};
use crate::{ConfirmDialog, DisclaimerDialog, MainWindow};

pub type Shared = Rc<RefCell<Store>>;

fn now() -> DateTime<FixedOffset> {
    Local::now().fixed_offset()
}

fn lists(store: &Store) -> Lists<'_> {
    Lists {
        likes: &store.likes,
        combos: &store.combos,
        me: &store.me,
        player_name: &store.settings.player_name,
        scans: &store.scans,
    }
}

/// The main window and the pages' state.
pub struct MainUi {
    pub window: MainWindow,
    pub bus: Bus,
    store: Shared,
    list: bind::Page,
    undo: RefCell<ops::Undo>,
    guests: GuestsView,
    /// The 嘉宾 as they were before the change the 嘉宾 toast's 撤销 takes back, and that toast's timer.
    guests_undo: RefCell<Option<GuestsBefore>>,
    guests_toast: slint::Timer,
    history: RefCell<history::View>,
    /// What 记录's toast's 撤销 takes back (a ♥: the 嘉宾, a 🚫: the 黑名单), and that toast's timer.
    history_undo: std::cell::Cell<Option<SeatAdded>>,
    history_toast: slint::Timer,
    /// The dialogs open now, kept alive while they show.
    dialogs: RefCell<Vec<Box<dyn std::any::Any>>>,
    /// The dialog open now that answers on the bus (添加, 批量导入, 嘉宾, 组合, 场景管理, the guides).
    current: RefCell<Option<Opened>>,
    /// What the yes of the question open now does.
    asking: Rc<RefCell<Option<Yes>>>,
    version: String,
    /// Under the hotkey box: a key another program holds (Runner::hotkey_note).
    hotkey_note: RefCell<String>,
    /// 导出's last word, under 设置's 导出日志 row.
    export_note: RefCell<String>,
    /// The hotkey box waits for a key (BeginHotkey until a key is taken or Escape), and what is wrong with the last.
    hotkey_waiting: std::cell::Cell<bool>,
    key_note: RefCell<String>,
    /// A check's problem, over the pill until checks work again (Flow::problem).
    problem: RefCell<Option<app::wiring::flow::Problem>>,
    /// 直播姬's state beside 直播模式 (_check_stream_setup), as last looked at.
    livehime: RefCell<Option<crate::stream::LivehimeState>>,
    /// The scene in the open dialog's preview, its frames on `preview_timer`, and what happened for the log.
    preview: Rc<RefCell<ScenePreview>>,
    preview_timer: slint::Timer,
    /// 场景管理's ▶ 播放 / ⏸ 暂停, on the seconds since the window opened, and the sounds it asks of the runner.
    play_button: RefCell<preview_play::PlayButton>,
    tunes: RefCell<Vec<preview_play::TuneAsk>>,
    opened_at: std::time::Instant,
    notes: RefCell<Vec<String>>,
}

impl MainUi {
    pub fn new(store: Shared, version: &str) -> Result<MainUi, slint::PlatformError> {
        let window = MainWindow::new()?;
        let bus = Bus::default();
        crate::shell::connect(&window, bus.sender(UiEvent::Shell));
        history::connect(&window, bus.sender(UiEvent::History));
        let list = bind::Page::new(&window);
        let searched = store.clone();
        let guests = GuestsView::new(&window, bus.sender(UiEvent::Guests), move |text| {
            GuestsModel::build(&lists(&searched.borrow()), text, now())
        });
        let settings = bus.clone();
        window.on_settings_chosen(move |row, value| {
            if let Some(action) = crate::settings::action(&row, Some(&value)) {
                settings.send(UiEvent::Settings(action));
            }
        });
        let settings = bus.clone();
        window.on_settings_pressed(move |row| {
            if let Some(action) = crate::settings::action(&row, None) {
                settings.send(UiEvent::Settings(action));
            }
        });
        let ui = MainUi {
            window,
            bus,
            store,
            list,
            undo: RefCell::default(),
            guests,
            guests_undo: RefCell::default(),
            guests_toast: slint::Timer::default(),
            history: RefCell::default(),
            history_undo: std::cell::Cell::new(None),
            history_toast: slint::Timer::default(),
            dialogs: RefCell::default(),
            current: RefCell::default(),
            asking: Rc::default(),
            version: version.to_string(),
            hotkey_note: RefCell::default(),
            export_note: RefCell::default(),
            hotkey_waiting: std::cell::Cell::new(false),
            key_note: RefCell::default(),
            problem: RefCell::default(),
            livehime: RefCell::default(),
            preview: Rc::new(RefCell::new(ScenePreview::new(preview_play::lobby(
                &app::wiring::assemble::assets_dir(app::wiring::startup::install_root().as_deref()).join("sample-lobby.jpg"),
            )))),
            preview_timer: slint::Timer::default(),
            play_button: RefCell::default(),
            tunes: RefCell::default(),
            opened_at: std::time::Instant::now(),
            notes: RefCell::default(),
        };
        ui.refresh();
        Ok(ui)
    }

    /// Every page from the store as it is now.
    pub fn refresh(&self) {
        let store = self.store.borrow();
        let mut model = ShellModel::from_settings(&store.settings);
        model.version = self.version.clone();
        let key_note = self.key_note.borrow();
        model.hotkey_note = if key_note.is_empty() { self.hotkey_note.borrow().clone() } else { key_note.clone() };
        model.hotkey_waiting = self.hotkey_waiting.get();
        model.blacklist_count = store.entries.len();
        model.guests_count = store.likes.len();
        model.page = crate::shell::Page::from_index(self.window.get_page()).unwrap_or(model.page);
        model.show_problem(self.problem.borrow().as_ref());
        model.stream = crate::shell::stream_state(model.stream_on, self.livehime.borrow().as_ref());
        crate::shell::apply(&self.window, &model);
        history::fill(&self.window, &store, &self.history.borrow(), now());
        self.list.refresh(&self.window, &store);
        self.guests.show(&self.window, &lists(&store), now());
        let mut state = SettingsState::new(&store.settings, false, cfg!(windows), &self.version);
        state.export_note = self.export_note.borrow().clone();
        crate::settings::model::show_settings_main(&self.window, &state);
    }

    /// The check flow's problem, shown in the pill when it changes (the 50 ms timer hands it over every turn). Returns
    /// the pill's words when they changed.
    pub fn show_problem(&self, problem: Option<&app::wiring::flow::Problem>) -> Option<String> {
        if self.problem.borrow().as_ref() == problem {
            return None;
        }
        *self.problem.borrow_mut() = problem.cloned();
        let mut model = ShellModel::from_settings(&self.store.borrow().settings);
        model.show_problem(problem);
        crate::shell::apply_status(&self.window, &model);
        Some(model.status_text)
    }

    /// 直播姬's state, looked at every 2 s while 直播模式 is on (None: off, or no 直播姬 log): the row's words change
    /// only when it does. Returns the new state's key for the log ("" says nothing).
    pub fn show_livehime(&self, state: Option<crate::stream::LivehimeState>) -> Option<&'static str> {
        if *self.livehime.borrow() == state {
            return None;
        }
        let key = state.as_ref().map(|s| s.key()).unwrap_or_default();
        let on = !self.store.borrow().settings.stream_mode.is_empty();
        let shown = crate::shell::stream_state(on, state.as_ref());
        *self.livehime.borrow_mut() = state;
        let (words, ok) = shown.as_ref().map(|s| (s.words.as_str(), s.ok)).unwrap_or(("", false));
        self.window.set_stream_state(words.into());
        self.window.set_stream_ok(ok);
        Some(key)
    }

    /// 使用声明 to agree to, over the window, when this data folder has not agreed yet (show_first_run_guide): no
    /// check starts before it. The answer goes to the runner as AnswerDisclaimer; closing it declines.
    pub fn ask_disclaimer(&self) {
        if self.store.borrow().settings.disclaimer_accepted {
            return;
        }
        let Ok(card) = DisclaimerDialog::new() else { return };
        card.set_asking(true);
        let (bus, weak) = (self.bus.clone(), card.as_weak());
        card.on_answered(move |yes| {
            bus.send(UiEvent::Shell(ShellAction::AnswerDisclaimer(yes)));
            if let Some(card) = weak.upgrade() {
                let _ = card.hide();
            }
        });
        let (bus, weak) = (self.bus.clone(), card.as_weak());
        card.on_closed(move || {
            bus.send(UiEvent::Shell(ShellAction::AnswerDisclaimer(false)));
            if let Some(card) = weak.upgrade() {
                let _ = card.hide();
            }
        });
        ui_dialogs::set_host(self.window.window());
        if card.show().is_ok() {
            ui_dialogs::place(card.window());
            self.dialogs.borrow_mut().push(Box::new(card));
        }
    }

    /// Whether the hotkey box waits for a key (the hotkeys are let go meanwhile, so the key reaches the box).
    pub fn hotkey_waiting(&self) -> bool {
        self.hotkey_waiting.get()
    }

    /// A key pressed in the waiting box (MainWindow._take_hotkey): a good one becomes 检查's hotkey and ends the wait;
    /// a wrong one is said under the box, which keeps waiting.
    fn take_hotkey(&self, store: &mut Store, pressed: crate::shell::Pressed, modifiers: &[win::hotkey::Modifier]) -> bool {
        use crate::shell::Pressed;
        let key = match pressed {
            Pressed::Modifier => return false,
            Pressed::Escape => {
                self.hotkey_waiting.set(false);
                self.key_note.borrow_mut().clear();
                return true;
            }
            Pressed::Key(key) => key,
        };
        match win::hotkey::take_key(key.as_deref(), modifiers, &store.settings.effect_hotkey) {
            Ok(display) => {
                let kept = store.settings.hotkey.clone();
                let note = adopt_hotkey(store, display.clone(), key_free);
                if !note.is_empty() {
                    self.notes.borrow_mut().push(format!("Hotkey {display} did not register; {kept} is kept."));
                }
                self.hotkey_waiting.set(false);
                *self.key_note.borrow_mut() = note.to_string();
            }
            Err(note) => *self.key_note.borrow_mut() = note.to_string(),
        }
        true
    }

    /// ♥, 🚫 and 复制名字 on a 记录 seat, and 撤销 on 记录's toast (ui._like_seat, _ban_seat, _copy_text): whether the
    /// lists changed. 🚫 is 添加's save with no 原因 or 标签 (移到黑名单 asked first for a 嘉宾's name).
    fn seat_act(&self, action: &HistoryAction) -> bool {
        match action {
            HistoryAction::AddSeat { scan, seat, like: false } => {
                let Some(name) = history::stranger(&self.store.borrow(), *scan, *seat) else { return false };
                let save = NameSave { name, tags: Vec::new(), detail: String::new(), edit: None };
                if self.store.borrow().like_index(&save.name).is_some() {
                    let yes = Yes::MoveToList(save);
                    let body = question(&self.store.borrow(), &yes);
                    self.open(Dialog::Confirm { heading: "移到黑名单".into(), body, confirm: "移到黑名单".into(), yes });
                    return false;
                }
                let count = self.store.borrow().entries.len();
                self.save_name(&save);
                let store = self.store.borrow();
                if store.entries.len() > count {
                    let added = store.entry_index(&save.name).map(|at| store.entries[at].name.clone()).unwrap_or(save.name);
                    let say = format!("已加入黑名单「{}」", ops::listed(&store, &added));
                    drop(store);
                    self.say_history(&say, Some(SeatAdded::Ban));
                }
                true
            }
            HistoryAction::AddSeat { scan, seat, like: true } => {
                let before = GuestsBefore::of(&self.store.borrow());
                let done = history::like_seat(&mut self.store.borrow_mut(), *scan, *seat);
                match done {
                    Ok(Some((say, true))) => {
                        self.drop_guests_undo();
                        *self.guests_undo.borrow_mut() = Some(before);
                        self.say_history(&say, Some(SeatAdded::Like));
                        true
                    }
                    Ok(Some((say, false))) => {
                        self.say_history(&say, None);
                        false
                    }
                    Ok(None) => false,
                    Err(error) => {
                        eprintln!("save: {error}");
                        false
                    }
                }
            }
            HistoryAction::CopySeat { scan, seat } => {
                let Some((text, say)) = history::copy(&self.store.borrow(), *scan, *seat) else { return false };
                #[cfg(windows)]
                let copied = win::clipboard::set_text(&text);
                #[cfg(not(windows))]
                let copied = !text.is_empty();
                self.say_history(if copied { &say } else { "复制失败，再试一次" }, None);
                false
            }
            HistoryAction::Undo => {
                let restored = match self.history_undo.take() {
                    Some(SeatAdded::Like) => match self.guests_undo.borrow_mut().take() {
                        Some(before) => before.put_back(&mut self.store.borrow_mut()),
                        None => return false,
                    },
                    Some(SeatAdded::Ban) => {
                        let mut store = self.store.borrow_mut();
                        let undone = self.list.apply(&mut store, &mut self.undo.borrow_mut(), &ListAction::Undo).map(|_| ());
                        self.list.drop_toast(&self.window);
                        undone
                    }
                    None => return false,
                };
                if let Err(error) = restored {
                    eprintln!("undo: {error}");
                }
                self.say_history("已撤销", None);
                true
            }
            _ => false,
        }
    }

    /// A toast at the foot of 记录 (ui._say), with 撤销 for what `undo` names.
    fn say_history(&self, text: &str, undo: Option<SeatAdded>) {
        self.history_undo.set(undo);
        let data = self.window.global::<crate::HistoryData>();
        data.set_notice(text.into());
        data.set_notice_undo(undo.is_some());
        let window = self.window.as_weak();
        self.history_toast.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(bind::toast_ms(undo.is_some())), move || {
            if let Some(window) = window.upgrade() {
                let data = window.global::<crate::HistoryData>();
                data.set_notice("".into());
                data.set_notice_undo(false);
            }
        });
    }

    /// A toast at the foot of 嘉宾 (ui._say) that goes after a few seconds.
    fn say_guests(&self, text: &str) {
        self.guests_toast_for(text, false);
    }

    /// The toast after a change 撤销 can take back (ui_likes._done): `before` is what it puts back.
    fn say_guests_undo(&self, text: &str, before: GuestsBefore) {
        *self.guests_undo.borrow_mut() = Some(before);
        self.guests_toast_for(text, true);
    }

    fn guests_toast_for(&self, text: &str, undo: bool) {
        let bridge = self.window.global::<crate::GuestsBridge>();
        bridge.set_notice(text.into());
        bridge.set_notice_undo(undo);
        let window = self.window.as_weak();
        let ms = bind::toast_ms(undo);
        self.guests_toast.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(ms), move || {
            if let Some(window) = window.upgrade() {
                let bridge = window.global::<crate::GuestsBridge>();
                bridge.set_notice("".into());
                bridge.set_notice_undo(false);
            }
        });
    }

    /// A 嘉宾 or 组合 changed with no 撤销 of its own: an older 撤销 would put it back too, so it goes (toast.drop).
    fn drop_guests_undo(&self) {
        if self.guests_undo.borrow_mut().take().is_some() {
            let bridge = self.window.global::<crate::GuestsBridge>();
            if bridge.get_notice_undo() {
                self.guests_toast.stop();
                bridge.set_notice("".into());
                bridge.set_notice_undo(false);
            }
        }
    }

    /// 撤销 on the 嘉宾 toast (ui_likes._put_back, _combos_back).
    fn undo_guests(&self) -> bool {
        let Some(before) = self.guests_undo.borrow_mut().take() else { return false };
        let restored = before.put_back(&mut self.store.borrow_mut());
        if let Err(error) = restored {
            eprintln!("undo: {error}");
        }
        self.say_guests("已撤销");
        true
    }

    /// 导出's note, shown at once when it changed.
    pub fn set_export_note(&self, note: &str) {
        if *self.export_note.borrow() != note {
            *self.export_note.borrow_mut() = note.to_string();
            self.refresh();
        }
    }

    /// The hotkey box's note, shown at once when it changed.
    pub fn set_hotkey_note(&self, note: &str) {
        if *self.hotkey_note.borrow() != note {
            *self.hotkey_note.borrow_mut() = note.to_string();
            self.refresh();
        }
    }

    /// Drains what the player did: the store-side part is done here and the dialogs opened; what is left (the
    /// header's and 检查's actions, the app-side settings, sounds, the update) goes back to the runner.
    pub fn pump(&self) -> Vec<UiEvent> {
        let mut events = self.bus.drain();
        let listed = {
            let mut store = self.store.borrow_mut();
            self.list.handle(&self.window, &mut store, &mut self.undo.borrow_mut()).unwrap_or_default()
        };
        events.extend(listed.into_iter().map(UiEvent::List));
        let mut left = Vec::new();
        let mut changed = false;
        for event in events {
            if let UiEvent::History(seat @ HistoryAction::Seat { .. }) = &event {
                // 记录's seats: the entry's or 嘉宾's dialog, or nothing for a seat on neither list (never the runner).
                let dialog = crate::ui_events::seat_dialog(seat, &self.store.borrow());
                if let Some(dialog) = dialog {
                    self.open(dialog);
                }
                continue;
            }
            let asked = crate::ui_events::first_ask(&event, &self.store.borrow().settings);
            if let Some((dialog, held)) = asked {
                self.open(dialog);
                if held {
                    // The panel goes back to the store's 基础模式 meanwhile; the yes sends AgreeFullMode.
                    changed = true;
                    continue;
                }
            }
            let store = self.store.clone();
            let questions = move |yes: &Yes| question(&store.borrow(), yes);
            if let Some(dialog) = dialog_for(&event, &questions) {
                // 发现新版本 needs the release the runner holds.
                if dialog == Dialog::Update {
                    left.push(event);
                } else {
                    self.open(dialog);
                }
                continue;
            }
            let answered = self.answer(&event);
            match answered.or_else(|| self.apply(&event)) {
                Some(true) => changed = true,
                Some(false) => {}
                None => left.push(event),
            }
        }
        if changed {
            self.refresh();
        }
        left
    }

    /// The store's part of an event: Some(changed) when done here, None for the runner.
    fn apply(&self, event: &UiEvent) -> Option<bool> {
        if let UiEvent::SaveMoved(save) = event {
            return Some(self.save_name(save));
        }
        if let UiEvent::History(action @ (HistoryAction::AddSeat { .. } | HistoryAction::CopySeat { .. } | HistoryAction::Undo)) =
            event
        {
            return Some(self.seat_act(action));
        }
        let mut store = self.store.borrow_mut();
        match event {
            UiEvent::History(HistoryAction::Pick(scan)) => self.history.borrow_mut().picked = *scan,
            UiEvent::History(HistoryAction::ToggleDay(day)) => {
                let closed = &mut self.history.borrow_mut().closed;
                if !closed.remove(day) {
                    closed.insert(day.clone());
                }
            }
            UiEvent::History(HistoryAction::Delete(scan)) => store.remove_scan(*scan),
            UiEvent::History(HistoryAction::Clear) => {
                store.clear_scans();
                self.history.borrow_mut().picked = 0;
            }
            UiEvent::List(action @ (ListAction::Clear | ListAction::RemoveTag(_) | ListAction::Delete(_))) => {
                let outcome = self.list.apply(&mut store, &mut self.undo.borrow_mut(), action).ok()?;
                match outcome {
                    Some(outcome) if !outcome.say.is_empty() => self.list.say(&self.window, &outcome),
                    // A tag removed: an older 撤销 would put back too much.
                    _ if !self.undo.borrow().can_undo() => self.list.drop_toast(&self.window),
                    _ => {}
                }
            }
            UiEvent::Settings(action) => match crate::settings::apply(&mut store, action.clone()).ok()? {
                crate::settings::Applied::Saved => {}
                crate::settings::Applied::ForApp(crate::settings::Action::Reset) => {
                    // 清空数据: the store is new; nothing older can be put back. The runner does the app's side.
                    self.undo.borrow_mut().drop_it();
                    *self.history.borrow_mut() = history::View::default();
                    return None;
                }
                // 静音 / 播放 reach the runner's player too (it redraws the pages after).
                crate::settings::Applied::SavedForApp(_) | crate::settings::Applied::ForApp(_) => return None,
            },
            UiEvent::Shell(ShellAction::RenamePlayer(name)) => {
                store.settings.player_name = name.clone();
                store.save_settings().ok()?;
            }
            UiEvent::Shell(ShellAction::PageShown(_)) => {}
            UiEvent::List(ListAction::Copy { text, say }) => {
                // 复制名字 / 复制名单 (ui._copy_text): the clipboard, then the toast.
                #[cfg(windows)]
                let copied = win::clipboard::set_text(text);
                #[cfg(not(windows))]
                let copied = !text.is_empty();
                let words = if copied { say.as_str() } else { "复制失败，再试一次" };
                self.window.global::<crate::ListData>().set_notice(words.into());
                return Some(false);
            }
            UiEvent::Guests(crate::guests::GuestAction::Say(text)) => {
                // ui._say on 嘉宾 (添加组合 with fewer than two 嘉宾).
                self.say_guests(text);
                return Some(false);
            }
            UiEvent::Guests(crate::guests::GuestAction::Undo) => {
                drop(store);
                return Some(self.undo_guests());
            }
            UiEvent::Guests(action) => {
                // 删除, 删除组合, 复制名字, 置顶, a dragged row, 复制名单 (ui_likes.py): the store, then the toast.
                use crate::guests::GuestAction as A;
                let before = GuestsBefore::of(&store);
                let done = crate::guests::effect(&mut store, action)?.ok()?;
                drop(store);
                if done.changed {
                    if matches!(action, A::DeleteGuest(_) | A::DeleteCombo(_) | A::Clear) {
                        self.say_guests_undo(&done.say, before);
                        return Some(true);
                    }
                    self.drop_guests_undo();
                }
                if let Some(text) = &done.copy {
                    #[cfg(windows)]
                    let _ = win::clipboard::set_text(text);
                    #[cfg(not(windows))]
                    let _ = text;
                }
                if !done.say.is_empty() {
                    self.say_guests(&done.say);
                }
                return Some(done.changed);
            }
            UiEvent::Shell(ShellAction::BeginHotkey) => {
                self.hotkey_waiting.set(true);
                self.key_note.borrow_mut().clear();
            }
            UiEvent::Shell(ShellAction::TakeHotkey { text, ctrl, alt, shift, win: meta }) => {
                use win::hotkey::Modifier;
                let held = [(*ctrl, Modifier::Ctrl), (*alt, Modifier::Alt), (*shift, Modifier::Shift), (*meta, Modifier::Win)];
                let modifiers: Vec<Modifier> = held.iter().filter(|(on, _)| *on).map(|(_, m)| *m).collect();
                return Some(self.take_hotkey(&mut store, crate::shell::pressed_key(text), &modifiers));
            }
            _ => return None,
        }
        Some(true)
    }

    /// Opens a dialog over the window; its answer comes back on the bus.
    fn open(&self, dialog: Dialog) {
        ui_dialogs::set_host(self.window.window());
        let shown: Result<Box<dyn std::any::Any>, slint::PlatformError> = match dialog {
            Dialog::Confirm { heading, body, confirm, yes } => (|| {
                let ask = ConfirmDialog::new()?;
                ask.set_heading(heading.into());
                ask.set_body(body.into());
                ask.set_confirm(confirm.into());
                ask.set_danger(yes.danger());
                if yes == Yes::FullMode {
                    // ConfirmDialog.ask(..., cancel=...): no danger, the safe choice named.
                    ask.set_cancel(crate::ui_events::FULL_CONSENT.3.into());
                }
                *self.asking.borrow_mut() = Some(yes);
                let (bus, asking, weak) = (self.bus.clone(), self.asking.clone(), ask.as_weak());
                ask.on_answered(move |yes| {
                    let wanted = asking.borrow_mut().take().filter(|_| yes);
                    if let Some(event) = wanted.as_ref().and_then(Yes::event) {
                        bus.send(event);
                    }
                    if let Some(ask) = weak.upgrade() {
                        let _ = ask.hide();
                    }
                });
                let weak = ask.as_weak();
                ask.on_closed(move || {
                    if let Some(ask) = weak.upgrade() {
                        let _ = ask.hide();
                    }
                });
                ask.show()?;
                ui_dialogs::place(ask.window());
                Ok(Box::new(ask) as Box<dyn std::any::Any>)
            })(),
            Dialog::Disclaimer => (|| {
                let card = DisclaimerDialog::new()?;
                card.set_asking(false);
                // 知道了 answers too: without this the button did nothing.
                let answered = card.as_weak();
                card.on_answered(move |_| {
                    if let Some(card) = answered.upgrade() {
                        let _ = card.hide();
                    }
                });
                let weak = card.as_weak();
                card.on_closed(move || {
                    if let Some(card) = weak.upgrade() {
                        let _ = card.hide();
                    }
                });
                card.show()?;
                ui_dialogs::place(card.window());
                Ok(Box::new(card) as Box<dyn std::any::Any>)
            })(),
            other => {
                let made = {
                    let store = self.store.borrow();
                    match other {
                        Dialog::AddName { tag } => ui_dialogs::add_name(&store, &self.bus, &tag, None),
                        Dialog::EditName(index) => ui_dialogs::add_name(&store, &self.bus, "", Some(index)),
                        Dialog::BatchAdd => ui_dialogs::batch(&store, &self.bus, ""),
                        Dialog::Guest(index) => ui_dialogs::guest(&store, &self.bus, index, false),
                        Dialog::EditMe => ui_dialogs::guest(&store, &self.bus, None, true),
                        Dialog::Combo(index) => ui_dialogs::combo(&store, &self.bus, index),
                        Dialog::SceneManager => ui_dialogs::scenes(&store, &self.bus),
                        Dialog::GameWords => ui_dialogs::game_words(&store, &self.bus),
                        Dialog::DisplayGuide => ui_dialogs::display_guide(&self.bus),
                        Dialog::StreamGuide => ui_dialogs::stream_guide(&self.bus),
                        _ => return,
                    }
                };
                self.show_current(made);
                return;
            }
        };
        match shown {
            Ok(dialog) => self.dialogs.borrow_mut().push(dialog),
            Err(error) => eprintln!("dialog: {error}"),
        }
    }
}

impl MainUi {
    /// Puts `made` in place of the dialog open now.
    fn show_current(&self, made: Result<Opened, slint::PlatformError>) {
        self.close_current();
        match made {
            Ok(opened) => *self.current.borrow_mut() = Some(opened),
            Err(error) => eprintln!("dialog: {error}"),
        }
    }

    fn close_current(&self) {
        self.preview_timer.stop();
        self.preview.borrow_mut().stop();
        self.settle_tune();
        if let Some(opened) = self.current.borrow_mut().take() {
            (opened.close)();
        }
    }

    /// What the open dialog is about, if any.
    pub fn about(&self) -> Option<About> {
        self.current.borrow().as_ref().map(|opened| opened.about.clone())
    }

    /// The sounds ▶ 播放 asked for since the last look, for the runner's player, taken once. ⏸ 暂停 turns back to ▶ at
    /// the scene's end here too.
    pub fn tunes(&self) -> Vec<preview_play::TuneAsk> {
        let sounding = self.play_button.borrow().sounding(self.seconds());
        self.show_sounding(sounding);
        std::mem::take(&mut *self.tunes.borrow_mut())
    }

    fn seconds(&self) -> f64 {
        self.opened_at.elapsed().as_secs_f64()
    }

    /// 场景管理's button as ⏸ 暂停 or ▶ 播放.
    fn show_sounding(&self, on: bool) {
        let label = self.current.borrow().as_ref().and_then(|opened| opened.sounding.clone());
        if let Some(label) = label {
            label(on);
        }
    }

    /// Anything but ▶ 播放 in the preview: ▶'s music stops, the button reads ▶ again (ui_effects._settle).
    fn settle_tune(&self) {
        let stop = self.play_button.borrow_mut().settle(self.seconds());
        self.tunes.borrow_mut().extend(stop);
        self.show_sounding(false);
    }

    /// What happened that the log should keep (each preview click's outcome), taken once.
    pub fn notes(&self) -> Vec<String> {
        let mut notes = std::mem::take(&mut *self.notes.borrow_mut());
        notes.append(&mut self.preview.borrow_mut().notes);
        notes
    }

    /// A 播放 / 预览 click in the open dialog: the scene plays in its preview. None for any other event.
    fn preview_click(&self, event: &UiEvent) -> Option<String> {
        use crate::guestedit::{ComboAction as C, GuestAction as G, SceneAction as S};
        let mut preview = self.preview.borrow_mut();
        let (what, played) = match event {
            UiEvent::GuestEdit(G::Play(key)) | UiEvent::Combo(C::Play(key)) | UiEvent::Scenes(S::Show(key)) => {
                // A click plays its scene quietly: ▶'s music stops.
                self.settle_tune();
                (key.clone(), preview.start(crate::guestedit::shown(key)))
            }
            UiEvent::GuestEdit(G::Replay) | UiEvent::Combo(C::Replay) => ("replay".into(), preview.restart()),
            UiEvent::Scenes(S::Play) => {
                let key = preview.key().map(str::to_string).unwrap_or_else(|| self.store.borrow().settings.quick_scene.clone());
                let shown = crate::guestedit::shown(&key).to_string();
                let now = self.seconds();
                let (press, tune) = self.play_button.borrow_mut().press(&shown, now, stage::clock::duration(&shown));
                match press {
                    preview_play::Press::Pause(at) | preview_play::Press::GoOn(at) => {
                        if matches!(press, preview_play::Press::Pause(_)) {
                            preview.hold();
                        } else {
                            preview.go();
                        }
                        self.tunes.borrow_mut().push(tune);
                        self.show_sounding(matches!(press, preview_play::Press::GoOn(_)));
                        return Some(format!("Preview {key}: {press:?} at {at:.1} s, with its 配乐"));
                    }
                    preview_play::Press::Start => {
                        let played = preview.start(&shown);
                        if played.is_ok() {
                            // The scene's 配乐 with it, at that 场景's 音量 (ui_effects._scene_started).
                            self.tunes.borrow_mut().push(tune);
                            self.show_sounding(true);
                        } else {
                            self.play_button.borrow_mut().settle(now);
                        }
                        (format!("{key} (▶ 播放, with its 配乐)"), played)
                    }
                }
            }
            _ => return None,
        };
        drop(preview);
        let set = self.current.borrow().as_ref().and_then(|opened| opened.frame.clone());
        match (&played, set) {
            (Ok(_), Some(set)) => {
                let preview = self.preview.clone();
                self.preview_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(33), move || {
                    if let Some(rgba) = preview.borrow_mut().frame() {
                        let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                            &rgba,
                            preview_play::WIDTH,
                            preview_play::HEIGHT,
                        );
                        set(slint::Image::from_rgba8(buffer));
                    }
                });
                Some(format!("Preview {what}: playing, {}", played.unwrap_or_default()))
            }
            (Ok(_), None) => Some(format!("Preview {what}: not played: this dialog has no preview")),
            (Err(error), _) => Some(format!("Preview {what}: not played: {error}")),
        }
    }

    /// A dialog's answer: Some(changed) when done here, None for the runner (sounds, hotkeys) or not an answer.
    fn answer(&self, event: &UiEvent) -> Option<bool> {
        use crate::dialogs::DialogAction as D;
        use crate::guestedit::{ComboAction as C, GuestAction as G, SceneAction as S};
        let about = self.about()?;
        if let Some(note) = self.preview_click(event) {
            self.notes.borrow_mut().push(note);
            return Some(false);
        }
        let saved = |result: std::io::Result<()>| {
            if let Err(error) = result {
                eprintln!("save: {error}");
            }
        };
        match (event, about) {
            (UiEvent::Dialog(D::SaveName { name, tags, detail }), About::Name(edit)) => {
                self.close_current();
                let save = NameSave { name: name.clone(), tags: tags.clone(), detail: detail.clone(), edit };
                if self.store.borrow().like_index(name).is_some() {
                    // A player is on one list: the 嘉宾 moves over only when asked (ui._take_from_likes).
                    let yes = Yes::MoveToList(save);
                    let body = question(&self.store.borrow(), &yes);
                    self.open(Dialog::Confirm { heading: "移到黑名单".into(), body, confirm: "移到黑名单".into(), yes });
                    return Some(false);
                }
                return Some(self.save_name(&save));
            }
            (UiEvent::Dialog(D::DeleteName), About::Name(Some(index))) => {
                self.close_current();
                return self.apply(&UiEvent::List(ListAction::Delete(index)));
            }
            (UiEvent::Dialog(D::ImportChecked(records)), About::Batch(..)) => {
                let found = ui_dialogs::suggestions(&self.store.borrow(), records);
                if let Some(found) = found {
                    self.show_current(ui_dialogs::suggest(&self.bus, records.clone(), found));
                    return Some(false);
                }
                self.import(records);
            }
            (UiEvent::Dialog(D::ImportWithTags(records)), About::Suggest(..)) => self.import(records),
            (UiEvent::Dialog(D::BackToPaste), About::Suggest(records, _)) => {
                let text = records.iter().map(|record| record.0.clone()).collect::<Vec<_>>().join("\n");
                let made = ui_dialogs::batch(&self.store.borrow(), &self.bus, &text);
                self.show_current(made);
                return Some(false);
            }
            (UiEvent::Dialog(D::SetGameWords(words)), About::GameWords) => {
                // 游戏词: saved at once, the dialog stays open; 设置's 游戏词 row shows the new count.
                saved(self.store.borrow_mut().set_game_words(words.clone()));
                return Some(true);
            }
            (UiEvent::Dialog(D::Closed), _) | (UiEvent::GuestEdit(G::Close), _) | (UiEvent::Combo(C::Close), _) => {}
            (UiEvent::Scenes(S::Close), _) => {}
            (UiEvent::Scenes(S::Volume(key, volume)), About::Scenes) => {
                // 音量 let go (ui_effects._on_volume, _volume_set): saved, and a moment of the 场景 at it in place of ▶'s music.
                self.settle_tune();
                let mut store = self.store.borrow_mut();
                store.set_scene_volume(key, i64::from(*volume));
                if let Err(error) = store.save_settings() {
                    eprintln!("save: {error}");
                }
                drop(store);
                self.notes.borrow_mut().push(format!("场景管理: {key} 音量 {volume}%"));
                self.tunes.borrow_mut().push(preview_play::TuneAsk::Taste { key: key.clone() });
                return Some(false);
            }
            (UiEvent::GuestEdit(G::Save { name, nickname, reason, scenes }), about) => {
                let mut store = self.store.borrow_mut();
                let scenes = &ui_dialogs::to_store(scenes);
                let before = GuestsBefore::of(&store);
                match about {
                    About::Me => saved(store.set_me(scenes)),
                    About::Guest(Some(index)) => {
                        saved(store.update_like(index, name, nickname, reason, scenes).map(drop));
                        drop(store);
                        self.drop_guests_undo();
                    }
                    // 添加嘉宾: 「昵称 or name」加进嘉宾了, with 撤销 (ui_likes.add_one).
                    _ => match store.add_like(name, nickname, reason, scenes) {
                        Ok(Some(like)) => {
                            drop(store);
                            let shown = if like.nickname.is_empty() { like.name } else { like.nickname };
                            self.say_guests_undo(&format!("「{shown}」加进嘉宾了"), before);
                        }
                        Ok(None) => {}
                        Err(error) => eprintln!("save: {error}"),
                    },
                }
            }
            (UiEvent::GuestEdit(G::Delete), About::Guest(Some(index))) => {
                // 删除 in 编辑嘉宾 is the list's 删除: its toast and 撤销.
                self.close_current();
                return self.apply(&UiEvent::Guests(crate::guests::GuestAction::DeleteGuest(index)));
            }
            (UiEvent::Combo(C::Delete), About::Combo(Some(at))) => {
                self.close_current();
                return self.apply(&UiEvent::Guests(crate::guests::GuestAction::DeleteCombo(at)));
            }
            (UiEvent::Combo(action @ (C::Save { .. } | C::Delete)), About::Combo(index)) => {
                let mut store = self.store.borrow_mut();
                let mut combos = store.combos.clone();
                match (action, index) {
                    (C::Save { names, scenes }, None) => combos.push(data::store::Combo { names: names.clone(), scenes: ui_dialogs::to_store(scenes) }),
                    (C::Save { names, scenes }, Some(at)) if at < combos.len() => {
                        combos[at] = data::store::Combo { names: names.clone(), scenes: ui_dialogs::to_store(scenes) };
                    }
                    _ => {}
                }
                saved(store.set_combos(combos));
                drop(store);
                self.drop_guests_undo();
            }
            _ => return None,
        }
        self.close_current();
        Some(true)
    }

    /// 添加 / 编辑's save (ui._add_by_dialog, _edit_entry), once a 嘉宾 of that name may move over: 添加 says so with
    /// 撤销 (which puts the 嘉宾 back too); 编辑 says nothing and drops an older 撤销, which would put this edit back too.
    fn save_name(&self, save: &NameSave) -> bool {
        let mut store = self.store.borrow_mut();
        let mut kept = ops::Undo::default();
        kept.keep(&store);
        kept.keep_likes(&store);
        if let Some(at) = store.like_index(&save.name) {
            if let Err(error) = store.remove_like(at) {
                eprintln!("save: {error}");
                return false;
            }
        }
        match save.edit {
            None => match store.add(&save.name, &save.detail, &save.tags) {
                Ok(Some(entry)) => {
                    *self.undo.borrow_mut() = kept;
                    let say = format!("已添加「{}」", ops::listed(&store, &entry.name));
                    self.list.say(&self.window, &ops::Outcome { say, undo: true, pick_tag: None });
                }
                Ok(None) => {}
                Err(error) => eprintln!("save: {error}"),
            },
            Some(index) => {
                if let Err(error) = store.update_at(index, &save.name, &save.tags, &save.detail) {
                    eprintln!("save: {error}");
                }
                self.undo.borrow_mut().drop_it();
                self.list.drop_toast(&self.window);
            }
        }
        true
    }

    fn import(&self, records: &[data::import::Record]) {
        let rows: Vec<(String, Vec<String>, String, Option<usize>)> = records
            .iter()
            .map(|(name, tags, reason, target)| (name.clone(), tags.clone(), reason.clone(), usize::try_from(*target).ok()))
            .collect();
        let outcome = ops::import(&mut self.store.borrow_mut(), &mut self.undo.borrow_mut(), &rows);
        match outcome {
            Ok(outcome) => self.list.say(&self.window, &outcome),
            Err(error) => eprintln!("import: {error}"),
        }
    }
}

/// Which list a seat on 记录 went onto, for its toast's 撤销.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeatAdded {
    Like,
    Ban,
}

/// The 嘉宾, the 黑名单 and the 组合 before a change on 嘉宾 that 撤销 takes back.
struct GuestsBefore {
    likes: Vec<data::store::Like>,
    entries: Vec<data::store::Entry>,
    combos: Vec<data::store::Combo>,
}

impl GuestsBefore {
    fn of(store: &Store) -> GuestsBefore {
        GuestsBefore { likes: store.likes.clone(), entries: store.entries.clone(), combos: store.combos.clone() }
    }

    /// ui_likes._put_back: the 嘉宾 as they were, and the 黑名单 and 组合 only where they changed.
    fn put_back(self, store: &mut Store) -> std::io::Result<()> {
        store.restore_likes(self.likes)?;
        let names = |entries: &[data::store::Entry]| entries.iter().map(|entry| entry.name.clone()).collect::<Vec<_>>();
        if names(&self.entries) != names(&store.entries) {
            store.restore_entries(self.entries)?;
        }
        if self.combos != store.combos {
            store.set_combos(self.combos)?;
        }
        Ok(())
    }
}

/// The words of a question that depend on the store.
pub fn question(store: &Store, yes: &Yes) -> String {
    match yes {
        Yes::ClearList => ops::clear_question(store),
        Yes::RemoveTag(tag) => crate::list::model::remove_tag_question(&store.entries, tag),
        Yes::ClearRecords => format!("将删除 {} 条记录，确定清空吗？", store.scans.len()),
        Yes::ClearGuests => format!("将删除 {} 位嘉宾，确定清空吗？", store.likes.len()),
        Yes::Reset => crate::settings::rows::RESET_CONFIRM.0.to_string(),
        Yes::FullMode => crate::ui_events::FULL_CONSENT.1.to_string(),
        Yes::MoveToList(save) => {
            let like = store.like_index(&save.name).map(|at| store.likes[at].name.clone()).unwrap_or_else(|| save.name.clone());
            format!("「{}」在嘉宾列表中，要移到黑名单吗？", ops::listed(store, &like))
        }
    }
}

/// A key the box took becomes 检查's hotkey only if it can be registered (ui.py `_take_hotkey`): one another program
/// holds is refused and the key it had before is kept, which works again as the box lets go. The box's note back.
fn adopt_hotkey(store: &mut Store, display: String, free: impl Fn(&str) -> bool) -> &'static str {
    if !free(&display) {
        return "这个键被别的程序占了，换一个";
    }
    store.settings.hotkey = display;
    let _ = store.save_settings();
    ""
}

/// Whether Windows lets this app have the key now. The box's wait has let go of both hotkeys (main.rs), so only
/// another program can hold it; the trial registration goes again at once.
#[cfg(windows)]
fn key_free(display: &str) -> bool {
    win::hotkey::parse_hotkey(display)
        .is_none_or(|spec| win::global_hotkey::Registration::register(app::wiring::runner::CHECK_HOTKEY, &spec).is_ok())
}

#[cfg(not(windows))]
fn key_free(_display: &str) -> bool {
    true
}

#[cfg(test)]
#[path = "ui_app_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ui_app_lists_tests.rs"]
mod lists_tests;
