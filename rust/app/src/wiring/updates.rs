//! The look for a new version on a thread of its own, its answer picked up by the runner.

use super::stubs::UpdateCheck;
use data::update::fetch::{fetch_release, Http};
use data::update::{Release, UpdateError};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

/// What a look found: a newer release, none, or why it could not tell.
pub type Found = Result<Option<Release>, UpdateError>;

/// Makes the connection on the look's thread (the real one, or a fake in tests).
pub type Connect = Box<dyn Fn() -> Box<dyn Http + Send> + Send + Sync>;

pub struct NetUpdate {
    version: String,
    /// Holds mirrors.json (the data folder).
    folder: PathBuf,
    connect: std::sync::Arc<Connect>,
    running: Option<Receiver<Found>>,
}

impl NetUpdate {
    pub fn new(version: &str, folder: PathBuf, connect: Connect) -> NetUpdate {
        NetUpdate { version: version.into(), folder, connect: std::sync::Arc::new(connect), running: None }
    }

    /// The real network, as `BlackListDetect/<version>`.
    pub fn online(version: &str, folder: PathBuf) -> NetUpdate {
        NetUpdate::new(version, folder, connect(version))
    }
}

/// The update's network, as `BlackListDetect/<version>`, through Windows' proxy when one is set (as v1.0.1's requests
/// went): read again at every look, so a proxy turned on later counts.
pub fn connect(version: &str) -> Connect {
    let agent = version.to_string();
    Box::new(move || {
        let (proxy, bypass) = system_proxy();
        Box::new(data::update::net::Net::with_proxy(&agent, proxy.as_deref(), bypass.as_deref()))
    })
}

/// Windows' own proxy, and the hosts Internet Settings say it is not used for.
#[cfg(windows)]
fn system_proxy() -> (Option<String>, Option<String>) {
    let (enabled, server, bypass) = win::proxy::internet_settings();
    let proxy = data::update::net::system_proxy(enabled, &server);
    let bypass = (proxy.is_some() && !bypass.trim().is_empty()).then_some(bypass);
    (proxy, bypass)
}

#[cfg(not(windows))]
fn system_proxy() -> (Option<String>, Option<String>) {
    (None, None)
}

impl UpdateCheck for NetUpdate {
    fn check(&mut self) -> bool {
        if self.running.is_some() {
            return false;
        }
        let (sender, answer) = channel();
        let (version, folder, connect) = (self.version.clone(), self.folder.clone(), self.connect.clone());
        let started = std::thread::Builder::new().name("UpdateCheck".into()).spawn(move || {
            let mut http = connect();
            let _ = sender.send(fetch_release(http.as_mut(), &version, &folder, None));
        });
        if started.is_err() {
            return false;
        }
        self.running = Some(answer);
        true
    }

    fn poll(&mut self) -> Option<Found> {
        let found = self.running.as_ref()?.try_recv();
        match found {
            Ok(found) => {
                self.running = None;
                Some(found)
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.running = None;
                Some(Err(UpdateError::NoConnection))
            }
        }
    }
}

/// What the download of an update says as it goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Install {
    /// Bytes got of the whole.
    Progress(i64, i64),
    /// Downloaded and laid out in the install folder's update.new: restart into it.
    Staged,
    Failed(UpdateError),
}

/// Downloads `release` into `<data>/updates` and stages it in the release folder, on a thread of its own.
pub fn install(release: Release, data_root: PathBuf, install_root: PathBuf, connect: Connect) -> Receiver<Install> {
    let (sender, events) = channel();
    // Already downloaded and not yet restarted into: restart now, with nothing fetched again.
    if data::update::stage::staged_version(Some(&install_root)) == release.version {
        let _ = sender.send(Install::Staged);
        return events;
    }
    let _ = std::thread::Builder::new().name("UpdateDownload".into()).spawn(move || {
        let mut http = connect();
        let progress_to = sender.clone();
        let mut progress = move |got: i64, total: i64| {
            let _ = progress_to.send(Install::Progress(got, total));
        };
        let folder = data_root.join("updates");
        let done = data::update::fetch::download(&release, &folder, Some(&mut progress), http.as_mut(), &data_root).and_then(|zip| {
            let staged = data::update::stage::stage(&zip, &install_root, &release.version);
            // The zip (up to 100 MB) goes, unpacked or not: a next try fetches its own, and a full disk needs the room.
            let _ = std::fs::remove_file(&zip);
            staged
        });
        let _ = sender.send(match done {
            Ok(_) => Install::Staged,
            Err(error) => Install::Failed(error),
        });
    });
    events
}

/// Starts the launcher, which waits for this app to end, lays the update over and opens it (restart_into_update).
pub fn restart_into_update(install_root: &std::path::Path, background: bool) -> bool {
    let Some(launcher) = common::names::launcher_in(install_root) else { return false };
    let mut command = std::process::Command::new(launcher);
    command.args(["--wait-pid", &std::process::id().to_string()]).current_dir(install_root);
    if background {
        command.arg("--background");
    }
    command.env_clear().envs(common::paths::child_env()).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::update::fetch::{HttpError, Response};

    struct Missing;

    impl Http for Missing {
        fn get(&mut self, _url: &str) -> Result<Response, HttpError> {
            Ok(Response { status: 404, body: Vec::new() })
        }
        fn stream(&mut self, _url: &str, _chunk: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), HttpError> {
            Err(HttpError("404".into()))
        }
    }

    fn wait(update: &mut NetUpdate) -> Found {
        for _ in 0..500 {
            if let Some(found) = update.poll() {
                return found;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the look never answered");
    }

    /// A version already staged in update.new is restarted into, not downloaded again.
    #[test]
    fn a_staged_version_is_not_downloaded_again() {
        let dir = tempfile::tempdir().unwrap();
        let staged = dir.path().join("app").join(data::update::stage::STAGED);
        std::fs::create_dir_all(&staged).unwrap();
        std::fs::write(staged.join(data::update::stage::VERSION_FILE), "9.9.9").unwrap();
        let release = Release { version: "9.9.9".into(), url: "a.zip".into(), size: 10, ..Release::default() };
        let events = install(release, dir.path().join("data"), dir.path().join("app"), Box::new(|| panic!("fetched again")));
        assert_eq!(events.iter().collect::<Vec<_>>(), vec![Install::Staged]);
        // Another version waiting there is no help: that one is downloaded.
        let other = Release { version: "9.9.10".into(), url: "a.zip".into(), size: 10, ..Release::default() };
        let events = install(other, dir.path().join("data"), dir.path().join("app"), Box::new(|| Box::new(Missing)));
        assert!(matches!(events.iter().last(), Some(Install::Failed(_))));
    }

    #[test]
    fn a_download_that_fails_says_so_and_stages_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let release = Release { version: "9.9.9".into(), url: "a.zip".into(), size: 10, ..Release::default() };
        let events = install(release, dir.path().join("data"), dir.path().join("app"), Box::new(|| Box::new(Missing)));
        let said: Vec<Install> = events.iter().collect();
        assert!(matches!(said.last(), Some(Install::Failed(_))), "{said:?}");
        assert!(!dir.path().join("app").join("update.new").exists());
    }

    /// Every address answers with the same zip.
    struct Serves(Vec<u8>);

    impl Http for Serves {
        fn get(&mut self, _url: &str) -> Result<Response, HttpError> {
            Ok(Response { status: 200, body: self.0.clone() })
        }
        fn stream(&mut self, _url: &str, chunk: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), HttpError> {
            for part in self.0.chunks(1000) {
                if !chunk(part) {
                    break;
                }
            }
            Ok(())
        }
    }

    fn update_zip() -> Vec<u8> {
        use std::io::Write as _;
        let mut bundle = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in [("BlackListDetect/blacklist_detect/__init__.py", "v = 1\n"), ("BlackListDetect/使用说明.txt", "说明")] {
            bundle.start_file(name, options).unwrap();
            bundle.write_all(data.as_bytes()).unwrap();
        }
        bundle.finish().unwrap().into_inner()
    }

    #[test]
    fn a_staged_update_leaves_no_zip_in_the_data_folder() {
        // Once update.new is laid out, the downloaded zip (up to 100 MB) goes.
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("app")).unwrap();
        let payload = update_zip();
        let release = Release {
            version: "9.9.9".into(),
            url: "a.zip".into(),
            sha256: data::update::sha256_hex(&payload),
            size: payload.len() as i64,
            ..Release::default()
        };
        let events = install(release, dir.path().join("data"), dir.path().join("app"), Box::new(move || Box::new(Serves(payload.clone()))));
        let said: Vec<Install> = events.iter().collect();
        assert_eq!(said.last(), Some(&Install::Staged), "{said:?}");
        assert!(dir.path().join("app").join("update.new").join("使用说明.txt").is_file());
        let left: Vec<_> = std::fs::read_dir(dir.path().join("data").join("updates")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(left.is_empty(), "left behind: {left:?}");
    }

    #[test]
    fn an_update_that_does_not_unpack_leaves_no_zip_and_says_what_went_wrong() {
        // A file where the release folder should be: nothing can be written there, and the zip itself is whole.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("app"), "").unwrap();
        let payload = update_zip();
        let release = Release {
            version: "9.9.9".into(),
            url: "a.zip".into(),
            sha256: data::update::sha256_hex(&payload),
            size: payload.len() as i64,
            ..Release::default()
        };
        let events = install(release, dir.path().join("data"), dir.path().join("app"), Box::new(move || Box::new(Serves(payload.clone()))));
        assert!(matches!(events.iter().last(), Some(Install::Failed(UpdateError::Io(_)))));
        assert_eq!(std::fs::read_dir(dir.path().join("data").join("updates")).unwrap().count(), 0);
    }

    #[test]
    fn one_look_at_a_time_and_no_release_is_no_offer() {
        let dir = tempfile::tempdir().unwrap();
        let mut update = NetUpdate::new("1.0.0", dir.path().to_path_buf(), Box::new(|| Box::new(Missing)));
        assert!(update.poll().is_none());
        assert!(update.check());
        assert!(!update.check(), "a second look waits for the first");
        assert_eq!(wait(&mut update), Ok(None));
        assert!(update.check(), "done: the next look may start");
        assert_eq!(wait(&mut update), Ok(None));
    }
}
