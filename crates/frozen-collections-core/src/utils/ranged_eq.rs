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

/// The ways of comparing slices that beat `==` when the range of possible lengths is known.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RangedEq {
    SameLen,
    TwoToFour,
    FourToEight,
    EightToSixteen,
    SixteenToThirtyTwo,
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
            _ => None,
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
        None => lookup == stored,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "std"))]
    use alloc::vec::Vec;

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
            (1, 2, None),
            (1, 4, None),
            (2, 3, Some(RangedEq::TwoToFour)),
            (2, 4, Some(RangedEq::TwoToFour)),
            (3, 4, Some(RangedEq::TwoToFour)),
            (2, 5, None),
            (3, 8, None),
            (4, 5, Some(RangedEq::FourToEight)),
            (4, 8, Some(RangedEq::FourToEight)),
            (7, 8, Some(RangedEq::FourToEight)),
            (4, 9, None),
            (7, 16, None),
            (8, 9, Some(RangedEq::EightToSixteen)),
            (8, 16, Some(RangedEq::EightToSixteen)),
            (15, 16, Some(RangedEq::EightToSixteen)),
            (8, 17, None),
            (15, 32, None),
            (16, 17, Some(RangedEq::SixteenToThirtyTwo)),
            (16, 32, Some(RangedEq::SixteenToThirtyTwo)),
            (31, 32, Some(RangedEq::SixteenToThirtyTwo)),
            (16, 33, None),
        ] {
            assert_eq!(RangedEq::select(min, max), expected, "{min} {max}");
        }
    }
}
