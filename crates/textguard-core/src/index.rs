//! Byte/char/line position mapping for a single input string.

use crate::model::TextSpan;

pub struct TextIndex<'a> {
    text: &'a str,
    char_starts: Vec<usize>,
    line_starts: Vec<usize>,
}

impl<'a> TextIndex<'a> {
    pub fn new(text: &'a str) -> Self {
        let char_starts = text.char_indices().map(|(byte, _)| byte).collect();
        let mut line_starts = vec![0usize];
        for (byte, ch) in text.char_indices() {
            if ch == '\n' {
                line_starts.push(byte + 1);
            }
        }
        Self {
            text,
            char_starts,
            line_starts,
        }
    }

    /// Number of characters starting before `byte`. Match boundaries produced by
    /// the automata always land on UTF-8 character boundaries.
    pub fn char_of_byte(&self, byte: usize) -> usize {
        self.char_starts.partition_point(|&start| start < byte)
    }

    pub fn char_count(&self) -> usize {
        self.char_starts.len()
    }

    /// Convert a byte range into a fully described span.
    pub fn span(&self, byte_start: usize, byte_end: usize) -> TextSpan {
        let line = self
            .line_starts
            .partition_point(|&start| start <= byte_start);
        let line_start = self
            .line_starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let column = self
            .text
            .get(line_start..byte_start)
            .map_or(1, |prefix| prefix.chars().count() + 1);
        TextSpan {
            byte_start,
            byte_end,
            char_start: self.char_of_byte(byte_start),
            char_end: self.char_of_byte(byte_end),
            line,
            column,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TextIndex;

    #[test]
    fn span_tracks_multiline_unicode() {
        let text = "第一行\n第二行abc";
        let index = TextIndex::new(text);
        let second_line = text.find("第二行").unwrap_or(0);
        let span = index.span(second_line, second_line + '第'.len_utf8());
        assert_eq!(span.line, 2);
        assert_eq!(span.column, 1);
        assert_eq!(span.char_start, 4);
        assert_eq!(span.char_end, 5);
    }

    #[test]
    fn char_offsets_count_scalars() {
        let text = "a中b";
        let index = TextIndex::new(text);
        assert_eq!(index.char_of_byte(0), 0);
        assert_eq!(index.char_of_byte(1), 1);
        assert_eq!(index.char_of_byte(4), 2);
        assert_eq!(index.char_of_byte(5), 3);
    }
}
