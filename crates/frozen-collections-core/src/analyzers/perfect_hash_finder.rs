//! Searches for hash functions that don't produce any collisions.

use crate::utils::BitVec;

/// A hash function that places every key in its own slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PerfectHash {
    /// The seed that produces the hash function.
    pub(crate) seed: u64,

    /// The number of hash slots to use, which is always a power of two.
    pub(crate) num_hash_slots: usize,
}

/// Beyond this many keys, the odds of finding a perfect hash in a table of a reasonable size are negligible.
pub(crate) const MAX_PERFECT_HASH_KEYS: usize = 256;

/// Tries a number of seeds, looking for one which gives each key its own slot, in the smallest possible table.
///
/// The `hash` function produces the hash code of the key at the given index, for the given seed.
pub(crate) fn find_perfect_hash(num_keys: usize, first_seed: u64, hash: impl Fn(u64, usize) -> u64) -> Option<PerfectHash> {
    // bounds the amount of work, which happens at compile time
    const MAX_HASHES: usize = 1 << 18;

    // the largest table to consider, relative to the number of keys
    const MAX_SLOTS_PER_KEY: usize = 10;

    // tables this small are good enough to stop looking for a smaller one
    const GOOD_SLOTS_PER_KEY: usize = 4;

    // distance between consecutive seeds
    const SEED_STEP: u64 = 0x9E37_79B9_7F4A_7C15;

    if num_keys == 0 || num_keys > MAX_PERFECT_HASH_KEYS {
        return None;
    }

    let min_slots = num_keys.next_power_of_two();
    let good_slots = min_slots * GOOD_SLOTS_PER_KEY;
    let mut num_slots = (num_keys * MAX_SLOTS_PER_KEY).next_power_of_two();

    let mut used = BitVec::with_capacity(num_slots);
    let mut remaining_hashes = MAX_HASHES;
    let mut seed = first_seed;
    let mut best = None;

    while remaining_hashes > 0 {
        used.clear_all();

        let perfect = (0..num_keys).all(|index| {
            remaining_hashes = remaining_hashes.saturating_sub(1);

            #[expect(clippy::cast_possible_truncation, reason = "Truncation ok on 32 bit systems")]
            let slot = (hash(seed, index) & (num_slots as u64 - 1)) as usize;
            let available = !used.get(slot);
            used.set(slot);
            available
        });

        if perfect {
            best = Some(PerfectHash {
                seed,
                num_hash_slots: num_slots,
            });

            if num_slots <= good_slots {
                break;
            }

            // try again with a smaller table, starting with the same seed
            num_slots /= 2;
        } else {
            seed = seed.wrapping_add(SEED_STEP);
        }
    }

    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    const STEP: u64 = 0x9E37_79B9_7F4A_7C15;

    const fn found(seed: u64, num_hash_slots: usize) -> PerfectHash {
        PerfectHash { seed, num_hash_slots }
    }

    #[test]
    fn tries_seeds_until_one_is_perfect() {
        let good_seed = STEP.wrapping_mul(3).wrapping_add(7);
        let hash = |seed, i| if seed == good_seed { i as u64 } else { 0 };
        assert_eq!(find_perfect_hash(4, 7, hash), Some(found(good_seed, 16)));
    }

    #[test]
    fn keeps_the_smallest_perfect_table() {
        // needs 64 slots to be perfect, which is as large as it gets for 4 keys
        assert_eq!(find_perfect_hash(4, 7, |_, i| (i as u64) << 4), Some(found(7, 64)));

        // needs 256 slots to be perfect, which is as large as it gets for 13 keys
        assert_eq!(
            find_perfect_hash(13, 7, |_, i| if i == 12 { 128 } else { i as u64 }),
            Some(found(7, 256))
        );

        // would need tables that are too large
        assert_eq!(find_perfect_hash(4, 7, |_, i| (i as u64) << 5), None);
        assert_eq!(find_perfect_hash(25, 7, |_, i| if i == 24 { 256 } else { i as u64 }), None);
    }

    #[test]
    fn limits_the_number_of_keys() {
        assert_eq!(find_perfect_hash(0, 7, |_, i| i as u64), None);
        assert_eq!(find_perfect_hash(1, 7, |_, i| i as u64), Some(found(7, 4)));
        assert_eq!(find_perfect_hash(256, 7, |_, i| i as u64), Some(found(7, 1024)));
        assert_eq!(find_perfect_hash(257, 7, |_, i| i as u64), None);
    }

    #[test]
    fn gives_up_eventually() {
        let calls = Cell::new(0);
        let result = find_perfect_hash(4, 7, |_, i| {
            calls.set(calls.get() + 1);
            i.min(1) as u64
        });

        // each seed takes 3 hashes to reject, and we finish what we started
        assert_eq!(result, None);
        assert_eq!(calls.get(), (1 << 18) + 2);
    }

    #[test]
    fn stops_once_the_table_is_small_enough() {
        let calls = Cell::new(0);
        let result = find_perfect_hash(4, 7, |_, i| {
            calls.set(calls.get() + 1);
            i as u64
        });

        // 64, 32, and 16 slots
        assert_eq!(result, Some(found(7, 16)));
        assert_eq!(calls.get(), 4 * 3);
    }
}
