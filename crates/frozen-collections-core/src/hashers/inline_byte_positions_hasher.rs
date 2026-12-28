use crate::traits::{Hasher, StrBytesHasher, impl_key_eq_using_equivalent};
use crate::utils::{byte_at, lowercase};

/// Hashes byte slices and strings by sampling up to 4 non-contiguous byte positions plus length.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug, Default)]
pub struct InlineBytePositionsHasher<
    const P0: usize,
    const P1: usize,
    const P2: usize,
    const P3: usize,
    const COUNT: usize,
    const MUL: u64,
    const IGNORE_ASCII_CASE: bool = false,
>;

impl<const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64, const IGNORE_ASCII_CASE: bool>
    Hasher<[u8]> for InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL, IGNORE_ASCII_CASE>
{
    #[inline]
    fn hash_one(&self, value: &[u8]) -> u64 {
        let mut packed = byte_at(value, P0);
        if COUNT >= 2 {
            packed |= byte_at(value, P1) << 8;
        }
        if COUNT >= 3 {
            packed |= byte_at(value, P2) << 16;
        }
        if COUNT >= 4 {
            packed |= byte_at(value, P3) << 24;
        }
        if IGNORE_ASCII_CASE {
            packed = lowercase(packed);
        }
        packed |= (value.len() as u64) << 32;
        let h = packed.wrapping_mul(MUL);
        h ^ (h >> 32)
    }
}

impl<const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64, const IGNORE_ASCII_CASE: bool>
    Hasher<str> for InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL, IGNORE_ASCII_CASE>
{
    #[inline]
    fn hash_one(&self, value: &str) -> u64 {
        self.hash_one(value.as_bytes())
    }
}

impl<
    AR,
    const P0: usize,
    const P1: usize,
    const P2: usize,
    const P3: usize,
    const COUNT: usize,
    const MUL: u64,
    const IGNORE_ASCII_CASE: bool,
> Hasher<AR> for InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL, IGNORE_ASCII_CASE>
where
    AR: AsRef<str>,
{
    #[inline]
    fn hash_one(&self, value: &AR) -> u64 {
        self.hash_one(value.as_ref().as_bytes())
    }
}

impl<const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64, const IGNORE_ASCII_CASE: bool>
    StrBytesHasher for InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL, IGNORE_ASCII_CASE>
{
}

impl_key_eq_using_equivalent!([const P0: usize, const P1: usize, const P2: usize, const P3: usize, const COUNT: usize, const MUL: u64, const IGNORE_ASCII_CASE: bool] InlineBytePositionsHasher<P0, P1, P2, P3, COUNT, MUL, IGNORE_ASCII_CASE>);
