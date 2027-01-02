//! The one-shot switch from the Python app (v1.0.1) to the Rust app, and the clean-up after every
//! confirmed start from then on (docs/dev/research/rust-switchover.md).
//!
//! The release folder keeps the layout v1.0.1's updater and launcher know: the launcher beside runtime\
//! and blacklist_detect\, and the app's process at runtime\模仿者小工具.exe. That exe is now the Rust app,
//! which the launcher (unchanged) still starts as `runtime\模仿者小工具.exe -m blacklist_detect [args]`.
//! blacklist_detect\ holds the Rust app's files (onnxruntime.dll, the OCR models under ocr\) and
//! FILES_LIST, the list of every file the release ships. Once a start is confirmed, whatever else is
//! under runtime\ and blacklist_detect\ (the Python runtime, the Python app, files a later release
//! dropped) is deleted, and so is v1.0.1's own copy of its models in %LOCALAPPDATA% (drop_v1_model_copy). The data
//! folder (%APPDATA%\BlackListDetect) is never touched here.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::stage::{self, BACKUP, PARTIAL, PENDING, STAGED, STARTING};

/// The list of the release's files, one folder-relative path per line with `/` between parts.
pub const FILES_LIST: &str = "blacklist_detect/files.txt";
/// The app's exe, where v1.0.1's launcher starts it.
pub const APP_EXE: &str = "runtime/模仿者小工具.exe";
/// The file v1.0.1's updater insists an update carries; the Rust release keeps a one-line one.
pub const MARKER: &str = "blacklist_detect/__init__.py";
/// The folders the clean-up may delete in; everything else in the folder is left alone.
pub const SWEPT: [&str; 2] = ["runtime", "blacklist_detect"];

/// The arguments the app was given, without the `-m blacklist_detect` v1.0.1's launcher puts first.
pub fn app_args<I: IntoIterator<Item = String>>(args: I) -> Vec<String> {
    let mut args: Vec<String> = args.into_iter().collect();
    if args.len() >= 2 && args[0] == "-m" && args[1] == "blacklist_detect" {
        args.drain(..2);
    }
    args
}

/// The release folder the exe runs from: exe is root\runtime\<name>.exe and root has a launcher.
/// None for a build run from the source tree.
pub fn install_root(exe: &Path) -> Option<PathBuf> {
    let runtime = exe.parent()?;
    if runtime.file_name()? != "runtime" {
        return None;
    }
    let root = runtime.parent()?;
    stage::LAUNCHERS.iter().any(|name| root.join(name).is_file()).then(|| root.to_path_buf())
}

/// What a confirmed start did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Cleaned {
    /// The launcher was told the new version runs (update.check was there).
    pub confirmed: bool,
    /// Files deleted under runtime\ and blacklist_detect\.
    pub files: usize,
    /// Files that could not be deleted (in use, read-only); the next start tries again.
    pub failed: usize,
}

/// The release's files from FILES_LIST, or None when there is no usable list (a build from the
/// source tree, a damaged folder): then nothing is deleted.
pub fn release_files(root: &Path) -> Option<HashSet<String>> {
    let text = std::fs::read_to_string(root.join(FILES_LIST)).ok()?;
    let files: HashSet<String> =
        text.lines().map(|line| line.trim().trim_start_matches('\u{feff}').to_string()).filter(|line| !line.is_empty()).collect();
    // A list without the app's own exe and the list itself is not one this code wrote.
    (files.contains(APP_EXE) && files.contains(FILES_LIST) && files.contains(MARKER)).then_some(files)
}

/// The app started well and reads names: tell the launcher (stage::confirm_started), then delete the old version
/// (update.old) and what the release does not ship. Nothing is deleted while an update is waiting or unconfirmed, so a failed start can still
/// be rolled back. Safe to call on every start; it does nothing once the folder is clean.
pub fn after_good_start(root: &Path, current: &str) -> Cleaned {
    let mut done = Cleaned { confirmed: stage::confirm_started(Some(root), current), ..Cleaned::default() };
    let busy = [STAGED, PARTIAL, PENDING, STARTING].iter().any(|name| root.join(name).exists());
    if busy {
        return done;
    }
    let _ = std::fs::remove_dir_all(root.join(BACKUP));
    if let Some(keep) = release_files(root) {
        // Windows' names ignore case: a file kept under another case than the list's is still the release's.
        let keep: HashSet<String> = keep.iter().map(|rel| rel.to_lowercase()).collect();
        for folder in SWEPT {
            sweep(root, &root.join(folder), &keep, &mut done);
        }
    }
    done
}

fn rel_of(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let parts: Option<Vec<&str>> = rel.components().map(|part| part.as_os_str().to_str()).collect();
    Some(parts?.join("/"))
}

/// Delete every file under folder that keep (in lower case) does not name, then the folders left empty. Links are
/// removed as links, never followed.
fn sweep(root: &Path, folder: &Path, keep: &HashSet<String>, done: &mut Cleaned) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else { return false };
    let mut empty = true;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            empty = false;
            continue;
        };
        if kind.is_dir() {
            if sweep(root, &path, keep, done) {
                let _ = std::fs::remove_dir(&path);
            } else {
                empty = false;
            }
            continue;
        }
        if rel_of(root, &path).is_some_and(|rel| keep.contains(&rel.to_lowercase())) {
            empty = false;
        } else if std::fs::remove_file(&path).is_ok() {
            done.files += 1;
        } else {
            done.failed += 1;
            empty = false;
        }
    }
    empty
}

/// Where v1.0.1 kept its own copy of the OCR models: Paddle could not open a path with
/// Chinese characters, so when the release folder had them and no ASCII short name, v1.0.1 copied its models once to
/// <base>\BlackListDetect\models\<model>, base %LOCALAPPDATA% (else %PROGRAMDATA%). The Rust app reads its models from
/// blacklist_detect\ocr\ wherever the folder is, so after the switch that copy (about 99 MB) only takes room.
pub const V1_MODEL_COPY: [&str; 2] = ["BlackListDetect", "models"];

/// The folders v1.0.1 may have copied its models under, in the order it tried them.
pub fn v1_copy_bases() -> Vec<PathBuf> {
    ["LOCALAPPDATA", "PROGRAMDATA"].iter().filter_map(std::env::var_os).filter(|value| !value.is_empty()).map(PathBuf::from).collect()
}

/// What deleting v1.0.1's model copy did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Dropped {
    /// Files deleted.
    pub files: usize,
    /// Their size in bytes.
    pub bytes: u64,
    /// Files that could not be deleted (in use); the next start tries again.
    pub failed: usize,
}

/// Delete v1.0.1's model copy under each base: in <base>\BlackListDetect\models, every folder that holds a model (an
/// inference.* file), then models\ and BlackListDetect\ when that leaves them empty. Nothing else there is touched,
/// nothing at, under or above data (the player's data folder), and links are never followed. Safe on every start.
pub fn drop_v1_model_copy(bases: &[PathBuf], data: &Path) -> Dropped {
    let mut done = Dropped::default();
    for base in bases {
        let owner = base.join(V1_MODEL_COPY[0]);
        let models = owner.join(V1_MODEL_COPY[1]);
        if overlaps(&models, data) || !is_plain_dir(&owner) || !is_plain_dir(&models) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&models) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir() && !kind.is_symlink()) && holds_a_model(&path) && remove_tree(&path, &mut done)
            {
                let _ = std::fs::remove_dir(&path);
            }
        }
        // remove_dir deletes only an empty folder: whatever else is there keeps both.
        if std::fs::remove_dir(&models).is_ok() {
            let _ = std::fs::remove_dir(&owner);
        }
    }
    done
}

/// A real folder, not a link to one.
fn is_plain_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir() && !meta.file_type().is_symlink())
}

/// v1.0.1 copied a model folder whole: its inference.yml / .json / .pdmodel / .pdiparams sit at its top.
fn holds_a_model(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_file()) && entry.file_name().to_string_lossy().to_lowercase().starts_with("inference.")
        })
    })
}

/// One path is the other or inside it, by Windows' rules (case ignored, either slash).
fn overlaps(a: &Path, b: &Path) -> bool {
    let parts = |path: &Path| -> Vec<String> {
        path.components().map(|part| part.as_os_str().to_string_lossy().to_lowercase()).filter(|part| part != "\\" && part != "/").collect()
    };
    let (a, b) = (parts(a), parts(b));
    let shorter = a.len().min(b.len());
    shorter > 0 && a[..shorter] == b[..shorter]
}

/// Delete every file and folder under folder, links left alone; true when it ends empty.
fn remove_tree(folder: &Path, done: &mut Dropped) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else { return false };
    let mut empty = true;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            empty = false;
            continue;
        };
        if kind.is_symlink() {
            empty = false;
        } else if kind.is_dir() {
            if !(remove_tree(&path, done) && std::fs::remove_dir(&path).is_ok()) {
                empty = false;
            }
        } else {
            let size = entry.metadata().map_or(0, |meta| meta.len());
            let removed = std::fs::remove_file(&path).is_ok() || {
                // A copy kept a read-only mark from the release: clear it and try once more.
                std::fs::metadata(&path).is_ok_and(|meta| {
                    let mut writable = meta.permissions();
                    #[allow(clippy::permissions_set_readonly_false)]
                    writable.set_readonly(false);
                    std::fs::set_permissions(&path, writable).is_ok()
                }) && std::fs::remove_file(&path).is_ok()
            };
            if removed {
                done.files += 1;
                done.bytes += size;
            } else {
                done.failed += 1;
                empty = false;
            }
        }
    }
    empty
}

#[cfg(test)]
#[path = "switchover_tests.rs"]
mod tests;
