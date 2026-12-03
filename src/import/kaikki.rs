//! Parser for Wiktionary JSONL data from kaikki.org.
//!
//! Two sources are supported:
//! - Korean Wiktionary extract: English entries with Korean glosses.
//! - English Wiktionary extract: English entries with Korean translations.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use serde::Deserialize;

use crate::model::{Entry, Sense};

#[derive(Deserialize)]
struct RawEntry {
    word: String,
    #[serde(default)]
    lang_code: String,
    #[serde(default)]
    pos: String,
    #[serde(default)]
    senses: Vec<RawSense>,
    #[serde(default)]
    sounds: Vec<RawSound>,
    #[serde(default)]
    translations: Vec<RawTranslation>,
    #[serde(default)]
    categories: Vec<RawCategory>,
}

#[derive(Deserialize)]
struct RawSense {
    #[serde(default)]
    glosses: Vec<String>,
    #[serde(default)]
    translations: Vec<RawTranslation>,
}

#[derive(Deserialize)]
struct RawSound {
    ipa: Option<String>,
}

#[derive(Deserialize)]
struct RawTranslation {
    lang_code: Option<String>,
    word: Option<String>,
    sense: Option<String>,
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
    })
}

/// Parses one line of the English Wiktionary extract.
/// Returns `None` for entries without Korean translations.
pub fn parse_english_line(line: &str) -> Option<Entry> {
    // Cheap pre-filter: most entries have no Korean translation at all.
    if !line.contains("\"ko\"") {
        return None;
    }
    let raw: RawEntry = serde_json::from_str(line).ok()?;
    if raw.lang_code != "en" {
        return None;
    }

    // Group Korean translations by their English sense description, keeping order.
    let mut senses: Vec<Sense> = Vec::new();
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
    }
    if senses.is_empty() {
        return None;
    }

    Some(Entry {
        word: raw.word,
        ipa: first_ipa(&raw.sounds),
        senses,
    })
}

/// Reads a gzip-compressed JSONL file and parses every line with `parse`.
pub fn read_gz_jsonl(path: &Path, parse: fn(&str) -> Option<Entry>) -> Result<Vec<Entry>> {
    let file = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let reader = BufReader::new(GzDecoder::new(file));
    let mut entries = Vec::new();
    for line in reader.lines() {
        let line = line.with_context(|| format!("failed to read {}", path.display()))?;
        if let Some(entry) = parse(&line) {
            entries.push(entry);
        }
    }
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
        let entry = parse_english_line(&line).unwrap();
        assert_eq!(entry.ipa.as_deref(), Some("/ˈdɪk.ʃə.nə.ɹi/"));
        assert_eq!(entry.senses.len(), 2);
        assert_eq!(entry.senses[0].note.as_deref(), Some("reference work"));
        assert_eq!(entry.senses[0].glosses, ["사전", "자서"]);
        assert_eq!(entry.senses[1].glosses, ["딕셔너리"]);
    }

    #[test]
    fn english_line_without_korean_is_skipped() {
        let line = r#"{"word":"apple","lang_code":"en","pos":"noun","translations":[{"lang_code":"ja","word":"林檎"}]}"#;
        assert!(parse_english_line(line).is_none());
    }
}
