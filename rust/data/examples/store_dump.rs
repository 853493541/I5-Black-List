//! What the 2.0 app's own store code reads from a data folder, as JSON, for the upgrade check (tools/upgrade_check.py
//! --store-dump): store_dump <data folder> <result.json>. The same shape as v1.0.1's dump (tools/upgrade_v1_script.py),
//! so the check can compare 黑名单, 嘉宾, 组合, 我's 场景 and each 场景's songs and 音量 with what v1.0.1 left. Give it a
//! copy of the folder: it opens the store as the app does and does nothing else, but the check never lets it near the
//! data under test.
#![forbid(unsafe_code)]

use data::store::{Clock, Store};
use serde_json::{json, Map, Value};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root, out] = args.as_slice() else {
        eprintln!("usage: store_dump <data folder> <result.json>");
        std::process::exit(2);
    };
    let store = Store::open(Some(root.into()), Clock::default());
    let scenes = |s: &data::store::sounds::Scenes| json!([s.keys, s.random]);
    let sounds: Map<String, Value> = store
        .settings
        .scene_sounds
        .iter()
        .filter(|(_, e)| !e.is_default())
        .map(|(key, e)| (key.clone(), e.to_value()))
        .collect();
    let result = json!({
        "warning": store.load_warning,
        "entries": store.entries.iter().map(|e| json!([e.name, e.reason, e.tags, e.added_at])).collect::<Vec<_>>(),
        "likes": store.likes.iter().map(|e| json!([e.name, e.nickname, e.reason, scenes(&e.scenes), e.added_at])).collect::<Vec<_>>(),
        "combos": store.combos.iter().map(|c| json!([c.names, scenes(&c.scenes)])).collect::<Vec<_>>(),
        "me": scenes(&store.me),
        "scene_sounds": sounds,
        "player_name": store.settings.player_name,
        "quick_scene": store.settings.quick_scene,
    });
    std::fs::write(out, serde_json::to_string(&result).expect("json")).expect("result file");
}
