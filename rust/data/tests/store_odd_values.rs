//! Files edited by hand: one odd value gets its default and the rest is read; only a file that is no list at all is set
//! aside, whole.

use data::store::settings::{Appearance, Consent, Settings, Theme};
use data::store::sounds::Scenes;
use data::store::{Clock, Store};
use serde_json::{json, Value};
use std::path::Path;

fn open(root: &Path, file: &str, saved: &Value) -> Store {
    std::fs::write(root.join(file), serde_json::to_vec(saved).unwrap()).unwrap();
    Store::open(Some(root.to_path_buf()), Clock::default())
}

#[test]
fn a_name_typed_as_a_number_is_kept_and_odd_fields_cost_nothing_else() {
    let work = tempfile::tempdir().unwrap();
    let store = open(work.path(), "blacklist.json", &json!({"entries": [
        {"name": 12345, "reason": 7, "tags": ["场外", null, 8, ["x"]], "added_at": null},
        {"name": "示例坏人", "reason": null, "note": "开局就走", "tags": "炸房"},
        {"name": null},
        {"reason": "没有名字"},
    ]}));
    assert_eq!(store.load_warning, "");
    let read: Vec<_> = store.entries.iter().map(|e| (e.name.as_str(), e.reason.as_str(), e.tags.join("、"), e.added_at.as_str())).collect();
    assert_eq!(read, [("12345", "7", "场外、8".into(), ""), ("示例坏人", "开局就走", String::new(), "")]);
}

#[test]
fn a_guest_with_odd_scenes_is_kept() {
    let work = tempfile::tempdir().unwrap();
    let store = open(work.path(), "likes.json", &json!({
        "likes": [
            {"name": "心动小鹿", "scenes": ["ice", 3, "ice", " champagne "], "random": false},
            {"name": "心动星星", "scenes": "ice"},
            {"name": "示例嘉宾", "theme": 4},
        ],
        "combos": [{"names": ["心动小鹿", null, "。。", "心动星星"], "scenes": ["lace"]}, {"names": "ab"}, {}],
        "me": 5,
    }));
    assert_eq!(store.load_warning, "");
    let scenes: Vec<_> = store.likes.iter().map(|like| like.scenes.clone()).collect();
    assert_eq!(scenes, [Scenes::of(&["ice".into(), "3".into(), "angel".into()], false), Scenes::any(), Scenes::any()]);
    assert_eq!(store.combos.iter().map(|c| c.names.clone()).collect::<Vec<_>>(), [["心动小鹿", "心动星星"]]);
    assert_eq!(store.me, Scenes::default());
}

#[test]
fn a_setting_that_is_odd_is_the_default_and_the_others_are_read() {
    let work = tempfile::tempdir().unwrap();
    let store = open(work.path(), "settings.json", &json!({
        "hotkey": ["Alt"], "auto_capture": "yes", "panel_pos": [1], "window_size": [0, 700], "theme": "彩虹", "appearance": 3,
        "custom_tags": 5, "hidden_tags": {"a": 1}, "column_order": [0, 0, 1, "x"], "column_widths": [100, 150, 300],
        "sound_muted": 1, "scene_sounds": {"ice": 4, "stars": {"volume": 33}, "lace": {"volume": "loud"}},
        "effect_hotkey": null, "stream_mode": 7, "consented": ["full", 9, "x"], "close_to_tray": false, "player_name": 777,
    }));
    assert_eq!(store.load_warning, "");
    let (read, default) = (&store.settings, Settings::default());
    assert_eq!((&read.hotkey, &read.effect_hotkey, read.auto_capture), (&default.hotkey, &default.effect_hotkey, false));
    assert_eq!((read.panel_pos, read.window_size, read.theme, read.appearance), (None, None, Theme::Blue, Appearance::Light));
    assert_eq!((&read.column_order, &read.column_widths), (&default.column_order, &default.column_widths));
    assert_eq!((read.sound_muted, read.stream_mode, read.close_to_tray), (false, false, false));
    assert_eq!((read.consented.as_slice(), read.player_name.as_str()), ([Consent::Full].as_slice(), "777"));
    assert_eq!(read.scene_sounds.iter().map(|(key, sound)| (key.as_str(), sound.volume)).collect::<Vec<_>>(), [("stars", 35)]);
}

#[test]
fn a_record_with_an_odd_seat_is_kept() {
    let work = tempfile::tempdir().unwrap();
    let store = open(work.path(), "history.json", &json!({"scans": [
        {"at": "2026-11-17T20:00:00+08:00", "elapsed": "fast", "names": [{"seat": 1, "name": "心动小鹿"}, {"seat": "two", "name": 7, "unclear": 0}]},
        {"names": []},
    ]}));
    assert_eq!(store.load_warning, "");
    let first = &store.scans[0];
    assert_eq!((first.elapsed, first.names[1].seat, first.names[1].name.as_str(), first.names[1].unclear), (None, 0, "7", false));
}

#[test]
fn a_file_that_is_no_list_is_set_aside_whole() {
    let odd = [json!([]), json!("示例坏人"), json!({"entries": 3}), json!({"entries": ["示例坏人"]}), json!({"entries": [["示例坏人"]]})];
    for saved in odd {
        let work = tempfile::tempdir().unwrap();
        let store = open(work.path(), "blacklist.json", &saved);
        assert_eq!(store.load_warning, "黑名单文件坏了，已备份", "{saved}");
        assert!(store.entries.is_empty());
        let kept = std::fs::read_dir(work.path()).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).find(|n| n.contains("unreadable"));
        assert_eq!(std::fs::read(work.path().join(kept.unwrap())).unwrap(), serde_json::to_vec(&saved).unwrap());
    }
}

/// A misspelt top key (edited by hand, or one damaged byte) opened as an empty list with no word, and the next change saved
/// the emptiness over it.
#[test]
fn a_list_file_without_its_list_is_set_aside_and_said() {
    for (file, saved, says) in [
        ("blacklist.json", json!({"entris": [{"name": "示例坏人"}]}), "黑名单文件坏了，已备份"),
        ("likes.json", json!({"likez": [{"name": "心动小鹿"}], "combos": [], "me": {}}), "嘉宾文件坏了，已备份"),
        ("history.json", json!({"scan": [{"at": "", "names": []}]}), "记录文件坏了，已备份"),
    ] {
        let work = tempfile::tempdir().unwrap();
        let mut store = open(work.path(), file, &saved);
        assert_eq!(store.load_warning, says, "{file}");
        store.add("新来的路人", "", &[]).unwrap();
        store.add_like("心动星星", "", "", &Scenes::default()).unwrap();
        let aside = std::fs::read_dir(work.path()).unwrap().flatten().find(|e| e.file_name().to_string_lossy().contains(".unreadable-"));
        assert_eq!(std::fs::read(aside.expect(file).path()).unwrap(), serde_json::to_vec(&saved).unwrap(), "{file}");
        // A file with nothing in it at all holds nothing to lose.
        let work = tempfile::tempdir().unwrap();
        assert_eq!(open(work.path(), file, &json!({})).load_warning, "", "{file}");
    }
}
