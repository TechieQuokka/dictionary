//! Readers for raw source data.

pub mod frequency;
pub mod kaikki;

use std::collections::HashMap;

use crate::model::Entry;

/// Merges entries from several sources, keyed by lowercased headword.
///
/// Add sources in order of priority: meanings from earlier sources are listed first.
#[derive(Default)]
pub struct Merger {
    merged: HashMap<String, Entry>,
}

impl Merger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one entry. With `prefer_ipa`, its IPA replaces an existing one
    /// (the English edition uses standard notation).
    pub fn add(&mut self, entry: Entry, prefer_ipa: bool) {
        let key = entry.key();
        match self.merged.get_mut(&key) {
            None => {
                self.merged.insert(key, entry);
            }
            Some(existing) => {
                // Prefer the lowercase form for display ("apple" over "Apple").
                if entry.word == key {
                    existing.word = entry.word;
                }
                if entry.ipa.is_some() && (prefer_ipa || existing.ipa.is_none()) {
                    existing.ipa = entry.ipa;
                }
                extend_unique(&mut existing.senses, entry.senses);
                extend_unique(&mut existing.definitions, entry.definitions);
                extend_unique(&mut existing.bases, entry.bases);
            }
        }
    }

    /// Adds only the senses whose glosses are not listed yet, ignoring notes.
    /// Used for reversed translations, which often repeat dictionary glosses.
    pub fn add_new_glosses(&mut self, mut entry: Entry) {
        if let Some(existing) = self.merged.get(&entry.key()) {
            entry
                .senses
                .retain(|new| !existing.senses.iter().any(|s| s.glosses == new.glosses));
            if entry.senses.is_empty() {
                return;
            }
        }
        self.add(entry, false);
    }

    pub fn add_all(&mut self, entries: impl IntoIterator<Item = Entry>, prefer_ipa: bool) {
        for entry in entries {
            self.add(entry, prefer_ipa);
        }
    }

    pub fn len(&self) -> usize {
        self.merged.len()
    }

    pub fn is_empty(&self) -> bool {
        self.merged.is_empty()
    }

    /// The merged entries, sorted by key as required for building fst indexes.
    pub fn finish(self) -> Vec<Entry> {
        let mut entries: Vec<Entry> = self.merged.into_values().collect();
        entries.sort_unstable_by_key(Entry::key);
        entries
    }
}

/// Merges a primary source with a secondary one whose IPA is preferred.
pub fn merge(primary: Vec<Entry>, secondary: Vec<Entry>) -> Vec<Entry> {
    let mut merger = Merger::new();
    merger.add_all(primary, false);
    merger.add_all(secondary, true);
    merger.finish()
}

fn extend_unique<T: PartialEq>(target: &mut Vec<T>, items: Vec<T>) {
    for item in items {
        if !target.contains(&item) {
            target.push(item);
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
            ..Entry::default()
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

    #[test]
    fn merges_definitions_and_bases_without_duplicates() {
        let mut merger = Merger::new();
        let mut a = entry("children", None, "아이들");
        a.bases = vec!["child".to_owned()];
        let mut b = entry("children", None, "아이들");
        b.bases = vec!["child".to_owned()];
        b.definitions = a.senses.clone();
        merger.add(a, false);
        merger.add(b, true);

        let merged = merger.finish();
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].senses.len(), 1);
        assert_eq!(merged[0].definitions.len(), 1);
        assert_eq!(merged[0].bases, ["child"]);
    }

    #[test]
    fn reversed_glosses_already_listed_are_skipped() {
        let mut merger = Merger::new();
        merger.add(entry("사과", None, "apple"), false);
        let mut reversed = entry("사과", None, "apple");
        reversed.senses[0].note = Some("fruit".to_owned());
        reversed
            .senses
            .push(entry("사과", None, "sorry").senses.remove(0));
        merger.add_new_glosses(reversed);

        let merged = merger.finish();
        let glosses: Vec<&str> = merged[0]
            .senses
            .iter()
            .map(|s| s.glosses[0].as_str())
            .collect();
        assert_eq!(glosses, ["apple", "sorry"]);
    }
}
