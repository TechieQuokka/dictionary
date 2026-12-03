//! Parser for Wiktionary JSONL data from kaikki.org.
//!
//! Three sources are supported:
//! - Korean Wiktionary extract: English entries with Korean glosses.
//! - English Wiktionary, English words: English definitions and Korean translations.
//!   The Korean translations are also reversed into Korean -> English entries.
//! - English Wiktionary, Korean words: Korean entries with English glosses.

use std::borrow::Cow;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use serde::Deserialize;

use crate::model::{Entry, Sense};
use crate::search::contains_hangul;

#[derive(Deserialize)]
struct RawEntry<'a> {
    word: String,
    #[serde(default, borrow)]
    lang_code: Cow<'a, str>,
    #[serde(default)]
    pos: String,
    #[serde(default, borrow)]
    senses: Vec<RawSense<'a>>,
    #[serde(default)]
    sounds: Vec<RawSound>,
    #[serde(default, borrow)]
    translations: Vec<RawTranslation<'a>>,
    #[serde(default)]
    categories: Vec<RawCategory>,
}

#[derive(Deserialize)]
struct RawSense<'a> {
    #[serde(default)]
    glosses: Vec<String>,
    #[serde(default, borrow)]
    translations: Vec<RawTranslation<'a>>,
    #[serde(default, borrow)]
    form_of: Vec<RawLink<'a>>,
    #[serde(default, borrow)]
    alt_of: Vec<RawLink<'a>>,
    #[serde(default, borrow)]
    tags: Vec<Cow<'a, str>>,
}

/// `alt_of` senses with these tags point to longer words, not to a base word
/// ("did" is also an initialism of "direct inward dialing").
const SHORT_FORM_TAGS: &[&str] = &["abbreviation", "acronym", "ellipsis", "initialism"];

impl RawSense<'_> {
    /// Base word links: all `form_of` links ("children" -> "child"), and, with
    /// `with_alt`, the first `alt_of` link unless the sense is a short form.
    /// Later `alt_of` links are often fragments of the gloss ("teh" -> "the", "for humorous").
    fn base_links(&self, with_alt: bool) -> impl Iterator<Item = &RawLink<'_>> {
        let short_form = self
            .tags
            .iter()
            .any(|t| SHORT_FORM_TAGS.contains(&t.as_ref()));
        let alt = if with_alt && !short_form {
            self.alt_of.first()
        } else {
            None
        };
        self.form_of.iter().chain(alt)
    }

    fn is_link(&self) -> bool {
        !self.form_of.is_empty() || !self.alt_of.is_empty()
    }

    /// The most specific gloss: kaikki lists parent senses before the sense itself.
    fn last_gloss(&self) -> Option<&str> {
        self.glosses
            .iter()
            .rev()
            .map(|g| g.trim())
            .find(|g| !g.is_empty())
    }
}

#[derive(Deserialize)]
struct RawSound {
    ipa: Option<String>,
}

#[derive(Deserialize)]
struct RawTranslation<'a> {
    #[serde(borrow)]
    lang_code: Option<Cow<'a, str>>,
    #[serde(borrow)]
    word: Option<Cow<'a, str>>,
    #[serde(borrow)]
    sense: Option<Cow<'a, str>>,
}

/// A link to another word (`form_of`, `alt_of`).
#[derive(Deserialize)]
struct RawLink<'a> {
    #[serde(borrow)]
    word: Option<Cow<'a, str>>,
}

/// Categories are plain strings in some editions and objects in others.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawCategory {
    Name(String),
    Object { name: String },
}

impl RawCategory {
    fn name(&self) -> &str {
        match self {
            Self::Name(name) | Self::Object { name } => name,
        }
    }
}

/// Maximum number of base words kept per entry (abbreviations can point to many).
const MAX_BASES: usize = 3;

/// Maps a Korean Wiktionary category (e.g. "영어 명사") to a part of speech.
fn pos_from_korean_category(category: &str) -> Option<&'static str> {
    let pos = category.strip_prefix("영어 ")?;
    Some(match pos {
        "명사" => "noun",
        "동사" => "verb",
        "형용사" => "adj",
        "부사" => "adv",
        "대명사" => "pron",
        "전치사" => "prep",
        "접속사" => "conj",
        "감탄사" => "intj",
        "관사" => "article",
        "수사" => "num",
        "한정사" => "det",
        _ => return None,
    })
}

fn first_ipa(sounds: &[RawSound]) -> Option<String> {
    sounds
        .iter()
        .filter_map(|s| s.ipa.as_deref())
        .map(str::trim)
        .find(|ipa| !ipa.is_empty())
        .map(str::to_owned)
}

/// Lowercased base words from [`RawSense::base_links`], excluding `word` itself.
/// `accept` filters the base words (e.g. Korean entries keep only Hangul bases).
fn bases(word: &str, senses: &[RawSense], accept: fn(&str) -> bool) -> Vec<String> {
    let own = word.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    // `alt_of` links count only when the word has no meaning of its own:
    // "recieve" -> "receive", but not "cluster" -> "clusterfuck" (a clipping sense).
    let with_alt = senses
        .iter()
        .filter(|s| s.last_gloss().is_some())
        .all(RawSense::is_link);
    for link in senses.iter().flat_map(|s| s.base_links(with_alt)) {
        let Some(base) = link
            .word
            .as_deref()
            .map(str::trim)
            .filter(|b| !b.is_empty())
        else {
            continue;
        };
        let base = base.to_lowercase();
        if base != own && accept(&base) && !out.contains(&base) {
            out.push(base);
        }
        if out.len() == MAX_BASES {
            break;
        }
    }
    out
}

/// One sense per raw sense, holding its most specific gloss.
fn gloss_senses(pos: &str, senses: &[RawSense]) -> Vec<Sense> {
    let mut out: Vec<Sense> = Vec::new();
    for gloss in senses.iter().filter_map(RawSense::last_gloss) {
        let sense = Sense {
            pos: pos.to_owned(),
            note: None,
            glosses: vec![gloss.to_owned()],
        };
        if !out.contains(&sense) {
            out.push(sense);
        }
    }
    out
}

/// Parses one line of the Korean Wiktionary extract.
/// Returns `None` for non-English entries or entries without glosses.
pub fn parse_korean_line(line: &str) -> Option<Entry> {
    let raw: RawEntry = serde_json::from_str(line).ok()?;
    if raw.lang_code != "en" {
        return None;
    }

    let pos = if raw.pos.is_empty() || raw.pos == "unknown" {
        raw.categories
            .iter()
            .find_map(|c| pos_from_korean_category(c.name()))
            .unwrap_or("unknown")
            .to_owned()
    } else {
        raw.pos.clone()
    };

    // One sense per raw sense, so each meaning is listed separately.
    let senses: Vec<Sense> = raw
        .senses
        .iter()
        .map(|s| {
            s.glosses
                .iter()
                .map(|g| g.trim())
                .filter(|g| !g.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .filter(|glosses| !glosses.is_empty())
        .map(|glosses| Sense {
            pos: pos.clone(),
            note: None,
            glosses,
        })
        .collect();
    if senses.is_empty() {
        return None;
    }

    Some(Entry {
        word: raw.word,
        ipa: first_ipa(&raw.sounds),
        senses,
        ..Entry::default()
    })
}

/// Entries produced from one line of the English Wiktionary (English words).
#[derive(Debug, Default)]
pub struct EnglishLine {
    /// The English word: Korean translations, English definitions, and base words.
    pub entry: Option<Entry>,
    /// Korean words from the translation tables, with this English word as their meaning.
    pub reversed: Vec<Entry>,
}

/// Parses one line of the English Wiktionary extract of English words.
pub fn parse_english_line(line: &str) -> EnglishLine {
    let Ok(raw) = serde_json::from_str::<RawEntry>(line) else {
        return EnglishLine::default();
    };
    if raw.lang_code != "en" {
        return EnglishLine::default();
    }

    // Group Korean translations by their English sense description, keeping order.
    let mut senses: Vec<Sense> = Vec::new();
    let mut reversed: Vec<Entry> = Vec::new();
    let all = raw
        .translations
        .iter()
        .chain(raw.senses.iter().flat_map(|s| s.translations.iter()));
    for tr in all {
        if tr.lang_code.as_deref() != Some("ko") {
            continue;
        }
        let Some(word) = tr.word.as_deref().map(str::trim).filter(|w| !w.is_empty()) else {
            continue;
        };
        let note = tr.sense.as_deref().map(str::trim).filter(|s| !s.is_empty());
        match senses.iter_mut().find(|s| s.note.as_deref() == note) {
            Some(sense) => {
                if !sense.glosses.iter().any(|g| g == word) {
                    sense.glosses.push(word.to_owned());
                }
            }
            None => senses.push(Sense {
                pos: raw.pos.clone(),
                note: note.map(str::to_owned),
                glosses: vec![word.to_owned()],
            }),
        }

        if contains_hangul(word) {
            let sense = Sense {
                pos: raw.pos.clone(),
                note: note.map(str::to_owned),
                glosses: vec![raw.word.clone()],
            };
            match reversed.iter_mut().find(|e| e.word == word) {
                Some(entry) => {
                    if !entry.senses.contains(&sense) {
                        entry.senses.push(sense);
                    }
                }
                None => reversed.push(Entry {
                    word: word.to_owned(),
                    senses: vec![sense],
                    ..Entry::default()
                }),
            }
        }
    }

    let definitions = gloss_senses(&raw.pos, &raw.senses);
    let bases = bases(&raw.word, &raw.senses, |_| true);
    let entry = (!senses.is_empty() || !definitions.is_empty()).then(|| Entry {
        ipa: first_ipa(&raw.sounds),
        senses,
        definitions,
        bases,
        word: raw.word,
    });
    EnglishLine { entry, reversed }
}

/// Parses one line of the English Wiktionary extract of Korean words.
/// Returns `None` for entries without Hangul (e.g. hanja characters) or without glosses.
pub fn parse_korean_word_line(line: &str) -> Option<Entry> {
    let raw: RawEntry = serde_json::from_str(line).ok()?;
    if raw.lang_code != "ko" || !contains_hangul(&raw.word) {
        return None;
    }
    let senses = gloss_senses(&raw.pos, &raw.senses);
    if senses.is_empty() {
        return None;
    }
    Some(Entry {
        ipa: first_ipa(&raw.sounds),
        bases: bases(&raw.word, &raw.senses, contains_hangul),
        senses,
        word: raw.word,
        ..Entry::default()
    })
}

/// Calls `f` with every line of a gzip-compressed JSONL file.
pub fn for_each_line(path: &Path, mut f: impl FnMut(&str)) -> Result<()> {
    let file = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let mut reader = BufReader::new(GzDecoder::new(file));
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader
            .read_line(&mut line)
            .with_context(|| format!("failed to read {}", path.display()))?;
        if read == 0 {
            return Ok(());
        }
        f(&line);
    }
}

/// Reads a gzip-compressed JSONL file and parses every line with `parse`.
pub fn read_gz_jsonl(path: &Path, parse: fn(&str) -> Option<Entry>) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for_each_line(path, |line| entries.extend(parse(line)))?;
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn korean_line_uses_category_when_pos_unknown() {
        let line = r#"{"word":"plosive","lang_code":"en","pos":"unknown","senses":[{"glosses":["음성론에 일컫는 파열음."]}],"categories":["영어 명사"],"sounds":[{"ipa":"plóusiv"}]}"#;
        let entry = parse_korean_line(line).unwrap();
        assert_eq!(entry.word, "plosive");
        assert_eq!(entry.ipa.as_deref(), Some("plóusiv"));
        assert_eq!(entry.senses[0].pos, "noun");
        assert_eq!(entry.senses[0].glosses, ["음성론에 일컫는 파열음."]);
    }

    #[test]
    fn korean_line_keeps_each_sense_separate() {
        let line = r#"{"word":"bank","lang_code":"en","pos":"noun","senses":[{"glosses":["은행"]},{"glosses":[" "]},{"glosses":["둑"]}]}"#;
        let entry = parse_korean_line(line).unwrap();
        assert_eq!(entry.senses.len(), 2);
        assert_eq!(entry.senses[0].glosses, ["은행"]);
        assert_eq!(entry.senses[1].glosses, ["둑"]);
    }

    #[test]
    fn korean_line_skips_other_languages() {
        let line = r#"{"word":"사전","lang_code":"ko","pos":"noun","senses":[{"glosses":["dictionary"]}]}"#;
        assert!(parse_korean_line(line).is_none());
    }

    #[test]
    fn english_line_groups_translations_by_sense() {
        let line = r#"{"word":"dictionary","lang_code":"en","pos":"noun","sounds":[{"ipa":"/ˈdɪk.ʃə.nə.ɹi/"}],
            "translations":[
                {"lang_code":"ko","word":"사전","sense":"reference work"},
                {"lang_code":"ja","word":"辞書","sense":"reference work"},
                {"lang_code":"ko","word":"자서","sense":"reference work"},
                {"lang_code":"ko","word":"사전","sense":"reference work"},
                {"lang_code":"ko","word":"딕셔너리","sense":"data structure"}
            ]}"#
            .replace('\n', "");
        let parsed = parse_english_line(&line);
        let entry = parsed.entry.unwrap();
        assert_eq!(entry.ipa.as_deref(), Some("/ˈdɪk.ʃə.nə.ɹi/"));
        assert_eq!(entry.senses.len(), 2);
        assert_eq!(entry.senses[0].note.as_deref(), Some("reference work"));
        assert_eq!(entry.senses[0].glosses, ["사전", "자서"]);
        assert_eq!(entry.senses[1].glosses, ["딕셔너리"]);

        // Korean words are reversed into entries with the English word as their meaning.
        let reversed: Vec<&str> = parsed.reversed.iter().map(|e| e.word.as_str()).collect();
        assert_eq!(reversed, ["사전", "자서", "딕셔너리"]);
        assert_eq!(parsed.reversed[0].senses[0].glosses, ["dictionary"]);
        assert_eq!(
            parsed.reversed[0].senses[0].note.as_deref(),
            Some("reference work")
        );
    }

    #[test]
    fn english_line_keeps_definitions_without_korean() {
        let line = r#"{"word":"cluster","lang_code":"en","pos":"noun","senses":[
                {"glosses":["A group of items close to each other."]},
                {"glosses":["A group of items close to each other.","A group of computers that work together."]}
            ],"translations":[{"lang_code":"de","word":"Gruppe"}]}"#
            .replace('\n', "");
        let parsed = parse_english_line(&line);
        let entry = parsed.entry.unwrap();
        assert!(entry.senses.is_empty());
        let definitions: Vec<&str> = entry
            .definitions
            .iter()
            .map(|d| d.glosses[0].as_str())
            .collect();
        assert_eq!(
            definitions,
            [
                "A group of items close to each other.",
                "A group of computers that work together."
            ]
        );
        assert!(parsed.reversed.is_empty());
    }

    #[test]
    fn english_line_links_inflections_to_base_words() {
        let line = r#"{"word":"children","lang_code":"en","pos":"noun","senses":[{"glosses":["plural of child"],"form_of":[{"word":"child"}]}]}"#;
        let entry = parse_english_line(line).entry.unwrap();
        assert_eq!(entry.bases, ["child"]);
        assert_eq!(entry.definitions[0].glosses, ["plural of child"]);
    }

    #[test]
    fn english_line_skips_short_forms_and_gloss_fragments() {
        let line = r#"{"word":"did","lang_code":"en","pos":"verb","senses":[
                {"glosses":["simple past of do"],"form_of":[{"word":"do"}]},
                {"glosses":["Initialism of direct inward dialing."],"tags":["alt-of","initialism"],"alt_of":[{"word":"direct inward dialing"}]},
                {"glosses":["Misspelling of the."],"tags":["alt-of","misspelling"],"alt_of":[{"word":"the"},{"word":"for humorous"}]}
            ]}"#
            .replace('\n', "");
        let entry = parse_english_line(&line).entry.unwrap();
        assert_eq!(entry.bases, ["do", "the"]);
    }

    #[test]
    fn english_line_ignores_alt_links_of_words_with_own_meanings() {
        let line = r#"{"word":"cluster","lang_code":"en","pos":"noun","senses":[
                {"glosses":["A group of items close to each other."]},
                {"glosses":["Clipping of clusterfuck."],"tags":["alt-of","clipping"],"alt_of":[{"word":"clusterfuck"}]}
            ]}"#
            .replace('\n', "");
        assert!(parse_english_line(&line).entry.unwrap().bases.is_empty());
    }

    #[test]
    fn korean_word_line_keeps_hangul_entries() {
        let line = r#"{"word":"사전","lang_code":"ko","pos":"noun","sounds":[{"ipa":"[sʰa̠d͡ʑʌ̹n]"}],"senses":[{"glosses":["dictionary"]}]}"#;
        let entry = parse_korean_word_line(line).unwrap();
        assert_eq!(entry.word, "사전");
        assert_eq!(entry.ipa.as_deref(), Some("[sʰa̠d͡ʑʌ̹n]"));
        assert_eq!(entry.senses[0].glosses, ["dictionary"]);

        let hanja =
            r#"{"word":"事","lang_code":"ko","pos":"character","senses":[{"glosses":["thing"]}]}"#;
        assert!(parse_korean_word_line(hanja).is_none());
    }

    #[test]
    fn english_line_without_meanings_is_skipped() {
        let line = r#"{"word":"apple","lang_code":"en","pos":"noun","translations":[{"lang_code":"ja","word":"林檎"}]}"#;
        let parsed = parse_english_line(line);
        assert!(parsed.entry.is_none());
        assert!(parsed.reversed.is_empty());
    }
}
