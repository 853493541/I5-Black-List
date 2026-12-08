//! 环境测试 as v1.0.1 runs it (ui.start_environment_check and what follows): on the first open and after an update
//! (env_checked is not this version), or from 设置 › 帮助 › 环境测试 (forced), which ends in the report. Its card
//! (settings::setup::SetupModel) shows each step; the sample read well enough writes env_checked; 准备好了 fades
//! after a moment, a failed step waits for 关闭 or 重试; then the welcome guide on a new PC.

use super::envtest::EnvNews;
use super::setup::{SetupModel, State, FADE_AFTER_MS};
use data::diag::FlowTest;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Why the card says the test stopped when its thread ended without a result (it panicked or was killed).
pub const LOST: &str = "环境测试意外停止，再试一次";

/// What the test's thread says: news for the card, then the timings once it ends.
pub enum Message {
    News(EnvNews),
    Done(FlowTest),
}

/// What one look at the thread found.
#[derive(Default, Debug, PartialEq)]
pub struct Pumped {
    /// The sample was read well enough: env_checked is this version now.
    pub passed: bool,
    /// The test ended, with these timings (or the error).
    pub done: Option<FlowTest>,
    /// Seconds from the start to the end of the test, for the log (once `done`).
    pub seconds: f64,
}

#[derive(Default)]
pub struct EnvRun {
    answer: Option<Receiver<Message>>,
    forced: bool,
    /// The card, Idle when none shows.
    pub card: SetupModel,
    ok_at: Option<u64>,
    report_due: Option<FlowTest>,
    guide_due: bool,
    /// The step the thread said it was on last, for the card when the thread is lost.
    at: usize,
    begun: Option<std::time::Instant>,
}

impl EnvRun {
    /// Whether the test runs now: from 设置 always, else on the first open and after an update.
    pub fn due(env_checked: &str, version: &str, force: bool) -> bool {
        force || env_checked != version
    }

    pub fn running(&self) -> bool {
        self.answer.is_some()
    }

    /// Whether this run ends in the report (from 设置; 重试 keeps it).
    pub fn forced(&self) -> bool {
        self.forced
    }

    /// The test started: its card shows, 屏幕截图 first.
    pub fn begin(&mut self, answer: Receiver<Message>, forced: bool) {
        self.answer = Some(answer);
        self.forced = forced;
        self.ok_at = None;
        self.at = 0;
        self.begun = Some(std::time::Instant::now());
        self.card.start();
    }

    /// 设置 › 环境测试 › 开始 pressed while a test runs: it goes on, and ends in the report as a run from 设置 does.
    pub fn force_report(&mut self) {
        self.forced = true;
    }

    /// One tick: the thread's news onto the card, the bar eased, and 准备好了 faded after [`FADE_AFTER_MS`].
    pub fn pump(&mut self, now_ms: u64) -> Pumped {
        let mut pumped = Pumped::default();
        let mut said = Vec::new();
        let mut lost = false;
        if let Some(answer) = &self.answer {
            loop {
                match answer.try_recv() {
                    Ok(message) => said.push(message),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        lost = true;
                        break;
                    }
                }
            }
        }
        for message in said {
            match message {
                Message::News(EnvNews::Step(index, step, note)) => {
                    self.at = index;
                    self.card.step(index, step, &note);
                }
                Message::News(EnvNews::Passed(_)) => pumped.passed = true,
                Message::News(EnvNews::Failed(index, why)) => self.card.fail(index, &why),
                Message::Done(test) => {
                    self.answer = None;
                    if test.error.is_empty() {
                        self.card.succeed();
                        if self.forced {
                            // succeed(fade=False), the report, and the card gone at once (ui._on_flow_test).
                            self.report_due = Some(test.clone());
                            self.dismissed();
                        } else {
                            self.ok_at = Some(now_ms);
                        }
                    }
                    pumped.done = Some(test);
                }
            }
        }
        // The thread ended without its timings (it panicked or was killed): the test is over, failed, so 开始 and 重试
        // work again instead of waiting on it for the rest of the session.
        if lost && self.answer.is_some() {
            self.answer = None;
            self.card.fail(self.at, LOST);
            pumped.done = Some(FlowTest { error: LOST.to_string(), ..FlowTest::default() });
        }
        if pumped.done.is_some() {
            pumped.seconds = self.begun.take().map_or(0.0, |begun| begun.elapsed().as_secs_f64());
        }
        if self.card.state != State::Idle {
            self.card.advance();
        }
        if self.ok_at.is_some_and(|at| now_ms.saturating_sub(at) >= FADE_AFTER_MS) {
            self.dismissed();
        }
        pumped
    }

    /// The card gone (faded, or 关闭): the welcome guide next, on a new PC (ui._after_environment_check).
    pub fn dismissed(&mut self) {
        self.card.dismiss();
        self.ok_at = None;
        self.guide_due = true;
    }

    /// No test due at start: straight to the welcome guide (ui.begin).
    pub fn skip(&mut self) {
        self.guide_due = true;
    }

    /// 环境测试's report (FlowReportDialog), once, after a forced run passed.
    pub fn take_report(&mut self) -> Option<FlowTest> {
        self.report_due.take()
    }

    /// Whether the welcome guide's turn has come (it shows only on a new PC).
    pub fn take_guide(&mut self) -> bool {
        std::mem::take(&mut self.guide_due)
    }
}

#[cfg(test)]
#[path = "envrun_tests.rs"]
mod tests;
