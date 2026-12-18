//! 句子切分：把原文切成可回映射的句子片段。
//!
//! 中文路径按中文标点/换行切分，英文路径复用 `lede` 的分句器；两条路径都
//! 返回原文的 byte/char 区间，供摘要结果精确定位。

use crate::index::TextIndex;
use crate::ngram::is_han;
use crate::summary::Language;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentenceSlice {
    pub byte_start: usize,
    pub byte_end: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub line: usize,
    pub column: usize,
    pub text: String,
}

pub fn split(text: &str, language: Language) -> Vec<SentenceSlice> {
    match language {
        Language::Zh => split_cjk(text),
        Language::En => split_latin(text),
    }
}

fn split_cjk(text: &str) -> Vec<SentenceSlice> {
    let index = TextIndex::new(text);
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    let mut position = 0usize;

    while position < chars.len() {
        let (byte, ch) = chars[position];
        if ch == '\n' {
            if let Some(begin) = start.take() {
                ranges.push((begin, byte));
            }
            position += 1;
            continue;
        }
        if start.is_none() {
            if ch.is_whitespace() {
                position += 1;
                continue;
            }
            start = Some(byte);
        }

        let terminal = is_cjk_terminal(ch) || (ch == '.' && is_latin_period(&chars, position));
        if terminal {
            let mut end = byte + ch.len_utf8();
            let mut next = position + 1;
            while next < chars.len() && (is_cjk_terminal(chars[next].1) || is_closer(chars[next].1))
            {
                end = chars[next].0 + chars[next].1.len_utf8();
                next += 1;
            }
            if let Some(begin) = start.take() {
                ranges.push((begin, end));
            }
            position = next;
            continue;
        }
        position += 1;
    }

    if let Some(begin) = start.take() {
        ranges.push((begin, text.len()));
    }

    ranges
        .into_iter()
        .filter_map(|(byte_start, byte_end)| make_slice(&index, text, byte_start, byte_end))
        .collect()
}

fn split_latin(text: &str) -> Vec<SentenceSlice> {
    let index = TextIndex::new(text);
    let mut slices = Vec::new();
    let mut cursor = 0usize;

    for piece in lede::sentences::split_sentences(text) {
        let Some((byte_start, byte_end)) = locate_piece(text, cursor, &piece) else {
            continue;
        };
        cursor = byte_end;
        if let Some(slice) = make_slice(&index, text, byte_start, byte_end) {
            slices.push(slice);
        }
    }

    slices
}

/// Locate `piece` (returned by lede's splitter, which strips NUL bytes) back in
/// the original text. When the remaining text contains NUL bytes, match against
/// a NUL-free copy and map the byte range back to the original offsets.
fn locate_piece(text: &str, cursor: usize, piece: &str) -> Option<(usize, usize)> {
    let rest = text.get(cursor..)?;
    if !rest.contains('\0') {
        let offset = rest.find(piece)?;
        return Some((cursor + offset, cursor + offset + piece.len()));
    }

    let mut cleaned = String::with_capacity(rest.len());
    let mut cleaned_to_original = Vec::with_capacity(rest.len() + 1);
    for (offset, ch) in rest.char_indices() {
        if ch == '\0' {
            continue;
        }
        cleaned.push(ch);
        cleaned_to_original.resize(cleaned.len(), cursor + offset);
    }
    cleaned_to_original.push(cursor + rest.len());

    let offset = cleaned.find(piece)?;
    let start = *cleaned_to_original.get(offset)?;
    let end = *cleaned_to_original.get(offset + piece.len())?;
    Some((start, end))
}

fn make_slice(
    index: &TextIndex,
    text: &str,
    byte_start: usize,
    byte_end: usize,
) -> Option<SentenceSlice> {
    let raw = text.get(byte_start..byte_end)?;
    let trimmed = raw.trim();
    if trimmed.chars().count() < 4 || !trimmed.chars().any(|ch| is_han(ch) || ch.is_alphanumeric())
    {
        return None;
    }
    let leading = raw.len() - raw.trim_start().len();
    let start = byte_start + leading;
    let end = start + trimmed.len();
    let span = index.span(start, end);
    Some(SentenceSlice {
        byte_start: span.byte_start,
        byte_end: span.byte_end,
        char_start: span.char_start,
        char_end: span.char_end,
        line: span.line,
        column: span.column,
        text: trimmed.to_owned(),
    })
}

fn is_cjk_terminal(ch: char) -> bool {
    matches!(ch, '。' | '！' | '？' | '；' | '…' | '!' | '?' | ';')
}

fn is_closer(ch: char) -> bool {
    matches!(
        ch,
        '”' | '’'
            | '」'
            | '』'
            | '）'
            | '】'
            | '》'
            | '〉'
            | '〕'
            | '｝'
            | '"'
            | '\''
            | ')'
            | ']'
            | '}'
    )
}

fn next_non_space(chars: &[(usize, char)], mut position: usize) -> Option<char> {
    while position < chars.len() {
        let ch = chars[position].1;
        if !ch.is_whitespace() {
            return Some(ch);
        }
        position += 1;
    }
    None
}

fn is_latin_period(chars: &[(usize, char)], position: usize) -> bool {
    let previous = position
        .checked_sub(1)
        .and_then(|index| chars.get(index))
        .map(|(_, ch)| *ch);
    let next = next_non_space(chars, position + 1);

    if previous.is_some_and(|ch| ch.is_ascii_digit()) && next.is_some_and(|ch| ch.is_ascii_digit())
    {
        return false;
    }
    if is_abbreviation_before(chars, position) {
        return false;
    }
    next.is_none_or(|ch| ch.is_uppercase() || is_han(ch) || is_closer(ch))
}

fn is_abbreviation_before(chars: &[(usize, char)], position: usize) -> bool {
    let mut begin = position;
    while begin > 0 && chars[begin - 1].1.is_ascii_alphabetic() {
        begin -= 1;
    }
    let word: String = chars[begin..position]
        .iter()
        .map(|(_, ch)| ch.to_ascii_lowercase())
        .collect();
    if word.is_empty() {
        return false;
    }
    if matches!(
        word.as_str(),
        "mr" | "mrs"
            | "ms"
            | "dr"
            | "st"
            | "sr"
            | "jr"
            | "inc"
            | "ltd"
            | "co"
            | "corp"
            | "vs"
            | "etc"
            | "eg"
            | "ie"
            | "cf"
            | "fig"
            | "vol"
            | "no"
    ) {
        return true;
    }
    word.len() == 1
        && begin >= 2
        && chars[begin - 1].1 == '.'
        && chars[begin - 2].1.is_ascii_alphabetic()
}

#[cfg(test)]
mod tests {
    use super::split;
    use crate::summary::Language;

    #[test]
    fn splits_chinese_sentences_with_spans() {
        let text = "第一句很短。第二句也不长！\n第三句在这里；最后一句。";
        let parts = split(text, Language::Zh);
        let texts: Vec<&str> = parts.iter().map(|part| part.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "第一句很短。",
                "第二句也不长！",
                "第三句在这里；",
                "最后一句。"
            ]
        );
        assert_eq!(parts[2].char_start, 14);
        assert_eq!(parts[2].line, 2);
        assert_eq!(parts[2].column, 1);
        for part in &parts {
            assert_eq!(&text[part.byte_start..part.byte_end], part.text);
        }
    }

    #[test]
    fn keeps_closing_quote_with_sentence() {
        let text = "他说：“你好。”然后离开。";
        let parts = split(text, Language::Zh);
        let texts: Vec<&str> = parts.iter().map(|part| part.text.as_str()).collect();
        assert_eq!(texts, vec!["他说：“你好。”", "然后离开。"]);
    }

    #[test]
    fn protects_decimals_and_abbreviations() {
        let text = "Dr. Smith arrived at 3.14 p.m. today. Then he left.";
        let parts = split(text, Language::Zh);
        let texts: Vec<&str> = parts.iter().map(|part| part.text.as_str()).collect();
        assert_eq!(
            texts,
            vec!["Dr. Smith arrived at 3.14 p.m. today.", "Then he left."]
        );
    }

    #[test]
    fn splits_english_with_lede() {
        let text = "The first sentence is here. The second sentence follows. And the third ends.";
        let parts = split(text, Language::En);
        assert_eq!(parts.len(), 3);
        for part in &parts {
            assert_eq!(&text[part.byte_start..part.byte_end], part.text);
        }
    }

    #[test]
    fn empty_text_has_no_sentences() {
        assert!(split("", Language::Zh).is_empty());
        assert!(split("", Language::En).is_empty());
    }

    #[test]
    fn finds_latin_sentences_across_nul_bytes() {
        let text = "First sentence \0is here. Second sentence follows.";
        let parts = split(text, Language::En);
        assert_eq!(parts.len(), 2);
        for part in &parts {
            assert_eq!(&text[part.byte_start..part.byte_end], part.text);
        }
    }
}
