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

/// Number of English definitions of "lengthy", enough to need scrolling.
#[allow(dead_code)]
pub const LENGTHY_DEFINITIONS: usize = 30;

fn sense(pos: &str, gloss: &str) -> Sense {
    Sense {
        pos: pos.to_owned(),
        note: None,
        glosses: vec![gloss.to_owned()],
    }
}

/// Entries without Korean meanings, linked to base words, or Korean.
fn extra_entries() -> Vec<Entry> {
    vec![
        Entry {
            word: "child".to_owned(),
            senses: vec![sense("noun", "아이")],
            ..Entry::default()
        },
        Entry {
            word: "children".to_owned(),
            definitions: vec![sense("noun", "plural of child")],
            bases: vec!["child".to_owned()],
            ..Entry::default()
        },
        Entry {
            word: "fone".to_owned(),
            definitions: vec![sense("noun", "plural of foe")],
            ..Entry::default()
        },
        Entry {
            word: "cluster".to_owned(),
            definitions: vec![sense("noun", "A group of items close to each other.")],
            ..Entry::default()
        },
        Entry {
            word: "lengthy".to_owned(),
            definitions: (1..=LENGTHY_DEFINITIONS)
                .map(|i| sense("adj", &format!("definition {i}")))
                .collect(),
            ..Entry::default()
        },
        Entry {
            word: "사과".to_owned(),
            senses: vec![sense("noun", "apple"), sense("noun", "apology")],
            ..Entry::default()
        },
        Entry {
            word: "사과나무".to_owned(),
            senses: vec![sense("noun", "apple tree")],
            ..Entry::default()
        },
    ]
}

/// Number of words in the fixture dictionary.
#[allow(dead_code)]
pub fn word_count() -> usize {
    WORDS.len() + extra_entries().len()
}

/// Builds the fixture dictionary. Keep the `TempDir` alive while using the dictionary.
pub fn build() -> (TempDir, Dictionary) {
    let mut entries: Vec<Entry> = WORDS
        .iter()
        .map(|&(word, gloss, _)| Entry {
            word: word.to_owned(),
            ipa: (word == "apple").then(|| "/ˈæp.əl/".to_owned()),
            senses: vec![sense("noun", gloss)],
            ..Entry::default()
        })
        .collect();
    entries.extend(extra_entries());
    let frequencies: HashMap<String, u64> = WORDS
        .iter()
        .map(|&(word, _, freq)| (word.to_lowercase(), freq))
        .collect();

    let dir = tempfile::tempdir().unwrap();
    let stats = writer::write(dir.path(), entries, &frequencies).unwrap();
    assert_eq!(stats.words, word_count());
    let dict = Dictionary::open(dir.path()).unwrap();
    (dir, dict)
}
