//! A player upgrading from v1.0.1 keeps everything: a data folder as v1.0.1 left it (tools/ui_shots.py's made-up
//! seed, old daily backups, the player's own sound) opens with every list entry and setting, saves back without
//! losing any, and a broken or half-written file is handled as storage.py handles it, the lists kept. The pre-2.0
//! copy is made once, byte for byte, and nothing prunes or clears it. An update never reaches the data folder.

use chrono::{DateTime, NaiveDate};
use data::store::settings::Theme;
use data::store::{pre2, Clock, Store};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;

fn clock() -> Clock {
    Clock { fixed: Some(DateTime::parse_from_rfc3339("2026-12-02T09:30:05+08:00").unwrap()) }
}

fn write_json(path: &Path, value: &Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Two spaces a level, as v1.0.1 saves.
    fs::write(path, serde_json::to_string_pretty(value).unwrap()).unwrap();
}

/// A WAV of silence, as sound_import.save_clip leaves one in custom_sounds.
fn wav(path: &Path, seconds: u32) {
    let rate = 8000u32;
    let data = rate * seconds * 2;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.resize(out.len() + data as usize, 0);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::File::create(path).unwrap().write_all(&out).unwrap();
}

/// The folder ui_shots._seed makes at v1.0.1 (its made-up names), with five days of old backups of each list.
fn v1_folder(root: &Path) {
    let entries = json!({"entries": [
        {"name": "示例坏人", "reason": "开局就退，三把了", "tags": ["炸房"], "added_at": "2026-11-01T10:00:00+00:00"},
        {"name": "路过的捣蛋鬼", "reason": "场外报点，还在频道里骂人", "tags": ["场外", "挂机"], "added_at": "2026-11-02T10:00:00+00:00"},
        {"name": "夜猫子", "reason": "约好的车不来", "tags": [], "added_at": "2026-11-03T10:00:00+00:00"},
    ]});
    let likes = json!({
        "likes": [
            {"name": "心动小鹿", "nickname": "小鹿", "reason": "声音好听", "added_at": "2026-11-04T10:00:00+00:00",
             "scenes": ["fluffy", "stars"], "random": true, "no_scene": false},
            {"name": "心动星星", "nickname": "", "reason": "", "added_at": "2026-11-05T10:00:00+00:00",
             "scenes": [], "random": true, "no_scene": false},
        ],
        "combos": [{"names": ["心动小鹿", "心动星星"], "scenes": ["angel"], "random": false, "no_scene": false}],
        "me": {"scenes": ["lace"], "random": false, "no_scene": false},
    });
    let seats: Vec<Value> = ["示例坏人", "心动小鹿", "心动星星"]
        .iter()
        .enumerate()
        .map(|(i, n)| json!({"seat": i + 1, "name": n, "unclear": false}))
        .collect();
    let history = json!({"scans": [{"at": "2026-11-18T20:30:00+08:00", "elapsed": 0.31, "names": seats}]});
    let song = json!({"file": "fluffy-1.wav", "name": "心动音乐.mp3", "start": 0.0, "length": 4.0});
    let settings = json!({
        "hotkey": "Alt+F11", "auto_capture": false, "auto_resume": false, "save_debug_frames": false,
        "panel_pos": [40, 60], "window_size": [900, 560], "window_geometry": "AdnQywADAAA=", "theme": "紫色",
        "appearance": "light", "player_name": "测试主播", "custom_tags": ["不尊重底牌还骂人"], "hidden_tags": [],
        "column_order": [0, 1, 2, 3], "column_widths": [200, 176, 340, 120], "names_hidden": false, "env_checked": "v1.0.1",
        "welcomed": true, "close_to_tray": false, "safe_mode": false, "sound_muted": false,
        "scene_sounds": {"fluffy": {"volume": 80, "file": "fluffy-1.wav", "name": "心动音乐.mp3", "start": 0.0, "length": 4.0,
                                    "songs": [song], "chosen": "fluffy-1.wav"}},
        "scene_songs": true, "quick_scene": "angel", "effect_hotkey": "Alt+F12", "stream_mode": "", "consented": ["full"],
        "disclaimer_accepted": true, "stream_guided": true,
    });
    write_json(&root.join("blacklist.json"), &entries);
    write_json(&root.join("likes.json"), &likes);
    write_json(&root.join("history.json"), &history);
    write_json(&root.join("settings.json"), &settings);
    wav(&root.join("custom_sounds/fluffy-1.wav"), 4);
    for day in 1..=5 {
        write_json(&root.join(format!("backups/blacklist-2026-11-0{day}.json")), &json!({"entries": [{"name": format!("示例坏人{day}")}]}));
        write_json(&root.join(format!("backups/likes-2026-11-0{day}.json")), &json!({"likes": [{"name": format!("心动小鹿{day}")}]}));
    }
}

/// Every file under root by its path inside it, with its bytes.
fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.insert(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), fs::read(&path).unwrap());
            }
        }
    }
    out
}

fn backups(root: &Path) -> BTreeMap<String, Vec<u8>> {
    files(root).into_iter().filter(|(rel, _)| rel.starts_with("backups/") && !rel.starts_with("backups/pre-2.0")).collect()
}

fn names<T>(items: &[T], name: impl Fn(&T) -> String) -> Vec<String> {
    items.iter().map(name).collect()
}

fn assert_seeded(store: &Store) {
    assert_eq!(names(&store.entries, |e| e.name.clone()), ["示例坏人", "路过的捣蛋鬼", "夜猫子"]);
    // In the catalog's order, as the store puts them at open.
    assert_eq!(store.entries[1].tags, ["挂机", "场外"]);
    assert_eq!(store.entries[0].reason, "开局就退，三把了");
    assert_eq!(names(&store.likes, |l| l.name.clone()), ["心动小鹿", "心动星星"]);
    assert_eq!((store.likes[0].nickname.as_str(), store.likes[0].scenes.keys.clone(), store.likes[0].scenes.random), ("小鹿", vec!["fluffy".to_string(), "stars".to_string()], true));
    assert_eq!(store.combos.len(), 1);
    assert_eq!((store.combos[0].names.clone(), store.combos[0].scenes.keys.clone()), (vec!["心动小鹿".to_string(), "心动星星".to_string()], vec!["angel".to_string()]));
    assert_eq!(store.me.keys, ["lace"]);
    assert_eq!(store.scans.len(), 1);
    assert_eq!(store.scans[0].names.len(), 3);
}

fn assert_lists_kept(store: &Store) {
    assert_seeded(store);
}

#[test]
fn a_v101_folder_opens_whole_and_saves_back_without_losing_anything() {
    let work = tempfile::tempdir().unwrap();
    v1_folder(work.path());
    let before = files(work.path());
    let store = Store::open(Some(work.path().to_path_buf()), clock());
    assert_eq!(store.load_warning, "");
    assert_seeded(&store);
    let saved = serde_json::to_value(&store.settings).unwrap();
    let original: Value = serde_json::from_slice(&before["settings.json"]).unwrap();
    for (key, value) in original.as_object().unwrap() {
        assert_eq!(saved.get(key), Some(value), "setting {key}");
    }
    store.save_entries().unwrap();
    store.save_likes().unwrap();
    store.save_settings().unwrap();
    assert!(store.save_scans());
    let after = files(work.path());
    for rel in before.keys() {
        assert!(after.contains_key(rel), "{rel} was deleted");
    }
    for (rel, bytes) in &before {
        if rel.starts_with("backups/") || rel.starts_with("custom_sounds/") {
            assert_eq!(&after[rel], bytes, "{rel} changed");
        }
    }
    let again = Store::open(Some(work.path().to_path_buf()), clock());
    assert_seeded(&again);
    assert_eq!(serde_json::to_value(&again.settings).unwrap(), saved);
    // Today's copy is the list as v1.0.1 left it.
    assert_eq!(after["backups/blacklist-2026-12-02.json"], before["blacklist.json"]);
}

#[test]
fn a_bom_as_notepad_saves_it_reads_the_same() {
    let work = tempfile::tempdir().unwrap();
    v1_folder(work.path());
    for name in ["blacklist.json", "likes.json", "settings.json"] {
        let path = work.path().join(name);
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, [b"\xef\xbb\xbf".as_slice(), &bytes].concat()).unwrap();
    }
    let store = Store::open(Some(work.path().to_path_buf()), clock());
    assert_eq!(store.load_warning, "");
    assert_seeded(&store);
    assert_eq!(store.settings.player_name, "测试主播");
}

/// There is no backup of settings.json: a broken one is set aside whole and the settings start over, the lists,
/// the player's sound and every backup kept.
#[test]
fn a_truncated_settings_file_is_kept_aside_and_the_lists_stay() {
    let work = tempfile::tempdir().unwrap();
    v1_folder(work.path());
    let path = work.path().join("settings.json");
    let whole = fs::read(&path).unwrap();
    fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    let old_backups = backups(work.path());
    let store = Store::open(Some(work.path().to_path_buf()), clock());
    assert_eq!(store.load_warning, "设置文件坏了，已备份，先用默认设置");
    assert_lists_kept(&store);
    assert_eq!(fs::read(work.path().join("settings.unreadable-20261202-093005.json")).unwrap(), &whole[..whole.len() / 2]);
    // The uploaded song is back in its 场景, listed again from the folder.
    let sounds = serde_json::to_value(&store.settings).unwrap()["scene_sounds"].clone();
    assert_eq!(sounds["fluffy"]["songs"][0]["file"], "fluffy-1.wav", "{sounds}");
    store.save_settings().unwrap();
    store.save_entries().unwrap();
    store.save_likes().unwrap();
    assert!(work.path().join("custom_sounds/fluffy-1.wav").is_file());
    let after = backups(work.path());
    for (rel, bytes) in &old_backups {
        assert_eq!(after.get(rel), Some(bytes), "{rel}");
    }
    assert_lists_kept(&Store::open(Some(work.path().to_path_buf()), clock()));
}

#[test]
fn a_half_written_settings_tmp_is_never_read() {
    let work = tempfile::tempdir().unwrap();
    v1_folder(work.path());
    fs::write(work.path().join("settings.json.tmp"), "{\"hotkey\": \"Alt+").unwrap();
    let store = Store::open(Some(work.path().to_path_buf()), clock());
    assert_eq!(store.load_warning, "");
    assert_eq!((store.settings.hotkey.as_str(), store.settings.theme), ("Alt+F11", Theme::Purple));
    assert_seeded(&store);
}

#[test]
fn a_truncated_list_is_kept_aside_and_its_backups_stay() {
    let work = tempfile::tempdir().unwrap();
    v1_folder(work.path());
    let path = work.path().join("blacklist.json");
    let whole = fs::read(&path).unwrap();
    fs::write(&path, &whole[..20]).unwrap();
    let old_backups = backups(work.path());
    let mut store = Store::open(Some(work.path().to_path_buf()), clock());
    assert_eq!(store.load_warning, "黑名单文件坏了，已备份，先用空名单");
    assert!(store.entries.is_empty());
    assert_eq!(store.likes.len(), 2);
    assert!(work.path().join("blacklist.unreadable-20261202-093005.json").is_file());
    store.add("心动星星的朋友", "", &[]).unwrap();
    let after = backups(work.path());
    for (rel, bytes) in &old_backups {
        assert_eq!(after.get(rel), Some(bytes), "{rel}");
    }
}

/// 清空数据 drops the lists and settings, never backups/: the old copies, today's copy of the lists as they were, and
/// the pre-2.0 copy all stay.
#[test]
fn clearing_the_data_keeps_every_backup_and_the_pre_2_copy() {
    let work = tempfile::tempdir().unwrap();
    v1_folder(work.path());
    let blacklist = fs::read(work.path().join("blacklist.json")).unwrap();
    assert!(matches!(pre2::keep(work.path(), clock().naive()), pre2::Kept::Copied(..)));
    let kept = files(work.path());
    let mut store = Store::open(Some(work.path().to_path_buf()), clock());
    store.reset().unwrap();
    assert!(store.entries.is_empty() && store.likes.is_empty());
    let after = files(work.path());
    for (rel, bytes) in kept.iter().filter(|(rel, _)| rel.starts_with("backups/")) {
        assert_eq!(after.get(rel), Some(bytes), "{rel}");
    }
    assert_eq!(after["backups/blacklist-2026-12-02.json"], blacklist);
}

#[test]
fn the_pre_2_copy_is_the_whole_folder_once() {
    let work = tempfile::tempdir().unwrap();
    v1_folder(work.path());
    fs::write(work.path().join("settings.json.tmp"), "half").unwrap();
    fs::create_dir_all(work.path().join("logs")).unwrap();
    fs::write(work.path().join("logs/app.log"), "v1.0.1's log").unwrap();
    fs::create_dir_all(work.path().join("updates")).unwrap();
    fs::write(work.path().join("updates/BlackListDetect-v2.0.0-update.zip"), "zip").unwrap();
    let before = files(work.path());
    let kept = pre2::keep(work.path(), clock().naive());
    let copy = work.path().join("backups/pre-2.0-2026-12-02");
    assert_eq!(kept, pre2::Kept::Copied(copy.clone(), before.len() - 1));
    let copied = files(&copy);
    let wanted: BTreeMap<String, Vec<u8>> = before.iter().filter(|(rel, _)| !rel.starts_with("updates/")).map(|(r, b)| (r.clone(), b.clone())).collect();
    assert_eq!(copied, wanted);
    assert_eq!(fs::read_to_string(work.path().join("backups/pre-2.0.txt")).unwrap(), "pre-2.0-2026-12-02");
    // Never again, and the copy is not copied into itself.
    let later = Clock { fixed: Some(DateTime::parse_from_rfc3339("2026-12-03T09:30:05+08:00").unwrap()) };
    assert_eq!(pre2::keep(work.path(), later.naive()), pre2::Kept::Done);
    assert_eq!(fs::read_dir(work.path().join("backups")).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("pre-2.0-")).count(), 1);
    // A week and more of daily copies never prune it.
    let mut store = Store::open(Some(work.path().to_path_buf()), clock());
    for day in 3..=12 {
        let at = NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(9, 0, 0).unwrap();
        store.clock = Clock { fixed: Some(DateTime::from_naive_utc_and_offset(at, chrono::FixedOffset::east_opt(0).unwrap())) };
        store.add(&format!("示例坏人{day}"), "", &[]).unwrap();
    }
    assert_eq!(files(&copy), wanted);
}

#[test]
fn a_new_folder_has_nothing_to_copy_and_is_never_taken_for_1x() {
    let work = tempfile::tempdir().unwrap();
    assert_eq!(pre2::keep(work.path(), clock().naive()), pre2::Kept::Nothing);
    write_json(&work.path().join("blacklist.json"), &json!({"entries": []}));
    assert_eq!(pre2::keep(work.path(), clock().naive()), pre2::Kept::Done);
}

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// An update zip whose entries also try to reach the data folder's files.
fn hostile_zip(path: &Path) {
    let mut bundle = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        ("BlackListDetect/blacklist_detect/__init__.py", "marker"),
        ("BlackListDetect/runtime/模仿者小工具.exe", "rust app"),
        ("BlackListDetect/settings.json", "{}"),
        ("BlackListDetect/backups/blacklist-2026-11-01.json", "{}"),
        ("BlackListDetect/custom_sounds/fluffy-1.wav", "x"),
        ("BlackListDetect/../blacklist.json", "{}"),
        ("BlackListDetect/blacklist_detect/../../likes.json", "{}"),
        ("BlackListDetect/C:/likes.json", "{}"),
        ("history.json", "{}"),
    ] {
        bundle.start_file(name, options).unwrap();
        bundle.write_all(data.as_bytes()).unwrap();
    }
    bundle.finish().unwrap();
}

/// The worst place a player could unzip the release: into the data folder itself. Staging an update, a failed one, and
/// the sweep after a good start touch none of the player's files.
#[test]
fn an_update_never_touches_the_data_folder_even_when_the_release_sits_in_it() {
    use data::update::{stage, switchover};
    let work = tempfile::tempdir().unwrap();
    let root = work.path();
    v1_folder(root);
    assert!(matches!(pre2::keep(root, clock().naive()), pre2::Kept::Copied(..)));
    put(root, "模仿者小工具.exe", "launcher");
    put(root, switchover::APP_EXE, "rust app");
    put(root, switchover::MARKER, "marker");
    put(root, switchover::FILES_LIST, &[switchover::APP_EXE, switchover::MARKER, switchover::FILES_LIST].join("\n"));
    put(root, "runtime/python311.dll", "py");
    let player = |root: &Path| -> BTreeMap<String, Vec<u8>> {
        files(root)
            .into_iter()
            .filter(|(rel, _)| !["runtime/", "blacklist_detect/", "update.", "updates/"].iter().any(|p| rel.starts_with(p)))
            .collect()
    };
    let before = player(root);
    let zip = root.join("updates/BlackListDetect-v2.0.1-update.zip");
    fs::create_dir_all(zip.parent().unwrap()).unwrap();
    hostile_zip(&zip);
    let staged = stage::stage(&zip, root, "v2.0.1").unwrap();
    let unpacked: Vec<String> = files(&staged).into_keys().collect();
    assert_eq!(unpacked, [".version", "blacklist_detect/__init__.py", "runtime/模仿者小工具.exe"]);
    assert_eq!(player(root), before);
    // A broken zip: nothing staged, nothing of the player's touched.
    fs::write(&zip, b"PK broken").unwrap();
    assert!(stage::stage(&zip, root, "v2.0.1").is_err());
    assert!(!root.join(stage::STAGED).exists() && !root.join(stage::PARTIAL).exists());
    assert_eq!(player(root), before);
    // The sweep after a good start: the Python runtime goes, the player's files stay.
    let cleaned = switchover::after_good_start(root, "v2.0.0");
    assert_eq!(cleaned.files, 1);
    assert!(!root.join("runtime/python311.dll").exists());
    assert_eq!(player(root), before);
    assert_lists_kept(&Store::open(Some(root.to_path_buf()), clock()));
}

#[test]
fn a_copy_that_fails_leaves_nothing_half_made_and_tries_again() {
    let work = tempfile::tempdir().unwrap();
    v1_folder(work.path());
    // A file where the copy's folder would go: the copy cannot be made.
    let blocked = work.path().join("backups/pre-2.0-2026-12-02.part");
    fs::remove_dir_all(work.path().join("backups")).unwrap();
    fs::write(work.path().join("backups"), "not a folder").unwrap();
    let before = files(work.path());
    assert!(matches!(pre2::keep(work.path(), clock().naive()), pre2::Kept::Failed(_)));
    assert_eq!(files(work.path()), before, "nothing changed");
    assert!(!blocked.exists());
    fs::remove_file(work.path().join("backups")).unwrap();
    assert!(matches!(pre2::keep(work.path(), clock().naive()), pre2::Kept::Copied(..)));
}
