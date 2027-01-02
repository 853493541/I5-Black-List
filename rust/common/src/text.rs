//! The name rules (normalize_text, split_ellipsis, strip_noise, fold, clean_stored_name) and the text rules they rest
//! on: NFKC, whitespace, Unicode categories and case folding.

use unicode_general_category::{get_general_category, GeneralCategory as G};
use unicode_normalization::UnicodeNormalization;

/// A name cut short matches a listed one only from this many characters.
pub const MIN_PREFIX_CHARS: usize = 4;

/// `unicodedata.normalize("NFKC", text)`.
pub fn nfkc(text: &str) -> String {
    text.nfkc().collect()
}

/// What counts as whitespace: White_Space plus the four separators U+001C to U+001F.
pub fn is_space(ch: char) -> bool {
    ch.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&ch)
}

/// The first letter of the Unicode category is L (a letter) or N (a number).
pub fn is_letter_or_number(ch: char) -> bool {
    matches!(
        get_general_category(ch),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
            | G::DecimalNumber
            | G::LetterNumber
            | G::OtherNumber
    )
}

/// `str.casefold()`: full case folding.
pub fn casefold(text: &str) -> String {
    caseless::default_case_fold_str(text)
}

/// The first `count` characters of a text.
pub fn head(text: &str, count: usize) -> &str {
    text.char_indices().nth(count).map_or(text, |(at, _)| &text[..at])
}

/// Drop every `\s` character.
pub fn drop_space(text: &str) -> String {
    text.chars().filter(|&ch| !is_space(ch)).collect()
}

/// NFKC, drop whitespace. Full-width Latin becomes half-width. Case is kept.
pub fn normalize_text(raw: &str) -> String {
    drop_space(&nfkc(raw).replace('\u{3000}', ""))
}

fn is_dot_kind(ch: char) -> bool {
    matches!(ch, '.' | '·' | '。')
}

/// Where `(?:…|⋯|\.{2,}|·{2,}|。{2,})+$` first matches, if it does. Read from the end, each run of one character once:
/// a line of thousands of the same character is no slower than any other.
fn ellipsis_start(chars: &[char]) -> Option<usize> {
    let mut start = chars.len();
    while start > 0 {
        let ch = chars[start - 1];
        if !matches!(ch, '…' | '⋯') && !is_dot_kind(ch) {
            break;
        }
        let run = chars[..start].iter().rev().take_while(|&&before| before == ch).count();
        if is_dot_kind(ch) && run < 2 {
            break;
        }
        start -= run;
    }
    (start < chars.len()).then_some(start)
}

/// The visible text and whether a trailing ellipsis was removed.
pub fn split_ellipsis(raw: &str) -> (String, bool) {
    let mut chars: Vec<char> = normalize_text(raw).chars().collect();
    let mut truncated = false;
    while let Some(start) = ellipsis_start(&chars) {
        chars.truncate(start);
        truncated = true;
    }
    // This lobby's ellipsis is sometimes read as a single dot.
    if chars.last().is_some_and(|&ch| is_dot_kind(ch)) {
        chars.pop();
        truncated = true;
    }
    (chars.into_iter().collect(), truncated)
}

/// Drop punctuation and symbols. A backtick in the middle of a name is not part of it.
pub fn strip_noise(text: &str) -> String {
    normalize_text(text).chars().filter(|&ch| is_letter_or_number(ch)).collect()
}

/// The comparison form. Latin letters compare case-insensitively. Chinese is unchanged.
pub fn fold(text: &str) -> String {
    casefold(&strip_noise(text))
}

/// The name as saved. A trailing ellipsis or a stray mark is not part of the name.
pub fn clean_stored_name(raw: &str) -> String {
    strip_noise(&split_ellipsis(raw).0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pattern read word for word: what ellipsis_start did before it read from the end.
    fn by_the_pattern(chars: &[char]) -> Option<usize> {
        let fits = |tail: &[char]| {
            tail.chunk_by(|a, b| a == b).all(|run| matches!(run[0], '…' | '⋯') || (is_dot_kind(run[0]) && run.len() >= 2))
        };
        (0..chars.len()).find(|&start| fits(&chars[start..]))
    }

    #[test]
    fn the_ellipsis_starts_where_the_pattern_says() {
        let marks = ['.', '·', '。', '…', '⋯', '好'];
        for size in 0..=6u32 {
            for mut pick in 0..marks.len().pow(size) {
                let mut chars = Vec::new();
                for _ in 0..size {
                    chars.push(marks[pick % marks.len()]);
                    pick /= marks.len();
                }
                assert_eq!(ellipsis_start(&chars), by_the_pattern(&chars), "{chars:?}");
            }
        }
    }

    #[test]
    fn a_very_long_run_is_read_at_once() {
        let began = std::time::Instant::now();
        let line = "好".repeat(350_000);
        assert_eq!(split_ellipsis(&line), (line.clone(), false));
        assert_eq!(split_ellipsis(&format!("好{}", ".".repeat(350_000))), ("好".to_string(), true));
        assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
    }
}
