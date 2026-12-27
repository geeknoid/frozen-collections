//! Implementation of right range hasher.

use crate::DefaultBuildHasher;
use crate::traits::{Hasher, StrBytesHasher};
use crate::utils::cold;
use core::hash::BuildHasher;
use core::ops::Range;

/// Hashes a portion of a right-aligned slice.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct RightRangeHasher<BH = DefaultBuildHasher> {
    bh: BH,
    range: Range<usize>,
}

impl<BH> RightRangeHasher<BH> {
    /// Creates a new `RightRangeHasher` with the given `BuildHasher` and range.
    #[must_use]
    pub const fn new(bh: BH, range: Range<usize>) -> Self {
        Self { bh, range }
    }
}

impl<BH> Hasher<[u8]> for RightRangeHasher<BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &[u8]) -> u64 {
        if value.len() < self.range.end {
            // #[gamma::skip(stmt.delete_call, tag = "equivalent", reason = "cold() is an empty branch-prediction hint with no observable behavior")]
            cold();
            return 0;
        }

        let effective_range = value.len() - self.range.end..value.len() - self.range.start;
        crate::hashers::hash_byte_slice(&self.bh, &value[effective_range])
    }
}

impl<BH> Hasher<str> for RightRangeHasher<BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &str) -> u64 {
        self.hash_one(value.as_bytes())
    }
}

impl<AR, BH> Hasher<AR> for RightRangeHasher<BH>
where
    AR: AsRef<str>,
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &AR) -> u64 {
        self.hash_one(value.as_ref().as_bytes())
    }
}

impl<BH> Default for RightRangeHasher<BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self::new(BH::default(), 0..0)
    }
}

impl<BH> StrBytesHasher for RightRangeHasher<BH> where BH: BuildHasher {}

crate::traits::impl_key_eq_using_equivalent!([BH] RightRangeHasher<BH>);

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use foldhash::fast::RandomState;

    #[test]
    fn test_right_range_hasher_hash_slice() {
        let hasher = RightRangeHasher::new(RandomState::default(), 1..3);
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
        let hasher = RightRangeHasher::new(RandomState::default(), 3..5);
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
        let hasher = RightRangeHasher::new(RandomState::default(), 1..3);
        assert_eq!(hasher.hash_one(&"abcd"), crate::hashers::hash_byte_slice(&hasher.bh, b"bc"));
        assert_eq!(hasher.hash_one(&"a"), 0);
    }

    #[test]
    fn test_right_range_hasher_hash_str() {
        let hasher = RightRangeHasher::new(RandomState::default(), 1..3);
        assert_eq!(hasher.hash_one("abcd"), crate::hashers::hash_byte_slice(&hasher.bh, b"bc"));
        assert_eq!(
            hasher.hash_one("abcdefghijklmn"),
            crate::hashers::hash_byte_slice(&hasher.bh, b"lm")
        );
        assert_eq!(hasher.hash_one("a"), 0);
    }

    #[test]
    fn test_right_range_hasher_default() {
        let hasher: RightRangeHasher = RightRangeHasher::default();
        assert_eq!(hasher.range, 0..0);
    }

    #[test]
    fn test_right_range_hasher_multibyte_utf8() {
        // "🦀a" is 5 UTF-8 bytes (2 chars); range 1..3 hashes bytes [2..4] from the right.
        let hasher = RightRangeHasher::new(RandomState::default(), 1..3);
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
