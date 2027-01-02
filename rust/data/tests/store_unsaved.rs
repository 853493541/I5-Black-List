//! A list file that cannot be written: the change stays, is tried again and reaches the disk; 清空数据 is all or nothing.
//! A folder in the file's place stands for one another program holds (the tests may run as root, whom no permission stops).

use data::store::sounds::Scenes;
use data::store::{Clock, Store};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

fn open(root: &Path) -> Store {
    Store::open(Some(root.to_path_buf()), Clock::default())
}

fn names(store: &Store) -> Vec<&str> {
    store.entries.iter().map(|entry| entry.name.as_str()).collect()
}

/// A store holding 示例坏人 and the 嘉宾 心动小鹿, with its data on disk.
fn seeded(root: &Path) -> Store {
    let mut store = open(root);
    store.add("示例坏人", "开局就退", &[]).unwrap();
    store.add_like("心动小鹿", "", "", &Scenes::default()).unwrap();
    store
}

/// Swaps the file for a folder; what it held.
fn hold(path: &Path) -> Vec<u8> {
    let held = fs::read(path).unwrap();
    fs::remove_file(path).unwrap();
    fs::create_dir_all(path.join("held")).unwrap();
    held
}

fn let_go(path: &Path, held: &[u8]) {
    fs::remove_dir_all(path).unwrap();
    fs::write(path, held).unwrap();
}

#[test]
fn a_file_held_for_a_moment_costs_nothing_and_says_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = seeded(dir.path());
    let path = store.blacklist_path();
    let held = hold(&path);
    store.add("路过的捣蛋鬼", "", &[]).unwrap();
    let now = Instant::now();
    assert_eq!(names(&store), ["示例坏人", "路过的捣蛋鬼"], "it stays on screen");
    assert_eq!(store.watch_unsaved(now + Duration::from_millis(300)), None);
    let_go(&path, &held);
    assert_eq!(store.watch_unsaved(now + Duration::from_millis(600)), None);
    assert_eq!(names(&open(dir.path())), ["示例坏人", "路过的捣蛋鬼"]);
    assert_eq!(store.watch_unsaved(now + Duration::from_secs(60)), None, "nothing is left to say");
}

#[test]
fn a_file_that_stays_held_is_said_once_without_a_name_and_saved_with_the_next_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = seeded(dir.path());
    let path = store.blacklist_path();
    let held = hold(&path);
    store.add("路过的捣蛋鬼", "", &[]).unwrap();
    let now = Instant::now();
    let line = store.watch_unsaved(now + Duration::from_millis(1100)).expect("said after a second");
    assert!(line.contains("blacklist.json") && !line.contains("捣蛋鬼"), "{line}");
    assert_eq!(store.watch_unsaved(now + Duration::from_millis(1200)), None, "once");
    let_go(&path, &held);
    // Any change takes the unsaved one along.
    store.save_settings().unwrap();
    assert_eq!(names(&open(dir.path())), ["示例坏人", "路过的捣蛋鬼"]);
}

#[test]
fn what_is_not_saved_is_tried_a_last_time_as_the_app_closes() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = seeded(dir.path());
    let path = store.blacklist_path();
    let held = hold(&path);
    store.add("路过的捣蛋鬼", "", &[]).unwrap();
    let began = Instant::now();
    assert!(store.save_before_exit().is_some_and(|line| line.contains("blacklist.json")));
    assert!(began.elapsed() < Duration::from_secs(3), "closing does not hang");
    let_go(&path, &held);
    assert_eq!(store.save_before_exit(), None);
    assert_eq!(names(&open(dir.path())), ["示例坏人", "路过的捣蛋鬼"]);
}

#[test]
fn a_guest_moved_to_the_list_is_always_on_one_of_them_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = seeded(dir.path());
    let path = store.blacklist_path();
    let held = hold(&path);
    store.add("心动小鹿", "", &[]).unwrap();
    store.move_like_out(0).unwrap();
    assert!(store.likes.is_empty());
    // Read as text: opening the folder would move the held file aside.
    let likes = || fs::read_to_string(dir.path().join("likes.json")).unwrap();
    assert!(likes().contains("心动小鹿"), "the 黑名单 does not hold the name yet: 嘉宾 still does");
    let_go(&path, &held);
    assert_eq!(store.save_before_exit(), None);
    let after = open(dir.path());
    assert_eq!((names(&after), after.likes.len()), (vec!["示例坏人", "心动小鹿"], 0));
}

#[test]
fn a_reset_that_cannot_write_a_file_puts_everything_back() {
    for file in ["blacklist.json", "likes.json", "settings.json", "history.json"] {
        let dir = tempfile::tempdir().unwrap();
        let mut store = seeded(dir.path());
        store.settings.player_name = "测试主播".into();
        store.save_settings().unwrap();
        store.save_scans();
        fs::create_dir_all(store.sound_dir()).unwrap();
        fs::write(store.sound_dir().join("stars-1.wav"), "wav").unwrap();
        let path = dir.path().join(file);
        let held = hold(&path);
        assert!(store.reset().is_err(), "{file}");
        assert_eq!((names(&store), store.likes.len(), store.settings.player_name.as_str()), (vec!["示例坏人"], 1, "测试主播"), "{file}");
        assert!(store.sound_dir().join("stars-1.wav").exists());
        let_go(&path, &held);
        let after = open(dir.path());
        assert_eq!((names(&after), after.likes.len(), after.settings.player_name.as_str()), (vec!["示例坏人"], 1, "测试主播"), "{file}");
    }
}

#[test]
fn a_reset_clears_a_file_that_was_held_at_start_too() {
    let dir = tempfile::tempdir().unwrap();
    drop(seeded(dir.path()));
    let path = dir.path().join("blacklist.json");
    let held = hold(&path);
    // It cannot be moved aside either: the name it would get is taken.
    let clock = Clock { fixed: Some("2026-12-02T09:30:05+08:00".parse().unwrap()) };
    fs::create_dir_all(dir.path().join("blacklist.unreadable-20261202-093005.json/taken")).unwrap();
    let mut store = Store::open(Some(dir.path().to_path_buf()), clock);
    assert!(store.load_warning.contains("黑名单文件读不了"));
    let_go(&path, &held);
    store.save_entries().unwrap();
    assert_eq!(fs::read(&path).unwrap(), held, "not saved over by an ordinary change");
    store.reset().unwrap();
    let after = open(dir.path());
    assert!(after.entries.is_empty() && after.likes.is_empty());
}

#[test]
fn a_reset_deletes_the_unreadable_files_set_aside_and_keeps_the_backups() {
    let dir = tempfile::tempdir().unwrap();
    drop(seeded(dir.path()));
    fs::write(dir.path().join("blacklist.json"), "{ 示例坏人").unwrap();
    let mut store = open(dir.path());
    let aside = || fs::read_dir(dir.path()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("unreadable")).count();
    assert_eq!(aside(), 1);
    fs::create_dir_all(dir.path().join("backups")).unwrap();
    fs::write(dir.path().join("backups/blacklist-2026-11-01.json"), "{}").unwrap();
    store.reset().unwrap();
    assert_eq!(aside(), 0);
    assert!(dir.path().join("backups/blacklist-2026-11-01.json").exists());
}

#[test]
fn a_daily_backup_cut_off_halfway_does_not_stand_for_the_day() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = seeded(dir.path());
    let backups = dir.path().join("backups");
    let days = || fs::read_dir(&backups).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("blacklist-")).count();
    let _ = fs::remove_dir_all(&backups);
    // The copy cannot be written: nothing is under the day's name, and the next change makes it.
    fs::create_dir_all(backups.join("blacklist.part")).unwrap();
    store.add("路过的捣蛋鬼", "", &[]).unwrap();
    assert_eq!(days(), 0);
    fs::remove_dir(backups.join("blacklist.part")).unwrap();
    store.add("夜猫子", "", &[]).unwrap();
    assert_eq!(days(), 1);
}
