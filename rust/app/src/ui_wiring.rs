//! What the pages leave to the runner (MainUi::pump's leftover UiEvents): 检查's mode, 直播模式, the app-side 设置,
//! the 场景 hotkey's play and the update offer, each sent to the part that does it.

use crate::notices::update::Effect;
use crate::settings::Action as SettingsAction;
use crate::shell::ShellAction;
use crate::stream::StreamAction;
use crate::ui_events::UiEvent;
use app::wiring::runner::Runner;

/// Carries out one event; false when it is not the runner's (only logged).
pub fn handle(runner: &mut Runner, event: &UiEvent) -> bool {
    match event {
        UiEvent::Shell(ShellAction::AgreeFullMode) => {
            runner.log.info("Agreed to 完整模式.");
            setting(runner, |s| choose(s, event))
        }
        UiEvent::Shell(ShellAction::SetSafeMode(_) | ShellAction::SetAutoCapture(_) | ShellAction::SetStreamMode(_))
        | UiEvent::Stream(StreamAction::SetStreamMode(_)) => setting(runner, |s| choose(s, event)),
        UiEvent::Shell(ShellAction::AnswerDisclaimer(true)) => {
            runner.log.info("使用声明 agreed to.");
            let saved = setting(runner, |s| replace(&mut s.disclaimer_accepted, true));
            // Then 环境测试 when it is due, then the welcome guide.
            runner.begin();
            saved
        }
        UiEvent::Shell(ShellAction::AnswerDisclaimer(false)) => {
            runner.log.info("使用声明 declined: closing.");
            let _ = slint::quit_event_loop();
            true
        }
        UiEvent::Stream(StreamAction::EndQuickPlay) => {
            runner.flow.end_quick();
            true
        }
        UiEvent::Settings(SettingsAction::SetMuted(muted)) => {
            runner.set_muted(*muted);
            true
        }
        UiEvent::Settings(SettingsAction::CheckUpdates) => {
            runner.check_updates_now();
            true
        }
        UiEvent::Settings(SettingsAction::SetAutostart(on)) => {
            autostart(runner, *on);
            true
        }
        UiEvent::Settings(SettingsAction::Reset) => {
            // 清空数据: the store was reset by the pages; the app starts over with it.
            runner.log.info("清空数据: data reset.");
            runner.flow.end_quick();
            runner.settings_reset();
            let muted = runner.store.borrow().settings.sound_muted;
            runner.set_muted(muted);
            autostart(runner, false);
            true
        }
        UiEvent::Settings(SettingsAction::RunEnvironmentTest) => {
            // Never nothing: either the card shows, or 设置's toast says why not.
            if let Some(words) = runner.press_env_test() {
                say(words);
            }
            true
        }
        UiEvent::Settings(SettingsAction::RetryEnvironmentTest) => {
            runner.retry_env_test();
            true
        }
        UiEvent::Settings(SettingsAction::CloseEnvironmentTest) => {
            runner.env.dismissed();
            true
        }
        // 环境测试's report: 导出日志 (FlowReportDialog's on_export).
        UiEvent::Dialog(crate::dialogs::DialogAction::ExportLog) => {
            export_logs(runner);
            true
        }
        UiEvent::Settings(SettingsAction::ExportLogs) => {
            export_logs(runner);
            true
        }
        UiEvent::Settings(SettingsAction::ExportData) => {
            export_data(runner);
            true
        }
        UiEvent::Update(Effect::StartDownload) => {
            if !runner.start_install() {
                runner.log.warn("Update: nothing to download (no release offered, or run from source).");
            }
            true
        }
        UiEvent::Update(Effect::RestartAfter(ms)) => {
            // Only 正在更新 (update_port) asks for this, and it knows whether the window is in the tray.
            restart_after(runner, *ms, false);
            true
        }
        UiEvent::Update(Effect::OpenUrl(url)) => {
            open_url(url);
            true
        }
        _ => false,
    }
}

/// Whether the pages show what `event` changed, so they are drawn again from the store after it is handled: 显示,
/// 方式 and 直播模式 only send their choice, and the panel shows the store's value.
pub fn changes_pages(event: &UiEvent) -> bool {
    matches!(
        event,
        UiEvent::Shell(
            ShellAction::SetSafeMode(_)
                | ShellAction::AgreeFullMode
                | ShellAction::SetAutoCapture(_)
                | ShellAction::SetStreamMode(_)
                | ShellAction::AnswerDisclaimer(true)
        )
            | UiEvent::Stream(StreamAction::SetStreamMode(_))
            | UiEvent::Settings(SettingsAction::SetMuted(_))
            | UiEvent::Settings(SettingsAction::SetAutostart(_))
            | UiEvent::Settings(SettingsAction::Reset)
    )
}

/// The 检查 panel's choices as v1.0.1 makes them: 显示 takes 自动检查 along, 方式 offers no 自动 in
/// 基础模式, and 直播模式 is on or off. Returns whether 设置 changed.
pub fn choose(settings: &mut data::store::settings::Settings, event: &UiEvent) -> bool {
    use app::wiring::life;
    use data::store::settings::Consent;
    match event {
        UiEvent::Shell(ShellAction::SetSafeMode(safe)) => life::set_safe(settings, *safe),
        UiEvent::Shell(ShellAction::AgreeFullMode) => {
            // Asked once, then kept, so 完整模式 stays after a restart (the store falls back without it).
            let new = !settings.consented.contains(&Consent::Full);
            if new {
                settings.consented.push(Consent::Full);
            }
            life::set_safe(settings, false) || new
        }
        UiEvent::Shell(ShellAction::SetAutoCapture(auto)) => life::set_auto(settings, *auto),
        UiEvent::Shell(ShellAction::SetStreamMode(on)) | UiEvent::Stream(StreamAction::SetStreamMode(on)) => {
            // 直播模式说明 opened with the first 开启 (ui_events::first_ask), and only that once.
            let guided = *on && !settings.stream_guided;
            if guided {
                settings.stream_guided = true;
            }
            life::set_stream(settings, *on) || guided
        }
        _ => false,
    }
}

fn replace<T: PartialEq>(slot: &mut T, value: T) -> bool {
    let changed = *slot != value;
    *slot = value;
    changed
}

fn setting(runner: &mut Runner, change: impl FnOnce(&mut data::store::settings::Settings) -> bool) -> bool {
    runner.change_settings(change);
    true
}

/// 开机启动, the app's own command with the tray-only flag.
#[cfg(windows)]
fn autostart(runner: &mut Runner, on: bool) {
    if app::preview::ON {
        // The Run entry is v1.0.1's: the preview never adds, changes or removes it.
        runner.log.info(&format!("Autostart {on}: off in the preview; v1.0.1's entry is left as it is."));
        return;
    }
    let launcher = app::wiring::startup::install_root().and_then(|root| win::autostart::launcher_in(&root));
    let command = launcher.as_deref().map(win::autostart::command);
    let entry = win::autostart::RunEntry::app();
    if on && command.is_none() {
        runner.log.warn("开机启动没设上: no launcher (a build run from source).");
        say(AUTOSTART_FAILED);
    } else if !entry.set(if on { command.as_deref() } else { None }) {
        runner.log.warn("开机启动没设上.");
        say(AUTOSTART_FAILED);
    }
}

/// The toast when Windows did not take the change.
#[cfg_attr(not(windows), allow(dead_code))]
pub const AUTOSTART_FAILED: &str = "开机启动没设置成功，再试一次";

/// Whether 开机启动 is on, as Windows has it: 设置 shows this, not what was last chosen.
#[cfg(windows)]
pub fn autostart_on() -> bool {
    win::autostart::RunEntry::app().is_enabled()
}

#[cfg(not(windows))]
pub fn autostart_on() -> bool {
    false
}

#[cfg(not(windows))]
fn autostart(runner: &mut Runner, on: bool) {
    runner.log.info(&format!("Autostart {on}: only on Windows."));
}

thread_local! {
    /// 导出's last word for its row in 设置: "" until it was pressed.
    static SAID: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What 设置 said since the last turn (导出日志's file, 开机启动没设置成功), for its toast.
pub fn said() -> Vec<String> {
    SAID.with(|said| std::mem::take(&mut *said.borrow_mut()))
}

/// A toast on 设置, shown by the window's next turn.
fn say(words: &str) {
    SAID.with(|said| said.borrow_mut().push(words.to_string()));
}

/// What 导出 says: the file's name when it was written, else why not.
pub fn export_words(written: &std::io::Result<std::path::PathBuf>) -> String {
    match written {
        Ok(path) => format!("已存到桌面：{}", path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()),
        Err(_) => "没能存到桌面，看看磁盘是不是满了，再试一次".to_string(),
    }
}

/// 导出日志: the file on the Desktop, shown in Explorer.
fn export_logs(runner: &mut Runner) {
    use app::wiring::export;
    let account = export::account();
    let report = runner.flow_report.clone().unwrap_or_default();
    let written =
        export::export_into(&runner.root, &runner.store.borrow(), app::wiring::startup::VERSION, &report, &export::desktop(&account), &account);
    say(&export_words(&written));
    match written {
        Ok(path) => {
            runner.log.info(&format!("Logs exported: {}", path.display()));
            export::show_in_explorer(&path);
        }
        Err(error) => runner.log.warn(&format!("Logs not exported: {error}")),
    }
}

/// 导出数据: the 黑名单, 嘉宾 and 组合 in one file on the Desktop, shown in Explorer.
fn export_data(runner: &mut Runner) {
    use app::wiring::export;
    let folder = export::desktop(&export::account());
    let written = export::export_data_into(&runner.store.borrow(), app::wiring::startup::VERSION, &folder);
    say(&data::export::export_words(&written));
    match written {
        Ok(path) => {
            runner.log.info(&format!("Data exported: {}", path.display()));
            export::show_in_explorer(&path);
        }
        Err(error) => runner.log.warn(&format!("Data not exported: {error}")),
    }
}

/// 前往下载: the releases page in the browser.
pub fn open_url(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(not(windows))]
    let _ = url;
}

/// The 检查 and 场景 hotkeys as last registered: when 设置 changes them, the old ones go and the new ones are taken.
pub fn rekey(runner: &mut Runner, last: &mut (String, String)) {
    let now = {
        let settings = &runner.store.borrow().settings;
        (settings.hotkey.clone(), settings.effect_hotkey.clone())
    };
    if now == *last {
        return;
    }
    *last = now;
    // Released first: Windows refuses a key this window still holds.
    runner.set_keys(Box::new(app::wiring::runner::NoKeys));
    let keys = super::keys(&runner.store.borrow(), &runner.log);
    runner.set_keys(keys);
    runner.log.info(&format!("Hotkeys: {} / {}", last.0, last.1));
}

/// What 正在更新 says when the update did not go in after MAX_TRIES restarts.
pub const UPDATE_STUCK: &str = "更新没装上，关掉所有模仿者小工具后重新打开";

/// What 正在更新 says when the launcher could not be started (missing, or held by an antivirus).
pub const NOT_STARTED: &str = "重启失败，再试一次";

thread_local! {
    static NOT_RESTARTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn note_not_restarted() {
    NOT_RESTARTED.set(true);
}

/// Whether the last restart_after could not start the launcher, once.
pub fn restart_failed() -> bool {
    NOT_RESTARTED.take()
}

/// After `ms`, the launcher starts to lay the update over, and this app ends; started from the tray (`background`),
/// the new version stays in the tray too. False when it was restarted into this version MAX_TRIES times lately and
/// it did not go in: no restart then, which would only loop (the caller says [`UPDATE_STUCK`]).
pub fn restart_after(runner: &mut Runner, ms: u64, background: bool) -> bool {
    let Some(install) = app::wiring::startup::install_root() else {
        runner.log.warn("Update: no release folder to restart into.");
        return true;
    };
    let version = runner.offer.as_ref().map(|release| release.version.clone()).unwrap_or_default();
    if !may_restart(&install, &version) {
        let tries = data::update::stage::MAX_TRIES;
        runner.log.warn(&format!("Update {version} did not install after {tries} restarts; not restarting again."));
        return false;
    }
    runner.log.info(&format!("Update: restarting into {version} in {ms} ms{}.", if background { ", in the tray" } else { "" }));
    slint::Timer::single_shot(std::time::Duration::from_millis(ms), move || {
        if app::wiring::updates::restart_into_update(&install, background) {
            let _ = slint::quit_event_loop();
        } else {
            note_not_restarted();
        }
    });
    true
}

/// Counts this restart into `version` (in the release folder; confirm_started clears once
/// the version is in).
fn may_restart(install: &std::path::Path, version: &str) -> bool {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64());
    data::update::stage::note_restart(Some(install), version, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_that_does_not_go_in_stops_restarting() {
        // The guard once had no caller: an update the launcher could not lay over restarted and re-offered forever.
        let install = tempfile::tempdir().unwrap();
        assert!(may_restart(install.path(), "v9.0.0"));
        assert!(may_restart(install.path(), "v9.0.0"));
        assert!(!may_restart(install.path(), "v9.0.0"), "the third restart into the same version is not made");
        assert!(may_restart(install.path(), "v9.0.1"), "a newer release tries again");
    }

    #[test]
    fn what_settings_says_goes_to_its_toast_once() {
        // v1.0.1 says 已存到桌面 / 开机启动没设上 in a toast; 2.0.0 put the first under the row and the second only in the log.
        say(AUTOSTART_FAILED);
        say("已存到桌面：日志.txt");
        assert_eq!(said(), ["开机启动没设置成功，再试一次", "已存到桌面：日志.txt"]);
        assert!(said().is_empty());
    }

    #[test]
    fn export_says_where_the_file_went_or_why_not() {
        let written = Ok(std::path::PathBuf::from("C:/Users/a/Desktop/模仿者小工具_日志_20261119-1200.txt"));
        assert_eq!(export_words(&written), "已存到桌面：模仿者小工具_日志_20261119-1200.txt");
        assert_eq!(export_words(&Err(std::io::Error::other("no desktop"))), "没能存到桌面，看看磁盘是不是满了，再试一次");
    }

    #[test]
    fn display_takes_the_auto_check_along_and_brings_it_back() {
        // 基础模式 + 自动 kept checking by itself; back to 完整 did not restore 自动.
        let mut settings = data::store::settings::Settings { auto_capture: true, ..Default::default() };
        assert!(choose(&mut settings, &UiEvent::Shell(ShellAction::SetSafeMode(true))));
        assert!(settings.safe_mode && !settings.auto_capture && settings.auto_resume);
        assert!(!choose(&mut settings, &UiEvent::Shell(ShellAction::SetAutoCapture(true))), "no 自动 in 基础模式");
        assert!(choose(&mut settings, &UiEvent::Shell(ShellAction::SetSafeMode(false))));
        assert!(!settings.safe_mode && settings.auto_capture && !settings.auto_resume);
        assert!(choose(&mut settings, &UiEvent::Stream(StreamAction::SetStreamMode(true))));
        assert!(settings.stream_mode);
    }

    #[test]
    fn the_check_panel_choices_redraw_the_pages() {
        // 显示, 方式 and 直播模式 only send the choice: without a redraw the panel kept showing the old one.
        for event in [
            UiEvent::Shell(ShellAction::SetSafeMode(false)),
            UiEvent::Shell(ShellAction::SetAutoCapture(true)),
            UiEvent::Shell(ShellAction::SetStreamMode(true)),
            UiEvent::Stream(StreamAction::SetStreamMode(false)),
        ] {
            assert!(changes_pages(&event), "{event:?}");
        }
        assert!(changes_pages(&UiEvent::Shell(ShellAction::AnswerDisclaimer(true))));
        assert!(changes_pages(&UiEvent::Settings(SettingsAction::SetMuted(true))), "设置 shows the saved 全局声音");
        assert!(!changes_pages(&UiEvent::Shell(ShellAction::BeginHotkey)));
        assert!(!changes_pages(&UiEvent::Settings(SettingsAction::ExportLogs)));
        assert!(!changes_pages(&UiEvent::Settings(SettingsAction::ExportData)));
    }
}
