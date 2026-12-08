use super::*;
use crate::wiring::setup::Step;
use std::sync::mpsc::channel;

fn passing() -> Vec<Message> {
    let step = |index, step, note: &str| Message::News(EnvNews::Step(index, step, note.into()));
    vec![
        step(0, Step::Run, ""),
        step(0, Step::Ok, ""),
        step(1, Step::Run, ""),
        step(1, Step::Ok, ""),
        step(2, Step::Run, ""),
        step(2, Step::Ok, "12/12"),
        Message::News(EnvNews::Passed(12)),
        step(3, Step::Run, ""),
        step(3, Step::Ok, "0.4 秒"),
        step(4, Step::Ok, "0.3 秒"),
        Message::Done(FlowTest { right: 12, ..FlowTest::default() }),
    ]
}

#[test]
fn it_runs_on_the_first_open_and_after_an_update_and_always_from_settings() {
    assert!(EnvRun::due("", "2.0.0", false), "first open");
    assert!(EnvRun::due("1.0.1", "2.0.0", false), "after an update");
    assert!(!EnvRun::due("2.0.0", "2.0.0", false));
    assert!(EnvRun::due("2.0.0", "2.0.0", true), "设置 › 环境测试");
}

#[test]
fn the_card_shows_each_step_then_fades_into_the_welcome_guide() {
    let (sender, answer) = channel();
    let mut run = EnvRun::default();
    run.begin(answer, false);
    assert_eq!(run.card.state, State::Running);
    for message in passing() {
        sender.send(message).unwrap();
    }
    let pumped = run.pump(1000);
    assert!(pumped.passed, "env_checked is written once the sample reads right");
    assert!(pumped.done.is_some());
    assert_eq!(run.card.state, State::Ok);
    assert_eq!(run.card.steps[2], (Step::Ok, "12/12".to_string()));
    assert_eq!(run.card.steps[4], (Step::Ok, "0.3 秒".to_string()));
    assert!(run.take_report().is_none(), "no report on the first open");
    run.pump(1000 + FADE_AFTER_MS - 1);
    assert_eq!(run.card.state, State::Ok, "准备好了 stays a moment");
    assert!(!run.take_guide());
    run.pump(1000 + FADE_AFTER_MS);
    assert_eq!(run.card.state, State::Idle, "then fades");
    assert!(run.take_guide(), "and the welcome guide comes next");
}

#[test]
fn from_settings_it_ends_in_the_report() {
    let (sender, answer) = channel();
    let mut run = EnvRun::default();
    run.begin(answer, true);
    for message in passing() {
        sender.send(message).unwrap();
    }
    run.pump(0);
    assert_eq!(run.card.state, State::Idle, "the card goes at once");
    assert_eq!(run.take_report().map(|test| test.right), Some(12));
}

#[test]
fn a_failed_step_waits_with_why() {
    let (sender, answer) = channel();
    let mut run = EnvRun::default();
    run.begin(answer, false);
    sender.send(Message::News(EnvNews::Step(2, Step::Run, String::new()))).unwrap();
    sender.send(Message::News(EnvNews::Failed(2, "示例图只读对 7 个名字，可能不准".into()))).unwrap();
    sender.send(Message::Done(FlowTest { error: "示例图只读对 7 个名字，可能不准".into(), ..FlowTest::default() })).unwrap();
    let pumped = run.pump(0);
    assert!(!pumped.passed, "env_checked is not written");
    assert_eq!(run.card.state, State::Failed);
    assert_eq!(run.card.heading(), "环境测试没通过");
    assert_eq!(run.card.message, "示例图只读对 7 个名字，可能不准");
    assert_eq!(run.card.steps[2].0, Step::Fail);
    run.pump(60_000);
    assert_eq!(run.card.state, State::Failed, "it waits for 关闭 or 重试");
    assert!(!run.running());
    run.dismissed();
    assert!(run.take_guide());
}

#[test]
fn a_test_whose_thread_died_fails_so_start_works_again() {
    let (sender, answer) = channel();
    let mut run = EnvRun::default();
    run.begin(answer, true);
    sender.send(Message::News(EnvNews::Step(1, Step::Run, String::new()))).unwrap();
    drop(sender);
    let pumped = run.pump(1000);
    assert!(!run.running(), "设置 › 环境测试 › 开始 can start a new test");
    assert_eq!(pumped.done.map(|test| test.error), Some(LOST.to_string()));
    assert_eq!(run.card.state, State::Failed);
    assert_eq!(run.card.steps[1].0, Step::Fail, "the step it was on is the one that failed");
}

#[test]
fn start_pressed_while_the_first_open_test_runs_ends_in_the_report() {
    let (sender, answer) = channel();
    let mut run = EnvRun::default();
    run.begin(answer, false);
    run.force_report();
    for message in passing() {
        sender.send(message).unwrap();
    }
    run.pump(1000);
    assert!(run.take_report().is_some(), "the report shows, as for a run started from 设置");
}
