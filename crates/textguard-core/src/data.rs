//! Dataset parsing plus the embedded demo defaults. Both loaders accept the
//! file formats the browser demo also fetches from `data/`:
//!
//! * sensitive words: JSONL (`{"word": "...", "category": "...", ...}`), or a
//!   plain one-word-per-line list as a convenience.
//! * standard lexicon: `word<TAB>freq` (also accepts whitespace, or a bare word).
//! * documents: JSONL for similar-text recall.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::error::TextGuardError;
use crate::ngram::is_han;

pub const DEFAULT_SENSITIVE_JSONL: &str =
    include_str!("../../../public/data/sensitive_words.jsonl");
pub const DEFAULT_LEXICON: &str = include_str!("../../../public/data/lexicon.txt");
pub const DEFAULT_BIGRAMS: &str = include_str!("../../../public/data/bigram_counts.txt");
pub const DEFAULT_DOCUMENTS_JSONL: &str = include_str!("../../../public/data/documents.jsonl");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensitiveEntry {
    pub word: String,
    pub category: String,
    pub level: u8,
    pub note: String,
}

#[derive(Debug, Deserialize)]
struct RawSensitive {
    #[serde(alias = "text", alias = "term", alias = "pattern")]
    word: String,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    level: Option<u8>,
    #[serde(default)]
    note: Option<String>,
}

pub fn parse_sensitive_jsonl(source: &str) -> Result<Vec<SensitiveEntry>, TextGuardError> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for (line_index, raw_line) in source.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let entry = if line.starts_with('{') {
            let raw: RawSensitive =
                serde_json::from_str(line).map_err(|error| TextGuardError::JsonLine {
                    kind: "敏感词 JSONL",
                    line: line_index + 1,
                    message: error.to_string(),
                })?;
            SensitiveEntry {
                word: raw.word.trim().to_owned(),
                category: raw.category.unwrap_or_else(|| "未分类".to_owned()),
                level: raw.level.unwrap_or(1).clamp(1, 3),
                note: raw.note.unwrap_or_default(),
            }
        } else {
            SensitiveEntry {
                word: line.to_owned(),
                category: "未分类".to_owned(),
                level: 1,
                note: String::new(),
            }
        };
        if entry.word.is_empty() || !seen.insert(entry.word.clone()) {
            continue;
        }
        entries.push(entry);
    }
    Ok(entries)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexiconEntry {
    pub word: String,
    pub freq: u64,
}

pub fn parse_lexicon(source: &str) -> Result<Vec<LexiconEntry>, TextGuardError> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for raw_line in source.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(word) = parts.next() else { continue };
        let freq = parts
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(1)
            .max(1);
        if !seen.insert(word.to_owned()) {
            continue;
        }
        entries.push(LexiconEntry {
            word: word.to_owned(),
            freq,
        });
    }
    if entries.is_empty() {
        return Err(TextGuardError::EmptyLexicon);
    }
    Ok(entries)
}

/// Parse the corpus character-bigram frequency table: `pair<TAB>count`, where
/// `pair` is exactly two Han characters. Comments and blanks are ignored.
pub fn parse_bigram_counts(source: &str) -> HashMap<(char, char), u64> {
    let mut counts = HashMap::new();
    for raw_line in source.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((pair, count)) = line.split_once('\t') else {
            continue;
        };
        let mut chars = pair.chars();
        let (Some(first), Some(second), None) = (chars.next(), chars.next(), chars.next()) else {
            continue;
        };
        if !is_han(first) || !is_han(second) {
            continue;
        }
        let Ok(count) = count.trim().parse::<u64>() else {
            continue;
        };
        if count > 0 {
            counts.insert((first, second), count);
        }
    }
    counts
}

#[derive(Debug, Clone, Deserialize)]
pub struct Document {
    pub id: usize,
    #[serde(default)]
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

pub fn parse_documents_jsonl(source: &str) -> Result<Vec<Document>, TextGuardError> {
    let mut documents = Vec::new();
    for (line_index, raw_line) in source.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let document: Document =
            serde_json::from_str(line).map_err(|error| TextGuardError::JsonLine {
                kind: "文档 JSONL",
                line: line_index + 1,
                message: error.to_string(),
            })?;
        if document.text.trim().is_empty() {
            continue;
        }
        documents.push(document);
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use super::{parse_documents_jsonl, parse_lexicon, parse_sensitive_jsonl};

    #[test]
    fn parses_jsonl_and_plain_lines() {
        let source = "# comment\n{\"word\":\"加微信\",\"category\":\"广告\",\"level\":9}\n\n垃圾\n";
        let entries = parse_sensitive_jsonl(source).expect("parse sensitive");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].word, "加微信");
        assert_eq!(entries[0].level, 3);
        assert_eq!(entries[1].category, "未分类");
    }

    #[test]
    fn lexicon_accepts_tabs_spaces_and_bare_words() {
        let source = "# header\n我们\t98740\n测试 2444\n文档\n";
        let entries = parse_lexicon(source).expect("parse lexicon");
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].freq, 98740);
        assert_eq!(entries[1].freq, 2444);
        assert_eq!(entries[2].freq, 1);
    }

    #[test]
    fn empty_lexicon_is_rejected() {
        assert!(parse_lexicon("# nothing\n").is_err());
    }

    #[test]
    fn parses_documents() {
        let source = "{\"id\":1,\"text\":\"我们很高兴\",\"tags\":[\"科技\"]}\n";
        let documents = parse_documents_jsonl(source).expect("parse docs");
        assert_eq!(documents.len(), 1);
        assert_eq!(documents[0].tags, vec!["科技".to_owned()]);
    }
}
