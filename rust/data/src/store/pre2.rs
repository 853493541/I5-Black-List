//! The one copy of a 1.x data folder made at 2.0's first start, before anything is written: the whole folder as the
//! Python app left it, in backups/pre-2.0-<date>/. The daily copies' rotation never prunes it (it keeps only
//! <list>-<date>.json files), 清空数据 never deletes it (backups/ stays), and a marker beside it keeps it from being
//! made again. A copy that fails is dropped with its reason and tried again at the next start; start-up goes on.

use chrono::NaiveDateTime;
use std::io;
use std::path::{Path, PathBuf};

/// What starts every name this keeps in backups/: the copies, their half-made folders and the marker.
pub const PREFIX: &str = "pre-2.0";
/// backups/pre-2.0.txt: the copy was made (it names the folder), or there was nothing of 1.x's to copy.
pub const MARKER: &str = "pre-2.0.txt";
/// The files that say a 1.x folder is here: storage.py's lists and settings.
pub const OLD_FILES: [&str; 4] = ["settings.json", "blacklist.json", "likes.json", "history.json"];
/// Left out of the copy: an update's download (the app's zip, nothing of the player's).
pub const LEFT_OUT: [&str; 1] = ["updates"];

/// What `keep` did.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    /// The copy, and how many files it holds.
    Copied(PathBuf, usize),
    /// Made at an earlier start (the marker is there).
    Done,
    /// No 1.x files here (a new PC): nothing to copy; marked, so a later 2.x folder is never taken for 1.x's.
    Nothing,
    /// The copy could not be made (its reason); nothing kept of it, tried again at the next start.
    Failed(String),
}

impl Kept {
    /// The log's line.
    pub fn line(&self) -> String {
        match self {
            Kept::Copied(path, files) => format!("Pre-2.0 copy: {files} files of the 1.x data folder kept in {}", path.display()),
            Kept::Done => "Pre-2.0 copy: made at an earlier start".into(),
            Kept::Nothing => "Pre-2.0 copy: no 1.x data here, nothing to copy".into(),
            Kept::Failed(why) => format!("Pre-2.0 copy: not made ({why}); tried again at the next start"),
        }
    }
}

/// The copy for the data folder at root, made once, named after `now`'s day. Call it before anything writes there.
pub fn keep(root: &Path, now: NaiveDateTime) -> Kept {
    let backups = root.join("backups");
    if backups.join(MARKER).exists() {
        return Kept::Done;
    }
    let mark = |text: &str| std::fs::create_dir_all(&backups).and_then(|()| std::fs::write(backups.join(MARKER), text));
    if !OLD_FILES.iter().any(|name| root.join(name).exists()) {
        return match mark("") {
            Ok(()) => Kept::Nothing,
            Err(error) => Kept::Failed(error.to_string()),
        };
    }
    let mut name = format!("{PREFIX}-{}", now.format("%Y-%m-%d"));
    if backups.join(&name).exists() {
        name = format!("{PREFIX}-{}", now.format("%Y-%m-%d-%H%M%S"));
    }
    let (target, partial) = (backups.join(&name), backups.join(format!("{name}.part")));
    let made = (|| -> io::Result<usize> {
        if partial.exists() {
            std::fs::remove_dir_all(&partial)?;
        }
        std::fs::create_dir_all(&partial)?;
        let files = copy_dir(root, &partial, Level::Top)?;
        std::fs::rename(&partial, &target)?;
        Ok(files)
    })();
    match made {
        Ok(files) => match mark(&name) {
            Ok(()) => Kept::Copied(target, files),
            // The copy is whole; without the marker the next start makes another, which loses nothing.
            Err(error) => Kept::Failed(format!("copied to {name}, marker not written: {error}")),
        },
        Err(error) => {
            let _ = std::fs::remove_dir_all(&partial);
            Kept::Failed(error.to_string())
        }
    }
}

/// Where copy_dir is: the data folder's top, its backups/, or further down.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Top,
    Backups,
    Below,
}

/// Every file under from into to, byte for byte. At the top: no update download; in backups/: none of this module's.
fn copy_dir(from: &Path, to: &Path, level: Level) -> io::Result<usize> {
    let mut files = 0;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if (level == Level::Top && LEFT_OUT.contains(&text.as_ref())) || (level == Level::Backups && text.starts_with(PREFIX)) {
            continue;
        }
        let (source, target) = (entry.path(), to.join(&name));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            std::fs::create_dir_all(&target)?;
            let below = if level == Level::Top && text == "backups" { Level::Backups } else { Level::Below };
            files += copy_dir(&source, &target, below)?;
        } else if kind.is_file() {
            std::fs::copy(&source, &target)?;
            files += 1;
        }
    }
    Ok(files)
}
