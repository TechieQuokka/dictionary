//! Shared fixture: a small dictionary built into a temporary directory.

use std::collections::HashMap;

use dictionary::model::{Entry, Sense};
use dictionary::store::reader::Dictionary;
use dictionary::store::writer;
use tempfile::TempDir;

/// (word, Korean gloss, frequency)
#[allow(dead_code)] // Not every test crate reads it directly.
pub const WORDS: &[(&str, &str, u64)] = &[
    ("apple", "사과", 5_000),
    ("apply", "적용하다", 3_000),
    ("application", "신청", 2_000),
    ("app", "앱", 1_000),
    ("receive", "받다", 8_000),
    ("relieve", "덜어 주다", 500),
    ("the", "그", 1_000_000),
    ("phone", "전화", 20_000),
    ("knight", "기사", 700),
    ("ice cream", "아이스크림", 0),
    ("Tehran", "테헤란", 50),
];

/// Builds the fixture dictionary. Keep the `TempDir` alive while using the dictionary.
pub fn build() -> (TempDir, Dictionary) {
    let entries = WORDS
        .iter()
        .map(|&(word, gloss, _)| Entry {
            word: word.to_owned(),
            ipa: (word == "apple").then(|| "/ˈæp.əl/".to_owned()),
            senses: vec![Sense {
                pos: "noun".to_owned(),
                note: None,
                glosses: vec![gloss.to_owned()],
            }],
        })
        .collect();
    let frequencies: HashMap<String, u64> = WORDS
        .iter()
        .map(|&(word, _, freq)| (word.to_lowercase(), freq))
        .collect();

    let dir = tempfile::tempdir().unwrap();
    let stats = writer::write(dir.path(), entries, &frequencies).unwrap();
    assert_eq!(stats.words, WORDS.len());
    let dict = Dictionary::open(dir.path()).unwrap();
    (dir, dict)
}
