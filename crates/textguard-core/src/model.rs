//! Serializable result types shared by the core and the wasm facade.

use serde::Serialize;

/// A range in the original text. Byte offsets map to the UTF-8 input; char
/// offsets are Unicode scalar values. `line` and `column` are 1-based, and
/// `column` counts characters (not bytes) from the start of the line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextSpan {
    pub byte_start: usize,
    pub byte_end: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SensitiveMatch {
    pub word: String,
    pub category: String,
    pub level: u8,
    pub note: String,
    pub span: TextSpan,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpellSuggestion {
    pub word: String,
    pub freq: u64,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpellIssue {
    pub text: String,
    pub span: TextSpan,
    /// The first unseen character bigram that triggered the check.
    pub broken_bigram: String,
    pub suggestions: Vec<SpellSuggestion>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FuzzyHit {
    pub word: String,
    pub score: f64,
    pub freq: u64,
    pub distance: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimilarHit {
    pub id: usize,
    pub title: String,
    pub text: String,
    pub tags: Vec<String>,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TokenInfo {
    pub word: String,
    pub byte_start: usize,
    pub byte_end: usize,
    pub char_start: usize,
    pub char_end: usize,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Stats {
    pub sensitive_patterns: usize,
    pub lexicon_words: usize,
    pub bigram_entries: usize,
    pub fuzzy_grams: usize,
    pub documents: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SummarySentence {
    pub index: usize,
    pub text: String,
    pub span: TextSpan,
    pub score: f64,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArticleSummary {
    pub summary: String,
    pub selected: Vec<SummarySentence>,
    pub language: String,
    pub max_chars: usize,
    pub source_chars: usize,
    pub summary_chars: usize,
    pub sentence_count: usize,
    pub selected_count: usize,
    pub engine: String,
}
