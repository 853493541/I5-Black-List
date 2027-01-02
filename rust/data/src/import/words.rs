//! The player's own game words, beside GAME_WORDS: new terms the wiki list does not have yet. Neither they nor any
//! piece of one is offered as a 标签 on import (设置 › 游戏词).

use super::suggest::is_game_word;

/// How many the player can add, and how long each can be: the game's own words are 2 to 5 字.
pub const MAX_WORDS: usize = 60;
pub const MAX_WORD: usize = 8;

/// A word as kept: spaces and the separators a 标签 drops taken out, the letters as typed.
pub fn clean_game_word(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_whitespace() && !",，、:：".contains(*c)).collect()
}

/// Adds a word to `words` and returns it as kept, or why not in the words 设置 shows (empty: nothing typed).
pub fn add_game_word(words: &mut Vec<String>, raw: &str) -> Result<String, &'static str> {
    let word = clean_game_word(raw);
    let size = word.chars().count();
    if size == 0 {
        return Err("");
    }
    if size < 2 {
        return Err("至少两个字");
    }
    if size > MAX_WORD {
        return Err("最多 8 个字");
    }
    let folded = word.to_lowercase();
    if is_game_word(&folded) {
        return Err("自带的游戏词里已经有了");
    }
    if words.iter().any(|w| w.to_lowercase() == folded) {
        return Err("已经加过了");
    }
    if words.len() >= MAX_WORDS {
        return Err("最多加 60 个");
    }
    words.push(word.clone());
    Ok(word)
}

/// Takes a word out of `words`; false when it was not there.
pub fn remove_game_word(words: &mut Vec<String>, word: &str) -> bool {
    let before = words.len();
    words.retain(|w| w != word);
    words.len() != before
}

/// The player's words as settings.json gives them: cleaned, each once, the ones that cannot be added dropped.
pub fn read_game_words<'a>(raw: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut words = Vec::new();
    for word in raw {
        let _ = add_game_word(&mut words, word);
    }
    words
}

/// Whether a phrase is a game word, built-in or the player's, or a piece of one.
pub fn is_game_word_among(phrase: &str, own: &[String]) -> bool {
    is_game_word(phrase) || own.iter().any(|word| word.to_lowercase().contains(phrase))
}
