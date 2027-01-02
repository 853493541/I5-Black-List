//! Where the files live and how they are written: atomically, a copy a day kept for a week, and an
//! unreadable one moved aside under a new name.

use super::saved::Fields;
use chrono::NaiveDateTime;
use serde::Serialize;
use std::io;
use std::path::{Path, PathBuf};

pub use common::paths::{app_dir, app_dir_for, custom_sound_dir};

const BACKUP_DAYS: usize = 7;

fn with_suffix(path: &Path, extra: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(extra);
    path.with_file_name(name)
}

fn stem_suffix(path: &Path) -> (String, String) {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
    let suffix = path.extension().and_then(|s| s.to_str()).map_or(String::new(), |e| format!(".{e}"));
    (stem, suffix)
}

/// Save a file as JSON: to <name>.tmp, then over the file.
pub fn atomic_write(path: &Path, saved: &impl Serialize) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(saved)?;
    if cfg!(windows) {
        text = text.replace('\n', "\r\n");
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = with_suffix(path, ".tmp");
    // On disk before the rename: after a power cut NTFS can keep the rename and lose the data, an empty list.
    write_through(&temporary, text.as_bytes())?;
    std::fs::rename(&temporary, path)
}

/// A file written and on disk, not only in Windows' cache.
pub(crate) fn write_through(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    std::io::Write::write_all(&mut file, bytes)?;
    file.sync_all()
}

/// What a file holds: None when there is no such file, an error when it cannot be read or is not JSON the app wrote.
pub fn read(path: &Path) -> io::Result<Option<Fields>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(Fields::parse(&bytes)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The list as it was before today's first change; the last week of copies kept.
pub fn daily_backup(path: &Path, now: NaiveDateTime) {
    if !path.exists() {
        return;
    }
    let folder = path.parent().unwrap_or(Path::new(".")).join("backups");
    let (stem, suffix) = stem_suffix(path);
    let target = folder.join(format!("{stem}-{}{suffix}", now.format("%Y-%m-%d")));
    if target.exists() {
        return;
    }
    let copy = || -> io::Result<()> {
        std::fs::create_dir_all(&folder)?;
        // Under its name only once whole: a copy cut off by a power cut would stand for the day's.
        let partial = folder.join(format!("{stem}.part"));
        write_through(&partial, &std::fs::read(path)?)?;
        std::fs::rename(&partial, &target)?;
        let mut old: Vec<PathBuf> = std::fs::read_dir(&folder)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                name.starts_with(&format!("{stem}-")) && name.ends_with(&suffix) && name.len() >= stem.len() + 1 + suffix.len()
            })
            .collect();
        old.sort();
        let keep = old.len().saturating_sub(BACKUP_DAYS);
        for gone in &old[..keep] {
            std::fs::remove_file(gone)?;
        }
        Ok(())
    };
    let _ = copy();
}

/// An unreadable file moved out of the way; None when it cannot be moved.
pub fn set_aside(path: &Path, now: NaiveDateTime) -> Option<PathBuf> {
    let (stem, suffix) = stem_suffix(path);
    let target = path.with_file_name(format!("{stem}.unreadable-{}{suffix}", now.format("%Y%m%d-%H%M%S")));
    std::fs::rename(path, &target).ok().map(|_| target)
}

/// 清空数据: the files `set_aside` moved out of the way hold names too.
pub fn remove_set_aside(root: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.contains(".unreadable-") && name.ends_with(".json") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
