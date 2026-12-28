use crate::DefaultBuildHasher;
use crate::hashers::hash_byte_slice;
use crate::traits::{Hasher, StrBytesHasher, impl_key_eq_using_equivalent};
use crate::utils::cold;
use core::hash::BuildHasher;
use core::ops::Range;

/// Hashes a portion of a left-aligned slice.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct LeftRangeHasher<BH = DefaultBuildHasher> {
    bh: BH,
    range: Range<usize>,
}

impl<BH> LeftRangeHasher<BH> {
    /// Creates a new `LeftRangeHasher` with the specified hash builder and range.
    #[must_use]
    pub const fn new(bh: BH, range: Range<usize>) -> Self {
        Self { bh, range }
    }
}

impl<BH> Hasher<[u8]> for LeftRangeHasher<BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &[u8]) -> u64 {
        if value.len() < self.range.end {
            // #[gamma::skip(stmt.delete_call, tag = "equivalent", reason = "cold() is an empty branch-prediction hint with no observable behavior")]
            cold();
            // #[gamma::skip(return_value.default, tag = "equivalent", reason = "the default is zero")]
            return 0;
        }

        hash_byte_slice(&self.bh, &value[self.range.start..self.range.end])
    }
}

impl<BH> Hasher<str> for LeftRangeHasher<BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &str) -> u64 {
        self.hash_one(value.as_bytes())
    }
}

impl<AR, BH> Hasher<AR> for LeftRangeHasher<BH>
where
    AR: AsRef<str>,
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &AR) -> u64 {
        self.hash_one(value.as_ref().as_bytes())
    }
}

impl<BH> Default for LeftRangeHasher<BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self::new(BH::default(), 0..0)
    }
}

impl<BH> StrBytesHasher for LeftRangeHasher<BH> where BH: BuildHasher {}

impl_key_eq_using_equivalent!([BH] LeftRangeHasher<BH>);

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use foldhash::fast::RandomState;

    #[test]
    fn test_left_range_hasher_hash_slice() {
        let hasher = LeftRangeHasher::new(RandomState::default(), 0..3);
        assert_eq!(
            hasher.hash_one(vec![1u8, 2, 3, 4].as_slice()),
            hash_byte_slice(&hasher.bh, &[1, 2, 3])
        );
        assert_eq!(hasher.hash_one(vec![1u8, 2, 3].as_slice()), hash_byte_slice(&hasher.bh, &[1, 2, 3]));
        assert_eq!(hasher.hash_one(vec![1u8, 2].as_slice()), 0);
    }

    #[test]
    fn test_left_range_hasher_hash_string() {
        let hasher = LeftRangeHasher::new(RandomState::default(), 0..3);
        assert_eq!(hasher.hash_one(&"abcd".to_string()), hasher.bh.hash_one(b"abc"));
        assert_eq!(hasher.hash_one(&"ab".to_string()), 0);
    }

    #[test]
    fn test_left_range_hasher_hash_str_ref() {
        let hasher = LeftRangeHasher::new(RandomState::default(), 0..3);
        assert_eq!(hasher.hash_one(&"abcd"), hasher.bh.hash_one(b"abc"));
        assert_eq!(hasher.hash_one(&"ab"), 0);
    }

    #[test]
    fn test_left_range_hasher_hash_str() {
        let hasher = LeftRangeHasher::new(RandomState::default(), 0..3);
        assert_eq!(hasher.hash_one("abcd"), hasher.bh.hash_one(b"abc"));
        assert_eq!(hasher.hash_one("ab"), 0);
    }

    #[test]
    fn test_left_range_hasher_default() {
        let hasher: LeftRangeHasher = LeftRangeHasher::default();
        assert_eq!(hasher.range, 0..0);
    }

    #[test]
    fn test_left_range_hasher_multibyte_utf8() {
        // "αβ" is 4 UTF-8 bytes (2 chars), so byte range 0..3 must hash its first 3 bytes, not return 0.
        let hasher = LeftRangeHasher::new(RandomState::default(), 0..3);
        let key = "αβ";
        assert_eq!(hasher.hash_one(key), hasher.bh.hash_one(&key.as_bytes()[0..3]));
        assert_eq!(hasher.hash_one(&key.to_string()), hasher.bh.hash_one(&key.as_bytes()[0..3]));
        assert_eq!(hasher.hash_one("α"), 0);
    }
}
