//! The real exe starts in a data folder of its own, runs every start-up step, says so in its log and quits
//! (`--quit-after-start`), before any window opens. On windows-latest this also claims the single-instance mutex.

use std::path::Path;
use std::process::Command;

const STEPS: [&str; 6] = ["data folder", "logs", "single instance", "settings", "autostart", "models"];

/// The user name each start is given: the single-instance key is made from it (win::instance::instance_key_for).
fn test_user(data: &Path) -> String {
    format!("blacklist-detect-test-{}", data.file_name().unwrap_or_default().to_string_lossy())
}

/// The exe with nothing of the player's: %APPDATA% and the home folder point at the test's own folder, no sound, and
/// a user name of its own, so its mutex and pipe are never the player's and a running copy is never sent "show".
fn exe(data: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_blacklist-detect"));
    command
        .env("APPDATA", data)
        .env("HOME", data)
        .env("USERPROFILE", data)
        // getpass reads LOGNAME first (win::instance::user_name).
        .env("LOGNAME", test_user(data))
        .env_remove("BLACKLIST_DETECT_SOUND");
    command
}

fn start(data: &Path, extra: &[&str]) -> (bool, String) {
    let status = exe(data)
        .args(["--quit-after-start", "--data"])
        .arg(data)
        .args(extra)
        .env_remove("BLACKLIST_DETECT_MODEL_DIR")
        .status()
        .expect("the exe starts");
    let log = std::fs::read_to_string(data.join("logs").join("app.log")).unwrap_or_default();
    (status.success(), log)
}

#[test]
fn every_start_up_step_passes_and_the_exe_quits() {
    let dir = tempfile::tempdir().unwrap();
    let (ok, log) = start(dir.path(), &[]);
    assert!(ok, "exit code; log:\n{log}");
    assert!(log.contains("==== Start "), "{log}");
    for step in STEPS {
        assert!(log.contains(&format!("Start-up: {step} ")), "no line for {step}:\n{log}");
    }
    for step in &STEPS[..5] {
        assert!(log.contains(&format!("Start-up: {step} ok")), "{step} did not pass:\n{log}");
    }
    assert!(log.contains("Start-up done; quitting (--quit-after-start)."), "{log}");
    assert!(log.contains("Exit 0"), "{log}");
    assert!(!dir.path().join("logs").join("running").exists(), "the run said it closed");
}

#[test]
fn models_beside_the_data_are_found_through_the_model_variable() {
    let dir = tempfile::tempdir().unwrap();
    let models = dir.path().join("models");
    for kind in ["PP-OCRv5_mobile_det", "PP-OCRv5_mobile_rec"] {
        std::fs::create_dir_all(models.join(kind)).unwrap();
        std::fs::write(models.join(kind).join("inference.onnx"), b"x").unwrap();
    }
    let status = exe(dir.path())
        .args(["--quit-after-start", "--data"])
        .arg(dir.path())
        .env("BLACKLIST_DETECT_MODEL_DIR", &models)
        .status()
        .unwrap();
    assert!(status.success());
    let log = std::fs::read_to_string(dir.path().join("logs").join("app.log")).unwrap();
    assert!(log.contains("Start-up: models ok"), "{log}");
}

#[test]
fn a_run_that_never_closed_is_said_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("logs")).unwrap();
    std::fs::write(dir.path().join("logs").join("running"), "").unwrap();
    let (ok, log) = start(dir.path(), &[]);
    assert!(ok);
    assert!(log.contains("The last run ended without closing"), "{log}");
}

#[test]
fn a_run_that_crashed_is_called_a_crash_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("logs")).unwrap();
    std::fs::write(dir.path().join("logs").join("running"), "panic in ui: the window is gone").unwrap();
    let (ok, log) = start(dir.path(), &[]);
    assert!(ok);
    assert!(log.contains("The last run ended in a crash (panic in ui: the window is gone); its stack is in crash.log."), "{log}");
    assert!(!log.contains("Task Manager"), "{log}");
}

#[test]
fn the_launchers_module_arguments_are_dropped() {
    // v1.0.1's launcher starts runtime\模仿者小工具.exe as "-m blacklist_detect [args]".
    let dir = tempfile::tempdir().unwrap();
    let (ok, log) = {
        let status = exe(dir.path())
            .args(["-m", "blacklist_detect", "--quit-after-start", "--data"])
            .arg(dir.path())
            .status()
            .unwrap();
        (status.success(), std::fs::read_to_string(dir.path().join("logs").join("app.log")).unwrap_or_default())
    };
    assert!(ok && log.contains("Start-up done; quitting (--quit-after-start)."), "{log}");
}

#[test]
fn a_start_never_reaches_the_players_own_copy() {
    let dir = tempfile::tempdir().unwrap();
    let command = exe(dir.path());
    // The user name the exe finds: from what it is given, else from this process's own variables.
    let given = |name: &str| {
        let set = command.get_envs().find(|(key, _)| *key == name).and_then(|(_, value)| value);
        set.map(|value| value.to_string_lossy().into_owned()).or_else(|| std::env::var(name).ok())
    };
    let key = win::instance::instance_key_for(&win::instance::user_name(given));
    assert_eq!(key, win::instance::instance_key_for(&test_user(dir.path())));
    assert_ne!(key, win::instance::instance_key(), "the player's own copy answers on this key");
    let other = tempfile::tempdir().unwrap();
    assert_ne!(key, win::instance::instance_key_for(&test_user(other.path())), "tests running at once share no key");
}
