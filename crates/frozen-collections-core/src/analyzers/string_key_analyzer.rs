//! Implementation of string key analyzer.

/// The recommended key type for a string collection.
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum StringKeyType {
    /// Use `CompactString` — enough keys fit in inline storage to justify the larger per-entry size.
    CompactString,

    /// Use `Box<str>` — most keys exceed the inline threshold, so `Box<str>` is more space-efficient.
    BoxStr,
}

/// Analyzes string key lengths to determine the optimal owned string type.
///
/// Compares the estimated total memory footprint of `CompactString` versus `Box<str>`
/// for the target pointer width (`WORD = size_of::<usize>()`):
///
/// - `CompactString` is `3 * WORD` bytes inline (24 B on 64-bit, 12 B on 32-bit) and
///   stores strings up to `3 * WORD` bytes inline with zero heap allocations.
/// - `Box<str>` is `2 * WORD` bytes inline (16 B on 64-bit, 8 B on 32-bit) and heap-allocates
///   every non-empty string (at least `2 * WORD` bytes, rounded up to `WORD` alignment).
///
/// Every entry therefore costs `WORD` extra inline bytes for `CompactString`, while every
/// non-empty inline-eligible key (`1..=3 * WORD`) saves `max(2 * WORD, align_up(len, WORD))`
/// heap bytes (and eliminates a heap allocation and pointer chase on lookup).
///
/// Returns [`StringKeyType::CompactString`] when the saved heap bytes equal or exceed the
/// extra inline bytes, and [`StringKeyType::BoxStr`] otherwise.
pub(crate) fn analyze_string_key_type(keys: impl Iterator<Item = impl AsRef<str>>) -> StringKeyType {
    analyze_string_key_type_for_word_size(keys, target_word_size())
}

#[cfg(feature = "std")]
const TARGET_POINTER_WIDTH_ENV: &str = "CARGO_CFG_TARGET_POINTER_WIDTH";

fn target_word_size() -> usize {
    #[cfg(feature = "std")]
    {
        parse_pointer_width_bytes(std::env::var(TARGET_POINTER_WIDTH_ENV).ok().as_deref(), size_of::<usize>())
    }

    #[cfg(not(feature = "std"))]
    {
        size_of::<usize>()
    }
}

#[cfg(feature = "std")]
fn parse_pointer_width_bytes(bits: Option<&str>, default: usize) -> usize {
    match bits {
        Some("32") => 4,
        Some("64") => 8,
        _ => default,
    }
}

fn analyze_string_key_type_for_word_size(keys: impl Iterator<Item = impl AsRef<str>>, word: usize) -> StringKeyType {
    let two_words = word * 2;
    let max_inline = word * 3;

    let mut extra_inline_words = 0usize;
    let mut saved_heap_words = 0usize;

    for key in keys {
        extra_inline_words += 1;
        let len = key.as_ref().len();
        if len > 0 && len <= max_inline {
            saved_heap_words += if len <= two_words { 2 } else { 3 };
        }
    }

    if saved_heap_words >= extra_inline_words {
        StringKeyType::CompactString
    } else {
        StringKeyType::BoxStr
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(feature = "std"))]
    use alloc::{vec, vec::Vec};

    const WORD: usize = size_of::<usize>();
    const TWO_WORDS: usize = WORD * 2;
    const MAX_INLINE: usize = WORD * 3;

    #[test]
    fn empty_defaults_to_compact() {
        let keys: Vec<&str> = vec![];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::CompactString);
    }

    #[test]
    fn empty_string_keys_use_box() {
        // Empty `Box<str>` performs no heap allocation, so `Box<str>` is strictly smaller inline.
        let keys = vec!["", ""];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::BoxStr);
    }

    #[test]
    fn all_short_keys_use_compact() {
        let keys = vec!["a", "bb", "ccc", "dddd"];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::CompactString);
    }

    #[test]
    fn all_long_keys_use_box() {
        let keys = vec![
            "this is a very long string key!",
            "another long string that exceeds limit",
            "yet another string exceeding the inline limit",
            "and one more long string for good measure",
        ];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::BoxStr);
    }

    #[test]
    fn mixed_majority_short_uses_compact() {
        let keys = vec!["a", "bb", "ccc", "this is a very long string key!"];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::CompactString);
    }

    #[test]
    fn mixed_majority_long_uses_box() {
        let keys = vec![
            "a",
            "this is a very long string key!",
            "another long string that exceeds limit",
            "yet another string exceeding the inline limit",
        ];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::BoxStr);
    }

    #[test]
    fn half_two_word_keys_breaks_even_to_compact() {
        // Each key <= 2 * WORD saves 2 words; 1 of 2 saves 2 == 2 extra inline words.
        let two_words = "x".repeat(TWO_WORDS);
        let long = "x".repeat(MAX_INLINE + 1);
        let keys = vec![two_words.as_str(), long.as_str()];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::CompactString);
    }

    #[test]
    fn one_third_two_word_keys_uses_box() {
        // 1 key of length 2 * WORD saves 2 words < 3 extra inline words.
        let two_words = "x".repeat(TWO_WORDS);
        let long = "x".repeat(MAX_INLINE + 1);
        let keys = vec![two_words.as_str(), long.as_str(), long.as_str()];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::BoxStr);
    }

    #[test]
    fn one_third_three_word_keys_breaks_even_to_compact() {
        // 1 key of length 2 * WORD + 1 (and 3 * WORD) saves 3 words == 3 extra inline words.
        let just_over_two = "x".repeat(TWO_WORDS + 1);
        let max_inline = "x".repeat(MAX_INLINE);
        let long = "x".repeat(MAX_INLINE + 1);
        assert_eq!(
            analyze_string_key_type([just_over_two.as_str(), long.as_str(), long.as_str()].into_iter()),
            StringKeyType::CompactString
        );
        assert_eq!(
            analyze_string_key_type([max_inline.as_str(), long.as_str(), long.as_str()].into_iter()),
            StringKeyType::CompactString
        );
    }

    #[test]
    fn one_quarter_max_inline_keys_uses_box() {
        // 1 max-inline key saves 3 words < 4 extra inline words.
        let max_inline = "x".repeat(MAX_INLINE);
        let long = "x".repeat(MAX_INLINE + 1);
        let keys = vec![max_inline.as_str(), long.as_str(), long.as_str(), long.as_str()];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::BoxStr);
    }

    #[test]
    fn boundary_length_key() {
        let exactly_max = "x".repeat(MAX_INLINE);
        let one_over = "x".repeat(MAX_INLINE + 1);

        let keys = vec![exactly_max.as_str()];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::CompactString);

        let keys = vec![one_over.as_str()];
        assert_eq!(analyze_string_key_type(keys.into_iter()), StringKeyType::BoxStr);
    }

    #[test]
    fn cross_compile_32_bit_vs_64_bit_word_size() {
        let twenty_bytes = "x".repeat(20);
        // 20 bytes fits inline on 64-bit (MAX_INLINE = 24), but spills on 32-bit (MAX_INLINE = 12).
        assert_eq!(
            analyze_string_key_type_for_word_size([twenty_bytes.as_str()].into_iter(), 8),
            StringKeyType::CompactString
        );
        assert_eq!(
            analyze_string_key_type_for_word_size([twenty_bytes.as_str()].into_iter(), 4),
            StringKeyType::BoxStr
        );

        let twelve_bytes = "x".repeat(12);
        assert_eq!(
            analyze_string_key_type_for_word_size([twelve_bytes.as_str()].into_iter(), 4),
            StringKeyType::CompactString
        );

        #[cfg(feature = "std")]
        {
            assert_eq!(TARGET_POINTER_WIDTH_ENV, "CARGO_CFG_TARGET_POINTER_WIDTH");
            assert_eq!(parse_pointer_width_bytes(Some("32"), 8), 4);
            assert_eq!(parse_pointer_width_bytes(Some("64"), 4), 8);
            assert_eq!(parse_pointer_width_bytes(Some("other"), 4), 4);
            assert_eq!(parse_pointer_width_bytes(None, 8), 8);
        }
    }
}
