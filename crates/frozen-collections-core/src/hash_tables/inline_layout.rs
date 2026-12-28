//! Layouts of perfect hash tables in generated code.

use crate::hash_tables::inline_perfect_hash_table::{reduce, select_slot, tag};
use crate::hash_tables::pilots::{Buckets, max_steps, try_find_pilots};

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

/// The layout of an [`InlinePerfectHashTable`](crate::hash_tables::InlinePerfectHashTable).
#[derive(Clone, Debug)]
pub(crate) struct InlineLayout {
    /// The seed that produces the hash function.
    pub(crate) seed: u64,

    /// One pilot per bucket. There's always a power of two of them.
    pub(crate) pilots: Box<[u8]>,
}

impl InlineLayout {
    /// Returns the index of the entry with the given hash code.
    pub(crate) fn index(&self, hash_code: u64, num_entries: usize) -> usize {
        select_slot(hash_code, self.pilots[reduce(hash_code, self.pilots.len())], num_entries)
    }

    pub(crate) const fn tag(hash_code: u64) -> u8 {
        tag(hash_code)
    }
}

/// The most keys for which [`find_inline_layout`] looks for a perfect hash table.
///
/// Without additional slots, it gets ever harder to place the last few keys. Up to this limit, the search hardly matters: according
/// to the `emitter` benchmark, it adds well under a millisecond to the nearly 20 it takes to generate a collection of 10,000 strings.
pub(crate) const MAX_INLINE_LAYOUT_KEYS: usize = 10_000;

/// Tries a number of seeds, looking for one which allows for a perfect hash table with exactly one slot per key.
///
/// The `hash` function produces the hash code of the key at the given index, for the given seed.
pub(crate) fn find_inline_layout(num_keys: usize, first_seed: u64, hash: impl Fn(u64, usize) -> u64) -> Option<InlineLayout> {
    // the first one usually works, so this only matters for unusual keys
    const MAX_SEEDS: u64 = 8;

    if num_keys == 0 || num_keys > MAX_INLINE_LAYOUT_KEYS {
        return None;
    }

    // between 0.8 and 1.6 keys per bucket
    let num_buckets = (num_keys * 5 / 8).next_power_of_two();
    (0..MAX_SEEDS).find_map(|i| {
        let seed = first_seed.wrapping_add(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let hashes: Vec<u64> = (0..num_keys).map(|index| hash(seed, index)).collect();
        let buckets = Buckets::new(&hashes, num_buckets)?;
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "the limit on the effort is arbitrary")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "the limit on the effort is arbitrary")]
        let (pilots, _) = try_find_pilots(&buckets, num_buckets, num_keys, max_steps(num_buckets))?;
        Some(InlineLayout { seed, pilots })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    /// The final step of `SplitMix64`, such that the layouts don't depend on any dependency.
    fn split_mix(value: u64) -> u64 {
        let hash = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let hash = (hash ^ (hash >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        hash ^ (hash >> 31)
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn inline_layouts_fill_all_slots() {
        for (len, num_buckets) in [(1, 1), (4, 2), (5, 4), (12, 8), (13, 8), (14, 8), (100, 64), (1000, 1024)] {
            let hash = |seed: u64, i: usize| split_mix(seed.wrapping_add(i as u64));
            let layout = find_inline_layout(len, 7, hash).unwrap();
            assert_eq!(layout.pilots.len(), num_buckets, "{len}");

            let mut slots: Vec<usize> = (0..len).map(|i| layout.index(hash(layout.seed, i), len)).collect();
            slots.sort_unstable();
            assert_eq!(slots, (0..len).collect::<Vec<_>>());
        }
    }

    #[test]
    fn inline_layouts_use_the_pilot_of_the_bucket() {
        let layout = InlineLayout {
            seed: 0,
            pilots: Box::new([1, 2]),
        };
        assert_eq!(layout.index((1 << 63) - 1, 1000), select_slot((1 << 63) - 1, 1, 1000));
        assert_eq!(layout.index(1 << 63, 1000), select_slot(1 << 63, 2, 1000));
    }

    #[test]
    fn inline_layouts_try_several_seeds() {
        const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
        let find = |good_seed: u64| {
            let calls = Cell::new(0);
            let layout = find_inline_layout(4, 7, |seed, i| {
                calls.set(calls.get() + 1);
                // without the right seed, all the hash codes are the same
                if seed == good_seed { split_mix(i as u64 + 1) } else { 0 }
            });
            (layout.map(|layout| layout.seed), calls.get())
        };

        assert_eq!(find(7), (Some(7), 4));
        let last = STEP.wrapping_mul(7).wrapping_add(7);
        assert_eq!(find(last), (Some(last), 32));
        assert_eq!(find(STEP.wrapping_mul(8).wrapping_add(7)), (None, 32));
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn inline_layouts_have_a_maximum_size() {
        let hash = |seed: u64, i: usize| split_mix(seed.wrapping_add(i as u64));
        assert!(find_inline_layout(0, 7, hash).is_none());
        assert!(find_inline_layout(10_000, 7, hash).is_some());
        assert!(find_inline_layout(10_001, 7, |_, _| unreachable!()).is_none());
    }
}
