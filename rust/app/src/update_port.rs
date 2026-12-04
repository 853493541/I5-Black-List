//! 发现新版本 / 正在更新 (ui_update.UpdateDialog): the dialog for the release the runner found, its buttons, and the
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
    /// The card's shake when a click outside cannot close it (ui_update.UpdateDialog.click_outside).
    shaker: Rc<slint::Timer>,
    /// The main window is hidden (in the tray): the update's restart keeps it there (main.rs sets it each turn).
    pub in_tray: bool,
    /// Downloading out of sight, in the tray: no dialog, and the new version starts in the tray.
    quiet: bool,
}

impl UpdatePort {
    /// The version found installs now (ui.py _on_update_found): in the tray it downloads out of sight and the new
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
                // Esc is ×: only a copy run from source closes (ui_update.UpdateDialog.reject).
                _ => crate::modal::on_escape(window.window(), Rc::new(push)),
            }
        }
        let from_source = app::wiring::startup::install_root().is_none();
        let mut dialog = UpdateDialog::new(&release, app::wiring::startup::VERSION, from_source);
        let first = dialog.start(None);
        let _ = window.show();
        self.open = Some((dialog, window));
        self.carry(runner, first);
        self.fill();
    }

    /// The window's timer: its buttons, then what the download said.
    pub fn pump(&mut self, runner: &mut Runner) {
        let presses: Vec<Press> = std::mem::take(&mut *self.presses.borrow_mut());
        let events = std::mem::take(&mut runner.install_events);
        if self.quiet {
            for event in &events {
                match event {
                    Install::Staged => {
                        self.quiet = false;
                        // In the tray: 有更新 tries again if the restart cannot happen; so does the next start.
                        crate::ui_wiring::restart_after(runner, 0, true);
                    }
                    Install::Failed(error) => {
                        self.quiet = false;
                        runner.log.info(&format!("Update in the tray failed: {}", error.message()));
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
        let changed = !effects.is_empty() || !events.is_empty();
        for effect in effects {
            self.carry(runner, effect);
        }
        if changed {
            self.fill();
        }
    }

    fn fill(&self) {
        if let Some((dialog, window)) = &self.open {
            fill_update(window, dialog, false);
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
                if !crate::ui_wiring::restart_after(runner, ms, self.in_tray) {
                    if let Some((dialog, _)) = self.open.as_mut() {
                        dialog.failed(crate::ui_wiring::UPDATE_STUCK);
                    }
                }
            }
            Effect::OpenUrl(url) => crate::ui_wiring::open_url(&url),
            Effect::Close => {
                if let Some((_, window)) = self.open.take() {
                    let _ = window.hide();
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
