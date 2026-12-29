use crate::hashers::CaseInsensitiveHasher;
use crate::utils::read_8_to_32;
use core::cmp::Ordering;
use core::hash::{BuildHasher, Hash, Hasher};

/// Decides whether upper and lower case letters are the same.
pub(crate) trait LetterCase: Copy {
    /// Replaces the characters in a word such that those which count as the same become the same.
    fn fold(word: u64) -> u64;

    /// Like [`fold`](Self::fold), for a single byte.
    fn fold_byte(byte: u8) -> u8;

    /// Hashes a key of any length.
    fn hash<BH: BuildHasher>(bh: &BH, key: &[u8]) -> u64;

    /// Returns whether two keys count as the same.
    fn eq(a: &[u8], b: &[u8]) -> bool;

    /// Compares two keys. The result is [`Ordering::Equal`] exactly if [`eq`](Self::eq) returns `true`.
    fn cmp(a: &[u8], b: &[u8]) -> Ordering;
}

#[derive(Clone, Copy)]
pub(crate) struct CaseSensitive;

#[derive(Clone, Copy)]
pub(crate) struct IgnoreAsciiCase;

impl LetterCase for CaseSensitive {
    #[inline]
    fn fold(word: u64) -> u64 {
        word
    }

    #[inline]
    fn fold_byte(byte: u8) -> u8 {
        byte
    }

    #[inline]
    fn hash<BH: BuildHasher>(bh: &BH, key: &[u8]) -> u64 {
        crate::hashers::hash_byte_slice(bh, key)
    }

    #[inline]
    fn eq(a: &[u8], b: &[u8]) -> bool {
        a == b
    }

    fn cmp(a: &[u8], b: &[u8]) -> Ordering {
        a.cmp(b)
    }
}

impl LetterCase for IgnoreAsciiCase {
    #[inline]
    fn fold(word: u64) -> u64 {
        lowercase(word)
    }

    #[inline]
    fn fold_byte(byte: u8) -> u8 {
        byte.to_ascii_lowercase()
    }

    #[inline]
    fn hash<BH: BuildHasher>(bh: &BH, key: &[u8]) -> u64 {
        let mut hasher = CaseInsensitiveHasher::new(bh.build_hasher());
        key.hash(&mut hasher);
        hasher.finish()
    }

    #[inline]
    fn eq(a: &[u8], b: &[u8]) -> bool {
        eq_ignore_ascii_case(a, b)
    }

    fn cmp(a: &[u8], b: &[u8]) -> Ordering {
        Iterator::cmp(a.iter().map(u8::to_ascii_lowercase), b.iter().map(u8::to_ascii_lowercase))
    }
}

/// What tells an uppercase letter from a lowercase one.
const CASE_BIT: u8 = b'a' ^ b'A';

/// Puts the same byte everywhere in a word.
const fn repeat(byte: u8) -> u64 {
    u64::from_ne_bytes([byte; 8])
}

/// Converts eight bytes to lowercase at once. Only affects ASCII letters.
#[inline]
pub(crate) const fn lowercase(word: u64) -> u64 {
    // The uppermost bit of each byte tells the results apart. Without it in the input, sums never affect the next byte.
    let ascii = word & repeat(0x7F);
    let from_a = ascii + repeat(0x80 - b'A');
    let past_z = ascii + repeat(0x80 - b'Z' - 1);
    let is_upper = (from_a ^ past_z) & !word & repeat(0x80);
    word | is_upper >> 2
}

/// Returns 0 if the words only differ by the case of ASCII letters.
///
/// This is cheaper than converting both words to lowercase.
#[inline]
const fn case_insensitive_difference(a: u64, b: u64) -> u64 {
    // Upper and lower case letters only differ by a single bit, so that's the only difference allowed, and only for letters.
    let ascii = (a | repeat(CASE_BIT)) & repeat(0x7F);
    let from_a = ascii + repeat(0x80 - b'a');
    let past_z = ascii + repeat(0x80 - b'z' - 1);
    let is_letter = (from_a ^ past_z) & !a & repeat(0x80);
    (a ^ b) & !(is_letter >> 2)
}

/// Compares two keys, ignoring the case of ASCII letters.
///
/// This is meant for keys which are probably the same, so it doesn't try to stop early.
#[inline]
#[expect(unsafe_code, reason = "Avoids unpredictable branches")]
pub(crate) fn eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }

    // #[gamma::skip(relational.ge_to_gt, literal.int_increment, tag = "equivalent", reason = "Both ways support 8 bytes")]
    let is_long = a.len() >= 8;
    if let (Some(last_a), Some(last_b)) = (a.last_chunk::<32>(), b.last_chunk::<32>()) {
        let chunks = a.as_chunks::<32>().0.iter().zip(b.as_chunks::<32>().0);
        chunks.fold(difference(last_a, last_b), |acc, (a, b)| acc | difference(a, b)) == 0
    } else if is_long {
        // SAFETY: Both lengths are the same, and were just checked.
        let a = unsafe { read_8_to_32(a) };
        // SAFETY: See above.
        let b = unsafe { read_8_to_32(b) };
        word_difference(a, b) == 0
    } else {
        case_insensitive_difference(pack_up_to_8(a), pack_up_to_8(b)) == 0
    }
}

/// Like [`eq_ignore_ascii_case`], given that the length of `stored` is within `MIN..=MAX`.
#[inline]
#[expect(unsafe_code, reason = "Avoids unpredictable branches")]
pub(crate) fn ranged_eq_ignore_ascii_case<const MIN: usize, const MAX: usize>(lookup: &[u8], stored: &[u8]) -> bool {
    let len = stored.len();
    if lookup.len() != len {
        return false;
    }

    // the compiler removes this if it's never the case
    // #[gamma::skip(cond.always_false, logical.and_remove_left, relational.le_to_ge, relational.le_to_lt, literal.int_decrement, literal.int_increment, literal.int_to_one, literal.int_to_zero, range.inclusive_to_exclusive, tag = "equivalent", reason = "This only affects performance")]
    if MAX <= 32 && (8..=32).contains(&len) {
        // SAFETY: Both lengths are the same, and were just checked.
        let lookup = unsafe { read_8_to_32(lookup) };
        // SAFETY: See above.
        let stored = unsafe { read_8_to_32(stored) };
        word_difference(lookup, stored) == 0
    } else {
        eq_ignore_ascii_case(lookup, stored)
    }
}

/// Packs up to 8 bytes into a word, such that different ones of the same length never have the same result.
#[inline]
fn pack_up_to_8(bytes: &[u8]) -> u64 {
    if let (Some(first), Some(last)) = (bytes.first_chunk::<4>(), bytes.last_chunk::<4>()) {
        u64::from(u32::from_ne_bytes(*first)) | u64::from(u32::from_ne_bytes(*last)) << 32
    } else if let (Some(first), Some(last)) = (bytes.first(), bytes.last()) {
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "This still includes the middle one of 3 bytes")]
        u64::from(*first) | u64::from(bytes[bytes.len() / 2]) << 8 | u64::from(*last) << 16
    } else {
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "There is just one empty key")]
        0
    }
}

/// Returns 0 if the words only differ by the case of ASCII letters.
#[inline]
fn word_difference(a: [u64; 4], b: [u64; 4]) -> u64 {
    let diff = |i: usize| case_insensitive_difference(a[i], b[i]);
    diff(0) | diff(1) | diff(2) | diff(3)
}

#[inline]
fn difference(a: &[u8; 32], b: &[u8; 32]) -> u64 {
    // SAFETY: The length is within `8..=32`.
    #[expect(unsafe_code, reason = "Avoids unpredictable branches")]
    let words = |x: &[u8; 32]| unsafe { read_8_to_32(x) };
    word_difference(words(a), words(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::{StableState, hash_byte_slice};

    #[test]
    fn compares_every_byte() {
        for len in (0..=100).step_by(if cfg!(miri) { 24 } else { 1 }) {
            let key: Vec<u8> = (0..len).map(|i| b"aZ@[`{K9"[i % 8]).collect();
            let upper = key.to_ascii_uppercase();
            assert!(eq_ignore_ascii_case(&key, &upper));
            assert!(!eq_ignore_ascii_case(&key, &[&*upper, b"a"].concat()));
            for i in 0..len {
                for bit in 0..8 {
                    let mut other = upper.clone();
                    other[i] ^= 1 << bit;
                    assert_eq!(
                        eq_ignore_ascii_case(&key, &other),
                        key.eq_ignore_ascii_case(&other),
                        "{len} {i} {bit}"
                    );
                }
            }
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn differences_of_every_pair_of_bytes() {
        for a in 0..=u8::MAX {
            for b in 0..=u8::MAX {
                for other in [0, b'a', 0xFF] {
                    for i in [0, 3, 7] {
                        let word = |byte| {
                            let mut bytes = [other; 8];
                            bytes[i] = byte;
                            u64::from_ne_bytes(bytes)
                        };
                        let same = case_insensitive_difference(word(a), word(b)) == 0;
                        assert_eq!(same, a.eq_ignore_ascii_case(&b), "{a} {b} {other} {i}");
                    }
                }
            }
        }
    }

    #[test]
    fn compares_with_known_lengths() {
        fn check<const MIN: usize, const MAX: usize>() {
            for len in (MIN..=MAX).step_by(if cfg!(miri) { 16 } else { 1 }) {
                let key: Vec<u8> = (0..len).map(|i| b"aZ@[`{K9"[i % 8]).collect();
                let upper = key.to_ascii_uppercase();
                assert!(ranged_eq_ignore_ascii_case::<MIN, MAX>(&upper, &key));
                assert!(!ranged_eq_ignore_ascii_case::<MIN, MAX>(&[&*upper, b"a"].concat(), &key));
                for i in 0..len {
                    let mut other = upper.clone();
                    other[i] ^= 1;
                    assert!(!ranged_eq_ignore_ascii_case::<MIN, MAX>(&other, &key), "{len} {i}");
                    let mut other = upper.clone();
                    other[i] ^= CASE_BIT;
                    assert_eq!(
                        ranged_eq_ignore_ascii_case::<MIN, MAX>(&other, &key),
                        key[i].is_ascii_alphabetic(),
                        "{len} {i}"
                    );
                }
            }
        }

        check::<0, 7>();
        check::<8, 16>();
        check::<2, 32>();
        check::<32, 33>();
        check::<20, 100>();
    }

    #[test]
    fn folds_and_hashes_like_lowercase_keys() {
        let bh = StableState::with_seed(3);
        let lowercase_word = u64::from_ne_bytes(*b"content-");
        for (word, key) in [
            (*b"content-", "content-length"),
            (*b"Content-", "Content-Length"),
            (*b"CONTENT-", "CONTENT-LENGTH"),
        ] {
            let word = u64::from_ne_bytes(word);
            assert_eq!(CaseSensitive::fold(word), word);
            assert_eq!(IgnoreAsciiCase::fold(word), lowercase_word);
            assert_eq!(CaseSensitive::hash(&bh, key.as_bytes()), hash_byte_slice(&bh, key.as_bytes()));
            assert_eq!(
                IgnoreAsciiCase::hash(&bh, key.as_bytes()),
                bh.hash_one(b"content-length".as_slice())
            );
        }

        for byte in 0..=u8::MAX {
            assert_eq!(CaseSensitive::fold_byte(byte), byte);
            assert_eq!(IgnoreAsciiCase::fold_byte(byte), byte.to_ascii_lowercase());
        }
    }

    #[test]
    fn orders_like_lowercase_keys() {
        let keys = ["", "a", "A", "B", "_", "ab", "Ab", "aC", "é", "É"].map(str::as_bytes);
        for a in keys {
            for b in keys {
                assert_eq!(CaseSensitive::cmp(a, b), a.cmp(b));
                assert_eq!(CaseSensitive::eq(a, b), a == b);
                assert_eq!(IgnoreAsciiCase::cmp(a, b), a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
                assert_eq!(IgnoreAsciiCase::cmp(a, b).is_eq(), IgnoreAsciiCase::eq(a, b));
            }
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn lowercases_every_byte_on_its_own() {
        for byte in 0..=u8::MAX {
            for other in [0, b'A', b'Z', b'@', b'[', 0x7F, 0x80, 0xC1, 0xFF] {
                for i in 0..8 {
                    let mut bytes = [other; 8];
                    bytes[i] = byte;
                    let expected = bytes.map(|x| x.to_ascii_lowercase());
                    assert_eq!(lowercase(u64::from_ne_bytes(bytes)).to_ne_bytes(), expected, "{byte} {other} {i}");
                }
            }
        }
    }
}
