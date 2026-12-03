//! Writes words.fst, phonetic.fst, and entries.bin.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

use anyhow::{Context, Result};
use fst::MapBuilder;

use super::{
    ArchivedEntryTable, ENTRIES_FILE, EntryTable, FORMAT_FILE, PHONETIC_FILE, WORDS_FILE,
    format_stamp, phonetic_key,
};
use crate::model::Entry;
use crate::search::phonetic::PhoneticEncoder;

/// Summary of a build.
#[derive(Debug, Clone, Copy)]
pub struct BuildStats {
    pub words: usize,
    pub phonetic_keys: usize,
}

/// Writes all index files into `dir`, creating it if needed.
///
/// Entries are sorted and deduplicated by key, so their positions become the fst values.
/// `entries.bin` is validated here, once, so the reader can skip validation; the
/// `format` file is written last, so an interrupted build is detected on open.
pub fn write(
    dir: &Path,
    mut entries: Vec<Entry>,
    frequencies: &HashMap<String, u64>,
) -> Result<BuildStats> {
    fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let format_path = dir.join(FORMAT_FILE);
    if format_path.exists() {
        fs::remove_file(&format_path)
            .with_context(|| format!("failed to remove {}", format_path.display()))?;
    }

    entries.sort_by_key(Entry::key);
    entries.dedup_by_key(|e| e.key());
    let keys: Vec<String> = entries.iter().map(Entry::key).collect();

    write_fst(
        &dir.join(WORDS_FILE),
        keys.iter().map(|k| k.as_bytes().to_vec()).zip(0..),
    )?;

    let encoder = PhoneticEncoder::default();
    let mut phonetic: Vec<(Vec<u8>, u64)> = Vec::new();
    for (index, key) in (0..).zip(&keys) {
        for code in encoder.codes(key) {
            phonetic.push((phonetic_key(&code, key), index));
        }
    }
    phonetic.sort_unstable();
    phonetic.dedup_by(|a, b| a.0 == b.0);
    let phonetic_keys = phonetic.len();
    write_fst(&dir.join(PHONETIC_FILE), phonetic.into_iter())?;

    let table = EntryTable {
        frequencies: keys
            .iter()
            .map(|k| frequencies.get(k).copied().unwrap_or(0))
            .collect(),
        entries,
    };
    let bytes =
        rkyv::to_bytes::<rkyv::rancor::Error>(&table).context("failed to serialize entries")?;
    drop(table);
    rkyv::access::<ArchivedEntryTable, rkyv::rancor::Error>(&bytes)
        .context("serialized entries failed validation")?;
    let path = dir.join(ENTRIES_FILE);
    fs::write(&path, &bytes).with_context(|| format!("failed to write {}", path.display()))?;
    fs::write(&format_path, format_stamp(bytes.len() as u64))
        .with_context(|| format!("failed to write {}", format_path.display()))?;

    Ok(BuildStats {
        words: keys.len(),
        phonetic_keys,
    })
}

/// Writes sorted, unique `(key, value)` pairs to an fst map file.
fn write_fst(path: &Path, pairs: impl Iterator<Item = (Vec<u8>, u64)>) -> Result<()> {
    let file =
        File::create(path).with_context(|| format!("failed to create {}", path.display()))?;
    let mut builder = MapBuilder::new(BufWriter::new(file))?;
    for (key, value) in pairs {
        builder
            .insert(&key, value)
            .with_context(|| format!("failed to insert key into {}", path.display()))?;
    }
    builder.into_inner()?.flush()?;
    Ok(())
}
