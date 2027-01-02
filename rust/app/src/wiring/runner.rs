//! The running app without its windows: the check flow, the worker thread, the hotkeys, the glance and update
//! timers, the tray, saving 设置 and quitting. The window's 50 ms timer calls `pump`.

use super::flow::{Flow, Job, Ports};
use super::life::{self, Close, Do, UpdateClock, UpdateLook};
use super::startup::AppLog;
use super::startup::VERSION;
use super::stubs::{Tray, TrayAction, UpdateCheck};
use super::watch::GLANCE_INTERVAL_MS;
use super::worker::Worker;
use data::store::settings::Settings;
use data::store::Store;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

/// The 检查 hotkey's id; the 场景 hotkey is 2 (GlobalHotkey(..., 2)).
pub const CHECK_HOTKEY: i32 = 1;
pub const SCENE_HOTKEY: i32 = 2;

/// Where hotkey presses come from: the system's global hotkeys, or a script in tests.
pub trait Keys {
    /// The id of one press waiting, if any.
    fn poll(&mut self) -> Option<i32>;
    /// The ids of the keys another program holds (CHECK_HOTKEY, SCENE_HOTKEY), each said under its own box.
    fn taken(&self) -> Vec<i32> {
        Vec::new()
    }
}

/// The note under a hotkey's box when another program holds its key: shown,
/// so the key in the box is not taken for one that works ("" when the key is ours).
pub fn taken_note(taken: bool) -> String {
    if taken { "这个键被别的程序占了，换一个".to_string() } else { String::new() }
}

/// No hotkeys (off Windows, or none set).
pub struct NoKeys;

impl Keys for NoKeys {
    fn poll(&mut self) -> Option<i32> {
        None
    }
}

/// The global hotkeys of 设置, registered on this thread.
#[cfg(windows)]
pub struct SystemKeys {
    _held: Vec<win::global_hotkey::Registration>,
    taken: Vec<i32>,
}

#[cfg(windows)]
impl SystemKeys {
    /// Registers the 检查 and 场景 hotkeys; a key taken by another program is left out and said in the log.
    pub fn register(settings: &Settings, log: &AppLog) -> SystemKeys {
        let (mut held, mut taken) = (Vec::new(), Vec::new());
        for (id, text) in [(CHECK_HOTKEY, &settings.hotkey), (SCENE_HOTKEY, &settings.effect_hotkey)] {
            let Some(spec) = win::hotkey::parse_hotkey(text) else { continue };
            match win::global_hotkey::Registration::register(id, &spec) {
                Ok(registration) => held.push(registration),
                Err(error) => {
                    log.warn(&format!("Hotkey {} not registered: {error:?}", spec.display));
                    taken.push(id);
                }
            }
        }
        if !held.is_empty() {
            log.info(&format!("Hotkeys registered: {}", held.iter().map(|key| key.display()).collect::<Vec<_>>().join(", ")));
        }
        SystemKeys { _held: held, taken }
    }
}

#[cfg(windows)]
impl Keys for SystemKeys {
    fn poll(&mut self) -> Option<i32> {
        win::global_hotkey::poll()
    }
    fn taken(&self) -> Vec<i32> {
        self.taken.clone()
    }
}

/// Why 环境测试 did not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvRefused {
    NoChecker,
    Running,
    NoSample,
    NoThread,
}

pub struct Runner {
    pub flow: Flow,
    /// A newer release the last look found, for 发现新版本 to offer.
    pub offer: Option<data::update::Release>,
    /// The update being downloaded, and what it said since the window last took it (for the update dialog).
    installing: Option<Receiver<super::updates::Install>>,
    pub install_events: Vec<super::updates::Install>,
    /// The look running and 检查更新's answer; what the window does next (install, or open 发现新版本), taken once.
    pub update_talk: life::UpdateTalk,
    install_due: bool,
    announce_due: bool,
    /// 已更新到 <version>, until the player can read it (take_updated).
    pub updated: Option<String>,
    pub store: Rc<RefCell<Store>>,
    pub log: AppLog,
    pub root: PathBuf,
    pub updates: UpdateClock,
    worker: Worker,
    keys: Box<dyn Keys>,
    update_check: Box<dyn UpdateCheck>,
    before_check: Option<BeforeCheck>,
    placed: Option<Receiver<super::stubs::Rect>>,
    tester: Option<(MakeChecker, std::path::PathBuf)>,
    /// 环境测试: its card, and what comes after it.
    pub env: super::envrun::EnvRun,
    /// The last 环境测试's report, for 设置 and 导出日志.
    pub flow_report: Option<String>,
    tray: Box<dyn Tray>,
    tray_actions: Receiver<TrayAction>,
    started_at: Instant,
    next_glance: u64,
    logged: usize,
    /// The single-instance mutex, held for the life of the app.
    _claim: Option<Box<dyn std::any::Any>>,
}

/// Copies what the worker reads from the store, before a check.
pub type BeforeCheck = Box<dyn Fn(&Store)>;

/// The parts the runner is given (the real ones in main.rs, fakes in tests).
pub struct Parts {
    pub ports: Ports,
    pub worker: Worker,
    pub keys: Box<dyn Keys>,
    pub update_check: Box<dyn UpdateCheck>,
    pub tray: Box<dyn Tray>,
    pub tray_actions: Receiver<TrayAction>,
    pub installed: bool,
    /// Copies what the worker reads from the store (the lists, the scenes' sounds) before each check.
    pub before_check: Option<BeforeCheck>,
    /// The button's box from a check that found the lobby (the checker's `placed`).
    pub placed: Option<Receiver<super::stubs::Rect>>,
    /// Makes a checker for 环境测试, and where the sample lobby is.
    pub tester: Option<(MakeChecker, std::path::PathBuf)>,
}

/// A fresh pipeline checker (环境测试 runs on a thread of its own).
pub type MakeChecker = Box<dyn Fn() -> super::engine::PipelineChecker>;

impl Runner {
    pub fn new(root: PathBuf, log: AppLog, claim: Option<Box<dyn std::any::Any>>, store: Rc<RefCell<Store>>, parts: Parts) -> Runner {
        let mode = life::mode_of(&store.borrow().settings);
        let mut flow = Flow::new(mode, parts.ports);
        // The scenes whose pictures take a while are made ahead a moment after the start.
        flow.warm_ahead_soon(0.0);
        Runner {
            flow,
            offer: None,
            installing: None,
            install_events: Vec::new(),
            update_talk: life::UpdateTalk::default(),
            install_due: false,
            announce_due: false,
            updated: None,
            store,
            log,
            root,
            updates: UpdateClock::new(parts.installed),
            worker: parts.worker,
            keys: parts.keys,
            update_check: parts.update_check,
            before_check: parts.before_check,
            placed: parts.placed,
            tester: parts.tester,
            env: super::envrun::EnvRun::default(),
            flow_report: None,
            tray: parts.tray,
            tray_actions: parts.tray_actions,
            started_at: Instant::now(),
            next_glance: GLANCE_INTERVAL_MS,
            logged: 0,
            _claim: claim,
        }
    }

    fn now_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
    }

    fn request(&self, job: Option<Job>) {
        if let (Some(Job::Check), Some(copy)) = (job, &self.before_check) {
            copy(&self.store.borrow());
        }
        if let Some(job) = job {
            self.worker.request(job);
        }
    }

    /// The models are still loading: the pill says 正在准备识别.
    pub fn warming(&self) -> bool {
        self.worker.warming()
    }

    /// The models loaded: names can be read on this PC.
    pub fn reads(&self) -> bool {
        self.worker.reads()
    }

    /// 立即检查: the hotkey, the tray's item.
    pub fn check_now(&mut self) {
        if self.worker.warming() {
            // Still loading the models: this press does nothing.
            self.log.info("Hotkey: busy, the press was ignored.");
            return;
        }
        let job = self.flow.hotkey(self.now_ms() as f64 / 1000.0);
        self.request(job);
    }

    /// One turn of the loop. Returns what the window has to do (show itself, 设置, quit).
    pub fn pump(&mut self) -> Vec<Do> {
        let now = self.now_ms();
        let seconds = now as f64 / 1000.0;
        while let Some(button) = self.placed.as_ref().and_then(|placed| placed.try_recv().ok()) {
            self.flow.lobby_placed(button);
        }
        if let Some(error) = self.worker.take_warm_failure() {
            self.flow.report_problem(&error);
        }
        while let Ok(done) = self.worker.results.try_recv() {
            let next = self.flow.done(done, seconds);
            self.request(next);
        }
        while let Some(id) = self.keys.poll() {
            if id == CHECK_HOTKEY {
                self.log.info("Hotkey: 检查 pressed.");
                self.check_now();
            }
            if id == SCENE_HOTKEY {
                self.log.info("Hotkey: 场景 pressed.");
                let (scene, stream) = {
                    let settings = &self.store.borrow().settings;
                    (settings.quick_scene.clone(), settings.stream_mode)
                };
                self.flow.quick_play(&scene, || quick_place(stream), seconds);
            }
        }
        if now >= self.next_glance {
            self.next_glance = now + GLANCE_INTERVAL_MS;
            let job = self.flow.tick(seconds);
            self.request(job);
        }
        // No look while a version downloads.
        self.updates.updating = self.updating();
        if let Some(look) = self.updates.tick(now) {
            self.look_for_update(look);
        }
        // One that plays has its own faster timer (main.rs), so no frame is drawn twice.
        if !self.scene_running() {
            self.scene_turn();
        }
        {
            let stream = self.store.borrow().settings.stream_mode;
            self.flow.warm_ahead_when_due(seconds, || quick_place(stream).0);
        }
        for note in self.flow.ports.scenes.notes() {
            self.log.info(&note);
        }
        self.flow.ports.overlay.tick();
        self.flow.ports.notice.tick();
        if let Some(events) = &self.installing {
            let said: Vec<_> = events.try_iter().collect();
            if said.iter().any(|event| !matches!(event, super::updates::Install::Progress(..))) {
                self.installing = None;
            }
            for event in &said {
                if !matches!(event, super::updates::Install::Progress(..)) {
                    self.log.info(&format!("Update: {event:?}"));
                }
            }
            self.install_events.extend(said);
        }
        let tested = self.env.pump(self.now_ms());
        if tested.passed {
            // The sample read right: no test at the next start, and 开机启动 may stay in the tray.
            self.log.info("环境测试: the sample read right; env_checked is this version.");
            self.change_settings(|settings| {
                let changed = settings.env_checked != VERSION;
                settings.env_checked = VERSION.to_string();
                changed
            });
        }
        if let Some(test) = tested.done {
            let report = test.text();
            if test.error.is_empty() {
                self.log.info(&format!("环境测试 took {:.2} s in all:\n{report}", tested.seconds));
            } else {
                self.log.warn(&format!("环境测试 failed: {}", test.error));
            }
            self.flow_report = Some(report);
        }
        if let Some(found) = self.update_check.poll() {
            self.update_answered(found);
        }
        let mut asks = Vec::new();
        while let Ok(action) = self.tray_actions.try_recv() {
            match life::on_tray(action) {
                Do::CheckNow => self.check_now(),
                other => asks.push(other),
            }
        }
        self.flush_log();
        asks
    }

    /// A 嘉宾 scene plays or is being made: `scene_turn` runs every 33 ms until it has ended.
    pub fn scene_running(&self) -> bool {
        self.flow.ports.scenes.running()
    }

    /// The scene's next frame, then the music that waited for it. True while there is more to draw.
    pub fn scene_turn(&mut self) -> bool {
        self.flow.ports.scenes.tick();
        self.flow.scenes_ticked();
        self.scene_running()
    }

    fn look_for_update(&mut self, look: UpdateLook) {
        if self.update_check.check() {
            self.update_talk.looking(look, false);
            self.log.info(&format!("Update: looking ({look:?})."));
        }
    }

    /// A look's answer: at start or from 检查更新 a new
    /// version installs; found while the app is open it is offered as 有更新.
    pub fn update_answered(&mut self, found: super::updates::Found) {
        match &found {
            Ok(Some(release)) => self.log.info(&format!("Update: {} is out.", release.version)),
            Ok(None) => self.log.info("Update: this is the newest."),
            Err(error) => self.log.warn(&format!("Update: {}", error.message())),
        }
        let then = self.update_talk.answered(&found, self.installing.is_some());
        // While one installs, the release it restarts into stays the one offered.
        if let (Ok(Some(release)), None) = (found, &self.installing) {
            self.offer = Some(release);
        }
        match then {
            life::UpdateThen::Install => self.install_due = true,
            life::UpdateThen::Offer { announce } => {
                self.log.info("Update: offered as 有更新.");
                self.announce_due |= announce;
            }
            life::UpdateThen::Nothing => {}
        }
    }

    /// The version was not installed after all: 跳过 or 前往下载 closed
    /// 正在更新, or the download in the tray failed. It is offered as 有更新 to try again, 发现新版本 opening under it the
    /// first time; the next start tries too.
    pub fn offer_again(&mut self) {
        let Some(version) = self.offer.as_ref().map(|release| release.version.clone()) else { return };
        self.log.info(&format!("Update: {version} offered again as 有更新."));
        self.announce_due |= self.update_talk.offer(&version);
    }

    /// 检查更新 in 设置: once 有更新 is up it installs that version; otherwise a look now,
    /// whose answer shows beside the button. A copy run from source cannot update, and says so.
    pub fn check_updates_now(&mut self) {
        self.check_updates(super::startup::install_root().is_some());
    }

    pub fn check_updates(&mut self, installed: bool) {
        if !installed {
            self.update_talk.say("源码运行时不能更新", true);
            self.log.info("Update: not looked for: this copy is not installed.");
            return;
        }
        if self.offer.is_some() && !self.updating() {
            self.install_due = true;
            return;
        }
        if self.updating() || !self.update_check.check() {
            return;
        }
        self.update_talk.looking(UpdateLook::Install, true);
        self.log.info(&format!("Update: looking ({:?}, asked).", UpdateLook::Install));
    }

    /// A version is being downloaded.
    pub fn updating(&self) -> bool {
        self.installing.is_some()
    }

    /// The version found is to install now (at start, or 检查更新), once.
    pub fn take_install_due(&mut self) -> bool {
        std::mem::take(&mut self.install_due)
    }

    /// 发现新版本 is to open under 有更新 (the first time a version is found while the app is open), once.
    /// The middle of the game's button from the last check, on the desktop: 直播姬's check that
    /// the game's window is not over 直播画面 looks there.
    pub fn game_point(&self) -> Option<(i32, i32)> {
        self.flow.last_game.map(|(_, button)| (button.x + button.w / 2, button.y + button.h / 2))
    }

    /// Whether 发现新版本 waits to be shown.
    pub fn announce_due(&self) -> bool {
        self.announce_due
    }

    pub fn take_announce_due(&mut self) -> bool {
        std::mem::take(&mut self.announce_due)
    }

    /// 已更新到 for the toast, once, and only with no 环境测试 card up: the card runs right after every update and covers
    /// the whole window for longer than the toast stays.
    pub fn take_updated(&mut self) -> Option<String> {
        if self.env.card.state != super::setup::State::Idle {
            return None;
        }
        self.updated.take()
    }

    /// 更新: download the release offered and stage it; false when there is none, or no release folder to stage in.
    pub fn start_install(&mut self) -> bool {
        let (Some(release), Some(install)) = (self.offer.clone(), super::startup::install_root()) else { return false };
        if self.installing.is_some() {
            return false;
        }
        let connect = super::updates::connect(VERSION);
        self.log.info(&format!("Update: downloading {}.", release.version));
        self.installing = Some(super::updates::install(release, self.root.clone(), install, connect));
        true
    }

    /// After the window opens, once 使用声明 is agreed to: 环境测试 when it is due, else the welcome guide.
    pub fn begin(&mut self) {
        if !self.start_env_test(false) {
            self.env.skip();
        }
    }

    /// 环境测试: on the first open and after an update, or from 设置 › 环境测试 (`force`, ending in the report). False
    /// when it is not due, one runs, or there is no checker or sample.
    pub fn start_env_test(&mut self, force: bool) -> bool {
        if !super::envrun::EnvRun::due(&self.store.borrow().settings.env_checked, VERSION, force) {
            return false;
        }
        if force {
            self.log.info("环境测试 started from 设置.");
        }
        self.launch_env_test(force).is_ok()
    }

    /// 设置 › 环境测试 › 开始: the test from the start, ending in the report. None when it started (its card shows);
    /// else the words for 设置's toast, so the button never does nothing.
    pub fn press_env_test(&mut self) -> Option<&'static str> {
        self.log.info("环境测试 started from 设置.");
        match self.launch_env_test(true) {
            Ok(()) => None,
            Err(EnvRefused::Running) => {
                // The first open's test still runs: it goes on and ends in the report.
                self.env.force_report();
                Some("正在测试，测完会显示结果")
            }
            Err(EnvRefused::NoChecker) => Some("识别还没准备好，等会儿再测"),
            Err(EnvRefused::NoSample) => Some("缺少示例图，请重新下载完整版"),
            Err(EnvRefused::NoThread) => Some("环境测试没开始，再试一次"),
        }
    }

    /// The card's 重试: the test again, ending as the first try would.
    pub fn retry_env_test(&mut self) -> bool {
        let forced = self.env.forced();
        self.launch_env_test(forced).is_ok()
    }

    fn launch_env_test(&mut self, forced: bool) -> Result<(), EnvRefused> {
        let refused = |log: &AppLog, why: EnvRefused| {
            log.warn(&format!("环境测试: not started: {why:?}."));
            Err(why)
        };
        let Some((make, assets)) = &self.tester else { return refused(&self.log, EnvRefused::NoChecker) };
        if self.env.running() {
            return refused(&self.log, EnvRefused::Running);
        }
        let Some(lobby) = super::envtest::sample(assets) else {
            self.log.warn(&format!("环境测试: no sample lobby in {}.", assets.display()));
            return Err(EnvRefused::NoSample);
        };
        let mut checker = make();
        let (sender, answer) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new().name("EnvironmentTest".into()).spawn(move || {
            use super::envrun::Message;
            let news = sender.clone();
            let mut say = move |said| drop(news.send(Message::News(said)));
            // A panic inside (OpenCV, the models) fails the test instead of leaving it running forever; the panic hook
            // (main.rs) puts why in the log.
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                super::envtest::run(&mut checker, &mut super::worker::RealScreen, &lobby, 3, &mut say)
            }));
            let test = ran.unwrap_or_else(|_| data::diag::FlowTest { error: "环境测试出错，再试一次".into(), ..Default::default() });
            let _ = sender.send(Message::Done(test));
        });
        if started.is_err() {
            return refused(&self.log, EnvRefused::NoThread);
        }
        self.env.begin(answer, forced);
        self.log.info("环境测试: started.");
        Ok(())
    }

    /// 全局声音: 静音 stops what plays now.
    pub fn set_muted(&mut self, muted: bool) {
        self.flow.ports.player.set_muted(muted);
    }

    /// The music for 场景管理's ▶s and 选择片段, each 场景's 音量 and song first copied from the store as it is now (the
    /// sound reads a copy: it cannot borrow the store).
    pub fn scene_music(&mut self) -> Option<&mut sound::music::ThemeMusic> {
        if let Some(copy) = &self.before_check {
            copy(&self.store.borrow());
        }
        self.flow.ports.player.music()
    }

    /// The hotkeys changed in 设置: the new ones replace the old.
    pub fn set_keys(&mut self, keys: Box<dyn Keys>) {
        self.keys = keys;
    }

    /// The 检查 hotkey box's note: another program holds its key. Said in 手动检查 only, where the key is used.
    pub fn hotkey_note(&self) -> String {
        let manual = !self.store.borrow().settings.auto_capture;
        taken_note(manual && self.keys.taken().contains(&CHECK_HOTKEY))
    }

    /// 场景管理's hotkey note: another program holds the 场景 key.
    pub fn scene_key_note(&self) -> String {
        taken_note(self.keys.taken().contains(&SCENE_HOTKEY))
    }

    /// The window is in front again.
    pub fn window_returned(&mut self) {
        self.updates.updating = self.updating();
        if let Some(look) = self.updates.on_return(self.now_ms()) {
            self.look_for_update(look);
        }
    }

    fn flush_log(&mut self) {
        for line in &self.flow.log[self.logged..] {
            self.log.info(line);
        }
        self.logged = self.flow.log.len();
    }

    /// A change in 设置, saved at once (store.save_settings), and the flow told.
    pub fn change_settings(&mut self, change: impl FnOnce(&mut Settings) -> bool) -> bool {
        let mut store = self.store.borrow_mut();
        if !change(&mut store.settings) {
            return false;
        }
        if let Err(error) = store.save_settings() {
            self.log.warn(&format!("Settings not saved: {error}"));
        }
        let mode = life::mode_of(&store.settings);
        drop(store);
        self.flow.set_mode(mode);
        true
    }

    /// 清空数据 reset the store: the flow takes its settings as they are now (基础模式, 手动, 使用声明 to agree again).
    pub fn settings_reset(&mut self) {
        let mode = life::mode_of(&self.store.borrow().settings);
        self.flow.set_mode(mode);
    }

    /// The window's X, or 退出.
    pub fn close(&mut self, by_player: bool) -> Close {
        let close = life::on_close(&self.store.borrow().settings, self.tray.visible(), by_player);
        match close {
            Close::ToTray => self.log.info("Window: closed to the tray."),
            Close::Quit => self.log.info("Asked to quit."),
        }
        close
    }

    /// Everything stops: the marks, the scene, the worker (after its job), and the log says the app closed.
    pub fn quit(&mut self, code: i32) {
        self.flow.hide_marks();
        self.flow.ports.scenes.stop();
        if let Some(line) = self.store.borrow().save_before_exit() {
            self.log.warn(&line);
        }
        if !self.worker.stop() {
            self.log.warn("The check thread was still running at exit.");
        }
        // The tray icon goes now (its Drop removes it): the window's callbacks may keep the runner alive past the
        // event loop, and an icon left behind stays in the notification area until the mouse passes over it.
        self.tray = Box::new(super::stubs::Quiet);
        self.flush_log();
        self.log.info(&format!("Exit {code}"));
        data::logs::mark_closed(&self.root);
    }
}


/// Where the 场景 hotkey plays with no lobby found yet: with 直播模式 in the window 直播姬 shows the
/// game with, else in the window under the pointer, else on the pointer's screen; one screen, never the whole desktop.
#[cfg(windows)]
fn quick_place(stream_mode: bool) -> (super::stubs::Rect, String, super::stubs::Rect) {
    use pipeline::game_area::{cursor_pos, inner_rect_of, monitor_at, window_rect_at};
    use win::livehime::{desktop, game_capture, SceneWatch};
    let stream = stream_mode.then(|| SceneWatch::new(None).scene()).flatten().and_then(|scene| {
        let capture = game_capture(Some(&scene), super::area::STREAM_TITLE)?;
        let (left, top, right, bottom) = desktop::client_rect(&capture.title, &capture.window_class)?;
        let inner = inner_rect_of(desktop::window_of(&capture.title, &capture.window_class), (left + right) as i32 / 2, (top + bottom) as i32 / 2);
        let what = if capture.exe.is_empty() { &capture.title } else { &capture.exe };
        Some((super::area::from_ltrb([left, top, right, bottom]), inner, format!("直播姬's capture ({what})")))
    });
    let (x, y) = cursor_pos().unwrap_or((0, 0));
    let screen = monitor_at(x, y).map_or_else(|| super::area::from_ltrb([0, 0, 1920, 1080]), super::area::from_ltrb);
    // 直播画面 mirrors the window 直播姬 captures, else the pointer's screen.
    let frame = stream.as_ref().map_or(screen, |(window, ..)| *window);
    let (game, where_) = super::area::quick_place(stream, screen, window_rect_at(x, y, &[], true));
    (game, where_, frame)
}

#[cfg(not(windows))]
fn quick_place(_stream_mode: bool) -> (super::stubs::Rect, String, super::stubs::Rect) {
    let screen = super::stubs::Rect { x: 0, y: 0, w: 1920, h: 1080 };
    let (game, where_) = super::area::quick_place(None, screen, None);
    (game, where_, screen)
}

#[cfg(test)]
mod key_note_tests {
    use super::*;

    #[test]
    fn a_taken_key_is_said_in_v101s_words() {
        assert_eq!(taken_note(false), "");
        assert_eq!(taken_note(true), "这个键被别的程序占了，换一个");
    }

    #[test]
    fn keys_hold_nothing_taken_unless_they_say_so() {
        assert!(NoKeys.taken().is_empty());
    }

    /// A tray whose icon is gone once it is dropped.
    struct Icon(Rc<std::cell::Cell<bool>>);

    impl Tray for Icon {
        fn visible(&self) -> bool {
            true
        }
    }

    impl Drop for Icon {
        fn drop(&mut self) {
            self.0.set(false);
        }
    }

    struct NoChecks;

    impl super::super::stubs::Checker for NoChecks {
        fn check(&mut self, _frame: &win::frame::Frame) -> Result<super::super::stubs::CheckResult, super::super::stubs::CheckError> {
            Err(super::super::stubs::CheckError::default())
        }
        fn glance(&mut self, _band: &win::frame::Frame) -> Result<bool, super::super::stubs::CheckError> {
            Ok(false)
        }
    }

    #[test]
    fn quitting_takes_the_tray_icon_away_while_the_runner_lives_on() {
        use super::super::stubs::Quiet;
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(RefCell::new(Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default())));
        let shown = Rc::new(std::cell::Cell::new(true));
        let ports = Ports {
            overlay: Box::new(Quiet),
            notice: Box::new(Quiet),
            scenes: Box::new(Quiet),
            player: Box::new(Quiet),
            records: Box::new(super::super::records::StoreRecords::new(store.clone(), 0)),
        };
        let parts = Parts {
            ports,
            worker: Worker::start(Box::new(super::super::worker::RealScreen), Box::new(NoChecks)),
            keys: Box::new(NoKeys),
            update_check: Box::new(Quiet),
            tray: Box::new(Icon(shown.clone())),
            tray_actions: std::sync::mpsc::channel().1,
            installed: false,
            before_check: None,
            placed: None,
            tester: None,
        };
        let mut runner = Runner::new(dir.path().to_path_buf(), AppLog::none(), None, store, parts);
        runner.quit(0);
        assert!(!shown.get(), "the icon is removed in quit(), not whenever the runner is dropped");
        drop(runner);
    }

    /// Keys another program holds, by id.
    struct Taken(Vec<i32>);

    impl Keys for Taken {
        fn poll(&mut self) -> Option<i32> {
            None
        }
        fn taken(&self) -> Vec<i32> {
            self.0.clone()
        }
    }

    /// Each taken key is said under its own box, in v1.0.1's words;
    /// 检查's only in 手动检查, where its key is used.
    #[test]
    fn each_taken_key_is_said_under_its_own_box() {
        use super::super::stubs::Quiet;
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(RefCell::new(Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default())));
        let parts = Parts {
            ports: Ports {
                overlay: Box::new(Quiet),
                notice: Box::new(Quiet),
                scenes: Box::new(Quiet),
                player: Box::new(Quiet),
                records: Box::new(super::super::records::StoreRecords::new(store.clone(), 0)),
            },
            worker: Worker::start(Box::new(super::super::worker::RealScreen), Box::new(NoChecks)),
            keys: Box::new(NoKeys),
            update_check: Box::new(Quiet),
            tray: Box::new(Icon(Rc::new(std::cell::Cell::new(true)))),
            tray_actions: std::sync::mpsc::channel().1,
            installed: false,
            before_check: None,
            placed: None,
            tester: None,
        };
        let mut runner = Runner::new(dir.path().to_path_buf(), AppLog::none(), None, store.clone(), parts);
        let held = "这个键被别的程序占了，换一个";
        assert_eq!((runner.hotkey_note(), runner.scene_key_note()), (String::new(), String::new()));
        store.borrow_mut().settings.auto_capture = false;
        runner.set_keys(Box::new(Taken(vec![SCENE_HOTKEY])));
        assert_eq!((runner.hotkey_note(), runner.scene_key_note()), (String::new(), held.to_string()));
        runner.set_keys(Box::new(Taken(vec![CHECK_HOTKEY])));
        assert_eq!((runner.hotkey_note(), runner.scene_key_note()), (held.to_string(), String::new()));
        store.borrow_mut().settings.auto_capture = true;
        assert_eq!(runner.hotkey_note(), "", "in 自动检查 the 检查 key is not used: nothing is said");
        runner.quit(0);
    }
}

#[cfg(test)]
#[path = "runner_update_tests.rs"]
mod update_tests;
