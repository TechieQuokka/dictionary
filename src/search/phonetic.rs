//! Sound-alike candidates using Double Metaphone.

use fst::{IntoStreamer, Streamer};
use rphonetic::DoubleMetaphone;

use crate::store::phonetic_prefix;
use crate::store::reader::Dictionary;

/// Computes Double Metaphone codes (primary and alternate).
#[derive(Default)]
pub struct PhoneticEncoder {
    metaphone: DoubleMetaphone,
}

impl PhoneticEncoder {
    /// Returns the distinct, non-empty codes for `word`.
    ///
    /// Only ASCII words are encoded: Double Metaphone targets English spelling,
    /// and rphonetic panics on some multi-byte characters (e.g. "É").
    pub fn codes(&self, word: &str) -> Vec<String> {
        if !word.is_ascii() {
            return Vec::new();
        }
        let result = self.metaphone.double_metaphone(word);
        let mut codes = vec![result.primary().to_string()];
        let alternate = result.alternate().to_string();
        if alternate != codes[0] {
            codes.push(alternate);
        }
        codes.retain(|c| !c.is_empty());
        codes
    }
}

/// `(index, key)` of entries that sound like `query` (sorted, unique).
pub fn candidates(dict: &Dictionary, query: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for code in PhoneticEncoder::default().codes(query) {
        let low = phonetic_prefix(&code);
        let mut high = low.clone();
        // The separator is 0, so bumping it to 1 gives the end of this code's range.
        *high.last_mut().expect("prefix ends with the separator") += 1;

        let mut stream = dict.phonetic().range().ge(&low).lt(&high).into_stream();
        while let Some((key, index)) = stream.next() {
            // Keys are `code \0 word`; the word is the entry's key.
            let word = &key[low.len()..];
            out.push((index, String::from_utf8_lossy(word).into_owned()));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similar_sounds_share_a_code() {
        let encoder = PhoneticEncoder::default();
        let shared = |a: &str, b: &str| {
            let b_codes = encoder.codes(b);
            encoder.codes(a).iter().any(|c| b_codes.contains(c))
        };
        assert!(shared("fone", "phone"));
        assert!(shared("nite", "knight"));
        assert!(!shared("phone", "table"));
    }

    #[test]
    fn non_alphabetic_input_has_no_codes() {
        assert!(PhoneticEncoder::default().codes("123").is_empty());
    }

    #[test]
    fn non_ascii_input_is_skipped_without_panic() {
        let encoder = PhoneticEncoder::default();
        assert!(encoder.codes("cÉzanne").is_empty());
        assert!(encoder.codes("사과").is_empty());
    }
}
