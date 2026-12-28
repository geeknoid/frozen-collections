use crate::DefaultBuildHasher;
use crate::traits::{Hasher, Scalar, impl_key_eq_using_equivalent};
use core::hash::BuildHasher;

/// Hashes scalar values whose low bits don't vary enough to be used as-is, such as multiples of a power of two.
///
/// This uses a random seed, so nobody can pick values which are known to have similar hash codes.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug, Default)]
pub struct SpreadScalarHasher {
    bh: DefaultBuildHasher,
}

/// The last step of `SplitMix64`.
#[inline]
const fn mix(hash: u64) -> u64 {
    let hash = (hash ^ (hash >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let hash = (hash ^ (hash >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    hash ^ (hash >> 31)
}

impl<S> Hasher<S> for SpreadScalarHasher
where
    S: Scalar,
{
    #[inline]
    fn hash_one(&self, value: &S) -> u64 {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "different values still have different hash codes, and the seed is random anyway")]
        let hash = self.bh.hash_one(value.index() as u64);

        // The above relies on a single multiplication, which copes badly with some steps between values, such as 1 << 25.
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "different values still have different hash codes, and the seed is random anyway")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "different values still have different hash codes, and the seed is random anyway")]
        mix(hash)
    }
}

impl_key_eq_using_equivalent!([] SpreadScalarHasher);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_split_mix_64() {
        // the first numbers which SplitMix64 generates when its seed is zero
        const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
        assert_eq!(mix(STEP), 0xE220_A839_7B1D_CDAF);
        assert_eq!(mix(STEP.wrapping_mul(2)), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(mix(STEP.wrapping_mul(3)), 0x06C4_5D18_8009_454F);
    }
}
