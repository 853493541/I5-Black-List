//! Saving: a file another program holds for a moment, or a full disk, never costs the player a change. What did not
//! reach the disk stays in memory and is tried again: a few times over a second, at the next change, now and then, and
//! as the app closes. The window's turn does the tries (`watch_unsaved`), so a held file never freezes it.

use super::{files, Combo, Entry, Like, Scan, Scenes, Store};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long a save that fails is tried again before the player hears of it, and how often.
pub const RETRY: Duration = Duration::from_secs(1);
const RETRY_STEP: Duration = Duration::from_millis(100);
/// How often it is tried after that.
const LATER: Duration = Duration::from_secs(30);

/// The store's files, in the order they are saved: the 黑名单 first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum File {
    Blacklist,
    Likes,
    Settings,
    History,
}

impl File {
    pub const ALL: [File; 4] = [File::Blacklist, File::Likes, File::Settings, File::History];
}

/// What is in memory and not on disk.
#[derive(Debug, Default)]
pub(super) struct Unsaved {
    /// Each file and why it was not written.
    pub files: BTreeMap<File, String>,
    /// The last change that was not saved, and the last try.
    since: Option<Instant>,
    tried: Option<Instant>,
    said: bool,
    /// A 嘉宾 moved to the 黑名单 (`Store::move_like_out`): likes.json waits for blacklist.json, so the name is
    /// always in one of them.
    likes_wait: bool,
}

/// Tries `write` until it works or `deadline` is past.
pub(super) fn retry(deadline: Instant, mut write: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    loop {
        let done = write();
        if done.is_ok() || Instant::now() >= deadline {
            return done;
        }
        std::thread::sleep(RETRY_STEP);
    }
}

impl Store {
    pub(super) fn path_of(&self, file: File) -> PathBuf {
        match file {
            File::Blacklist => self.blacklist_path(),
            File::Likes => self.likes_path(),
            File::Settings => self.settings_path(),
            File::History => self.history_path(),
        }
    }

    /// One try at writing a file as it is in memory; one left unread at open is not written over. A list first gets a
    /// copy of it as it was before today's first change.
    pub(super) fn write(&self, file: File) -> io::Result<()> {
        #[derive(Serialize)]
        struct Entries<'a> {
            entries: &'a [Entry],
        }
        #[derive(Serialize)]
        struct Likes<'a> {
            likes: &'a [Like],
            combos: &'a [Combo],
            me: &'a Scenes,
        }
        #[derive(Serialize)]
        struct Scans<'a> {
            scans: &'a [Scan],
        }
        let path = self.path_of(file);
        if self.unread.contains(&path) {
            return Ok(());
        }
        if matches!(file, File::Blacklist | File::Likes) {
            files::daily_backup(&path, self.clock.naive());
        }
        match file {
            File::Blacklist => files::atomic_write(&path, &Entries { entries: &self.entries }),
            File::Likes => files::atomic_write(&path, &Likes { likes: &self.likes, combos: &self.combos, me: &self.me }),
            File::Settings => files::atomic_write(&path, &self.settings),
            File::History => {
                files::atomic_write(&path, &Scans { scans: &self.scans[..self.scans.len().min(super::scans::MAX_SCANS)] })
            }
        }
    }

    /// `file` changed: it is written now, with whatever was not saved before. False when it did not go.
    pub(super) fn save(&self, file: File) -> bool {
        self.unsaved.borrow_mut().files.entry(file).or_default();
        self.save_unsaved();
        let mut unsaved = self.unsaved.borrow_mut();
        if !unsaved.files.is_empty() {
            unsaved.since = Some(Instant::now());
            unsaved.said = false;
        }
        !unsaved.files.contains_key(&file)
    }

    /// One try at every file not saved; true when nothing is left.
    pub(super) fn save_unsaved(&self) -> bool {
        let mut unsaved = self.unsaved.borrow_mut();
        for file in File::ALL {
            if !unsaved.files.contains_key(&file) {
                continue;
            }
            if file == File::Likes && unsaved.likes_wait && unsaved.files.contains_key(&File::Blacklist) {
                unsaved.files.insert(file, "waits for blacklist.json".into());
                continue;
            }
            match self.write(file) {
                Ok(()) => {
                    unsaved.files.remove(&file);
                }
                Err(error) => {
                    unsaved.files.insert(file, error.to_string());
                }
            }
        }
        unsaved.likes_wait &= unsaved.files.contains_key(&File::Blacklist);
        unsaved.tried = Some(Instant::now());
        unsaved.files.is_empty()
    }

    /// A name just put on the 黑名单 leaves 嘉宾, there and on disk only once the 黑名单 holds it.
    pub fn move_like_out(&mut self, index: usize) -> io::Result<()> {
        if self.unsaved.borrow().files.contains_key(&File::Blacklist) {
            self.unsaved.borrow_mut().likes_wait = true;
        }
        self.remove_like(index)
    }

    /// The window's turn: what is not saved is tried again when due. A line for the log (files and reasons, no name)
    /// when a change is still not saved after `RETRY`, once per change: the player is told then.
    pub fn watch_unsaved(&self, now: Instant) -> Option<String> {
        let (since, tried, said) = {
            let unsaved = self.unsaved.borrow();
            if unsaved.files.is_empty() {
                return None;
            }
            (unsaved.since.unwrap_or(now), unsaved.tried.unwrap_or(now), unsaved.said)
        };
        let every = if said { LATER } else { RETRY_STEP };
        if now.saturating_duration_since(tried) >= every && self.save_unsaved() {
            return None;
        }
        if said || now.saturating_duration_since(since) < RETRY {
            return None;
        }
        self.unsaved.borrow_mut().said = true;
        Some(self.unsaved_line())
    }

    /// The app closes: the last tries, for up to `RETRY`. A line for the log when something was still not saved.
    pub fn save_before_exit(&self) -> Option<String> {
        let deadline = Instant::now() + RETRY;
        while !self.unsaved.borrow().files.is_empty() && !self.save_unsaved() && Instant::now() < deadline {
            std::thread::sleep(RETRY_STEP);
        }
        (!self.unsaved.borrow().files.is_empty()).then(|| self.unsaved_line())
    }

    fn unsaved_line(&self) -> String {
        let name = |file: File| self.path_of(file).file_name().unwrap_or_default().to_string_lossy().into_owned();
        let files: Vec<String> = self.unsaved.borrow().files.iter().map(|(file, why)| format!("{} ({why})", name(*file))).collect();
        format!("Not saved: {}", files.join(", "))
    }
}
