//! 分享: a list copied as text and read back by 批量导入, and a warning line's tags and reason.

use super::text::{order_tags, TAGS};
use super::Entry;
pub use crate::import::tags::{is_shared, parse_shared};
pub use common::limits::{OLD_SHARE_MARKS, SHARE_MARK};
use common::text::is_space;

const REASON_MARK: &str = "原因：";

/// An entry's tags as shown, in the catalog's order.
pub fn tag_text(entry: &Entry) -> String {
    order_tags(&entry.tags, &TAGS).join("、")
}

/// What a warning line says of an entry: tags, then the written reason.
pub fn describe_entry(entry: &Entry) -> String {
    let (tags, reason) = (tag_text(entry), entry.reason.trim());
    match (tags.is_empty(), reason.is_empty()) {
        (false, false) => format!("{tags}。原因：{reason}"),
        (true, false) => format!("原因：{reason}"),
        _ => tags,
    }
}

/// 名字，炸房，贴脸，原因：说明, one line per player, under SHARE_MARK.
pub fn share_text(entries: &[Entry]) -> String {
    let mut lines = vec![format!("{SHARE_MARK} {}人", entries.len())];
    for entry in entries {
        let mut bits = vec![entry.name.clone()];
        bits.extend(order_tags(&entry.tags, &TAGS));
        let reason = entry.reason.split(is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
        if !reason.is_empty() {
            bits.push(format!("{REASON_MARK}{reason}"));
        }
        lines.push(bits.join("，"));
    }
    lines.join("\n")
}
