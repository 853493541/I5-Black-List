//! The check flow, without the drawing: hotkey or 自动检查 glance → screen copy → check → the
//! marks, the corner message, the 嘉宾 scene and its music. A state machine with time passed in, so it is tested
//! with fakes; the runner does the jobs it asks for on a worker thread and hands back what they found.

use super::stubs::{CheckError, CheckResult, Followed, Look, Rect, Notice, NoticeKind, Overlay, Player, ScenePlayer, Stage, Target};
use super::watch::LobbyWatch;
use data::store::scans::Recorded;

/// Work for the worker thread: one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Copy every screen and read the lobby.
    Check,
    /// Copy the top band and look for 推演成功.
    Glance,
    /// The same on the screen of this game only, whose lobby was checked and may still be up.
    GlanceOn(Rect),
}

/// What a player can do when Windows gives only a black picture of the game (exclusive full screen).
pub const BLACK: &str = "截到的画面是黑的，把游戏改成窗口或无边框模式再试";
/// How long 自动检查 sees black before it says so: a game's loading screen is black for a moment too.
const BLACK_S: f64 = 5.0;

/// What a job brought back.
#[derive(Debug, Clone, PartialEq)]
pub enum Done {
    Checked(Result<CheckResult, CheckError>),
    Glanced(Result<bool, CheckError>),
    /// No 推演成功, and the screen in use is black in the copy.
    GlancedBlack,
}

/// The 设置 the flow reads: 方式, 显示, 直播模式, and whether 使用声明 was agreed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mode {
    pub auto: bool,
    pub safe: bool,
    pub stream: bool,
    pub disclaimer: bool,
}

impl Mode {
    /// Where the marks go: over the game in 完整模式, only into 直播模式's window in 基础模式
    /// with 直播模式, nowhere in plain 基础模式.
    pub fn target(&self) -> Option<Target> {
        match (self.safe, self.stream) {
            (false, _) => Some(Target::Screen),
            (true, true) => Some(Target::Stream),
            (true, false) => None,
        }
    }
}

/// Who greets a lobby: "combo", "guest", "me" or nobody, and the scene picked for it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Greeting {
    pub who: String,
    pub scene: String,
}

/// The lists, as the flow needs them.
pub trait Records {
    /// Save the check in 记录, and what became of it (`Unsaved` when the file could not be written).
    fn add_scan(&mut self, result: &CheckResult, elapsed: Option<f64>) -> Recorded;
    /// The 嘉宾 in this lobby, in seat order, each once; a 黑名单 seat is no 嘉宾's.
    fn likes_in(&self, result: &CheckResult) -> Vec<String>;
    /// The scene for this lobby.
    fn greeting(&self, likes: &[String], blacklisted: bool) -> Greeting;
    /// Every scene a lobby or the 场景 hotkey may play now; all of them with 随机 anywhere.
    fn may_play(&self) -> Vec<String> {
        Vec::new()
    }
    /// A same-minute check that `add_scan` merged (`Filled`): its unread seats take the names 记录 kept, and the
    /// marks are matched again from them, so a mark seen at the first press stays at the second.
    fn apply_filled(&self, _result: &mut CheckResult) {}
    /// The lobby is gone: the next one draws its own scene from a choice of several.
    fn new_lobby(&mut self) {}
}

/// What the main window's status line says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    /// 检查失败, with the plain reason.
    Failed(String),
    NoLobby,
    Shown(Look),
}

/// What went wrong, for the header pill: 识别还没准备好, 截屏失败 or 检查失败, with the plain reason
/// as its tip. It stays until a glance or a check works again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub label: String,
    pub tip: String,
    /// The error as it came, said in the log once per new one.
    pub raw: String,
}

impl Problem {
    pub fn of(error: &CheckError) -> Problem {
        // 识别还没准备好 and 截屏失败 name their step already; 检查失败 says which.
        let label = if error.step == "unzip" {
            error.message.clone()
        } else if error.models {
            "识别还没准备好".to_string()
        } else if error.capture {
            "截屏失败".to_string()
        } else {
            match error.step {
                "read" => "检查失败：没读出名字",
                "crash" => "检查失败：程序出错",
                "worker" => "检查失败：没能开始",
                "record write" => "已检查，记录没存上",
                _ => "检查失败",
            }
            .to_string()
        };
        let raw = match (error.message.trim(), error.detail.trim()) {
            ("", "") => label.clone(),
            (message, "") => message.to_string(),
            ("", detail) => detail.to_string(),
            (message, detail) => format!("{message} ({detail})"),
        };
        Problem { label, tip: plain_error(error, "检查失败，等会儿再试"), raw }
    }
}

/// The parts the flow drives.
pub struct Ports {
    pub overlay: Box<dyn Overlay>,
    pub notice: Box<dyn Notice>,
    pub scenes: Box<dyn ScenePlayer>,
    pub player: Box<dyn Player>,
    pub records: Box<dyn Records>,
}

pub struct Flow {
    pub mode: Mode,
    pub ports: Ports,
    pub watch: LobbyWatch,
    pub status: Status,
    /// What the header pill says went wrong, until checks work again.
    pub problem: Option<Problem>,
    /// What happened, in the log's words.
    pub log: Vec<String>,
    pub check_number: u32,
    /// Checks that reached 记录: the page shows the newest each time.
    pub recorded: u32,
    busy: bool,
    manual: bool,
    live: bool,
    rescan: bool,
    panel_shown: bool,
    /// When the lobby's marks last came up (the flow's clock), for the log line that says when and why they came down.
    shown_at: f64,
    glance_pause_until: f64,
    pub(super) check_started: Option<f64>,
    played: Option<Greeting>,
    /// The last lobby's game and button, as a check found them (the 场景 hotkey plays there).
    pub(super) last_game: Option<(Rect, Rect)>,
    /// That game's whole window, what 直播画面 mirrors.
    pub(super) last_frame: Option<Rect>,
    /// When the 场景 hotkey's play ends.
    pub(super) quick_until: Option<f64>,
    /// Whether a Direct3D game holds the screen in exclusive full screen.
    pub exclusive_fullscreen: fn() -> bool,
    /// The program in front, by its process number.
    pub front_program: fn() -> u32,
    /// Since when every glance was black, and the programs in front as 自动检查 said so: once per start of the game.
    black_since: Option<f64>,
    black_told: Vec<u32>,
    /// The music of a scene still being made, started once it shows.
    tune_waiting: Option<String>,
    /// The music's turn as that music was asked for: moved on, ▶ on 场景管理 took the music meanwhile.
    tune_turn: Option<u64>,
    /// The music waiting greets a lobby (not the 场景 hotkey's): dropped unheard, that lobby is greeted as new.
    pub(super) tune_greets: bool,
    /// The music's turn once the 场景 hotkey's play had its music: moved on, it is another's since.
    pub(super) quick_turn: Option<u64>,
    /// When the scenes whose pictures take a while are made ahead next.
    ahead_at: Option<f64>,
    /// The corner message up is 检查中: a check that fails or finds no lobby unasked takes
    /// only that one down, never a result still worth reading.
    notice_checking: bool,
}

/// How long after the start or a lobby shown its scenes are made ahead.
pub const AHEAD_S: f64 = 3.0;

impl Flow {
    pub fn new(mode: Mode, ports: Ports) -> Self {
        Flow {
            mode,
            ports,
            watch: LobbyWatch::default(),
            status: Status::Idle,
            problem: None,
            log: Vec::new(),
            check_number: 0,
            recorded: 0,
            busy: false,
            manual: false,
            live: false,
            rescan: false,
            panel_shown: false,
            shown_at: 0.0,
            glance_pause_until: 0.0,
            check_started: None,
            played: None,
            last_game: None,
            last_frame: None,
            quick_until: None,
            exclusive_fullscreen: pipeline::game_area::exclusive_fullscreen,
            front_program: pipeline::game_area::front_program,
            black_since: None,
            black_told: Vec::new(),
            tune_waiting: None,
            tune_turn: None,
            tune_greets: false,
            notice_checking: false,
            quick_turn: None,
            ahead_at: None,
        }
    }

    /// The scenes whose pictures take a while are made ahead in a moment (warm_ahead_soon).
    pub fn warm_ahead_soon(&mut self, now: f64) {
        self.ahead_at = Some(now + AHEAD_S);
    }

    /// Makes them, when it is time: for the game as the last lobby found it, else `place` (the screen
    /// before any lobby), with the lobby's button where the lobby puts it. Not while a check runs or a scene plays,
    /// which it would slow: a while after.
    pub fn warm_ahead_when_due(&mut self, now: f64, place: impl FnOnce() -> Rect) {
        if self.ahead_at.is_none_or(|at| now < at) {
            return;
        }
        if self.busy || self.ports.scenes.covers_screen() || self.ports.scenes.waiting() || self.quick_until.is_some() {
            self.ahead_at = Some(now + AHEAD_S);
            return;
        }
        self.ahead_at = None;
        let Some(target) = self.mode.target() else { return };
        let (game, button) = self.last_game.unwrap_or_else(|| {
            let game = place();
            (game, super::quick::button_on(game))
        });
        for key in self.ports.records.may_play() {
            if stage::clock::WARMED.contains(&key.as_str()) && !self.ports.scenes.warm_ahead(&key, Stage { game, button, target }) {
                // One at a time: the next once this one is made.
                self.ahead_at = Some(now + AHEAD_S);
                return;
            }
        }
    }

    /// One turn of the window's timer, after the scenes': the music waiting for its scene starts as it shows,
    /// unless ▶ on 场景管理 took the music while it was being made: the player's last ask keeps it.
    pub fn scenes_ticked(&mut self) {
        if self.tune_waiting.is_some() && !self.ports.scenes.waiting() {
            if let Some(tune) = self.tune_waiting.take() {
                self.tune_greets = false;
                if self.ports.player.music_turn() == self.tune_turn {
                    self.ports.player.play_tune(&tune);
                    if self.quick_until.is_some() {
                        self.quick_turn = self.ports.player.music_turn();
                    }
                }
            }
        }
    }

    /// The scene comes down. One still being made never showed: its music never starts, and the lobby it was to greet
    /// is not greeted, so checked again it gets its scene and music.
    pub(super) fn stop_scene(&mut self) {
        self.ports.scenes.stop();
        if self.tune_waiting.take().is_some() && std::mem::take(&mut self.tune_greets) {
            self.ports.player.ungreet();
            self.played = None;
        }
    }

    /// A scene just asked for: its music now, or once its pictures are made.
    pub(super) fn tune_with_scene(&mut self, scene: &str) {
        if self.ports.scenes.waiting() {
            self.tune_waiting = Some(scene.to_string());
            self.tune_turn = self.ports.player.music_turn();
            self.say(format!("Scene {scene} is being made first: its music starts with it."));
        } else {
            self.ports.player.play_tune(scene);
        }
    }

    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Whether a lobby's marks are up.
    pub fn marks_shown(&self) -> bool {
        self.panel_shown
    }

    /// Whether the 400 ms glance timer runs: in 自动检查, and while marks are up (to take them down).
    pub fn watching(&self) -> bool {
        self.mode.auto || self.panel_shown
    }

    fn say(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }

    /// Say what went wrong in the header. A check that silently stops is worse than an error.
    pub fn report_problem(&mut self, error: &CheckError) {
        let problem = Problem::of(error);
        if self.problem.as_ref().map(|shown| &shown.raw) != Some(&problem.raw) {
            let step = if error.step.is_empty() { "check" } else { error.step };
            self.say(format!("{} (step: {step}): {}", problem.label, problem.raw));
        }
        self.problem = Some(problem);
    }

    /// Checks work again: the pill goes back to 手动检查 or 自动检查中.
    fn clear_problem(&mut self) {
        if self.problem.take().is_some() {
            self.say("Checks work again.");
        }
    }

    /// The 检查 hotkey, or 立即检查 in the tray (check_now).
    pub fn hotkey(&mut self, now: f64) -> Option<Job> {
        self.say("Hotkey: checking.");
        if !self.mode.disclaimer {
            // Not "busy": nothing runs, the data folder has not agreed to 使用声明 yet.
            self.say("Hotkey: 使用声明 not agreed to yet, no check.");
            return None;
        }
        self.rescan = false;
        if self.start(now) {
            self.manual = true;
            return Some(Job::Check);
        }
        self.say("Hotkey: busy, the press was ignored.");
        None
    }

    /// The glance timer.
    pub fn tick(&mut self, now: f64) -> Option<Job> {
        if self.quick_until.is_some_and(|until| now >= until) {
            self.quick_over(now);
        }
        if self.panel_shown {
            self.follow(now);
        }
        if !self.watching() || now < self.glance_pause_until || self.ports.scenes.covers_screen() || self.busy {
            return None;
        }
        self.busy = true;
        // The checked lobby's own screen until it is gone for good: looking at them all before that, a lobby on another
        // screen would pass for the same one come back after a blink, and never be checked.
        Some(match self.last_game.filter(|_| self.panel_shown || self.watch.held()) {
            Some((game, _)) => Job::GlanceOn(game),
            None => Job::Glance,
        })
    }

    /// The marks and the glance go with the game's window. Resized, the old places are wrong: the marks are away until
    /// the next check, which 自动检查 makes once the window had a moment.
    fn follow(&mut self, now: f64) {
        match self.ports.overlay.follow() {
            Followed::Stayed => {}
            Followed::Moved(dx, dy) => {
                let moved = |rect: Rect| Rect { x: rect.x + dx, y: rect.y + dy, ..rect };
                self.last_game = self.last_game.map(|(game, button)| (moved(game), moved(button)));
                self.last_frame = self.last_frame.map(moved);
            }
            Followed::Resized => {
                self.say("The game's window was resized: its marks are away until the next check.");
                self.ports.overlay.hide();
                if self.mode.auto {
                    self.watch.retry_after(now);
                }
            }
        }
    }

    /// 自动检查 cannot see the game: said once the copy stayed black, and once per start of the game.
    fn glanced_black(&mut self, now: f64) {
        let since = *self.black_since.get_or_insert(now);
        if !self.mode.auto || self.panel_shown || now - since < BLACK_S {
            return;
        }
        let program = (self.front_program)();
        if !self.black_told.contains(&program) {
            self.black_told.push(program);
            self.say("Auto check: the copy of the screen is black.");
            self.ports.notice.pressed();
            self.show_notice(NoticeKind::Failed(BLACK.into()));
        }
    }

    /// A check may start: not before 使用声明, nor while a check or a glance runs.
    pub(super) fn start(&mut self, now: f64) -> bool {
        if !self.mode.disclaimer || self.busy {
            return false;
        }
        // A real lobby comes first: the 场景 hotkey's play gives way.
        self.end_quick();
        self.stop_scene();
        self.live = true;
        self.busy = true;
        self.check_started = Some(now);
        if !self.rescan {
            // 没有找到大厅 in 完整模式 too comes on the screen the press was made on.
            self.ports.notice.pressed();
            if let (true, Some(target), Some((_, button))) = (self.panel_shown, self.mode.target(), self.last_game) {
                // The marks up turn into 检查中 at once (only for 直播画面 in 基础模式, which then shows none of them).
                self.ports.overlay.checking(button, target);
            }
            self.status = Status::Checking;
            if self.mode.safe {
                self.show_notice(NoticeKind::Checking);
            }
        }
        true
    }

    /// The worker is done. Returns the next job when a second look or an automatic check starts.
    pub fn done(&mut self, done: Done, now: f64) -> Option<Job> {
        self.busy = false;
        match done {
            Done::Glanced(seen) => {
                self.black_since = None;
                self.glanced(seen, now)
            }
            Done::GlancedBlack => {
                self.glanced_black(now);
                self.glanced(Ok(false), now)
            }
            Done::Checked(found) => self.checked(found, now),
        }
    }

    fn glanced(&mut self, seen: Result<bool, CheckError>, now: f64) -> Option<Job> {
        let present = match seen {
            Err(error) => {
                // Do not reload a missing model or retry a dead screen copy every 0.4 seconds.
                self.glance_pause_until = now + if error.models { 15.0 } else { 5.0 };
                self.report_problem(&error);
                self.status = Status::Failed(error.message);
                return None;
            }
            Ok(present) => present,
        };
        if matches!(self.status, Status::Failed(_)) {
            self.status = Status::Idle;
        }
        self.clear_problem();
        if !present {
            if self.ports.scenes.covers_screen() {
                return None;
            }
            if self.panel_shown {
                // 1.0.1 has no set time for the marks: they stay until a glance no longer sees 推演成功. Said with
                // how long they were up, so a player's log shows marks that came down too soon, and why.
                self.say(format!("Marks down {:.1} s after they showed: 推演成功 is no longer seen.", now - self.shown_at));
                self.hide_marks();
            }
        }
        if !self.mode.auto || !self.watch.wants_check(present, now) {
            return None;
        }
        self.say("Auto check: 推演成功 is on screen; checking.");
        self.watch.arm(now);
        self.rescan = false;
        if self.start(now) {
            return Some(Job::Check);
        }
        self.watch.retry_after(now);
        None
    }

    /// A failed or empty check gets one second look at once.
    fn second_look(&mut self, now: f64) -> Option<Job> {
        if self.rescan || !self.live {
            return None;
        }
        self.rescan = true;
        if self.mode.auto {
            self.watch.arm(now);
        }
        if self.start(now) {
            return Some(Job::Check);
        }
        self.rescan = false;
        None
    }

    fn checked(&mut self, found: Result<CheckResult, CheckError>, now: f64) -> Option<Job> {
        let rescan = self.rescan;
        self.rescan = false;
        if !rescan {
            self.check_number += 1;
        }
        let how = if rescan { "second look" } else if self.manual { "hotkey" } else { "auto" };
        let elapsed = self.check_started.take().map(|started| now - started);
        let mut result = match found {
            Err(error) => {
                if !rescan {
                    if let Some(job) = self.second_look(now) {
                        return Some(job);
                    }
                }
                let manual = std::mem::take(&mut self.manual);
                self.say(format!("Check {} ({how}) failed: {}", self.check_number, error.message));
                self.report_problem(&error);
                self.status = Status::Failed(error.message.clone());
                if self.mode.auto {
                    self.watch.retry_after(now);
                }
                self.hide_marks();
                if self.mode.safe && manual {
                    self.show_notice(NoticeKind::Failed(plain_error(&error, "等会儿再试")));
                } else if self.notice_checking {
                    self.hide_notice();
                }
                return None;
            }
            Ok(result) => result,
        };
        if !result.header_found {
            if !rescan {
                if let Some(job) = self.second_look(now) {
                    return Some(job);
                }
            }
            let manual = std::mem::take(&mut self.manual);
            self.say(format!("Check {} ({how}): no lobby on screen (step: anchor): {}", self.check_number, result.message));
            self.status = Status::NoLobby;
            if self.mode.auto {
                self.watch.retry_after(now);
            }
            self.hide_marks();
            if manual && (result.message == BLACK || (self.exclusive_fullscreen)()) {
                self.show_notice(NoticeKind::Failed(BLACK.into()));
            } else if manual {
                self.show_notice(NoticeKind::Missing);
            } else if self.notice_checking {
                self.hide_notice();
            }
            return None;
        }
        self.manual = false;
        self.clear_problem();
        self.say(format!("Check {} ({how}): {} seats read, {} 黑名单.", self.check_number, result.names.len(), result.hits.len()));
        if self.mode.auto {
            self.watch.hold();
        }
        if result.names.is_empty() {
            self.say(format!("Check {}: no names read, nothing for 记录.", self.check_number));
        } else {
            let saved = self.ports.records.add_scan(&result, elapsed);
            self.recorded += 1;
            self.say(format!("Check {}: 记录 {saved}.", self.check_number));
            if saved == Recorded::Filled {
                self.ports.records.apply_filled(&mut result);
            }
            if saved == Recorded::Unsaved {
                let error = CheckError {
                    message: "记录没存上".into(),
                    plain: true,
                    step: "record write",
                    detail: "history file not written".into(),
                    ..CheckError::default()
                };
                self.report_problem(&error);
            }
        }
        self.show(&result);
        self.shown_at = now;
        // Made ahead for where this lobby plays them.
        self.warm_ahead_soon(now);
        None
    }

    /// The marks for a lobby.
    fn show(&mut self, result: &CheckResult) {
        let likes = self.ports.records.likes_in(result);
        let greeting = self.ports.records.greeting(&likes, !result.hits.is_empty());
        if self.played.as_ref().is_some_and(|played| *played != greeting) {
            // Checked again and another greets it now: its own scene, not the one that played.
            self.stop_scene();
            self.played = None;
        }
        let greets = !greeting.who.is_empty();
        let fresh = greets && self.played.is_none();
        // Its music, checked again too, unless the same lobby heard it within a minute.
        let me = greeting.who == "me";
        let players: Vec<String> =
            if me { result.names.iter().filter(|slot| !slot.unclear).map(|slot| slot.visible.clone()).collect() } else { likes.clone() };
        let music = greets && self.ports.player.greets(me, &players, &greeting.scene);
        // The music starts with the scene over the game; with none to show, at once.
        let scene_shows = self.mode.target().is_some() && result.button_box.is_some();
        if music && !scene_shows {
            self.ports.player.play_tune(&greeting.scene);
        }
        let unclear = result.names.iter().filter(|slot| slot.unclear).count();
        if self.mode.safe {
            self.ports.notice.people(result, &likes);
            self.show_notice(NoticeKind::Result { hits: result.hits.len(), unclear });
            self.say(format!("Check {} shown: the corner message (基础模式).", self.check_number));
        } else if (self.exclusive_fullscreen)() {
            // 完整模式 over a game in exclusive full screen: Windows shows nothing over it but a plain window, so the
            // corner message comes too, as in 基础模式.
            self.say("The game is in exclusive full screen: the corner message is shown too.".to_string());
            self.ports.notice.people(result, &likes);
            self.show_notice(NoticeKind::Result { hits: result.hits.len(), unclear });
        }
        let look = match (result.hits.is_empty(), likes.is_empty()) {
            (false, false) => Look::Both,
            (false, true) => Look::Hit,
            (true, _) if !likes.is_empty() || greeting.who == "me" => Look::Liked,
            (true, _) => Look::Clear,
        };
        self.status = Status::Shown(look);
        let Some(target) = self.mode.target() else { return };
        let Some(game) = result.button_box else {
            self.hide_marks();
            return;
        };
        // The window the game is drawn in, cut to its screen; the lobby's estimate where none was found.
        let area = result.game_area.or(result.game_box).unwrap_or(game);
        self.last_game = Some((area, game));
        self.last_frame = result.window_frame;
        self.ports.overlay.dress(&greeting.scene);
        self.ports.overlay.show(game, result, look, target);
        self.panel_shown = true;
        if !result.hits.is_empty() {
            self.ports.player.play_alert();
        }
        if fresh {
            self.ports.scenes.play(&greeting.scene, Stage { game: area, button: game, target });
        }
        if music {
            // With its scene; checked again once that played, at once (or once one still being made shows).
            self.tune_with_scene(&greeting.scene);
            self.tune_greets = self.tune_waiting.is_some();
        }
        if fresh {
            self.played = Some(greeting);
        }
        self.say(format!("Check {} shown: {look:?}.", self.check_number));
    }

    /// The check found the lobby and its button, before reading the names: 检查中 on it.
    pub fn lobby_placed(&mut self, button: Rect) {
        // In 基础模式 with 直播模式 nothing goes on the screen, so no
        // 检查中 either; 直播画面 shows none of the last lobby's marks meanwhile.
        let Some(target) = self.mode.target() else { return };
        if !self.live || !self.busy {
            return;
        }
        self.ports.overlay.checking(button, target);
    }

    /// Everything over the game comes down.
    fn show_notice(&mut self, kind: NoticeKind) {
        self.notice_checking = kind == NoticeKind::Checking;
        self.ports.notice.show(kind);
    }

    fn hide_notice(&mut self) {
        self.notice_checking = false;
        self.ports.notice.hide();
    }

    pub fn hide_marks(&mut self) {
        self.ports.overlay.hide();
        self.stop_scene();
        self.ports.records.new_lobby();
        self.played = None;
        self.panel_shown = false;
    }

    /// 设置 changed. 基础模式 takes everything off the game at once and turns 自动检查 off until 完整模式.
    pub fn set_mode(&mut self, mode: Mode) {
        let safe_now = mode.safe && !self.mode.safe;
        if safe_now {
            // Off the game at once: a 场景 hotkey play is cut short, its music too.
            self.end_quick();
        } else if self.mode.safe && !mode.safe {
            // 完整模式 puts the marks on the game: 基础模式's corner message goes.
            self.hide_notice();
        }
        if self.mode.target() != mode.target() || safe_now {
            self.hide_marks();
        }
        if mode.auto && !self.mode.auto {
            self.watch = LobbyWatch::default();
        }
        self.mode = mode;
    }
}

/// What a player may read about a failure: the app's own plain message, else the fallback.
pub fn plain_error(error: &CheckError, fallback: &str) -> String {
    let message = error.message.trim();
    if error.plain && !message.is_empty() {
        message.to_string()
    } else {
        fallback.to_string()
    }
}
