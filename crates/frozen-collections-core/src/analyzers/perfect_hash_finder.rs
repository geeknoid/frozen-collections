//! Searches for hash functions that don't produce any collisions.

#[cfg(any(feature = "emit", feature = "macros"))]
use crate::analyzers::analyze_hash_codes;
use crate::utils::BitVec;

/// A hash function that places every key in its own slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PerfectHash {
    /// The seed that produces the hash function.
    pub(crate) seed: u64,

    /// The number of hash slots to use, which is always a power of two.
    pub(crate) num_hash_slots: usize,
}

/// How hard to look for a perfect hash.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Effort {
    /// Bounds the amount of work.
    max_hashes: usize,

    /// Tables this small are good enough to stop looking for a smaller one.
    good_slots_per_key: usize,
}

impl Effort {
    /// For use when compiling.
    ///
    /// According to the `emitter` benchmark, this adds less than half a millisecond for 256 strings when the search fails.
    #[cfg(any(feature = "emit", feature = "macros", test))]
    pub(crate) const COMPILE_TIME: Self = Self {
        max_hashes: 1 << 18,
        good_slots_per_key: 4,
    };

    /// For use when creating collections at runtime, where this adds to the cost of construction.
    pub(crate) const RUNTIME: Self = Self {
        max_hashes: 1 << 13,
        good_slots_per_key: 8,
    };
}

/// Beyond this many keys, the odds of finding a perfect hash in a table of a reasonable size are negligible.
pub(crate) const MAX_PERFECT_HASH_KEYS: usize = 256;

/// Tries a number of seeds, looking for one which gives each key its own slot, in the smallest possible table.
///
/// The `hash` function produces the hash code of the key at the given index, for the given seed.
pub(crate) fn find_perfect_hash(num_keys: usize, first_seed: u64, effort: Effort, hash: impl Fn(u64, usize) -> u64) -> Option<PerfectHash> {
    // the largest table to consider, relative to the number of keys
    const MAX_SLOTS_PER_KEY: usize = 10;

    // distance between consecutive seeds
    const SEED_STEP: u64 = 0x9E37_79B9_7F4A_7C15;

    if num_keys == 0 || num_keys > MAX_PERFECT_HASH_KEYS {
        return None;
    }

    let min_slots = num_keys.next_power_of_two();
    let good_slots = min_slots * effort.good_slots_per_key;
    let mut num_slots = (num_keys * MAX_SLOTS_PER_KEY).next_power_of_two();

    let mut used = BitVec::with_capacity(num_slots);
    let mut remaining_hashes = effort.max_hashes;
    let mut seed = first_seed;
    let mut best = None;

    // #[gamma::skip(relational.gt_to_ge, tag = "timeout", reason = "without a limit, the search never ends when no seed works")]
    while remaining_hashes > 0 {
        used.clear_all();

        let perfect = (0..num_keys).all(|index| {
            // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "without a limit, the search never ends when no seed works")]
            // #[gamma::skip(literal.int_decrement, tag = "timeout", reason = "without a limit, the search never ends when no seed works")]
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

/// Returns whether a hash table has any collisions, given its number of slots, or `None` for a suitable number.
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) fn has_collisions(hash_codes: &[u64], num_hash_slots: Option<usize>) -> bool {
    let num_hash_slots = num_hash_slots.unwrap_or_else(|| analyze_hash_codes(hash_codes.iter().copied()).num_hash_slots);
    let mut used = BitVec::with_capacity(num_hash_slots);
    hash_codes.iter().any(|hash_code| {
        #[expect(clippy::cast_possible_truncation, reason = "Truncation ok on 32 bit systems")]
        let slot = (hash_code & (num_hash_slots as u64 - 1)) as usize;
        let collides = used.get(slot);
        used.set(slot);
        collides
    })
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
        assert_eq!(find_perfect_hash(4, 7, Effort::COMPILE_TIME, hash), Some(found(good_seed, 16)));
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn keeps_the_smallest_perfect_table() {
        // needs 64 slots to be perfect, which is as large as it gets for 4 keys
        assert_eq!(
            find_perfect_hash(4, 7, Effort::COMPILE_TIME, |_, i| (i as u64) << 4),
            Some(found(7, 64))
        );

        // needs 256 slots to be perfect, which is as large as it gets for 13 keys
        assert_eq!(
            find_perfect_hash(13, 7, Effort::COMPILE_TIME, |_, i| if i == 12 { 128 } else { i as u64 }),
            Some(found(7, 256))
        );

        // would need tables that are too large
        assert_eq!(find_perfect_hash(4, 7, Effort::COMPILE_TIME, |_, i| (i as u64) << 5), None);
        assert_eq!(
            find_perfect_hash(25, 7, Effort::COMPILE_TIME, |_, i| if i == 24 { 256 } else { i as u64 }),
            None
        );
    }

    #[test]
    fn limits_the_number_of_keys() {
        assert_eq!(find_perfect_hash(0, 7, Effort::COMPILE_TIME, |_, i| i as u64), None);
        assert_eq!(find_perfect_hash(1, 7, Effort::COMPILE_TIME, |_, i| i as u64), Some(found(7, 4)));
        assert_eq!(
            find_perfect_hash(256, 7, Effort::COMPILE_TIME, |_, i| i as u64),
            Some(found(7, 1024))
        );
        assert_eq!(find_perfect_hash(257, 7, Effort::COMPILE_TIME, |_, i| i as u64), None);
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn gives_up_eventually() {
        let calls = Cell::new(0);
        let result = find_perfect_hash(4, 7, Effort::COMPILE_TIME, |_, i| {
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
        let result = find_perfect_hash(4, 7, Effort::COMPILE_TIME, |_, i| {
            calls.set(calls.get() + 1);
            i as u64
        });

        // 64, 32, and 16 slots
        assert_eq!(result, Some(found(7, 16)));
        assert_eq!(calls.get(), 4 * 3);
    }

    #[test]
    fn makes_less_of_an_effort_at_runtime() {
        let calls = Cell::new(0);
        let result = find_perfect_hash(4, 7, Effort::RUNTIME, |_, _| {
            calls.set(calls.get() + 1);
            0
        });

        assert_eq!(result, None);
        assert_eq!(calls.get(), 1 << 13);

        assert_eq!(find_perfect_hash(4, 7, Effort::RUNTIME, |_, i| i as u64), Some(found(7, 32)));
    }

    #[cfg(any(feature = "emit", feature = "macros"))]
    #[test]
    fn notices_collisions() {
        assert!(!has_collisions(&[], Some(4)));
        assert!(!has_collisions(&[0, 1, 2, 7], Some(4)));
        assert!(has_collisions(&[0, 1, 2, 4], Some(4)));
        assert!(!has_collisions(&[0, 1, 2, 4], Some(8)));

        // finds a suitable size by itself
        assert!(!has_collisions(&[0, 1, 2, 4], None));
        assert!(has_collisions(&[1, 1, 2, 3], None));
    }
}
