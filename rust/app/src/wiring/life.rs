//! The app's life outside a check: when to look for updates, what closing the window does, the tray menu, and
//! how 显示 / 方式 / 直播模式 changes are saved (ui.py MainWindow).

use super::flow::Mode;
use super::stubs::TrayAction;
use data::store::settings::Settings;

/// The first look for a new version, after start (UPDATE_FIRST_MS).
pub const UPDATE_FIRST_MS: u64 = 1_000;
/// The look while the app is open (UPDATE_EVERY_MS).
pub const UPDATE_EVERY_MS: u64 = 30 * 60 * 1000;
/// The window back in front looks again when the last look is this old (UPDATE_AGAIN_MS).
pub const UPDATE_AGAIN_MS: u64 = 10 * 60 * 1000;

/// What a look for a new version does with one it finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateLook {
    /// At start, or 检查更新: a new version installs.
    Install,
    /// On the timer or when the window comes back: offered as 有更新, not installed.
    Offer,
}

/// When to look (_check_updates, _check_updates_later, _check_updates_on_return). Times in ms since start.
#[derive(Debug, Clone, Default)]
pub struct UpdateClock {
    /// Only an installed copy updates (updater.app_root() is not None); a build run from source never does.
    pub installed: bool,
    pub updating: bool,
    first_done: bool,
    last_look: Option<u64>,
    next_timer: u64,
}

impl UpdateClock {
    pub fn new(installed: bool) -> Self {
        UpdateClock { installed, next_timer: UPDATE_EVERY_MS, ..Self::default() }
    }

    fn look(&mut self, now: u64, how: UpdateLook) -> Option<UpdateLook> {
        self.last_look = Some(now);
        Some(how)
    }

    /// Called on a timer; returns the look due now, if any.
    pub fn tick(&mut self, now: u64) -> Option<UpdateLook> {
        if !self.installed {
            return None;
        }
        if !self.first_done && now >= UPDATE_FIRST_MS {
            self.first_done = true;
            return self.look(now, UpdateLook::Install);
        }
        if now >= self.next_timer {
            self.next_timer = now + UPDATE_EVERY_MS;
            if !self.updating {
                return self.look(now, UpdateLook::Offer);
            }
        }
        None
    }

    /// The window is in front again.
    pub fn on_return(&mut self, now: u64) -> Option<UpdateLook> {
        let old = self.last_look.is_some_and(|last| now.saturating_sub(last) >= UPDATE_AGAIN_MS);
        if !self.installed || self.updating || !old {
            return None;
        }
        self.look(now, UpdateLook::Offer)
    }
}

/// What an answer to a look does (ui.py _on_update_found, _on_update_latest, _on_update_failed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateThen {
    Nothing,
    /// At start or from 检查更新: the new version installs now.
    Install,
    /// While the app is open: 有更新, and 发现新版本 opens the first time this version is found.
    Offer { announce: bool },
}

/// The look running and what 检查更新 says beside it (ui.py _update_asked, _update_later, _announced, _show_update_note).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateTalk {
    look: Option<UpdateLook>,
    asked: bool,
    announced: Option<String>,
    /// Beside 检查更新: 已是最新版本, why it could not look, or 源码运行时不能更新; warn: underlined.
    pub note: String,
    pub warn: bool,
}

impl UpdateTalk {
    /// A look started; asked: by 检查更新, which then reads 检查中… and says its answer.
    pub fn looking(&mut self, how: UpdateLook, asked: bool) {
        self.look = Some(how);
        self.asked = asked;
        if asked {
            self.say("", false);
        }
    }

    /// 检查更新 reads 检查中… while its look runs.
    pub fn checking(&self) -> bool {
        self.asked && self.look.is_some()
    }

    /// The version is offered as 有更新 (ui.py _offer_update): whether 发现新版本 is to open, the first time it is.
    pub fn offer(&mut self, version: &str) -> bool {
        let announce = self.announced.as_deref() != Some(version);
        self.announced = Some(version.to_string());
        announce
    }

    pub fn say(&mut self, note: &str, warn: bool) {
        self.note = note.to_string();
        self.warn = warn;
    }

    /// The look's answer; updating: a version is being installed already.
    pub fn answered(&mut self, found: &super::updates::Found, updating: bool) -> UpdateThen {
        let (look, asked) = (self.look.take().unwrap_or(UpdateLook::Install), std::mem::take(&mut self.asked));
        match found {
            Ok(Some(release)) => {
                self.say("", false);
                if updating {
                    UpdateThen::Nothing
                } else if look == UpdateLook::Offer {
                    UpdateThen::Offer { announce: self.offer(&release.version) }
                } else {
                    UpdateThen::Install
                }
            }
            Ok(None) => {
                if asked {
                    self.say("已是最新版本", false);
                }
                UpdateThen::Nothing
            }
            Err(error) => {
                if asked {
                    self.say(error.message(), true);
                }
                UpdateThen::Nothing
            }
        }
    }
}

/// What the window's X does (closeEvent).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Close {
    /// Hidden, still checking from the tray.
    ToTray,
    /// Everything stops and the app quits.
    Quit,
}

/// The player's X closes to the tray when 关闭时 says so and the tray icon is up; without one there would be no
/// way back, so X quits. 退出 in the tray, or the installer's quit, always quits.
pub fn on_close(settings: &Settings, tray_visible: bool, by_player: bool) -> Close {
    if by_player && settings.close_to_tray && tray_visible {
        Close::ToTray
    } else {
        Close::Quit
    }
}

/// What the runner does for a tray click or a second launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    ShowWindow,
    ShowSettings,
    CheckNow,
    Quit,
}

pub fn on_tray(action: TrayAction) -> Do {
    match action {
        TrayAction::Show => Do::ShowWindow,
        TrayAction::Settings => Do::ShowSettings,
        TrayAction::Check => Do::CheckNow,
        TrayAction::Quit => Do::Quit,
    }
}

/// A second launch's message on the pipe (listen_for_instances): b"show" shows the window, b"quit" quits.
pub fn on_instance_message(message: &[u8]) -> Option<Do> {
    match message {
        b"show" => Some(Do::ShowWindow),
        b"quit" => Some(Do::Quit),
        _ => None,
    }
}

/// Started with Windows stays in the tray unless a first open or the environment check needs the window (run_app).
pub fn start_quiet(background: bool, tray_visible: bool, first_run: bool, settings: &Settings, version: &str) -> bool {
    background && tray_visible && !first_run && settings.disclaimer_accepted && settings.env_checked == version
}

/// The flow's mode as 设置 has it.
pub fn mode_of(settings: &Settings) -> Mode {
    Mode {
        auto: settings.auto_capture,
        safe: settings.safe_mode,
        stream: !settings.stream_mode.is_empty(),
        disclaimer: settings.disclaimer_accepted,
    }
}

/// 方式 picked (_on_auto_mode): 自动 is not offered in 基础模式; the player's own choice ends auto_resume.
/// Returns whether 设置 changed (and is to be saved).
pub fn set_auto(settings: &mut Settings, auto: bool) -> bool {
    if auto && settings.safe_mode {
        return false;
    }
    let changed = settings.auto_capture != auto || settings.auto_resume;
    settings.auto_resume = false;
    settings.auto_capture = auto;
    changed
}

/// 显示 picked (_set_safe_mode): 基础模式 checks on the hotkey only, and 自动检查 comes back with 完整模式.
pub fn set_safe(settings: &mut Settings, safe: bool) -> bool {
    let before = (settings.safe_mode, settings.auto_capture, settings.auto_resume);
    settings.safe_mode = safe;
    if safe && settings.auto_capture {
        settings.auto_resume = true;
        settings.auto_capture = false;
    } else if !safe && settings.auto_resume {
        settings.auto_resume = false;
        settings.auto_capture = true;
    }
    before != (settings.safe_mode, settings.auto_capture, settings.auto_resume)
}

/// 直播模式 (_set_stream_mode): stored as "on" or "".
pub fn set_stream(settings: &mut Settings, on: bool) -> bool {
    let value = if on { "on" } else { "" };
    let changed = settings.stream_mode != value;
    settings.stream_mode = value.into();
    changed
}

#[cfg(test)]
#[path = "life_tests.rs"]
mod tests;

/// After an update, how long the new version runs before the launcher is told it started well (ui.py's 3000 ms).
pub const CONFIRM_UPDATE_MS: u64 = 3_000;

/// What `confirm_update` has the app do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirmed {
    /// A line for app.log; `warn` when the launcher says it failed or did not finish.
    Log { warn: bool, text: String },
    /// Words for the toast.
    Say(String),
}

/// This version opened (ui._confirm_update): what the launcher did goes to the log, the launcher is told, and a
/// player who was just updated reads 已更新到 <version>.
pub fn confirm_update(install: &std::path::Path, version: &str) -> Vec<Confirmed> {
    let mut out = Vec::new();
    let said = data::update::stage::launcher_result(Some(install));
    if !said.is_empty() {
        let warn = said.contains("失败") || said.contains("未完成");
        out.push(Confirmed::Log { warn, text: format!("Launcher: {said}") });
    }
    if data::update::stage::confirm_started(Some(install), version) {
        out.push(Confirmed::Say(format!("已更新到 {version}")));
    }
    out
}
