//! The check flow against v1.0.1's behaviour, with fakes: the sample lobby as the screen, a scripted checker, the
//! real lists in a data folder of their own, and every mark, notice, scene and sound recorded instead of shown.

use super::flow::{Done, Flow, Job, Mode, Ports, Status};
use super::records::StoreRecords;
use super::stubs::*;
use super::worker::{run, Screen};
use data::store::sounds::Scenes;
use data::store::{Clock, Store};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use win::frame::Frame;

type Calls = Rc<RefCell<Vec<String>>>;

/// The overlay, the corner message and the music; the music's turn (ThemeMusic::turn) moves on with each tune.
struct Fake(Calls, Rc<Cell<u64>>, Rc<Heard>);

/// The music's memory of lobbies greeted: the same players again are the same lobby within
/// a minute until `last` is cleared (a minute passed); `ungreeted` counts greetings taken back.
#[derive(Default)]
struct Heard {
    last: RefCell<Option<Vec<String>>>,
    ungreeted: Cell<usize>,
    /// Where the game's window went before the next look (the overlay's).
    went: Cell<Option<Followed>>,
}

impl Fake {
    fn note(&self, call: String) {
        self.0.borrow_mut().push(call);
    }
}

impl Overlay for Fake {
    fn show(&mut self, _game: Rect, result: &CheckResult, look: Look, target: Target) {
        self.note(format!("overlay {look:?} {target:?} {}", result.hits.len()));
    }
    fn hide(&mut self) {
        self.note("overlay hide".into());
    }
    fn follow(&mut self) -> Followed {
        self.2.went.take().unwrap_or(Followed::Stayed)
    }
    fn checking(&mut self, _button: Rect, target: Target) {
        self.note(if target == Target::Screen { "overlay checking".into() } else { format!("overlay checking {target:?}") });
    }
}

impl Notice for Fake {
    fn pressed(&mut self) {
        self.note("notice pressed".into());
    }
    fn show(&mut self, kind: NoticeKind) {
        self.note(format!("notice {kind:?}"));
    }
    fn hide(&mut self) {
        self.note("notice hide".into());
    }
}

/// The scenes: noted when played, and covering the screen until stopped, as StageScenes does.
struct FakeScenes(Calls, Rc<Cell<bool>>, Rc<Slow>);

/// Scenes whose pictures take a while (演说家遇袭, 竖琴清风): `slow` makes the next one wait until `waiting` is put
/// back; `busy_making` makes a scene ahead refuse, another being made.
#[derive(Default)]
struct Slow {
    slow: Cell<bool>,
    waiting: Cell<bool>,
    busy_making: Cell<bool>,
}

impl ScenePlayer for FakeScenes {
    fn play(&mut self, key: &str, stage: Stage) {
        self.0.borrow_mut().push(format!("scene {key} {:?}", stage.target));
        self.1.set(stage.target == Target::Screen);
        self.2.waiting.set(self.2.slow.get());
    }
    fn stop(&mut self) {
        self.1.set(false);
        self.2.waiting.set(false);
    }
    fn covers_screen(&self) -> bool {
        self.1.get()
    }
    fn waiting(&self) -> bool {
        self.2.waiting.get()
    }
    fn warm_ahead(&mut self, key: &str, stage: Stage) -> bool {
        if self.2.busy_making.get() {
            return false;
        }
        self.0.borrow_mut().push(format!("ahead {key} {},{} {},{}", stage.game.w, stage.game.h, stage.button.x, stage.button.y));
        true
    }
}

impl Player for Fake {
    fn play_tune(&mut self, key: &str) {
        self.1.set(self.1.get() + 1);
        self.note(format!("tune {key}"));
    }
    fn music_turn(&mut self) -> Option<u64> {
        Some(self.1.get())
    }
    fn stop_tune(&mut self) {
        self.note("tune stopped".into());
    }
    fn greets(&mut self, _me: bool, players: &[String], _scene: &str) -> bool {
        self.2.last.replace(Some(players.to_vec())).as_deref() != Some(players)
    }
    fn ungreet(&mut self) {
        self.2.last.replace(None);
        self.2.ungreeted.set(self.2.ungreeted.get() + 1);
    }
    fn play_alert(&mut self) {
        self.note("alert".into());
    }
    fn set_muted(&mut self, _muted: bool) {}
}

/// The sample lobby (assets/sample-lobby.jpg) as every screen.
struct SampleScreen(Frame);

fn sample() -> Frame {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../blacklist_detect/assets/sample-lobby.jpg");
    let picture = image::open(path).expect("sample lobby").to_rgb8();
    Frame { width: picture.width() as usize, height: picture.height() as usize, rgb: picture.into_raw() }
}

impl Screen for SampleScreen {
    fn displays(&mut self) -> Result<Vec<Frame>, CheckError> {
        Ok(vec![self.0.clone()])
    }
    fn top_band(&mut self) -> Result<Frame, CheckError> {
        Ok(self.0.clone())
    }
}

/// Answers from a script, and checks it was handed the sample frame.
struct Scripted {
    checks: VecDeque<Result<CheckResult, CheckError>>,
    glances: VecDeque<bool>,
    size: (usize, usize),
}

impl Checker for Scripted {
    fn check(&mut self, frame: &Frame) -> Result<CheckResult, CheckError> {
        assert_eq!((frame.width, frame.height), self.size);
        self.checks.pop_front().expect("a scripted check")
    }
    fn glance(&mut self, _band: &Frame) -> Result<bool, CheckError> {
        Ok(self.glances.pop_front().unwrap_or(false))
    }
}

struct Rig {
    flow: Flow,
    calls: Calls,
    store: Rc<RefCell<Store>>,
    screen: SampleScreen,
    checker: Scripted,
    /// A scene is over the game (FakeScenes).
    playing: Rc<Cell<bool>>,
    slow: Rc<Slow>,
    /// The music's turn: moved on by hand, something else (▶ on 场景管理) took the music.
    turn: Rc<Cell<u64>>,
    heard: Rc<Heard>,
    _dir: tempfile::TempDir,
}

fn lobby(names: &[&str], hits: &[usize]) -> CheckResult {
    let slot = |(index, name): (usize, &&str)| Slot {
        index,
        raw: name.to_string(),
        visible: name.to_string(),
        unclear: name.is_empty(),
        ..Slot::default()
    };
    CheckResult {
        header_found: true,
        names: names.iter().enumerate().map(slot).collect(),
        hits: hits.iter().map(|&index| Hit { index, name: names[index].into(), line: String::new() }).collect(),
        button_box: Some(Rect { x: 100, y: 100, w: 800, h: 450 }),
        game_box: Some(Rect { x: 0, y: 0, w: 1920, h: 1080 }),
        game_area: None,
        window_frame: None,
        message: String::new(),
        seats: Vec::new(),
        // The pipeline matches the 嘉宾: here, 心动小鹿 at a seat that is no 黑名单 player's.
        likes: names
            .iter()
            .enumerate()
            .filter(|&(index, name)| *name == "心动小鹿" && !hits.contains(&index))
            .map(|(_, name)| name.to_string())
            .take(1)
            .collect(),
    }
}

fn no_lobby() -> CheckResult {
    CheckResult { message: "没有找到大厅".into(), ..CheckResult::default() }
}

fn failed(plain: bool) -> CheckError {
    CheckError { message: if plain { "识别模型没有找到".into() } else { "OSError: [WinError 5]".into() }, models: plain, plain, step: if plain { "OCR load" } else { "read" }, ..CheckError::default() }
}

impl Rig {
    fn new(mode: Mode, checks: Vec<Result<CheckResult, CheckError>>) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(Some(dir.path().to_path_buf()), Clock::default());
        store.add("示例坏人", "", &[]).unwrap();
        store.add_like("心动小鹿", "", "", &Scenes { keys: vec!["stars".into()], random: false }).unwrap();
        store.set_me(&Scenes { keys: Vec::new(), random: false }).unwrap();
        let store = Rc::new(RefCell::new(store));
        let calls: Calls = Rc::default();
        let playing: Rc<Cell<bool>> = Rc::default();
        let slow: Rc<Slow> = Rc::default();
        let turn: Rc<Cell<u64>> = Rc::default();
        let heard: Rc<Heard> = Rc::default();
        let ports = Ports {
            overlay: Box::new(Fake(calls.clone(), turn.clone(), heard.clone())),
            notice: Box::new(Fake(calls.clone(), turn.clone(), heard.clone())),
            scenes: Box::new(FakeScenes(calls.clone(), playing.clone(), slow.clone())),
            player: Box::new(Fake(calls.clone(), turn.clone(), heard.clone())),
            records: Box::new(StoreRecords::new(store.clone(), 0)),
        };
        let frame = sample();
        let size = (frame.width, frame.height);
        let checker = Scripted { checks: checks.into(), glances: VecDeque::new(), size };
        Rig { flow: Flow::new(mode, ports), calls, store, screen: SampleScreen(frame), checker, playing, slow, turn, heard, _dir: dir }
    }

    /// Does a job and every job it leads to, the way the worker thread would.
    fn drive(&mut self, mut job: Option<Job>, now: f64) {
        while let Some(next) = job {
            let done = run(next, &mut self.screen, &mut self.checker);
            job = self.flow.done(done, now);
        }
    }

    fn press(&mut self, now: f64) {
        let job = self.flow.hotkey(now);
        assert_eq!(job, Some(Job::Check));
        self.drive(job, now);
    }

    /// What was shown and played, without the press noted for the corner message's screen.
    fn calls(&self) -> Vec<String> {
        self.all_calls().into_iter().filter(|call| call != "notice pressed").collect()
    }

    fn all_calls(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.borrow_mut())
    }
}

/// Where `lobby` has the game.
const GAME: Rect = Rect { x: 0, y: 0, w: 1920, h: 1080 };

fn full() -> Mode {
    Mode { auto: false, safe: false, stream: false, disclaimer: true }
}

#[test]
fn a_blacklisted_seat_gets_the_red_ring_and_the_alert() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人", "心动星星", ""], &[0]))]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay Hit Screen 1", "alert"]);
    assert_eq!(rig.flow.status, Status::Shown(Look::Hit));
    assert_eq!(rig.store.borrow().scans.len(), 1, "the check is in 记录");
    assert!(rig.flow.log.iter().any(|line| line == "Check 1 (hotkey): 3 seats read, 1 黑名单."));
}

#[test]
fn a_guest_seat_gets_the_rose_ring_its_scene_and_music() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动星星", "心动小鹿"], &[]))]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay Liked Screen 0", "scene stars Screen", "tune stars"]);
    assert_eq!(rig.flow.status, Status::Shown(Look::Liked));
}

#[test]
fn blacklist_and_guest_show_both_cards_and_the_guest_still_greets() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人", "心动小鹿"], &[0]))]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay Both Screen 1", "alert", "scene stars Screen", "tune stars"]);
}

/// P0-2: a hotkey check that finds a 嘉宾 plays its scene, and the 400 ms glance waits while it plays:
/// the scene covers 推演成功, so a glance would take the marks down or start a check that
/// stops the scene. Once it has ended the glance comes back.
#[test]
fn a_guests_scene_from_a_hotkey_check_is_not_cut_short_by_the_glance() {
    let mode = Mode { auto: true, ..full() };
    let mut rig = Rig::new(mode, vec![Ok(lobby(&["心动星星", "心动小鹿"], &[]))]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay Liked Screen 0", "scene stars Screen", "tune stars"]);
    assert!(rig.playing.get(), "the scene plays");
    for tick in 1..=12 {
        assert_eq!(rig.flow.tick(f64::from(tick) * 0.4), None, "a glance at {:.1} s, mid-scene", f64::from(tick) * 0.4);
    }
    assert!(rig.playing.get(), "the scene was cut short");
    assert!(rig.calls().is_empty(), "nothing taken down mid-scene");
    // The scene ends on its own: the glance watches the lobby again.
    rig.playing.set(false);
    assert_eq!(rig.flow.tick(6.0), Some(Job::GlanceOn(GAME)));
}

#[test]
fn the_same_lobby_checked_again_does_not_replay_its_scene() {
    let checks = vec![Ok(lobby(&["心动小鹿"], &[])), Ok(lobby(&["心动小鹿", "心动星星"], &[]))];
    let mut rig = Rig::new(full(), checks);
    rig.press(0.0);
    rig.calls();
    rig.press(10.0);
    // The marks turn into 检查中 while it reads, then back: no tune, no scene again.
    assert_eq!(rig.calls(), ["overlay checking", "overlay Liked Screen 0"]);
}

#[test]
fn nobody_listed_shows_the_plain_ring() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动星星"], &[]))]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay Clear Screen 0"]);
}

#[test]
fn a_failed_check_looks_twice_then_says_check_failed() {
    let mode = Mode { safe: true, ..full() };
    let mut rig = Rig::new(mode, vec![Err(failed(false)), Err(failed(false))]);
    rig.press(0.0);
    let calls = rig.calls();
    assert_eq!(calls.iter().filter(|call| *call == "notice Checking").count(), 1, "the second look is quiet");
    assert_eq!(calls.last().unwrap(), "notice Failed(\"等会儿再试\")", "a library's message is not shown");
    assert_eq!(rig.flow.status, Status::Failed("OSError: [WinError 5]".into()));
    assert!(rig.checker.checks.is_empty(), "exactly one second look");
}

#[test]
fn a_plain_failure_is_shown_as_it_is() {
    let mode = Mode { safe: true, ..full() };
    let mut rig = Rig::new(mode, vec![Err(failed(true)), Err(failed(true))]);
    rig.press(0.0);
    assert_eq!(rig.calls().last().unwrap(), "notice Failed(\"识别模型没有找到\")");
}

#[test]
fn a_frame_without_a_lobby_says_so_after_a_second_look() {
    let mut rig = Rig::new(full(), vec![Ok(no_lobby()), Ok(no_lobby())]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay hide", "notice Missing"]);
    assert_eq!(rig.flow.status, Status::NoLobby);
    assert!(rig.store.borrow().scans.is_empty(), "nothing in 记录");
}

#[test]
fn a_second_look_that_finds_the_lobby_shows_it() {
    let mut rig = Rig::new(full(), vec![Ok(no_lobby()), Ok(lobby(&["示例坏人"], &[0]))]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay Hit Screen 1", "alert"]);
    assert_eq!(rig.flow.check_number, 1, "the second look is the same check");
}

#[test]
fn basic_mode_shows_the_corner_message_and_nothing_over_the_game() {
    let mode = Mode { safe: true, ..full() };
    let mut rig = Rig::new(mode, vec![Ok(lobby(&["示例坏人", ""], &[0]))]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["notice Checking", "notice Result { hits: 1, unclear: 1 }"]);
}

#[test]
fn basic_mode_with_stream_mode_draws_only_into_the_stream() {
    let mode = Mode { safe: true, stream: true, ..full() };
    let mut rig = Rig::new(mode, vec![Ok(lobby(&["示例坏人"], &[0]))]);
    rig.press(0.0);
    assert!(rig.calls().contains(&"overlay Hit Stream 1".to_string()));
}

#[test]
fn turning_stream_mode_off_in_basic_mode_takes_the_stream_marks_down_and_draws_no_more() {
    let mode = Mode { safe: true, stream: true, ..full() };
    let mut rig = Rig::new(mode, vec![Ok(lobby(&["示例坏人"], &[0])), Ok(lobby(&["示例坏人"], &[0]))]);
    rig.press(0.0);
    rig.calls();
    rig.flow.set_mode(Mode { safe: true, stream: false, ..full() });
    assert_eq!(rig.calls(), ["overlay hide"], "the stream's marks come down at once");
    rig.press(1.0);
    let calls = rig.calls();
    assert!(calls.iter().any(|call| call.starts_with("notice Result")), "the next check ran: {calls:?}");
    assert!(!calls.iter().any(|call| call.starts_with("overlay ") && call != "overlay hide"), "nothing drawn after: {calls:?}");
}

#[test]
fn basic_mode_with_stream_mode_never_puts_checking_on_the_screen() {
    let mode = Mode { safe: true, stream: true, ..full() };
    let mut rig = Rig::new(mode, vec![Ok(lobby(&["示例坏人"], &[0])), Ok(lobby(&["示例坏人"], &[0]))]);
    let button = Rect { x: 100, y: 100, w: 800, h: 450 };
    rig.press(0.0);
    let mut calls = rig.calls();
    let job = rig.flow.hotkey(1.0);
    rig.flow.lobby_placed(button);
    rig.drive(job, 1.0);
    calls.extend(rig.calls());
    assert!(calls.contains(&"overlay Hit Stream 1".to_string()), "{calls:?}");
    assert!(!calls.iter().any(|call| call == "overlay checking"), "检查中 went over the game: {calls:?}");
}

#[test]
fn no_check_before_the_disclaimer_nor_while_one_runs() {
    let mut rig = Rig::new(Mode { disclaimer: false, ..full() }, vec![]);
    assert_eq!(rig.flow.hotkey(0.0), None);
    assert!(rig.flow.log.iter().any(|line| line == "Hotkey: 使用声明 not agreed to yet, no check."));
    assert!(!rig.flow.log.iter().any(|line| line.contains("busy")), "{:?}", rig.flow.log);
    rig.flow.mode.disclaimer = true;
    assert_eq!(rig.flow.hotkey(0.0), Some(Job::Check));
    assert_eq!(rig.flow.hotkey(0.1), None, "busy: the press is ignored");
    assert!(rig.flow.log.iter().any(|line| line == "Hotkey: busy, the press was ignored."));
}

#[test]
fn auto_checks_once_per_appearance_of_the_lobby() {
    let mode = Mode { auto: true, ..full() };
    let mut rig = Rig::new(mode, vec![Ok(lobby(&["示例坏人"], &[0])), Ok(lobby(&["心动星星"], &[]))]);
    // Every screen for a new lobby; the checked one's own screen until it is gone for good.
    let glance = |rig: &mut Rig, on: Job, seen: bool, now: f64| {
        assert_eq!(rig.flow.tick(now), Some(on), "at {now} s");
        let job = rig.flow.done(Done::Glanced(Ok(seen)), now);
        rig.drive(job, now);
    };
    glance(&mut rig, Job::Glance, true, 0.4);
    assert_eq!(rig.flow.check_number, 1);
    assert!(rig.flow.log.iter().any(|line| line == "Check 1 (auto): 1 seats read, 1 黑名单."));
    glance(&mut rig, Job::GlanceOn(GAME), true, 0.8);
    rig.calls();
    glance(&mut rig, Job::GlanceOn(GAME), false, 1.2);
    assert_eq!(rig.calls(), ["overlay hide"], "the title went: the marks come down at once");
    glance(&mut rig, Job::GlanceOn(GAME), true, 1.6);
    assert_eq!(rig.flow.check_number, 1, "a blink is the same lobby: not checked again");
    glance(&mut rig, Job::GlanceOn(GAME), false, 2.0);
    glance(&mut rig, Job::GlanceOn(GAME), false, 3.0);
    glance(&mut rig, Job::Glance, true, 3.4);
    assert_eq!(rig.flow.check_number, 2, "a new lobby is checked");
}

/// 推演成功 on some of two screens, one above the other: what each glance finds there.
fn glance_at(rig: &mut Rig, lobbies: &[Rect], now: f64) -> Option<Job> {
    let job = rig.flow.tick(now).expect("the lobby is watched");
    let seen = match job {
        Job::GlanceOn(game) => lobbies.contains(&game),
        _ => !lobbies.is_empty(),
    };
    let next = rig.flow.done(Done::Glanced(Ok(seen)), now);
    rig.drive(next, now);
    next
}

#[test]
fn auto_finds_the_lobby_of_a_game_on_another_screen_later() {
    let other = Rect { y: 1080, ..GAME };
    let there = || Ok(CheckResult { button_box: Some(Rect { x: 100, y: 1180, w: 800, h: 450 }), game_box: Some(other), ..lobby(&["示例坏人"], &[0]) });
    let here = || Ok(lobby(&["示例坏人"], &[0]));
    // The game opened again on the other screen, its lobby up the moment the first one's is gone; and a second game,
    // whose lobby was up there all along.
    for before in [vec![GAME], vec![GAME, other]] {
        let mut rig = Rig::new(Mode { auto: true, ..full() }, vec![here(), there()]);
        assert_eq!(glance_at(&mut rig, &[GAME], 0.0), Some(Job::Check));
        assert_eq!(glance_at(&mut rig, &before, 0.4), None);
        assert!(rig.flow.marks_shown());
        rig.calls();
        assert_eq!(glance_at(&mut rig, &[other], 0.8), None);
        assert_eq!(rig.calls(), ["overlay hide"], "not kept up by the lobby on the other screen");
        let found = (3..=6).map(|tick| f64::from(tick) * 0.4).find(|&now| glance_at(&mut rig, &[other], now).is_some());
        assert!(found.is_some(), "the lobby on the other screen was never checked");
        assert_eq!(rig.flow.last_game.map(|(game, _)| game), Some(other));
        assert!(rig.flow.marks_shown());
        assert_eq!(rig.flow.tick(4.0), Some(Job::GlanceOn(other)), "and its own screen is watched from then on");
    }
}

/// A screen of another size makes the game's window another size too: it is checked again there.
#[test]
fn auto_checks_again_when_the_game_goes_to_a_screen_of_another_size() {
    let other = Rect { x: 1920, y: 0, w: 2560, h: 1440 };
    let there = CheckResult { game_box: Some(other), ..lobby(&["示例坏人"], &[0]) };
    let mut rig = Rig::new(Mode { auto: true, ..full() }, vec![Ok(lobby(&["示例坏人"], &[0])), Ok(there)]);
    assert_eq!(glance_at(&mut rig, &[GAME], 0.0), Some(Job::Check));
    rig.heard.went.set(Some(Followed::Resized));
    assert_eq!(glance_at(&mut rig, &[other], 0.4), None);
    assert!(!rig.flow.marks_shown());
    let found = (2..=5).map(|tick| f64::from(tick) * 0.4).find(|&now| glance_at(&mut rig, &[other], now).is_some());
    assert!(found.is_some(), "never checked on its new screen");
    assert_eq!(rig.flow.last_game.map(|(game, _)| game), Some(other));
}

#[test]
fn a_failed_glance_pauses_the_watch() {
    let mut rig = Rig::new(Mode { auto: true, ..full() }, vec![]);
    assert_eq!(rig.flow.tick(0.0), Some(Job::Glance));
    rig.flow.done(Done::Glanced(Err(failed(true))), 0.0);
    assert_eq!(rig.flow.tick(14.9), None, "a missing model is not reloaded every 0.4 s");
    assert_eq!(rig.flow.tick(15.0), Some(Job::Glance));
}

#[test]
fn manual_mode_does_not_glance_without_marks() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人"], &[0]))]);
    assert_eq!(rig.flow.tick(0.0), None);
    rig.press(0.0);
    assert_eq!(rig.flow.tick(0.4), Some(Job::GlanceOn(GAME)), "marks are up: glance to take them down");
}

#[test]
fn switching_to_basic_mode_takes_the_marks_off() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人"], &[0]))]);
    rig.press(0.0);
    rig.calls();
    rig.flow.set_mode(Mode { safe: true, ..full() });
    assert_eq!(rig.calls(), ["overlay hide"]);
    assert!(!rig.flow.watching());
}

#[test]
fn checking_shows_on_the_button_once_the_lobby_is_placed_and_on_marks_already_up() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人"], &[0])), Ok(lobby(&["示例坏人"], &[0]))]);
    let button = Rect { x: 100, y: 100, w: 800, h: 450 };
    rig.flow.lobby_placed(button);
    assert!(rig.calls().is_empty(), "no check runs: nothing to place");
    rig.press(0.0);
    rig.calls();
    let job = rig.flow.hotkey(1.0);
    assert_eq!(rig.calls(), ["overlay checking"], "the marks up turn into 检查中 at once");
    rig.flow.lobby_placed(button);
    assert_eq!(rig.calls(), ["overlay checking"]);
    rig.drive(job, 1.0);
    assert_eq!(rig.calls(), ["overlay Hit Screen 1", "alert"]);
}

#[test]
fn the_scene_hotkey_plays_over_the_last_lobby_and_ends_on_its_own() {
    let mut rig = Rig::new(Mode { disclaimer: false, ..full() }, Vec::new());
    let screen = Rect { x: 0, y: 0, w: 1920, h: 1080 };
    let place = || (screen, "the screen under the pointer".to_string(), screen);
    assert!(!rig.flow.quick_play("stars", place, 0.0), "not before 使用声明");
    rig.flow.set_mode(full());
    rig.calls();
    assert!(rig.flow.quick_play("stars", place, 0.0));
    assert_eq!(rig.calls(), ["overlay Liked Screen 0", "scene stars Screen", "tune stars"]);
    assert!(rig.flow.log.iter().any(|line| line == "场景 hotkey: stars plays over the screen under the pointer."));
    // Its marks stay up a moment once the scene is over, and its music plays on.
    let over = stage::clock::duration("stars");
    rig.flow.tick(over + 0.1);
    assert!(rig.calls().is_empty(), "held a moment after the scene");
    rig.playing.set(false);
    rig.flow.tick(over + 1.3);
    assert_eq!(rig.calls(), ["overlay hide"]);
}

#[test]
fn in_auto_the_scene_hotkey_plays_while_a_glance_runs() {
    // 自动 glances every 400 ms: refused while any job ran, the hotkey was refused most of the time.
    let mut rig = Rig::new(Mode { auto: true, ..full() }, Vec::new());
    let screen = Rect { x: 0, y: 0, w: 1920, h: 1080 };
    let place = || (screen, "the screen under the pointer".to_string(), screen);
    assert_eq!(rig.flow.tick(0.4), Some(Job::Glance));
    assert_eq!(rig.flow.quick_refusal(), None, "a glance is no check");
    assert!(rig.flow.quick_play("stars", place, 0.5));
}

#[test]
fn the_scene_hotkeys_marks_wait_for_a_scene_that_started_late() {
    let mut rig = Rig::new(full(), Vec::new());
    let screen = Rect { x: 0, y: 0, w: 1920, h: 1080 };
    let place = || (screen, "the screen under the pointer".to_string(), screen);
    assert!(rig.flow.quick_play("stars", place, 0.0));
    rig.calls();
    let over = stage::clock::duration("stars") + 1.2;
    rig.flow.tick(over);
    assert!(rig.calls().is_empty(), "its scene still plays: it made its pictures first");
    rig.flow.tick(over + 1.0);
    assert!(rig.calls().is_empty(), "another moment");
    rig.playing.set(false);
    rig.flow.tick(over + 1.2);
    assert_eq!(rig.calls(), ["overlay hide"]);
}

#[test]
fn the_scene_hotkeys_play_cut_short_stops_its_music_unless_the_scene_manager_took_it() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人"], &[0])), Ok(lobby(&["示例坏人"], &[0]))]);
    let screen = Rect { x: 0, y: 0, w: 1920, h: 1080 };
    let place = || (screen, "the screen under the pointer".to_string(), screen);
    assert!(rig.flow.quick_play("stars", place, 0.0));
    rig.calls();
    // 基础模式, 清空数据 and the stream's own end ask for it (ui_wiring): the music goes with the marks.
    rig.flow.end_quick();
    assert_eq!(rig.calls(), ["overlay hide", "tune stopped"]);
    // The hotkey again starts over: the old play's music stops, the new one's starts.
    assert!(rig.flow.quick_play("stars", place, 1.0));
    rig.calls();
    assert!(rig.flow.quick_play("stars", place, 2.0));
    assert_eq!(rig.calls(), ["overlay hide", "tune stopped", "overlay Liked Screen 0", "scene stars Screen", "tune stars"]);
    // ▶ on 场景管理 takes the music: a check then takes the play down and leaves that music on.
    rig.turn.set(rig.turn.get() + 1);
    rig.press(3.0);
    assert!(!rig.calls().contains(&"tune stopped".to_string()));
}

#[test]
fn a_scene_still_being_made_leaves_the_music_to_the_scene_manager_if_it_took_it_meanwhile() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动小鹿"], &[]))]);
    rig.slow.slow.set(true);
    rig.press(0.0);
    rig.calls();
    rig.turn.set(rig.turn.get() + 1);
    rig.slow.waiting.set(false);
    rig.flow.scenes_ticked();
    assert!(rig.calls().is_empty(), "the player's last ask keeps the music");
}

// The header pill: every failed check says so in 完整模式 too.

fn capture_failed() -> CheckError {
    CheckError { message: "截屏失败，再试一次".into(), plain: true, capture: true, step: "capture", ..CheckError::default() }
}

fn label(rig: &Rig) -> Option<(&str, String)> {
    rig.flow.problem.as_ref().map(|problem| (problem.label.as_str(), problem.tip.clone()))
}

#[test]
fn a_failed_check_in_full_mode_puts_check_failed_in_the_pill() {
    let mut rig = Rig::new(full(), vec![Err(failed(false)), Err(failed(false))]);
    rig.press(0.0);
    assert_eq!(label(&rig), Some(("检查失败：没读出名字", "检查失败，等会儿再试".to_string())), "never silent in 完整模式");
    assert!(rig.flow.log.iter().any(|line| line == "检查失败：没读出名字 (step: read): OSError: [WinError 5]"), "{:?}", rig.flow.log);
}

#[test]
fn missing_models_say_recognition_is_not_ready() {
    let mut rig = Rig::new(full(), vec![Err(failed(true)), Err(failed(true))]);
    rig.press(0.0);
    assert_eq!(label(&rig), Some(("识别还没准备好", "识别模型没有找到".to_string())));
}

#[test]
fn a_failed_screen_copy_says_the_screen_cannot_be_read() {
    let mut rig = Rig::new(full(), vec![Err(capture_failed()), Err(capture_failed())]);
    rig.press(0.0);
    assert_eq!(label(&rig), Some(("截屏失败", "截屏失败，再试一次".to_string())));
}

#[test]
fn a_failed_glance_says_so_and_a_good_one_clears_it() {
    let mut rig = Rig::new(Mode { auto: true, ..full() }, vec![]);
    rig.flow.tick(0.0);
    rig.flow.done(Done::Glanced(Err(capture_failed())), 0.0);
    assert_eq!(label(&rig).map(|(label, _)| label), Some("截屏失败"));
    rig.flow.tick(5.0);
    rig.flow.done(Done::Glanced(Ok(false)), 5.0);
    assert_eq!(rig.flow.problem, None, "back to 自动检查中");
    assert!(rig.flow.log.iter().any(|line| line == "Checks work again."));
}

#[test]
fn a_check_that_reads_the_lobby_clears_the_problem() {
    let mut rig = Rig::new(full(), vec![Err(failed(false)), Err(failed(false)), Ok(lobby(&["示例坏人"], &[0]))]);
    rig.press(0.0);
    assert!(rig.flow.problem.is_some());
    rig.press(1.0);
    assert_eq!(rig.flow.problem, None, "back to 手动检查");
}

#[test]
fn the_same_problem_is_logged_once() {
    let mut rig = Rig::new(full(), vec![Err(failed(false)), Err(failed(false)), Err(failed(false)), Err(failed(false))]);
    rig.press(0.0);
    rig.press(1.0);
    assert_eq!(rig.flow.log.iter().filter(|line| line.starts_with("检查失败：没读出名字 (step: read)")).count(), 1);
}

#[test]
fn no_lobby_leaves_the_pill_as_it_was_and_shows_the_corner_message() {
    let mut rig = Rig::new(full(), vec![Ok(no_lobby()), Ok(no_lobby())]);
    rig.press(0.0);
    assert_eq!(rig.flow.problem, None);
    assert!(rig.calls().iter().any(|call| *call == "notice Missing"), "没有找到大厅 in 完整模式 too");
}

/// 完整模式 over a game in exclusive full screen: the marks cannot show over it, so the corner message
/// comes too; over a windowed game it does not.
#[test]
fn full_mode_over_an_exclusive_full_screen_game_shows_the_corner_message_too() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人", "心动星星"], &[0])), Ok(lobby(&["示例坏人", "心动星星"], &[0]))]);
    rig.press(0.0);
    assert!(!rig.calls().iter().any(|call| call.starts_with("notice Result")), "a windowed game: the marks only");
    rig.flow.exclusive_fullscreen = || true;
    rig.press(30.0);
    let calls = rig.calls();
    assert!(calls.iter().any(|call| *call == "notice Result { hits: 1, unclear: 0 }"), "{calls:?}");
    assert!(calls.iter().any(|call| call.starts_with("overlay Hit Screen")), "the marks are put up as well");
    assert!(rig.flow.log.iter().any(|line| line.contains("exclusive full screen")));
}

/// Every check asked for, in 完整模式 too, notes where it was asked, so its messages go on
/// that screen; the second look is not asked for again.
#[test]
fn the_press_is_noted_for_the_messages_screen_once_per_check() {
    let mut rig = Rig::new(full(), vec![Ok(no_lobby()), Ok(no_lobby())]);
    rig.press(0.0);
    let calls = rig.all_calls();
    assert_eq!(calls.iter().filter(|call| *call == "notice pressed").count(), 1, "{calls:?}");
    assert_eq!(calls.first().map(String::as_str), Some("notice pressed"), "before anything is shown");
}

struct Panics;

impl Checker for Panics {
    fn check(&mut self, _frame: &Frame) -> Result<CheckResult, CheckError> {
        panic!("onnxruntime.dll would not load")
    }
    fn glance(&mut self, _band: &Frame) -> Result<bool, CheckError> {
        panic!("onnxruntime.dll would not load")
    }
}

#[test]
fn a_panic_in_a_check_is_check_failed_not_silence() {
    let mut rig = Rig::new(full(), vec![]);
    let done = run(Job::Check, &mut rig.screen, &mut Panics);
    let Done::Checked(Err(error)) = &done else { panic!("{done:?}") };
    assert_eq!(error.detail, "panic: onnxruntime.dll would not load");
    assert_eq!(rig.flow.hotkey(0.0), Some(Job::Check));
    let again = rig.flow.done(done, 0.0);
    assert_eq!(again, Some(Job::Check), "one second look");
    rig.flow.done(run(Job::Check, &mut rig.screen, &mut Panics), 0.0);
    assert_eq!(label(&rig).map(|(label, _)| label), Some("检查失败：程序出错"));
    assert!(!rig.flow.busy(), "the next press checks again");
    assert_eq!(rig.flow.hotkey(1.0), Some(Job::Check));
}

#[test]
fn the_worker_thread_lives_through_a_panic() {
    let worker = super::worker::Worker::start(Box::new(SampleScreen(sample())), Box::new(Panics));
    for _ in 0..2 {
        worker.request(Job::Check);
        let done = worker.results.recv_timeout(std::time::Duration::from_secs(20)).expect("an answer, not silence");
        assert!(matches!(done, Done::Checked(Err(_))), "{done:?}");
    }
}

#[test]
fn a_read_lobby_is_written_to_the_history_and_says_so() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人", "心动小鹿"], &[0]))]);
    rig.press(0.0);
    assert_eq!(rig.store.borrow().scans.len(), 1, "a 记录 entry after the check");
    assert!(rig.flow.log.iter().any(|line| line == "Check 1: 记录 added."), "{:?}", rig.flow.log);
    assert_eq!(rig.flow.problem, None);
}

#[test]
fn a_history_that_cannot_be_written_says_so_in_the_pill() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人"], &[0]))]);
    let history = rig.store.borrow().history_path();
    std::fs::create_dir_all(&history).unwrap(); // a folder where the file goes: the write fails
    rig.press(0.0);
    assert_eq!(label(&rig).map(|(label, _)| label), Some("已检查，记录没存上"));
    assert!(rig.flow.log.iter().any(|line| line == "Check 1: 记录 unsaved."), "{:?}", rig.flow.log);
}

#[test]
fn a_same_minute_recheck_keeps_the_mark_of_a_seat_it_could_not_read() {
    // The first press reads 示例坏人 and not seat 2; the second, in the same minute, reads seat 2 but not seat 1.
    let checks = vec![Ok(lobby(&["示例坏人", ""], &[0])), Ok(lobby(&["", "心动星星"], &[]))];
    let mut rig = Rig::new(full(), checks);
    rig.store.borrow_mut().clock = Clock { fixed: chrono::DateTime::parse_from_rfc3339("2026-12-02T10:00:05+08:00").ok() };
    rig.press(0.0);
    rig.calls();
    rig.press(10.0);
    // 记录 fills seat 1 from the first press, so its 黑名单 mark stays.
    let calls = rig.calls();
    assert!(calls.contains(&"overlay Hit Screen 1".to_string()), "{calls:?}");
    assert!(rig.flow.log.iter().any(|line| line.ends_with("记录 filled.")), "{:?}", rig.flow.log);
}

#[test]
fn the_scenes_play_over_the_games_window_not_the_lobbys_estimate() {
    // MuMu in a window: the game is drawn in its window, a few pixels off where the lobby puts it.
    let window = Rect { x: 40, y: 30, w: 1840, h: 1035 };
    let checked = CheckResult { game_area: Some(window), ..lobby(&["心动小鹿"], &[]) };
    let mut rig = Rig::new(full(), vec![Ok(checked)]);
    rig.press(0.0);
    let button = Rect { x: 100, y: 100, w: 800, h: 450 };
    assert_eq!(rig.flow.last_game, Some((window, button)));
    // The 场景 hotkey then plays over that window too, without looking for another.
    rig.flow.hide_marks();
    assert!(rig.flow.quick_play("stars", || panic!("the last lobby's game is known"), 10.0));
}

// 演说家遇袭 and 竖琴清风 (third check 9): made ahead so they start at once, and their music with the picture.

#[test]
fn a_scene_still_being_made_starts_its_music_when_it_shows() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动小鹿"], &[]))]);
    rig.slow.slow.set(true);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay Liked Screen 0", "scene stars Screen"], "no music before the picture");
    rig.flow.scenes_ticked();
    assert!(rig.calls().is_empty(), "still being made");
    rig.slow.waiting.set(false);
    rig.flow.scenes_ticked();
    assert_eq!(rig.calls(), ["tune stars"], "the picture shows: its music with it");
    rig.flow.scenes_ticked();
    assert!(rig.calls().is_empty(), "once");
}

#[test]
fn a_scene_dropped_before_it_showed_leaves_the_lobby_ungreeted() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动小鹿"], &[])), Ok(lobby(&["心动小鹿"], &[]))]);
    rig.slow.slow.set(true);
    rig.press(0.0);
    rig.calls();
    rig.slow.slow.set(false);
    // Checked again before the picture was made: the scene comes down unseen, its music never started.
    rig.press(5.0);
    rig.flow.scenes_ticked();
    assert_eq!(rig.calls(), ["overlay checking", "overlay Liked Screen 0", "scene stars Screen", "tune stars"], "greeted now, with its music");
}

#[test]
fn the_slow_scenes_that_may_play_are_made_ahead_when_nothing_else_runs() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动小鹿"], &[]))]);
    rig.store.borrow_mut().set_me(&Scenes { keys: vec!["lyre".into(), "stars".into()], random: false }).unwrap();
    let screen = || Rect { x: 0, y: 0, w: 2560, h: 1440 };
    rig.flow.warm_ahead_soon(0.0);
    rig.flow.warm_ahead_when_due(2.9, screen);
    assert!(rig.calls().is_empty(), "a moment after the start");
    rig.flow.warm_ahead_when_due(3.0, screen);
    assert_eq!(rig.calls(), ["ahead lyre 2560,1440 1101,1117"], "竖琴清风 only, for the screen with the button where a lobby puts it");
    rig.flow.warm_ahead_when_due(10.0, screen);
    assert!(rig.calls().is_empty(), "once");

    // A lobby shown: made again for where it plays them, once its check and scene are done.
    rig.press(20.0);
    rig.calls();
    rig.flow.warm_ahead_when_due(23.0, screen);
    assert!(rig.calls().is_empty(), "not while a scene plays over the game");
    rig.playing.set(false);
    rig.flow.warm_ahead_when_due(26.0, screen);
    assert_eq!(rig.calls(), ["ahead lyre 1920,1080 100,100"]);

    // Another being made: tried again a while after.
    rig.slow.busy_making.set(true);
    rig.flow.warm_ahead_soon(30.0);
    rig.flow.warm_ahead_when_due(33.0, screen);
    rig.slow.busy_making.set(false);
    rig.flow.warm_ahead_when_due(35.0, screen);
    assert!(rig.calls().is_empty());
    rig.flow.warm_ahead_when_due(36.0, screen);
    assert_eq!(rig.calls(), ["ahead lyre 1920,1080 100,100"]);
}

#[test]
fn in_basic_mode_nothing_is_made_ahead() {
    let mut rig = Rig::new(Mode { safe: true, ..full() }, Vec::new());
    rig.store.borrow_mut().set_me(&Scenes { keys: vec!["claw".into()], random: false }).unwrap();
    rig.flow.warm_ahead_soon(0.0);
    rig.flow.warm_ahead_when_due(3.0, || Rect { x: 0, y: 0, w: 1920, h: 1080 });
    assert!(rig.calls().is_empty(), "no scene over the game in 基础模式");
}

#[test]
fn a_check_with_names_read_reaches_the_records_page() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人"], &[0])), Ok(no_lobby())]);
    rig.press(0.0);
    assert_eq!(rig.flow.recorded, 1, "记录 shows it");
    rig.press(5.0);
    assert_eq!(rig.flow.recorded, 1, "no lobby: nothing new in 记录");
}

// A lobby's music once a minute (the third check smaller).

#[test]
fn the_same_lobby_within_a_minute_gets_its_scene_again_but_not_its_music() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动小鹿"], &[])), Ok(lobby(&["心动小鹿"], &[]))]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay Liked Screen 0", "scene stars Screen", "tune stars"]);
    // The lobby left and came back: its scene plays again, its music was heard a moment ago.
    rig.flow.hide_marks();
    rig.calls();
    rig.press(10.0);
    assert_eq!(rig.calls(), ["overlay Liked Screen 0", "scene stars Screen"]);
}

#[test]
fn checked_again_a_minute_later_with_its_marks_up_its_music_plays_again() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动小鹿"], &[])), Ok(lobby(&["心动小鹿"], &[]))]);
    rig.press(0.0);
    rig.calls();
    rig.playing.set(false);
    rig.heard.last.replace(None);
    rig.press(70.0);
    assert_eq!(rig.calls(), ["overlay checking", "overlay Liked Screen 0", "tune stars"], "no second scene: it played for this lobby");
}

#[test]
fn a_greeting_dropped_unheard_is_taken_back() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["心动小鹿"], &[]))]);
    rig.slow.slow.set(true);
    rig.press(0.0);
    rig.calls();
    rig.flow.hide_marks();
    assert_eq!(rig.heard.ungreeted.get(), 1, "its music never started: checked again, it is greeted as new");
}

#[test]
fn basic_mode_cuts_a_scene_hotkey_play_short_music_and_all() {
    // The play is ended outright, not left to run out, so its music stops too.
    let mut rig = Rig::new(full(), Vec::new());
    let screen = Rect { x: 0, y: 0, w: 1920, h: 1080 };
    assert!(rig.flow.quick_play("stars", || (screen, "the screen".to_string(), screen), 0.0));
    rig.calls();
    rig.flow.set_mode(Mode { safe: true, ..full() });
    assert!(rig.calls().contains(&"tune stopped".to_string()), "the 场景 hotkey's music stops with 基础模式");
    assert!(rig.flow.quick_until.is_none());
}

#[test]
fn full_mode_takes_the_corner_message_down() {
    // 完整模式 shows its result over the game, so the card in the corner is old news.
    let mut rig = Rig::new(Mode { safe: true, ..full() }, vec![Ok(lobby(&["示例坏人"], &[0]))]);
    rig.press(0.0);
    assert!(rig.calls().iter().any(|call| call.starts_with("notice Result")));
    rig.flow.set_mode(full());
    assert!(rig.calls().contains(&"notice hide".to_string()), "基础模式's corner message goes with 完整模式");
}

/// A check nobody asked for that fails or finds no lobby takes the corner message down only while it
/// says 检查中. A result shown over an exclusive full-screen game stays up for the player to read.
#[test]
fn an_unasked_check_that_fails_leaves_the_result_message_up() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人", "心动星星"], &[0])), Err(failed(false)), Err(failed(false))]);
    rig.flow.exclusive_fullscreen = || true;
    rig.press(0.0);
    assert!(rig.calls().iter().any(|call| *call == "notice Result { hits: 1, unclear: 0 }"));
    assert!(rig.flow.start(30.0), "an automatic check starts");
    rig.drive(Some(Job::Check), 30.0);
    assert!(!rig.calls().iter().any(|call| *call == "notice hide"), "the result is still there to read");
}

/// The same in 基础模式, where every check says 检查中 first: a failed automatic check takes that 检查中 down.
#[test]
fn an_unasked_check_that_fails_takes_its_checking_message_down() {
    let mode = Mode { safe: true, ..full() };
    let mut rig = Rig::new(mode, vec![Err(failed(false)), Err(failed(false))]);
    assert!(rig.flow.start(0.0));
    rig.drive(Some(Job::Check), 0.0);
    let calls = rig.calls();
    assert_eq!(calls.first().map(String::as_str), Some("notice Checking"), "{calls:?}");
    assert_eq!(calls.last().map(String::as_str), Some("notice hide"), "{calls:?}");
}

#[test]
fn marks_stay_until_the_title_goes_and_the_log_says_how_long_they_were_up() {
    // 1.0.1: no set time; a glance that still sees 推演成功 keeps the 黑名单 marks up.
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人"], &[0]))]);
    rig.press(0.0);
    assert!(rig.flow.marks_shown());
    for at in [0.4, 0.8, 30.0] {
        assert_eq!(rig.flow.tick(at), Some(Job::GlanceOn(GAME)), "a glance at {at} s");
        rig.flow.done(Done::Glanced(Ok(true)), at);
        assert!(rig.flow.marks_shown(), "still up at {at} s");
    }
    assert_eq!(rig.flow.tick(30.4), Some(Job::GlanceOn(GAME)));
    rig.flow.done(Done::Glanced(Ok(false)), 30.4);
    assert!(!rig.flow.marks_shown());
    assert!(rig.flow.log.iter().any(|line| line == "Marks down 30.4 s after they showed: 推演成功 is no longer seen."), "{:?}", rig.flow.log);
}

#[test]
fn the_glance_goes_with_the_games_window_as_it_is_dragged() {
    let mut rig = Rig::new(full(), vec![Ok(lobby(&["示例坏人"], &[0]))]);
    rig.press(0.0);
    rig.calls();
    rig.heard.went.set(Some(Followed::Moved(-1920, 300)));
    let moved = Rect { x: -1920, y: 300, ..GAME };
    assert_eq!(rig.flow.tick(0.4), Some(Job::GlanceOn(moved)));
    assert_eq!(rig.flow.last_game, Some((moved, Rect { x: -1820, y: 400, w: 800, h: 450 })), "the 场景 hotkey plays there");
    assert!(rig.calls().is_empty() && rig.flow.marks_shown());
}

#[test]
fn a_resized_game_loses_its_marks_until_the_next_check() {
    // 手动: away until the hotkey is pressed again; the lobby is still watched, so its end is noticed.
    let found = || Ok(lobby(&["示例坏人"], &[0]));
    let mut rig = Rig::new(full(), vec![found(), found()]);
    rig.press(0.0);
    rig.calls();
    rig.heard.went.set(Some(Followed::Resized));
    let job = rig.flow.tick(0.4);
    assert_eq!(rig.calls(), ["overlay hide"]);
    assert!(job.is_some() && rig.flow.done(Done::Glanced(Ok(true)), 0.4).is_none(), "no check nobody asked for");
    rig.press(2.0);
    assert!(rig.calls().contains(&"overlay Hit Screen 1".to_string()));

    // 自动: checked again by itself once the window had a moment.
    let mut rig = Rig::new(Mode { auto: true, ..full() }, vec![found(), found()]);
    rig.press(0.0);
    rig.calls();
    rig.heard.went.set(Some(Followed::Resized));
    rig.flow.tick(0.4);
    assert_eq!(rig.flow.done(Done::Glanced(Ok(true)), 0.4), None);
    rig.flow.tick(1.6);
    let job = rig.flow.done(Done::Glanced(Ok(true)), 1.6);
    assert_eq!(job, Some(Job::Check));
    rig.drive(job, 1.6);
    assert_eq!(rig.calls(), ["overlay hide", "overlay checking", "overlay Hit Screen 1", "alert"]);
}

#[test]
fn a_black_picture_says_what_to_change() {
    let said = format!("notice Failed(\"{}\")", super::flow::BLACK);
    let black = || Ok(CheckResult { message: super::flow::BLACK.into(), ..CheckResult::default() });
    let mut rig = Rig::new(full(), vec![black(), black(), Ok(no_lobby()), Ok(no_lobby())]);
    rig.press(0.0);
    assert_eq!(rig.calls(), ["overlay hide", said.as_str()]);
    // Exclusive full screen, though the copy was not black.
    rig.flow.exclusive_fullscreen = || true;
    rig.press(5.0);
    assert_eq!(rig.calls().last(), Some(&said));
}

#[test]
fn auto_says_a_black_picture_once_per_start_of_the_game() {
    let said = format!("notice Failed(\"{}\")", super::flow::BLACK);
    let mut rig = Rig::new(Mode { auto: true, ..full() }, Vec::new());
    rig.flow.front_program = || 7;
    let glance = |rig: &mut Rig, done: Done, now: f64| {
        assert_eq!(rig.flow.tick(now), Some(Job::Glance));
        assert_eq!(rig.flow.done(done, now), None);
    };
    glance(&mut rig, Done::GlancedBlack, 0.0);
    glance(&mut rig, Done::GlancedBlack, 4.0);
    glance(&mut rig, Done::Glanced(Ok(false)), 4.4);
    glance(&mut rig, Done::GlancedBlack, 4.8);
    glance(&mut rig, Done::GlancedBlack, 9.0);
    assert!(rig.calls().is_empty(), "a loading screen is black for a moment too");
    glance(&mut rig, Done::GlancedBlack, 10.0);
    assert_eq!(rig.calls(), [said.as_str()]);
    glance(&mut rig, Done::GlancedBlack, 60.0);
    assert!(rig.calls().is_empty(), "once");
    rig.flow.front_program = || 8;
    glance(&mut rig, Done::GlancedBlack, 90.0);
    assert_eq!(rig.calls(), [said], "the game started again");
}
