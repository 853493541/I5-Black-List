//! 设置 › 游戏词: the player's own game words, kept out of the 标签 import suggests as GAME_WORDS are, and saved in
//! settings.json only when there are some.

use data::import::{add_game_word, read_game_words, remove_game_word, suggest_tags, suggest_tags_with, Record, MAX_WORDS};
use data::store::settings::Theme;
use data::store::{Clock, Store};
use serde_json::{json, Value};

fn records(reasons: &[&str]) -> Vec<Record> {
    reasons.iter().enumerate().map(|(i, r)| (format!("示例坏人{i}"), Vec::new(), r.to_string(), -1)).collect()
}

fn tags(found: &[data::import::TagSuggestion]) -> Vec<String> {
    found.iter().map(|f| f.tag.clone()).collect()
}

fn catalog() -> Vec<String> {
    data::import::default_catalog()
}

#[test]
fn a_word_is_added_once_and_said_why_not_otherwise() {
    let mut words = Vec::new();
    assert_eq!(add_game_word(&mut words, " 刷 分狗 "), Ok("刷分狗".to_string()), "spaces taken out");
    assert_eq!(add_game_word(&mut words, "MVP"), Ok("MVP".to_string()), "letters kept as typed");
    assert_eq!(add_game_word(&mut words, "mvp"), Err("已经加过了"), "the same in other letters");
    assert_eq!(add_game_word(&mut words, "刷分狗"), Err("已经加过了"));
    assert_eq!(add_game_word(&mut words, "   "), Err(""), "nothing typed says nothing");
    assert_eq!(add_game_word(&mut words, "刀"), Err("至少两个字"));
    assert_eq!(add_game_word(&mut words, "一二三四五六七八九"), Err("最多 8 个字"));
    assert_eq!(add_game_word(&mut words, "银行家"), Err("自带的游戏词里已经有了"));
    assert_eq!(add_game_word(&mut words, "银行"), Err("自带的游戏词里已经有了"), "a piece of a built-in one is kept out already");
    assert_eq!(words, ["刷分狗", "MVP"]);
    assert!(remove_game_word(&mut words, "MVP"));
    assert!(!remove_game_word(&mut words, "MVP"));
    assert_eq!(words, ["刷分狗"]);
    let mut full: Vec<String> = (0..MAX_WORDS).map(|i| format!("词{i:02}")).collect();
    assert_eq!(add_game_word(&mut full, "刷分狗"), Err("最多加 60 个"));
}

#[test]
fn the_players_words_and_their_pieces_are_not_suggested() {
    let rows = records(&["又是刷分狗", "刷分狗一个", "MVP狂魔乱抢", "mvp狂魔"]);
    let before = tags(&suggest_tags(&rows, &catalog()));
    assert!(before.contains(&"刷分狗".to_string()) && before.contains(&"mvp".to_string()), "{before:?}");
    assert_eq!(tags(&suggest_tags_with(&rows, &catalog(), &[])), before, "no words of the player's: as before");
    let own = vec!["刷分狗".to_string(), "MVP".to_string()];
    let after = tags(&suggest_tags_with(&rows, &catalog(), &own));
    for gone in ["刷分狗", "刷分", "分狗", "mvp"] {
        assert!(!after.iter().any(|t| t == gone), "{gone} still offered: {after:?}");
    }
    assert!(after.contains(&"狂魔".to_string()), "the rest is still offered: {after:?}");
}

#[test]
fn a_game_word_the_player_made_a_tag_is_still_offered() {
    let rows = records(&["又是刷分狗", "刷分狗一个"]);
    let mut with_tag = catalog();
    with_tag.push("刷分狗".to_string());
    let found = suggest_tags_with(&rows, &with_tag, &["刷分狗".to_string()]);
    assert!(found.iter().any(|f| f.tag == "刷分狗" && f.existing), "{:?}", tags(&found));
}

fn open(root: &std::path::Path) -> Store {
    Store::open(Some(root.to_path_buf()), Clock::default())
}

#[test]
fn the_words_are_saved_last_and_only_when_there_are_some() {
    let work = tempfile::tempdir().unwrap();
    let mut store = open(work.path());
    store.save_settings().unwrap();
    let plain = std::fs::read_to_string(store.settings_path()).unwrap();
    assert!(!plain.contains("game_words"), "no words: the file is v1.0.1's");
    store.set_game_words(vec!["刷分狗".into(), "MVP".into()]).unwrap();
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(store.settings_path()).unwrap()).unwrap();
    let keys: Vec<&String> = saved.as_object().unwrap().keys().collect();
    assert_eq!(keys.last().map(|k| k.as_str()), Some("game_words"));
    assert_eq!(saved["game_words"], json!(["刷分狗", "MVP"]));
    // Kept across a restart, and across an update: the words live in settings.json, which an update leaves alone.
    assert_eq!(open(work.path()).settings.game_words, ["刷分狗", "MVP"]);
    store.set_game_words(Vec::new()).unwrap();
    assert_eq!(std::fs::read_to_string(store.settings_path()).unwrap(), plain, "all taken out: v1.0.1's file again");
}

#[test]
fn a_v101_settings_file_opens_with_no_words_and_keeps_everything_else() {
    let work = tempfile::tempdir().unwrap();
    let v1 = json!({"hotkey": "Alt+F11", "theme": "紫色", "custom_tags": ["不尊重底牌还骂人"], "welcomed": true});
    std::fs::write(work.path().join("settings.json"), serde_json::to_vec_pretty(&v1).unwrap()).unwrap();
    let mut store = open(work.path());
    assert_eq!(store.load_warning, "");
    assert!(store.settings.game_words.is_empty());
    store.set_game_words(vec!["刷分狗".into()]).unwrap();
    let again = open(work.path());
    assert_eq!((again.settings.hotkey.as_str(), again.settings.theme), ("Alt+F11", Theme::Purple));
    assert_eq!(again.settings.custom_tags, ["不尊重底牌还骂人"]);
    assert_eq!(again.settings.game_words, ["刷分狗"]);
}

#[test]
fn odd_words_in_the_file_are_left_out_not_failed() {
    assert_eq!(read_game_words(["刷分狗", "刷分狗", "a", " MVP ", "银行家"]), ["刷分狗", "MVP"]);
    for odd in [json!("刷分狗"), json!(7), json!([1, null, "刷分狗", ["x"]])] {
        let work = tempfile::tempdir().unwrap();
        std::fs::write(work.path().join("settings.json"), serde_json::to_vec(&json!({"theme": "绿色", "game_words": odd})).unwrap()).unwrap();
        let store = open(work.path());
        assert_eq!(store.load_warning, "", "{odd}");
        assert_eq!(store.settings.theme, Theme::Green, "{odd}: the rest is read");
        let want: Vec<String> = if odd.is_array() { vec!["刷分狗".into()] } else { Vec::new() };
        assert_eq!(store.settings.game_words, want, "{odd}");
    }
}

#[test]
fn reset_drops_the_words() {
    let work = tempfile::tempdir().unwrap();
    let mut store = open(work.path());
    store.set_game_words(vec!["刷分狗".into()]).unwrap();
    store.reset().unwrap();
    assert!(open(work.path()).settings.game_words.is_empty());
}
