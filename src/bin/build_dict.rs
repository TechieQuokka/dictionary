//! Converts raw source data (Wiktionary JSONL, word frequency list) into search indexes.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use clap::Parser;
use dictionary::import::{Merger, frequency, kaikki};
use dictionary::store::reader::Dictionary;
use dictionary::store::{self, ENTRIES_FILE, FORMAT_FILE, PHONETIC_FILE, WORDS_FILE, writer};

#[derive(Parser)]
#[command(version, about = "Build dictionary indexes from raw Wiktionary data")]
struct Args {
    /// Korean Wiktionary extract (gzip JSONL)
    #[arg(long, default_value = "data/raw/ko-extract.jsonl.gz")]
    korean: PathBuf,
    /// English Wiktionary extract of English words (gzip JSONL)
    #[arg(
        long,
        default_value = "data/raw/kaikki.org-dictionary-English.jsonl.gz"
    )]
    english: PathBuf,
    /// English Wiktionary extract of Korean words (gzip JSONL)
    #[arg(long, default_value = "data/raw/kaikki.org-dictionary-Korean.jsonl.gz")]
    korean_words: PathBuf,
    /// Word frequency list (`word count` per line)
    #[arg(long, default_value = "data/raw/en_full.txt")]
    frequency: PathBuf,
    /// Output directory for the index files
    /// [default: $DICTIONARY_DATA, or ~/.local/share/dictionary]
    #[arg(long)]
    out: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let out = match args.out {
        Some(dir) => dir,
        None => store::default_dir()?,
    };
    let start = Instant::now();

    let mut merger = Merger::new();

    let korean = kaikki::read_gz_jsonl(&args.korean, kaikki::parse_korean_line)?;
    println!("Korean edition: {} English entries", korean.len());
    merger.add_all(korean, false);

    let mut english = 0;
    let mut reversed = Vec::new();
    kaikki::for_each_line(&args.english, |line| {
        let parsed = kaikki::parse_english_line(line);
        if let Some(entry) = parsed.entry {
            english += 1;
            merger.add(entry, true);
        }
        reversed.extend(parsed.reversed);
    })?;
    println!("English edition: {english} English entries");

    let korean_words = kaikki::read_gz_jsonl(&args.korean_words, kaikki::parse_korean_word_line)?;
    println!("English edition: {} Korean entries", korean_words.len());
    merger.add_all(korean_words, false);

    // Translation tables come last, so dictionary glosses of Korean words are listed first.
    println!("Translation tables: {} Korean entries", reversed.len());
    for entry in reversed {
        merger.add_new_glosses(entry);
    }

    println!("Merged: {} words", merger.len());
    let entries = merger.finish();

    let frequencies = frequency::read(&args.frequency)?;
    let covered = entries
        .iter()
        .filter(|e| frequencies.contains_key(&e.key()))
        .count();
    println!("Frequency: {covered} of {} words covered", entries.len());

    let stats = writer::write(&out, entries, &frequencies)?;
    println!(
        "Wrote {} words, {} phonetic keys to {}",
        stats.words,
        stats.phonetic_keys,
        out.display()
    );
    let dict = Dictionary::open_verified(&out)?;
    println!("Verified {} words", dict.len());
    for name in [WORDS_FILE, PHONETIC_FILE, ENTRIES_FILE, FORMAT_FILE] {
        let size = fs::metadata(out.join(name))?.len();
        println!("  {name}: {:.1} MB", size as f64 / 1_000_000.0);
    }
    println!("Done in {:.1?}", start.elapsed());
    Ok(())
}
