//! Text helpers importing needs beside std's, and the name rules it shares with the lobby check (common::text).

use unicode_general_category::{get_general_category, GeneralCategory as G};

pub use common::text::{clean_stored_name, fold, head};

/// Whether text is digits only (and not empty): any script's, and the raised, lowered and circled ones (², ③).
pub fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_digit)
}

fn is_digit(ch: char) -> bool {
    matches!(get_general_category(ch), G::DecimalNumber)
        || matches!(ch as u32,
            0xB2 | 0xB3 | 0xB9 | 0x2070 | 0x2074..=0x2079 | 0x2080..=0x2089 | 0x2460..=0x2468 | 0x2474..=0x247C
            | 0x2488..=0x2490 | 0x24EA | 0x24F5..=0x24FD | 0x24FF | 0x2776..=0x277E | 0x2780..=0x2788 | 0x278A..=0x2792)
}

/// text's lines, without their ends, and without an empty last one after a trailing break. Unlike str::lines it also
/// breaks at a lone \r and at the separators other programs copy (\x0b, \x0c, \x1c-\x1e, U+0085, U+2028, U+2029).
pub fn splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut iter = text.char_indices().peekable();
    while let Some((at, ch)) = iter.next() {
        let breaks = matches!(ch, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}');
        if !breaks {
            continue;
        }
        lines.push(&text[start..at]);
        let mut end = at + ch.len_utf8();
        if ch == '\r' {
            if let Some(&(_, '\n')) = iter.peek() {
                iter.next();
                end += 1;
            }
        }
        start = end;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}
