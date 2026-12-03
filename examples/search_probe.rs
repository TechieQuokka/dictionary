//! Prints search results and timings for queries, without the TUI.
//!
//! Usage: cargo run --release --example search_probe -- app recieve teh fone 사과

use std::time::Instant;

use dictionary::search::{MatchKind, search};
use dictionary::store::{self, reader::Dictionary};

fn main() -> anyhow::Result<()> {
    let start = Instant::now();
    let dict = Dictionary::open(&store::default_dir()?)?;
    println!("Opened {} words in {:.2?}\n", dict.len(), start.elapsed());

    for query in std::env::args().skip(1) {
        let start = Instant::now();
        let result = search(&dict, &query, 8);
        let elapsed = start.elapsed();

        let hits: Vec<String> = result
            .hits
            .iter()
            .map(|h| match h.kind {
                MatchKind::Prefix => h.word.clone(),
                MatchKind::Spelling => format!("{} (spell)", h.word),
                MatchKind::Sound => format!("{} (sound)", h.word),
            })
            .collect();
        println!(
            "{query:<12} {elapsed:>10.2?}  {:?}: {}",
            result.kind,
            hits.join(", ")
        );

        if let Some(entry) = result.hits.first().and_then(|h| dict.entry(h.index)) {
            // Meanings in the other language first, then English definitions.
            let sense = entry.senses.first().or(entry.definitions.first());
            if let Some(sense) = sense {
                let glosses: Vec<&str> = sense.glosses.iter().map(|g| g.as_str()).collect();
                println!(
                    "{:<12} {:>10}  -> {} [{}] {}",
                    "",
                    "",
                    entry.word,
                    sense.pos,
                    glosses.join(", ")
                );
            }
            let bases: Vec<&str> = entry.bases.iter().map(|b| b.as_str()).collect();
            if !bases.is_empty() {
                println!("{:<12} {:>10}  -> base: {}", "", "", bases.join(", "));
            }
            println!();
        }
    }
    Ok(())
}
