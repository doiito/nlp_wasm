//! N-gram 错别字检查：jieba-rs 分词 + 语料字符二元组模型 + 自定义词库候选。
//!
//! 判定分两层：
//! 1. jieba 切出的未知多字词（含自定义词典未收录的串）；
//! 2. 相邻的两个单字 token（兜底 jieba 把错别字拆成单字的情况）。
//!
//! 只有当窗口内存在语料中未出现（或低频）的相邻二元组，且词库中存在
//! 编辑距离为 1、能修复该二元组的高频词时，才报告问题，避免把 `这是`
//! `很好` 这类正常搭配误判为错别字。

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::io::BufReader;

use jieba_rs::Jieba;

use crate::data::LexiconEntry;
use crate::error::TextGuardError;
use crate::index::TextIndex;
use crate::model::{SpellIssue, SpellSuggestion, TokenInfo};
use crate::ngram::is_han;

const MIN_BIGRAM_SUPPORT: u64 = 3;
const MIN_SUGGEST_FREQ: u64 = 100;
const MAX_SUGGESTIONS: usize = 5;
const MAX_CANDIDATE_LEN: usize = 8;
const PREFIX_BONUS: f64 = 4.0;
const SUFFIX_BONUS: f64 = 0.8;
const INTERNAL_BIGRAM_WEIGHT: f64 = 0.3;
const CONTEXT_WEIGHT: f64 = 0.5;

struct CandidateWord {
    word: String,
    chars: Vec<char>,
    freq: u64,
}

pub struct SpellChecker {
    jieba: Jieba,
    known: HashSet<String>,
    by_len: HashMap<usize, Vec<CandidateWord>>,
    bigrams: HashMap<(char, char), u64>,
}

impl SpellChecker {
    pub fn new(
        entries: &[LexiconEntry],
        bigrams: HashMap<(char, char), u64>,
    ) -> Result<Self, TextGuardError> {
        let mut dict = String::with_capacity(entries.len() * 8);
        let mut known = HashSet::with_capacity(entries.len());
        let mut by_len: HashMap<usize, Vec<CandidateWord>> = HashMap::new();
        for entry in entries {
            dict.push_str(&entry.word);
            dict.push(' ');
            dict.push_str(&entry.freq.to_string());
            dict.push('\n');
            known.insert(entry.word.clone());
            let chars: Vec<char> = entry.word.chars().collect();
            if entry.freq >= MIN_SUGGEST_FREQ
                && (2..=MAX_CANDIDATE_LEN).contains(&chars.len())
                && chars.iter().all(|ch| is_han(*ch))
            {
                by_len.entry(chars.len()).or_default().push(CandidateWord {
                    word: entry.word.clone(),
                    chars,
                    freq: entry.freq,
                });
            }
        }
        for pool in by_len.values_mut() {
            pool.sort_by_key(|left| std::cmp::Reverse(left.freq));
        }
        let mut reader = BufReader::new(dict.as_bytes());
        let jieba = Jieba::with_dict(&mut reader)
            .map_err(|error| TextGuardError::Tokenizer(error.to_string()))?;
        Ok(Self {
            jieba,
            known,
            by_len,
            bigrams,
        })
    }

    pub fn segment(&self, text: &str) -> Vec<TokenInfo> {
        let index = TextIndex::new(text);
        self.jieba
            .cut(text, false)
            .into_iter()
            .map(|token| TokenInfo {
                word: token.word.to_owned(),
                byte_start: token.byte_start,
                byte_end: token.byte_end,
                char_start: index.char_of_byte(token.byte_start),
                char_end: index.char_of_byte(token.byte_end),
            })
            .collect()
    }

    pub fn check(&self, text: &str) -> Vec<SpellIssue> {
        let index = TextIndex::new(text);
        let all: Vec<char> = text.chars().collect();
        let tokens = self.jieba.cut(text, false);
        let mut issues = Vec::new();

        for token in &tokens {
            let len = token.word.chars().count();
            if !(2..=MAX_CANDIDATE_LEN).contains(&len)
                || !token.word.chars().all(is_han)
                || self.known.contains(token.word)
            {
                continue;
            }
            if let Some(issue) = self.window_issue(&all, &index, token.byte_start, token.byte_end) {
                issues.push(issue);
            }
        }

        for pair in tokens.windows(2) {
            let (left, right) = (&pair[0], &pair[1]);
            if left.word.chars().count() != 1
                || right.word.chars().count() != 1
                || left.byte_end != right.byte_start
            {
                continue;
            }
            let Some(first) = left.word.chars().next() else {
                continue;
            };
            let Some(second) = right.word.chars().next() else {
                continue;
            };
            if !is_han(first) || !is_han(second) {
                continue;
            }
            if let Some(issue) = self.window_issue(&all, &index, left.byte_start, right.byte_end) {
                issues.push(issue);
            }
        }

        issues.sort_by_key(|issue| issue.span.byte_start);
        issues.dedup_by(|left, right| {
            left.span.byte_start == right.span.byte_start
                && left.span.byte_end == right.span.byte_end
        });
        issues
    }

    fn window_issue(
        &self,
        all: &[char],
        index: &TextIndex,
        byte_start: usize,
        byte_end: usize,
    ) -> Option<SpellIssue> {
        let char_start = index.char_of_byte(byte_start);
        let char_end = index.char_of_byte(byte_end);
        let chars = all.get(char_start..char_end)?;
        if !(2..=MAX_CANDIDATE_LEN).contains(&chars.len()) || !chars.iter().all(|ch| is_han(*ch)) {
            return None;
        }
        let broken: Vec<usize> = (0..chars.len() - 1)
            .filter(|&position| {
                self.bigram(chars[position], chars[position + 1]) < MIN_BIGRAM_SUPPORT
            })
            .collect();
        if broken.is_empty() {
            return None;
        }
        let left = char_start
            .checked_sub(1)
            .and_then(|position| all.get(position))
            .copied()
            .filter(|ch| is_han(*ch));
        let right = all.get(char_end).copied().filter(|ch| is_han(*ch));
        let suggestions = self.suggest(chars, &broken, left, right);
        if suggestions.is_empty() {
            return None;
        }
        Some(SpellIssue {
            text: chars.iter().collect(),
            span: index.span(byte_start, byte_end),
            broken_bigram: chars[broken[0]..=broken[0] + 1].iter().collect(),
            suggestions,
        })
    }

    fn suggest(
        &self,
        chars: &[char],
        broken: &[usize],
        left: Option<char>,
        right: Option<char>,
    ) -> Vec<SpellSuggestion> {
        let Some(pool) = self.by_len.get(&chars.len()) else {
            return Vec::new();
        };
        let mut scored = Vec::new();
        for candidate in pool {
            let diff: Vec<usize> = (0..chars.len())
                .filter(|&position| candidate.chars[position] != chars[position])
                .collect();
            let changes_one = match diff.as_slice() {
                [single] => *single,
                _ => usize::MAX,
            };
            let is_transposition = match diff.as_slice() {
                [first, second] if *second == first + 1 => {
                    candidate.chars[*first] == chars[*second]
                        && candidate.chars[*second] == chars[*first]
                }
                _ => false,
            };
            if changes_one == usize::MAX && !is_transposition {
                continue;
            }
            if !broken
                .iter()
                .all(|&position| diff.contains(&position) || diff.contains(&(position + 1)))
            {
                continue;
            }
            let mut score = (candidate.freq.max(1) as f64).ln();
            if candidate.chars[0] == chars[0] {
                score += PREFIX_BONUS;
            }
            if candidate.chars[chars.len() - 1] == chars[chars.len() - 1] {
                score += SUFFIX_BONUS;
            }
            let internal: f64 = (0..chars.len() - 1)
                .map(|position| {
                    (self.bigram(candidate.chars[position], candidate.chars[position + 1]) + 1)
                        as f64
                })
                .map(f64::ln)
                .sum();
            score += INTERNAL_BIGRAM_WEIGHT * internal;
            if let Some(left) = left {
                score += CONTEXT_WEIGHT * ((self.bigram(left, candidate.chars[0]) + 1) as f64).ln();
            }
            if let Some(right) = right {
                score += CONTEXT_WEIGHT
                    * ((self.bigram(candidate.chars[chars.len() - 1], right) + 1) as f64).ln();
            }
            scored.push(SpellSuggestion {
                word: candidate.word.clone(),
                freq: candidate.freq,
                score,
            });
        }
        scored.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(Ordering::Equal)
                .then(right.freq.cmp(&left.freq))
        });
        scored.truncate(MAX_SUGGESTIONS);
        scored
    }

    fn bigram(&self, first: char, second: char) -> u64 {
        self.bigrams.get(&(first, second)).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::SpellChecker;
    use crate::data::{parse_bigram_counts, parse_lexicon, DEFAULT_BIGRAMS, DEFAULT_LEXICON};

    fn checker() -> SpellChecker {
        let lexicon = parse_lexicon(DEFAULT_LEXICON).expect("lexicon");
        let bigrams = parse_bigram_counts(DEFAULT_BIGRAMS);
        SpellChecker::new(&lexicon, bigrams).expect("checker")
    }

    #[test]
    fn segments_text_with_jieba() {
        let words: Vec<String> = checker()
            .segment("我们去公园散步")
            .into_iter()
            .map(|token| token.word)
            .collect();
        assert!(words.contains(&"我们".to_owned()));
        assert!(words.contains(&"公园".to_owned()));
        assert!(words.contains(&"散步".to_owned()));
    }

    #[test]
    fn flags_split_typo_and_suggests_correction() {
        let issues = checker().check("我门去公园散步，请及时测试。");
        let issue = issues
            .iter()
            .find(|issue| issue.text == "我门")
            .expect("detect 我门");
        assert_eq!(issue.suggestions[0].word, "我们");
        assert_eq!(issue.broken_bigram, "我门");
    }

    #[test]
    fn flags_measure_and_need_typos() {
        let issues = checker().check("请测式一下，需耍说明。");
        let texts: Vec<&str> = issues.iter().map(|issue| issue.text.as_str()).collect();
        assert!(texts.contains(&"测式"), "{texts:?}");
        assert!(texts.contains(&"需耍"), "{texts:?}");
        assert!(issues
            .iter()
            .find(|issue| issue.text == "测式")
            .is_some_and(|issue| issue.suggestions.iter().any(|hit| hit.word == "测试")));
        assert!(issues
            .iter()
            .find(|issue| issue.text == "需耍")
            .is_some_and(|issue| issue.suggestions.iter().any(|hit| hit.word == "需要")));
    }

    #[test]
    fn common_sequences_are_not_flagged() {
        let issues = checker().check("这是很好的测试，我们都在认真对待。");
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn unknown_long_token_without_candidate_is_ignored() {
        let issues = checker().check("这份测试报告已经提交。");
        assert!(
            issues.iter().all(|issue| issue.text != "测试报告"),
            "{issues:?}"
        );
    }

    #[test]
    fn empty_text_is_safe() {
        assert!(checker().check("").is_empty());
    }
}
