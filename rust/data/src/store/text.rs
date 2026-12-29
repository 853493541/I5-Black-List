//! Names, tags and hotkeys as the store keeps them, and the 场景 keys.

use common::limits::MAX_TAG;
use common::text::head;
pub use common::limits::{MAX_NAME, MAX_NOTE, SCENE_KEYS, TAGS};
pub use common::text::{clean_stored_name, fold, normalize_text as normalize, split_ellipsis, strip_noise, MIN_PREFIX_CHARS};

/// A scene that was replaced is its replacement.
pub fn shown(key: &str) -> String {
    if key == "champagne" { "angel".into() } else { key.into() }
}

/// One name, or one name cut short (MIN_PREFIX_CHARS or more of it left).
pub fn same_person(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let (short, long) = if left.chars().count() <= right.chars().count() { (left, right) } else { (right, left) };
    short.chars().count() >= MIN_PREFIX_CHARS && long.starts_with(short)
}

/// A tag as it is kept: no separators or spaces, short. "" for one that is none (其他 is not a tag).
pub fn clean_tag(raw: &str) -> String {
    let text: String = raw.trim().chars().filter(|c| !",，、:： \t\r\n".contains(*c)).collect();
    if text.is_empty() || text == "其他" { String::new() } else { head(&text, MAX_TAG).into() }
}

/// The catalog's tags first, in its order, then the rest.
pub fn order_tags<S: AsRef<str>>(tags: &[String], catalog: &[S]) -> Vec<String> {
    let mut chosen: Vec<String> = catalog.iter().map(|t| t.as_ref().to_string()).filter(|t| tags.contains(t)).collect();
    for tag in tags {
        if !chosen.contains(tag) {
            chosen.push(tag.clone());
        }
    }
    chosen
}

/// Tags and a reason as an entry keeps them: each tag once, in the catalog's order.
pub fn coerce_tags(tags: &[String], reason: &str) -> (Vec<String>, String) {
    let mut picked: Vec<String> = Vec::new();
    for raw in tags {
        let tag = clean_tag(raw);
        if !tag.is_empty() && !picked.contains(&tag) {
            picked.push(tag);
        }
    }
    (order_tags(&picked, &TAGS), kept_note(reason))
}

/// A 嘉宾's 昵称: one line, short.
pub fn clean_nickname(raw: &str) -> String {
    head(&raw.split_whitespace().collect::<Vec<_>>().join(" "), MAX_NAME).into()
}

/// A name as the lists keep it, "" when it has no letters or digits.
pub fn kept_name(raw: &str) -> String {
    head(&clean_stored_name(raw), MAX_NAME).into()
}

/// A written reason as the lists keep it.
pub fn kept_note(raw: &str) -> String {
    head(raw.trim(), MAX_NOTE).into()
}

/// Two reasons as one: the one that says it all, or both.
pub fn merge_reason(old: &str, new: &str) -> String {
    let (old, new) = (old.trim(), new.trim());
    if new.is_empty() || old.contains(new) {
        return old.to_string();
    }
    if old.is_empty() || new.contains(old) {
        return kept_note(new);
    }
    kept_note(&format!("{old}；{new}"))
}

/// Known tags pulled out of an explanation; the rest stays the reason.
pub fn tags_and_reason(text: &str, catalog: &[String]) -> (Vec<String>, String) {
    let raw: String = text.lines().map(str::trim).collect();
    if raw.is_empty() {
        return (Vec::new(), String::new());
    }
    let mut by_len: Vec<&String> = catalog.iter().collect();
    by_len.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
    let mut found: Vec<String> = Vec::new();
    for tag in by_len {
        if !tag.is_empty() && raw.contains(tag.as_str()) && !found.contains(tag) {
            found.push(tag.clone());
        }
    }
    let ordered = order_tags(&found, catalog);
    let mut stripped = raw.clone();
    for tag in &ordered {
        stripped = stripped.replace(tag.as_str(), "");
    }
    if stripped.chars().all(|c| ",，、:：".contains(c) || c.is_whitespace()) {
        return (ordered, String::new());
    }
    (ordered, kept_note(&raw))
}

const MODIFIER_ORDER: [&str; 4] = ["Ctrl", "Alt", "Shift", "Win"];

fn modifier(piece: &str) -> Option<&'static str> {
    match piece.to_lowercase().as_str() {
        "ctrl" | "control" => Some("Ctrl"),
        "alt" => Some("Alt"),
        "shift" => Some("Shift"),
        "win" | "meta" | "super" => Some("Win"),
        _ => None,
    }
}

fn canonical_key(part: &str) -> Option<String> {
    let token = part.trim();
    let mut chars = token.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase().to_string());
        }
    }
    let upper = token.to_uppercase();
    let digits = upper.strip_prefix('F')?;
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        let n: u32 = digits.parse().ok()?;
        if (1..=12).contains(&n) {
            return Some(format!("F{n}"));
        }
    }
    None
}

fn everyday(modifiers: &[&str], key: &str) -> bool {
    if key.chars().count() == 1 && matches!(modifiers, [] | ["Shift"] | ["Win"]) {
        return true;
    }
    let combo = [modifiers.join("+"), key.to_string()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("+");
    let ctrl_letter = combo.strip_prefix("Ctrl+").is_some_and(|k| k.len() == 1 && "ACFNOPSTVWXYZ".contains(k));
    ctrl_letter || matches!(combo.as_str(), "Alt+F4" | "Ctrl+F4" | "Shift+F10")
}

/// The hotkey as shown, with its modifiers in order. None for no hotkey or one in everyday use.
pub fn parse_hotkey(text: &str) -> Option<(String, Vec<&'static str>)> {
    let raw = text.trim();
    if raw.is_empty() {
        return None;
    }
    let mut modifiers: Vec<&'static str> = Vec::new();
    let mut key: Option<String> = None;
    for part in raw.split('+') {
        let piece = part.trim();
        if piece.is_empty() {
            return None;
        }
        if let Some(m) = modifier(piece) {
            if !modifiers.contains(&m) {
                modifiers.push(m);
            }
            continue;
        }
        if key.is_some() {
            return None;
        }
        key = Some(canonical_key(piece)?);
    }
    let key = key?;
    let ordered: Vec<&'static str> = MODIFIER_ORDER.iter().copied().filter(|m| modifiers.contains(m)).collect();
    if key == "F12" && ordered.is_empty() || everyday(&ordered, &key) {
        return None;
    }
    let mut parts: Vec<&str> = ordered.clone();
    parts.push(&key);
    Some((parts.join("+"), ordered))
}

/// A modifier and a key at most.
pub fn two_keys(text: &str) -> String {
    match parse_hotkey(text) {
        Some((display, mods)) if mods.len() > 1 => format!("{}+{}", mods[0], display.rsplit('+').next().unwrap_or("")),
        _ => text.to_string(),
    }
}
