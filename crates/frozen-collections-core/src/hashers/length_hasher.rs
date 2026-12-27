//! Implementation of length hasher.

use crate::traits::{Hasher, StrBytesHasher};

/// Returns the length in bytes of a byte slice or string as the hash.
///
/// The length of strings is always taken from their UTF-8 bytes rather than from the key type's
/// [`Len`](crate::traits::Len) implementation, which may measure something else, such as characters.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug, Default)]
pub struct LengthHasher;

impl Hasher<[u8]> for LengthHasher {
    #[inline]
    fn hash_one(&self, value: &[u8]) -> u64 {
        value.len() as u64
    }
}

impl Hasher<str> for LengthHasher {
    #[inline]
    fn hash_one(&self, value: &str) -> u64 {
        self.hash_one(value.as_bytes())
    }
}

impl<AR> Hasher<AR> for LengthHasher
where
    AR: AsRef<str>,
{
    #[inline]
    fn hash_one(&self, value: &AR) -> u64 {
        self.hash_one(value.as_ref().as_bytes())
    }
}

impl StrBytesHasher for LengthHasher {}

crate::traits::impl_key_eq_using_equivalent!([] LengthHasher);

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn hash_string_returns_length() {
        let hasher = LengthHasher {};
        let value = String::from("hello");
        assert_eq!(hasher.hash_one(&value), 5);
    }

    #[test]
    fn hash_str_returns_length() {
        let hasher = LengthHasher {};
        let value = "world";
        assert_eq!(hasher.hash_one(value), 5);
    }

    #[test]
    fn hash_slice_returns_length() {
        let hasher = LengthHasher {};
        let binding = vec![1_u8, 2, 3, 4];
        let value = binding.as_slice();
        assert_eq!(hasher.hash_one(value), 4);
    }

    #[test]
    fn default_creates_instance() {
        #[expect(clippy::default_constructed_unit_structs, reason = "Testing Default trait")]
        let hasher = LengthHasher::default();

        assert_eq!(hasher.hash_one(&"default"), 7);
    }
}
