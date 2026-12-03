//! Converts raw source data (Wiktionary JSONL, word frequency list) into search indexes.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use clap::Parser;
use dictionary::import::{self, frequency, kaikki};
use dictionary::store::{self, ENTRIES_FILE, PHONETIC_FILE, WORDS_FILE, writer};

#[derive(Parser)]
#[command(version, about = "Build dictionary indexes from raw Wiktionary data")]
struct Args {
    /// Korean Wiktionary extract (gzip JSONL)
    #[arg(long, default_value = "data/raw/ko-extract.jsonl.gz")]
    korean: PathBuf,
    /// English Wiktionary extract (gzip JSONL)
    #[arg(
        long,
        default_value = "data/raw/kaikki.org-dictionary-English.jsonl.gz"
    )]
    english: PathBuf,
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

    let primary = kaikki::read_gz_jsonl(&args.korean, kaikki::parse_korean_line)?;
    println!("Korean edition: {} entries", primary.len());

    let secondary = kaikki::read_gz_jsonl(&args.english, kaikki::parse_english_line)?;
    println!("English edition: {} entries", secondary.len());

    let entries = import::merge(primary, secondary);
    println!("Merged: {} words", entries.len());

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
    for name in [WORDS_FILE, PHONETIC_FILE, ENTRIES_FILE] {
        let size = fs::metadata(out.join(name))?.len();
        println!("  {name}: {:.1} MB", size as f64 / 1_000_000.0);
    }
    println!("Done in {:.1?}", start.elapsed());
    Ok(())
}
