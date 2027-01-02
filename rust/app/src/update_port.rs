//! 发现新版本 / 正在更新: the dialog for the release the runner found, its buttons, and the
//! download's progress on its bar, carried out through the runner.

use crate::notices::update::{Effect, UpdateDialog};
use crate::notices::view::fill_update;
use crate::UpdateDialogWindow;
use app::wiring::runner::Runner;
use app::wiring::updates::Install;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Close,
    Skip,
    Act,
    /// A click on the dimming round the card.
    Outside,
}

#[derive(Default)]
pub struct UpdatePort {
    open: Option<(UpdateDialog, UpdateDialogWindow)>,
    presses: Rc<RefCell<Vec<Press>>>,
    /// The card's shake when a click outside cannot close it.
    shaker: Rc<slint::Timer>,
    /// The main window is hidden (in the tray): the update's restart keeps it there (main.rs sets it each turn).
    pub in_tray: bool,
    /// Downloading out of sight, in the tray: no dialog, and the new version starts in the tray.
    quiet: bool,
    /// 深色 as the main window is (main.rs sets it each turn), and as the dialog was last filled.
    pub dark: bool,
    filled_dark: bool,
    /// Words for the toast: 更新没装上 when the update did not go in after its restarts. main.rs says them.
    pub said: Vec<String>,
    /// How the update's restart is made (ui_wiring::restart_after; tests note it instead).
    restart: Restart,
}

/// Restarts into the update after its ms, in the tray or not; false when it cannot (ui_wiring::restart_after).
struct Restart(fn(&mut Runner, u64, bool) -> bool);

impl Default for Restart {
    fn default() -> Self {
        Restart(crate::ui_wiring::restart_after)
    }
}

impl UpdatePort {
    /// The version found installs now: in the tray it downloads out of sight and the new
    /// version starts in the tray (unless it needs the full package); otherwise 正在更新 shows until it is done.
    pub fn install(&mut self, runner: &mut Runner) {
        let Some(release) = runner.offer.clone() else { return };
        if self.open.is_some() || self.quiet {
            return;
        }
        if self.in_tray && !release.needs_full(app::wiring::startup::VERSION) {
            if runner.start_install() {
                runner.log.info(&format!("Update: downloading {} in the tray.", release.version));
                self.quiet = true;
            }
            return;
        }
        self.open(runner);
    }

    /// 有更新: the dialog for the release offered, the download started at once.
    pub fn open(&mut self, runner: &mut Runner) {
        let Some(release) = runner.offer.clone() else { return };
        if self.open.is_some() {
            return;
        }
        let Ok(window) = UpdateDialogWindow::new() else { return };
        for (press, hook) in [(Press::Close, 0), (Press::Skip, 1), (Press::Act, 2), (Press::Outside, 3), (Press::Close, 4)] {
            let presses = self.presses.clone();
            let push = move || presses.borrow_mut().push(press);
            match hook {
                0 => window.on_close_clicked(push),
                1 => window.on_skip(push),
                2 => window.on_act(push),
                3 => window.on_click_outside(push),
                // Esc is ×: only a copy run from source closes.
                _ => crate::modal::on_escape(window.window(), Rc::new(push)),
            }
        }
        let from_source = app::wiring::startup::install_root().is_none();
        let mut dialog = UpdateDialog::new(&release, app::wiring::startup::VERSION, from_source);
        let first = dialog.start(None);
        window.set_dark(self.dark);
        // Over the main window, as every dialog, not a window of its own somewhere else.
        // Alt+F4 is the card's ×: the dialog decides, and 有更新 opens it again after.
        let presses = self.presses.clone();
        let _ = crate::ui_dialogs::show_laid(&window, move || presses.borrow_mut().push(Press::Close));
        self.open = Some((dialog, window));
        self.carry(runner, first);
        self.fill();
    }

    /// The window's timer: its buttons, then what the download said.
    pub fn pump(&mut self, runner: &mut Runner) {
        let presses: Vec<Press> = std::mem::take(&mut *self.presses.borrow_mut());
        let events = std::mem::take(&mut runner.install_events);
        if crate::ui_wiring::restart_failed() {
            runner.log.warn("Update: the launcher could not be started; not restarted.");
            self.not_restarted(runner, crate::ui_wiring::NOT_STARTED);
        }
        if self.quiet {
            for event in &events {
                match event {
                    Install::Staged => {
                        self.quiet = false;
                        // It starts where the window is now: out of sight in the tray, or with the window
                        // when it was opened meanwhile.
                        // 有更新 tries again if the restart cannot happen; so does the next start.
                        if !(self.restart.0)(runner, 0, self.in_tray) {
                            self.said.push(crate::ui_wiring::UPDATE_STUCK.into());
                        }
                    }
                    Install::Failed(error) => {
                        self.quiet = false;
                        runner.log.info(&format!("Update in the tray failed: {}", error.message()));
                        // 有更新 tries again; so does the next start.
                        runner.offer_again();
                    }
                    Install::Progress(..) => {}
                }
            }
            return;
        }
        let Some((dialog, _)) = self.open.as_mut() else { return };
        let mut effects = Vec::new();
        for press in presses {
            effects.push(match press {
                Press::Close => dialog.reject(),
                Press::Skip => dialog.skip(),
                Press::Act => dialog.act(None),
                Press::Outside => dialog.click_outside(),
            });
        }
        for event in &events {
            match event {
                Install::Progress(got, total) => dialog.progress((*got).max(0) as u64, (*total).max(0) as u64),
                Install::Staged => effects.push(dialog.done()),
                Install::Failed(error) => dialog.failed(error.message()),
            }
        }
        let changed = !effects.is_empty() || !events.is_empty() || self.dark != self.filled_dark;
        for effect in effects {
            self.carry(runner, effect);
        }
        if changed {
            self.fill();
        }
    }

    /// The restart did not happen: 正在重启… has no way out, so the dialog says why, with 重试 and 跳过. Without a dialog
    /// (in the tray) the toast says it, and 有更新 tries again.
    fn not_restarted(&mut self, runner: &mut Runner, why: &str) {
        if let Some((dialog, _)) = self.open.as_mut() {
            dialog.failed(why);
            self.fill();
        } else {
            self.said.push(why.into());
            runner.offer_again();
        }
    }

    fn fill(&mut self) {
        if let Some((dialog, window)) = &self.open {
            fill_update(window, dialog, self.dark);
            self.filled_dark = self.dark;
        }
    }

    fn carry(&mut self, runner: &mut Runner, effect: Effect) {
        match effect {
            Effect::StartDownload => {
                if !runner.start_install() {
                    if let Some((dialog, _)) = self.open.as_mut() {
                        dialog.failed("下载失败，看看网络再试");
                    }
                }
            }
            Effect::RestartAfter(ms) => {
                // Restarted into this version too often already and it did not go in.
                if !(self.restart.0)(runner, ms, self.in_tray) {
                    self.not_restarted(runner, crate::ui_wiring::UPDATE_STUCK);
                }
            }
            Effect::OpenUrl(url) => crate::ui_wiring::open_url(&url),
            Effect::Close => {
                if let Some((_, window)) = self.open.take() {
                    crate::ui_dialogs::close(&window);
                    // 跳过 or 前往下载: this version goes on, with 有更新 to try again.
                    runner.log.info("Update: not installed: the window was closed (跳过 or 前往下载).");
                    runner.offer_again();
                }
            }
            Effect::Nudge => {
                if let Some((_, window)) = &self.open {
                    crate::modal::shake(window, &self.shaker);
                }
            }
            Effect::None => {}
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use app::wiring::flow::Ports;
    use app::wiring::runner::{NoKeys, Parts};
    use app::wiring::startup::AppLog;
    use app::wiring::stubs::{CheckError, CheckResult, Checker, Quiet};
    use app::wiring::worker::{RealScreen, Worker};
    use data::store::Store;

    struct NoChecks;

    impl Checker for NoChecks {
        fn check(&mut self, _frame: &win::frame::Frame) -> Result<CheckResult, CheckError> {
            Err(CheckError::default())
        }
        fn glance(&mut self, _band: &win::frame::Frame) -> Result<bool, CheckError> {
            Ok(false)
        }
    }

    /// A runner on `store` that reads, shows and plays nothing.
    pub(crate) fn runner_on(store: Rc<RefCell<Store>>) -> Runner {
        let root = store.borrow().root.clone();
        let ports = Ports {
            overlay: Box::new(Quiet),
            notice: Box::new(Quiet),
            scenes: Box::new(Quiet),
            player: Box::new(Quiet),
            records: Box::new(app::wiring::records::StoreRecords::new(store.clone(), 0)),
        };
        let parts = Parts {
            ports,
            worker: Worker::start(Box::new(RealScreen), Box::new(NoChecks)),
            keys: Box::new(NoKeys),
            update_check: Box::new(Quiet),
            tray: Box::new(Quiet),
            tray_actions: std::sync::mpsc::channel().1,
            installed: true,
            before_check: None,
            placed: None,
            tester: None,
        };
        Runner::new(root, AppLog::none(), None, store, parts)
    }

    /// A runner offering v9.9.9, as 有更新 has it.
    fn offering() -> (Runner, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(RefCell::new(Store::open(Some(dir.path().to_path_buf()), data::store::Clock::default())));
        let mut runner = runner_on(store);
        runner.offer = Some(data::update::Release { version: "v9.9.9".into(), ..Default::default() });
        (runner, dir)
    }

    #[test]
    fn the_update_dialog_lies_over_the_app_in_its_theme_and_closing_it_leaves_the_button_working() {
        crate::shots::init();
        let main = crate::MainWindow::new().unwrap();
        main.window().set_size(slint::PhysicalSize::new(1100, 700));
        crate::ui_dialogs::set_host(main.window());
        let (mut runner, _dir) = offering();
        let mut port = UpdatePort { dark: true, ..UpdatePort::default() };
        port.open(&mut runner);
        let (_, window) = port.open.as_ref().expect("有更新 opens the dialog");
        // Over the main window's client area, as every dialog; 深色 as the app is. The headless test window has no
        // Windows handle, so on Windows its client area is unknown and the dialog keeps its own size (ui_dialogs::place).
        #[cfg(not(windows))]
        assert_eq!(window.window().size(), slint::PhysicalSize::new(1100, 700));
        assert!(window.get_dark());
        assert!(crate::ui_dialogs::main_held(), "the main window takes no clicks meanwhile");
        port.dark = false;
        port.pump(&mut runner);
        assert!(!port.open.as_ref().unwrap().1.get_dark(), "the theme follows the app");
        // The window closed as a window (Alt+F4): what the card's × does, and 有更新 opens it again after.
        port.open.as_ref().unwrap().1.window().dispatch_event(slint::platform::WindowEvent::CloseRequested);
        port.pump(&mut runner);
        assert!(port.open.is_none(), "a copy run from source closes on ×");
        assert!(!crate::ui_dialogs::main_held(), "the main window works again");
        port.open(&mut runner);
        assert!(port.open.is_some(), "有更新 works again");
    }

    #[test]
    fn a_version_not_installed_is_offered_again_and_announced_once() {
        crate::shots::init();
        let main = crate::MainWindow::new().unwrap();
        crate::ui_dialogs::set_host(main.window());
        let (mut runner, _dir) = offering();
        let mut port = UpdatePort::default();
        // Found at start, it went straight to 正在更新; closed there, it is 有更新 with 发现新版本 under it.
        port.open(&mut runner);
        port.presses.borrow_mut().push(Press::Close);
        port.pump(&mut runner);
        assert!(port.open.is_none());
        assert!(runner.take_announce_due(), "发现新版本 opens the first time");
        port.open(&mut runner);
        port.presses.borrow_mut().push(Press::Close);
        port.pump(&mut runner);
        assert!(!runner.announce_due(), "once per version");
    }

    #[test]
    fn a_download_finished_in_the_tray_restarts_where_the_window_is_now() {
        // It always restarted into the tray, also when the player opened the window while it downloaded.
        thread_local!(static BACKGROUND: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) });
        fn noted(_: &mut Runner, _: u64, background: bool) -> bool {
            BACKGROUND.with(|seen| seen.borrow_mut().push(background));
            true
        }
        let (mut runner, _dir) = offering();
        for in_tray in [true, false] {
            let mut port = UpdatePort { quiet: true, in_tray, restart: Restart(noted), ..UpdatePort::default() };
            runner.install_events.push(Install::Staged);
            port.pump(&mut runner);
            assert!(!port.quiet);
        }
        assert_eq!(BACKGROUND.with(|seen| seen.take()), [true, false]);
    }

    #[test]
    fn a_restart_that_does_not_happen_gives_the_dialog_its_buttons_back() {
        // 正在重启… stayed over the app for good: no button, and ×, Esc and a click outside do nothing there.
        crate::shots::init();
        let main = crate::MainWindow::new().unwrap();
        crate::ui_dialogs::set_host(main.window());
        fn refused(_: &mut Runner, _: u64, _: bool) -> bool {
            false
        }
        fn no_launcher(_: &mut Runner, _: u64, _: bool) -> bool {
            crate::ui_wiring::note_not_restarted();
            true
        }
        for (restart, says) in
            [(Restart(refused), crate::ui_wiring::UPDATE_STUCK), (Restart(no_launcher), crate::ui_wiring::NOT_STARTED)]
        {
            let (mut runner, _dir) = offering();
            let mut port = UpdatePort { restart, ..UpdatePort::default() };
            port.open(&mut runner);
            let (dialog, _) = port.open.as_mut().unwrap();
            // As an installed copy downloads (a test runs from source).
            *dialog = UpdateDialog::new(runner.offer.as_ref().unwrap(), app::wiring::startup::VERSION, false);
            runner.install_events.push(Install::Staged);
            port.pump(&mut runner);
            port.pump(&mut runner);
            let (dialog, _) = port.open.as_ref().unwrap();
            assert_eq!((dialog.status.as_str(), dialog.band_visible, dialog.action.as_str()), (says, true, "重试"));
            port.presses.borrow_mut().push(Press::Skip);
            port.pump(&mut runner);
            assert!(port.open.is_none(), "跳过 closes it");
        }
    }

    #[test]
    fn a_failed_download_in_the_tray_is_offered_again() {
        let (mut runner, _dir) = offering();
        let mut port = UpdatePort { quiet: true, ..UpdatePort::default() };
        runner.install_events.push(Install::Failed(data::update::UpdateError::NoConnection));
        port.pump(&mut runner);
        assert!(!port.quiet && runner.announce_due(), "有更新 and 发现新版本");
    }
}
