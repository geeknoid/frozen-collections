//! Implementation of scalar key analyzer.

use crate::traits::Scalar;
#[cfg(any(feature = "emit", feature = "macros", test))]
use crate::utils::BitVec;

/// How to treat integer keys for the best performance.
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum ScalarKeyAnalysisResult {
    /// No special optimization possible.
    General,

    /// All keys are in a continuous range.
    DenseRange,

    /// All keys are in a sparse range.
    SparseRange,
}

/// Look for well-known patterns we can optimize for with integer keys.
///
/// The keys must be supplied in their `Ord` order. The dense and sparse layouts depend on this being the same as the
/// order of the keys' indices, which custom scalars don't guarantee, so anything else is reported as [`General`](ScalarKeyAnalysisResult::General).
pub(crate) fn analyze_scalar_keys(keys: impl Iterator<Item: Scalar>) -> ScalarKeyAnalysisResult {
    const MAX_SPARSE_MULTIPLIER: usize = 10;
    const ALWAYS_SPARSE_THRESHOLD: usize = 128;

    let mut indices = keys.map(|key| key.index());
    let Some(min) = indices.next() else {
        return ScalarKeyAnalysisResult::General;
    };

    let mut max = min;
    let mut count = 1;
    for index in indices {
        if index <= max {
            return ScalarKeyAnalysisResult::General;
        }

        max = index;
        count += 1;
    }

    let Some(needed_count) = (max - min).checked_add(1) else {
        // range spans the full usize space, too large for dense/sparse
        return ScalarKeyAnalysisResult::General;
    };

    if needed_count == count {
        ScalarKeyAnalysisResult::DenseRange
    } else if needed_count <= ALWAYS_SPARSE_THRESHOLD || needed_count < count.saturating_mul(MAX_SPARSE_MULTIPLIER) {
        ScalarKeyAnalysisResult::SparseRange
    } else {
        ScalarKeyAnalysisResult::General
    }
}

/// Searches for a deterministic `(multiplier, shift)` pair for compile-time scalar hashing
/// when raw [`ScalarHasher`](crate::hashers::ScalarHasher) suffers collisions.
///
/// For small-to-medium sets (`<= 64` keys), searches for a 0-collision perfect hash in a tight
/// power-of-two table strictly smaller than what `ScalarHasher` would require. For larger
/// structured/aligned key sets where `ScalarHasher` has >50% collisions, finds a multiplier
/// that spreads entropy into the low bits.
#[cfg(any(feature = "emit", feature = "macros", test))]
pub(crate) fn find_scalar_magic(keys: &[usize]) -> Option<(u64, u32)> {
    const MAX_PERFECT_KEYS: usize = 64;
    const TRIALS_1X: usize = 512;
    const TRIALS_2X: usize = 1024;
    const TRIALS_4X: usize = 1024;
    const LARGE_TRIALS: usize = 16;

    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "empty keys have min_slots == 1 and 0 collisions, so scalar_collisions_at(min_slots) == 0 still returns None")]
    if keys.is_empty() {
        return None;
    }

    let min_slots = keys.len().next_power_of_two();
    let scalar_collisions_at = |num_slots: usize| -> usize {
        let mask = num_slots - 1;
        let mut used = BitVec::with_capacity(num_slots);
        let mut collisions = 0;
        for &k in keys {
            let slot = k & mask;
            if used.get(slot) {
                collisions += 1;
            } else {
                used.set(slot);
            }
        }
        collisions
    };

    if scalar_collisions_at(min_slots) == 0 {
        return None;
    }

    let mut state: u64 = 0x517C_C1B7_2722_0A95;
    let mut next_odd_mul = || -> u64 {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) | 1
    };

    if keys.len() <= MAX_PERFECT_KEYS {
        let scalar_perfect_slots = [min_slots * 2, min_slots * 4].into_iter().find(|&s| scalar_collisions_at(s) == 0);

        let candidates = [(min_slots, TRIALS_1X), (min_slots * 2, TRIALS_2X), (min_slots * 4, TRIALS_4X)];
        for (num_slots, trials) in candidates {
            if scalar_perfect_slots.is_some_and(|s| s <= num_slots) {
                return None;
            }

            let shift = 64 - num_slots.trailing_zeros();
            let mut used = [
                // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "used.fill(0) overwrites every element before it is read")]
                0u64;
                4
            ];

            for _ in 0..trials {
                let mul = next_odd_mul();
                used.fill(0);
                let mut ok = true;
                for &k in keys {
                    #[expect(clippy::cast_possible_truncation, reason = "Shifted hash is < num_slots <= 256")]
                    let slot = ((k as u64).wrapping_mul(mul) >> shift) as usize;
                    let word = slot >> 6;
                    let bit = 1u64 << (slot & 63);
                    if (used[word] & bit) != 0 {
                        // #[gamma::skip(assign_value.default, tag = "equivalent", reason = "bool::default() is false")]
                        ok = false;
                        // #[gamma::skip(loop.break_to_continue, tag = "equivalent", reason = "ok stays false for the rest of the loop and used is overwritten on the next trial")]
                        // #[gamma::skip(loop.delete_break, tag = "equivalent", reason = "ok stays false for the rest of the loop and used is overwritten on the next trial")]
                        break;
                    }
                    used[word] |= bit;
                }
                if ok {
                    return Some((mul, shift));
                }
            }
        }
    }

    let baseline_collisions = scalar_collisions_at(min_slots);
    if baseline_collisions > keys.len() / 2 {
        let mask = min_slots - 1;
        let shift = 32u32;
        let mut used = BitVec::with_capacity(min_slots);
        let mut best_mul = 0u64;
        let mut best_collisions = baseline_collisions;

        for _ in 0..LARGE_TRIALS {
            let mul = next_odd_mul();
            used.clear_all();
            let mut collisions = 0;
            for &k in keys {
                #[expect(clippy::cast_possible_truncation, reason = "Masked to min_slots - 1 which fits in usize")]
                let slot = (((k as u64).wrapping_mul(mul) >> shift) as usize) & mask;
                if used.get(slot) {
                    collisions += 1;
                    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "early-break optimization: collisions only increases so collisions < best_collisions remains false")]
                    // #[gamma::skip(relational.ge_to_gt, tag = "equivalent", reason = "early-break optimization: collisions only increases so collisions < best_collisions remains false")]
                    if collisions >= best_collisions {
                        // #[gamma::skip(loop.break_to_continue, tag = "equivalent", reason = "early-break optimization: collisions only increases so collisions < best_collisions remains false")]
                        // #[gamma::skip(loop.delete_break, tag = "equivalent", reason = "early-break optimization: collisions only increases so collisions < best_collisions remains false")]
                        break;
                    }
                } else {
                    used.set(slot);
                }
            }
            if collisions < best_collisions {
                best_collisions = collisions;
                best_mul = mul;
            }
        }

        if best_mul != 0 {
            return Some((best_mul, shift));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn test_analyze_scalar_keys_empty() {
        let keys = Vec::<i32>::new().into_iter();
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_dense_range() {
        let keys = 1..=5;
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::DenseRange);
    }

    #[test]
    fn test_analyze_scalar_keys_sparse_range() {
        let keys = vec![1, 3, 5, 7, 128].into_iter();
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::SparseRange);
    }

    #[test]
    fn test_analyze_scalar_keys_general() {
        let keys = vec![1, 2, 4, 8, 129].into_iter();
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_indices_not_ascending() {
        assert_eq!(analyze_scalar_keys([0, 2, 1, 3].into_iter()), ScalarKeyAnalysisResult::General);
        assert_eq!(analyze_scalar_keys([3, 2, 1, 0].into_iter()), ScalarKeyAnalysisResult::General);
        assert_eq!(analyze_scalar_keys([0, 0, 1].into_iter()), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_full_usize_range() {
        let keys = vec![0usize, usize::MAX].into_iter();
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_sparse_multiplier_boundary() {
        // count = 20, count * MAX_SPARSE_MULTIPLIER = 200 (> ALWAYS_SPARSE_THRESHOLD = 128)
        // needed_count = 199 < 200
        assert_eq!(analyze_scalar_keys((0..19).chain([198])), ScalarKeyAnalysisResult::SparseRange);

        // needed_count = 200 == 200
        assert_eq!(analyze_scalar_keys((0..19).chain([199])), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn find_scalar_magic_powers_of_two_is_collision_free() {
        let keys: Vec<usize> = (0..16).map(|i| 1usize << i).collect();
        let (mul, shift) = find_scalar_magic(&keys).expect("powers of two should find a perfect magic multiplier");
        let slots = 1usize << (64 - shift);
        assert!(slots <= 32, "expected compact table <= 32 slots, got {slots}");

        let mut seen = alloc::vec![false; slots];
        for &k in &keys {
            #[expect(clippy::cast_possible_truncation, reason = "Shifted hash is < slots <= 32")]
            let slot = ((k as u64).wrapping_mul(mul) >> shift) as usize;
            assert!(!seen[slot], "collision at slot {slot}");
            seen[slot] = true;
        }
    }

    #[test]
    fn find_scalar_magic_skips_already_perfect_scalar_hasher() {
        let keys: Vec<usize> = (0..16).collect();
        assert_eq!(find_scalar_magic(&keys), None);
        assert_eq!(find_scalar_magic(&[]), None);
    }

    #[test]
    fn find_scalar_magic_large_aligned_keys_reduces_collisions() {
        let keys: Vec<usize> = (0..100).map(|i| i * 64).collect();
        let (mul, shift) = find_scalar_magic(&keys).expect("aligned keys should find a spreading multiplier");
        let mask = keys.len().next_power_of_two() - 1;

        let mut used = BitVec::with_capacity(mask + 1);
        let mut collisions = 0;
        for &k in &keys {
            #[expect(clippy::cast_possible_truncation, reason = "Masked to mask which fits in usize")]
            let slot = (((k as u64).wrapping_mul(mul) >> shift) as usize) & mask;
            collisions += usize::from(used.get(slot));
            used.set(slot);
        }
        // Raw ScalarHasher has 98 collisions on 100 multiples of 64; magic multiplier should cut this dramatically.
        assert!(collisions < 50, "expected < 50 collisions, got {collisions}");
    }

    #[test]
    fn find_scalar_magic_early_returns_and_unimprovable_cases() {
        // 64 keys distinct mod 128 (0..40 and 64..88) that collide mod 64:
        // ScalarHasher is collision-free at 128 slots; magic search cannot pack 64 keys into 64 slots -> None.
        let keys_64: Vec<usize> = (0..40).chain(64..88).collect();
        assert_eq!(find_scalar_magic(&keys_64), None);

        // 100 identical keys: baseline_collisions = 99 > 50, no multiplier can reduce collisions -> None.
        let identical = vec![0usize; 100];
        assert_eq!(find_scalar_magic(&identical), None);
    }

    #[test]
    fn find_scalar_magic_perfect_tiers_and_boundaries() {
        // 5 keys with scalar_perfect_slots == Some(16) that pack into 8 slots (1x), including key 0.
        let keys_1x = [0, 1, 2, 8, 9];
        assert_eq!(find_scalar_magic(&keys_1x), Some((3_888_144_303_861_332_267, 61)));

        // 16 quadratic keys: exhaust all 512 trials at 1x (16 slots) and succeed at 2x (32 slots, shift = 59).
        let keys_2x: Vec<usize> = (0..16).map(|i| i * i * 16).collect();
        assert_eq!(find_scalar_magic(&keys_2x), Some((12_756_547_947_530_189_997, 59)));

        // 58 quadratic keys: fail 1x (64) and 2x (128), succeed at 4x (256 slots, shift = 56), exercising all 4 bitset words.
        let keys_4x: Vec<usize> = (0..58).map(|i| i * i * 256).collect();
        assert_eq!(find_scalar_magic(&keys_4x), Some((13_450_963_307_077_432_907, 56)));

        // 58 keys distinct mod 256 (scalar_perfect_slots == Some(256)) that fail 1x (64) and 2x (128)
        // and would succeed at 4x (256) if scalar_perfect_slots did not abort at 256 -> None.
        let keys_sps_4x: Vec<usize> = (0..38)
            .chain(64..74)
            .chain(128..138)
            .enumerate()
            .map(|(i, v)| v + i * i * 512)
            .collect();
        assert_eq!(find_scalar_magic(&keys_sps_4x), None);

        // Exact MAX_PERFECT_KEYS (64) boundary: succeeds in the perfect-hash path (shift = 58, not large-path shift = 32).
        let keys_max_perfect: Vec<usize> = (0..64).map(|i| i * 256).collect();
        assert_eq!(find_scalar_magic(&keys_max_perfect), Some((16_258_135_875_160_890_481, 58)));

        // Exact 0..trials boundary: fails 1x (512 trials) and hits on step 512 (2x trial 0); 0..=trials misses step 512.
        let keys_step_512: Vec<usize> = (0..12).map(|i| (i * i + 784 * i) * 16).collect();
        assert_eq!(find_scalar_magic(&keys_step_512), Some((7_793_154_085_927_593_639, 59)));

        // Fails 1x (512 trials); step 511 would hit in 2x under 1..trials, so result must not be step 511's multiplier.
        let keys_step_511: Vec<usize> = (0..12).map(|i| (i * i + 17 * i) * 16).collect();
        let res_511 = find_scalar_magic(&keys_step_511);
        assert!(res_511.is_some());
        assert_ne!(res_511, Some((4_888_897_584_577_927_653, 59)));
    }

    #[test]
    fn find_scalar_magic_large_path_boundaries_and_trials() {
        // 100 keys with baseline_collisions == 50 == keys.len() / 2 -> does not enter large path -> None.
        let keys_at_half: Vec<usize> = (0..50).chain((0..50).map(|i| i + 128)).collect();
        assert_eq!(find_scalar_magic(&keys_at_half), None);

        // 100 keys with baseline_collisions = 99 where best achievable is 98 (baseline - 1).
        let mut keys_min_improve = vec![0usize; 99];
        keys_min_improve.push(128);
        assert_eq!(find_scalar_magic(&keys_min_improve), Some((3_888_144_303_861_332_267, 32)));

        // 100 aligned keys: exact deterministic multiplier and shift = 32.
        let keys_aligned: Vec<usize> = (0..100).map(|i| i * 64).collect();
        assert_eq!(find_scalar_magic(&keys_aligned), Some((3_888_144_303_861_332_267, 32)));

        // 100 keys where trial 15 (the 16th and final trial) wins -> requires all LARGE_TRIALS (16) iterations and used.clear_all().
        let keys_trial_15: Vec<usize> = (0..100).map(|i| (i * i + 192 * i) * 64).collect();
        assert_eq!(find_scalar_magic(&keys_trial_15), Some((3_180_999_479_775_249_773, 32)));

        // 100 keys where trial 4 wins within 16 trials, while a 17th trial would beat it -> exact LARGE_TRIALS upper bound and best_collisions update.
        let keys_trial_16_bound: Vec<usize> = (0..100).map(|i| (i * i * i + 14 * i) * 64).collect();
        assert_eq!(find_scalar_magic(&keys_trial_16_bound), Some((18_426_685_049_408_942_261, 32)));
    }
}
