//! The download, the unpacking, and the files kept between starts.

mod common;

use std::io::Write as _;
use std::path::Path;

use data::update::{self, fetch, mirrors, stage, Release, UpdateError, MIRRORS};

fn release(payload: &[u8]) -> Release {
    Release {
        version: "v9.0.0".into(),
        url: format!("{}v9.0.0/BlackListDetect-v9.0.0-update.zip", update::DOWNLOADS),
        sha256: update::sha256_hex(payload),
        size: payload.len() as i64,
        base: "v0.1.0".into(),
        ..Release::default()
    }
}

#[test]
fn the_download_must_match_the_release() {
    let (zips, routes) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let payload = vec![b'x'; 200_000];
    let wanted = release(&payload);
    let mut seen = Vec::new();
    let mut pages = common::Pages::default().with(&wanted.url, Some((200, payload.clone())));
    let path = fetch::download(&wanted, zips.path(), Some(&mut |got, total| seen.push((got, total))), &mut pages, routes.path()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), payload);
    assert_eq!(seen.last(), Some(&(200_000, 200_000)));
    for wrong in [vec![b'y'; 200_000], [payload.as_slice(), b"more"].concat()] {
        let mut pages = common::Pages::default().with(&wanted.url, Some((200, wrong)));
        assert_eq!(fetch::download(&wanted, zips.path(), None, &mut pages, routes.path()), Err(UpdateError::BadDownload));
    }
    assert_eq!(std::fs::read_dir(zips.path()).unwrap().count(), 0);
    // Nothing reachable: said as a failed download.
    let mut pages = common::Pages::default().with(&wanted.url, None);
    assert_eq!(fetch::download(&wanted, zips.path(), None, &mut pages, routes.path()), Err(UpdateError::DownloadFailed));
}

#[test]
fn a_download_that_does_not_match_tries_another_address_and_remembers_it() {
    let (zips, routes) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let payload = vec![b'q'; 3000];
    let wanted = release(&payload);
    let second = format!("{}{}", MIRRORS[1], wanted.url);
    let mut pages = common::Pages::default().with(&wanted.url, Some((200, vec![b'w'; 3000]))).with(&second, Some((200, payload.clone())));
    let path = fetch::download(&wanted, zips.path(), None, &mut pages, routes.path()).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), payload);
    assert_eq!(mirrors::mirrors(routes.path())[0], MIRRORS[1]);
}

#[cfg(unix)]
#[test]
fn a_download_cut_by_a_full_disk_leaves_no_partial_zip() {
    // /dev/full takes the file's place: every write fails as on a disk with no room left.
    let (zips, routes) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let payload = vec![b'z'; 200_000];
    let wanted = release(&payload);
    let target = fetch::zip_path(&wanted, zips.path());
    std::os::unix::fs::symlink("/dev/full", &target).unwrap();
    let mut pages = common::Pages::default().with(&wanted.url, Some((200, payload)));
    assert!(matches!(fetch::download(&wanted, zips.path(), None, &mut pages, routes.path()), Err(UpdateError::Io(_))));
    assert!(std::fs::symlink_metadata(&target).is_err(), "the half-written zip is still there");
}

fn update_zip(path: &Path, extra: &[(&str, &[u8])]) {
    let mut bundle = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let files: &[(&str, &[u8])] = &[
        ("BlackListDetect/blacklist_detect/__init__.py", b"__version__ = \"v9.0.0\"\n"),
        ("BlackListDetect/blacklist_detect/new_part.py", b"NEW = True\n"),
        ("BlackListDetect/模仿者小工具.exe", b"launcher"),
        ("BlackListDetect/使用说明.txt", "新的说明".as_bytes()),
    ];
    for (name, data) in files.iter().chain(extra) {
        bundle.start_file(*name, options).unwrap();
        bundle.write_all(data).unwrap();
    }
    bundle.finish().unwrap();
}

#[test]
fn unpacking_keeps_to_the_app_files() {
    let folder = tempfile::tempdir().unwrap();
    let zipped = folder.path().join("u.zip");
    update_zip(
        &zipped,
        &[
            ("BlackListDetect/../evil.txt", b"no"),
            ("BlackListDetect/blacklist_detect/models/x.bin", b"no"),
            ("BlackListDetect/blacklist_detect/__pycache__/x.pyc", b"no"),
            ("BlackListDetect/runtime/python312.dll", b"no"),
            ("Other/blacklist_detect/x.py", b"no"),
            ("BlackListDetect/黑名单检测.exe", b"old launcher"),
            ("BlackListDetect/runtime/I5黑名单.exe", b"old app"),
            ("BlackListDetect/runtime/模仿者小工具.exe", b"app"),
            ("BlackListDetect/blacklist_detect/C:/x.py", b"no"),
        ],
    );
    let root = folder.path().join("app");
    std::fs::create_dir(&root).unwrap();
    let staged = stage::stage(&zipped, &root, "v9.0.0").unwrap();
    let mut names = Vec::new();
    let mut stack = vec![staged.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry.path().is_dir() {
                stack.push(entry.path());
            } else {
                names.push(entry.path().strip_prefix(&staged).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    names.sort();
    let want = [".version", "blacklist_detect/__init__.py", "blacklist_detect/new_part.py", "runtime/I5黑名单.exe", "runtime/模仿者小工具.exe", "使用说明.txt", "模仿者小工具.exe", "黑名单检测.exe"];
    assert_eq!(names, want);
    assert_eq!(stage::staged_version(Some(&root)), "v9.0.0");
    assert!(!folder.path().join("evil.txt").exists() && !root.join(stage::PARTIAL).exists());
}

#[test]
fn a_zip_without_the_app_or_a_broken_one_leaves_nothing_to_lay_over() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("app");
    std::fs::create_dir(&root).unwrap();
    let empty = folder.path().join("empty.zip");
    zip::ZipWriter::new(std::fs::File::create(&empty).unwrap()).finish().unwrap();
    assert_eq!(stage::stage(&empty, &root, "v9.0.0"), Err(UpdateError::Incomplete));
    let broken = folder.path().join("broken.zip");
    std::fs::write(&broken, b"PK not a zip").unwrap();
    assert_eq!(stage::stage(&broken, &root, "v9.0.0"), Err(UpdateError::Broken));
    assert!(!root.join(stage::STAGED).exists() && !root.join(stage::PARTIAL).exists());
    assert_eq!(stage::staged_version(Some(&root)), "");
}

#[test]
fn an_update_the_launcher_never_lays_over_stops_after_three_restarts() {
    let folder = tempfile::tempdir().unwrap();
    let root = Some(folder.path());
    let tried: Vec<bool> = [1000.0, 1010.0, 1020.0]
        .into_iter()
        .map(|at| {
            stage::confirm_started(root, "v1.0.0");
            stage::note_restart(root, "v1.0.1", at)
        })
        .collect();
    assert_eq!(tried, [true, true, false]);
    // The new version running clears the count; a file that cannot be read goes too.
    stage::confirm_started(root, "v1.0.1");
    assert!(!folder.path().join(stage::TRIES).exists());
    std::fs::write(folder.path().join(stage::TRIES), "{").unwrap();
    stage::confirm_started(root, "v1.0.0");
    assert!(!folder.path().join(stage::TRIES).exists());
    // The launcher's note is read once; update.check and update.old go once the new version runs.
    std::fs::write(folder.path().join(stage::RESULT), " 已更新 \n").unwrap();
    assert_eq!((stage::launcher_result(root), stage::launcher_result(root)), ("已更新".into(), String::new()));
    std::fs::write(folder.path().join(stage::PENDING), "").unwrap();
    std::fs::create_dir(folder.path().join(stage::BACKUP)).unwrap();
    assert!(stage::confirm_started(root, "v1.0.1"));
    assert!(!stage::confirm_started(root, "v1.0.1"));
    // update.old goes only once names can be read (switchover::after_good_start).
    assert!(folder.path().join(stage::BACKUP).exists());
}

/// A mark that cannot be deleted (a folder in its place) keeps the old version: the launcher would put it back.
#[test]
fn the_old_version_stays_while_the_launcher_cannot_be_told() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    std::fs::create_dir_all(root.join(stage::PENDING).join("held")).unwrap();
    std::fs::create_dir(root.join(stage::BACKUP)).unwrap();
    assert!(!stage::confirm_started(Some(root), "v2.0.0"));
    assert!(!data::update::switchover::after_good_start(root, "v2.0.0").confirmed);
    assert!(root.join(stage::BACKUP).exists());
    std::fs::remove_dir_all(root.join(stage::PENDING)).unwrap();
    data::update::switchover::after_good_start(root, "v2.0.0");
    assert!(!root.join(stage::BACKUP).exists());
}

/// v1.0.1's launcher puts the old version back whenever it finds update.check, also under a 2.0 still opening: the mark
/// changes its name as soon as 2.0 runs, and comes back when 2.0 did not open twice.
#[test]
fn opening_twice_after_an_update_leaves_it_and_one_that_never_opens_goes_back() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    assert!(!stage::begin_start(root), "no update, nothing to count");
    assert!(!root.join(stage::STARTING).exists());
    std::fs::write(root.join(stage::PENDING), "v2.0.0").unwrap();
    std::fs::create_dir(root.join(stage::BACKUP)).unwrap();
    assert!(!stage::begin_start(root));
    assert!(!root.join(stage::PENDING).exists(), "a second click's launcher finds nothing to undo");
    // Confirmed: nothing is left to count, and nothing goes back later.
    assert!(stage::confirm_started(Some(root), "v2.0.0"));
    assert!((0..5).all(|_| !stage::begin_start(root)));
    // Never confirmed: two starts, then the launcher finds update.check and update.old as v1.0.1 left them.
    std::fs::write(root.join(stage::PENDING), "v2.0.1").unwrap();
    assert_eq!([stage::begin_start(root), stage::begin_start(root), stage::begin_start(root)], [false, false, true]);
    assert!(root.join(stage::PENDING).exists() && !root.join(stage::STARTING).exists() && root.join(stage::BACKUP).exists());
    // Without the old version there is nothing to go back to.
    std::fs::remove_dir(root.join(stage::BACKUP)).unwrap();
    assert!((0..5).all(|_| !stage::begin_start(root)));
}

#[test]
fn needs_full_compares_with_the_base() {
    let wanted = Release { base: "v0.4.0".into(), ..release(b"x") };
    assert!(wanted.needs_full("v0.3.0") && !wanted.needs_full("v0.4.0"));
}

#[test]
fn an_update_packed_with_lzma_unpacks() {
    // build/make_rust_release.py packs the update with LZMA while its base is below 2 (the 2.0.0 zip is 107 MB as
    // deflate, over the 100 MB limit), the model weights with lc=0 lp=2 pb=2. This zip is that script's own output.
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/update/lzma-update.zip");
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("app");
    std::fs::create_dir(&root).unwrap();
    let staged = stage::stage(&golden, &root, "v9.0.0").unwrap();
    assert_eq!(std::fs::read_to_string(staged.join("blacklist_detect/__init__.py")).unwrap(), "__version__ = \"v9.0.0\"\n");
    let weights = std::fs::read(staged.join("blacklist_detect/ocr/rec/inference.onnx")).unwrap();
    assert_eq!(update::sha256_hex(&weights), "a4c77b84930b0eae854d7fa0c22260781ac335f909ccff1618a310699eef8150", "the weights come out whole");
    assert_eq!(std::fs::read_to_string(staged.join("使用说明.txt")).unwrap(), "新的说明");
}

/// A version.json with one part changed.
fn manifest(change: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
    let url = format!("{}v9.0.0/x.zip", update::DOWNLOADS);
    let mut said = serde_json::json!({"version": "v9.0.0", "update": {"url": url, "sha256": "a".repeat(64), "size": 3}});
    change(&mut said);
    said.to_string().into_bytes()
}

#[test]
fn a_version_json_with_a_part_of_the_wrong_type_is_refused() {
    use serde_json::json;
    assert_eq!(update::read_manifest(&manifest(|_| ())).unwrap().base, "v9.0.0", "without a base it is the version");
    let refused = |change: fn(&mut serde_json::Value)| {
        let text = manifest(change);
        assert_eq!(update::read_manifest(&text), Err(UpdateError::Unreadable), "{}", String::from_utf8_lossy(&text));
    };
    refused(|said| said["version"] = json!("1_0.2"));
    refused(|said| said["version"] = json!(9));
    refused(|said| said["version"] = json!(["v9.0.0"]));
    refused(|said| said["base"] = json!(["v0.1.0"]));
    refused(|said| said["notes"] = json!("one text"));
    refused(|said| said["mirrors"] = json!([3]));
    refused(|said| said["update"]["size"] = json!("3"));
    refused(|said| said["update"]["size"] = json!(true));
    refused(|said| said["update"]["url"] = json!(null));
}

#[test]
fn a_signature_with_anything_else_in_it_is_refused() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/update");
    let manifest = std::fs::read(folder.join("version.json")).unwrap();
    let signature = std::fs::read_to_string(folder.join("version.json.sig")).unwrap();
    let signature = signature.trim();
    assert!(update::verify(&manifest, &format!(" {signature}\r\n"), None));
    let (start, end) = signature.split_at(10);
    for junk in ["!", "\n", " ", "="] {
        assert!(!update::verify(&manifest, &format!("{start}{junk}{end}"), None), "{junk:?}");
    }
}

#[test]
fn a_mirrors_json_that_does_not_read_counts_as_none() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(update::MIRROR_FILE);
    let (good, usual) = ("https://ghproxy.net/", MIRRORS.map(str::to_string).to_vec());
    let odd = [
        format!(r#"{{"preferred": "{good}""#),
        format!(r#"{{"preferred": "{good}", "listed": "https://a.example/"}}"#),
        format!(r#"{{"preferred": "{good}", "listed": ["https://a.example/", 3]}}"#),
        r#"{"preferred": 3, "listed": ["https://a.example/"]}"#.to_string(),
    ];
    for text in odd {
        std::fs::write(&path, &text).unwrap();
        assert_eq!(mirrors::mirrors(folder.path()), usual, "{text}");
        // The next route that works is kept as if there were no file.
        mirrors::remember(folder.path(), good, &[]);
        assert_eq!(mirrors::mirrors(folder.path())[0], good, "{text}");
        assert_eq!(mirrors::mirrors(folder.path()).len(), MIRRORS.len(), "{text}");
    }
}

#[test]
fn an_update_tries_that_does_not_read_counts_no_restart() {
    let folder = tempfile::tempdir().unwrap();
    let (root, path) = (Some(folder.path()), folder.path().join(stage::TRIES));
    // As the Python app writes it.
    std::fs::write(&path, r#"{"version": "v9.0.0", "count": 2, "at": 1000.0}"#).unwrap();
    assert!(!stage::note_restart(root, "v9.0.0", 1010.0));
    let odd = [
        r#"{"version": "v9.0.0", "count": 2"#,
        r#"{"version": "v9.0.0", "count": "2", "at": 1000.0}"#,
        r#"{"version": "v9.0.0", "count": 2, "at": "1000.0"}"#,
        r#"{"version": ["v9.0.0"], "count": 2, "at": 1000.0}"#,
        "[]",
        "3",
    ];
    for text in odd {
        std::fs::write(&path, text).unwrap();
        assert!(stage::note_restart(root, "v9.0.0", 1010.0), "{text}");
        assert!(stage::note_restart(root, "v9.0.0", 1020.0), "{text}");
        assert!(!stage::note_restart(root, "v9.0.0", 1030.0), "{text}");
        std::fs::write(&path, text).unwrap();
        stage::confirm_started(root, "v1.0.0");
        assert!(!path.exists(), "{text}");
    }
}

/// A full disk is no broken update.
#[cfg(target_os = "linux")]
#[test]
fn a_full_disk_while_unpacking_is_not_called_a_broken_update() {
    let folder = tempfile::tempdir().unwrap();
    let zip = folder.path().join("update.zip");
    let mut bundle = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    for name in ["BlackListDetect/blacklist_detect/__init__.py", "BlackListDetect/blacklist_detect/x"] {
        bundle.start_file(name, options).unwrap();
        bundle.write_all(b"v = 1").unwrap();
    }
    bundle.finish().unwrap();
    // The release folder on a disk of 8 KB, when this can be mounted (it can as root).
    let root = folder.path().join("app");
    std::fs::create_dir(&root).unwrap();
    let mounted = std::process::Command::new("mount").args(["-t", "tmpfs", "-o", "size=8k", "tmpfs"]).arg(&root).output();
    if !mounted.is_ok_and(|done| done.status.success()) {
        return;
    }
    std::fs::write(root.join("fill"), [0u8; 8192]).unwrap();
    let staged = stage::stage(&zip, &root, "v9.0.0");
    let _ = std::process::Command::new("umount").arg(&root).status();
    assert!(matches!(staged, Err(UpdateError::Io(_))), "{staged:?}");
}

/// version.json for `version` at `prefix`, signed with a throwaway key.
fn publishes(pages: common::Pages, prefix: &str, version: &str) -> common::Pages {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use ed25519_dalek::Signer as _;
    let url = format!("{}{version}/x.zip", update::DOWNLOADS);
    let manifest = serde_json::json!({
        "version": version, "base": "v1.0.1", "update": { "url": url, "sha256": "a".repeat(64), "size": 3 }
    })
    .to_string()
    .into_bytes();
    let signature = STANDARD.encode(ed25519_dalek::SigningKey::from_bytes(&[7; 32]).sign(&manifest).to_bytes());
    let at = format!("{prefix}{}", update::MANIFEST_URL);
    pages.with(&format!("{at}.sig"), Some((200, signature.into_bytes()))).with(&at, Some((200, manifest)))
}

/// The proxy that worked last is asked first; one that kept an old version.json hid every update behind it.
#[test]
fn an_address_that_is_behind_does_not_hide_an_update() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let key = STANDARD.encode(ed25519_dalek::SigningKey::from_bytes(&[7; 32]).verifying_key().to_bytes());
    let found = |folder: &Path, pages: &mut common::Pages| {
        fetch::fetch_release(pages, "v2.0.0", folder, Some(&key)).map(|found| found.map(|release| release.version))
    };
    let folder = tempfile::tempdir().unwrap();
    mirrors::remember(folder.path(), MIRRORS[2], &[]);
    let mut pages = publishes(publishes(common::Pages::default(), MIRRORS[2], "v2.0.0"), "", "v2.0.1");
    assert_eq!(found(folder.path(), &mut pages), Ok(Some("v2.0.1".into())));
    assert_eq!(mirrors::mirrors(folder.path())[0], "", "the address that has it is asked first from now on");
    // Up to date: one more address is asked and no third, whatever it says; the first that answered stays first.
    for other in [Some((404, Vec::new())), Some((200, b"<html>".to_vec())), None] {
        mirrors::remember(folder.path(), MIRRORS[2], &[]);
        let mut pages = publishes(common::Pages::default(), MIRRORS[2], "v2.0.0").with(update::MANIFEST_URL, other);
        pages = publishes(pages, MIRRORS[1], "v2.0.1");
        assert_eq!(found(folder.path(), &mut pages), Ok(None));
        assert!(!pages.asked.iter().any(|url| url.starts_with(MIRRORS[1])), "{:?}", pages.asked);
        assert_eq!(mirrors::mirrors(folder.path())[0], MIRRORS[2]);
    }
}

/// What the launcher of v1.0.1 does as it is clicked (its Updates.Run; an update never replaces it, so this is the one
/// every friend has): true when it put the old version back.
fn v101_launcher(root: &Path) -> bool {
    fn under(top: &Path, dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry.path().is_dir() {
                under(top, &entry.path(), out);
            } else {
                out.push(entry.path().strip_prefix(top).unwrap().to_path_buf());
            }
        }
    }
    let files = |dir: &Path| {
        let mut out = Vec::new();
        under(dir, dir, &mut out);
        out
    };
    let (staged, backup, pending) = (root.join(stage::STAGED), root.join(stage::BACKUP), root.join(stage::PENDING));
    let lay = |from: &Path, to: &Path| {
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::rename(from, to).unwrap();
    };
    if staged.is_dir() {
        let _ = std::fs::remove_dir_all(&backup);
        std::fs::create_dir(&backup).unwrap();
        std::fs::rename(staged.join(stage::VERSION_FILE), &pending).unwrap();
        let mut added = String::new();
        for rel in files(&staged) {
            if root.join(&rel).exists() {
                lay(&root.join(&rel), &backup.join(&rel));
            } else {
                added += &format!("{}\n", rel.display());
            }
            lay(&staged.join(&rel), &root.join(&rel));
        }
        std::fs::write(backup.join(".added"), added).unwrap();
        std::fs::remove_dir_all(&staged).unwrap();
        return false;
    }
    if !pending.exists() {
        return false;
    }
    if backup.is_dir() {
        for rel in std::fs::read_to_string(backup.join(".added")).unwrap().lines() {
            std::fs::remove_file(root.join(rel)).unwrap();
        }
        std::fs::remove_file(backup.join(".added")).unwrap();
        files(&backup).iter().for_each(|rel| lay(&backup.join(rel), &root.join(rel)));
        std::fs::remove_dir_all(&backup).unwrap();
    }
    std::fs::remove_file(&pending).unwrap();
    true
}

/// A v1.0.1 folder with 2.0 waiting in update.new.
fn about_to_switch() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("app");
    std::fs::create_dir_all(root.join("runtime")).unwrap();
    std::fs::create_dir_all(root.join("blacklist_detect")).unwrap();
    std::fs::write(root.join("runtime/模仿者小工具.exe"), "python").unwrap();
    std::fs::write(root.join("runtime/python311.dll"), "python").unwrap();
    std::fs::write(root.join("blacklist_detect/__init__.py"), "v1.0.1").unwrap();
    let list = "runtime/模仿者小工具.exe\nblacklist_detect/__init__.py\nblacklist_detect/files.txt\nblacklist_detect/new_part.py\n";
    let zipped = folder.path().join("u.zip");
    update_zip(&zipped, &[("BlackListDetect/runtime/模仿者小工具.exe", b"rust"), ("BlackListDetect/blacklist_detect/files.txt", list.as_bytes())]);
    stage::stage(&zipped, &root, "v9.0.0").unwrap();
    folder
}

/// Each way the first start after an update can go, with the launcher friends have: a good update stays, a bad one goes.
#[test]
fn every_first_start_after_an_update_ends_on_a_version_that_works() {
    use data::update::switchover::after_good_start;
    let app = |root: &Path| std::fs::read_to_string(root.join("runtime/模仿者小工具.exe")).unwrap();
    let marks = |root: &Path| [stage::PENDING, stage::STARTING].map(|name| root.join(name).exists());

    // Normal: it opens, names are read, and the old version goes.
    let folder = about_to_switch();
    let root = &folder.path().join("app");
    assert!(!v101_launcher(root) && !stage::begin_start(root));
    assert!(stage::confirm_started(Some(root), "v9.0.0"));
    after_good_start(root, "v9.0.0");
    assert!(!v101_launcher(root) && !stage::begin_start(root), "the next start finds nothing to do");
    assert_eq!((app(root).as_str(), marks(root)), ("rust", [false, false]));
    assert!(!root.join(stage::BACKUP).exists() && !root.join("runtime/python311.dll").exists());

    // The icon clicked again while it opens: the second launcher leaves it, and it is confirmed.
    let folder = about_to_switch();
    let root = &folder.path().join("app");
    assert!(!v101_launcher(root) && !stage::begin_start(root));
    assert!(!v101_launcher(root), "a good update is not undone");
    assert!(stage::confirm_started(Some(root), "v9.0.0"));
    assert_eq!(app(root), "rust");

    // The power goes while it opens: the next start goes on with it.
    let folder = about_to_switch();
    let root = &folder.path().join("app");
    assert!(!v101_launcher(root) && !stage::begin_start(root));
    assert!(!v101_launcher(root) && !stage::begin_start(root));
    assert!(stage::confirm_started(Some(root), "v9.0.0"));
    assert_eq!(app(root), "rust");

    // It opens but cannot read names (models missing): it is kept, and so is every file of the old version.
    let folder = about_to_switch();
    let root = &folder.path().join("app");
    assert!(!v101_launcher(root) && !stage::begin_start(root));
    assert!(stage::confirm_started(Some(root), "v9.0.0"));
    assert!(!v101_launcher(root));
    assert_eq!(std::fs::read_to_string(root.join(stage::BACKUP).join("runtime/模仿者小工具.exe")).unwrap(), "python");
    assert!(root.join("runtime/python311.dll").exists());

    // It crashes before it can count its starts (an exe that does not run): back at the next click.
    let folder = about_to_switch();
    let root = &folder.path().join("app");
    assert!(!v101_launcher(root) && v101_launcher(root));
    assert_eq!((app(root).as_str(), marks(root)), ("python", [false, false]));

    // It crashes at every start, later than that: two tries, and the third hands it back to the launcher.
    let folder = about_to_switch();
    let root = &folder.path().join("app");
    for hands_back in [false, false, true] {
        assert!(!v101_launcher(root));
        assert_eq!(stage::begin_start(root), hands_back);
    }
    assert!(v101_launcher(root));
    assert_eq!((app(root).as_str(), marks(root)), ("python", [false, false]));
    assert!(!root.join("blacklist_detect/new_part.py").exists());
}

/// update.check held for a moment as 2.0 starts (an antivirus looks at it): the launcher of v1.0.1 would undo the update.
#[test]
fn a_mark_held_for_a_moment_is_let_go_while_the_app_starts() {
    let folder = tempfile::tempdir().unwrap();
    let pending = folder.path().join(stage::PENDING);
    std::fs::create_dir_all(pending.join("held")).unwrap();
    std::fs::create_dir(folder.path().join(stage::BACKUP)).unwrap();
    let held = pending.clone();
    let lets_go = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        std::fs::remove_dir(held.join("held")).unwrap();
        std::fs::remove_dir(&held).unwrap();
        std::fs::write(&held, "v2.0.0").unwrap();
    });
    assert!(!stage::begin_start(folder.path()));
    lets_go.join().unwrap();
    assert!(!pending.exists());
    assert!(stage::unconfirmed(folder.path()) && stage::confirm_started(Some(folder.path()), "v2.0.0"));
    assert!(!stage::unconfirmed(folder.path()));
}
