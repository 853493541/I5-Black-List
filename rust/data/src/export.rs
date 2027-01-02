//! 导出数据: the 黑名单, the 嘉宾 and their 组合 in one JSON file, made to be read back.
//!
//! The file is a [`FullExport`]: a format name and number first, so a later import can tell this file from any
//! other JSON and refuse a newer format it does not know, then the three lists as the player sees them, and the
//! 场景 of the 我 row. 记录, 设置 and the songs in 场景管理 are not part of it.

use crate::store::sounds::Scenes;
use crate::store::{Combo, Entry, Like, Store};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// What the file says it is.
pub const FORMAT: &str = "blacklist_detect/full-export";
/// The newest format this code writes and reads.
pub const VERSION: u32 = 1;

/// Everything 导出数据 saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullExport {
    pub format: String,
    pub version: u32,
    /// The app that wrote it, e.g. "v2.0.0".
    pub app_version: String,
    /// When, as the local time with its offset (RFC 3339).
    pub exported_at: String,
    pub blacklist: Vec<BlacklistEntry>,
    pub guests: Vec<Guest>,
    pub combos: Vec<GuestCombo>,
    /// The 场景 of the 我 row.
    #[serde(default)]
    pub me: SceneChoice,
}

/// A 黑名单 player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlacklistEntry {
    pub name: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub added_at: String,
}

/// A 嘉宾.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guest {
    pub name: String,
    #[serde(default)]
    pub nickname: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub added_at: String,
    #[serde(default)]
    pub scenes: SceneChoice,
}

/// A 组合: 嘉宾 who, all in one lobby, get a scene of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuestCombo {
    pub names: Vec<String>,
    #[serde(default)]
    pub scenes: SceneChoice,
}

/// The 场景 ticked, and whether 随机 picks among all of them. Neither means 不放.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneChoice {
    #[serde(default)]
    pub keys: Vec<String>,
    #[serde(default)]
    pub random: bool,
}

impl From<&Scenes> for SceneChoice {
    fn from(scenes: &Scenes) -> Self {
        SceneChoice { keys: scenes.keys.clone(), random: scenes.random }
    }
}

impl From<SceneChoice> for Scenes {
    fn from(choice: SceneChoice) -> Self {
        Scenes::of(&choice.keys, choice.random)
    }
}

impl From<&Entry> for BlacklistEntry {
    fn from(entry: &Entry) -> Self {
        BlacklistEntry { name: entry.name.clone(), tags: entry.tags.clone(), reason: entry.reason.clone(), added_at: entry.added_at.clone() }
    }
}

impl From<BlacklistEntry> for Entry {
    fn from(entry: BlacklistEntry) -> Self {
        Entry { name: entry.name, reason: entry.reason, tags: entry.tags, added_at: entry.added_at }
    }
}

impl From<&Like> for Guest {
    fn from(like: &Like) -> Self {
        Guest {
            name: like.name.clone(),
            nickname: like.nickname.clone(),
            reason: like.reason.clone(),
            added_at: like.added_at.clone(),
            scenes: (&like.scenes).into(),
        }
    }
}

impl From<Guest> for Like {
    fn from(guest: Guest) -> Self {
        Like { name: guest.name, nickname: guest.nickname, reason: guest.reason, added_at: guest.added_at, scenes: guest.scenes.into() }
    }
}

impl From<&Combo> for GuestCombo {
    fn from(combo: &Combo) -> Self {
        GuestCombo { names: combo.names.clone(), scenes: (&combo.scenes).into() }
    }
}

impl From<GuestCombo> for Combo {
    fn from(combo: GuestCombo) -> Self {
        Combo { names: combo.names, scenes: combo.scenes.into() }
    }
}

/// Why a file did not read as an export.
#[derive(Debug)]
pub enum ReadError {
    /// Not JSON, or not shaped as an export.
    Malformed(serde_json::Error),
    /// JSON, but some other file.
    NotAnExport,
    /// An export from a newer app, in a format this one does not know.
    TooNew(u32),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Malformed(error) => write!(f, "not a readable export: {error}"),
            ReadError::NotAnExport => write!(f, "not a 模仿者小工具 export"),
            ReadError::TooNew(version) => write!(f, "export format {version} is newer than {VERSION}"),
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ReadError::Malformed(error) => Some(error),
            _ => None,
        }
    }
}

impl FullExport {
    /// What the store holds now.
    pub fn from_store(store: &Store, app_version: &str, exported_at: &str) -> Self {
        FullExport {
            format: FORMAT.to_string(),
            version: VERSION,
            app_version: app_version.to_string(),
            exported_at: exported_at.to_string(),
            blacklist: store.entries.iter().map(BlacklistEntry::from).collect(),
            guests: store.likes.iter().map(Guest::from).collect(),
            combos: store.combos.iter().map(GuestCombo::from).collect(),
            me: (&store.me).into(),
        }
    }

    /// An export read back, refused when it is some other file or a newer format.
    pub fn parse(text: &str) -> Result<Self, ReadError> {
        // The format is checked first, so another JSON file reads as "not an export", not as a missing field.
        #[derive(Deserialize)]
        struct Header {
            format: Option<String>,
            version: Option<u32>,
        }
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let header: Header = serde_json::from_str(text).map_err(ReadError::Malformed)?;
        if header.format.as_deref() != Some(FORMAT) {
            return Err(ReadError::NotAnExport);
        }
        match header.version {
            Some(version) if version > VERSION => Err(ReadError::TooNew(version)),
            _ => serde_json::from_str(text).map_err(ReadError::Malformed),
        }
    }

    /// The file's text: indented JSON, the names as they are (not \u escapes).
    pub fn to_json(&self) -> String {
        // Plain data with string keys: serializing cannot fail.
        serde_json::to_string_pretty(self).expect("an export serializes")
    }

    /// Writes the export into `folder` as 模仿者小工具_数据_<stamp>.json (`stamp` as 导出日志's, "%Y%m%d-%H%M"),
    /// whole or not at all, and returns its path.
    pub fn write_into(&self, folder: &Path, stamp: &str) -> io::Result<PathBuf> {
        std::fs::create_dir_all(folder)?;
        // The stamp has minutes only: a second export in the same minute gets its own name, never replacing the first
        // (rename replaces a file on Windows, and the first may be the only copy of a list since cleared).
        let named = |n: u32| match n {
            1 => folder.join(format!("模仿者小工具_数据_{stamp}.json")),
            n => folder.join(format!("模仿者小工具_数据_{stamp}_{n}.json")),
        };
        let target = (1..1000).map(named).find(|path| !path.exists()).unwrap_or_else(|| named(1000));
        let partial = target.with_extension("json.part");
        let written = std::fs::File::create(&partial).and_then(|mut file| {
            file.write_all(self.to_json().as_bytes())?;
            file.sync_all()
        });
        if let Err(error) = written.and_then(|()| std::fs::rename(&partial, &target)) {
            let _ = std::fs::remove_file(&partial);
            return Err(error);
        }
        Ok(target)
    }
}

/// The words 设置 shows after 导出数据: the file's name, or why not.
pub fn export_words(written: &io::Result<PathBuf>) -> String {
    match written {
        Ok(path) => format!("已存到桌面：{}", path.file_name().map(|name| name.to_string_lossy()).unwrap_or_default()),
        Err(_) => "没能存到桌面，看看磁盘是不是满了，再试一次".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Clock;

    /// A store with one of everything the export holds, made-up names only.
    fn filled_store(root: &Path) -> Store {
        let mut store = Store::open(Some(root.to_path_buf()), Clock::default());
        store.entries = vec![
            Entry { name: "示例坏人".into(), reason: "开局就退".into(), tags: vec!["挂机".into(), "炸房".into()], added_at: "2026-12-01T10:00:00+00:00".into() },
            Entry { name: "测试甲".into(), reason: String::new(), tags: Vec::new(), added_at: String::new() },
        ];
        store.likes = vec![
            Like {
                name: "心动小鹿".into(),
                nickname: "小鹿".into(),
                reason: "带飞".into(),
                added_at: "2026-12-02T08:00:00+00:00".into(),
                scenes: Scenes::of(&["lace".into(), "neon".into()], false),
            },
            Like { name: "心动星星".into(), nickname: String::new(), reason: String::new(), added_at: String::new(), scenes: Scenes::any() },
        ];
        store.combos = vec![Combo { names: vec!["心动小鹿".into(), "心动星星".into()], scenes: Scenes::of(&["lyre".into()], false) }];
        store.me = Scenes::of(&["ice".into()], true);
        store
    }

    #[test]
    fn an_export_holds_the_list_the_guests_the_combos_and_me() {
        let dir = tempfile::tempdir().unwrap();
        let store = filled_store(dir.path());
        let export = FullExport::from_store(&store, "v2.0.0", "2026-12-08T01:40:00-08:00");
        assert_eq!(export.blacklist.len(), 2);
        assert_eq!(export.blacklist[0].tags, ["挂机", "炸房"]);
        assert_eq!(export.guests[0].nickname, "小鹿");
        assert_eq!(export.guests[0].scenes, SceneChoice { keys: vec!["lace".into(), "neon".into()], random: false });
        assert_eq!(export.combos[0].names, ["心动小鹿", "心动星星"]);
        assert_eq!(export.me, SceneChoice { keys: vec!["ice".into()], random: true });
    }

    #[test]
    fn a_written_export_reads_back_to_the_same_lists() {
        let dir = tempfile::tempdir().unwrap();
        let store = filled_store(&dir.path().join("data"));
        let export = FullExport::from_store(&store, "v2.0.0", "2026-12-08T01:40:00-08:00");
        let path = export.write_into(&dir.path().join("桌面"), "20261208-0140").unwrap();
        assert_eq!(path.file_name().unwrap(), "模仿者小工具_数据_20261208-0140.json");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"示例坏人\""), "names are written as they are, not escaped");
        assert!(!path.with_extension("json.part").exists());

        let back = FullExport::parse(&text).unwrap();
        assert_eq!(back, export);
        let entries: Vec<Entry> = back.blacklist.into_iter().map(Entry::from).collect();
        let likes: Vec<Like> = back.guests.into_iter().map(Like::from).collect();
        let combos: Vec<Combo> = back.combos.into_iter().map(Combo::from).collect();
        assert_eq!(entries, store.entries);
        assert_eq!(likes, store.likes);
        assert_eq!(combos, store.combos);
        assert_eq!(Scenes::from(back.me), store.me);
    }

    #[test]
    fn a_second_export_in_the_same_minute_keeps_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = dir.path().join("桌面");
        let full = FullExport::from_store(&filled_store(&dir.path().join("data")), "v2.0.0", "");
        let empty = FullExport::from_store(&Store::open(Some(dir.path().join("empty")), Clock::default()), "v2.0.0", "");
        let first = full.write_into(&desktop, "20261208-0140").unwrap();
        let second = empty.write_into(&desktop, "20261208-0140").unwrap();
        let third = empty.write_into(&desktop, "20261208-0140").unwrap();
        assert_eq!(second.file_name().unwrap(), "模仿者小工具_数据_20261208-0140_2.json");
        assert_eq!(third.file_name().unwrap(), "模仿者小工具_数据_20261208-0140_3.json");
        assert_eq!(FullExport::parse(&std::fs::read_to_string(&first).unwrap()).unwrap(), full);
    }

    #[test]
    fn an_empty_store_exports_empty_lists() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(Some(dir.path().to_path_buf()), Clock::default());
        let back = FullExport::parse(&FullExport::from_store(&store, "v2.0.0", "").to_json()).unwrap();
        assert!(back.blacklist.is_empty() && back.guests.is_empty() && back.combos.is_empty());
        assert_eq!(back.me, SceneChoice::default());
    }

    #[test]
    fn other_files_and_newer_formats_are_refused() {
        assert!(matches!(FullExport::parse("not json"), Err(ReadError::Malformed(_))));
        assert!(matches!(FullExport::parse(r#"{"entries": []}"#), Err(ReadError::NotAnExport)));
        let newer = format!(r#"{{"format": "{FORMAT}", "version": {}}}"#, VERSION + 1);
        assert!(matches!(FullExport::parse(&newer), Err(ReadError::TooNew(v)) if v == VERSION + 1));
    }

    #[test]
    fn a_file_saved_with_a_bom_and_missing_optional_fields_still_reads() {
        let text = format!(
            "\u{feff}{{\"format\": \"{FORMAT}\", \"version\": 1, \"app_version\": \"v2.0.0\", \"exported_at\": \"\", \
             \"blacklist\": [{{\"name\": \"示例坏人\"}}], \"guests\": [{{\"name\": \"心动小鹿\"}}], \
             \"combos\": [{{\"names\": [\"心动小鹿\", \"心动星星\"]}}]}}"
        );
        let back = FullExport::parse(&text).unwrap();
        assert_eq!(back.blacklist[0].tags, Vec::<String>::new());
        assert_eq!(back.guests[0].scenes, SceneChoice::default());
        assert_eq!(back.me, SceneChoice::default());
    }

    #[test]
    fn the_words_name_the_file_or_say_it_failed() {
        assert_eq!(export_words(&Ok(PathBuf::from("/d/模仿者小工具_数据_x.json"))), "已存到桌面：模仿者小工具_数据_x.json");
        assert_eq!(export_words(&Err(io::Error::other("no"))), "没能存到桌面，看看磁盘是不是满了，再试一次");
    }
}
