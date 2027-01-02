//! Pastes that once put a heading, a 原因 or a file's own words on the list as people, or changed a list that had it all.

use data::export::FullExport;
use data::import::{default_catalog, is_export, plan_import, Entry, ImportRow};
use data::store::share::share_text;
use data::store::{Clock, Store};

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(Some(dir.path().to_path_buf()), Clock::default());
    (dir, store)
}

fn plan(store: &Store, text: &str) -> Vec<ImportRow> {
    let listed: Vec<Entry> = store
        .entries
        .iter()
        .map(|e| Entry::new(&e.name, &e.reason, &e.tags.iter().map(String::as_str).collect::<Vec<_>>()))
        .collect();
    plan_import(text, &listed, &store.tag_catalog(), &[])
}

/// 导入 as the dialog does it: the rows left ticked.
fn import(store: &mut Store, text: &str) -> (usize, usize) {
    let rows: Vec<_> = plan(store, text)
        .into_iter()
        .filter(|r| r.checked)
        .map(|r| (r.name, r.tags, r.reason, usize::try_from(r.target).ok()))
        .collect();
    store.import_rows(&rows).unwrap()
}

/// Every person read, as 名字|原因.
fn people(text: &str) -> Vec<String> {
    plan_import(text, &[], &default_catalog(), &[]).iter().map(|r| format!("{}|{}", r.name, r.reason)).collect()
}

#[test]
fn shared_text_pasted_back_changes_nothing() {
    let (_dir, mut store) = store();
    let reasons = ["a,b", "1,000 局", "开局  就走", "开局\n就走", "开局， 就走,真的", "，先走", "一\u{1c}二", "原因：没有，真的"];
    for (at, reason) in reasons.iter().enumerate() {
        store.add(&format!("示例坏人{}", ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛"][at]), reason, &["炸房".into()]).unwrap();
    }
    let before = store.entries.clone();
    let text = share_text(&store.entries);
    let rows = plan(&store, &text);
    assert_eq!(rows.len(), reasons.len());
    assert!(rows.iter().all(|r| !r.checked && r.status.key() == "same"), "{rows:#?}");
    // Ticked by hand all the same: still nothing said twice.
    let all: Vec<_> = rows.into_iter().map(|r| (r.name, r.tags, r.reason, usize::try_from(r.target).ok())).collect();
    store.import_rows(&all).unwrap();
    assert_eq!(store.entries, before);
}

#[test]
fn a_friend_gets_the_shared_reason_as_written() {
    assert_eq!(people("#模仿者小工具 黑名单 1人\n示例坏人，炸房，原因：1,000 局, 不救"), ["示例坏人|1,000 局, 不救"]);
}

#[test]
fn two_people_who_start_like_one_entry_stay_two() {
    let (_dir, mut store) = store();
    store.add("心动小鹿", "", &[]).unwrap();
    assert_eq!(import(&mut store, "心动小鹿小王（开局就走）\n心动小鹿大王（不救人）"), (1, 1));
    let listed: Vec<_> = store.entries.iter().map(|e| (e.name.as_str(), e.reason.as_str())).collect();
    assert_eq!(listed, [("心动小鹿小王", "开局就走"), ("心动小鹿大王", "不救人")]);
}

#[test]
fn a_csv_with_headings_reads_as_rows() {
    for text in [
        "名字,原因\n示例坏人,开局就走\n心动小鹿,\"骂人,不救\"\n",
        "\u{feff}\"名字\",\"原因\"\r\n\"示例坏人\",\"开局就走\"\r\n\r\n\"心动小鹿\",\"骂人,不救\"",
        "序号,名字,原因\n1,示例坏人,开局就走\n2,心动小鹿,\"骂人,不救\"",
        "原因,名字\n开局就走,示例坏人\n\"骂人,不救\",心动小鹿",
    ] {
        assert_eq!(people(text), ["示例坏人|开局就走", "心动小鹿|骂人,不救"], "{text}");
    }
    assert_eq!(people("名字，原因\n示例坏人，开局就走\n心动小鹿"), ["示例坏人|开局就走", "心动小鹿|"]);
    assert_eq!(people("名字,原因\n示例坏人，开局就走"), ["示例坏人|开局就走"]);
    assert_eq!(people("名字,原因\n示例坏人,\"开局\n就走\"\"了\"\n心动小鹿,\"没写完"), ["示例坏人|开局就走\"了", "心动小鹿|\"没写完"]);
    let tagged = plan_import("名字,标签,原因\n示例坏人,炸房,开局就走", &[], &default_catalog(), &[]);
    assert_eq!((tagged.len(), &tagged[0].tags), (1, &vec!["炸房".to_string()]));
    // No headings: names in a line, as ever.
    assert_eq!(people("示例坏人,心动小鹿\n心动星星"), ["示例坏人|", "心动小鹿|", "心动星星|"]);
}

#[test]
fn brackets_inside_brackets_stay_in_the_reason() {
    assert_eq!(people("示例坏人（开局（两次）就走）心动小鹿(a[b(c)]d)"), ["示例坏人|开局（两次）就走", "心动小鹿|a（b（c））d"]);
    // One never closed: up to the first that closes, as ever.
    assert_eq!(people("示例坏人（开局（两次）心动小鹿（骂人）"), ["示例坏人|开局（两次", "心动小鹿|骂人"]);
}

#[test]
fn an_export_file_gives_nobody() {
    let (_dir, mut store) = store();
    store.add("示例坏人", "开局就走", &["炸房".into()]).unwrap();
    let text = FullExport::from_store(&store, "v2.0.0", "2026-12-30T12:00:00+08:00").to_json();
    assert!(is_export(&text) && is_export(&format!("\u{feff}{text}")));
    assert_eq!(plan(&store, &text), []);
    assert!(!is_export("示例坏人（开局就走）") && !is_export(&share_text(&store.entries)));
}

#[test]
fn a_reason_after_an_at_or_in_a_chat_copy_is_no_person() {
    for text in ["@示例坏人 开局就走", "1. @示例坏人 开局就走", "@示例坏人\u{2005}开局就走"] {
        assert_eq!(people(text), ["示例坏人|开局就走"], "{text}");
    }
    assert_eq!(people("@Lucky Star 开局就走"), ["LuckyStar|开局就走"]);
    assert_eq!(people("@示例坏人 @心动小鹿"), ["示例坏人|", "心动小鹿|"]);
    let chat = plan_import("群友 2026/10/12 20:13:45\n示例坏人 开局就走\n群友 20:14\n心动小鹿", &[], &default_catalog(), &[]);
    let ticked: Vec<_> = chat.iter().filter(|r| r.checked).map(|r| (r.name.as_str(), r.reason.as_str())).collect();
    assert_eq!(ticked, [("示例坏人", "开局就走"), ("心动小鹿", "")]);
    // A plain list with spaces is names.
    assert_eq!(people("示例坏人 心动小鹿"), ["示例坏人|", "心动小鹿|"]);
}

/// The big pastes' times: `cargo test -p data --test import_strange -- --ignored --nocapture big_pastes_timed`.
#[test]
#[ignore]
fn big_pastes_timed() {
    let (_dir, mut store) = store();
    let name = |n: usize| -> String {
        let digit = |d: usize| char::from_u32(0x4e00 + (n / 100usize.pow(d as u32) % 100) as u32 * 7).unwrap();
        (0..4).map(digit).chain([char::from_u32(0x6000 + (n % 5000) as u32).unwrap()]).collect()
    };
    let lines = |range: std::ops::Range<usize>| range.map(name).collect::<Vec<_>>().join("\n");
    import(&mut store, &lines(0..10_000));
    let text = lines(10_000..60_000);
    let began = std::time::Instant::now();
    let rows = plan(&store, &text);
    println!("TIMED 50,000 names against {}: read {:?}", store.entries.len(), began.elapsed());
    let rows: Vec<_> = rows.into_iter().map(|r| (r.name, r.tags, r.reason, usize::try_from(r.target).ok())).collect();
    let began = std::time::Instant::now();
    let done = store.import_rows(&rows).unwrap();
    println!("TIMED 50,000 names: import {:?} {done:?}", began.elapsed());
    for (what, line) in [("same character", "好".repeat(350_000)), ("brackets", "好（（坏）".repeat(70_000)), ("dots, then a name", ".".repeat(350_000) + "好")] {
        let began = std::time::Instant::now();
        let rows = plan(&store, &line).len();
        println!("TIMED 350,000-character line, {what}: read {:?}, {rows} rows", began.elapsed());
    }
}
