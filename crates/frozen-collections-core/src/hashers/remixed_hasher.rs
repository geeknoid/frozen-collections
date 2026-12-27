//! Implementation of the remixed hasher.

use crate::traits::{Hasher, StrBytesHasher};

/// Transforms the hash codes of another hasher, using a multiplier picked to avoid collisions for specific keys.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct RemixedHasher<H> {
    hasher: H,
    multiplier: u64,
}

impl<H> RemixedHasher<H> {
    /// Creates a new instance which transforms the hash codes produced by the given hasher.
    #[must_use]
    pub const fn new(hasher: H, multiplier: u64) -> Self {
        Self { hasher, multiplier }
    }
}

/// Transforms a hash code. Every bit of the input contributes to the result.
#[inline]
pub(crate) const fn remix(hash: u64, multiplier: u64) -> u64 {
    hash.wrapping_mul(multiplier) >> 32
}

impl<T, H> Hasher<T> for RemixedHasher<H>
where
    T: ?Sized,
    H: Hasher<T>,
{
    #[inline]
    fn hash_one(&self, value: &T) -> u64 {
        remix(self.hasher.hash_one(value), self.multiplier)
    }
}

impl<H> StrBytesHasher for RemixedHasher<H> where H: StrBytesHasher {}

crate::traits::impl_key_eq_using_equivalent!([H] RemixedHasher<H>);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::LengthHasher;
    use crate::traits::KeyEq;

    #[test]
    fn remixes_the_wrapped_hasher() {
        let hasher = RemixedHasher::new(LengthHasher, 0x9E37_79B9_7F4A_7C15);
        assert_eq!(hasher.hash_one("hello"), 0x1715_609F);
        assert_eq!(hasher.hash_one(b"hello".as_slice()), 0x1715_609F);
        assert!(hasher.key_eq("hello", &"hello"));
        assert!(!hasher.key_eq("hello", &"hellO"));
    }

    #[test]
    fn every_input_bit_matters() {
        for bit in 0..64 {
            assert_ne!(remix(1 << bit, 0x9E37_79B9_7F4A_7C15), 0, "{bit}");
        }
    }
}
