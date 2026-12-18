//! 抽取式文章摘要：`lede` 打分 + 原文句子定位。
//!
//! `lede` 原生只识别英文分句与 `[a-z]{3,}` 分词。中文路径先用调用方注入的
//! jieba 分词器切词，再把内容词按首次出现顺序映射成小写拉丁伪词，交给
//! `lede::tfidf::composite_score` 打分；选句由 `lede::hints::select_by_chars`
//! 按字符预算完成。英文路径直接对原句调用同一个打分器。
//!
//! 无论哪条路径，最终都输出原文句子及其 byte/char/line/column 位置。

use std::collections::{HashMap, HashSet};

use lede::hints::select_by_chars;
use lede::tfidf::composite_score;

use crate::index::TextIndex;
use crate::model::{ArticleSummary, SummarySentence};
use crate::ngram::is_han;
use crate::sentence::{self, SentenceSlice};

pub const DEFAULT_MAX_CHARS: usize = 240;
pub const MIN_MAX_CHARS: usize = 20;
pub const MAX_MAX_CHARS: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Zh,
    En,
}

impl Language {
    /// Parse an explicit language selector. `auto` (or an empty string)
    /// detects the language from the text; unknown values return `None`.
    pub fn resolve(text: &str, requested: &str) -> Option<Self> {
        match requested.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Self::detect(text)),
            "zh" | "zh-cn" | "zh-hans" | "chinese" => Some(Self::Zh),
            "en" | "en-us" | "en-gb" | "english" => Some(Self::En),
            _ => None,
        }
    }

    /// Han characters at 10% or more of the non-whitespace input mean Chinese.
    pub fn detect(text: &str) -> Self {
        let mut han = 0usize;
        let mut meaningful = 0usize;
        for ch in text.chars() {
            if ch.is_whitespace() {
                continue;
            }
            meaningful += 1;
            if is_han(ch) {
                han += 1;
            }
        }
        if meaningful > 0 && han * 10 >= meaningful {
            Self::Zh
        } else {
            Self::En
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Zh => "zh",
            Self::En => "en",
        }
    }
}

/// Extract an article summary whose selected sentences keep their original
/// offsets. `segment` supplies words for the Chinese shadow document; the
/// wasm facade passes the shared jieba segmenter so custom dictionaries apply.
pub fn summarize_article<F>(
    text: &str,
    max_chars: usize,
    language: Language,
    segment: F,
) -> ArticleSummary
where
    F: Fn(&str) -> Vec<String>,
{
    let max_chars = max_chars.clamp(MIN_MAX_CHARS, MAX_MAX_CHARS);
    let index = TextIndex::new(text);
    let sentences = sentence::split(text, language);
    let candidates: Vec<String> = sentences
        .iter()
        .map(|sentence| sentence.text.clone())
        .collect();

    let scores = if candidates.is_empty() {
        Vec::new()
    } else if language == Language::Zh {
        composite_score(&shadow_sentences(&candidates, &segment))
    } else {
        composite_score(&candidates)
    };

    let lengths: Vec<usize> = candidates
        .iter()
        .map(|candidate| candidate.chars().count())
        .collect();
    let chosen = select_by_chars(&scores, &lengths, max_chars, &HashSet::new(), 1);

    let mut selected: Vec<SummarySentence> = chosen
        .iter()
        .copied()
        .map(|position| sentence_at(position, &sentences, &candidates, &scores, &index))
        .collect();
    selected.sort_by_key(|item| item.index);

    if selected.is_empty() && !sentences.is_empty() {
        if let Some(best) = best_index(&scores) {
            selected.push(truncated_sentence(
                best, max_chars, &sentences, &scores, &index,
            ));
        }
    }

    let separator = if language == Language::Zh { "\n" } else { " " };
    let summary = selected
        .iter()
        .map(|item| item.text.as_str())
        .collect::<Vec<_>>()
        .join(separator);

    ArticleSummary {
        summary_chars: summary.chars().count(),
        summary,
        selected_count: selected.len(),
        selected,
        language: language.as_str().to_owned(),
        max_chars,
        source_chars: text.chars().count(),
        sentence_count: sentences.len(),
        engine: format!("lede {}", lede::VERSION),
    }
}

fn sentence_at(
    position: usize,
    sentences: &[SentenceSlice],
    candidates: &[String],
    scores: &[f64],
    index: &TextIndex,
) -> SummarySentence {
    let sentence = &sentences[position];
    SummarySentence {
        index: position,
        text: candidates[position].clone(),
        span: index.span(sentence.byte_start, sentence.byte_end),
        score: scores[position],
        truncated: false,
    }
}

fn truncated_sentence(
    position: usize,
    max_chars: usize,
    sentences: &[SentenceSlice],
    scores: &[f64],
    index: &TextIndex,
) -> SummarySentence {
    let sentence = &sentences[position];
    let text: String = sentence.text.chars().take(max_chars).collect();
    let truncated = text.chars().count() < sentence.text.chars().count();
    let byte_end = sentence.byte_start + text.len();
    SummarySentence {
        index: position,
        text,
        span: index.span(sentence.byte_start, byte_end),
        score: scores[position],
        truncated,
    }
}

fn best_index(scores: &[f64]) -> Option<usize> {
    if scores.is_empty() {
        return None;
    }
    let mut best = 0usize;
    let mut best_score = f64::NEG_INFINITY;
    for (index, score) in scores.iter().copied().enumerate() {
        if score > best_score {
            best = index;
            best_score = score;
        }
    }
    Some(best)
}

fn shadow_sentences<F>(sentences: &[String], segment: &F) -> Vec<String>
where
    F: Fn(&str) -> Vec<String>,
{
    let mut mapping: HashMap<String, usize> = HashMap::new();
    let mut next_id = 0usize;

    sentences
        .iter()
        .map(|sentence| {
            let mut tokens = Vec::new();
            for word in segment(sentence) {
                let normalized = word.trim().to_lowercase();
                if normalized.is_empty()
                    || is_zh_stopword(&normalized)
                    || !is_content_token(&normalized)
                {
                    continue;
                }
                let id = if let Some(existing) = mapping.get(&normalized) {
                    *existing
                } else {
                    let id = next_id;
                    next_id += 1;
                    mapping.insert(normalized, id);
                    id
                };
                tokens.push(pseudo_token(id));
            }
            tokens.join(" ")
        })
        .collect()
}

/// Keep Han words (any length) and Latin-led tokens of at least 3 letters.
/// Pure digits and punctuation are dropped, mirroring lede's tokenizer.
fn is_content_token(word: &str) -> bool {
    let mut latin = 0usize;
    let mut alnum = false;
    for ch in word.chars() {
        if is_han(ch) {
            return true;
        }
        if ch.is_ascii_alphabetic() {
            latin += 1;
            alnum = true;
        } else if ch.is_ascii_digit() {
            alnum = true;
        }
    }
    alnum && latin >= 3
}

fn is_zh_stopword(word: &str) -> bool {
    matches!(
        word,
        "的" | "了"
            | "是"
            | "在"
            | "和"
            | "与"
            | "及"
            | "也"
            | "就"
            | "都"
            | "而"
            | "被"
            | "把"
            | "对"
            | "从"
            | "到"
            | "为"
            | "以"
            | "等"
            | "个"
            | "这"
            | "那"
            | "其"
            | "或"
            | "但"
            | "并"
            | "且"
            | "着"
            | "过"
            | "吗"
            | "呢"
            | "吧"
            | "啊"
            | "我"
            | "你"
            | "他"
            | "她"
            | "它"
            | "我们"
            | "你们"
            | "他们"
            | "她们"
            | "它们"
            | "一个"
            | "一种"
            | "一些"
            | "以及"
            | "同时"
            | "但是"
            | "因为"
            | "所以"
            | "如果"
            | "可以"
            | "已经"
            | "正在"
            | "进行"
            | "通过"
            | "对于"
            | "由于"
            | "根据"
            | "这个"
            | "那个"
            | "这些"
            | "那些"
            | "没有"
            | "不是"
            | "就是"
            | "还是"
            | "只是"
            | "并且"
            | "而且"
            | "然而"
            | "不过"
            | "因此"
            | "其中"
            | "这是"
            | "那是"
    )
}

/// Deterministic 6-letter pseudo token: `z` + five base-26 letters.
fn pseudo_token(mut value: usize) -> String {
    const LETTERS: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";
    let mut bytes = [b'z'; 6];
    for slot in bytes[1..].iter_mut().rev() {
        *slot = LETTERS[value % 26];
        value /= 26;
    }
    bytes.iter().map(|byte| char::from(*byte)).collect()
}

#[cfg(test)]
mod tests {
    use super::{summarize_article, Language};
    use crate::sentence;

    const ARTICLE: &str = "人工智能正在改变内容生产。大模型可以快速生成文章、摘要和问答，但也会产生事实错误。\n企业需要在效率与可靠性之间取得平衡。检索增强生成把外部知识注入模型，可以降低幻觉。\n与此同时，本地化推理成为趋势。小型模型在浏览器中运行，减少数据外传，也降低延迟。";

    const KEYWORD_ARTICLE: &str = "团队介绍了项目背景。这个系统支持文本检查。量子计算可以加速特定搜索。量子计算仍处于早期阶段。量子计算需要新的算法。团队最后总结了计划。";

    const ENGLISH_ARTICLE: &str = "Apollo 11 landed humans on the Moon for the first time. NASA launched the Saturn V rocket in 1969. Armstrong and Aldrin walked on the lunar surface. The mission returned safely to Earth after eight days.";

    fn segment_with_jieba(sentence: &str) -> Vec<String> {
        use std::sync::OnceLock;

        static CHECKER: OnceLock<crate::spell::SpellChecker> = OnceLock::new();
        let checker = CHECKER.get_or_init(|| {
            let lexicon =
                crate::data::parse_lexicon(crate::data::DEFAULT_LEXICON).expect("lexicon");
            let bigrams = crate::data::parse_bigram_counts(crate::data::DEFAULT_BIGRAMS);
            crate::spell::SpellChecker::new(&lexicon, bigrams).expect("checker")
        });
        checker
            .segment(sentence)
            .into_iter()
            .map(|token| token.word)
            .collect()
    }

    #[test]
    fn extracts_chinese_sentences_with_valid_spans() {
        let result = summarize_article(ARTICLE, 120, Language::Zh, segment_with_jieba);
        assert!(!result.selected.is_empty());
        assert_eq!(result.language, "zh");
        assert!(result.summary_chars <= 120, "{}", result.summary_chars);
        assert!(result.engine.starts_with("lede "));
        let sentence_count = sentence::split(ARTICLE, Language::Zh).len();
        assert_eq!(result.sentence_count, sentence_count);
        assert_eq!(result.selected_count, result.selected.len());

        let mut previous = 0usize;
        for item in &result.selected {
            assert_eq!(
                &ARTICLE[item.span.byte_start..item.span.byte_end],
                item.text
            );
            assert!(!item.truncated);
            assert!(item.index >= previous);
            previous = item.index;
        }
    }

    #[test]
    fn respects_small_budget() {
        let result = summarize_article(ARTICLE, 60, Language::Zh, segment_with_jieba);
        assert!(result.summary_chars <= 60, "{}", result.summary_chars);
        assert!(!result.selected.is_empty());
    }

    #[test]
    fn tiny_budget_truncates_single_best_sentence() {
        let text = "这是一个足够长的中文句子，用来测试极小的摘要预算。";
        let result = summarize_article(text, 20, Language::Zh, segment_with_jieba);
        assert_eq!(result.selected.len(), 1);
        let item = &result.selected[0];
        assert!(item.truncated);
        assert_eq!(item.text.chars().count(), 20);
        assert_eq!(&text[item.span.byte_start..item.span.byte_end], item.text);
    }

    #[test]
    fn selects_keyword_sentence() {
        let result = summarize_article(KEYWORD_ARTICLE, 100, Language::Zh, segment_with_jieba);
        assert!(
            result
                .selected
                .iter()
                .any(|item| item.text.contains("量子计算")),
            "selected: {:?}",
            result
                .selected
                .iter()
                .map(|item| item.text.as_str())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn summarizes_english_with_spans() {
        let result = summarize_article(ENGLISH_ARTICLE, 100, Language::En, |_| Vec::new());
        assert!(!result.selected.is_empty());
        assert_eq!(result.language, "en");
        assert!(result.summary_chars <= 100, "{}", result.summary_chars);
        for item in &result.selected {
            assert_eq!(
                &ENGLISH_ARTICLE[item.span.byte_start..item.span.byte_end],
                item.text
            );
        }
    }

    #[test]
    fn detects_language() {
        assert_eq!(Language::detect("中文文章。"), Language::Zh);
        assert_eq!(Language::detect("An English article."), Language::En);
        assert_eq!(Language::resolve("anything", "en"), Some(Language::En));
        assert_eq!(Language::resolve("anything", "zh"), Some(Language::Zh));
        assert_eq!(Language::resolve("anything", "auto"), Some(Language::En));
        assert_eq!(Language::resolve("anything", "fr"), None);
    }

    #[test]
    fn empty_text_is_empty() {
        let result = summarize_article("", 120, Language::Zh, segment_with_jieba);
        assert!(result.selected.is_empty());
        assert_eq!(result.sentence_count, 0);
        assert_eq!(result.summary, "");
        assert_eq!(result.summary_chars, 0);
    }

    #[test]
    fn is_deterministic() {
        let first = summarize_article(ARTICLE, 100, Language::Zh, segment_with_jieba);
        let second = summarize_article(ARTICLE, 100, Language::Zh, segment_with_jieba);
        let indexes = |result: &crate::model::ArticleSummary| {
            result
                .selected
                .iter()
                .map(|item| item.index)
                .collect::<Vec<_>>()
        };
        assert_eq!(indexes(&first), indexes(&second));
        assert_eq!(first.summary, second.summary);
    }

    #[test]
    fn keeps_ambiguous_direction_words_as_content() {
        assert!(super::is_zh_stopword("的"));
        assert!(!super::is_zh_stopword("中"));
        assert!(!super::is_zh_stopword("上"));
        assert!(!super::is_zh_stopword("下"));
    }
}
