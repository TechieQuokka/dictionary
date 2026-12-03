//! Readers for raw source data.

pub mod frequency;
pub mod kaikki;

use std::collections::HashMap;

use crate::model::Entry;

/// Merges entries from the Korean edition (primary) and the English edition (secondary).
///
/// Entries are keyed by lowercased headword. Senses from the primary source come first.
/// IPA from the English edition is preferred because it uses standard notation.
/// The result is sorted by key, as required for building fst indexes.
pub fn merge(primary: Vec<Entry>, secondary: Vec<Entry>) -> Vec<Entry> {
    let mut merged: HashMap<String, Entry> = HashMap::new();

    for entry in primary {
        add(&mut merged, entry, false);
    }
    for entry in secondary {
        add(&mut merged, entry, true);
    }

    let mut entries: Vec<Entry> = merged.into_values().collect();
    entries.sort_unstable_by_key(Entry::key);
    entries
}

fn add(merged: &mut HashMap<String, Entry>, entry: Entry, prefer_ipa: bool) {
    let key = entry.key();
    match merged.get_mut(&key) {
        None => {
            merged.insert(key, entry);
        }
        Some(existing) => {
            // Prefer the lowercase form for display ("apple" over "Apple").
            if entry.word == key {
                existing.word = entry.word;
            }
            if entry.ipa.is_some() && (prefer_ipa || existing.ipa.is_none()) {
                existing.ipa = entry.ipa;
            }
            for sense in entry.senses {
                if !existing.senses.contains(&sense) {
                    existing.senses.push(sense);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Sense;

    fn entry(word: &str, ipa: Option<&str>, gloss: &str) -> Entry {
        Entry {
            word: word.to_owned(),
            ipa: ipa.map(str::to_owned),
            senses: vec![Sense {
                pos: "noun".to_owned(),
                note: None,
                glosses: vec![gloss.to_owned()],
            }],
        }
    }

    #[test]
    fn merges_by_lowercase_key_and_sorts() {
        let primary = vec![
            entry("Apple", Some("ǽpl"), "사과"),
            entry("zoo", None, "동물원"),
        ];
        let secondary = vec![entry("apple", Some("/ˈæp.əl/"), "사과나무")];

        let merged = merge(primary, secondary);

        assert_eq!(merged.len(), 2);
        let apple = &merged[0];
        assert_eq!(apple.word, "apple");
        assert_eq!(apple.ipa.as_deref(), Some("/ˈæp.əl/"));
        assert_eq!(apple.senses.len(), 2);
        assert_eq!(apple.senses[0].glosses, ["사과"]);
        assert_eq!(merged[1].word, "zoo");
    }
}
