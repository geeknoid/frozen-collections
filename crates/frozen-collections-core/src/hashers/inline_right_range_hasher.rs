//! Implementation of inline right range hasher.

use crate::hashers::StableState;
use crate::traits::{Hasher, StrBytesHasher};
use crate::utils::cold;
use core::hash::BuildHasher;

/// Hashes a portion of a right-aligned slice.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct InlineRightRangeHasher<const RANGE_START: usize, const RANGE_END: usize, BH = StableState> {
    bh: BH,
}

impl<const RANGE_START: usize, const RANGE_END: usize, BH> InlineRightRangeHasher<RANGE_START, RANGE_END, BH> {
    /// Creates a new `InlineRightRangeHasher` with the specified `BuildHasher`.
    #[must_use]
    pub const fn new(bh: BH) -> Self {
        Self { bh }
    }
}

impl<const RANGE_START: usize, const RANGE_END: usize, BH> Hasher<[u8]> for InlineRightRangeHasher<RANGE_START, RANGE_END, BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &[u8]) -> u64 {
        if value.len() < RANGE_END {
            // #[gamma::skip(stmt.delete_call, tag = "equivalent", reason = "cold() is an empty branch-prediction hint with no observable behavior")]
            cold();
            return 0;
        }

        let effective_range = value.len() - RANGE_END..value.len() - RANGE_START;
        crate::hashers::hash_byte_slice(&self.bh, &value[effective_range])
    }
}

impl<const RANGE_START: usize, const RANGE_END: usize, BH> Hasher<str> for InlineRightRangeHasher<RANGE_START, RANGE_END, BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &str) -> u64 {
        self.hash_one(value.as_bytes())
    }
}

impl<AR, const RANGE_START: usize, const RANGE_END: usize, BH> Hasher<AR> for InlineRightRangeHasher<RANGE_START, RANGE_END, BH>
where
    AR: AsRef<str>,
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &AR) -> u64 {
        self.hash_one(value.as_ref().as_bytes())
    }
}

impl<const RANGE_START: usize, const RANGE_END: usize, BH> StrBytesHasher for InlineRightRangeHasher<RANGE_START, RANGE_END, BH> where
    BH: BuildHasher
{
}

crate::traits::impl_key_eq_using_equivalent!([const RANGE_START: usize, const RANGE_END: usize, BH] InlineRightRangeHasher<RANGE_START, RANGE_END, BH>);

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn test_right_range_hasher_hash_slice() {
        let hasher = InlineRightRangeHasher::<1, 3>::new(StableState::default());
        assert_eq!(
            hasher.hash_one(vec![1u8, 2, 3, 4].as_slice()),
            crate::hashers::hash_byte_slice(&hasher.bh, &[2, 3])
        );
        assert_eq!(
            hasher.hash_one(vec![1u8, 2, 3].as_slice()),
            crate::hashers::hash_byte_slice(&hasher.bh, &[1, 2])
        );
        assert_eq!(
            hasher.hash_one(vec![1u8, 2, 3, 4, 5, 6].as_slice()),
            crate::hashers::hash_byte_slice(&hasher.bh, &[4, 5])
        );
        assert_eq!(hasher.hash_one(vec![1u8, 2].as_slice()), 0);
    }

    #[test]
    fn test_right_range_hasher_hash_string() {
        let hasher = InlineRightRangeHasher::<3, 5>::new(StableState::default());
        assert_eq!(
            hasher.hash_one(&"abcdef".to_string()),
            crate::hashers::hash_byte_slice(&hasher.bh, b"bc")
        );
        assert_eq!(
            hasher.hash_one(&"abcdefghijklmn".to_string()),
            crate::hashers::hash_byte_slice(&hasher.bh, b"jk")
        );
        assert_eq!(hasher.hash_one(&"a".to_string()), 0);
    }

    #[test]
    fn test_right_range_hasher_hash_str_ref() {
        let hasher = InlineRightRangeHasher::<1, 3>::new(StableState::default());
        assert_eq!(hasher.hash_one(&"abcd"), crate::hashers::hash_byte_slice(&hasher.bh, b"bc"));
        assert_eq!(
            hasher.hash_one(&"abcdefghijklmn"),
            crate::hashers::hash_byte_slice(&hasher.bh, b"lm")
        );
        assert_eq!(hasher.hash_one(&"a"), 0);
    }

    #[test]
    fn test_right_range_hasher_hash_str() {
        let hasher = InlineRightRangeHasher::<1, 3>::new(StableState::default());
        assert_eq!(hasher.hash_one("abcd"), crate::hashers::hash_byte_slice(&hasher.bh, b"bc"));
        assert_eq!(hasher.hash_one("abc"), crate::hashers::hash_byte_slice(&hasher.bh, b"ab"));
        assert_eq!(
            hasher.hash_one("abcdefghijklmn"),
            crate::hashers::hash_byte_slice(&hasher.bh, b"lm")
        );
        assert_eq!(hasher.hash_one("a"), 0);
    }

    #[test]
    fn test_right_range_hasher_multibyte_utf8() {
        let hasher = InlineRightRangeHasher::<1, 3>::new(StableState::default());
        let key = "🦀a";
        let bytes = key.as_bytes();
        let expected = &bytes[bytes.len() - 3..bytes.len() - 1];
        assert_eq!(hasher.hash_one(key), crate::hashers::hash_byte_slice(&hasher.bh, expected));
        assert_eq!(
            hasher.hash_one(&key.to_string()),
            crate::hashers::hash_byte_slice(&hasher.bh, expected)
        );
        assert_eq!(hasher.hash_one("α"), 0);
    }
}
