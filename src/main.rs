//! Entry point for the TUI dictionary.

use std::path::PathBuf;

use clap::Parser;
use dictionary::store;

#[derive(Parser)]
#[command(version, about = "Offline English-Korean dictionary")]
struct Args {
    /// Directory containing the index files
    /// [default: $DICTIONARY_DATA, or ~/.local/share/dictionary]
    #[arg(long)]
    data: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let data = match args.data {
        Some(dir) => dir,
        None => store::default_dir()?,
    };
    dictionary::tui::run(&data)
}
