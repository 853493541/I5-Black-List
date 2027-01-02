//! The main window with its pages, filled from data::Store, and what the player does there turned into
//! [`UiEvent`]s: the store-side ones done here, the dialogs opened here, the rest handed to the runner.

#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use chrono::{DateTime, FixedOffset, Local};
use data::store::settings::{Appearance, DEFAULT_EFFECT_HOTKEY};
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
    /// The page other than 黑名单 whose toast offers the 黑名单's 撤销 (添加 or 批量导入 saved there by Ctrl+N / Ctrl+I).
    list_undo_on: std::cell::Cell<Option<crate::shell::Page>>,
    /// The dialogs open now, kept alive while they show.
    dialogs: RefCell<Vec<Box<dyn std::any::Any>>>,
    /// The dialog open now that answers on the bus (添加, 批量导入, 嘉宾, 组合, 场景管理, the guides).
    current: RefCell<Option<Opened>>,
    /// What the yes of the question open now does.
    asking: Rc<RefCell<Option<Yes>>>,
    version: String,
    /// Under the hotkey box: a key another program holds (Runner::hotkey_note).
    hotkey_note: RefCell<String>,
    /// Under 场景管理's hotkey box: the 场景 key another program holds (Runner::scene_key_note).
    scene_taken_note: RefCell<String>,
    /// 导出's last word, under 设置's 导出日志 row.
    settings_toast: slint::Timer,
    /// 有更新, 发现新版本 and 检查更新's words as the runner has them (main.rs hands them over every turn).
    update: RefCell<UpdateShown>,
    /// The hotkey box waits for a key (BeginHotkey until a key is taken or Escape), and what is wrong with the last.
    hotkey_waiting: std::cell::Cell<bool>,
    key_note: RefCell<String>,
    /// 跟随系统: whether Windows apps are dark, as last looked (every 3 s).
    system_dark: std::cell::Cell<bool>,
    system_looked: std::cell::Cell<std::time::Instant>,
    /// Under the hotkey box from the start: a key an earlier version took that is no hotkey now, and the one in its
    /// place, until the box waits for a key or 清空数据.
    dropped_note: RefCell<String>,
    /// A check's problem, over the pill until checks work again (Flow::problem).
    problem: RefCell<Option<app::wiring::flow::Problem>>,
    /// The models still loading: 正在准备识别 in the pill.
    warming: std::cell::Cell<bool>,
    /// 批量导入's paste and its ticks while 确认导入 is open, for 返回 (the same BatchAddDialog shown again).
    pasted: RefCell<Option<(String, Vec<bool>)>>,
    /// 直播姬's state beside 直播模式, as last looked at.
    livehime: RefCell<Option<crate::stream::LivehimeState>>,
    /// The scene in the open dialog's preview, its frames on `preview_timer`, and what happened for the log.
    preview: Rc<RefCell<ScenePreview>>,
    preview_timer: slint::Timer,
    notes: RefCell<Vec<String>>,
    /// 环境测试's card over the window while it shows, and the model it last showed.
    setup: RefCell<Option<(crate::SetupWindow, crate::settings::setup::SetupModel)>>,
    /// 场景管理's 配乐: its ▶s, 上传 and 选择片段.
    sound: scene_music::SceneSound,
    /// The name on the 黑名单 that the 编辑 being saved opened on (移到黑名单 may ask in between).
    edited: RefCell<String>,
    /// 清空数据 was done: 使用声明 is asked again on the next turn.
    ask_again: std::cell::Cell<bool>,
    /// The day the pages were last drawn on and their words for the time passed, and whether to look at them again.
    time_said: RefCell<(chrono::NaiveDate, Vec<(String, String)>)>,
    time_due: std::cell::Cell<bool>,
}

/// 有更新, 发现新版本 and 检查更新 as the runner has them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateShown {
    /// The version found, offered as 有更新.
    pub offered: Option<data::update::Release>,
    /// It is being installed: no 有更新 meanwhile.
    pub updating: bool,
    /// Beside 检查更新 (warn: underlined), and 检查中… while its look runs.
    pub note: String,
    pub warn: bool,
    pub checking: bool,
}

impl UpdateShown {
    pub fn of(runner: &app::wiring::runner::Runner) -> UpdateShown {
        UpdateShown {
            offered: runner.offer.clone(),
            updating: runner.updating(),
            note: runner.update_talk.note.clone(),
            warn: runner.update_talk.warn,
            checking: runner.update_talk.checking(),
        }
    }
}

impl MainUi {
    pub fn new(store: Shared, version: &str) -> Result<MainUi, slint::PlatformError> {
        let window = MainWindow::new()?;
        ui_dialogs::set_main(&window);
        crate::shortcuts::listen(&window);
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
        window.on_settings_undo(move || settings.send(UiEvent::UndoList));
        let settings = bus.clone();
        window.on_settings_pressed(move |row| {
            if let Some(action) = crate::settings::action(&row, None) {
                settings.send(UiEvent::Settings(action));
            }
        });
        let assets = app::wiring::assemble::assets_dir(app::wiring::startup::install_root().as_deref());
        let (dropped_note, scene_key_note) = start_notes(&store.borrow().settings);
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
            list_undo_on: std::cell::Cell::new(None),
            dialogs: RefCell::default(),
            current: RefCell::default(),
            asking: Rc::default(),
            version: version.to_string(),
            hotkey_note: RefCell::default(),
            scene_taken_note: RefCell::default(),
            settings_toast: slint::Timer::default(),
            update: RefCell::default(),
            hotkey_waiting: std::cell::Cell::new(false),
            key_note: RefCell::default(),
            dropped_note: RefCell::new(dropped_note),
            system_dark: std::cell::Cell::new(win::theme::system_is_dark()),
            system_looked: std::cell::Cell::new(std::time::Instant::now()),
            problem: RefCell::default(),
            warming: std::cell::Cell::new(false),
            pasted: RefCell::default(),
            livehime: RefCell::default(),
            preview: Rc::new(RefCell::new(ScenePreview::new(preview_play::lobby(&assets.join("sample-lobby.jpg"))))),
            preview_timer: slint::Timer::default(),
            notes: RefCell::default(),
            setup: RefCell::default(),
            sound: scene_music::SceneSound::new(assets),
            edited: RefCell::default(),
            ask_again: std::cell::Cell::new(false),
            time_said: RefCell::default(),
            time_due: std::cell::Cell::new(false),
        };
        ui.sound.key_held.set(!scene_key_note.is_empty());
        *ui.sound.key_note.borrow_mut() = scene_key_note;
        ui.refresh();
        Ok(ui)
    }

    /// Every page from the store as it is now.
    pub fn refresh(&self) {
        self.refresh_at(now());
    }

    fn refresh_at(&self, now: DateTime<FixedOffset>) {
        let store = self.store.borrow();
        *self.time_said.borrow_mut() = (now.date_naive(), history::time_words(&store, now));
        let mut model = ShellModel::from_settings(&store.settings);
        model.dark = store.settings.appearance.is_dark(|| self.system_dark.get());
        model.version = self.version.clone();
        let key_note = self.key_note.borrow();
        let (taken, dropped) = (self.hotkey_note.borrow(), self.dropped_note.borrow());
        model.hotkey_note = [&*key_note, &*taken, &*dropped].into_iter().find(|note| !note.is_empty()).cloned().unwrap_or_default();
        model.hotkey_waiting = self.hotkey_waiting.get();
        model.blacklist_count = store.entries.len();
        model.guests_count = store.likes.len();
        model.page = crate::shell::Page::from_index(self.window.get_page()).unwrap_or(model.page);
        model.show_warming(self.warming.get());
        model.show_problem(self.problem.borrow().as_ref());
        model.stream = crate::shell::stream_state(model.stream_on, self.livehime.borrow().as_ref());
        history::fill(&self.window, &store, &self.history.borrow(), now);
        self.list.refresh(&self.window, &store);
        self.guests.show(&self.window, &lists(&store), now);
        let update = self.update.borrow();
        model.has_update = update.offered.is_some() && !update.updating;
        if let Some(release) = &update.offered {
            let offer = crate::notices::update::UpdateOffer::new(release);
            self.window.set_update_title(offer.title.as_str().into());
            let notes: Vec<slint::SharedString> = offer.notes.iter().map(|line| line.as_str().into()).collect();
            self.window.set_update_notes(slint::ModelRc::new(slint::VecModel::from(notes)));
        }
        crate::shell::apply(&self.window, &model);
        let mut state = SettingsState::new(&store.settings, crate::ui_wiring::autostart_on(), cfg!(windows), &self.version);
        state.update_note = update.note.clone();
        state.update_warn = update.warn;
        state.update_checking = update.checking;
        state.update_waiting = update.offered.is_some() && !update.updating;
        crate::settings::model::show_settings_main(&self.window, &state);
        self.paint_dialogs();
    }

    /// 今天 / 昨天 and 5分钟前 kept right: looked at when the day changes and when the window comes to the front
    /// (`returned`), and drawn again only when one of them reads otherwise now. Called each turn.
    pub fn time_passed(&self, returned: bool) {
        self.time_passed_at(returned, crate::shortcuts::mouse_down(), now());
    }

    fn time_passed_at(&self, returned: bool, mouse_down: bool, now: DateTime<FixedOffset>) {
        if returned || self.time_said.borrow().0 != now.date_naive() {
            self.time_due.set(true);
        }
        // The click that brought the window to the front ends first.
        if mouse_down || !self.time_due.replace(false) {
            return;
        }
        let words = history::time_words(&self.store.borrow(), now);
        if self.time_said.borrow().1 != words {
            self.refresh_at(now);
        } else {
            self.time_said.borrow_mut().0 = now.date_naive();
        }
    }

    /// Every dialog open now as 深色 or 浅色 as the main window.
    fn paint_dialogs(&self) {
        let dark = self.window.get_dark();
        if let Some(opened) = self.current.borrow().as_ref() {
            opened.paint(dark);
        }
        for dialog in self.dialogs.borrow().iter() {
            crate::modal::paint(&**dialog, dark);
        }
        if let Some((card, _)) = self.setup.borrow().as_ref() {
            card.set_dark(dark);
        }
        self.paint_trim(dark);
    }

    /// 跟随系统: every 3 s, Windows asked whether its apps are dark; the window and its dialogs
    /// switch when that changed. Called each turn.
    fn follow_system(&self) {
        if self.system_looked.get().elapsed() < std::time::Duration::from_secs(3) {
            return;
        }
        self.system_looked.set(std::time::Instant::now());
        if self.store.borrow().settings.appearance == Appearance::System {
            self.system_turned(win::theme::system_is_dark());
        }
    }

    /// Windows' apps are `dark` now: when that is news, the window and its dialogs take it.
    pub fn system_turned(&self, dark: bool) {
        if self.system_dark.replace(dark) != dark {
            self.refresh();
        }
    }

    /// The check flow's problem, shown in the pill when it changes (the 50 ms timer hands it over every turn). Returns
    /// the pill's words when they changed.
    pub fn show_problem(&self, problem: Option<&app::wiring::flow::Problem>, warming: bool) -> Option<String> {
        if self.problem.borrow().as_ref() == problem && self.warming.get() == warming {
            return None;
        }
        *self.problem.borrow_mut() = problem.cloned();
        self.warming.set(warming);
        let mut model = ShellModel::from_settings(&self.store.borrow().settings);
        model.show_warming(warming);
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
        let on = self.store.borrow().settings.stream_mode;
        let shown = crate::shell::stream_state(on, state.as_ref());
        *self.livehime.borrow_mut() = state;
        let (words, ok) = shown.as_ref().map(|s| (s.words.as_str(), s.ok)).unwrap_or(("", false));
        self.window.set_stream_state(words.into());
        self.window.set_stream_ok(ok);
        Some(key)
    }

    /// A word in the toast that goes by itself, without 撤销, as 已更新到 after an update.
    /// It shows on the page in view (v1.0.1's one toast was over the whole window), 记录 as the app opens.
    pub fn say(&self, text: &str) {
        match crate::shell::Page::from_index(self.window.get_page()) {
            Some(crate::shell::Page::History) => self.say_history(text, None),
            Some(crate::shell::Page::Guests) => self.say_guests(text),
            Some(crate::shell::Page::Settings) => self.say_settings(text),
            _ => self.list.say(&self.window, &ops::Outcome { say: text.to_string(), undo: false, pick_tag: None }),
        }
    }

    /// 使用声明 to agree to, over the window, when this data folder has not agreed yet (show_first_run_guide): no
    /// check starts before it. The answer goes to the runner as AnswerDisclaimer; closing it declines.
    /// False when it was agreed to already (the app goes on to 环境测试 and the welcome guide).
    pub fn ask_disclaimer(&self) -> bool {
        if self.store.borrow().settings.disclaimer_accepted {
            return false;
        }
        let Ok(card) = DisclaimerDialog::new() else { return true };
        card.set_asking(true);
        let (bus, weak) = (self.bus.clone(), card.as_weak());
        card.on_answered(move |yes| {
            bus.send(UiEvent::Shell(ShellAction::AnswerDisclaimer(yes)));
            if let Some(card) = weak.upgrade() {
                ui_dialogs::close(&card);
            }
        });
        let (bus, weak) = (self.bus.clone(), card.as_weak());
        card.on_closed(move || {
            bus.send(UiEvent::Shell(ShellAction::AnswerDisclaimer(false)));
            if let Some(card) = weak.upgrade() {
                ui_dialogs::close(&card);
            }
        });
        // Esc and a click outside decline, as × does (不同意).
        let weak = card.as_weak();
        crate::modal::ways_out(&card, move || if let Some(card) = weak.upgrade() { card.invoke_closed() }, || false);
        ui_dialogs::set_host(self.window.window());
        crate::modal::paint(&card, self.window.get_dark());
        let weak = card.as_weak();
        if ui_dialogs::show_laid(&card, move || if let Some(card) = weak.upgrade() { card.invoke_closed() }).is_ok() {
            self.keep_dialog(Box::new(card));
        }
        true
    }

    /// 环境测试's card as the runner has it: laid over the window while it shows, gone when Idle.
    /// 重试 and 关闭 go to the runner.
    pub fn show_setup(&self, model: &crate::settings::setup::SetupModel) {
        use crate::settings::setup::State;
        let mut shown = self.setup.borrow_mut();
        if model.state == State::Idle {
            if let Some((card, _)) = shown.take() {
                ui_dialogs::close(&card);
            }
            return;
        }
        if shown.as_ref().is_some_and(|(_, last)| last == model) {
            return;
        }
        if shown.is_none() {
            let Ok(card) = crate::SetupWindow::new() else { return };
            card.set_dark(self.window.get_dark());
            let bus = self.bus.clone();
            card.on_retry(move || bus.send(UiEvent::Settings(crate::settings::Action::RetryEnvironmentTest)));
            let bus = self.bus.clone();
            card.on_dismiss(move || bus.send(UiEvent::Settings(crate::settings::Action::CloseEnvironmentTest)));
            crate::settings::model::show_setup(&card, model);
            ui_dialogs::set_host(self.window.window());
            // The card's 关闭 is there only once the test failed: until then Alt+F4 does nothing.
            let weak = card.as_weak();
            let shut = move || {
                if let Some(card) = weak.upgrade().filter(|card| card.get_state() == "failed") {
                    card.invoke_dismiss();
                }
            };
            if ui_dialogs::show_laid(&card, shut).is_err() {
                return;
            }
            *shown = Some((card, model.clone()));
            return;
        }
        if let Some((card, last)) = shown.as_mut() {
            crate::settings::model::show_setup(card, model);
            *last = model.clone();
        }
    }

    /// 环境测试's report after a run from 设置 (FlowReportDialog), with 导出日志 and 知道了.
    pub fn flow_report(&self, test: &data::diag::FlowTest) {
        ui_dialogs::set_host(self.window.window());
        self.show_current(ui_dialogs::flow_report(&self.bus, test));
    }

    /// A click on an ⓘ on the 黑名单 card over the game: 黑名单 in front and that player's 编辑 open on its 原因, as a
    /// click on its row does. False when the name is no longer on the 黑名单, or while a dialog is open: that one stays,
    /// with what is typed in it.
    pub fn open_reason(&self, name: &str) -> bool {
        if ui_dialogs::dialog_open() {
            return false;
        }
        let wanted = common::text::fold(name);
        let index = self.store.borrow().entries.iter().position(|entry| common::text::fold(&entry.name) == wanted);
        let Some(index) = index else { return false };
        crate::shortcuts::run(&self.window, crate::shortcuts::Shortcut::Page(crate::shell::Page::Blacklist));
        self.bus.send(UiEvent::List(ListAction::Edit(index)));
        true
    }

    /// 欢迎使用, once on a new PC (show_first_run_guide): welcomed is saved first, so it never comes back. False when
    /// this PC has been welcomed.
    pub fn welcome(&self) -> bool {
        let how = {
            let mut store = self.store.borrow_mut();
            if !store.first_run() {
                return false;
            }
            store.settings.welcomed = true;
            if let Err(error) = store.save_settings() {
                eprintln!("save: {error}");
            }
            history::how_to_check(&store.settings)
        };
        ui_dialogs::set_host(self.window.window());
        self.show_current(ui_dialogs::guide(&self.bus, &how));
        true
    }

    /// Whether the hotkey box waits for a key (the hotkeys are let go meanwhile, so the key reaches the box).
    pub fn hotkey_waiting(&self) -> bool {
        self.hotkey_waiting.get() || self.sound.key_waiting.get()
    }

    /// A key pressed in the waiting box: a good one becomes 检查's hotkey and ends the wait;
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
                } else if display != DEFAULT_EFFECT_HOTKEY && store.settings.effect_hotkey.is_empty() {
                    // 检查 is off the key 场景 says it has: that note goes.
                    let mut scene_note = self.sound.key_note.borrow_mut();
                    if *scene_note == held_scene_note() {
                        scene_note.clear();
                    }
                }
                self.hotkey_waiting.set(false);
                *self.key_note.borrow_mut() = note.to_string();
            }
            Err(note) => *self.key_note.borrow_mut() = note.to_string(),
        }
        true
    }

    /// ♥, 🚫 and 复制名字 on a 记录 seat, and 撤销 on 记录's toast: whether the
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
                    Some(SeatAdded::Ban) => self.undo_list_here(),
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

    /// A toast at the foot of 记录, with 撤销 for what `undo` names.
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

    /// A toast at the foot of 嘉宾 that goes after a few seconds.
    fn say_guests(&self, text: &str) {
        self.guests_toast_for(text, false);
    }

    /// The toast after a change 撤销 can take back: `before` is what it puts back.
    fn say_guests_undo(&self, text: &str, before: GuestsBefore) {
        *self.guests_undo.borrow_mut() = Some(before);
        self.guests_toast_for(text, true);
    }

    fn guests_toast_for(&self, text: &str, undo: bool) {
        self.forget_list_undo_on(crate::shell::Page::Guests);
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

    /// A 嘉宾 or 组合 changed with no 撤销 of its own: an older 撤销 would put it back too, so it goes.
    fn drop_guests_undo(&self) {
        let list = self.forget_list_undo_on(crate::shell::Page::Guests);
        if self.guests_undo.borrow_mut().take().is_some() || list {
            let bridge = self.window.global::<crate::GuestsBridge>();
            if bridge.get_notice_undo() {
                self.guests_toast.stop();
                bridge.set_notice("".into());
                bridge.set_notice_undo(false);
            }
        }
    }

    /// 撤销 on the 嘉宾 toast.
    fn undo_guests(&self) -> bool {
        if self.forget_list_undo_on(crate::shell::Page::Guests) {
            if let Err(error) = self.undo_list_here() {
                eprintln!("undo: {error}");
            }
            self.say_guests("已撤销");
            return true;
        }
        let Some(before) = self.guests_undo.borrow_mut().take() else { return false };
        let restored = before.put_back(&mut self.store.borrow_mut());
        if let Err(error) = restored {
            eprintln!("undo: {error}");
        }
        self.say_guests("已撤销");
        true
    }

    /// A toast at the foot of 设置 that goes after a few seconds: 已存到桌面：…, 开机启动没设置成功.
    pub fn say_settings(&self, text: &str) {
        self.settings_toast_for(text, false);
    }

    fn settings_toast_for(&self, text: &str, undo: bool) {
        self.forget_list_undo_on(crate::shell::Page::Settings);
        self.window.set_settings_notice(text.into());
        self.window.set_settings_notice_undo(undo);
        let window = self.window.as_weak();
        self.settings_toast.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(bind::toast_ms(undo)), move || {
            if let Some(window) = window.upgrade() {
                window.set_settings_notice("".into());
                window.set_settings_notice_undo(false);
            }
        });
    }

    /// 添加's and 批量导入's toast, on the page in view as v1.0.1's one toast over the window was: Ctrl+N and
    /// Ctrl+I open them from any page, and 撤销 there takes the 黑名单 back.
    fn say_list(&self, outcome: &ops::Outcome) {
        use crate::shell::Page;
        let page = Page::from_index(self.window.get_page());
        // Every other page's 撤销 was for an older change: this one's goes on the page in view.
        self.drop_older_undos(page.unwrap_or(Page::Blacklist));
        match page {
            Some(Page::History) => self.say_history(&outcome.say, outcome.undo.then_some(SeatAdded::Ban)),
            Some(Page::Guests) => {
                self.guests_toast_for(&outcome.say, outcome.undo);
                self.list_undo_on.set(outcome.undo.then_some(Page::Guests));
            }
            Some(Page::Settings) => {
                self.settings_toast_for(&outcome.say, outcome.undo);
                self.list_undo_on.set(outcome.undo.then_some(Page::Settings));
            }
            _ => self.list.say(&self.window, outcome),
        }
    }

    /// The 黑名单 changed: every 撤销 a toast offers for an earlier change goes, as v1.0.1's one toast over the window
    /// gave its place to the next. A 嘉宾 撤销 puts the whole 黑名单 back as it was (GuestsBefore), so a name added
    /// since would be lost; a 黑名单 撤销 on another page would take back this change, not the one it names. `here` is
    /// the page whose toast shows this change: its toast is left for it.
    fn drop_older_undos(&self, here: crate::shell::Page) {
        use crate::shell::Page;
        self.guests_undo.borrow_mut().take();
        let guests = self.window.global::<crate::GuestsBridge>();
        if here != Page::Guests && guests.get_notice_undo() {
            self.guests_toast.stop();
            guests.set_notice("".into());
            guests.set_notice_undo(false);
        }
        if here != Page::History && self.history_undo.take().is_some() {
            self.history_toast.stop();
            let data = self.window.global::<crate::HistoryData>();
            data.set_notice("".into());
            data.set_notice_undo(false);
        }
        if self.list_undo_on.take() == Some(Page::Settings) && here != Page::Settings {
            self.settings_toast.stop();
            self.window.set_settings_notice("".into());
            self.window.set_settings_notice_undo(false);
        }
        if here != Page::Blacklist {
            self.list.drop_toast(&self.window);
        }
    }

    /// The 黑名单 changed with no 撤销 of its own: a toast anywhere that offers the older one goes.
    fn drop_list_toast(&self) {
        use crate::shell::Page;
        self.list.drop_toast(&self.window);
        if self.history_undo.get() == Some(SeatAdded::Ban) {
            self.history_undo.set(None);
            self.history_toast.stop();
            let data = self.window.global::<crate::HistoryData>();
            data.set_notice("".into());
            data.set_notice_undo(false);
        }
        match self.list_undo_on.take() {
            Some(Page::Guests) => {
                self.guests_toast.stop();
                let bridge = self.window.global::<crate::GuestsBridge>();
                bridge.set_notice("".into());
                bridge.set_notice_undo(false);
            }
            Some(Page::Settings) => {
                self.settings_toast.stop();
                self.window.set_settings_notice("".into());
                self.window.set_settings_notice_undo(false);
            }
            _ => {}
        }
    }

    /// Whether `page`'s toast offered the 黑名单's 撤销; it offers it no more.
    fn forget_list_undo_on(&self, page: crate::shell::Page) -> bool {
        if self.list_undo_on.get() == Some(page) {
            self.list_undo_on.set(None);
            return true;
        }
        false
    }

    /// The 黑名单's 撤销 from another page's toast: the list as it was, and its own toast goes.
    fn undo_list_here(&self) -> std::io::Result<()> {
        let mut store = self.store.borrow_mut();
        let undone = self.list.apply(&mut store, &mut self.undo.borrow_mut(), &ListAction::Undo).map(|_| ());
        self.list.drop_toast(&self.window);
        undone
    }

    /// 撤销 on 设置's toast: only ever the 黑名单's.
    fn undo_settings(&self) -> bool {
        if !self.forget_list_undo_on(crate::shell::Page::Settings) {
            return false;
        }
        if let Err(error) = self.undo_list_here() {
            eprintln!("undo: {error}");
        }
        self.say_settings("已撤销");
        true
    }

    /// A check reached 记录: the pages show it, 记录 its newest check.
    pub fn history_after_check(&self) {
        self.history.borrow_mut().picked = 0;
        self.refresh();
    }

    /// 有更新 and 检查更新 as the runner has them, shown at once when they changed.
    pub fn set_update(&self, shown: UpdateShown) {
        if *self.update.borrow() != shown {
            *self.update.borrow_mut() = shown;
            self.refresh();
        }
    }

    /// 发现新版本 opens under 有更新: only on a window in view, not minimised.
    pub fn announce_update(&self) -> bool {
        let window = self.window.window();
        if !self.update.borrow().offered.is_some() || !window.is_visible() || window.is_minimized() {
            return false;
        }
        self.window.set_panel_open(false);
        self.window.set_update_open(true);
        true
    }

    /// The hotkey boxes' notes (检查's, 场景管理's), shown at once when they changed.
    pub fn set_hotkey_note(&self, note: &str, scene_note: &str) {
        if *self.hotkey_note.borrow() != note {
            *self.hotkey_note.borrow_mut() = note.to_string();
            self.refresh();
        }
        if *self.scene_taken_note.borrow() != scene_note {
            *self.scene_taken_note.borrow_mut() = scene_note.to_string();
            self.refill_scenes();
        }
    }

    /// Drains what the player did: the store-side part is done here and the dialogs opened; what is left (the
    /// header's and 检查's actions, the app-side settings, sounds, the update) goes back to the runner.
    pub fn pump(&self) -> Vec<UiEvent> {
        ui_dialogs::hold_main();
        // Without a yes to 使用声明 no check starts, so it is not left for the next start of the app.
        if self.ask_again.take() {
            self.ask_disclaimer();
        }
        self.scenes_tick();
        self.follow_system();
        self.watch_saves();
        let mut events = self.bus.drain();
        let mut changed = false;
        let listed = {
            let mut store = self.store.borrow_mut();
            let before = store.entries.clone();
            let listed = self.list.handle(&self.window, &mut store, &mut self.undo.borrow_mut()).unwrap_or_default();
            if store.entries != before {
                // Changed on the 黑名单 page itself: its own toast says so, every older 撤销 goes, and the tab's count,
                // 记录's seats and 嘉宾 follow.
                drop(store);
                self.drop_older_undos(crate::shell::Page::Blacklist);
                changed = true;
            }
            listed
        };
        events.extend(listed.into_iter().map(UiEvent::List));
        let mut left = Vec::new();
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

    /// A change that did not reach the disk: tried again, and said once when it still does not go.
    fn watch_saves(&self) {
        let failed = self.store.borrow().watch_unsaved(std::time::Instant::now());
        if let Some(line) = failed {
            self.notes.borrow_mut().push(line);
            self.say("没存上，稍后会再试");
        }
    }

    /// The store's part of an event: Some(changed) when done here, None for the runner.
    fn apply(&self, event: &UiEvent) -> Option<bool> {
        if let UiEvent::SaveMoved(save) = event {
            return Some(self.save_name(save));
        }
        if let UiEvent::UndoList = event {
            return Some(self.undo_settings());
        }
        if let UiEvent::History(action @ (HistoryAction::AddSeat { .. } | HistoryAction::CopySeat { .. } | HistoryAction::Undo)) =
            event
        {
            return Some(self.seat_act(action));
        }
        let mut store = self.store.borrow_mut();
        if *event == UiEvent::Settings(crate::settings::Action::Reset) {
            // Before the reset is saved: a disk that refuses it leaves the app without a yes all the same.
            self.ask_again.set(true);
        }
        match event {
            UiEvent::History(HistoryAction::Pick(scan)) => self.history.borrow_mut().picked = *scan,
            UiEvent::History(HistoryAction::ToggleDay(day)) => {
                let closed = &mut self.history.borrow_mut().closed;
                if !closed.remove(day) {
                    closed.insert(day.clone());
                }
            }
            UiEvent::History(HistoryAction::Delete(scan)) => {
                store.remove_scan(*scan);
                // The check that takes its place is shown.
                self.history.borrow_mut().picked = *scan;
            }
            UiEvent::History(HistoryAction::Clear) => {
                store.clear_scans();
                self.history.borrow_mut().picked = 0;
            }
            UiEvent::List(action @ (ListAction::Clear | ListAction::RemoveTag(_) | ListAction::Delete(_))) => {
                let outcome = self.list.apply(&mut store, &mut self.undo.borrow_mut(), action).ok()?;
                if outcome.is_some() {
                    self.drop_older_undos(crate::shell::Page::Blacklist);
                }
                match outcome {
                    Some(outcome) if !outcome.say.is_empty() => self.list.say(&self.window, &outcome),
                    // A tag removed: an older 撤销 would put back too much.
                    _ if !self.undo.borrow().can_undo() => self.list.drop_toast(&self.window),
                    _ => {}
                }
            }
            UiEvent::Settings(action) => match crate::settings::apply(&mut store, action.clone()) {
                Err(error) => {
                    // Only 清空数据 fails: the store put everything back, and the runner's side is not done.
                    self.notes.borrow_mut().push(format!("清空数据: not done, everything kept: {error}"));
                    self.say_settings("清空失败，数据都还在，再试一次");
                    return Some(true);
                }
                Ok(crate::settings::Applied::Saved) => {}
                Ok(crate::settings::Applied::ForApp(crate::settings::Action::Reset)) => {
                    // 清空数据: the store is new; nothing older can be put back. The runner does the app's side.
                    self.undo.borrow_mut().drop_it();
                    // Nor can a toast's 撤销 from just before: a 嘉宾 one would put the old 黑名单 back whole.
                    self.drop_older_undos(crate::shell::Page::Settings);
                    if self.window.get_settings_notice_undo() {
                        self.settings_toast.stop();
                        self.window.set_settings_notice("".into());
                        self.window.set_settings_notice_undo(false);
                    }
                    // 黑名单 shows every tag again.
                    self.list.state.borrow_mut().view.tag.clear();
                    *self.history.borrow_mut() = history::View::default();
                    // The hotkey boxes start over too.
                    self.hotkey_waiting.set(false);
                    self.key_note.borrow_mut().clear();
                    self.dropped_note.borrow_mut().clear();
                    self.sound.key_note.borrow_mut().clear();
                    // 场景管理 opens next on the hotkey's 场景.
                    self.sound.shown.borrow_mut().clear();
                    return None;
                }
                // 静音 / 播放 reach the runner's player too (it redraws the pages after).
                Ok(crate::settings::Applied::SavedForApp(_) | crate::settings::Applied::ForApp(_)) => return None,
            },
            UiEvent::Shell(ShellAction::RenamePlayer(name)) => {
                store.settings.player_name = crate::shell::stored_player_name(name);
                store.save_settings().ok()?;
            }
            UiEvent::Shell(ShellAction::PageShown(_)) => {}
            UiEvent::List(ListAction::Copy { text, say }) => {
                // 复制名字 / 复制名单: the clipboard, then the toast.
                #[cfg(windows)]
                let copied = win::clipboard::set_text(text);
                #[cfg(not(windows))]
                let copied = !text.is_empty();
                let words = if copied { say.as_str() } else { "复制失败，再试一次" };
                // Through the toast: it goes by itself, and an older 撤销 goes with it.
                self.list.say(&self.window, &crate::list::ops::Outcome { say: words.into(), undo: false, pick_tag: None });
                return Some(false);
            }
            UiEvent::Guests(crate::guests::GuestAction::Say(text)) => {
                // A toast on 嘉宾 (添加组合 with fewer than two 嘉宾).
                self.say_guests(text);
                return Some(false);
            }
            UiEvent::Guests(crate::guests::GuestAction::Undo) => {
                drop(store);
                return Some(self.undo_guests());
            }
            UiEvent::Guests(action) => {
                // 删除, 删除组合, 复制名字, 置顶, a dragged row, 复制名单: the store, then the toast.
                use crate::guests::GuestAction as A;
                let before = GuestsBefore::of(&store);
                let done = crate::guests::effect(&mut store, action)?.ok()?;
                drop(store);
                // 置顶 and a dragged row leave the toast and its 撤销 as they are.
                if done.changed && matches!(action, A::DeleteGuest(_) | A::DeleteCombo(_) | A::Clear) {
                    self.say_guests_undo(&done.say, before);
                    return Some(true);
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
                self.dropped_note.borrow_mut().clear();
            }
            UiEvent::Shell(ShellAction::TakeHotkey { text, ctrl, alt, shift, win: meta }) => {
                let modifiers = held_modifiers(*ctrl, *alt, *shift, *meta);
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
                ask.set_body(crate::dialogs::models::ask_lines(&body).into());
                ask.set_confirm(confirm.into());
                ask.set_danger(yes.danger());
                if yes == Yes::FullMode {
                    // No danger: the safe choice named.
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
                        ui_dialogs::close(&ask);
                    }
                });
                let weak = ask.as_weak();
                ask.on_closed(move || {
                    if let Some(ask) = weak.upgrade() {
                        ui_dialogs::close(&ask);
                    }
                });
                // Esc and a click outside: as ×, the safe choice.
                let weak = ask.as_weak();
                crate::modal::ways_out(&ask, move || if let Some(ask) = weak.upgrade() { ask.invoke_closed() }, || false);
                let weak = ask.as_weak();
                ui_dialogs::show_laid(&ask, move || if let Some(ask) = weak.upgrade() { ask.invoke_closed() })?;
                Ok(Box::new(ask) as Box<dyn std::any::Any>)
            })(),
            Dialog::Disclaimer => (|| {
                let card = DisclaimerDialog::new()?;
                card.set_asking(false);
                // 知道了 answers too: without this the button did nothing.
                let answered = card.as_weak();
                card.on_answered(move |_| {
                    if let Some(card) = answered.upgrade() {
                        ui_dialogs::close(&card);
                    }
                });
                let weak = card.as_weak();
                card.on_closed(move || {
                    if let Some(card) = weak.upgrade() {
                        ui_dialogs::close(&card);
                    }
                });
                let weak = card.as_weak();
                crate::modal::ways_out(&card, move || if let Some(card) = weak.upgrade() { card.invoke_closed() }, || false);
                let weak = card.as_weak();
                ui_dialogs::show_laid(&card, move || if let Some(card) = weak.upgrade() { card.invoke_closed() })?;
                Ok(Box::new(card) as Box<dyn std::any::Any>)
            })(),
            other => {
                let made = {
                    let store = self.store.borrow();
                    let dark = self.window.get_dark();
                    match other {
                        Dialog::AddName { tag } => ui_dialogs::add_name(&store, &self.bus, &tag, None),
                        Dialog::EditName(index) => ui_dialogs::add_name(&store, &self.bus, "", Some(index)),
                        Dialog::BatchAdd => ui_dialogs::batch(&store, &self.bus, ""),
                        Dialog::Guest(index) => ui_dialogs::guest(&store, &self.bus, index, false),
                        Dialog::EditMe => ui_dialogs::guest(&store, &self.bus, None, true),
                        Dialog::Combo(index) => ui_dialogs::combo(&store, &self.bus, index),
                        Dialog::SceneManager => ui_dialogs::scenes(&store, &self.bus, &self.sound.assets),
                        Dialog::GameWords => ui_dialogs::game_words(&store, &self.bus),
                        Dialog::DisplayGuide => ui_dialogs::display_guide(&self.bus, dark),
                        Dialog::StreamGuide => ui_dialogs::stream_guide(&self.bus, dark),
                        _ => return,
                    }
                };
                let scenes = made.as_ref().is_ok_and(|opened| opened.about == About::Scenes);
                self.show_current(made);
                if scenes {
                    self.scenes_opened();
                }
                return;
            }
        };
        match shown {
            Ok(dialog) => {
                crate::modal::paint(&*dialog, self.window.get_dark());
                self.keep_dialog(dialog);
            }
            Err(error) => eprintln!("dialog: {error}"),
        }
    }
}

impl MainUi {
    /// Keeps `dialog` alive while it shows, and lets go of those closed since: each holds the main window's picture
    /// behind its card, so a kept closed one grew the app's memory with every question asked.
    fn keep_dialog(&self, dialog: Box<dyn std::any::Any>) {
        let showing = |dialog: &dyn std::any::Any| {
            if let Some(ui) = dialog.downcast_ref::<ConfirmDialog>() {
                return ui.window().is_visible();
            }
            if let Some(ui) = dialog.downcast_ref::<DisclaimerDialog>() {
                return ui.window().is_visible();
            }
            true
        };
        let mut dialogs = self.dialogs.borrow_mut();
        dialogs.retain(|kept| showing(&**kept));
        dialogs.push(dialog);
    }

    /// Puts `made` in place of the dialog open now.
    fn show_current(&self, made: Result<Opened, slint::PlatformError>) {
        self.close_current();
        match made {
            Ok(opened) => {
                opened.paint(self.window.get_dark());
                *self.current.borrow_mut() = Some(opened);
            }
            Err(error) => eprintln!("dialog: {error}"),
        }
    }

    fn close_current(&self) {
        self.scenes_settle();
        self.preview_timer.stop();
        self.preview.borrow_mut().stop();
        if let Some(opened) = self.current.borrow_mut().take() {
            (opened.close)();
        }
    }

    /// What the open dialog is about, if any.
    pub fn about(&self) -> Option<About> {
        self.current.borrow().as_ref().map(|opened| opened.about.clone())
    }

    /// Whom the open dialog edits, by the name they had when it opened.
    fn was(&self) -> Vec<String> {
        self.current.borrow().as_ref().map(|opened| opened.was.clone()).unwrap_or_default()
    }

    /// What happened that the log should keep (each preview click's outcome), taken once.
    pub fn notes(&self) -> Vec<String> {
        let mut notes = std::mem::take(&mut *self.notes.borrow_mut());
        notes.append(&mut self.preview.borrow_mut().notes);
        notes.append(&mut ui_dialogs::take_notes());
        notes
    }

    /// A 播放 / 预览 click in the open dialog: the scene plays in its preview. None for any other event.
    fn preview_click(&self, event: &UiEvent) -> Option<String> {
        use crate::guestedit::{ComboAction as C, GuestAction as G, SceneAction as S};
        let mut preview = self.preview.borrow_mut();
        let (what, played) = match event {
            UiEvent::GuestEdit(G::Play(key)) | UiEvent::Combo(C::Play(key)) | UiEvent::Scenes(S::Show(key)) => {
                (key.clone(), preview.start(crate::guestedit::shown(key)))
            }
            UiEvent::GuestEdit(G::Replay) | UiEvent::Combo(C::Replay) => ("replay".into(), preview.restart()),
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
        if let (UiEvent::Scenes(action), About::Scenes) = (event, &about) {
            if let Some(changed) = self.scene_action(action) {
                return Some(changed);
            }
        }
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
                *self.edited.borrow_mut() = self.was().concat();
                self.close_current();
                let save = NameSave { name: name.clone(), tags: tags.clone(), detail: detail.clone(), edit };
                if self.store.borrow().like_index(name).is_some() {
                    // A player is on one list: the 嘉宾 moves over only when asked.
                    let yes = Yes::MoveToList(save);
                    let body = question(&self.store.borrow(), &yes);
                    self.open(Dialog::Confirm { heading: "移到黑名单".into(), body, confirm: "移到黑名单".into(), yes });
                    return Some(false);
                }
                return Some(self.save_name(&save));
            }
            (UiEvent::Dialog(D::DeleteName), About::Name(Some(index))) => {
                let was = self.was().concat();
                self.close_current();
                let Some(index) = find_again(&self.store.borrow().entries, index, |entry| entry.name == was) else {
                    self.say(GONE);
                    return Some(false);
                };
                return self.apply(&UiEvent::List(ListAction::Delete(index)));
            }
            (UiEvent::Dialog(D::ImportChecked(records)), About::Batch(rows, paste, _)) => {
                let found = ui_dialogs::suggestions(&self.store.borrow(), records);
                if let Some(found) = found {
                    let ticks = rows.borrow().iter().map(|row| row.checked).collect();
                    *self.pasted.borrow_mut() = Some((paste.borrow().clone(), ticks));
                    self.show_current(ui_dialogs::suggest(&self.bus, records.clone(), found));
                    return Some(false);
                }
                self.import(records);
            }
            (UiEvent::Dialog(D::ImportWithTags(records)), About::Suggest(..)) => self.import(records),
            (UiEvent::Dialog(D::BackToPaste), About::Suggest(records, _)) => {
                // The paste as it was, with its ticks.
                let (text, ticks) = self.pasted.borrow_mut().take().unwrap_or_else(|| {
                    (records.iter().map(|record| record.0.clone()).collect::<Vec<_>>().join("\n"), Vec::new())
                });
                let made = ui_dialogs::batch(&self.store.borrow(), &self.bus, &text);
                if let Ok(opened) = &made {
                    ui_dialogs::tick(&self.store.borrow(), opened, &ticks);
                }
                self.show_current(made);
                return Some(false);
            }
            (UiEvent::Dialog(D::SetGameWords(words)), About::GameWords) => {
                // 游戏词: saved at once, the dialog stays open; 黑名单's 游戏词 under the tags shows the new count.
                saved(self.store.borrow_mut().set_game_words(words.clone()));
                return Some(true);
            }
            (UiEvent::Dialog(D::Closed), _) | (UiEvent::GuestEdit(G::Close), _) | (UiEvent::Combo(C::Close), _) => {}
            (UiEvent::Scenes(S::Close), _) => {}
            (UiEvent::GuestEdit(G::Save { name, nickname, reason, scenes }), about) => {
                let mut store = self.store.borrow_mut();
                let scenes = &ui_dialogs::to_store(scenes);
                let before = GuestsBefore::of(&store);
                match about {
                    About::Me => saved(store.set_me(scenes)),
                    // 编辑嘉宾 says nothing and leaves an older toast and its 撤销 for its eight seconds.
                    About::Guest(Some(index)) => {
                        let was = self.was().concat();
                        match find_again(&store.likes, index, |like| like.name == was) {
                            Some(index) => saved(store.update_like(index, name, nickname, reason, scenes).map(drop)),
                            None => {
                                drop(store);
                                self.say(GONE);
                            }
                        }
                    }
                    // 添加嘉宾: 已加入嘉宾「昵称 or name」, with 撤销.
                    _ => match store.add_like(name, nickname, reason, scenes) {
                        Ok(Some(like)) => {
                            drop(store);
                            let shown = if like.nickname.is_empty() { like.name } else { like.nickname };
                            self.say_guests_undo(&format!("已加入嘉宾「{shown}」"), before);
                        }
                        Ok(None) => {}
                        Err(error) => eprintln!("save: {error}"),
                    },
                }
            }
            (UiEvent::GuestEdit(G::Delete), About::Guest(Some(index))) => {
                // 删除 in 编辑嘉宾 is the list's 删除: its toast and 撤销.
                let was = self.was().concat();
                self.close_current();
                let Some(index) = find_again(&self.store.borrow().likes, index, |like| like.name == was) else {
                    self.say(GONE);
                    return Some(false);
                };
                return self.apply(&UiEvent::Guests(crate::guests::GuestAction::DeleteGuest(index)));
            }
            (UiEvent::Combo(C::Delete), About::Combo(Some(at))) => {
                let was = self.was();
                self.close_current();
                let Some(at) = find_again(&self.store.borrow().combos, at, |combo| combo.names == was) else {
                    self.say(GONE);
                    return Some(false);
                };
                return self.apply(&UiEvent::Guests(crate::guests::GuestAction::DeleteCombo(at)));
            }
            (UiEvent::Combo(C::Save { names, scenes }), About::Combo(index)) => {
                let mut store = self.store.borrow_mut();
                let mut combos = store.combos.clone();
                let combo = data::store::Combo { names: names.clone(), scenes: ui_dialogs::to_store(scenes) };
                let was = self.was();
                match index.map(|at| find_again(&combos, at, |combo| combo.names == was)) {
                    None => combos.push(combo),
                    Some(Some(at)) => combos[at] = combo,
                    Some(None) => {
                        drop(store);
                        self.close_current();
                        self.say(GONE);
                        return Some(false);
                    }
                }
                // As 编辑嘉宾: an older toast and its 撤销 stay.
                saved(store.set_combos(combos));
            }
            _ => return None,
        }
        self.close_current();
        Some(true)
    }

    /// 添加 / 编辑's save, once a 嘉宾 of that name may move over: 添加 says so with
    /// 撤销 (which puts the 嘉宾 back too); 编辑 says nothing and drops an older 撤销, which would put this edit back too.
    fn save_name(&self, save: &NameSave) -> bool {
        let mut store = self.store.borrow_mut();
        let edit = save.edit.map(|index| find_again(&store.entries, index, |entry| entry.name == *self.edited.borrow()));
        if edit == Some(None) {
            // Before the 嘉宾 of that name is moved: nothing is changed.
            drop(store);
            self.say(GONE);
            return false;
        }
        let mut kept = ops::Undo::default();
        kept.keep(&store);
        kept.keep_likes(&store);
        // On the 黑名单 first, then off 嘉宾: whatever happens between, the name is on one of them.
        let edit = edit.flatten();
        let saved = match edit {
            None => store.add(&save.name, &save.detail, &save.tags),
            Some(index) => store.update_at(index, &save.name, &save.tags, &save.detail).map(|_| None),
        };
        if let Some(at) = store.like_index(&save.name) {
            if let Err(error) = store.move_like_out(at) {
                eprintln!("save: {error}");
            }
        }
        match edit {
            None => match saved {
                Ok(Some(entry)) => {
                    *self.undo.borrow_mut() = kept;
                    let say = format!("已加入黑名单「{}」", ops::listed(&store, &entry.name));
                    drop(store);
                    self.say_list(&ops::Outcome { say, undo: true, pick_tag: None });
                }
                Ok(None) => {}
                Err(error) => eprintln!("save: {error}"),
            },
            Some(_) => {
                if let Err(error) = saved {
                    eprintln!("save: {error}");
                }
                self.undo.borrow_mut().drop_it();
                self.drop_list_toast();
            }
        }
        true
    }

    fn import(&self, records: &[data::import::Record]) {
        let rows: Vec<(String, Vec<String>, String, Option<usize>)> = records
            .iter()
            .map(|(name, tags, reason, target)| (name.clone(), tags.clone(), reason.clone(), usize::try_from(*target).ok()))
            .collect();
        let began = std::time::Instant::now();
        let before = self.store.borrow().entries.len();
        let outcome = ops::import(&mut self.store.borrow_mut(), &mut self.undo.borrow_mut(), &rows);
        // 批量导入's 导入 in the log, timed: how long a list of this size takes on the player's PC.
        let took = began.elapsed().as_secs_f64() * 1000.0;
        let after = self.store.borrow().entries.len();
        self.notes.borrow_mut().push(format!("批量导入: {} rows imported onto {before} names in {took:.0} ms ({after} now).", rows.len()));
        match outcome {
            Ok(outcome) => self.say_list(&outcome),
            Err(error) => {
                self.notes.borrow_mut().push(format!("批量导入: not saved: {error}"));
                eprintln!("import: {error}");
            }
        }
    }
}

/// Said when 保存 or 删除 in a dialog finds what it opened on gone from its list.
const GONE: &str = "已经被删掉了，没有改动";

/// Where the person or 组合 a dialog opened on is now: at `index` as then, or wherever the list has it since.
fn find_again<T>(list: &[T], index: usize, same: impl Fn(&T) -> bool) -> Option<usize> {
    if list.get(index).is_some_and(&same) {
        return Some(index);
    }
    list.iter().position(same)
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

    /// The 嘉宾 as they were, and the 黑名单 and 组合 only where they changed.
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

/// A key the box took becomes 检查's hotkey only if it can be registered: one another program
/// holds is refused and the key it had before is kept, which works again as the box lets go. The box's note back.
/// The modifiers held with a key pressed in a hotkey box.
fn held_modifiers(ctrl: bool, alt: bool, shift: bool, meta: bool) -> Vec<win::hotkey::Modifier> {
    use win::hotkey::Modifier;
    let held = [(ctrl, Modifier::Ctrl), (alt, Modifier::Alt), (shift, Modifier::Shift), (meta, Modifier::Win)];
    held.iter().filter(|(on, _)| *on).map(|(_, m)| *m).collect()
}

/// A key an earlier version took that is no hotkey now (Shift+Q, Ctrl+S), and the one in its place.
fn dropped_note(what: &str, dropped: &str, now: &str) -> String {
    let instead = if now.is_empty() { "换一个".to_string() } else { format!("换成了 {now}") };
    format!("{what} {dropped} 已不能用，{instead}")
}

/// 检查 had the 场景 hotkey's key before there was one: why 场景 has none, until 检查 moves.
fn held_scene_note() -> String {
    format!("{DEFAULT_EFFECT_HOTKEY} 已经给检查用了，场景快捷键要另设一个")
}

/// What the hotkey box in 设置 and the 场景 hotkey's in 场景管理 say from the start.
fn start_notes(settings: &data::store::settings::Settings) -> (String, String) {
    let check = if settings.dropped_hotkey.is_empty() {
        String::new()
    } else {
        dropped_note("快捷键", &settings.dropped_hotkey, &settings.hotkey)
    };
    let scene = if !settings.dropped_effect_hotkey.is_empty() {
        dropped_note("场景快捷键", &settings.dropped_effect_hotkey, &settings.effect_hotkey)
    } else if settings.effect_hotkey.is_empty() && settings.hotkey == DEFAULT_EFFECT_HOTKEY {
        held_scene_note()
    } else {
        String::new()
    };
    (check, scene)
}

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

#[cfg(test)]
#[path = "ui_app_dialogs_tests.rs"]
mod dialogs_tests;

#[path = "ui_app_scene_music.rs"]
mod scene_music;

#[cfg(test)]
#[path = "ui_app_keys_tests.rs"]
mod keys_tests;

#[cfg(test)]
#[path = "ui_app_proof_tests.rs"]
mod proof_tests;
