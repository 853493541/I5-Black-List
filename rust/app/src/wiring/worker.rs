//! The worker thread: one job at a time, the screen copied and read off the window's thread.

use super::flow::{Done, Job, BLACK};
use super::stubs::{CheckError, CheckResult, Checker, Rect};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use win::frame::{Frame, VirtualScreen};

/// Where the pictures come from: the real screens, or a fixed frame in tests.
pub trait Screen: Send {
    /// Every display.
    fn displays(&mut self) -> Result<Vec<Frame>, CheckError>;
    /// The top band of the screens, where 推演成功 shows.
    fn top_band(&mut self) -> Result<Frame, CheckError>;
    /// The same of the one screen `game` is on, while its marks are up.
    fn game_band(&mut self, _game: Rect) -> Result<Frame, CheckError> {
        self.top_band()
    }
    /// Whether the screen in use is black all over in a copy (`band`: the top band's): a game in exclusive full
    /// screen, or one Windows keeps out of every copy.
    fn black(&mut self, picture: &Frame, _band: bool) -> bool {
        picture.black(VirtualScreen { left: 0, top: 0, width: picture.width as i32, height: picture.height as i32 })
    }
    /// The windows front to back, noted just before the copy; none in tests.
    fn window_order(&mut self) -> Vec<isize> {
        Vec::new()
    }
    /// Where the game is drawn for a check's result, with the windows as they were at the copy;
    /// None leaves the lobby's own estimate.
    fn game_area(&mut self, _result: &CheckResult, _order: &[isize]) -> Option<super::stubs::Rect> {
        None
    }
    /// The game's whole window for 直播画面; None: the game's picture stands in.
    fn window_frame(&mut self, _result: &CheckResult, _order: &[isize]) -> Option<super::stubs::Rect> {
        None
    }
}

/// The screens of this PC. Off Windows there is nothing to copy.
pub struct RealScreen;

#[cfg(windows)]
impl Screen for RealScreen {
    fn displays(&mut self) -> Result<Vec<Frame>, CheckError> {
        win::capture::capture_displays().map_err(capture_failed)
    }
    fn top_band(&mut self) -> Result<Frame, CheckError> {
        win::capture::capture_top_band(None).map_err(capture_failed)
    }
    fn game_band(&mut self, game: Rect) -> Result<Frame, CheckError> {
        let game = VirtualScreen { left: game.x, top: game.y, width: game.w, height: game.h };
        win::capture::capture_top_band(Some(game)).map_err(capture_failed)
    }
    fn black(&mut self, picture: &Frame, band: bool) -> bool {
        let part = pipeline::game_area::cursor_pos().and_then(|at| win::frame::part_under(at, &win::capture::screens(), band));
        part.is_some_and(|part| picture.black(part))
    }
    fn window_order(&mut self) -> Vec<isize> {
        pipeline::game_area::window_order()
    }
    fn game_area(&mut self, result: &CheckResult, order: &[isize]) -> Option<super::stubs::Rect> {
        use pipeline::game_area::{monitor_at, window_rect_at};
        let button = result.button_box?;
        let (x, y) = super::area::middle(button);
        let screen = super::area::from_ltrb(monitor_at(x, y)?);
        Some(super::area::game_area(window_rect_at(x, y, order, true), result.game_box, button, screen))
    }
    fn window_frame(&mut self, result: &CheckResult, order: &[isize]) -> Option<super::stubs::Rect> {
        use pipeline::game_area::{monitor_at, window_rect_at};
        let button = result.button_box?;
        let (x, y) = super::area::middle(button);
        let screen = super::area::from_ltrb(monitor_at(x, y)?);
        Some(super::area::window_frame(window_rect_at(x, y, order, false), button, screen))
    }
}

#[cfg(windows)]
fn capture_failed(error: win::capture::CaptureError) -> CheckError {
    CheckError { message: "截屏失败，再试一次".into(), plain: true, capture: true, detail: format!("{error:?}"), step: "capture", ..CheckError::default() }
}

#[cfg(not(windows))]
impl Screen for RealScreen {
    fn displays(&mut self) -> Result<Vec<Frame>, CheckError> {
        Err(CheckError { message: "这台电脑不能截屏".into(), plain: true, capture: true, step: "capture", ..CheckError::default() })
    }
    fn top_band(&mut self) -> Result<Frame, CheckError> {
        self.displays().map(|_| Frame { width: 0, height: 0, rgb: Vec::new() })
    }
}

/// One job, done here and now (the worker thread's body; the tests call it straight). A panic under it is an answer
/// too, 检查失败: a worker thread that dies leaves every later press "busy" and the player sees nothing at all.
pub fn run(job: Job, screen: &mut dyn Screen, checker: &mut dyn Checker) -> Done {
    let ran = super::uncaught::catching(std::panic::AssertUnwindSafe(|| run_job(job, &mut *screen, &mut *checker)));
    ran.unwrap_or_else(|panic| {
        let error = CheckError { message: "检查失败".into(), detail: format!("panic: {}", panic_text(&*panic)), step: "crash", ..CheckError::default() };
        match job {
            Job::Glance | Job::GlanceOn(_) => Done::Glanced(Err(error)),
            Job::Check => Done::Checked(Err(error)),
        }
    })
}

/// What a panic said.
pub fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|text| text.to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(no message)".into())
}

fn run_job(job: Job, screen: &mut dyn Screen, checker: &mut dyn Checker) -> Done {
    match job {
        Job::Glance => {
            let band = screen.top_band();
            let seen = band.as_ref().map_err(CheckError::clone).and_then(|band| checker.glance(band));
            match (&seen, &band) {
                (Ok(false), Ok(band)) if screen.black(band, true) => Done::GlancedBlack,
                _ => Done::Glanced(seen),
            }
        }
        Job::GlanceOn(game) => Done::Glanced(screen.game_band(game).and_then(|band| checker.glance(&band))),
        Job::Check => {
            let order = screen.window_order();
            let checked = screen.displays().and_then(|frames| {
                let mut found = check_frames(&frames, checker)?;
                if !found.header_found && frames.iter().any(|frame| screen.black(frame, false)) {
                    found.message = BLACK.into();
                }
                Ok(found)
            });
            Done::Checked(checked.map(|mut result| {
                result.game_area = screen.game_area(&result, &order).or(result.game_area);
                result.window_frame = screen.window_frame(&result, &order).or(result.window_frame);
                result
            }))
        }
    }
}

/// Each screen in turn: the first with a lobby wins, else the last answer.
pub fn check_frames(frames: &[Frame], checker: &mut dyn Checker) -> Result<CheckResult, CheckError> {
    checker.check_frames(frames)
}

/// The thread: jobs in, results out. The window's timer drains `results`.
pub struct Worker {
    jobs: Option<Sender<Job>>,
    /// The thread could not start: each job is answered 检查失败 at once.
    no_thread: Option<Sender<Done>>,
    pub results: Receiver<Done>,
    thread: Option<JoinHandle<()>>,
    /// The models still loading, before any job: the pill says 正在准备识别 meanwhile.
    warming: Arc<AtomicBool>,
    /// Why they would not load, once, for the pill.
    warm_failed: Arc<Mutex<Option<CheckError>>>,
    /// They loaded: names can be read on this PC.
    reads: Arc<AtomicBool>,
}

impl Worker {
    pub fn start(mut screen: Box<dyn Screen>, mut checker: Box<dyn Checker>) -> Worker {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, results) = channel::<Done>();
        let answer = outbox.clone();
        let warming = Arc::new(AtomicBool::new(true));
        let warm_failed = Arc::new(Mutex::new(None));
        let reads = Arc::new(AtomicBool::new(false));
        let (warmed, failed, loaded) = (warming.clone(), warm_failed.clone(), reads.clone());
        let thread = std::thread::Builder::new()
            .name("CheckWorker".into())
            .spawn(move || {
                let warm = super::uncaught::catching(std::panic::AssertUnwindSafe(|| checker.warm()));
                let warm = warm.unwrap_or_else(|panic| {
                    Err(CheckError { message: "检查失败".into(), detail: format!("panic: {}", panic_text(&*panic)), step: "crash", ..CheckError::default() })
                });
                loaded.store(warm.is_ok(), Ordering::SeqCst);
                if let Err(error) = warm {
                    *failed.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                }
                warmed.store(false, Ordering::SeqCst);
                for job in inbox {
                    if outbox.send(run(job, screen.as_mut(), checker.as_mut())).is_err() {
                        break;
                    }
                }
            })
            .ok();
        let no_thread = thread.is_none().then_some(answer);
        if thread.is_none() {
            warming.store(false, Ordering::SeqCst);
        }
        Worker { jobs: Some(jobs), no_thread, results, thread, warming, warm_failed, reads }
    }

    /// The models are still loading (正在准备识别).
    pub fn warming(&self) -> bool {
        self.warming.load(Ordering::SeqCst)
    }

    /// The models loaded: names can be read here.
    pub fn reads(&self) -> bool {
        self.reads.load(Ordering::SeqCst)
    }

    /// Why the models would not load, once.
    pub fn take_warm_failure(&self) -> Option<CheckError> {
        self.warm_failed.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    pub fn request(&self, job: Job) {
        let error = || CheckError { message: "检查失败".into(), detail: "the check thread did not start".into(), step: "worker", ..CheckError::default() };
        if let Some(outbox) = &self.no_thread {
            let _ = outbox.send(match job {
                Job::Glance | Job::GlanceOn(_) => Done::Glanced(Err(error())),
                Job::Check => Done::Checked(Err(error())),
            });
            return;
        }
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
    }

    /// Stop taking jobs and wait for the one running, 20 s at most: ending the thread under a
    /// check crashes on exit, and a hung check must not keep 退出 from quitting. False when it was still running.
    pub fn stop(&mut self) -> bool {
        self.stop_within(STOP_WAIT)
    }

    pub fn stop_within(&mut self, limit: Duration) -> bool {
        self.jobs = None;
        let Some(thread) = self.thread.take() else { return true };
        let until = Instant::now() + limit;
        while !thread.is_finished() {
            if Instant::now() >= until {
                // Left to end with the process.
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = thread.join();
        true
    }
}

/// How long 退出 waits for a check that runs.
pub const STOP_WAIT: Duration = Duration::from_secs(20);

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen copy that takes far longer than the wait.
    struct Hung;

    impl Screen for Hung {
        fn displays(&mut self) -> Result<Vec<Frame>, CheckError> {
            std::thread::sleep(Duration::from_secs(3));
            Ok(Vec::new())
        }
        fn top_band(&mut self) -> Result<Frame, CheckError> {
            self.displays().map(|_| Frame { width: 0, height: 0, rgb: Vec::new() })
        }
    }

    struct Nothing;

    impl Screen for Nothing {
        fn displays(&mut self) -> Result<Vec<Frame>, CheckError> {
            Ok(Vec::new())
        }
        fn top_band(&mut self) -> Result<Frame, CheckError> {
            Ok(Frame { width: 0, height: 0, rgb: Vec::new() })
        }
    }

    impl Checker for Nothing {
        fn check(&mut self, _frame: &Frame) -> Result<CheckResult, CheckError> {
            Ok(CheckResult::default())
        }
        fn glance(&mut self, _band: &Frame) -> Result<bool, CheckError> {
            Ok(false)
        }
    }

    #[test]
    fn quitting_waits_for_a_hung_check_only_so_long() {
        let mut worker = Worker::start(Box::new(Hung), Box::new(Nothing));
        worker.request(Job::Glance);
        std::thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        assert!(!worker.stop_within(Duration::from_millis(200)), "the check was still running");
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    }

    /// A game in exclusive full screen: every copy black.
    struct Dark(u8);

    impl Screen for Dark {
        fn displays(&mut self) -> Result<Vec<Frame>, CheckError> {
            self.top_band().map(|frame| vec![frame])
        }
        fn top_band(&mut self) -> Result<Frame, CheckError> {
            Ok(Frame { width: 4, height: 2, rgb: vec![self.0; 24] })
        }
    }

    #[test]
    fn a_black_copy_is_told_from_a_screen_without_a_lobby() {
        let message = |screen: &mut Dark| match run(Job::Check, screen, &mut Nothing) {
            Done::Checked(Ok(result)) => result.message,
            other => panic!("{other:?}"),
        };
        assert_eq!(message(&mut Dark(0)), BLACK);
        assert_eq!(message(&mut Dark(9)), "");
        assert_eq!(run(Job::Glance, &mut Dark(0), &mut Nothing), Done::GlancedBlack);
        assert_eq!(run(Job::Glance, &mut Dark(9), &mut Nothing), Done::Glanced(Ok(false)));
    }

    /// Models that take a while to load, and then will not.
    struct SlowModels;

    impl Checker for SlowModels {
        fn check(&mut self, _frame: &Frame) -> Result<CheckResult, CheckError> {
            Ok(CheckResult::default())
        }
        fn glance(&mut self, _band: &Frame) -> Result<bool, CheckError> {
            Ok(true)
        }
        fn warm(&mut self) -> Result<(), CheckError> {
            std::thread::sleep(Duration::from_millis(300));
            Err(CheckError { message: "识别功能没装好".into(), models: true, plain: true, ..CheckError::default() })
        }
    }

    /// v1.0.1 loaded the models as the window opened (start_warmup), 正在准备识别 till then, and said in the pill when
    /// they would not load, before any check.
    #[test]
    fn the_models_load_first_and_a_failure_is_said_once() {
        let worker = Worker::start(Box::new(Nothing), Box::new(SlowModels));
        assert!(worker.warming(), "loading as the worker starts");
        worker.request(Job::Glance);
        let done = worker.results.recv_timeout(Duration::from_secs(5)).expect("the job ran after the load");
        assert!(matches!(done, Done::Glanced(Ok(true))), "{done:?}");
        assert!(!worker.warming());
        assert!(!worker.reads(), "the old version is kept while names cannot be read");
        let failed = worker.take_warm_failure().expect("the load's failure is kept for the pill");
        assert!(failed.models);
        assert!(worker.take_warm_failure().is_none(), "said once");
    }

    #[test]
    fn an_idle_worker_stops_at_once() {
        let mut worker = Worker::start(Box::new(Hung), Box::new(Nothing));
        assert!(worker.stop_within(Duration::from_secs(2)));
    }
}
