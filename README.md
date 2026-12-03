# Dictionary

Offline English-Korean, Korean-English, and English-English dictionary in the terminal,
with real-time autocomplete and spelling correction.

```
┌ Dictionary · EN→KO ────────────────────────────────────────────┐
│> children                                                      │
└────────────────────────────────────────────────────────────────┘
┌ Words ───────────┐┌────────────────────────────────────────────┐
│▶ children        ││children  /ˈt͡ʃɪldɹən/                       │
│  childrens       ││                                            │
│  childrenswear   ││English definitions                         │
│  childrenite     ││                                            │
│  childrenless    ││[noun]                                      │
│  children's game ││ 1. plural of child                         │
│  children's home ││ 2. plural of childer                       │
│  children-in-law ││                                            │
│  children's games││[name]                                      │
│  children's homes││ 1. A surname.                              │
└──────────────────┘└───────────────────────────────── 1-10/71 ↓ ┘
 ↑↓ Move  PgUp/PgDn Scroll  Enter Select  Esc Clear  Ctrl+C Quit
```

## Features

- **Automatic direction**: input containing Hangul is looked up Korean -> English (`KO→EN`),
  anything else English -> Korean (`EN→KO`). The input box shows the current direction.
- **English definitions**: English words show their Korean meanings first, then English
  definitions, so words without a Korean meaning (e.g. "cluster") are still explained.
- **Base words**: inflections and misspellings show their base word below them
  ("children" -> "child", "recieve" -> "receive").
- **Scrolling**: long entries scroll with `PgUp` / `PgDn`; the pane border shows the visible
  lines and whether more content is above or below.
- **Autocomplete**: words starting with the input, exact match first, then by frequency.
- **Spelling correction**: Levenshtein candidates (distance 1 for words up to 4 letters, 2 otherwise)
  plus adjacent transpositions ("teh" -> "the"), ranked with Damerau-Levenshtein and word frequency.
- **Sound-alike correction**: Double Metaphone ("fone" -> "phone").
- Corrections follow completions unless the input is a word with Korean meanings.
  They apply to English input only.

## Usage

1. Download the source data into `data/raw/`:

   ```sh
   curl -L -o data/raw/ko-extract.jsonl.gz https://kaikki.org/dictionary/downloads/ko/ko-extract.jsonl.gz
   curl -L -o data/raw/kaikki.org-dictionary-English.jsonl.gz https://kaikki.org/dictionary/English/kaikki.org-dictionary-English.jsonl.gz
   curl -L -o data/raw/kaikki.org-dictionary-Korean.jsonl.gz https://kaikki.org/dictionary/Korean/kaikki.org-dictionary-Korean.jsonl.gz
   curl -L -o data/raw/en_full.txt https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/en/en_full.txt
   ```

2. Build the indexes (about 20 seconds and 1.5 GB of memory; about 280 MB output for
   1.4 million words; only the parts in use are loaded into memory at run time). They are written to `~/.local/share/dictionary/`
   (or `$XDG_DATA_HOME/dictionary`):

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
cargo run --release --example search_probe -- app recieve teh fone cluster 사과
```

## Keys

| Key | Action |
| --- | --- |
| Typing | Updates candidates and meaning on every key |
| `↑` `↓` | Move between candidates |
| `PgUp` `PgDn` | Scroll the meaning pane by one page |
| `Enter` | Put the selected word into the input |
| `Esc` | Clear the input |
| `Ctrl+C` | Quit |

## Layout

| Path | Role |
| --- | --- |
| `src/bin/build_dict.rs` | Converts `data/raw/` into the index directory |
| `src/main.rs` | TUI entry point |
| `src/import/` | Parses Wiktionary JSONL and the frequency list, merges sources |
| `src/store/` | Writes and memory-maps `words.fst`, `phonetic.fst`, `entries.bin` (rkyv), `format` |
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
  Words come from Korean Wiktionary English entries (Korean glosses), English Wiktionary
  English entries (English definitions and Korean translations), and English Wiktionary
  Korean entries (English glosses). Korean translations are also reversed into
  Korean -> English entries.
- Word frequencies: [FrequencyWords](https://github.com/hermitdave/FrequencyWords) (OpenSubtitles 2018): CC BY-SA 4.0.
