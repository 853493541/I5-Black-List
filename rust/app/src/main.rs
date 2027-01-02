//! 模仿者小工具, the real exe: start-up, then the window, the tray and
//! the checks until 退出. `--quit-after-start` runs the start-up steps and leaves before any window opens.

// deny, not forbid: the code Slint generates from ui/ allows unsafe in its own items.
#![deny(unsafe_code)]
// No console window beside the app (v1.0.1 opened none). Release and preview builds only: a debug build keeps its
// console for tests. Without a console, std's prints go nowhere instead of failing; redirected (`check > file`), they
// still reach the file. The log is logs/app.log either way.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use app::wiring::life::{self, Close, Do};
use app::wiring::runner::{Keys, Parts, Runner};
use app::wiring::startup::{self, Options, Outcome, Started, VERSION};
use app::wiring::assemble::assemble;
use app::wiring::worker::{RealScreen, Worker};
use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

mod cli;
mod corner_port;
mod stream_marks;
mod update_port;
mod ui_wiring;
mod modal;
mod shortcuts;

// The UI areas, each its own package's; the shell's MainWindow takes their pages.
mod dialogs;
mod guestedit;
mod guests;
mod history;
#[allow(dead_code)]
mod kit;
mod list;
mod notices;
#[allow(dead_code)]
mod settings;
mod shell;
mod shots;
#[cfg(test)]
mod looks_tests;
mod stream;
mod ui_app;
mod ui_dialogs;
mod ui_events;

slint::include_modules!();

/// When the process started, for the start-up time in the log.
static LAUNCHED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn main() -> ExitCode {
    LAUNCHED.get_or_init(std::time::Instant::now);
    // The Rust preview's name, data folder and tray (a no-op in the normal build).
    app::preview::install();
    // The OCR's own thread count; the one this copy was started with is only logged.
    let inherited = std::env::var("OMP_NUM_THREADS").ok();
    std::env::set_var("OMP_NUM_THREADS", common::paths::ocr_threads().to_string());
    // v1.0.1's launcher starts runtime\模仿者小工具.exe as "-m blacklist_detect [args]" (docs/dev/research/rust-switchover.md).
    let args = data::update::switchover::app_args(std::env::args().skip(1));
    if args.first().map(String::as_str) == Some("--wgc") {
        // Asked by another copy of this app: whether Windows lets another process copy these windows.
        for line in wgc_answers(&args[1..]) {
            println!("{line}");
        }
        return ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--wgc-watch") {
        // The stream check (input_test/stream.py): 直播画面 captured as 直播姬 captures it, a line every half second.
        return wgc_watch(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("--wgc-grab") {
        // The stream check's picture: one frame of 直播画面 as 直播姬 captures it, saved as PNG.
        return wgc_grab(&args[1..]);
    }
    match cli::parse(&args) {
        Err(cli::UsageError) => {
            eprintln!("{}", cli::usage("blacklist-detect"));
            return ExitCode::from(cli::USAGE_CODE as u8);
        }
        Ok(cli::Command::Check { image }) => return check_image(&image),
        Ok(cli::Command::DownloadModels) => return download_models(),
        Ok(cli::Command::Window { .. }) => {}
    }
    let options = Options::parse(&args);
    let started = match startup::start(&options) {
        Ok(Outcome::Run(started)) => started,
        Ok(Outcome::AlreadyRunning | Outcome::GoingBack) => return ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    log_panics(started.root.clone());
    if let Some(threads) = &inherited {
        started.log.info(&format!("Started with OMP_NUM_THREADS={threads} from the program that started it; dropped."));
    }
    started.log.info(&format!("OCR threads: {}", common::paths::ocr_threads()));
    if options.quit_after_start {
        started.log.info("Start-up done; quitting (--quit-after-start).");
        startup::finish(&started, 0);
        return ExitCode::SUCCESS;
    }
    match run(*started, &options) {
        Ok(()) => {
            // Everything is saved and the log flushed (Runner::quit): the process ends here,
            // without the thread-local teardown that panicked in a window callback's
            // leftovers and aborted the exit (0xC0000409).
            #[cfg(windows)]
            win::process::exit_now(0);
            #[cfg(not(windows))]
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// A panic on any thread goes to app.log and crash.log with the thread's name, and a crash of the main thread
/// is named at the next start instead of Task Manager.
fn log_panics(root: std::path::PathBuf) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload.downcast_ref::<&str>().map(|text| text.to_string());
        let message = message.or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "?".into());
        let message = match info.location() {
            Some(at) => format!("{message} (at {}:{})", at.file(), at.line()),
            None => message,
        };
        let thread = std::thread::current().name().unwrap_or("").to_string();
        let stack = std::backtrace::Backtrace::force_capture().to_string();
        data::logs::crashed(&root, &thread, &message, &stack);
        // Not caught and answered where it happened: 出了点问题 in the pill.
        app::wiring::uncaught::note();
        before(info);
    }));
}

/// `check <image>`: the lobby in one picture, read against the player's 黑名单.
fn check_image(image: &str) -> ExitCode {
    let store = data::store::Store::open(None, data::store::Clock::default());
    let blacklist = app::wiring::engine::Lists::of(&store).blacklist;
    let install = startup::install_root();
    let result = match app::wiring::engine::check_image(std::path::Path::new(image), &blacklist, install.as_deref()) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let check = cli::Check {
        message: result.message.clone(),
        seats: result
            .names
            .iter()
            .map(|slot| (slot.index, cli::SeatState::of(slot.unclear, slot.truncated), slot.confidence, slot.raw.clone()))
            .collect(),
        hits: result.hits.iter().map(|hit| hit.line.clone()).collect(),
        header_found: result.header_found,
    };
    for line in check.lines() {
        println!("{line}");
    }
    ExitCode::from(check.exit_code() as u8)
}

/// `download-models`: the models ship in the release, so this only says whether they are here.
fn download_models() -> ExitCode {
    let install = startup::install_root();
    if pipeline::ModelDirs::find(&startup::model_roots(install.as_deref())).is_some() {
        println!("{}", cli::DOWNLOAD_OK);
        ExitCode::SUCCESS
    } else {
        eprintln!("{}", pipeline::Unavailable);
        ExitCode::FAILURE
    }
}

#[cfg(windows)]
fn wgc_answers(windows: &[String]) -> Vec<String> {
    win::wgc::answer_lines(windows, &win::wgc::capture::answer)
}

/// `--wgc-watch <hwnd> <seconds>`: win::wgc::capture::watch's lines on stdout.
#[cfg(windows)]
fn wgc_watch(args: &[String]) -> ExitCode {
    use std::io::Write;
    let hwnd = args.first().and_then(|text| text.parse::<isize>().ok()).unwrap_or(0);
    let seconds = args.get(1).and_then(|text| text.parse::<f64>().ok()).unwrap_or(20.0);
    let watched = win::wgc::capture::watch(hwnd, seconds, std::time::Duration::from_millis(500), |line| {
        println!("{line}");
        let _ = std::io::stdout().flush();
    });
    match watched {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("error {error}");
            ExitCode::FAILURE
        }
    }
}

/// `--wgc-grab <hwnd> <png>`: one frame of the window, captured as 直播姬 does, into `png`.
#[cfg(windows)]
fn wgc_grab(args: &[String]) -> ExitCode {
    let hwnd = args.first().and_then(|text| text.parse::<isize>().ok()).unwrap_or(0);
    let Some(path) = args.get(1) else { return ExitCode::FAILURE };
    let saved = win::wgc::capture::grab(hwnd, std::time::Duration::from_secs(5)).and_then(|frame| {
        let file = std::fs::File::create(path).map_err(|error| error.to_string())?;
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), frame.width as u32, frame.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        // Opaque, as 直播姬 shows it: what the window leaves clear is black.
        let rgb: Vec<u8> = frame.rgba.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, _]| [r, g, b, 255]).collect();
        encoder.write_header().and_then(|mut writer| writer.write_image_data(&rgb)).map_err(|error| error.to_string())
    });
    match saved {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("error {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn wgc_grab(_args: &[String]) -> ExitCode {
    println!("error no Windows Graphics Capture here");
    ExitCode::FAILURE
}

#[cfg(not(windows))]
fn wgc_watch(_args: &[String]) -> ExitCode {
    println!("error no Windows Graphics Capture here");
    ExitCode::FAILURE
}

#[cfg(not(windows))]
fn wgc_answers(windows: &[String]) -> Vec<String> {
    win::wgc::answer_lines(windows, &|_| None)
}

/// A seed for the draws of the run (love_scenes' random): the clock's.
fn seed() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.subsec_nanos() ^ since.as_secs() as u32)
}

/// The 检查 and 场景 hotkeys of 设置, registered on the window's thread.
#[cfg(windows)]
fn keys(store: &data::store::Store, log: &startup::AppLog) -> Box<dyn Keys> {
    Box::new(app::wiring::runner::SystemKeys::register(&store.settings, log))
}

#[cfg(not(windows))]
fn keys(_store: &data::store::Store, _log: &startup::AppLog) -> Box<dyn Keys> {
    Box::new(app::wiring::runner::NoKeys)
}

/// Tells the launcher this version runs, again every few seconds while the mark cannot be deleted (held by an antivirus):
/// left there, v1.0.1's launcher undoes the update at the next start. Then the old version goes.
fn confirm_until_told(runner: Rc<RefCell<Runner>>, install: std::path::PathBuf) {
    slint::Timer::single_shot(Duration::from_millis(app::wiring::life::CONFIRM_UPDATE_MS), move || {
        for line in app::wiring::life::confirm_update(&install, VERSION) {
            match line {
                app::wiring::life::Confirmed::Log { warn: true, text } => runner.borrow().log.warn(&text),
                app::wiring::life::Confirmed::Log { warn: false, text } => runner.borrow().log.info(&text),
                // The window's timer says it, once 环境测试's card is gone.
                app::wiring::life::Confirmed::Say(text) => runner.borrow_mut().updated = Some(text),
            }
        }
        if data::update::stage::unconfirmed(&install) {
            confirm_until_told(runner, install);
        } else {
            sweep_once_it_reads(runner, install);
        }
    });
}

/// Sweeps what the release no longer ships, off the window's thread, once names can be read here. Where the models never
/// load, the old version's files stay: they are the way back.
fn sweep_once_it_reads(runner: Rc<RefCell<Runner>>, install: std::path::PathBuf) {
    if runner.borrow().warming() {
        slint::Timer::single_shot(Duration::from_secs(1), move || sweep_once_it_reads(runner, install));
        return;
    }
    if !runner.borrow().reads() {
        runner.borrow().log.warn("After start: names cannot be read here; the old version's files are kept.");
        return;
    }
    let data_root = runner.borrow().root.clone();
    let started = std::thread::Builder::new().name("AfterStart".into()).spawn(move || {
        let cleaned = data::update::switchover::after_good_start(&install, VERSION);
        startup::AppLog::open(&data_root).info(&format!(
            "After start: confirmed {}, {} old files deleted, {} left for the next start.",
            cleaned.confirmed, cleaned.files, cleaned.failed
        ));
        // v1.0.1's copy of its models, made when its folder's path had Chinese characters (about 99 MB).
        let dropped = data::update::switchover::drop_v1_model_copy(&data::update::switchover::v1_copy_bases(), &data_root);
        if dropped.files + dropped.failed > 0 {
            startup::AppLog::open(&data_root).info(&format!(
                "After start: v1.0.1's model copy: {} files ({} MB) deleted, {} left for the next start.",
                dropped.files,
                dropped.bytes / 1_000_000,
                dropped.failed
            ));
        }
    });
    if let Err(error) = started {
        runner.borrow().log.warn(&format!("After start: not run: {error}"));
    }
}

fn run(started: Started, options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    let Started { root, log, store, models, claim, install } = started;
    // Screen pixels, not scaled ones, before any window or screen copy: at 125 % a copy made without it is cut.
    #[cfg(windows)]
    log.info(&format!("DPI awareness (per monitor v2) set here: {}", win::capture::set_dpi_awareness()));
    // 调试截图: the worker keeps each check's capture while 设置 has it on.
    let debug_frames = Arc::new(AtomicBool::new(store.settings.save_debug_frames));
    let debug_screen = app::wiring::debug::DebugCapture { inner: RealScreen, dir: root.join("debug"), on: debug_frames.clone() };
    if models.is_none() {
        log.warn("No OCR models: the header says 识别还没准备好 until they are installed.");
    }
    let keys = keys(&store, &log);
    let first_run = store.first_run();
    let store = Rc::new(RefCell::new(store));
    let mut parts = assemble(&store, install.as_deref(), &log, seed());
    parts.ports.notice = Box::new(corner_port::CornerPort::new());
    let screen_marks = std::mem::replace(&mut parts.ports.overlay, Box::new(app::wiring::stubs::Quiet));
    // 直播画面 copies the 嘉宾 scene as it plays.
    let scene_feed = app::wiring::scene_feed::Feed::default();
    parts.ports.scenes.feed_into(scene_feed.clone());
    parts.ports.overlay = Box::new(stream_marks::WithStream::new(screen_marks, store.clone(), app::wiring::startup::AppLog::open(&root), scene_feed));
    // Whether there is a tray, not whether its icon is up yet: at 开机启动 the taskbar may come after the app.
    let tray_visible = parts.tray.exists();
    // The real app's run is the only one that makes a sound; BLACKLIST_DETECT_SILENT=1 keeps a
    // test run of the exe quiet.
    if std::env::var("BLACKLIST_DETECT_SILENT").as_deref() != Ok("1") {
        sound::allow_sound();
    }
    let parts = Parts {
        ports: parts.ports,
        worker: Worker::start(Box::new(debug_screen), Box::new(parts.checker)),
        keys,
        // The preview never looks for updates: it gets Quiet, and NetUpdate is not even made.
        update_check: if app::preview::ON {
            app::preview::updater(Box::new(app::wiring::stubs::Quiet), true)
        } else {
            Box::new(app::wiring::updates::NetUpdate::online(VERSION, root.clone()))
        },
        tray: parts.tray,
        tray_actions: parts.tray_actions,
        installed: install.is_some(),
        before_check: Some(parts.before_check),
        placed: Some(parts.placed),
        tester: Some(parts.tester),
    };
    let runner = Rc::new(RefCell::new(Runner::new(root, log, claim, store.clone(), parts)));
    if models.is_none() {
        // As v1.0.1's warm-up says at start: the pill shows it before the first press, not only after it.
        let unzip = startup::unzip_first(install.as_deref());
        runner.borrow_mut().flow.report_problem(&app::wiring::engine::no_models_for(unzip));
    }
    // A list or 设置 file that could not be read: said in the pill, never only in the log.
    if let Some(problem) = startup::load_problem(&store.borrow()) {
        runner.borrow_mut().flow.problem = Some(problem);
    }

    let ui = Rc::new(ui_app::MainUi::new(store.clone(), &app::preview::shown_version(VERSION, app::preview::ON))?);
    // 场景管理's ▶s and 选择片段 play through the runner's music, at each 场景's 音量 as the store has it now.
    let lent = runner.clone();
    ui.set_music(Rc::new(move |f: &mut dyn FnMut(&mut sound::music::ThemeMusic)| {
        if let Ok(mut runner) = lent.try_borrow_mut() {
            if let Some(music) = runner.scene_music() {
                f(music);
            }
        }
    }));
    let window = ui.window.clone_strong();
    // Where and how big it was left, set before it is first shown.
    let place = shell::first_place(&store.borrow().settings);
    shell::place_window(window.window(), &place);
    let quiet = life::start_quiet(options.background, tray_visible, first_run, &store.borrow().settings, VERSION);
    let mut maximize_later = shell::MaximizeLater::new(&place, quiet);
    if quiet {
        runner.borrow().log.info("Started with Windows; staying in the tray.");
    } else {
        window.show()?;
        // How long the start took on this PC (1.0.1 took seconds here; 2.0 well under one), for a slow-PC report.
        runner.borrow().log.info(&format!("Start-up: {VERSION} window shown {:.2} s after launch.", LAUNCHED.get().map_or(0.0, |at| at.elapsed().as_secs_f64())));
        if place.maximized {
            window.window().set_maximized(true);
        }
        // 使用声明 first, on a data folder that has not agreed: until then no check starts. Asked once the event loop
        // runs: shown before it, its window was made first and the main window covered it exactly (real-input test).
        // Agreed already: 环境测试 when it is due (first open, after an update), then the welcome guide.
        let (asking, beginning) = (ui.clone(), runner.clone());
        slint::Timer::single_shot(Duration::from_millis(300), move || {
            if !asking.ask_disclaimer() {
                beginning.borrow_mut().begin();
            }
        });
    }
    // Never in the preview: install_root is None there, and the sweep must not touch anything outside its folder.
    // Three seconds after the window came up, not before its
    // first frame: a crash while it starts still leaves update.old for the launcher to put back.
    if let Some(install) = install.filter(|_| !app::preview::ON) {
        confirm_until_told(runner.clone(), install);
    }
    let (on_close, closing) = (runner.clone(), window.as_weak());
    window.window().on_close_requested(move || {
        let close = on_close.borrow_mut().close(true);
        if close == Close::Quit {
            if let Some(window) = closing.upgrade() {
                remember_place(&on_close.borrow(), &window);
            }
            let _ = slint::quit_event_loop();
        } else if ui_dialogs::dialog_open() {
            // The taskbar's 关闭窗口 with a dialog open: into the tray it would leave the dialog on screen alone.
            if let Some(window) = closing.upgrade() {
                on_close.borrow().log.info(&format!("Window: kept, a dialog is open ({}).", bring_back(&window)));
            }
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        slint::CloseRequestResponse::HideWindow
    });
    let launches = second_launches(&runner.borrow().log);
    // 直播模式: 直播姬's state in its row, looked at every 2 s while it is on, and at once when the mode changes or a
    // check finds the game.
    let stream_watch = slint::Timer::default();
    let (watched, stream_pages, mut look) = (runner.clone(), ui.clone(), livehime_look());
    let mut due = stream::Watch::default();
    stream_watch.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
        let on = watched.borrow().store.borrow().settings.stream_mode;
        let point = watched.borrow().game_point();
        if !due.due(on, point, std::time::Instant::now()) {
            return;
        }
        if let Some(key) = stream_pages.show_livehime(if on { look(point) } else { None }).filter(|key| !key.is_empty()) {
            watched.borrow().log.info(&format!("直播模式 in 直播姬: {key}."));
        }
    });
    let timer = slint::Timer::default();
    let scene_timer = app::wiring::scene_timer::SceneTimer::default();
    let (pumped, shown) = (runner.clone(), window.as_weak());
    let pages = ui.clone();
    let mut updates = update_port::UpdatePort::default();
    let (mut settle, started) = (shell::Settle::default(), std::time::Instant::now());
    let mut recorded = 0;
    let mut hotkeys = {
        let settings = &store.borrow().settings;
        (settings.hotkey.clone(), settings.effect_hotkey.clone())
    };
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
        let mut redraw = false;
        // An update restarted from the tray opens in the tray.
        updates.in_tray = shown.upgrade().is_some_and(|window| !window.window().is_visible());
        // The update dialog lies over the main window and takes its theme, as every dialog does.
        updates.dark = pages.window.get_dark();
        if let Some(window) = shown.upgrade().filter(|window| window.window().is_visible()) {
            ui_dialogs::set_host(window.window());
        }
        for event in pages.pump() {
            if event == ui_events::UiEvent::Shell(shell::ShellAction::OpenUpdate) {
                updates.open(&mut pumped.borrow_mut());
            } else if ui_wiring::handle(&mut pumped.borrow_mut(), &event) {
                redraw |= ui_wiring::changes_pages(&event);
            } else {
                pumped.borrow().log.info(&ui_events::log_line(&event));
            }
        }
        for note in pages.notes() {
            pumped.borrow().log.info(&note);
        }
        if redraw {
            pages.refresh();
        }
        if pages.hotkey_waiting() {
            // The box waits for a key: both hotkeys let go of theirs, so either key reaches it; the
            // empty pair makes rekey register them again once it is done.
            if hotkeys != Default::default() {
                pumped.borrow_mut().set_keys(Box::new(app::wiring::runner::NoKeys));
                hotkeys = Default::default();
            }
        } else {
            ui_wiring::rekey(&mut pumped.borrow_mut(), &mut hotkeys);
        }
        debug_frames.store(pumped.borrow().store.borrow().settings.save_debug_frames, Ordering::Relaxed);
        let (check_note, scene_note) = (pumped.borrow().hotkey_note(), pumped.borrow().scene_key_note());
        pages.set_hotkey_note(&check_note, &scene_note);
        for words in ui_wiring::said() {
            pages.say_settings(&words);
        }
        updates.pump(&mut pumped.borrow_mut());
        for text in std::mem::take(&mut updates.said) {
            pages.say(&text);
        }
        // A move or a resize is saved once the window stands still.
        if let Some(window) = shown.upgrade() {
            let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            if let Some(native) = settle.see(window_place(&window), elapsed) {
                save_place(&pumped.borrow(), &native);
            }
        }
        let mut asks = pumped.borrow_mut().pump();
        if pumped.borrow().scene_running() {
            let drawn = pumped.clone();
            // The runner in use (a scene's turn come inside another's work): this frame is left out.
            scene_timer.run(move || drawn.try_borrow_mut().map_or(true, |mut runner| runner.scene_turn()));
        }
        let checks_recorded = pumped.borrow().flow.recorded;
        if checks_recorded != recorded {
            recorded = checks_recorded;
            pages.history_after_check();
        }
        // A version found at start or by 检查更新 installs; one found while open is 有更新, 发现新版本 the first time.
        if pumped.borrow_mut().take_install_due() {
            updates.install(&mut pumped.borrow_mut());
        }
        // Kept until the window is in view to show it.
        if pumped.borrow().announce_due() && pages.announce_update() {
            pumped.borrow_mut().take_announce_due();
            pumped.borrow().log.info("Update: 发现新版本 shown.");
        }
        let returned = shortcuts::take_activated();
        if returned {
            pumped.borrow_mut().window_returned();
        }
        pages.time_passed(returned);
        pages.set_update(ui_app::UpdateShown::of(&pumped.borrow()));
        // 环境测试: its card, the report after a run from 设置, then 欢迎使用 on a new PC.
        pages.show_setup(&pumped.borrow().env.card);
        let updated = pumped.borrow_mut().take_updated();
        if let Some(text) = updated {
            pages.say(&text);
            pumped.borrow().log.info(&format!("Update: the player reads {text}."));
        }
        if let Some(test) = pumped.borrow_mut().env.take_report() {
            pages.flow_report(&test);
        }
        if pumped.borrow_mut().env.take_guide() && pages.welcome() {
            pumped.borrow().log.info("欢迎使用 shown.");
        }
        for message in launches.try_iter() {
            let ask = life::on_instance_message(&message);
            pumped.borrow().log.info(&format!("Second launch: {:?} -> {ask:?}.", String::from_utf8_lossy(&message)));
            asks.extend(ask);
        }
        if app::wiring::uncaught::take() {
            pumped.borrow_mut().flow.problem = Some(app::wiring::uncaught::problem());
        }
        // Every check's problem in the pill (识别还没准备好 / 截屏失败 / 检查失败), never silent.
        let warming = pumped.borrow().warming();
        if let Some(words) = pages.show_problem(pumped.borrow().flow.problem.as_ref(), warming) {
            pumped.borrow().log.info(&format!("Header: {words}"));
        }
        // An ⓘ clicked on the 黑名单 card over the game: the window in front, at that player's 原因.
        for name in info_clicks() {
            if let Some(window) = shown.upgrade() {
                let _ = window.show();
                let back = bring_back(&window);
                let open = ui_dialogs::dialog_open();
                let found = pages.open_reason(&name);
                pumped.borrow().log.info(&format!("ⓘ on the card: 原因 opened {found} ({back}, a dialog open before {open})."));
                pumped.borrow_mut().window_returned();
            }
        }
        for ask in asks {
            match ask {
                Do::ShowWindow | Do::ShowSettings => {
                    if let Some(window) = shown.upgrade() {
                        let _ = window.show();
                        // Left maximised and started in the tray: maximised as it is first shown.
                        if maximize_later.take() {
                            window.window().set_maximized(true);
                        }
                        // show() leaves a minimised window minimised: the tray's 显示 brought nothing back.
                        let back = bring_back(&window);
                        pumped.borrow().log.info(&format!("Window: shown ({back})."));
                        pumped.borrow_mut().window_returned();
                    }
                }
                Do::Quit => {
                    if let Some(window) = shown.upgrade() {
                        remember_place(&pumped.borrow(), &window);
                    }
                    let _ = slint::quit_event_loop();
                }
                Do::CheckNow => {}
            }
        }
    });
    slint::run_event_loop_until_quit()?;
    timer.stop();
    runner.borrow_mut().quit(0);
    Ok(())
}

/// One look at 直播姬: nothing while it has no log (never set up on this PC).
/// `point` is the game's button from the last check: 「直播画面」要放在游戏上面 when the game's window is over it there.
#[cfg(windows)]
fn livehime_look() -> impl FnMut(Option<(i32, i32)>) -> Option<stream::LivehimeState> {
    let mut watch = win::livehime::SceneWatch::new(None);
    move |point| {
        let found = win::livehime::log_path().is_file();
        found.then(|| stream::LivehimeState::from_status(win::livehime::desktop::header_status(stream::TITLE, &mut watch, point)))
    }
}

#[cfg(not(windows))]
fn livehime_look() -> impl FnMut(Option<(i32, i32)>) -> Option<stream::LivehimeState> {
    |_| None
}

/// What each second launch says on the pipe (listen_for_instances): without it a second launch found no answer, waited
/// 8 s and opened a whole second copy.
fn second_launches(log: &startup::AppLog) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = std::sync::mpsc::channel();
    #[cfg(windows)]
    match win::instance::listen(&startup::instance_key(), move |message| {
        let _ = tx.send(message);
    }) {
        Ok(()) => log.info("Start-up: listening for a second launch"),
        Err(error) => log.warn(&format!("Start-up: cannot listen for a second launch: {error}")),
    }
    #[cfg(not(windows))]
    {
        drop(tx);
        log.info("Start-up: no second-launch pipe off Windows");
    }
    rx
}

/// The window's place saved now, at quit; nothing while hidden or minimised.
fn remember_place(runner: &Runner, window: &MainWindow) {
    if let Some(native) = window_place(window) {
        save_place(runner, &native);
    }
}

/// window_size and window_geometry in settings.json, as v1.0.1 writes them.
fn save_place(runner: &Runner, native: &win::placement::Native) {
    let Some(record) = win::placement::record(&win::placement::screens(), native) else { return };
    let mut store = runner.store.borrow_mut();
    if shell::remember(&mut store.settings, &record) {
        if let Err(error) = store.save_settings() {
            runner.log.warn(&format!("Window place: not saved: {error}"));
        }
    }
}

/// The main window's place as Windows has it; None while it is hidden or minimised.
#[cfg(windows)]
fn window_place(window: &MainWindow) -> Option<win::placement::Native> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let slint_handle = window.window().window_handle();
    let RawWindowHandle::Win32(handle) = slint_handle.window_handle().ok()?.as_raw() else { return None };
    win::placement::window_now(handle.hwnd.get())
}

#[cfg(not(windows))]
fn window_place(_window: &MainWindow) -> Option<win::placement::Native> {
    None
}

/// The names whose ⓘ on the 黑名单 card over the game were clicked since last asked.
#[cfg(windows)]
fn info_clicks() -> Vec<String> {
    overlay::window::take_info_clicks()
}

#[cfg(not(windows))]
fn info_clicks() -> Vec<String> {
    Vec::new()
}

/// The main window restored when minimised and in front (win::float::bring_back); says what it found.
#[cfg(windows)]
fn bring_back(window: &MainWindow) -> String {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let slint_handle = window.window().window_handle();
    let Ok(handle) = slint_handle.window_handle() else { return "no handle".into() };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return "not a Win32 window".into() };
    let hwnd = handle.hwnd.get();
    let was = win::float::minimised(hwnd);
    let up = win::float::bring_back(hwnd);
    ui_dialogs::raise_open();
    format!("was minimised {was}, restored {up}")
}

#[cfg(not(windows))]
fn bring_back(_window: &MainWindow) -> String {
    "only on Windows".into()
}
