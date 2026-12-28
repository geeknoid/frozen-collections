use crate::traits::{Hasher, Scalar, impl_key_eq_using_equivalent};

/// Hashes scalar values by multiplying them, which is as fast as it gets.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub(crate) struct ScaledScalarHasher;

impl<S> Hasher<S> for ScaledScalarHasher
where
    S: Scalar,
{
    #[inline]
    fn hash_one(&self, value: &S) -> u64 {
        // The addition makes sure that zero, which is a common key, doesn't stay the same.
        (value.index() as u64)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(0xBF58_476D_1CE4_E5B9)
    }
}

impl_key_eq_using_equivalent!([] ScaledScalarHasher);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_is_not_special() {
        let codes = [0_usize, 1, 2].map(|x| ScaledScalarHasher.hash_one(&x));
        assert_eq!(codes, [0xBF58_476D_1CE4_E5B9, 0x5D8F_C126_9C2F_61CE, 0xFBC7_3AE0_1B79_DDE3]);
    }
}
