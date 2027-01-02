//! 有更新 and 检查更新: what a look's answer does.

use super::*;
use super::super::setup::State;
use super::super::stubs::{CheckError, CheckResult, Checker, Quiet};
use super::super::updates::Found;
use data::update::{Release, UpdateError};

/// Looks that answer what the test says, counted.
struct Looks(Rc<RefCell<Vec<Found>>>, Rc<std::cell::Cell<u32>>);

impl UpdateCheck for Looks {
    fn check(&mut self) -> bool {
        self.1.set(self.1.get() + 1);
        true
    }
    fn poll(&mut self) -> Option<Found> {
        self.0.borrow_mut().pop()
    }
}

struct Icon;

impl Tray for Icon {
    fn visible(&self) -> bool {
        true
    }
}

struct NoChecks;

impl Checker for NoChecks {
    fn check(&mut self, _frame: &win::frame::Frame) -> Result<CheckResult, CheckError> {
        Err(CheckError::default())
    }
    fn glance(&mut self, _band: &win::frame::Frame) -> Result<bool, CheckError> {
        Ok(false)
    }
}

fn runner(answers: Rc<RefCell<Vec<Found>>>) -> (Runner, tempfile::TempDir) {
    counted(answers, Rc::default())
}

fn counted(answers: Rc<RefCell<Vec<Found>>>, looks: Rc<std::cell::Cell<u32>>) -> (Runner, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Rc::new(RefCell::new(Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default())));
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
        update_check: Box::new(Looks(answers, looks)),
        tray: Box::new(Icon),
        tray_actions: std::sync::mpsc::channel().1,
        installed: true,
        before_check: None,
        placed: None,
        tester: None,
    };
    (Runner::new(dir.path().to_path_buf(), AppLog::none(), None, store, parts), dir)
}

fn release(version: &str) -> Release {
    Release { version: version.into(), ..Release::default() }
}

#[test]
fn a_version_found_at_start_installs_and_one_found_later_is_offered_once() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let (mut runner, _dir) = runner(answers.clone());
    // At start (UpdateLook::Install): it installs.
    runner.look_for_update(UpdateLook::Install);
    answers.borrow_mut().push(Ok(Some(release("v2.0.1"))));
    runner.pump();
    assert_eq!(runner.offer.as_ref().map(|r| r.version.as_str()), Some("v2.0.1"));
    assert!(runner.take_install_due(), "found at start: installed before the app is used");
    assert!(!runner.take_install_due(), "taken once");
    assert!(!runner.take_announce_due());
    // On the half-hour timer (UpdateLook::Offer): 有更新, and 发现新版本 opens the first time only.
    runner.look_for_update(UpdateLook::Offer);
    answers.borrow_mut().push(Ok(Some(release("v2.0.2"))));
    runner.pump();
    assert!(!runner.take_install_due(), "found while open: offered, not installed");
    assert!(runner.take_announce_due());
    runner.look_for_update(UpdateLook::Offer);
    answers.borrow_mut().push(Ok(Some(release("v2.0.2"))));
    runner.pump();
    assert!(!runner.take_announce_due(), "the same version is not announced again");
}

#[test]
fn check_updates_answers_beside_the_button() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let (mut runner, _dir) = runner(answers.clone());
    runner.check_updates(false);
    assert_eq!((runner.update_talk.note.as_str(), runner.update_talk.warn), ("源码运行时不能更新", true));
    runner.check_updates(true);
    assert!(runner.update_talk.checking(), "检查中… while it looks");
    assert_eq!(runner.update_talk.note, "", "the old answer goes");
    answers.borrow_mut().push(Ok(None));
    runner.pump();
    assert!(!runner.update_talk.checking());
    assert_eq!((runner.update_talk.note.as_str(), runner.update_talk.warn), ("已是最新版本", false));
    runner.check_updates(true);
    answers.borrow_mut().push(Err(UpdateError::NoConnection));
    runner.pump();
    assert_eq!((runner.update_talk.note.as_str(), runner.update_talk.warn), ("连不上更新服务器，等会儿再试", true));
    // The timer's look says nothing beside the button.
    runner.update_talk.say("", false);
    runner.look_for_update(UpdateLook::Offer);
    answers.borrow_mut().push(Ok(None));
    runner.pump();
    assert_eq!(runner.update_talk.note, "");
}

#[test]
fn check_updates_installs_the_version_offered() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let (mut runner, _dir) = runner(answers.clone());
    runner.look_for_update(UpdateLook::Offer);
    answers.borrow_mut().push(Ok(Some(release("v2.0.1"))));
    runner.pump();
    assert!(!runner.take_install_due());
    runner.check_updates(true);
    assert!(runner.take_install_due(), "有更新 on 设置's button installs it");
    assert!(!runner.update_talk.checking(), "no new look");
}

#[test]
fn reset_data_takes_the_automatic_check_off_until_the_disclaimer_is_agreed_again() {
    // 清空数据 from 完整模式 + 自动 reset the store, but the flow kept its old mode and checked on by itself.
    let (mut runner, _dir) = runner(Rc::new(RefCell::new(Vec::new())));
    runner.change_settings(|s| {
        s.disclaimer_accepted = true;
        s.safe_mode = false;
        s.auto_capture = true;
        true
    });
    assert!(runner.flow.watching());
    runner.store.borrow_mut().reset().unwrap();
    runner.settings_reset();
    assert!(!runner.flow.watching(), "手动 after the reset");
    assert!(!runner.flow.mode.disclaimer && runner.flow.mode.safe);
    assert_eq!(runner.flow.hotkey(1.0), None, "no check before 使用声明 is agreed again");
}

#[test]
fn a_version_found_while_one_installs_does_not_replace_it() {
    // The offer is the release the restart goes into: replaced mid-download, the restart counted the wrong version.
    let (mut runner, _dir) = runner(Rc::new(RefCell::new(Vec::new())));
    runner.offer = Some(release("v2.0.1"));
    let (_sender, events) = std::sync::mpsc::channel();
    runner.installing = Some(events);
    runner.update_answered(Ok(Some(release("v2.0.2"))));
    assert_eq!(runner.offer.as_ref().map(|r| r.version.as_str()), Some("v2.0.1"));
}

/// While a version downloads nothing looks for another: the half-hour look and the
/// look when the window comes back wait until it is done, rather than asking the server again for nothing.
#[test]
fn no_look_for_a_new_version_while_one_downloads() {
    let looks = Rc::new(std::cell::Cell::new(0));
    let (mut runner, _dir) = counted(Rc::new(RefCell::new(Vec::new())), looks.clone());
    let back = |runner: &mut Runner, minutes: u64| runner.started_at -= std::time::Duration::from_secs(minutes * 60);
    back(&mut runner, 1);
    runner.pump();
    assert_eq!(looks.get(), 1, "the look after start");
    runner.offer = Some(release("v2.0.1"));
    let (_sender, events) = std::sync::mpsc::channel();
    runner.installing = Some(events);
    back(&mut runner, 120);
    runner.pump();
    runner.window_returned();
    assert_eq!(looks.get(), 1, "no look on the timer or on return while v2.0.1 downloads");
    runner.installing = None;
    runner.window_returned();
    assert_eq!(looks.get(), 2, "once it is done, the window coming back looks again");
}

/// A scene that plays for a few frames, and how often it was drawn.
struct Counted(Rc<std::cell::Cell<u32>>, u32);

impl super::super::stubs::ScenePlayer for Counted {
    fn play(&mut self, _scene_key: &str, _stage: super::super::stubs::Stage) {}
    fn stop(&mut self) {
        self.1 = 0;
    }
    fn tick(&mut self) {
        self.0.set(self.0.get() + 1);
        self.1 = self.1.saturating_sub(1);
    }
    fn running(&self) -> bool {
        self.1 > 0
    }
}

#[test]
fn a_scene_that_plays_is_drawn_on_its_own_timer_and_not_with_the_window() {
    let (mut runner, _dir) = runner(Rc::default());
    let drawn = Rc::new(std::cell::Cell::new(0));
    runner.flow.ports.scenes = Box::new(Counted(drawn.clone(), 3));
    runner.pump();
    assert!(runner.scene_running());
    assert_eq!(drawn.get(), 0, "the window's timer leaves it to the scene's");
    assert!(runner.scene_turn() && runner.scene_turn());
    assert!(!runner.scene_turn(), "ended: its timer stops");
    assert_eq!(drawn.get(), 3);
    runner.pump();
    assert_eq!(drawn.get(), 4, "idle: with the window's timer, for a scene being made ahead");
}

/// Every update is followed by 环境测试, whose card covers the window for longer than a toast stays: 已更新到 was said
/// under it and gone before the card was.
#[test]
fn the_updated_toast_waits_for_the_environment_test_card() {
    let (mut runner, _dir) = runner(Rc::default());
    runner.updated = Some("已更新到 v9.9.9".into());
    for state in [State::Running, State::Ok, State::Failed] {
        runner.env.card.state = state;
        assert_eq!(runner.take_updated(), None, "{state:?}: the card covers the window");
    }
    runner.env.card.state = State::Idle;
    assert_eq!(runner.take_updated().as_deref(), Some("已更新到 v9.9.9"));
    assert_eq!(runner.take_updated(), None, "said once");
}
