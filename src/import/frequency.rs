//! Parser for the English word frequency list (FrequencyWords, OpenSubtitles 2018).
//!
//! Format: one `word count` pair per line, separated by a space.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use anyhow::{Context, Result};

/// Parses one `word count` line. Returns `None` for malformed lines.
pub fn parse_line(line: &str) -> Option<(String, u64)> {
    let (word, count) = line.trim().rsplit_once(' ')?;
    let word = word.trim();
    if word.is_empty() {
        return None;
    }
    Some((word.to_lowercase(), count.parse().ok()?))
}

/// Reads the frequency list into a map of lowercased word to count.
/// Counts of words that differ only in case are summed.
pub fn read(path: &Path) -> Result<HashMap<String, u64>> {
    let file = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let mut frequencies = HashMap::new();
    for line in BufReader::new(file).lines() {
        let line = line.with_context(|| format!("failed to read {}", path.display()))?;
        if let Some((word, count)) = parse_line(&line) {
            *frequencies.entry(word).or_insert(0) += count;
        }
    }
    Ok(frequencies)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_line() {
        assert_eq!(
            parse_line("The 22761659"),
            Some(("the".to_owned(), 22761659))
        );
    }

    #[test]
    fn rejects_malformed_lines() {
        assert_eq!(parse_line(""), None);
        assert_eq!(parse_line("word"), None);
        assert_eq!(parse_line("word abc"), None);
    }
}
