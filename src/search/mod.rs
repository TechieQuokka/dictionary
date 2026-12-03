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

/// Which way a query is looked up, detected from its script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// English word -> Korean meanings and English definitions.
    EnglishToKorean,
    /// Korean word -> English meanings.
    KoreanToEnglish,
}

impl Direction {
    /// Short label for the screen, e.g. "EN→KO".
    pub fn label(self) -> &'static str {
        match self {
            Self::EnglishToKorean => "EN→KO",
            Self::KoreanToEnglish => "KO→EN",
        }
    }
}

/// Whether `c` is a Hangul syllable or jamo.
pub fn is_hangul(c: char) -> bool {
    matches!(c,
        '\u{AC00}'..='\u{D7A3}' // syllables
        | '\u{1100}'..='\u{11FF}' // jamo
        | '\u{3130}'..='\u{318F}' // compatibility jamo
        | '\u{A960}'..='\u{A97F}' // jamo extended-A
        | '\u{D7B0}'..='\u{D7FF}' // jamo extended-B
    )
}

/// Whether `text` contains any Hangul.
pub fn contains_hangul(text: &str) -> bool {
    text.chars().any(is_hangul)
}

/// Detects the lookup direction: Korean if the query contains Hangul, otherwise English.
pub fn direction(query: &str) -> Direction {
    if contains_hangul(query) {
        Direction::KoreanToEnglish
    } else {
        Direction::EnglishToKorean
    }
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
/// Completions come first. Unless the query is a word with Korean meanings,
/// corrections (spelling and sound-alike) follow them, so "teh" shows "Tehran" and "the".
/// Corrections are English-only: Korean queries get completions alone.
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

    let english = direction(&query) == Direction::EnglishToKorean;
    if english && !is_known_word(dict, &query) && hits.len() < limit {
        let shown: Vec<u64> = hits.iter().map(|h| h.index).collect();
        let corrections = correct(dict, &query, limit)
            .into_iter()
            .filter(|h| !shown.contains(&h.index));
        hits.extend(corrections.take(limit - shown.len()));
    }

    SearchResult { kind, hits }
}

/// Whether `key` is a word with Korean meanings. Other exact matches (e.g. the
/// Wiktionary entry "recieve", a misspelling of "receive") still get corrections.
fn is_known_word(dict: &Dictionary, key: &str) -> bool {
    dict.entry_by_key(key).is_some_and(|e| !e.senses.is_empty())
}

/// Prefix matches ranked by: exact match, frequency (high first), length, alphabet.
///
/// Ranking uses the index keys only; entries are read for the hits that are kept.
fn complete(dict: &Dictionary, query: &str, limit: usize) -> Vec<Hit> {
    let mut ranked: Vec<_> = prefix::candidates(dict, query)
        .into_iter()
        .map(|(index, key)| {
            let rank = (
                key != query,
                Reverse(dict.frequency(index)),
                key.chars().count(),
                key,
            );
            (rank, index)
        })
        .collect();
    let keep = limit.min(ranked.len());
    if keep < ranked.len() {
        ranked.select_nth_unstable(keep);
        ranked.truncate(keep);
    }
    ranked.sort_unstable();
    ranked
        .into_iter()
        .filter_map(|(_, index)| hit(dict, index, MatchKind::Prefix))
        .collect()
}

fn hit(dict: &Dictionary, index: u64, kind: MatchKind) -> Option<Hit> {
    Some(Hit {
        index,
        word: dict.entry(index)?.word.as_str().to_owned(),
        kind,
    })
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
    let mut found: HashMap<u64, (String, Found)> = HashMap::new();
    for (index, key) in fuzzy::candidates(dict, query) {
        found
            .entry(index)
            .or_insert_with(|| (key, Found::default()))
            .1
            .spelling = true;
    }
    for (index, key) in phonetic::candidates(dict, query) {
        found
            .entry(index)
            .or_insert_with(|| (key, Found::default()))
            .1
            .sound = true;
    }

    let query_len = query.chars().count();
    let mut ranked: Vec<_> = found
        .into_iter()
        .filter_map(|(index, (key, how))| {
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
            Some((rank, index, kind))
        })
        .collect();
    ranked.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    ranked
        .into_iter()
        .take(limit)
        .filter_map(|(_, index, kind)| hit(dict, index, kind))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_direction_from_script() {
        assert_eq!(direction("apple"), Direction::EnglishToKorean);
        assert_eq!(direction("café"), Direction::EnglishToKorean);
        assert_eq!(direction("사과"), Direction::KoreanToEnglish);
        assert_eq!(direction("ㅅ"), Direction::KoreanToEnglish);
        assert_eq!(direction(""), Direction::EnglishToKorean);
    }
}
