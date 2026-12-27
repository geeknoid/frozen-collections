//! Implementation of inline non-contiguous byte-position hasher.

use crate::traits::{Hasher, StrBytesHasher};

/// Hashes byte slices and strings by sampling up to 4 non-contiguous byte positions plus length.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug, Default)]
pub struct InlineBytePositionsHasher<const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64>;

#[inline]
fn byte_at(bytes: &[u8], pos: usize) -> u64 {
    u64::from(bytes.get(pos).copied().unwrap_or(0))
}

impl<const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64> Hasher<[u8]>
    for InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL>
{
    #[inline]
    fn hash_one(&self, value: &[u8]) -> u64 {
        let mut packed = ((value.len() as u64) << 32) | byte_at(value, P0);
        if COUNT >= 2 {
            packed |= byte_at(value, P1) << 8;
        }
        if COUNT >= 3 {
            packed |= byte_at(value, P2) << 16;
        }
        if COUNT >= 4 {
            packed |= byte_at(value, P3) << 24;
        }
        let h = packed.wrapping_mul(MUL);
        h ^ (h >> 32)
    }
}

impl<const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64> Hasher<str>
    for InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL>
{
    #[inline]
    fn hash_one(&self, value: &str) -> u64 {
        self.hash_one(value.as_bytes())
    }
}

impl<AR, const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64> Hasher<AR>
    for InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL>
where
    AR: AsRef<str>,
{
    #[inline]
    fn hash_one(&self, value: &AR) -> u64 {
        self.hash_one(value.as_ref().as_bytes())
    }
}

impl<const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64> StrBytesHasher
    for InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL>
{
}

crate::traits::impl_key_eq_using_equivalent!([const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64] InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_str_and_bytes_identically_including_short_keys() {
        const MUL: u64 = 0x9E37_79B9_7F4A_7C15;
        let hasher = InlineBytePositionsHasher::<0, 5, 10, 15, 4, MUL>;

        assert_eq!(hasher.hash_one("x"), hasher.hash_one(b"x".as_slice()));
        assert_eq!(hasher.hash_one(&"x"), hasher.hash_one(b"x".as_slice()));
        assert_eq!(
            hasher.hash_one(&String::from("0123456789abcdef")),
            hasher.hash_one(b"0123456789abcdef".as_slice())
        );
        assert_ne!(hasher.hash_one("x"), hasher.hash_one("x\0\0\0\0\0"));

        let h1 = InlineBytePositionsHasher::<0, 0, 0, 0, 1, MUL>;
        let h2 = InlineBytePositionsHasher::<0, 2, 0, 0, 2, MUL>;
        let h3 = InlineBytePositionsHasher::<0, 2, 4, 0, 3, MUL>;
        assert_eq!(h1.hash_one("abcdef"), h1.hash_one(b"abcdef".as_slice()));
        assert_eq!(h2.hash_one("abcdef"), h2.hash_one(b"abcdef".as_slice()));
        assert_eq!(h3.hash_one("abcdef"), h3.hash_one(b"abcdef".as_slice()));
    }

    #[test]
    fn exact_hash_formula_for_counts_one_through_four() {
        const MUL: u64 = 0x9E37_79B9_7F4A_7C15;
        let expected = |len: usize, bytes: &[u8]| -> u64 {
            let mut packed = (len as u64) << 32;
            for (i, &b) in bytes.iter().enumerate() {
                packed |= u64::from(b) << (i * 8);
            }
            let h = packed.wrapping_mul(MUL);
            h ^ (h >> 32)
        };

        let key = b"\x11\x00\x22\x00\x33\x00\x44";
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 1, MUL>.hash_one(key.as_slice()),
            expected(key.len(), &[0x11])
        );
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 2, MUL>.hash_one(key.as_slice()),
            expected(key.len(), &[0x11, 0x22])
        );
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 3, MUL>.hash_one(key.as_slice()),
            expected(key.len(), &[0x11, 0x22, 0x33])
        );
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 4, MUL>.hash_one(key.as_slice()),
            expected(key.len(), &[0x11, 0x22, 0x33, 0x44])
        );

        let short = b"\x11\x00\x22";
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 4, MUL>.hash_one(short.as_slice()),
            expected(short.len(), &[0x11, 0x22, 0, 0])
        );
    }
}
