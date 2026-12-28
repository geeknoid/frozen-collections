use crate::traits::{Hasher, StrBytesHasher, impl_key_eq_using_equivalent};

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

impl_key_eq_using_equivalent!([] LengthHasher);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_with_the_same_hash_code_are_told_apart() {
        assert_eq!(LengthHasher.hash_one(b"hello".as_slice()), LengthHasher.hash_one("world"));
        assert!(LengthHasher.bytes_eq(b"hello", b"hello"));
        assert!(!LengthHasher.bytes_eq(b"hello", b"world"));
    }
}
