//! Memory-maps the built files and looks up entries.

use std::fs::{self, File};
use std::path::Path;

use anyhow::{Context, Result, bail};
use fst::Map;
use memmap2::Mmap;

use super::{
    ArchivedEntryTable, ENTRIES_FILE, FORMAT_FILE, PHONETIC_FILE, WORDS_FILE, format_stamp,
};
use crate::model::ArchivedEntry;

/// A read-only dictionary backed by memory-mapped index files.
pub struct Dictionary {
    words: Map<Mmap>,
    phonetic: Map<Mmap>,
    entries: Mmap,
}

impl Dictionary {
    /// Opens the index files in `dir`.
    ///
    /// `entries.bin` is not validated here, because that reads the whole file:
    /// build_dict validates it when writing, and the `format` file confirms that
    /// it was written completely by a build with the current layout.
    pub fn open(dir: &Path) -> Result<Self> {
        let words = open_fst(&dir.join(WORDS_FILE))?;
        let phonetic = open_fst(&dir.join(PHONETIC_FILE))?;

        let path = dir.join(ENTRIES_FILE);
        let entries = map_file(&path)?;
        let format_path = dir.join(FORMAT_FILE);
        let stamp = fs::read_to_string(&format_path).unwrap_or_default();
        if stamp != format_stamp(entries.len() as u64) {
            bail!(
                "index files in {} are missing, incomplete, or from an older version; \
                 rebuild them with build_dict",
                dir.display()
            );
        }

        let dict = Self {
            words,
            phonetic,
            entries,
        };
        let table = dict.table();
        if table.entries.len() != dict.words.len() || table.frequencies.len() != dict.words.len() {
            bail!("index files are out of sync; rebuild them with build_dict");
        }
        Ok(dict)
    }

    /// Opens the index files in `dir` and fully validates `entries.bin`.
    /// Slower than [`Self::open`]: it reads the whole file.
    pub fn open_verified(dir: &Path) -> Result<Self> {
        let dict = Self::open(dir)?;
        let path = dir.join(ENTRIES_FILE);
        rkyv::access::<ArchivedEntryTable, rkyv::rancor::Error>(&dict.entries)
            .with_context(|| format!("{} is corrupted", path.display()))?;
        Ok(dict)
    }

    fn table(&self) -> &ArchivedEntryTable {
        // SAFETY: build_dict validated these bytes before writing them, and the `format`
        // file (checked in `open`) shows they are the complete output of that build.
        // The read-only mapping never changes while mapped.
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

    /// Entry of an exact lowercased key.
    pub fn entry_by_key(&self, key: &str) -> Option<&ArchivedEntry> {
        self.entry(self.get(key)?)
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
