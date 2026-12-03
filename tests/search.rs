//! Integration tests for the search pipeline: build indexes, open them, and search.

mod common;

use common::{WORDS, build};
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
    assert_eq!(dict.len(), WORDS.len());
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
    assert!(search(&dict, "fn", 10).hits.is_empty());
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
fn opening_missing_directory_fails() {
    let dir = tempfile::tempdir().unwrap();
    assert!(Dictionary::open(&dir.path().join("missing")).is_err());
}
