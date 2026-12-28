use crate::hashers::{StableState, hash_byte_slice};
use crate::traits::{Hasher, StrBytesHasher, impl_key_eq_using_equivalent};
use crate::utils::cold;
use core::hash::BuildHasher;

/// Hashes a portion of a left-aligned slice.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct InlineLeftRangeHasher<const RANGE_START: usize, const RANGE_END: usize, BH = StableState> {
    bh: BH,
}

impl<const RANGE_START: usize, const RANGE_END: usize, BH> InlineLeftRangeHasher<RANGE_START, RANGE_END, BH> {
    /// Creates a new `InlineLeftRangeHasher` with the specified `BuildHasher`.
    #[must_use]
    pub const fn new(bh: BH) -> Self {
        Self { bh }
    }
}

impl<const RANGE_START: usize, const RANGE_END: usize, BH> Hasher<[u8]> for InlineLeftRangeHasher<RANGE_START, RANGE_END, BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &[u8]) -> u64 {
        if value.len() < RANGE_END {
            // #[gamma::skip(stmt.delete_call, tag = "equivalent", reason = "cold() is an empty branch-prediction hint with no observable behavior")]
            cold();
            // #[gamma::skip(return_value.default, tag = "equivalent", reason = "the default is zero")]
            return 0;
        }

        hash_byte_slice(&self.bh, &value[RANGE_START..RANGE_END])
    }
}

impl<const RANGE_START: usize, const RANGE_END: usize, BH> Hasher<str> for InlineLeftRangeHasher<RANGE_START, RANGE_END, BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &str) -> u64 {
        self.hash_one(value.as_bytes())
    }
}

impl<AR, const RANGE_START: usize, const RANGE_END: usize, BH> Hasher<AR> for InlineLeftRangeHasher<RANGE_START, RANGE_END, BH>
where
    AR: AsRef<str>,
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &AR) -> u64 {
        self.hash_one(value.as_ref().as_bytes())
    }
}

impl<const RANGE_START: usize, const RANGE_END: usize, BH> StrBytesHasher for InlineLeftRangeHasher<RANGE_START, RANGE_END, BH> where
    BH: BuildHasher
{
}

impl_key_eq_using_equivalent!([const RANGE_START: usize, const RANGE_END: usize, BH] InlineLeftRangeHasher<RANGE_START, RANGE_END, BH>);

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn test_left_range_hasher_hash_slice() {
        let hasher = InlineLeftRangeHasher::<0, 3>::new(StableState::default());
        assert_eq!(
            hasher.hash_one(vec![1u8, 2, 3, 4].as_slice()),
            hash_byte_slice(&hasher.bh, &[1, 2, 3])
        );
        assert_eq!(hasher.hash_one(vec![1u8, 2, 3].as_slice()), hash_byte_slice(&hasher.bh, &[1, 2, 3]));
        assert_eq!(hasher.hash_one(vec![1u8, 2].as_slice()), 0);
    }

    #[test]
    fn test_left_range_hasher_hash_string() {
        let hasher = InlineLeftRangeHasher::<0, 3>::new(StableState::default());
        assert_eq!(hasher.hash_one(&"abcd".to_string()), hasher.bh.hash_one(b"abc"));
        assert_eq!(hasher.hash_one(&"ab".to_string()), 0);
    }

    #[test]
    fn test_left_range_hasher_hash_str_ref() {
        let hasher = InlineLeftRangeHasher::<0, 3>::new(StableState::default());
        assert_eq!(hasher.hash_one(&"abcd"), hasher.bh.hash_one(b"abc"));
        assert_eq!(hasher.hash_one(&"ab"), 0);
    }

    #[test]
    fn test_left_range_hasher_hash_str() {
        let hasher = InlineLeftRangeHasher::<0, 3>::new(StableState::default());
        assert_eq!(hasher.hash_one("abcd"), hasher.bh.hash_one(b"abc"));
        assert_eq!(hasher.hash_one("abc"), hasher.bh.hash_one(b"abc"));
        assert_eq!(hasher.hash_one("ab"), 0);
    }

    #[test]
    fn test_left_range_hasher_multibyte_utf8() {
        let hasher = InlineLeftRangeHasher::<0, 3>::new(StableState::default());
        let key = "αβ";
        assert_eq!(hasher.hash_one(key), hasher.bh.hash_one(&key.as_bytes()[0..3]));
        assert_eq!(hasher.hash_one(&key.to_string()), hasher.bh.hash_one(&key.as_bytes()[0..3]));
        assert_eq!(hasher.hash_one("α"), 0);
    }
}
