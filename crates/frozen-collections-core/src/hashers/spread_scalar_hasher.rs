//! Implementation of the spread scalar hasher.

use crate::DefaultBuildHasher;
use crate::traits::{Hasher, Scalar};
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

impl<S> Hasher<S> for SpreadScalarHasher
where
    S: Scalar,
{
    #[inline]
    fn hash_one(&self, value: &S) -> u64 {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "different values still have different hash codes, and the seed is random anyway")]
        let hash = self.bh.hash_one(value.index() as u64);

        // This is the last step of SplitMix64. The above relies on a single multiplication, which copes badly with some steps
        // between values, such as 1 << 25.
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
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn spreads_evenly_spaced_values() {
        // powers of two, and other steps which cause trouble for simpler functions
        let steps = (0..56)
            .map(|shift| 1_u64 << shift)
            .chain([10, 48, 1000, 7303, 1_000_000_000, 6_669_481_100]);
        for step in steps {
            // random hash codes would use about 226 slots
            let hasher = SpreadScalarHasher::default();
            let slots: std::collections::HashSet<u64> = (0..256).map(|x| hasher.hash_one(&(x * step)) % 1024).collect();
            assert!(slots.len() > 200, "step={step}, {} slots", slots.len());
        }
    }
}
