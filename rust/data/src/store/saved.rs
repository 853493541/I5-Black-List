//! What a saved file holds, each field read as the type its reader asks for. A field that is missing, or that holds
//! something else (the file was edited by hand), reads as None and its reader falls back to the default: one odd value
//! never costs the player the file.

use serde::de::{Deserialize, DeserializeOwned, Error as _};
use serde_json::{Map, Value};

/// A file, or one row of a list in it.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(transparent)]
pub struct Fields(Map<String, Value>);

impl Fields {
    /// A whole file. The mark Notepad puts at the start is no part of it.
    pub fn parse(file: &[u8]) -> serde_json::Result<Fields> {
        serde_json::from_slice(file.strip_prefix(b"\xef\xbb\xbf").unwrap_or(file))
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        T::deserialize(self.0.get(key)?).ok()
    }

    /// Text, or a number typed without its quotes (a player called 12345).
    pub fn text(&self, key: &str) -> Option<String> {
        text(self.0.get(key)?)
    }

    /// A list of texts, without what is none.
    pub fn texts(&self, key: &str) -> Option<Vec<String>> {
        Some(self.0.get(key)?.as_array()?.iter().filter_map(text).collect())
    }

    /// The rows of the list a file is for. A file that holds something, but not that list (its key misspelt or damaged), is
    /// broken: read as empty, the next change would save the emptiness over it.
    pub fn main_rows(&self, key: &'static str) -> serde_json::Result<Vec<Fields>> {
        if !self.0.is_empty() && !self.0.contains_key(key) {
            return Err(serde_json::Error::missing_field(key));
        }
        self.rows(key)
    }

    /// The rows of a list, none when the file has no such list. One that is not a list of rows is an error: the file
    /// is broken, and is better kept aside than read as empty.
    pub fn rows(&self, key: &str) -> serde_json::Result<Vec<Fields>> {
        self.0.get(key).map_or(Ok(Vec::new()), Vec::deserialize)
    }
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}
