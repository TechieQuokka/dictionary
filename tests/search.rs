//! Integration tests for the search pipeline: build indexes, open them, and search.

mod common;

use common::{build, word_count};
use dictionary::search::{MatchKind, ResultKind, search};
use dictionary::store::reader::Dictionary;

fn words(dict: &Dictionary, query: &str) -> (ResultKind, Vec<String>) {
    let result = search(dict, query, 10);
    (
        result.kind,
        result.hits.into_iter().map(|h| h.word).collect(),
    )
}

#[test]
fn entries_round_trip() {
    let (_dir, dict) = build();
    assert_eq!(dict.len(), word_count());
    let index = dict.get("apple").unwrap();
    let entry = dict.entry(index).unwrap();
    assert_eq!(entry.word.as_str(), "apple");
    assert_eq!(entry.senses[0].glosses[0].as_str(), "사과");
    assert_eq!(dict.frequency(index), 5_000);
}

#[test]
fn completions_put_exact_match_first_then_frequency() {
    let (_dir, dict) = build();
    let (kind, hits) = words(&dict, "App");
    assert_eq!(kind, ResultKind::Completions);
    assert_eq!(hits, ["app", "apple", "apply", "application"]);
}

#[test]
fn completions_include_phrases() {
    let (_dir, dict) = build();
    assert_eq!(
        words(&dict, "ice c").1.first().map(String::as_str),
        Some("ice cream")
    );
}

#[test]
fn misspelling_is_corrected() {
    let (_dir, dict) = build();
    let result = search(&dict, "recieve", 10);
    assert_eq!(result.kind, ResultKind::Corrections);
    assert_eq!(result.hits[0].word, "receive");
    assert_eq!(result.hits[0].kind, MatchKind::Spelling);
}

#[test]
fn transposition_is_corrected() {
    let (_dir, dict) = build();
    // "Tehran" starts with "teh", so it comes first; the correction "the" follows.
    let result = search(&dict, "teh", 10);
    assert_eq!(result.kind, ResultKind::Completions);
    let hits: Vec<(&str, MatchKind)> = result
        .hits
        .iter()
        .map(|h| (h.word.as_str(), h.kind))
        .collect();
    assert_eq!(
        hits[..2],
        [("Tehran", MatchKind::Prefix), ("the", MatchKind::Spelling)]
    );
}

#[test]
fn exact_word_shows_no_corrections() {
    let (_dir, dict) = build();
    let result = search(&dict, "the", 10);
    assert!(result.hits.iter().all(|h| h.kind == MatchKind::Prefix));
}

#[test]
fn unrelated_sound_alikes_are_dropped() {
    let (_dir, dict) = build();
    // "fn", "fone", and "phone" share a code, but only "fone" is spelled close enough.
    assert!(
        search(&dict, "fone", 10)
            .hits
            .iter()
            .any(|h| h.word == "phone")
    );
    assert!(
        !search(&dict, "fn", 10)
            .hits
            .iter()
            .any(|h| h.word == "phone")
    );
}

#[test]
fn sound_alikes_are_found() {
    let (_dir, dict) = build();
    for (query, expected) in [("fone", "phone"), ("nite", "knight")] {
        let result = search(&dict, query, 10);
        let hit = result.hits.iter().find(|h| h.word == expected);
        assert_eq!(
            hit.map(|h| h.kind),
            Some(MatchKind::Sound),
            "{query} -> {expected}"
        );
    }
}

#[test]
fn empty_and_unknown_queries() {
    let (_dir, dict) = build();
    assert!(search(&dict, "   ", 10).hits.is_empty());
    assert!(search(&dict, "xqzt", 10).hits.is_empty());
}

#[test]
fn korean_query_completes_korean_words_without_corrections() {
    let (_dir, dict) = build();
    let (kind, hits) = words(&dict, "사과");
    assert_eq!(kind, ResultKind::Completions);
    assert_eq!(hits, ["사과", "사과나무"]);

    let entry = dict.entry_by_key("사과").unwrap();
    assert_eq!(entry.senses[0].glosses[0].as_str(), "apple");

    // English corrections never apply to Korean input.
    assert!(search(&dict, "사가", 10).hits.is_empty());
}

#[test]
fn words_without_korean_meanings_are_found() {
    let (_dir, dict) = build();
    let (_, hits) = words(&dict, "cluster");
    assert_eq!(hits.first().map(String::as_str), Some("cluster"));
    let entry = dict.entry_by_key("cluster").unwrap();
    assert!(entry.senses.is_empty());
    assert_eq!(
        entry.definitions[0].glosses[0].as_str(),
        "A group of items close to each other."
    );
}

#[test]
fn inflections_link_to_base_words() {
    let (_dir, dict) = build();
    let entry = dict.entry_by_key("children").unwrap();
    assert_eq!(entry.bases[0].as_str(), "child");
    let base = dict.entry_by_key(entry.bases[0].as_str()).unwrap();
    assert_eq!(base.senses[0].glosses[0].as_str(), "아이");
}

#[test]
fn exact_word_without_korean_meanings_still_gets_corrections() {
    let (_dir, dict) = build();
    // "fone" is an entry with English definitions only, so "phone" still follows it.
    let result = search(&dict, "fone", 10);
    assert_eq!(result.hits[0].word, "fone");
    assert!(result.hits.iter().any(|h| h.word == "phone"));
}

#[test]
fn opening_index_without_format_file_fails() {
    let (dir, _dict) = build();
    std::fs::remove_file(dir.path().join(dictionary::store::FORMAT_FILE)).unwrap();
    let error = Dictionary::open(dir.path()).err().unwrap();
    assert!(error.to_string().contains("rebuild"));
}

#[test]
fn opening_index_with_changed_entries_file_fails() {
    let (dir, _dict) = build();
    let path = dir.path().join(dictionary::store::ENTRIES_FILE);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(&[0; 16]);
    std::fs::write(&path, bytes).unwrap();
    assert!(Dictionary::open(dir.path()).is_err());
}

#[test]
fn verified_open_accepts_a_fresh_build() {
    let (dir, _dict) = build();
    assert_eq!(
        Dictionary::open_verified(dir.path()).unwrap().len(),
        word_count()
    );
}

#[test]
fn opening_missing_directory_fails() {
    let dir = tempfile::tempdir().unwrap();
    assert!(Dictionary::open(&dir.path().join("missing")).is_err());
}
