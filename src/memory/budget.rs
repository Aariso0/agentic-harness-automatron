/// Token estimation and untrusted delimiter boundaries.
/// Formula: estimated_tokens = (ascii_chars / 4) + non_ascii_chars
/// The non-ASCII term is load-bearing to prevent underestimating CJK content.

pub const UNTRUSTED_DELIMITER_START: &str = "=== BEGIN UNTRUSTED RECALLED DATA ===";
pub const UNTRUSTED_DELIMITER_END: &str = "=== END UNTRUSTED RECALLED DATA ===";

/// Estimates token count using the project formula.
pub fn estimate_tokens(text: &str) -> usize {
    let mut ascii_count = 0;
    let mut non_ascii_count = 0;

    for c in text.chars() {
        if c.is_ascii() {
            ascii_count += 1;
        } else {
            non_ascii_count += 1;
        }
    }

    (ascii_count / 4) + non_ascii_count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_estimate_ascii() {
        // 16 ascii chars -> 16 / 4 = 4 tokens
        let text = "abcdefghijklmnop";
        assert_eq!(estimate_tokens(text), 4);
    }

    #[test]
    fn test_token_estimate_cjk_load_bearing() {
        // 4 non-ascii CJK chars -> 0 ascii + 4 non-ascii = 4 tokens (each counts as 1)
        let text = "日本語テスト";
        assert_eq!(estimate_tokens(text), 6); // 6 chars, all non-ascii
    }
}
