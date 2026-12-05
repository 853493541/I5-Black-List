//! The still a preview opens on: the scene's poster (build/theme_posters.py draws them), 经典's for one this version
//! does not have.
// stub: stage. The stage package feeds live frames into the dialogs' `frame` later; until then, and for the still a
// dialog opens on, the poster from blacklist_detect/assets/posters. The app's packaging decides where they ship.

use std::path::PathBuf;

use slint::Image;

use super::{known, shown, SCENES};

/// Where the posters are (ui_love_pick.POSTERS, the app's own assets\posters): BLACKLIST_DETECT_POSTERS, else the
/// installed app's assets as the sounds find them, else this checkout's.
pub fn folder() -> PathBuf {
    let installed = app::wiring::assemble::assets_dir(app::wiring::startup::install_root().as_deref());
    folder_from(std::env::var_os("BLACKLIST_DETECT_POSTERS").map(PathBuf::from), &installed, source_folder())
}

/// The first of: the folder named, the assets' posters when there are any, the source's.
pub fn folder_from(named: Option<PathBuf>, assets: &std::path::Path, source: PathBuf) -> PathBuf {
    named.or_else(|| Some(assets.join("posters")).filter(|posters| posters.is_dir())).unwrap_or(source)
}

/// The posters in this checkout, for a copy run from source.
fn source_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../blacklist_detect/assets/posters")
}

/// The scene's poster; an empty image when it cannot be read.
pub fn poster(key: &str) -> Image {
    let key = if known(shown(key)) { shown(key) } else { SCENES[0].0 };
    Image::load_from_path(&folder().join(format!("{key}.jpg"))).unwrap_or_default()
}
