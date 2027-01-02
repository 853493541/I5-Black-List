//! 批量导入 and the 嘉宾 scene choice. tests/import_golden.rs holds both to v1.0.1's own answers, which
//! tools/rust_golden_import.py writes.

mod csv;
pub mod guests;
pub mod model;
pub mod names;
mod paste;
mod read;
mod suggest;
pub mod tags;
pub mod text;
mod words;

pub use model::{Combo, Entry, Scenes};
pub use read::{is_export, plan_import, read_paste, ImportRow, Person, Status};
pub use suggest::{is_game_word, suggest_tags, suggest_tags_with, with_tags, Record, TagSuggestion, GAME_WORDS};
pub use words::{add_game_word, clean_game_word, is_game_word_among, read_game_words, remove_game_word, MAX_WORD, MAX_WORDS};

/// The built-in 标签 as a catalog.
pub fn default_catalog() -> Vec<String> {
    tags::TAGS.iter().map(|tag| tag.to_string()).collect()
}
