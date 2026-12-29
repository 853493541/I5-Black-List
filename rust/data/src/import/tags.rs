//! The 标签 and 原因 rules importing uses, and its 分享 format.

use std::sync::LazyLock;

use regex::Regex;

pub use common::limits::{MAX_NAME, MAX_NOTE, MAX_TAG, OLD_SHARE_MARKS, SHARE_MARK, TAGS};
use super::text::{clean_stored_name, fold, head, splitlines};

const REASON_MARK: &str = "原因：";

/// A 标签 as kept: no separators or spaces, at most MAX_TAG characters; 其他 is no 标签.
pub fn clean_tag(raw: &str) -> String {
    let text: String = raw.trim().chars().filter(|ch| !",，、:： \t\r\n".contains(*ch)).collect();
    if text.is_empty() || text == "其他" {
        return String::new();
    }
    head(&text, MAX_TAG).to_string()
}

/// The catalog's 标签 first, in its order, then the rest.
pub fn order_tags<S: AsRef<str>>(tags: &[S], catalog: &[String]) -> Vec<String> {
    let mut chosen: Vec<String> = catalog.iter().filter(|tag| tags.iter().any(|t| t.as_ref() == *tag)).cloned().collect();
    for tag in tags {
        if !chosen.iter().any(|c| c == tag.as_ref()) {
            chosen.push(tag.as_ref().to_string());
        }
    }
    chosen
}

/// Whether text is a paste copied with 分享.
pub fn is_shared(text: &str) -> bool {
    splitlines(text).iter().any(|line| {
        let line = line.trim();
        line.starts_with(SHARE_MARK) || OLD_SHARE_MARKS.iter().any(|mark| line.starts_with(mark))
    })
}

static COMMA: LazyLock<Regex> = LazyLock::new(|| Regex::new("[,，]").unwrap());

/// The players of a 分享 paste, as (name, 标签, 原因), each once: every part before 原因： is a 标签.
pub fn parse_shared(text: &str) -> Vec<(String, Vec<String>, String)> {
    let mut rows = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for raw in splitlines(text) {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = COMMA.split(line).map(str::trim).collect();
        let name = head(&clean_stored_name(parts[0]), MAX_NAME).to_string();
        let key = fold(&name);
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        let mut tags: Vec<String> = Vec::new();
        let mut reason = String::new();
        for (index, part) in parts.iter().enumerate().skip(1) {
            if let Some(after) = part.strip_prefix(REASON_MARK) {
                let mut joined = vec![after];
                joined.extend(&parts[index + 1..]);
                reason = joined.join("，").trim().to_string();
                break;
            }
            let tag = clean_tag(part);
            if !tag.is_empty() && !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        rows.push((name, tags, head(&reason, MAX_NOTE).to_string()));
    }
    rows
}

/// Two 原因 as one, none said twice.
pub fn merge_reason(old: &str, new: &str) -> String {
    let (old, new) = (old.trim(), new.trim());
    if new.is_empty() || old.contains(new) {
        return old.to_string();
    }
    if old.is_empty() || new.contains(old) {
        return head(new, MAX_NOTE).to_string();
    }
    head(&format!("{old}；{new}"), MAX_NOTE).to_string()
}

static SEPARATORS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[,，、:：\s]+").unwrap());

/// The known 标签 in a text; the text stays the 原因 unless it is only 标签.
pub fn tags_and_reason(text: &str, catalog: &[String]) -> (Vec<String>, String) {
    let joined: String = splitlines(text).into_iter().map(str::trim).collect();
    let raw = joined.trim();
    if raw.is_empty() {
        return (Vec::new(), String::new());
    }
    let mut by_length: Vec<&String> = catalog.iter().collect();
    by_length.sort_by_key(|tag| std::cmp::Reverse(tag.chars().count()));
    let mut found: Vec<String> = Vec::new();
    for tag in by_length {
        if !tag.is_empty() && raw.contains(tag.as_str()) && !found.contains(tag) {
            found.push(tag.clone());
        }
    }
    let ordered = order_tags(&found, catalog);
    let mut stripped = raw.to_string();
    for tag in &ordered {
        stripped = stripped.replace(tag.as_str(), "");
    }
    if SEPARATORS.replace_all(&stripped, "").is_empty() {
        return (ordered, String::new());
    }
    (ordered, head(raw, MAX_NOTE).to_string())
}
