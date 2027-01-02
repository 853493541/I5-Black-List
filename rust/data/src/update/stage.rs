//! Unpacking the update zip for the launcher, and the files the launcher and the app leave each other.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{parse_version, UpdateError};

pub const FOLDER: &str = "BlackListDetect";
pub const STAGED: &str = "update.new";
/// Where stage() unpacks, renamed to update.new once whole: the launcher never sees half an update.
pub const PARTIAL: &str = "update.part";
pub const BACKUP: &str = "update.old";
pub const PENDING: &str = "update.check";
/// What update.check becomes while the new version starts (`begin_start`): how many starts it has had. The launcher of
/// v1.0.1 puts the old version back whenever it finds update.check, also under a new version still opening (the player
/// clicked the icon twice); it does not know this name.
pub const STARTING: &str = "update.starting";
/// The starts a new version gets before the old one goes back.
pub const MAX_STARTS: u32 = 2;
pub const VERSION_FILE: &str = ".version";
pub const RESULT: &str = "update.result";
pub const TRIES: &str = "update.tries";
pub const MAX_TRIES: u32 = 2;
pub const TRIES_FORGET_S: f64 = 600.0;
/// The launcher's and the app's file names, old and new: what an update may put in the folder besides the app.
pub use common::names::{LAUNCHERS, PROCESSES};
const ALLOWED_DIR: &str = "blacklist_detect";

/// A zip entry's name cut at its slashes, without empty parts and "."; a leading slash is a part of its own, so
/// `allowed` can refuse it.
fn posix_parts(name: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    if name.starts_with("//") && !name.starts_with("///") {
        parts.push("//");
    } else if name.starts_with('/') {
        parts.push("/");
    }
    parts.extend(name.split('/').filter(|part| !part.is_empty() && *part != "."));
    parts
}

/// What an update may lay over the folder: the app, the launcher, the app's exe, the instructions.
pub fn allowed(rel: &[&str]) -> bool {
    if rel.is_empty() || rel.contains(&"..") || rel[0].starts_with('/') {
        return false;
    }
    // A part Windows would read as a drive (C:) or a stream (file:name).
    if rel.iter().any(|part| part.contains(':')) {
        return false;
    }
    if rel[0] == ALLOWED_DIR {
        return !rel.contains(&"models") && !rel.contains(&"__pycache__");
    }
    let joined = rel.join("/");
    LAUNCHERS.contains(&joined.as_str()) || PROCESSES.iter().any(|name| joined == format!("runtime/{name}")) || joined == "使用说明.txt"
}

fn io(error: impl std::fmt::Display) -> UpdateError {
    UpdateError::Io(error.to_string())
}

/// Unpack the update zip into root/update.new, through update.part, so an app stopped halfway leaves
/// no update.new to lay over.
pub fn stage(zip_path: &Path, root: &Path, version: &str) -> Result<std::path::PathBuf, UpdateError> {
    let (staged, partial) = (root.join(STAGED), root.join(PARTIAL));
    for old in [&partial, &staged] {
        if old.exists() {
            std::fs::remove_dir_all(old).map_err(io)?;
        }
    }
    std::fs::create_dir(&partial).map_err(io)?;
    match unpack(zip_path, &partial, version).and_then(|()| std::fs::rename(&partial, &staged).map_err(io)) {
        Ok(()) => Ok(staged),
        Err(error) => {
            let _ = std::fs::remove_dir_all(&partial);
            Err(error)
        }
    }
}

fn unpack(zip_path: &Path, partial: &Path, version: &str) -> Result<(), UpdateError> {
    let file = std::fs::File::open(zip_path).map_err(|_| UpdateError::Broken)?;
    let mut bundle = zip::ZipArchive::new(file).map_err(|_| UpdateError::Broken)?;
    for index in 0..bundle.len() {
        // The raw entry first: zip's own LZMA reader fails on every LZMA entry, which the release packs while its base is
        // below 2 (make_rust_release.py update_method).
        let lzma = bundle.by_index_raw(index).map_err(|_| UpdateError::Broken)?.compression() == zip::CompressionMethod::Lzma;
        let mut item = if lzma { bundle.by_index_raw(index) } else { bundle.by_index(index) }.map_err(|_| UpdateError::Broken)?;
        // Some zip tools write \ between folders; a name ends at a NUL.
        let name = item.name().split('\0').next().unwrap_or_default().replace('\\', "/");
        if name.ends_with('/') {
            continue;
        }
        let parts = posix_parts(&name);
        if parts.first() != Some(&FOLDER) {
            continue;
        }
        if !allowed(&parts[1..]) {
            continue;
        }
        let target = parts[1..].iter().fold(partial.to_path_buf(), |path, part| path.join(part));
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        let mut out = Out { file: std::fs::File::create(&target).map_err(io)?, failed: None };
        let size = item.size();
        let unpacked =
            if lzma { unlzma(&mut item, size, &mut out) } else { std::io::copy(&mut item, &mut out).map(drop).map_err(|_| UpdateError::Broken) };
        // A full disk is not a broken zip.
        if let Some(error) = out.failed {
            return Err(error);
        }
        unpacked?;
        // On disk before the rename to update.new, as the store's files: a power cut must not leave a damaged update there.
        out.file.sync_all().map_err(io)?;
    }
    if !partial.join(ALLOWED_DIR).join("__init__.py").is_file() {
        return Err(UpdateError::Incomplete);
    }
    crate::store::files::write_through(&partial.join(VERSION_FILE), version.as_bytes()).map_err(io)
}

/// A file being unpacked, and why it could not be written.
struct Out {
    file: std::fs::File,
    failed: Option<UpdateError>,
}

impl std::io::Write for Out {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.file.write(bytes).inspect_err(|error| self.failed = Some(io(error)))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// One LZMA entry (APPNOTE 5.8.8): a 4-byte header (version, then the length of the properties), the properties (lc, lp,
/// pb and the dictionary size) and the raw stream, made into the .lzma form lzma-rs reads: properties, the unpacked size,
/// stream. The size is the entry's own, so an end marker after it is never read.
fn unlzma(raw: &mut impl std::io::Read, size: u64, out: &mut Out) -> Result<(), UpdateError> {
    let mut head = [0u8; 4];
    raw.read_exact(&mut head).map_err(|_| UpdateError::Broken)?;
    let mut props = vec![0u8; usize::from(u16::from_le_bytes([head[2], head[3]]))];
    raw.read_exact(&mut props).map_err(|_| UpdateError::Broken)?;
    if props.len() != 5 {
        return Err(UpdateError::Broken);
    }
    let header = [props.as_slice(), &size.to_le_bytes()].concat();
    let mut stream = std::io::BufReader::new(std::io::Read::chain(header.as_slice(), raw));
    let mut writer = std::io::BufWriter::new(out);
    lzma_rs::lzma_decompress(&mut stream, &mut writer).map_err(|_| UpdateError::Broken)?;
    std::io::Write::flush(&mut writer).map_err(|_| UpdateError::Broken)
}

/// The version waiting in update.new, or "".
pub fn staged_version(root: Option<&Path>) -> String {
    root.and_then(|root| std::fs::read(root.join(STAGED).join(VERSION_FILE)).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

/// What the launcher did at the last start, if it did anything, once: the file goes once read.
pub fn launcher_result(root: Option<&Path>) -> String {
    let Some(path) = root.map(|root| root.join(RESULT)) else { return String::new() };
    let Some(said) = std::fs::read(&path).ok().and_then(|bytes| String::from_utf8(bytes).ok()) else {
        return String::new();
    };
    if std::fs::remove_file(&path).is_err() {
        return String::new();
    }
    said.trim().to_string()
}

/// update.tries: how often the app has restarted into a version, and when it last did (seconds since 1970).
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Tries {
    version: String,
    count: u32,
    at: f64,
}

/// What update.tries says; a file that is missing or does not read counts no restart.
fn read_tries(root: &Path) -> Tries {
    std::fs::read(root.join(TRIES)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Count a restart into version, at `now` (seconds since 1970). False when it has been tried MAX_TRIES
/// times lately: the launcher could not lay it over the folder, and restarting again would only loop.
pub fn note_restart(root: Option<&Path>, version: &str, now: f64) -> bool {
    let Some(root) = root else { return true };
    let saved = read_tries(root);
    let count = if saved.version == version && now - saved.at < TRIES_FORGET_S { saved.count } else { 0 };
    if count >= MAX_TRIES {
        return false;
    }
    if let Ok(text) = serde_json::to_string(&Tries { version: version.to_string(), count: count + 1, at: now }) {
        let _ = std::fs::write(root.join(TRIES), text);
    }
    true
}

/// This copy starts, the only one running from the folder: from here the launcher leaves an unconfirmed new version alone
/// (STARTING), and this counts its starts instead. True when it had MAX_STARTS and never confirmed one: update.check is
/// back, and the launcher, started again, puts the old version back.
pub fn begin_start(root: &Path) -> bool {
    let (pending, starting) = (root.join(PENDING), root.join(STARTING));
    let starts = match std::fs::read_to_string(&starting) {
        _ if pending.exists() => 1,
        Ok(text) => text.trim().parse::<u32>().unwrap_or(1).saturating_add(1),
        Err(_) => return false,
    };
    if starts > MAX_STARTS && root.join(BACKUP).is_dir() {
        return std::fs::rename(&starting, &pending).is_ok();
    }
    if crate::store::files::write_through(&starting, starts.to_string().as_bytes()).is_ok() {
        // Tried for a second: v1.0.1's launcher undoes the update if the mark is still there at the next click, and an
        // antivirus may be looking at it just now.
        for _ in 0..20 {
            if !pending.exists() || std::fs::remove_file(&pending).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    false
}

/// The new version runs, and the launcher was not told yet.
pub fn unconfirmed(root: &Path) -> bool {
    [PENDING, STARTING].iter().any(|mark| root.join(mark).exists())
}

/// The new version (`current`) is running: the old one need not go back. True if that was not known yet; false when it
/// cannot be noted now (`unconfirmed`: the app tries again). The old version's files stay in update.old until names can be read
/// (switchover::after_good_start). The restart count goes once the version it counts has gone in.
pub fn confirm_started(root: Option<&Path>, current: &str) -> bool {
    let Some(root) = root else { return false };
    if parse_version(&read_tries(root).version) <= parse_version(current) {
        let _ = std::fs::remove_file(root.join(TRIES));
    }
    let marks = [root.join(PENDING), root.join(STARTING)];
    if !marks.iter().any(|mark| mark.exists()) {
        return false;
    }
    marks.iter().all(|mark| !mark.exists() || std::fs::remove_file(mark).is_ok())
}
