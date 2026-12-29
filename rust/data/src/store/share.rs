//! 分享: a list copied as text and read back by 批量添加, and a warning line's tags and reason.

use super::text::{clean_tag, fold, kept_name, kept_note, order_tags, TAGS};
use super::Entry;
pub use common::limits::{OLD_SHARE_MARKS, SHARE_MARK};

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
        let reason = entry.reason.split_whitespace().collect::<Vec<_>>().join(" ");
        if !reason.is_empty() {
            bits.push(format!("{REASON_MARK}{reason}"));
        }
        lines.push(bits.join("，"));
    }
    lines.join("\n")
}

/// Whether a text is a list copied by 分享, by this version or an older one.
pub fn is_shared(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        line.starts_with(SHARE_MARK) || OLD_SHARE_MARKS.iter().any(|m| line.starts_with(m))
    })
}

/// (name, tags, reason) for each line; every part before 原因： is a tag.
pub fn parse_shared(text: &str) -> Vec<(String, Vec<String>, String)> {
    let mut rows = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split([',', '，']).map(str::trim).collect();
        let name = kept_name(parts[0]);
        let key = fold(&name);
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let (mut tags, mut reason) = (Vec::new(), String::new());
        for (index, part) in parts.iter().enumerate().skip(1) {
            if let Some(rest) = part.strip_prefix(REASON_MARK) {
                let mut all = vec![rest];
                all.extend(&parts[index + 1..]);
                reason = all.join("，");
                break;
            }
            let tag = clean_tag(part);
            if !tag.is_empty() && !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        rows.push((name, tags, kept_note(&reason)));
    }
    rows
}
