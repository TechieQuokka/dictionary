//! On-disk storage: fst indexes and the entry file.
//!
//! - `words.fst`: lowercased headword -> entry index (autocomplete, spelling correction)
//! - `phonetic.fst`: `code \0 word` -> entry index (Double Metaphone lookup)
//! - `entries.bin`: rkyv-archived [`EntryTable`] (entries and word frequencies)
//! - `format`: [`FORMAT_VERSION`] and the size of `entries.bin`, written last

pub mod reader;
pub mod writer;

use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result};
use rkyv::{Archive, Deserialize, Serialize};

use crate::model::Entry;

pub const WORDS_FILE: &str = "words.fst";
pub const PHONETIC_FILE: &str = "phonetic.fst";
pub const ENTRIES_FILE: &str = "entries.bin";
pub const FORMAT_FILE: &str = "format";

/// Version of the on-disk layout. Bump it whenever [`EntryTable`] or [`Entry`] changes.
pub const FORMAT_VERSION: u32 = 2;

/// Contents of the `format` file for an `entries.bin` of `entries_size` bytes.
pub fn format_stamp(entries_size: u64) -> String {
    format!("dictionary-index {FORMAT_VERSION} {entries_size}\n")
}

/// Environment variable that overrides the index directory.
pub const DATA_ENV: &str = "DICTIONARY_DATA";

/// Directory holding the index files: `$DICTIONARY_DATA` if set, otherwise the
/// user data directory (`$XDG_DATA_HOME/dictionary` or `~/.local/share/dictionary` on Linux).
pub fn default_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os(DATA_ENV).filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let base =
        dirs::data_dir().context("cannot find the user data directory; set DICTIONARY_DATA")?;
    Ok(base.join("dictionary"))
}

/// Separates the phonetic code from the word in `phonetic.fst` keys.
pub const PHONETIC_SEPARATOR: u8 = 0;

/// All entries, indexed by the values stored in the fst maps.
#[derive(Debug, Archive, Serialize, Deserialize)]
pub struct EntryTable {
    pub entries: Vec<Entry>,
    /// Word frequency per entry (same index as `entries`); 0 if unknown.
    pub frequencies: Vec<u64>,
}

/// Builds a `phonetic.fst` key: `code \0 word`.
pub fn phonetic_key(code: &str, word: &str) -> Vec<u8> {
    let mut key = phonetic_prefix(code);
    key.extend_from_slice(word.as_bytes());
    key
}

/// Prefix shared by all `phonetic.fst` keys with the given code: `code \0`.
pub fn phonetic_prefix(code: &str) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(code.len() + 1);
    prefix.extend_from_slice(code.as_bytes());
    prefix.push(PHONETIC_SEPARATOR);
    prefix
}
