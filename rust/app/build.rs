use std::path::Path;

/// The app's version has one home, blacklist_detect/__init__.py's `__version__` (the release commit bumps it): the exe
/// reports it, so a release never offers itself as an update.
fn app_version() -> String {
    let init = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../blacklist_detect/__init__.py");
    println!("cargo:rerun-if-changed={}", init.display());
    let text = std::fs::read_to_string(&init).unwrap_or_else(|error| panic!("{}: {error}", init.display()));
    text.lines()
        .find_map(|line| line.strip_prefix("__version__ = \"")?.strip_suffix('"').map(str::to_string))
        .unwrap_or_else(|| panic!("{}: no __version__ line", init.display()))
}

fn main() {
    println!("cargo:rustc-env=APP_VERSION={}", app_version());
    slint_build::compile("ui/all.slint").expect("ui/all.slint compiles");
}
