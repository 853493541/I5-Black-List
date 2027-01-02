//! Opening the store: each file read, a broken one set aside, and what older versions kept brought up to date.

use super::saved::Fields;
use super::settings::{Settings, SharedSound};
use super::sounds::{folded, list_songs, Scenes};
use super::text::{clean_nickname, coerce_tags, fold, kept_name, kept_note, order_tags, SCENE_KEYS, TAGS};
use super::{files, scans, Clock, Combo, Entry, Like, Store};
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

/// What opening a file gave.
enum Opened<T> {
    Missing,
    Broken,
    Read(T),
}

impl Store {
    /// The files in `root` (the app's data folder when None), read now.
    pub fn open(root: Option<PathBuf>, clock: Clock) -> Store {
        let mut store = Store {
            root: root.unwrap_or_else(files::app_dir),
            clock,
            entries: Vec::new(),
            likes: Vec::new(),
            combos: Vec::new(),
            me: Scenes::default(),
            scans: Vec::new(),
            settings: Settings::default(),
            load_warning: String::new(),
            unread: HashSet::new(),
            unsaved: Default::default(),
        };
        let shared = store.open_settings();
        store.open_entries();
        store.open_likes();
        // A file that cannot be saved now is brought up to date again at the next open.
        if let Some(shared) = shared {
            let _ = store.fold_in(shared);
        }
        let _ = store.settle_tags();
        store.open_scans();
        store
    }

    /// Read a file. A broken one is set aside and `aside` is said; one that cannot be moved either (another program
    /// holds it) is left as it is, not saved over, and `held` is said.
    fn read<T>(&mut self, path: &Path, parse: impl FnOnce(&Fields) -> serde_json::Result<T>, aside: &str, held: &str) -> Opened<T> {
        match files::read(path).and_then(|file| Ok(file.as_ref().map(parse).transpose()?)) {
            Ok(None) => return Opened::Missing,
            Ok(Some(read)) => return Opened::Read(read),
            Err(_) => {}
        }
        let moved = files::set_aside(path, self.clock.naive()).is_some();
        if !moved {
            self.unread.insert(path.to_path_buf());
        }
        if !self.load_warning.is_empty() {
            self.load_warning.push('；');
        }
        self.load_warning.push_str(if moved { aside } else { held });
        Opened::Broken
    }

    fn open_settings(&mut self) -> Option<SharedSound> {
        let folder = self.sound_dir();
        let parse = |saved: &Fields| Ok((Settings::read(saved, &folder), SharedSound::read(saved)));
        match self.read(&self.settings_path(), parse, "设置文件坏了，已用默认设置", "设置读不了，改动不会保存") {
            Opened::Missing => None,
            Opened::Broken => {
                // The songs uploaded in 场景管理 are still in their folder.
                list_songs(&mut self.settings.scene_sounds, &folder);
                None
            }
            Opened::Read((settings, shared)) => {
                self.settings = settings;
                Some(shared)
            }
        }
    }

    fn open_entries(&mut self) {
        let parse = |saved: &Fields| Ok(saved.main_rows("entries")?.iter().filter_map(Entry::read).collect());
        let path = self.blacklist_path();
        if let Opened::Read(entries) = self.read(&path, parse, "黑名单文件坏了，已备份", "黑名单读不了，改动不会保存") {
            self.entries = entries;
        }
    }

    fn open_likes(&mut self) {
        let parse = |saved: &Fields| {
            let mut likes: Vec<Like> = Vec::new();
            for like in saved.main_rows("likes")?.iter().filter_map(Like::read) {
                if !likes.iter().any(|kept| fold(&kept.name) == fold(&like.name)) {
                    likes.push(like);
                }
            }
            let combos = saved.rows("combos")?.iter().filter_map(Combo::read).collect();
            Ok((likes, combos, saved.get("me").as_ref().map(Scenes::read).unwrap_or_default()))
        };
        let path = self.likes_path();
        if let Opened::Read(read) = self.read(&path, parse, "嘉宾文件坏了，已备份", "嘉宾名单读不了，改动不会保存") {
            (self.likes, self.combos, self.me) = read;
        }
    }

    fn open_scans(&mut self) {
        let path = self.history_path();
        if let Opened::Read(read) = self.read(&path, scans::read, "记录文件坏了，已备份", "记录读不了，新的不会保存") {
            let count = read.len();
            self.scans = scans::collapse(read);
            if self.scans.len() < count {
                self.save_scans();
            }
        }
    }

    /// What v0.9.14 and older kept for all 场景 at once, taken into each: 声音's level into its 音量, and 嘉宾 › 场景
    /// turned off into everyone's 不放.
    fn fold_in(&mut self, shared: SharedSound) -> io::Result<()> {
        if shared.volume < 100 {
            let sounds = &mut self.settings.scene_sounds;
            for key in SCENE_KEYS {
                sounds.entry(key.to_string()).or_default();
            }
            for sound in sounds.values_mut() {
                sound.volume = folded(sound.volume, shared.volume);
            }
        }
        if shared.scenes_off {
            self.likes.iter_mut().for_each(|like| like.scenes = Scenes::default());
            self.combos.iter_mut().for_each(|combo| combo.scenes = Scenes::default());
            if !self.likes.is_empty() || !self.combos.is_empty() {
                self.save_likes()?;
            }
        }
        if shared.volume < 100 || shared.scenes_off {
            self.save_settings()?;
        }
        Ok(())
    }

    /// Tags dropped from the list go from every name; one only a name has joins the list.
    fn settle_tags(&mut self) -> io::Result<()> {
        let (mut discovered, mut stripped) = (false, false);
        for entry in &mut self.entries {
            let count = entry.tags.len();
            entry.tags.retain(|tag| !self.settings.hidden_tags.contains(tag));
            stripped |= entry.tags.len() < count;
            for tag in &entry.tags {
                discovered |= !TAGS.contains(&tag.as_str()) && self.settings.add_custom_tag(tag);
            }
            entry.tags = order_tags(&entry.tags, &self.settings.tag_catalog());
        }
        if discovered {
            self.save_settings()?;
        }
        if stripped {
            self.save_entries()?;
        }
        Ok(())
    }
}

impl Entry {
    /// None for a row without a name. The first versions called the tags "reasons" and the reason "note".
    fn read(saved: &Fields) -> Option<Entry> {
        let name = Some(kept_name(&saved.text("name")?)).filter(|name| !name.is_empty())?;
        let tags = saved.texts("tags").or_else(|| saved.texts("reasons")).unwrap_or_default();
        let reason = saved.text("reason").or_else(|| saved.text("note")).unwrap_or_default();
        let (tags, reason) = coerce_tags(&tags, &reason);
        Some(Entry { name, reason, tags, added_at: saved.text("added_at").unwrap_or_default() })
    }
}

impl Like {
    fn read(saved: &Fields) -> Option<Like> {
        let text = |key: &str| saved.text(key).unwrap_or_default();
        let name = Some(kept_name(&text("name"))).filter(|name| !name.is_empty())?;
        Some(Like {
            name,
            nickname: clean_nickname(&text("nickname")),
            reason: kept_note(&text("reason")),
            added_at: text("added_at"),
            scenes: Scenes::read(saved),
        })
    }
}

impl Combo {
    /// None with fewer than two people.
    fn read(saved: &Fields) -> Option<Combo> {
        let mut names: Vec<String> = Vec::new();
        for name in saved.texts("names")?.iter().map(|name| kept_name(name)) {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        let people: HashSet<String> = names.iter().map(|name| fold(name)).collect();
        (people.len() >= 2).then(|| Combo { names, scenes: Scenes::read(saved) })
    }
}
