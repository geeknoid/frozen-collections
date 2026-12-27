//! Implementation of the spread scalar hasher.

use crate::traits::{Hasher, Scalar};

/// Hashes scalar values whose low bits don't vary enough to be used as-is, such as multiples of a power of two.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug, Default)]
pub struct SpreadScalarHasher;

impl<S> Hasher<S> for SpreadScalarHasher
where
    S: Scalar,
{
    #[inline]
    fn hash_one(&self, value: &S) -> u64 {
        // This is the last step of SplitMix64. It doesn't lose any information, so different values always have
        // different hash codes. Simpler functions which use a single multiplication cope badly with some steps
        // between values, such as a billion.
        let hash = value.index() as u64;
        let hash = (hash ^ (hash >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let hash = (hash ^ (hash >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        hash ^ (hash >> 31)
    }
}

crate::traits::impl_key_eq_using_equivalent!([] SpreadScalarHasher);

// `u64` is only a scalar on 64-bit targets
#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;

    #[test]
    fn matches_split_mix_64() {
        // the first values which SplitMix64 generates when seeded with 0
        const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
        assert_eq!(SpreadScalarHasher.hash_one(&STEP), 0xE220_A839_7B1D_CDAF);
        assert_eq!(SpreadScalarHasher.hash_one(&STEP.wrapping_mul(2)), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(SpreadScalarHasher.hash_one(&STEP.wrapping_mul(3)), 0x06C4_5D18_8009_454F);
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn spreads_evenly_spaced_values() {
        // powers of two, and other steps which cause trouble for simpler functions
        let steps = (0..56)
            .map(|shift| 1_u64 << shift)
            .chain([10, 48, 1000, 7303, 1_000_000_000, 6_669_481_100]);
        for step in steps {
            // random hash codes would use about 226 slots
            let slots: std::collections::HashSet<u64> = (0..256).map(|x| SpreadScalarHasher.hash_one(&(x * step)) % 1024).collect();
            assert!(slots.len() > 200, "step={step}, {} slots", slots.len());
        }
    }
}
