//! The store: the 黑名单, 嘉宾, 记录 and 设置 files in the data folder, shared with v1.0.1. It reads every file any version
//! wrote and writes what v1.0.1 reads back the same (CRLF on Windows, as its files have). Nothing is encrypted or locked.

pub mod files;
pub mod geometry;
mod open;
mod ops;
pub mod pre2;
pub mod saved;
pub mod scans;
mod scene_ops;
pub mod settings;
pub mod share;
pub mod sounds;
pub mod text;

use chrono::{DateTime, FixedOffset, Local, NaiveDateTime, Utc};
pub use ops::TagRename;
use scans::Scan;
use serde::Serialize;
use settings::Settings;
use sounds::Scenes;
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

/// A 黑名单 entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    pub reason: String,
    pub tags: Vec<String>,
    pub added_at: String,
}

/// A 嘉宾: no tags; a nickname shown instead of the name, and the 场景 that greet them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Like {
    pub name: String,
    pub nickname: String,
    pub reason: String,
    pub added_at: String,
    #[serde(flatten)]
    pub scenes: Scenes,
}

/// 嘉宾 who, all in one lobby, get a scene of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Combo {
    pub names: Vec<String>,
    #[serde(flatten)]
    pub scenes: Scenes,
}

/// The time the store stamps with: this PC's clock, or one fixed (the golden tests replay a frozen clock).
#[derive(Debug, Clone, Copy, Default)]
pub struct Clock {
    pub fixed: Option<DateTime<FixedOffset>>,
}

impl Clock {
    /// Now where the player is, to the second.
    pub fn local(&self) -> DateTime<FixedOffset> {
        let now = self.fixed.unwrap_or_else(|| Local::now().fixed_offset());
        now.with_timezone(now.offset()) - chrono::Duration::nanoseconds(now.timestamp_subsec_nanos().into())
    }

    /// The wall clock, for backups and set-aside names.
    pub fn naive(&self) -> NaiveDateTime {
        self.local().naive_local()
    }

    /// When an entry was added: 2026-11-18T09:30:05+00:00.
    pub fn utc_stamp(&self) -> String {
        self.local().with_timezone(&Utc).format("%Y-%m-%dT%H:%M:%S+00:00").to_string()
    }
}

pub struct Store {
    pub root: PathBuf,
    pub clock: Clock,
    pub entries: Vec<Entry>,
    pub likes: Vec<Like>,
    pub combos: Vec<Combo>,
    pub me: Scenes,
    pub scans: Vec<Scan>,
    pub settings: Settings,
    pub load_warning: String,
    /// Files not read at open and still there (another program held them): not saved over until the next open.
    unread: HashSet<PathBuf>,
}

impl Store {
    pub fn blacklist_path(&self) -> PathBuf {
        self.root.join("blacklist.json")
    }
    pub fn likes_path(&self) -> PathBuf {
        self.root.join("likes.json")
    }
    pub fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    pub fn history_path(&self) -> PathBuf {
        self.root.join("history.json")
    }
    pub fn sound_dir(&self) -> PathBuf {
        files::custom_sound_dir(&self.root)
    }

    /// The app opens as new: on a new PC, or after 清空数据.
    pub fn first_run(&self) -> bool {
        !self.settings.welcomed
    }

    pub fn save_likes(&self) -> io::Result<()> {
        #[derive(Serialize)]
        struct Saved<'a> {
            likes: &'a [Like],
            combos: &'a [Combo],
            me: &'a Scenes,
        }
        self.save_list(&self.likes_path(), &Saved { likes: &self.likes, combos: &self.combos, me: &self.me })
    }

    pub fn save_entries(&self) -> io::Result<()> {
        #[derive(Serialize)]
        struct Saved<'a> {
            entries: &'a [Entry],
        }
        self.save_list(&self.blacklist_path(), &Saved { entries: &self.entries })
    }

    /// A list, after a copy of it as it was before today's first change.
    fn save_list(&self, path: &Path, saved: &impl Serialize) -> io::Result<()> {
        if self.unread.contains(path) {
            return Ok(());
        }
        files::daily_backup(path, self.clock.naive());
        files::atomic_write(path, saved)
    }

    pub fn save_settings(&self) -> io::Result<()> {
        let path = self.settings_path();
        if self.unread.contains(&path) {
            return Ok(());
        }
        files::atomic_write(&path, &self.settings)
    }

    /// Never fails: 记录 are the least of the files, and one that cannot be saved must not cost a check its marks.
    /// False when the file could not be written (a file left unread on purpose is no failure).
    pub fn save_scans(&self) -> bool {
        #[derive(Serialize)]
        struct Saved<'a> {
            scans: &'a [Scan],
        }
        let path = self.history_path();
        let scans = &self.scans[..self.scans.len().min(scans::MAX_SCANS)];
        self.unread.contains(&path) || files::atomic_write(&path, &Saved { scans }).is_ok()
    }
}
