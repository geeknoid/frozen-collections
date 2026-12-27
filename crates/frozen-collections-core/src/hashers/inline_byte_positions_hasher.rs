use crate::traits::{Hasher, StrBytesHasher, impl_key_eq_using_equivalent};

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

impl_key_eq_using_equivalent!([const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64] InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL>);
