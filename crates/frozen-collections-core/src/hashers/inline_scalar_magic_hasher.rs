//! Implementation of inline magic-multiplier scalar hasher.

use crate::traits::{Hasher, Scalar};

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

crate::traits::impl_key_eq_using_equivalent!([const MUL: u64, const SHIFT: u32] InlineScalarMagicHasher<MUL, SHIFT>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_with_multiplier_and_shift() {
        const MUL: u64 = 0x9E37_79B9_7F4A_7C15;
        const SHIFT: u32 = 60;
        let hasher = InlineScalarMagicHasher::<MUL, SHIFT>;
        let val = 42usize;
        assert_eq!(hasher.hash_one(&val), (42u64.wrapping_mul(MUL)) >> SHIFT);
    }
}
