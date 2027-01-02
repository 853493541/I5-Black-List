//! A table copied out of a .csv file: 名字,原因 on its first line, then a player a line.

use super::paste::is_heading;
use super::text::splitlines;

/// The table's rows, the heading row first, when text is one; None for any other paste.
pub fn rows(text: &str) -> Option<Vec<Vec<String>>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = splitlines(text).into_iter().find(|line| !line.trim().is_empty())?;
    let comma = [',', '，'].into_iter().find(|&comma| first.contains(comma))?;
    let headings = cells(first, comma).pop()?;
    if headings.len() < 2 || !headings.iter().all(|cell| is_heading(cell)) {
        return None;
    }
    Some(cells(text, comma))
}

/// text cut at its commas and line ends, blank lines left out. A cell in "" keeps the commas and line ends in it.
fn cells(text: &str, comma: char) -> Vec<Vec<String>> {
    let ends_line = |ch: char| ch == '\n' || ch == '\r';
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (cell, after) = quoted(rest, comma).unwrap_or_else(|| {
            let end = rest.find(|ch| ch == comma || ends_line(ch)).unwrap_or(rest.len());
            (rest[..end].to_string(), &rest[end..])
        });
        row.push(cell.trim().to_string());
        let mut left = after.chars();
        let ended = left.next();
        rest = left.as_str();
        if ended != Some(comma) {
            rows.push(std::mem::take(&mut row));
        }
    }
    if !row.is_empty() {
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|cell| !cell.is_empty()));
    rows
}

/// A cell in "" at the start of text, "" in it read as one ", and the text after it. None when it does not open with a
/// " or the cell does not end after the closing one: then the " is a mark like any other.
fn quoted(text: &str, comma: char) -> Option<(String, &str)> {
    let mut rest = text.trim_start_matches(' ').strip_prefix('"')?;
    let mut cell = String::new();
    loop {
        let (before, after) = rest.split_once('"')?;
        cell.push_str(before);
        if let Some(after) = after.strip_prefix('"') {
            cell.push('"');
            rest = after;
            continue;
        }
        let after = after.trim_start_matches(' ');
        return (after.is_empty() || after.starts_with([comma, '\n', '\r'])).then_some((cell, after));
    }
}
