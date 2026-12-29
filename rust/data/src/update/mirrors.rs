//! Where to fetch from, and the route that worked last, kept in mirrors.json beside the settings.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{good_mirror, MIRRORS, MIRROR_FILE};

/// mirrors.json: the address prefix that worked last ("" is GitHub itself), and the proxies a release named.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Saved {
    preferred: String,
    listed: Vec<String>,
}

/// What mirrors.json says; a file that is missing or does not read says nothing.
fn saved(folder: &Path) -> Saved {
    std::fs::read(folder.join(MIRROR_FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Where to try, in order: the one that worked last, MIRRORS as listed, then any a release named.
pub fn mirrors(folder: &Path) -> Vec<String> {
    let mut order: Vec<String> = MIRRORS.iter().map(|prefix| prefix.to_string()).collect();
    let Saved { preferred, listed } = saved(folder);
    for prefix in listed {
        if good_mirror(&prefix) && !order.contains(&prefix) {
            order.push(prefix);
        }
    }
    if let Some(at) = order.iter().position(|prefix| *prefix == preferred) {
        order.remove(at);
        order.insert(0, preferred);
    }
    order
}

/// Remember the route that worked, and the proxies a release named (none named: the ones already listed stay).
/// A file that cannot be written is let go: the next check only tries the addresses in their usual order.
pub fn remember(folder: &Path, preferred: &str, listed: &[String]) {
    let mut listed = if listed.is_empty() { saved(folder).listed } else { listed.to_vec() };
    listed.retain(|item| good_mirror(item));
    let Ok(text) = serde_json::to_string(&Saved { preferred: preferred.to_string(), listed }) else { return };
    if std::fs::create_dir_all(folder).is_ok() {
        let _ = std::fs::write(folder.join(MIRROR_FILE), text);
    }
}
