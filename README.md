# Dictionary

Offline English-Korean dictionary in the terminal, with real-time autocomplete and spelling correction.

```
┌ Dictionary ──────────────────────────────────────────┐
│> recieve                                             │
└──────────────────────────────────────────────────────┘
┌ Did you mean? ─┐┌────────────────────────────────────┐
│▶ receive spell ││receive                             │
│  relieve spell ││                                    │
│  Recife  spell ││[verb]                              │
│                ││ 1. 받다.                           │
└────────────────┘└────────────────────────────────────┘
 ↑↓ Move  Enter Select  Esc Clear  Ctrl+C Quit
```

## Features

- **Autocomplete**: words starting with the input, exact match first, then by frequency.
- **Spelling correction**: Levenshtein candidates (distance 1 for words up to 4 letters, 2 otherwise)
  plus adjacent transpositions ("teh" -> "the"), ranked with Damerau-Levenshtein and word frequency.
- **Sound-alike correction**: Double Metaphone ("fone" -> "phone").
- Corrections follow completions whenever the input is not an exact word.

## Usage

1. Download the source data into `data/raw/`:

   ```sh
   curl -L -o data/raw/ko-extract.jsonl.gz https://kaikki.org/dictionary/downloads/ko/ko-extract.jsonl.gz
   curl -L -o data/raw/kaikki.org-dictionary-English.jsonl.gz https://kaikki.org/dictionary/English/kaikki.org-dictionary-English.jsonl.gz
   curl -L -o data/raw/en_full.txt https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/en/en_full.txt
   ```

2. Build the indexes (about 10 seconds, about 7 MB output). They are written to
   `~/.local/share/dictionary/` (or `$XDG_DATA_HOME/dictionary`):

   ```sh
   cargo run --release --bin build_dict
   ```

3. Install and run the dictionary:

   ```sh
   cargo install --path .
   dictionary
   ```

   Or run it without installing: `cargo run --release`.

The index directory can be changed with the `DICTIONARY_DATA` environment variable,
or per run with `dictionary --data <dir>` and `build_dict --out <dir>`.

To try searches without the TUI:

```sh
cargo run --release --example search_probe -- app recieve teh fone
```

## Keys

| Key | Action |
| --- | --- |
| Typing | Updates candidates and meaning on every key |
| `↑` `↓` | Move between candidates |
| `Enter` | Put the selected word into the input |
| `Esc` | Clear the input |
| `Ctrl+C` | Quit |

## Layout

| Path | Role |
| --- | --- |
| `src/bin/build_dict.rs` | Converts `data/raw/` into the index directory |
| `src/main.rs` | TUI entry point |
| `src/import/` | Parses Wiktionary JSONL and the frequency list, merges sources |
| `src/store/` | Writes and memory-maps `words.fst`, `phonetic.fst`, `entries.bin` (rkyv) |
| `src/search/` | Prefix, fuzzy (Levenshtein / Damerau-Levenshtein), phonetic (Double Metaphone) |
| `src/tui/` | App state, key handling, rendering (ratatui + crossterm) |

## License

The source code is licensed under the [PolyForm Noncommercial License 1.0.0](LICENSE.md).

- Free for personal use, research, study, hobby projects, and noncommercial organizations.
- Commercial use is not permitted. Contact the author for a commercial license.

## Data

The dictionary data is **not** included in this repository. It is downloaded separately
(see [Usage](#usage)) and keeps its own licenses, which are not covered by the license above:

- Korean and English Wiktionary data via [kaikki.org](https://kaikki.org/) (wiktextract): CC BY-SA 4.0.
  Words come from Korean Wiktionary English entries (Korean glosses) merged with
  English Wiktionary Korean translations.
- Word frequencies: [FrequencyWords](https://github.com/hermitdave/FrequencyWords) (OpenSubtitles 2018): CC BY-SA 4.0.
