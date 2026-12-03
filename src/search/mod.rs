//! Unified search: prefix autocomplete first, then spelling and phonetic correction.

pub mod fuzzy;
pub mod phonetic;
pub mod prefix;

use std::cmp::Reverse;
use std::collections::HashMap;

use crate::store::reader::Dictionary;

/// How a hit was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatchKind {
    /// The word starts with the query.
    Prefix,
    /// The word is spelled similarly (Levenshtein / Damerau-Levenshtein).
    Spelling,
    /// The word sounds similar (Double Metaphone).
    Sound,
}

/// One search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub index: u64,
    pub word: String,
    pub kind: MatchKind,
}

/// Whether the hits are completions or corrections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultKind {
    Completions,
    Corrections,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub kind: ResultKind,
    pub hits: Vec<Hit>,
}

impl SearchResult {
    pub fn empty() -> Self {
        Self {
            kind: ResultKind::Completions,
            hits: Vec::new(),
        }
    }
}

/// Normalizes user input into a lookup key.
pub fn normalize(query: &str) -> String {
    query.trim().to_lowercase()
}

/// Searches for `query`, returning at most `limit` hits.
///
/// Completions come first. Unless the query is an exact word, corrections
/// (spelling and sound-alike) follow them, so "teh" shows "Tehran" and "the".
/// The result kind is `Corrections` only when there are no completions.
pub fn search(dict: &Dictionary, query: &str, limit: usize) -> SearchResult {
    let query = normalize(query);
    if query.is_empty() {
        return SearchResult::empty();
    }

    let mut hits = complete(dict, &query, limit);
    let kind = if hits.is_empty() {
        ResultKind::Corrections
    } else {
        ResultKind::Completions
    };

    if dict.get(&query).is_none() && hits.len() < limit {
        let shown: Vec<u64> = hits.iter().map(|h| h.index).collect();
        let corrections = correct(dict, &query, limit)
            .into_iter()
            .filter(|h| !shown.contains(&h.index));
        hits.extend(corrections.take(limit - shown.len()));
    }

    SearchResult { kind, hits }
}

/// Prefix matches ranked by: exact match, frequency (high first), length, alphabet.
fn complete(dict: &Dictionary, query: &str, limit: usize) -> Vec<Hit> {
    let mut ranked: Vec<_> = prefix::candidates(dict, query)
        .into_iter()
        .filter_map(|index| {
            let word = dict.entry(index)?.word.as_str();
            let key = word.to_lowercase();
            let rank = (
                key != query,
                Reverse(dict.frequency(index)),
                key.chars().count(),
                key,
            );
            Some((
                rank,
                Hit {
                    index,
                    word: word.to_owned(),
                    kind: MatchKind::Prefix,
                },
            ))
        })
        .collect();
    ranked.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    ranked.into_iter().take(limit).map(|(_, hit)| hit).collect()
}

/// How a correction candidate was found.
#[derive(Default)]
struct Found {
    spelling: bool,
    sound: bool,
}

/// Corrections ranked by: score (Damerau-Levenshtein distance, minus 1 if the word
/// also sounds alike), frequency (high first), alphabet.
fn correct(dict: &Dictionary, query: &str, limit: usize) -> Vec<Hit> {
    let mut found: HashMap<u64, Found> = HashMap::new();
    for index in fuzzy::candidates(dict, query) {
        found.entry(index).or_default().spelling = true;
    }
    for index in phonetic::candidates(dict, query) {
        found.entry(index).or_default().sound = true;
    }

    let query_len = query.chars().count();
    let mut ranked: Vec<_> = found
        .into_iter()
        .filter_map(|(index, how)| {
            let word = dict.entry(index)?.word.as_str();
            let key = word.to_lowercase();
            let distance = fuzzy::distance(query, &key);
            // Drop candidates spelled too differently (distance >= 75% of the longer word).
            let longer = query_len.max(key.chars().count());
            if distance * 4 >= longer * 3 {
                return None;
            }
            let kind = if how.spelling {
                MatchKind::Spelling
            } else {
                MatchKind::Sound
            };
            let score = distance.saturating_sub(usize::from(how.sound));
            let rank = (score, Reverse(dict.frequency(index)), key);
            Some((
                rank,
                Hit {
                    index,
                    word: word.to_owned(),
                    kind,
                },
            ))
        })
        .collect();
    ranked.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    ranked.into_iter().take(limit).map(|(_, hit)| hit).collect()
}
