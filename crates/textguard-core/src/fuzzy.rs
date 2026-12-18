//! 模糊搜索与相似文本召回。
//!
//! 模糊搜索用 daachorse 对词库做**字符级倒排**（每个词按去重后的单字建索引），
//! 因此拼写错误哪怕出现在词首也能命中候选；再用 Dice 与 Levenshtein 复排。
//! 相似文本召回用字符 N-gram 余弦相似度，面向短文本。

use std::collections::{HashMap, HashSet};

use daachorse::DoubleArrayAhoCorasick;

use crate::data::{Document, LexiconEntry};
use crate::error::TextGuardError;
use crate::model::{FuzzyHit, SimilarHit};
use crate::ngram::{char_ngrams, dice, levenshtein, normalize_chars};

const MIN_FUZZY_FREQ: u64 = 50;
const MAX_MATCHED_CANDIDATES: usize = 4096;
const MIN_SCORE: f64 = 0.05;

pub struct FuzzyIndex {
    automaton: Option<DoubleArrayAhoCorasick<u32>>,
    words: Vec<String>,
    chars: Vec<Vec<char>>,
    freqs: Vec<u64>,
    char_words: Vec<Vec<u32>>,
}

impl FuzzyIndex {
    pub fn new(entries: &[LexiconEntry]) -> Result<Self, TextGuardError> {
        let mut words = Vec::new();
        let mut chars = Vec::new();
        let mut freqs = Vec::new();
        let mut char_index: HashMap<char, u32> = HashMap::new();
        let mut char_words: Vec<Vec<u32>> = Vec::new();
        for entry in entries {
            if entry.freq < MIN_FUZZY_FREQ {
                continue;
            }
            let word_chars: Vec<char> = entry.word.chars().collect();
            if word_chars.len() < 2 {
                continue;
            }
            let index = words.len() as u32;
            let mut seen = HashSet::new();
            for ch in &word_chars {
                if !seen.insert(*ch) {
                    continue;
                }
                let next = char_index.len() as u32;
                let char_id = *char_index.entry(*ch).or_insert_with(|| {
                    char_words.push(Vec::new());
                    next
                });
                if let Some(bucket) = char_words.get_mut(char_id as usize) {
                    bucket.push(index);
                }
            }
            words.push(entry.word.clone());
            chars.push(word_chars);
            freqs.push(entry.freq);
        }
        if words.is_empty() {
            return Ok(Self {
                automaton: None,
                words,
                chars,
                freqs,
                char_words,
            });
        }
        let mut ordered: Vec<(char, u32)> = char_index.iter().map(|(ch, id)| (*ch, *id)).collect();
        ordered.sort_by_key(|(_, id)| *id);
        let mut patterns = Vec::with_capacity(ordered.len());
        for (ch, id) in ordered {
            let mut buffer = [0u8; 4];
            patterns.push((ch.encode_utf8(&mut buffer).as_bytes().to_vec(), id));
        }
        let automaton = DoubleArrayAhoCorasick::<u32>::with_values(patterns)
            .map_err(|error| TextGuardError::Automaton(error.to_string()))?;
        Ok(Self {
            automaton: Some(automaton),
            words,
            chars,
            freqs,
            char_words,
        })
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<FuzzyHit> {
        let Some(automaton) = self.automaton.as_ref() else {
            return Vec::new();
        };
        let query_chars = normalize_chars(query);
        if query_chars.is_empty() || limit == 0 {
            return Vec::new();
        }
        let gram_size = usize::from(query_chars.len() >= 3) + 2;
        let query_grams = char_ngrams(&query_chars, gram_size);
        let mut seen = HashSet::new();
        let mut hits = Vec::new();
        for found in automaton.find_overlapping_iter(query) {
            let char_id = found.value() as usize;
            let Some(bucket) = self.char_words.get(char_id) else {
                continue;
            };
            for &candidate in bucket {
                let index = candidate as usize;
                if !seen.insert(index) {
                    continue;
                }
                if seen.len() > MAX_MATCHED_CANDIDATES {
                    break;
                }
                if let Some(hit) =
                    self.score_candidate(&query_chars, &query_grams, gram_size, index)
                {
                    hits.push(hit);
                }
            }
            if seen.len() > MAX_MATCHED_CANDIDATES {
                break;
            }
        }
        hits.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(right.freq.cmp(&left.freq))
                .then(left.distance.cmp(&right.distance))
        });
        hits.truncate(limit);
        hits
    }

    fn score_candidate(
        &self,
        query_chars: &[char],
        query_grams: &[String],
        gram_size: usize,
        index: usize,
    ) -> Option<FuzzyHit> {
        let candidate = self.chars.get(index)?;
        let distance = levenshtein(query_chars, candidate);
        let max_distance = match query_chars.len() {
            0..=2 => 1,
            3..=5 => 2,
            _ => 3,
        };
        if distance > max_distance {
            return None;
        }
        let candidate_grams = char_ngrams(candidate, gram_size);
        let overlap = count_overlap(query_grams, &candidate_grams);
        let similarity = dice(
            overlap,
            u32::try_from(query_grams.len()).unwrap_or(u32::MAX),
            u32::try_from(candidate_grams.len()).unwrap_or(u32::MAX),
        );
        let max_len = query_chars.len().max(candidate.len());
        let distance_score = 1.0 - (distance as f64 / max_len as f64);
        let mut score = 0.6 * distance_score + 0.4 * similarity;
        if candidate.first() == query_chars.first() {
            score += 0.2;
        }
        if candidate.last() == query_chars.last() {
            score += 0.05;
        }
        let score = score.min(1.0);
        if score < MIN_SCORE {
            return None;
        }
        Some(FuzzyHit {
            word: self.words.get(index)?.clone(),
            score,
            freq: self.freqs.get(index).copied().unwrap_or(0),
            distance,
        })
    }
}

pub struct DocIndex {
    documents: Vec<Document>,
    vectors: Vec<HashMap<String, u32>>,
    norms: Vec<f64>,
    gram_size: usize,
}

impl DocIndex {
    pub fn new(documents: Vec<Document>, gram_size: usize) -> Self {
        let mut vectors = Vec::with_capacity(documents.len());
        let mut norms = Vec::with_capacity(documents.len());
        for document in &documents {
            let mut chars = normalize_chars(&document.title);
            chars.extend(normalize_chars(&document.text));
            let vector = count_grams(&chars, gram_size);
            let norm = vector
                .values()
                .map(|count| f64::from(*count) * f64::from(*count))
                .sum::<f64>()
                .sqrt();
            vectors.push(vector);
            norms.push(norm);
        }
        Self {
            documents,
            vectors,
            norms,
            gram_size: gram_size.max(1),
        }
    }

    pub fn len(&self) -> usize {
        self.documents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<SimilarHit> {
        let query_chars = normalize_chars(query);
        if query_chars.is_empty() || limit == 0 {
            return Vec::new();
        }
        let query_vector = count_grams(&query_chars, self.gram_size);
        let query_norm = query_vector
            .values()
            .map(|count| f64::from(*count) * f64::from(*count))
            .sum::<f64>()
            .sqrt();
        if query_norm == 0.0 {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for (index, document) in self.documents.iter().enumerate() {
            let document_norm = self.norms.get(index).copied().unwrap_or(0.0);
            if document_norm == 0.0 {
                continue;
            }
            let Some(vector) = self.vectors.get(index) else {
                continue;
            };
            let dot: f64 = query_vector
                .iter()
                .filter_map(|(gram, count)| {
                    vector
                        .get(gram)
                        .map(|other| f64::from(*count) * f64::from(*other))
                })
                .sum();
            if dot == 0.0 {
                continue;
            }
            let score = dot / (query_norm * document_norm);
            if score <= 0.0 {
                continue;
            }
            hits.push(SimilarHit {
                id: document.id,
                title: document.title.clone(),
                text: document.text.clone(),
                tags: document.tags.clone(),
                score,
            });
        }
        hits.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.truncate(limit);
        hits
    }
}

fn count_grams(chars: &[char], size: usize) -> HashMap<String, u32> {
    let mut counts = HashMap::new();
    for gram in char_ngrams(chars, size) {
        *counts.entry(gram).or_insert(0) += 1;
    }
    counts
}

fn count_overlap(left: &[String], right: &[String]) -> u32 {
    let mut left_counts: HashMap<&str, u32> = HashMap::new();
    for gram in left {
        *left_counts.entry(gram.as_str()).or_insert(0) += 1;
    }
    let mut right_counts: HashMap<&str, u32> = HashMap::new();
    for gram in right {
        *right_counts.entry(gram.as_str()).or_insert(0) += 1;
    }
    left_counts
        .iter()
        .map(|(gram, count)| count.min(right_counts.get(gram).unwrap_or(&0)))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::{DocIndex, FuzzyIndex};
    use crate::data::LexiconEntry;
    use crate::data::{parse_documents_jsonl, DEFAULT_DOCUMENTS_JSONL};

    fn entry(word: &str, freq: u64) -> LexiconEntry {
        LexiconEntry {
            word: word.to_owned(),
            freq,
        }
    }

    fn fuzzy() -> FuzzyIndex {
        FuzzyIndex::new(&[
            entry("测试", 2444),
            entry("我们", 98740),
            entry("需要", 27430),
            entry("文档", 181),
            entry("方式", 16797),
        ])
        .expect("fuzzy")
    }

    #[test]
    fn finds_word_despite_prefix_typo() {
        let hits = fuzzy().search("测式", 10);
        assert!(hits.iter().any(|hit| hit.word == "测试"), "{hits:?}");
        assert_eq!(hits[0].word, "测试");
    }

    #[test]
    fn exact_match_ranks_first() {
        let hits = fuzzy().search("文档", 5);
        assert_eq!(hits[0].word, "文档");
        assert!((hits[0].score - 1.0).abs() < 1e-9);
    }

    #[test]
    fn empty_query_returns_nothing() {
        assert!(fuzzy().search("   ", 5).is_empty());
    }

    #[test]
    fn recalls_similar_documents() {
        let documents = parse_documents_jsonl(DEFAULT_DOCUMENTS_JSONL).expect("docs");
        let index = DocIndex::new(documents, 2);
        let hits = index.search("智能客服与自然语言处理", 3);
        assert!(!hits.is_empty());
        assert!(hits[0].score > 0.0);
    }
}
