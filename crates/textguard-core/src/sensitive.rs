//! Multiple-pattern sensitive-word matching backed by daachorse's
//! double-array Aho-Corasick automaton.

use daachorse::DoubleArrayAhoCorasick;

use crate::data::SensitiveEntry;
use crate::error::TextGuardError;
use crate::index::TextIndex;
use crate::model::SensitiveMatch;

pub struct SensitiveMatcher {
    automaton: Option<DoubleArrayAhoCorasick<u32>>,
    entries: Vec<SensitiveEntry>,
}

impl SensitiveMatcher {
    pub fn new(entries: Vec<SensitiveEntry>) -> Result<Self, TextGuardError> {
        if entries.is_empty() {
            return Ok(Self {
                automaton: None,
                entries,
            });
        }
        let automaton =
            DoubleArrayAhoCorasick::<u32>::new(entries.iter().map(|entry| entry.word.as_bytes()))
                .map_err(|error| TextGuardError::Automaton(error.to_string()))?;
        Ok(Self {
            automaton: Some(automaton),
            entries,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// All overlapping occurrences, sorted by start position and then longest
    /// first. Byte offsets are native; char / line / column are derived.
    pub fn find_all(&self, text: &str) -> Vec<SensitiveMatch> {
        let Some(automaton) = self.automaton.as_ref() else {
            return Vec::new();
        };
        let index = TextIndex::new(text);
        let mut hits = Vec::new();
        for found in automaton.find_overlapping_iter(text) {
            let Some(entry) = self.entries.get(found.value() as usize) else {
                continue;
            };
            hits.push(SensitiveMatch {
                word: entry.word.clone(),
                category: entry.category.clone(),
                level: entry.level,
                note: entry.note.clone(),
                span: index.span(found.start(), found.end()),
            });
        }
        hits.sort_by(|left, right| {
            left.span
                .byte_start
                .cmp(&right.span.byte_start)
                .then(right.span.byte_end.cmp(&left.span.byte_end))
        });
        hits
    }

    /// Leftmost, longest non-overlapping occurrences — the primary highlight
    /// layer for a UI.
    pub fn find_unique(&self, text: &str) -> Vec<SensitiveMatch> {
        let mut unique: Vec<SensitiveMatch> = Vec::new();
        for hit in self.find_all(text) {
            let overlaps = unique
                .last()
                .is_some_and(|last| hit.span.byte_start < last.span.byte_end);
            if !overlaps {
                unique.push(hit);
            }
        }
        unique
    }
}

#[cfg(test)]
mod tests {
    use super::SensitiveMatcher;
    use crate::data::{parse_sensitive_jsonl, SensitiveEntry};

    fn entry(word: &str, level: u8) -> SensitiveEntry {
        SensitiveEntry {
            word: word.to_owned(),
            category: "test".to_owned(),
            level,
            note: String::new(),
        }
    }

    #[test]
    fn reports_byte_char_line_and_column() {
        let matcher =
            SensitiveMatcher::new(vec![entry("加微信", 2), entry("微信", 1)]).expect("build");
        let text = "第一行\n请加微信联系";
        let hits = matcher.find_all(text);
        assert_eq!(hits.len(), 2);
        let longest = &hits[0];
        assert_eq!(longest.word, "加微信");
        assert_eq!(longest.span.line, 2);
        assert_eq!(longest.span.column, 2);
        assert_eq!(longest.span.byte_start, text.find('加').unwrap_or(0));
        assert_eq!(longest.span.char_start, 5);
        assert_eq!(longest.span.char_end, 8);
    }

    #[test]
    fn unique_keeps_longest_at_same_start() {
        let matcher =
            SensitiveMatcher::new(vec![entry("微信", 1), entry("加微信", 2)]).expect("build");
        let unique = matcher.find_unique("请加微信");
        assert_eq!(unique.len(), 1);
        assert_eq!(unique[0].word, "加微信");
    }

    #[test]
    fn empty_matcher_is_safe() {
        let matcher = SensitiveMatcher::new(Vec::new()).expect("empty");
        assert!(matcher.find_all("任意文本").is_empty());
    }

    #[test]
    fn parses_and_matches_default_sample() {
        let entries = parse_sensitive_jsonl(crate::data::DEFAULT_SENSITIVE_JSONL).expect("default");
        let matcher = SensitiveMatcher::new(entries).expect("build");
        let hits = matcher.find_unique("请加微信，扫码领取福利，身份证号发我");
        assert!(hits.iter().any(|hit| hit.word == "加微信"));
        assert!(hits.iter().any(|hit| hit.word == "扫码领取"));
        assert!(hits.iter().any(|hit| hit.word == "身份证号"));
    }
}
