//! wasm-bindgen 门面：把核心能力导出成浏览器可直接调用的 `TextGuard` 类。
//!
//! 所有复杂结果都通过 `serde-wasm-bindgen` 的 `json_compatible` 序列化，
//! 输出普通 JS 对象（无 BigInt），前端 TypeScript 可直接使用。

pub mod data;
pub mod error;
pub mod fuzzy;
pub mod index;
pub mod model;
pub mod ngram;
pub mod sensitive;
pub mod sentence;
pub mod spell;
pub mod summary;

use std::collections::HashMap;

use serde::Serialize;
use serde_wasm_bindgen::Serializer;
use wasm_bindgen::prelude::*;

use crate::data::{
    parse_bigram_counts, parse_documents_jsonl, parse_lexicon, parse_sensitive_jsonl, Document,
    LexiconEntry, SensitiveEntry, DEFAULT_BIGRAMS, DEFAULT_DOCUMENTS_JSONL, DEFAULT_LEXICON,
    DEFAULT_SENSITIVE_JSONL,
};
use crate::error::TextGuardError;
use crate::fuzzy::{DocIndex, FuzzyIndex};
use crate::model::{
    ArticleSummary, FuzzyHit, SensitiveMatch, SimilarHit, SpellIssue, Stats, TokenInfo,
};
use crate::sensitive::SensitiveMatcher;
use crate::spell::SpellChecker;

fn js_error(error: TextGuardError) -> JsValue {
    JsValue::from_str(&error.to_string())
}

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    let serializer = Serializer::json_compatible();
    value
        .serialize(&serializer)
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
pub struct TextGuard {
    sensitive_entries: Vec<SensitiveEntry>,
    sensitive: SensitiveMatcher,
    lexicon: Vec<LexiconEntry>,
    bigrams: HashMap<(char, char), u64>,
    spell: SpellChecker,
    fuzzy: FuzzyIndex,
    documents: DocIndex,
}

#[wasm_bindgen]
impl TextGuard {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<TextGuard, JsValue> {
        let sensitive_entries = parse_sensitive_jsonl(DEFAULT_SENSITIVE_JSONL).map_err(js_error)?;
        let lexicon = parse_lexicon(DEFAULT_LEXICON).map_err(js_error)?;
        let bigrams = parse_bigram_counts(DEFAULT_BIGRAMS);
        let documents = parse_documents_jsonl(DEFAULT_DOCUMENTS_JSONL).map_err(js_error)?;
        Self::from_parts(sensitive_entries, lexicon, bigrams, documents)
    }

    #[wasm_bindgen(js_name = detectSensitive)]
    pub fn detect_sensitive(&self, text: &str) -> Result<JsValue, JsValue> {
        let hits: Vec<SensitiveMatch> = self.sensitive.find_all(text);
        to_js(&hits)
    }

    #[wasm_bindgen(js_name = detectSensitiveUnique)]
    pub fn detect_sensitive_unique(&self, text: &str) -> Result<JsValue, JsValue> {
        let hits: Vec<SensitiveMatch> = self.sensitive.find_unique(text);
        to_js(&hits)
    }

    #[wasm_bindgen(js_name = checkSpelling)]
    pub fn check_spelling(&self, text: &str) -> Result<JsValue, JsValue> {
        let issues: Vec<SpellIssue> = self.spell.check(text);
        to_js(&issues)
    }

    #[wasm_bindgen(js_name = fuzzySearch)]
    pub fn fuzzy_search(&self, query: &str, limit: usize) -> Result<JsValue, JsValue> {
        let hits: Vec<FuzzyHit> = self.fuzzy.search(query, limit);
        to_js(&hits)
    }

    #[wasm_bindgen(js_name = similarText)]
    pub fn similar_text(&self, query: &str, limit: usize) -> Result<JsValue, JsValue> {
        let hits: Vec<SimilarHit> = self.documents.search(query, limit);
        to_js(&hits)
    }

    #[wasm_bindgen(js_name = segment)]
    pub fn segment(&self, text: &str) -> Result<JsValue, JsValue> {
        let tokens: Vec<TokenInfo> = self.spell.segment(text);
        to_js(&tokens)
    }

    /// 替换整个敏感词库（JSONL，或每行一个词）。
    #[wasm_bindgen(js_name = loadSensitiveJsonl)]
    pub fn load_sensitive_jsonl(&mut self, source: &str) -> Result<usize, JsValue> {
        let entries = parse_sensitive_jsonl(source).map_err(js_error)?;
        self.sensitive = SensitiveMatcher::new(entries.clone()).map_err(js_error)?;
        self.sensitive_entries = entries;
        Ok(self.sensitive_entries.len())
    }

    /// 追加/合并敏感词（同一词以新条目覆盖），用于自定义词库。
    #[wasm_bindgen(js_name = addSensitiveJsonl)]
    pub fn add_sensitive_jsonl(&mut self, source: &str) -> Result<usize, JsValue> {
        let additions = parse_sensitive_jsonl(source).map_err(js_error)?;
        merge_sensitive(&mut self.sensitive_entries, additions);
        self.sensitive = SensitiveMatcher::new(self.sensitive_entries.clone()).map_err(js_error)?;
        Ok(self.sensitive_entries.len())
    }

    /// 替换标准词库（`word<TAB>freq`），同时重建 jieba、拼写候选与模糊索引。
    #[wasm_bindgen(js_name = loadLexicon)]
    pub fn load_lexicon(&mut self, source: &str) -> Result<usize, JsValue> {
        let entries = parse_lexicon(source).map_err(js_error)?;
        self.install_lexicon(entries)
    }

    /// 追加/合并自定义词库；同词取较大词频。词汇会立即影响分词、纠错与模糊搜索。
    #[wasm_bindgen(js_name = addLexicon)]
    pub fn add_lexicon(&mut self, source: &str) -> Result<usize, JsValue> {
        let additions = parse_lexicon(source).map_err(js_error)?;
        merge_lexicon(&mut self.lexicon, additions);
        let entries = self.lexicon.clone();
        self.install_lexicon(entries)
    }

    /// 替换 N-gram 统计模型（`二元组<TAB>频次`）。
    #[wasm_bindgen(js_name = loadBigrams)]
    pub fn load_bigrams(&mut self, source: &str) -> Result<usize, JsValue> {
        self.bigrams = parse_bigram_counts(source);
        let count = self.bigrams.len();
        self.spell = SpellChecker::new(&self.lexicon, self.bigrams.clone()).map_err(js_error)?;
        Ok(count)
    }

    /// 替换相似文本召回的文档库（JSONL）。
    #[wasm_bindgen(js_name = loadDocumentsJsonl)]
    pub fn load_documents_jsonl(&mut self, source: &str) -> Result<usize, JsValue> {
        let documents = parse_documents_jsonl(source).map_err(js_error)?;
        let count = documents.len();
        self.documents = DocIndex::new(documents, 2);
        Ok(count)
    }

    #[wasm_bindgen(js_name = stats)]
    pub fn stats(&self) -> Result<JsValue, JsValue> {
        let stats = Stats {
            sensitive_patterns: self.sensitive_entries.len(),
            lexicon_words: self.lexicon.len(),
            bigram_entries: self.bigrams.len(),
            fuzzy_grams: self.fuzzy.len(),
            documents: self.documents.len(),
        };
        to_js(&stats)
    }

    /// 抽取式文章摘要；`selected[]` 带原文 byte/char/line/column 位置。
    #[wasm_bindgen(js_name = summarizeArticle)]
    pub fn summarize_article(
        &self,
        text: &str,
        max_chars: usize,
        language: &str,
    ) -> Result<JsValue, JsValue> {
        let result = self
            .summarize_article_result(text, max_chars, language)
            .map_err(js_error)?;
        to_js(&result)
    }
}

impl TextGuard {
    fn summarize_article_result(
        &self,
        text: &str,
        max_chars: usize,
        language: &str,
    ) -> Result<ArticleSummary, TextGuardError> {
        let language = summary::Language::resolve(text, language)
            .ok_or_else(|| TextGuardError::UnsupportedLanguage(language.to_owned()))?;
        Ok(summary::summarize_article(
            text,
            max_chars,
            language,
            |sentence| {
                self.spell
                    .segment(sentence)
                    .into_iter()
                    .map(|token| token.word)
                    .collect()
            },
        ))
    }

    fn from_parts(
        sensitive_entries: Vec<SensitiveEntry>,
        lexicon: Vec<LexiconEntry>,
        bigrams: HashMap<(char, char), u64>,
        documents: Vec<Document>,
    ) -> Result<Self, JsValue> {
        let sensitive = SensitiveMatcher::new(sensitive_entries.clone()).map_err(js_error)?;
        let spell = SpellChecker::new(&lexicon, bigrams.clone()).map_err(js_error)?;
        let fuzzy = FuzzyIndex::new(&lexicon).map_err(js_error)?;
        let documents = DocIndex::new(documents, 2);
        Ok(Self {
            sensitive_entries,
            sensitive,
            lexicon,
            bigrams,
            spell,
            fuzzy,
            documents,
        })
    }

    fn install_lexicon(&mut self, entries: Vec<LexiconEntry>) -> Result<usize, JsValue> {
        self.spell = SpellChecker::new(&entries, self.bigrams.clone()).map_err(js_error)?;
        self.fuzzy = FuzzyIndex::new(&entries).map_err(js_error)?;
        self.lexicon = entries;
        Ok(self.lexicon.len())
    }
}

fn merge_sensitive(target: &mut Vec<SensitiveEntry>, additions: Vec<SensitiveEntry>) {
    for entry in additions {
        if let Some(existing) = target.iter_mut().find(|item| item.word == entry.word) {
            *existing = entry;
        } else {
            target.push(entry);
        }
    }
}

fn merge_lexicon(target: &mut Vec<LexiconEntry>, additions: Vec<LexiconEntry>) {
    for entry in additions {
        if let Some(existing) = target.iter_mut().find(|item| item.word == entry.word) {
            existing.freq = existing.freq.max(entry.freq);
        } else {
            target.push(entry);
        }
    }
}

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[wasm_bindgen(js_name = ledeVersion)]
pub fn lede_version() -> String {
    lede::VERSION.to_owned()
}

#[cfg(test)]
mod tests {
    use super::{lede_version, version, TextGuard};

    #[test]
    fn exposes_version() {
        assert!(!version().is_empty());
    }

    #[test]
    fn exposes_lede_version() {
        assert!(!lede_version().is_empty());
    }

    #[test]
    fn summarizes_through_facade() {
        let guard = TextGuard::new().expect("guard");
        let result = guard
            .summarize_article_result("人工智能正在改变内容生产。大模型可以生成摘要。", 80, "auto")
            .expect("summary");
        assert_eq!(result.language, "zh");
        assert!(!result.selected.is_empty());
    }
}
