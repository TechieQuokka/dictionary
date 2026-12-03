//! Prefix autocomplete over words.fst.

use fst::automaton::{Automaton, Str};
use fst::{IntoStreamer, Streamer};

use crate::store::reader::Dictionary;

/// `(index, key)` of all entries whose key starts with `query`, in key order.
pub fn candidates(dict: &Dictionary, query: &str) -> Vec<(u64, String)> {
    let automaton = Str::new(query).starts_with();
    let mut stream = dict.words().search(automaton).into_stream();
    let mut out = Vec::new();
    while let Some((key, index)) = stream.next() {
        out.push((index, String::from_utf8_lossy(key).into_owned()));
    }
    out
}
