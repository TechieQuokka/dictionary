//! Core data types for dictionary entries.

use rkyv::{Archive, Deserialize, Serialize};

/// A single dictionary entry (headword with its meanings).
///
/// English headwords carry Korean meanings and English definitions;
/// Korean headwords carry English meanings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Entry {
    /// Headword as displayed (e.g. "apple" or "사과").
    pub word: String,
    /// Pronunciation in IPA, if known.
    pub ipa: Option<String>,
    /// Meanings in the other language (Korean for English words, English for Korean words).
    pub senses: Vec<Sense>,
    /// Definitions in the same language (English definitions of English words).
    pub definitions: Vec<Sense>,
    /// Lowercased base words this word is a form of (e.g. "child" for "children").
    pub bases: Vec<String>,
}

/// One meaning of a word.
#[derive(Debug, Clone, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Sense {
    /// Part of speech (e.g. "noun", "verb").
    pub pos: String,
    /// Optional English description of the sense (from translation tables).
    pub note: Option<String>,
    /// Meanings, translations, or definition text for this sense.
    pub glosses: Vec<String>,
}

impl Entry {
    /// Lookup key used by the indexes: the lowercased headword.
    pub fn key(&self) -> String {
        self.word.to_lowercase()
    }
}
