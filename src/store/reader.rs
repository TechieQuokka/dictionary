//! Memory-maps the built files and looks up entries.

use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result, bail};
use fst::Map;
use memmap2::Mmap;

use super::{ArchivedEntryTable, ENTRIES_FILE, PHONETIC_FILE, WORDS_FILE};
use crate::model::ArchivedEntry;

/// A read-only dictionary backed by memory-mapped index files.
pub struct Dictionary {
    words: Map<Mmap>,
    phonetic: Map<Mmap>,
    entries: Mmap,
}

impl Dictionary {
    /// Opens the index files in `dir` and validates `entries.bin` once.
    pub fn open(dir: &Path) -> Result<Self> {
        let words = open_fst(&dir.join(WORDS_FILE))?;
        let phonetic = open_fst(&dir.join(PHONETIC_FILE))?;

        let path = dir.join(ENTRIES_FILE);
        let entries = map_file(&path)?;
        let table = rkyv::access::<ArchivedEntryTable, rkyv::rancor::Error>(&entries)
            .with_context(|| format!("{} is corrupted", path.display()))?;
        if table.entries.len() != words.len() || table.frequencies.len() != words.len() {
            bail!("index files are out of sync; rebuild them with build_dict");
        }

        Ok(Self {
            words,
            phonetic,
            entries,
        })
    }

    fn table(&self) -> &ArchivedEntryTable {
        // SAFETY: the bytes were validated in `open`, and the read-only mapping never changes.
        unsafe { rkyv::access_unchecked::<ArchivedEntryTable>(&self.entries) }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Entry at `index`, as stored in the fst values.
    pub fn entry(&self, index: u64) -> Option<&ArchivedEntry> {
        self.table().entries.get(usize::try_from(index).ok()?)
    }

    /// Word frequency at `index`; 0 if unknown.
    pub fn frequency(&self, index: u64) -> u64 {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.table().frequencies.get(i))
            .map_or(0, |f| f.to_native())
    }

    /// Index of an exact lowercased key.
    pub fn get(&self, key: &str) -> Option<u64> {
        self.words.get(key)
    }

    /// Headword index: lowercased word -> entry index.
    pub fn words(&self) -> &Map<Mmap> {
        &self.words
    }

    /// Phonetic index: `code \0 word` -> entry index.
    pub fn phonetic(&self) -> &Map<Mmap> {
        &self.phonetic
    }
}

fn open_fst(path: &Path) -> Result<Map<Mmap>> {
    Map::new(map_file(path)?).with_context(|| format!("{} is not a valid fst", path.display()))
}

fn map_file(path: &Path) -> Result<Mmap> {
    let file = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    // SAFETY: index files are written once by build_dict and not modified while mapped.
    unsafe { Mmap::map(&file) }.with_context(|| format!("failed to map {}", path.display()))
}
