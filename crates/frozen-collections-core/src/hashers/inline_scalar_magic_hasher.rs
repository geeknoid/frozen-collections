use crate::traits::{Hasher, Scalar, impl_key_eq_using_equivalent};

/// Hashes scalar keys using a compile-time magic multiplier and right shift.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug, Default)]
pub struct InlineScalarMagicHasher<const MUL: u64, const SHIFT: u32>;

impl<T, const MUL: u64, const SHIFT: u32> Hasher<T> for InlineScalarMagicHasher<MUL, SHIFT>
where
    T: Scalar,
{
    #[inline]
    fn hash_one(&self, value: &T) -> u64 {
        (value.index() as u64).wrapping_mul(MUL) >> SHIFT
    }
}

impl_key_eq_using_equivalent!([const MUL: u64, const SHIFT: u32] InlineScalarMagicHasher<MUL, SHIFT>);
