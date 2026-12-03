//! Core data types for dictionary entries.

use rkyv::{Archive, Deserialize, Serialize};

/// A single dictionary entry (headword with its senses).
#[derive(Debug, Clone, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Entry {
    /// Headword as displayed (e.g. "apple").
    pub word: String,
    /// Pronunciation in IPA, if known.
    pub ipa: Option<String>,
    pub senses: Vec<Sense>,
}

/// One meaning of a word.
#[derive(Debug, Clone, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Sense {
    /// Part of speech (e.g. "noun", "verb").
    pub pos: String,
    /// Optional English description of the sense (from translation tables).
    pub note: Option<String>,
    /// Korean meanings or translations for this sense.
    pub glosses: Vec<String>,
}

impl Entry {
    /// Lookup key used by the indexes: the lowercased headword.
    pub fn key(&self) -> String {
        self.word.to_lowercase()
    }
}
