//! Implements comparisons for short byte slices.
//!
//! Comparing slices with `==` ends up calling `memcmp`, unless the length is known at compile time. For
//! short slices, that call costs more than the comparison does. These functions use a few word-sized
//! loads instead. The loads overlap when the length isn't a multiple of the word size.

macro_rules! overlapping_eq {
    ($(#[$attr:meta])* $name:ident, $word:ty, $size:literal) => {
        $(#[$attr])*
        #[inline]
        pub(crate) fn $name(a: &[u8], b: &[u8]) -> bool {
            if let (Some(a_first), Some(a_last), Some(b_first), Some(b_last)) = (
                a.first_chunk::<$size>(),
                a.last_chunk::<$size>(),
                b.first_chunk::<$size>(),
                b.last_chunk::<$size>(),
            ) {
                let first = <$word>::from_ne_bytes(*a_first) ^ <$word>::from_ne_bytes(*b_first);
                let last = <$word>::from_ne_bytes(*a_last) ^ <$word>::from_ne_bytes(*b_last);
                (first | last) == 0
            } else {
                a == b
            }
        }
    };
}

overlapping_eq!(
    /// Compares two slices of the same length, which must be within `2..=4`.
    eq_2_to_4,
    u16,
    2
);

overlapping_eq!(
    /// Compares two slices of the same length, which must be within `4..=8`.
    eq_4_to_8,
    u32,
    4
);

overlapping_eq!(
    /// Compares two slices of the same length, which must be within `8..=16`.
    eq_8_to_16,
    u64,
    8
);

overlapping_eq!(
    /// Compares two slices of the same length, which must be within `16..=32`.
    eq_16_to_32,
    u128,
    16
);

/// Reads a fixed number of bytes.
///
/// # Safety
///
/// `offset + N` must not exceed the number of bytes.
#[inline]
#[expect(unsafe_code, reason = "The caller guarantees that the offset is within bounds")]
pub(crate) unsafe fn read_bytes<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    // SAFETY: Guaranteed by the caller.
    let bytes = unsafe { bytes.get_unchecked(offset..offset + N) };
    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "The slice always has enough bytes")]
    bytes.first_chunk().copied().unwrap_or([0; N])
}

/// Reads four words which cover all of a slice of 8 to 32 bytes, no matter its length.
///
/// The words overlap in most cases. The point is to not depend on a branch, as slices of various lengths would make it
/// unpredictable.
///
/// # Safety
///
/// The length must be within `8..=32`.
#[inline]
#[expect(unsafe_code, reason = "The compiler can't tell that these offsets are within bounds")]
pub(crate) unsafe fn read_8_to_32(bytes: &[u8]) -> [u64; 4] {
    debug_assert!((8..=32).contains(&bytes.len()), "unsupported length");

    // 0 for less than 16 bytes, 8 for less than 32 bytes, else 16
    let inner = (bytes.len() >> 4) << 3;
    let last = bytes.len() - 8;

    // SAFETY: The length is at least 8, and `inner` is at most half of the length and at most `last`. So all of the offsets
    // are within `0..=last`.
    // #[gamma::skip(collection.reverse_array, tag = "equivalent", reason = "The order does not matter, as long as it is always the same one")]
    [0, inner, last - inner, last].map(|offset| u64::from_ne_bytes(unsafe { read_bytes(bytes, offset) }))
}

/// Returns the byte at the given position, or the last one if there are fewer bytes, or 0 if there are none.
///
/// This doesn't need a branch that depends on the length, which would be unpredictable.
#[inline]
pub(crate) fn byte_at(bytes: &[u8], pos: usize) -> u64 {
    if bytes.is_empty() {
        0
    } else {
        u64::from(bytes[pos.min(bytes.len() - 1)])
    }
}

/// Compares two slices of the same length, which must be within `0..=32`.
#[inline]
#[expect(unsafe_code, reason = "Avoids unpredictable branches")]
fn eq_up_to_32(a: &[u8], b: &[u8]) -> bool {
    // #[gamma::skip(logical.and_remove_right, tag = "equivalent", reason = "Callers never pass longer slices, or ones of different lengths")]
    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    if (8..=32).contains(&a.len()) && a.len() == b.len() {
        // SAFETY: The length was just checked.
        let a = unsafe { read_8_to_32(a) };
        // SAFETY: This has the same length.
        let b = unsafe { read_8_to_32(b) };
        return ((a[0] ^ b[0]) | (a[1] ^ b[1]) | (a[2] ^ b[2]) | (a[3] ^ b[3])) == 0;
    }

    // #[gamma::skip(relational.ge_to_gt, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    // #[gamma::skip(literal.int_decrement, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    // #[gamma::skip(literal.int_to_one, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    // #[gamma::skip(literal.int_to_zero, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    if a.len() >= 4 {
        return eq_4_to_8(a, b);
    }

    // #[gamma::skip(relational.ge_to_gt, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    // #[gamma::skip(literal.int_decrement, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    // #[gamma::skip(literal.int_to_zero, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "The other comparisons give the same result for these lengths")]
    if a.len() >= 2 {
        return eq_2_to_4(a, b);
    }

    // #[gamma::skip(iter.first_to_last, tag = "equivalent", reason = "There is one byte at most")]
    a.first() == b.first()
}

/// The ways of comparing slices that beat `==` when the range of possible lengths is known.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RangedEq {
    SameLen,
    TwoToFour,
    FourToEight,
    EightToSixteen,
    SixteenToThirtyTwo,
    UpToThirtyTwo,
}

impl RangedEq {
    /// Selects how to compare slices with lengths in `min..=max`, or `None` if `==` is the best choice.
    ///
    /// Beyond 32 bytes, the cost of calling `memcmp` no longer matters, even when all lengths are the same.
    pub(crate) const fn select(min: usize, max: usize) -> Option<Self> {
        match (min, max) {
            (_, 33..) => None,
            _ if min == max => Some(Self::SameLen),
            (2.., ..=4) => Some(Self::TwoToFour),
            (4.., ..=8) => Some(Self::FourToEight),
            (8.., ..=16) => Some(Self::EightToSixteen),
            (16.., _) => Some(Self::SixteenToThirtyTwo),
            _ => Some(Self::UpToThirtyTwo),
        }
    }
}

/// Compares two slices, given that the length of `stored` is within `MIN..=MAX`.
#[inline]
pub(crate) fn ranged_eq<const MIN: usize, const MAX: usize>(lookup: &[u8], stored: &[u8]) -> bool {
    if lookup.len() != stored.len() {
        // #[gamma::skip(return_value.default, tag = "equivalent", reason = "the default bool is false")]
        return false;
    }

    match const { RangedEq::select(MIN, MAX) } {
        Some(RangedEq::SameLen) => {
            // the length is a constant, so the compiler can expand this comparison inline
            if let (Some(lookup), Some(stored)) = (lookup.as_array::<MIN>(), stored.as_array::<MIN>()) {
                lookup == stored
            } else {
                lookup == stored
            }
        }
        Some(RangedEq::TwoToFour) => eq_2_to_4(lookup, stored),
        Some(RangedEq::FourToEight) => eq_4_to_8(lookup, stored),
        Some(RangedEq::EightToSixteen) => eq_8_to_16(lookup, stored),
        Some(RangedEq::SixteenToThirtyTwo) => eq_16_to_32(lookup, stored),
        Some(RangedEq::UpToThirtyTwo) => eq_up_to_32(lookup, stored),
        None => lookup == stored,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "std"))]
    use alloc::vec::Vec;

    #[test]
    fn supports_any_range() {
        let (a, b) = ([1; 60], [2; 60]);
        assert!(ranged_eq::<1, 60>(&a, &[1; 60]));
        assert!(!ranged_eq::<1, 60>(&a, &b));
        assert!(!ranged_eq::<1, 60>(&a, &a[1..]));
    }

    fn check(len: usize, eq: impl Fn(&[u8], &[u8]) -> bool) {
        let a: Vec<u8> = (0..len).map(|i| u8::try_from(i).unwrap()).collect();
        assert!(eq(&a, &a.clone()), "{len}");

        for i in 0..len {
            let mut b = a.clone();
            b[i] ^= 0x80;
            assert!(!eq(&a, &b), "{len} {i}");
        }

        let mut longer = a.clone();
        longer.push(0);
        assert!(!eq(&a, &longer), "{len}");
        assert!(!eq(&longer, &a), "{len}");

        // the overlapping loads can't tell these apart, only the lengths can
        let repeated = [b'a'; 41];
        assert!(!eq(&repeated[..len], &repeated[..=len]), "{len}");
        assert!(!eq(&repeated[..=len], &repeated[..len]), "{len}");
    }

    #[test]
    fn ranged_eq_finds_every_difference() {
        check(0, ranged_eq::<0, 0>);
        check(3, ranged_eq::<3, 3>);
        check(24, ranged_eq::<24, 24>);

        for len in 2..=4 {
            check(len, ranged_eq::<2, 4>);
        }

        for len in 4..=8 {
            check(len, ranged_eq::<4, 8>);
        }

        for len in 8..=16 {
            check(len, ranged_eq::<8, 16>);
        }

        for len in 16..=32 {
            check(len, ranged_eq::<16, 32>);
        }

        for len in 1..=20 {
            check(len, ranged_eq::<1, 20>);
        }

        for len in 0..=32 {
            check(len, ranged_eq::<0, 32>);
        }

        for len in 2..=32 {
            check(len, ranged_eq::<2, 32>);
        }

        for len in 4..=32 {
            check(len, ranged_eq::<4, 32>);
        }

        for len in 8..=32 {
            check(len, ranged_eq::<8, 32>);
        }
    }

    #[test]
    fn lengths_below_the_range_still_compare_correctly() {
        for len in 0..=40 {
            check(len, ranged_eq::<3, 3>);
            check(len.min(1), ranged_eq::<2, 4>);
            check(len.min(3), ranged_eq::<4, 8>);
            check(len.min(7), ranged_eq::<8, 16>);
            check(len.min(15), ranged_eq::<16, 32>);
        }
    }

    #[test]
    fn select_picks_the_smallest_reads() {
        for (min, max, expected) in [
            (0, 0, Some(RangedEq::SameLen)),
            (1, 1, Some(RangedEq::SameLen)),
            (8, 8, Some(RangedEq::SameLen)),
            (32, 32, Some(RangedEq::SameLen)),
            (33, 33, None),
            (1, 2, Some(RangedEq::UpToThirtyTwo)),
            (1, 4, Some(RangedEq::UpToThirtyTwo)),
            (2, 3, Some(RangedEq::TwoToFour)),
            (2, 4, Some(RangedEq::TwoToFour)),
            (3, 4, Some(RangedEq::TwoToFour)),
            (2, 5, Some(RangedEq::UpToThirtyTwo)),
            (3, 8, Some(RangedEq::UpToThirtyTwo)),
            (4, 5, Some(RangedEq::FourToEight)),
            (4, 8, Some(RangedEq::FourToEight)),
            (7, 8, Some(RangedEq::FourToEight)),
            (4, 9, Some(RangedEq::UpToThirtyTwo)),
            (7, 16, Some(RangedEq::UpToThirtyTwo)),
            (8, 9, Some(RangedEq::EightToSixteen)),
            (8, 16, Some(RangedEq::EightToSixteen)),
            (15, 16, Some(RangedEq::EightToSixteen)),
            (8, 17, Some(RangedEq::UpToThirtyTwo)),
            (15, 32, Some(RangedEq::UpToThirtyTwo)),
            (16, 17, Some(RangedEq::SixteenToThirtyTwo)),
            (16, 32, Some(RangedEq::SixteenToThirtyTwo)),
            (31, 32, Some(RangedEq::SixteenToThirtyTwo)),
            (16, 33, None),
        ] {
            assert_eq!(RangedEq::select(min, max), expected, "{min} {max}");
        }
    }

    #[test]
    fn reads_bytes() {
        assert_eq!([0, 1, 2, 3, 100].map(|pos| byte_at(b"abc", pos)), [97, 98, 99, 99, 99]);
        assert_eq!(byte_at(b"", 0), 0);
        assert_eq!(byte_at(b"", 5), 0);
    }

    #[test]
    #[expect(unsafe_code, reason = "Tests an unsafe function")]
    fn four_words_cover_everything() {
        for len in 8..=32_u8 {
            let bytes: Vec<u8> = (0..len).collect();
            // SAFETY: the length is within 8..=32
            let words = unsafe { read_8_to_32(&bytes) };
            for byte in &bytes {
                assert!(words.iter().any(|word| word.to_ne_bytes().contains(byte)), "{len} {byte}");
            }
        }
    }
}
