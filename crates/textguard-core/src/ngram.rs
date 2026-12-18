//! Character n-gram helpers shared by the spelling checker and the fuzzy /
//! similar-text recall engines.

/// CJK Unified Ideographs, Extension A and the compatibility block. The full
/// Extension B+ planes are included for completeness.
pub fn is_han(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F
    )
}

pub fn is_han_or_alnum(ch: char) -> bool {
    is_han(ch) || ch.is_ascii_alphanumeric()
}

/// Lowercase and keep only Han / ASCII alphanumeric characters. Punctuation and
/// whitespace are dropped so n-grams bridge formatting noise.
pub fn normalize_chars(text: &str) -> Vec<char> {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|ch| is_han_or_alnum(*ch))
        .collect()
}

pub fn char_ngrams(chars: &[char], n: usize) -> Vec<String> {
    if n == 0 || chars.len() < n {
        return Vec::new();
    }
    chars
        .windows(n)
        .map(|window| window.iter().collect())
        .collect()
}

/// Levenshtein distance over Unicode scalar values, with two rolling rows.
pub fn levenshtein(a: &[char], b: &[char]) -> usize {
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let insert = current[j] + 1;
            let delete = previous[j + 1] + 1;
            let substitute = previous[j] + cost;
            current[j + 1] = insert.min(delete).min(substitute);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Sørensen–Dice coefficient from the overlap size of two gram sets.
pub fn dice(overlap: u32, a_len: u32, b_len: u32) -> f64 {
    let total = a_len + b_len;
    if total == 0 {
        0.0
    } else {
        2.0 * f64::from(overlap) / f64::from(total)
    }
}

#[cfg(test)]
mod tests {
    use super::{char_ngrams, dice, levenshtein, normalize_chars};

    #[test]
    fn normalizes_and_builds_bigrams() {
        let chars = normalize_chars("中文， ABC!");
        assert_eq!(chars.iter().collect::<String>(), "中文abc");
        assert_eq!(char_ngrams(&chars, 2), vec!["中文", "文a", "ab", "bc"]);
    }

    #[test]
    fn levenshtein_is_char_based() {
        let a: Vec<char> = "我门".chars().collect();
        let b: Vec<char> = "我们".chars().collect();
        assert_eq!(levenshtein(&a, &b), 1);
    }

    #[test]
    fn dice_bounds() {
        assert!((dice(3, 3, 3) - 1.0).abs() < f64::EPSILON);
        assert!((dice(0, 3, 3) - 0.0).abs() < f64::EPSILON);
    }
}
