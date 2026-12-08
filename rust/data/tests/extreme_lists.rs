//! The extreme 批量导入 pastes (tools/extreme_lists.py: 2,000 names, very long notes, odd text, in the friend's
//! 名字（原因） way) give in 2.0 exactly what the released v1.0.1 gave (tools/rust_golden_extreme.py): every row, the
//! 标签 offered, what 导入 added and merged, and the whole list after the three. The list 2.0 saved reads back the same.

use chrono::DateTime;
use data::import::{plan_import, suggest_tags_with, with_tags, Entry, Record};
use data::store::{Clock, Store};
use serde_json::{json, Value};
use std::path::Path;

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap()
}

fn paste(name: &str) -> String {
    let bytes = std::fs::read(repo().join("tests/fixtures/extreme").join(name)).unwrap();
    String::from_utf8(bytes).unwrap().trim_start_matches('\u{feff}').to_string()
}

fn listed(store: &Store) -> Value {
    Value::from(store.entries.iter().map(|e| json!([e.name, e.reason, e.tags])).collect::<Vec<_>>())
}

#[test]
fn extreme_pastes_import_as_v1_0_1_did() {
    let golden: Value =
        serde_json::from_str(&std::fs::read_to_string(repo().join("rust/data/tests/golden/import/extreme.json")).unwrap()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock { fixed: Some(DateTime::parse_from_rfc3339("2026-12-07T12:00:00+00:00").unwrap()) };
    let mut store = Store::open(Some(dir.path().to_path_buf()), clock);
    for want in golden["files"].as_array().unwrap() {
        let file = want["file"].as_str().unwrap();
        let text = paste(file);
        let entries: Vec<Entry> = store
            .entries
            .iter()
            .map(|e| Entry::new(&e.name, &e.reason, &e.tags.iter().map(String::as_str).collect::<Vec<_>>()))
            .collect();
        let elsewhere: Vec<Entry> = store.likes.iter().map(|like| Entry::new(&like.name, "", &[])).collect();
        let catalog = store.tag_catalog();
        let rows = plan_import(&text, &entries, &catalog, &elsewhere);
        let got: Vec<Value> = rows
            .iter()
            .map(|r| json!([r.name, r.tags, r.reason, r.status.key(), r.target, r.checked]))
            .collect();
        let want_rows = want["rows"].as_array().unwrap();
        assert_eq!(got.len(), want_rows.len(), "{file}: rows");
        for (index, (g, w)) in got.iter().zip(want_rows).enumerate() {
            assert_eq!(g, w, "{file}: row {index}");
        }
        let chosen: Vec<Record> =
            rows.iter().filter(|r| r.checked).map(|r| (r.name.clone(), r.tags.clone(), r.reason.clone(), r.target)).collect();
        let offered = suggest_tags_with(&chosen, &catalog, &store.settings.game_words);
        let got_offered: Vec<Value> = offered.iter().map(|f| json!([f.tag, f.existing, f.rows])).collect();
        assert_eq!(Value::from(got_offered), want["offered"], "{file}: 标签 offered");
        let chosen = with_tags(&chosen, &offered);
        let records: Vec<(String, Vec<String>, String, Option<usize>)> =
            chosen.into_iter().map(|(n, t, r, target)| (n, t, r, usize::try_from(target).ok())).collect();
        let (added, merged) = store.import_rows(&records).unwrap();
        assert_eq!((added as u64, merged as u64), (want["added"].as_u64().unwrap(), want["merged"].as_u64().unwrap()), "{file}");
    }
    assert_eq!(listed(&store), golden["entries"], "the list after the three pastes");
    assert_eq!(Value::from(store.settings.custom_tags.clone()), golden["custom_tags"], "own 标签");
    let again = Store::open(Some(dir.path().to_path_buf()), clock);
    assert!(again.load_warning.is_empty(), "{}", again.load_warning);
    assert_eq!(listed(&again), golden["entries"], "the list 2.0 saved, read back");
}

/// 批量导入's time on the extreme pastes, as tools/upgrade_v1_script.py's paste times v1.0.1: reading the paste (the
/// preview) and reading plus 导入, per file, on a list that grows file by file. `cargo test --release -- --ignored
/// --nocapture import_timed` prints one line per file; tools/import_speed.py runs v1.0.1's code the same way.
#[test]
#[ignore]
fn import_timed() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock { fixed: Some(DateTime::parse_from_rfc3339("2026-12-07T12:00:00+00:00").unwrap()) };
    let mut store = Store::open(Some(dir.path().to_path_buf()), clock);
    for file in ["1 two thousand names.txt", "2 very long notes.txt", "3 odd text.txt"] {
        let text = paste(file);
        let before = store.entries.len();
        let began = std::time::Instant::now();
        let entries: Vec<Entry> = store
            .entries
            .iter()
            .map(|e| Entry::new(&e.name, &e.reason, &e.tags.iter().map(String::as_str).collect::<Vec<_>>()))
            .collect();
        let elsewhere: Vec<Entry> = store.likes.iter().map(|like| Entry::new(&like.name, "", &[])).collect();
        let catalog = store.tag_catalog();
        let rows = plan_import(&text, &entries, &catalog, &elsewhere);
        let read_ms = began.elapsed().as_secs_f64() * 1000.0;
        let chosen: Vec<Record> =
            rows.iter().filter(|r| r.checked).map(|r| (r.name.clone(), r.tags.clone(), r.reason.clone(), r.target)).collect();
        let offered = suggest_tags_with(&chosen, &catalog, &store.settings.game_words);
        let chosen = with_tags(&chosen, &offered);
        let records: Vec<(String, Vec<String>, String, Option<usize>)> =
            chosen.into_iter().map(|(n, t, r, target)| (n, t, r, usize::try_from(target).ok())).collect();
        store.import_rows(&records).unwrap();
        let total_ms = began.elapsed().as_secs_f64() * 1000.0;
        println!("IMPORT {file}: rows {}, list before {before}, read {read_ms:.1} ms, read+导入 {total_ms:.1} ms", rows.len());
    }
}
