//! Implementation of hash code analyzer.

use crate::utils::BitVec;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// How to treat a batch of hash codes for the best performance.
pub(crate) struct HashCodeAnalysisResult {
    /// The recommended hash table size. This is not necessarily optimal, but it's good enough.
    pub(crate) num_hash_slots: usize,

    /// The number of collisions when using the recommended table size.
    #[cfg(test)]
    pub(crate) num_hash_collisions: usize,
}

// thresholds to categorize input sizes
const MEDIUM_INPUT_SIZE_THRESHOLD: usize = 128;
const LARGE_INPUT_SIZE_THRESHOLD: usize = 1000;

/// What is a satisfactory rate of hash collisions?
const ACCEPTABLE_COLLISION_PERCENTAGE: usize = 5;

/// Returns the table size that [`analyze_hash_codes`] picks for hash codes which are as good as random.
///
/// Random hash codes have too many collisions in a table of any size that we consider, so the smallest one always wins,
/// and there's no need to try them. Returns `None` for few enough keys that trying is worthwhile.
pub(crate) const fn num_slots_for_random_hash_codes(num_hash_codes: usize) -> Option<usize> {
    if num_hash_codes < MEDIUM_INPUT_SIZE_THRESHOLD {
        None
    } else {
        Some((num_hash_codes - num_hash_codes * ACCEPTABLE_COLLISION_PERCENTAGE / 100).next_power_of_two())
    }
}

/// Look for an "optimal" hash table size for a given set of hash codes.
pub(crate) fn analyze_hash_codes(hash_codes: impl Iterator<Item = u64>) -> HashCodeAnalysisResult {
    // By how much do we shrink the acceptable # collisions per iteration?
    const ACCEPTABLE_COLLISION_PERCENTAGE_OF_REDUCTION: usize = 20;

    // the amount by which the table can be larger than the input
    const MAX_SMALL_INPUT_MULTIPLIER: usize = 10;
    const MAX_MEDIUM_INPUT_MULTIPLIER: usize = 7;
    const MAX_LARGE_INPUT_MULTIPLIER: usize = 3;

    let hash_codes: Vec<u64> = hash_codes.collect();
    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "For empty hash_codes, min_size = max_size = 1, best_num_slots = best_num_collisions = 0, and the single iteration leaves them unchanged")]
    if hash_codes.is_empty() {
        return HashCodeAnalysisResult {
            num_hash_slots: 0,
            #[cfg(test)]
            num_hash_collisions: 0,
        };
    }

    let mut acceptable_collisions = if hash_codes.len() < MEDIUM_INPUT_SIZE_THRESHOLD {
        // for small enough inputs, we try for perfection
        0
    } else {
        hash_codes.len() * ACCEPTABLE_COLLISION_PERCENTAGE / 100
    };

    // the minimum table size we can tolerate, given the acceptable collision rate
    let min_size = (hash_codes.len() - acceptable_collisions).next_power_of_two();

    // the maximum table size we consider, given a scaled growth factor for different input sizes
    let max_size = if hash_codes.len() < MEDIUM_INPUT_SIZE_THRESHOLD {
        hash_codes.len().saturating_mul(MAX_SMALL_INPUT_MULTIPLIER)
    } else if hash_codes.len() < LARGE_INPUT_SIZE_THRESHOLD {
        hash_codes.len().saturating_mul(MAX_MEDIUM_INPUT_MULTIPLIER)
    } else {
        hash_codes.len().saturating_mul(MAX_LARGE_INPUT_MULTIPLIER)
    };

    let max_size = max_size.next_power_of_two();

    let mut use_table = BitVec::with_capacity(max_size);

    let mut best_num_slots = 0;
    let mut best_num_collisions = hash_codes.len();

    let mut num_slots = min_size;
    while num_slots <= max_size {
        use_table.clear_all();
        let mut num_collisions = 0;

        for code in &hash_codes {
            #[expect(clippy::cast_possible_truncation, reason = "Truncation ok on 32-bit systems")]
            let slot = (code & ((num_slots as u64) - 1)) as usize;

            if use_table.get(slot) {
                num_collisions += 1;
                // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "num_collisions is monotonically non-decreasing, so breaking early when >= best_num_collisions yields the same best result")]
                // #[gamma::skip(relational.ge_to_gt, tag = "equivalent", reason = "num_collisions is monotonically non-decreasing, so breaking at > instead of >= yields the same best result")]
                if num_collisions >= best_num_collisions {
                    // #[gamma::skip(loop.break_to_continue, tag = "equivalent", reason = "Early exit optimization; finishing the loop cannot decrease num_collisions below best_num_collisions")]
                    // #[gamma::skip(loop.delete_break, tag = "equivalent", reason = "Early exit optimization; finishing the loop cannot decrease num_collisions below best_num_collisions")]
                    break;
                }
            } else {
                use_table.set(slot);
            }
        }

        if best_num_slots == 0 || num_collisions <= acceptable_collisions {
            best_num_collisions = num_collisions;
            best_num_slots = num_slots;
        }

        if num_collisions <= acceptable_collisions {
            // we have a winner!
            // #[gamma::skip(loop.break_to_continue, tag = "timeout", reason = "Replacing break with continue skips advancing num_slots, causing an infinite loop")]
            break;
        }

        // The larger the table, the fewer collisions we tolerate. The idea
        // here is to reduce the risk of a table getting very big and still
        // having a relatively high count of collisions.
        acceptable_collisions = acceptable_collisions * ACCEPTABLE_COLLISION_PERCENTAGE_OF_REDUCTION / 100;

        // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "Removing the slot count update prevents num_slots from advancing, causing an infinite loop")]
        // #[gamma::skip(arith.add_to_mul, tag = "timeout", reason = "(num_slots * 1).next_power_of_two() equals num_slots, causing an infinite loop")]
        // #[gamma::skip(arith.add_to_sub, tag = "timeout", reason = "(num_slots - 1).next_power_of_two() equals num_slots for num_slots >= 2, causing an infinite loop")]
        // #[gamma::skip(literal.int_decrement, tag = "timeout", reason = "(num_slots + 0).next_power_of_two() equals num_slots, causing an infinite loop")]
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "num_slots is a power of two >= 2 whenever this line is reached, so (num_slots + 2).next_power_of_two() == (num_slots + 1).next_power_of_two()")]
        num_slots = (num_slots + 1).next_power_of_two();
    }

    HashCodeAnalysisResult {
        num_hash_slots: best_num_slots,
        #[cfg(test)]
        num_hash_collisions: best_num_collisions,
    }
}

#[cfg(test)]
mod tests {
    use rand::RngExt;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    struct AnalysisTestCase {
        num_hash_codes: usize,
        randomize_hash_codes: bool,
        expected_num_hash_slots: usize,
        expected_num_hash_collisions: usize,
    }

    #[test]
    fn analyze_hash_codes_test() {
        const ANALYSIS_TEST_CASES: [AnalysisTestCase; 5] = [
            AnalysisTestCase {
                num_hash_codes: 0,
                randomize_hash_codes: true,
                expected_num_hash_slots: 0,
                expected_num_hash_collisions: 0,
            },
            AnalysisTestCase {
                num_hash_codes: 2,
                randomize_hash_codes: true,
                expected_num_hash_slots: 2,
                expected_num_hash_collisions: 0,
            },
            AnalysisTestCase {
                num_hash_codes: 200,
                randomize_hash_codes: false,
                expected_num_hash_slots: 2048,
                expected_num_hash_collisions: 0,
            },
            AnalysisTestCase {
                num_hash_codes: 1000,
                randomize_hash_codes: true,
                expected_num_hash_slots: 1024,
                expected_num_hash_collisions: 349,
            },
            AnalysisTestCase {
                num_hash_codes: 2000,
                randomize_hash_codes: false,
                expected_num_hash_slots: 2048,
                expected_num_hash_collisions: 0,
            },
        ];

        for case in &ANALYSIS_TEST_CASES {
            let mut rng = StdRng::seed_from_u64(42);
            let mut hash_codes = Vec::with_capacity(case.num_hash_codes);

            if case.randomize_hash_codes {
                for _ in 0..case.num_hash_codes {
                    hash_codes.push(rng.random());
                }
            } else if case.num_hash_codes == 200 {
                // Stride by 8 so slots collide up to 1024 and become collision-free at 2048,
                // exercising the medium-tier growth multiplier (128..1000).
                for count in 0..case.num_hash_codes {
                    hash_codes.push((count as u64) * 8);
                }
            } else {
                for count in 0..case.num_hash_codes {
                    hash_codes.push(count as u64);
                }
            }

            let result = analyze_hash_codes(hash_codes.iter().copied());

            assert_eq!(result.num_hash_slots, case.expected_num_hash_slots);
            assert_eq!(result.num_hash_collisions, case.expected_num_hash_collisions);
        }
    }

    fn codes_with_collisions_at(len: usize, collisions: usize, stride: u64) -> Vec<u64> {
        let mut codes: Vec<u64> = (0..(len - collisions) as u64).collect();
        for i in 0..collisions as u64 {
            codes.push(stride + i);
        }
        codes
    }

    #[test]
    fn acceptable_collisions_threshold_and_formula() {
        // len = 127 (< 128): acceptable_collisions = 0, so 1 collision at 128 grows to 256
        let r = analyze_hash_codes(codes_with_collisions_at(127, 1, 128).into_iter());
        assert_eq!(r.num_hash_slots, 256);
        assert_eq!(r.num_hash_collisions, 0);

        // len = 128 (== 128): acceptable_collisions = 6, so 6 collisions at 128 stops immediately
        let r = analyze_hash_codes(codes_with_collisions_at(128, 6, 128).into_iter());
        assert_eq!(r.num_hash_slots, 128);
        assert_eq!(r.num_hash_collisions, 6);

        // len = 200: acceptable_collisions = 200 * 5 / 100 = 10 (differs from % 100, + 5, / 5, / 101)
        let r = analyze_hash_codes(codes_with_collisions_at(200, 10, 256).into_iter());
        assert_eq!(r.num_hash_slots, 256);
        assert_eq!(r.num_hash_collisions, 10);

        // len = 198: acceptable_collisions = 198 * 5 / 100 = 9 (whereas / 99 gives 10)
        let r = analyze_hash_codes(codes_with_collisions_at(198, 10, 256).into_iter());
        assert_eq!(r.num_hash_slots, 512);
        assert_eq!(r.num_hash_collisions, 0);
    }

    #[test]
    fn max_size_tier_multipliers_and_boundaries() {
        // Small tier (< 128, multiplier 10):
        // len = 110: 110*10=1100 -> 2048, whereas *9=990 -> 1024 and *7=770 -> 1024
        let r = analyze_hash_codes(codes_with_collisions_at(110, 1, 1024).into_iter());
        assert_eq!(r.num_hash_slots, 2048);
        assert_eq!(r.num_hash_collisions, 0);

        // len = 100: 100*10=1000 -> 1024, whereas *11=1100 -> 2048
        let r = analyze_hash_codes(codes_with_collisions_at(100, 1, 1024).into_iter());
        assert_eq!(r.num_hash_slots, 128);
        assert_eq!(r.num_hash_collisions, 1);

        // Boundary len = 128 (medium tier, multiplier 7): 128*7=896 -> 1024, whereas *10=1280 -> 2048
        let r = analyze_hash_codes(codes_with_collisions_at(128, 10, 1024).into_iter());
        assert_eq!(r.num_hash_slots, 128);
        assert_eq!(r.num_hash_collisions, 10);

        // Medium tier (128..1000, multiplier 7):
        // len = 160: 160*7=1120 -> 2048, whereas *6=960 -> 1024
        let r = analyze_hash_codes(codes_with_collisions_at(160, 10, 1024).into_iter());
        assert_eq!(r.num_hash_slots, 2048);
        assert_eq!(r.num_hash_collisions, 0);

        // len = 140: 140*7=980 -> 1024, whereas *8=1120 -> 2048
        let r = analyze_hash_codes(codes_with_collisions_at(140, 10, 1024).into_iter());
        assert_eq!(r.num_hash_slots, 256);
        assert_eq!(r.num_hash_collisions, 10);

        // Boundary len = 1000 (large tier, multiplier 3): 1000*3=3000 -> 4096, whereas *7=7000 -> 8192
        let r = analyze_hash_codes(codes_with_collisions_at(1000, 60, 4096).into_iter());
        assert_eq!(r.num_hash_slots, 1024);
        assert_eq!(r.num_hash_collisions, 60);

        // Large tier (>= 1000, multiplier 3):
        // len = 1500: 1500*3=4500 -> 8192, whereas *2=3000 -> 4096
        let r = analyze_hash_codes(codes_with_collisions_at(1500, 100, 4096).into_iter());
        assert_eq!(r.num_hash_slots, 8192);
        assert_eq!(r.num_hash_collisions, 0);

        // len = 1200: 1200*3=3600 -> 4096, whereas *4=4800 -> 8192
        let r = analyze_hash_codes(codes_with_collisions_at(1200, 100, 4096).into_iter());
        assert_eq!(r.num_hash_slots, 2048);
        assert_eq!(r.num_hash_collisions, 100);
    }

    #[test]
    fn acceptable_collisions_reduction_per_iteration() {
        // Build `len` codes with 120 collisions at 2048, 20 collisions at 4096, and 0 at 8192.
        let make_codes = |len: usize| {
            let mut codes: Vec<u64> = (0..(len - 120) as u64).collect();
            for i in 0..100u64 {
                codes.push(2048 + i);
            }
            for i in 0..20u64 {
                codes.push(4096 + i);
            }
            codes
        };

        // len = 2000: initial acceptable = 100; after 2048 fails (120 > 100), reduced to 100 * 20 / 100 = 20.
        // At 4096, 20 <= 20 succeeds (differs from % 100, + 20, / 20, / 101).
        let r = analyze_hash_codes(make_codes(2000).into_iter());
        assert_eq!(r.num_hash_slots, 4096);
        assert_eq!(r.num_hash_collisions, 20);

        // len = 1980: initial acceptable = 99; reduced to 99 * 20 / 100 = 19 (whereas / 99 gives 20, no-op gives 99).
        // At 4096, 20 > 19 fails, so it grows to 8192 with 0 collisions.
        let r = analyze_hash_codes(make_codes(1980).into_iter());
        assert_eq!(r.num_hash_slots, 8192);
        assert_eq!(r.num_hash_collisions, 0);
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn random_hash_codes_get_the_same_size_without_a_search() {
        assert_eq!(num_slots_for_random_hash_codes(127), None);

        let mut state = 1_u64;
        for num in [128, 134, 135, 269, 270, 999, 1000, 1077, 1078, 5000, 20_000] {
            let hash_codes: Vec<u64> = (0..num)
                .map(|_| {
                    state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(1);
                    state >> 20
                })
                .collect();
            let expected = analyze_hash_codes(hash_codes.into_iter()).num_hash_slots;
            assert_eq!(num_slots_for_random_hash_codes(num), Some(expected), "{num} hash codes");
        }
    }
}
