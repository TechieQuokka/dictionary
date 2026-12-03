//! Levenshtein candidates via fst, re-ranked with Damerau-Levenshtein and word frequency.

use fst::automaton::Levenshtein;
use fst::{IntoStreamer, Streamer};

use crate::store::reader::Dictionary;

/// Maximum edit distance for spelling candidates: 1 for short words, 2 otherwise.
pub fn max_distance(query: &str) -> u32 {
    if query.chars().count() <= 4 { 1 } else { 2 }
}

/// `(index, key)` of entries within [`max_distance`] of `query`, plus adjacent
/// transpositions (e.g. "teh" -> "the"), which plain Levenshtein counts as 2 edits.
pub fn candidates(dict: &Dictionary, query: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();

    // Building the automaton can fail for long queries; fall back to a smaller distance.
    let automaton = (1..=max_distance(query))
        .rev()
        .find_map(|distance| Levenshtein::new(query, distance).ok());
    if let Some(automaton) = automaton {
        let mut stream = dict.words().search(automaton).into_stream();
        while let Some((key, index)) = stream.next() {
            out.push((index, String::from_utf8_lossy(key).into_owned()));
        }
    }

    let chars: Vec<char> = query.chars().collect();
    for i in 1..chars.len() {
        if chars[i - 1] == chars[i] {
            continue;
        }
        let mut swapped = chars.clone();
        swapped.swap(i - 1, i);
        let swapped: String = swapped.into_iter().collect();
        if let Some(index) = dict.get(&swapped) {
            out.push((index, swapped));
        }
    }

    out.sort_unstable();
    out.dedup();
    out
}

/// Distance used for ranking: Damerau-Levenshtein (transposition counts as 1).
pub fn distance(query: &str, word: &str) -> usize {
    strsim::damerau_levenshtein(query, word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_words_allow_one_edit() {
        assert_eq!(max_distance("the"), 1);
        assert_eq!(max_distance("fone"), 1);
        assert_eq!(max_distance("recieve"), 2);
    }

    #[test]
    fn transposition_costs_one() {
        assert_eq!(distance("teh", "the"), 1);
        assert_eq!(distance("recieve", "receive"), 1);
    }
}
