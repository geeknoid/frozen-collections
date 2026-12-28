//! Selection of the best way to hash a fixed set of strings.

use crate::analyzers::{
    Effort, MAX_PERFECT_HASH_KEYS, PerfectHash, SliceKeyAnalysisResult, analyze_slice_keys, find_byte_positions, find_byte_positions_with,
    find_perfect_hash, find_unique_subslices, has_collisions,
};
use crate::hash_tables::{HashTable, InlineLayout, MAX_INLINE_LAYOUT_KEYS, find_inline_layout};
use crate::hashers::{CaseInsensitiveState, StableState, hash_byte_slice};
use crate::traits::{Hasher, LargeCollection};
use crate::utils::{DeduppedVec, byte_at};

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};

/// Where to start looking for seeds, such that the same keys always produce the same code.
pub(super) const SEED: u64 = 0x_dead_beef;

/// Whether upper and lower case letters are the same.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LetterCase {
    Sensitive,

    /// ASCII letters are hashed as if they were lowercase.
    InsensitiveAscii,
}

impl LetterCase {
    /// Hashes part of a key the way generated code does.
    fn hash(self, seed: u64, bytes: &[u8]) -> u64 {
        match self {
            Self::Sensitive => hash_byte_slice(&StableState::with_seed(seed), bytes),
            Self::InsensitiveAscii => hash_byte_slice(&CaseInsensitiveState::with_seed(seed), bytes),
        }
    }
}

/// How to hash a fixed set of string keys.
pub(super) struct StringHashPlan {
    pub(super) analysis: SliceKeyAnalysisResult,

    /// The byte positions to hash along with the multiplier to use, when the analysis result is `General`.
    pub(super) positions: Option<([usize; 4], usize, u64)>,

    pub(super) seed: u64,

    letter_case: LetterCase,

    /// The number of hash slots which avoids all collisions, if there is one.
    pub(super) num_hash_slots: Option<usize>,

    /// The layout of a perfect hash table, if a regular one has collisions.
    pub(super) layout: Option<InlineLayout>,
}

impl StringHashPlan {
    /// Finds out how to hash the given keys.
    ///
    /// These must be lowercase if the case of letters doesn't matter.
    pub(super) fn new(keys: &[&[u8]], seed: u64, letter_case: LetterCase) -> Self {
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        let bh = StableState::with_seed(seed);
        let analysis = analyze_slice_keys(keys.iter().copied(), &bh);

        // #[gamma::skip(logical.and_remove_right, tag = "equivalent", reason = "find_perfect_hash checks the number of keys as well, this just avoids needless work")]
        if analysis != SliceKeyAnalysisResult::Length
            && keys.len() <= MAX_PERFECT_HASH_KEYS
            && let Some(plan) = Self::find_perfect(keys, seed, letter_case)
        {
            return plan;
        }

        let mut plan = Self {
            analysis,
            // #[gamma::skip(option.none_to_some, tag = "equivalent", reason = "positions are replaced below when the analysis result is General, and ignored otherwise")]
            positions: None,
            seed,
            letter_case,
            num_hash_slots: None,
            layout: None,
        };

        if plan.analysis == SliceKeyAnalysisResult::General {
            plan.positions = find_byte_positions(keys);

            if plan.positions.is_none()
                && let Some(perfect) = find_perfect_hash(keys.len(), seed, Effort::COMPILE_TIME, |seed, i| letter_case.hash(seed, keys[i]))
            {
                // we need to hash whole keys, but at least there won't be any collisions
                plan.seed = perfect.seed;
                plan.num_hash_slots = Some(perfect.num_hash_slots);
            }
        }

        // #[gamma::skip(logical.and_remove_left, tag = "equivalent", reason = "find_inline_layout checks the number of keys as well, this just avoids needless work")]
        if keys.len() <= MAX_INLINE_LAYOUT_KEYS
            && has_collisions(&plan.hash_codes(keys), plan.num_hash_slots)
            && let Some(plan) = Self::find_perfect_layout(keys, seed, letter_case)
        {
            return plan;
        }

        // This only happens for a lot of keys, or for very unusual ones. Hashing whole keys is slower, but not nearly as slow
        // as looking through many keys which have the same hash code.
        if has_clumps(plan.hash_codes(keys)) {
            plan = Self {
                analysis: SliceKeyAnalysisResult::General,
                positions: None,
                seed,
                letter_case,
                num_hash_slots: None,
                layout: None,
            };
        }

        plan
    }

    fn hash_codes(&self, keys: &[&[u8]]) -> Vec<u64> {
        keys.iter().map(|key| self.hash(key)).collect()
    }

    /// Hashes a key the way generated code does.
    pub(super) fn hash(&self, key: &[u8]) -> u64 {
        Self::hash_with(&self.analysis, self.positions, self.seed, self.letter_case, key)
    }

    fn hash_with(
        analysis: &SliceKeyAnalysisResult,
        positions: Option<([usize; 4], usize, u64)>,
        seed: u64,
        letter_case: LetterCase,
        key: &[u8],
    ) -> u64 {
        match analysis {
            SliceKeyAnalysisResult::LeftHandSubslice(range) => letter_case.hash(seed, &key[range.clone()]),
            SliceKeyAnalysisResult::RightHandSubslice(range) => {
                letter_case.hash(seed, &key[key.len() - range.end..key.len() - range.start])
            }
            SliceKeyAnalysisResult::Length => key.len() as u64,
            SliceKeyAnalysisResult::General => match positions {
                Some((positions, count, mul)) => hash_byte_positions(key, &positions[..count], mul),
                None => letter_case.hash(seed, key),
            },
        }
    }

    /// Looks for the cheapest way to hash the keys which tells all of them apart, and lays out a perfect hash table.
    fn find_perfect_layout(keys: &[&[u8]], seed: u64, letter_case: LetterCase) -> Option<Self> {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        let analysis = find_unique_subslices(keys, &StableState::with_seed(seed));

        // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "positions are ignored for other kinds of analysis results, so this only saves time")]
        let positions = if analysis == SliceKeyAnalysisResult::General {
            find_byte_positions_with(keys, 0)
        } else {
            None
        };

        let with_multiplier = |seed| positions.map(|(positions, count)| (positions, count, seed | 1));
        let hash = |seed, i: usize| Self::hash_with(&analysis, with_multiplier(seed), seed, letter_case, keys[i]);
        let layout = find_inline_layout(keys.len(), seed, hash)?;

        Some(Self {
            positions: with_multiplier(layout.seed),
            analysis,
            seed: layout.seed,
            letter_case,
            num_hash_slots: None,
            layout: Some(layout),
        })
    }

    /// Looks for a way to hash the keys which doesn't produce any collisions.
    fn find_perfect(keys: &[&[u8]], seed: u64, letter_case: LetterCase) -> Option<Self> {
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        let analysis = find_unique_subslices(keys, &StableState::with_seed(seed));
        let mut positions = None;

        let PerfectHash { seed, num_hash_slots } = match &analysis {
            SliceKeyAnalysisResult::LeftHandSubslice(range) => find_perfect_hash(keys.len(), seed, Effort::COMPILE_TIME, |seed, i| {
                letter_case.hash(seed, &keys[i][range.clone()])
            }),

            SliceKeyAnalysisResult::RightHandSubslice(range) => find_perfect_hash(keys.len(), seed, Effort::COMPILE_TIME, |seed, i| {
                let key = keys[i];
                letter_case.hash(seed, &key[key.len() - range.end..key.len() - range.start])
            }),

            SliceKeyAnalysisResult::General | SliceKeyAnalysisResult::Length => {
                let (pos, count) = find_byte_positions_with(keys, 0)?;
                let perfect = find_perfect_hash(keys.len(), seed, Effort::COMPILE_TIME, |seed, i| {
                    hash_byte_positions(keys[i], &pos[..count], seed | 1)
                })?;
                positions = Some((pos, count, perfect.seed | 1));
                Some(perfect)
            }
        }?;

        Some(Self {
            analysis,
            positions,
            seed,
            letter_case,
            num_hash_slots: Some(num_hash_slots),
            layout: None,
        })
    }
}

impl Hasher<String> for StringHashPlan {
    fn hash_one(&self, value: &String) -> u64 {
        self.hash(value.as_bytes())
    }
}

/// Produces the same hash codes as `InlineBytePositionsHasher`.
pub(super) fn hash_byte_positions(key: &[u8], positions: &[usize], mul: u64) -> u64 {
    let mut packed = (key.len() as u64) << 32;
    for (i, &pos) in positions.iter().enumerate() {
        packed |= byte_at(key, pos) << (i * 8);
    }

    let h = packed.wrapping_mul(mul);
    h ^ (h >> 32)
}

/// Returns whether a hash table would have to look through many keys for a lot of its lookups.
fn has_clumps(hash_codes: Vec<u64>) -> bool {
    HashTable::<u64, LargeCollection>::with_num_hash_slots(DeduppedVec::from_unique(hash_codes), |hash_code| *hash_code, None)
        .is_ok_and(|table| table.has_clumps())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::BytesHasher;
    use crate::hashers::{LeftRangeHasher, RightRangeHasher};
    #[cfg(not(feature = "std"))]
    use alloc::format;
    use core::hash::BuildHasher;
    use std::collections::{BTreeSet, HashSet};

    #[test]
    fn hashes_like_generated_code() {
        let key = b"Content-Type";
        let sensitive = hash_byte_slice(&StableState::with_seed(7), key);
        let insensitive = hash_byte_slice(&CaseInsensitiveState::with_seed(7), key);
        assert_ne!(sensitive, insensitive);
        assert_eq!(LetterCase::Sensitive.hash(7, key), sensitive);
        assert_eq!(LetterCase::InsensitiveAscii.hash(7, key), insensitive);
    }

    fn plan_for(keys: &[String], seed: u64) -> StringHashPlan {
        let keys: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        let plan = StringHashPlan::new(&keys, seed, LetterCase::Sensitive);

        if plan.num_hash_slots.is_none() && plan.layout.is_none() {
            assert_eq!(plan.seed, seed);
            return plan;
        }

        // the seed must be one of those the search goes through
        assert!((0..1 << 18).any(|i| 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(i).wrapping_add(seed) == plan.seed));

        // every key must have its own slot, when using the same hashers as generated code
        let bh = StableState::with_seed(plan.seed);
        let slots: HashSet<u64> = keys
            .iter()
            .map(|&key| match (&plan.analysis, plan.positions) {
                (SliceKeyAnalysisResult::LeftHandSubslice(range), _) => LeftRangeHasher::new(bh.clone(), range.clone()).hash_one(key),
                (SliceKeyAnalysisResult::RightHandSubslice(range), _) => RightRangeHasher::new(bh.clone(), range.clone()).hash_one(key),
                (_, Some((positions, count, mul))) => hash_byte_positions(key, &positions[..count], mul),
                (_, None) => BytesHasher::new(bh.clone()).hash_one(key),
            })
            .map(|hash| match &plan.layout {
                Some(layout) => {
                    assert_eq!((layout.seed, plan.num_hash_slots), (plan.seed, None));
                    layout.index(hash, keys.len()) as u64
                }
                None => hash % plan.num_hash_slots.unwrap() as u64,
            })
            .collect();
        assert_eq!(slots.len(), keys.len());

        plan
    }

    /// Keys which only differ in bytes that are too far apart to be hashed together.
    fn scattered_keys(num: usize) -> Vec<String> {
        let gap = "-".repeat(20);
        (0..num).map(|i| format!("{}{gap}{}{gap}{}", i / 64, i / 8 % 8, i % 8)).collect()
    }

    /// Keys for which every byte matters.
    fn dense_keys(num: usize) -> Vec<String> {
        (0..num).map(|i| format!("{i:02x}")).collect()
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_string_hash_plan_avoids_collisions() {
        let left: Vec<String> = (0..60).map(|i| format!("{:03}{}", i * 7, "x".repeat(i % 3 + 2))).collect();
        let right: Vec<String> = (0..60).map(|i| format!("{}{:03}.txt", "x".repeat(i % 3 + 2), i * 7)).collect();

        for seed in 0..40 {
            let plan = plan_for(&left, seed);
            assert!(plan.num_hash_slots.is_some());
            assert!(matches!(plan.analysis, SliceKeyAnalysisResult::LeftHandSubslice(_)));

            let plan = plan_for(&right, seed);
            assert!(plan.num_hash_slots.is_some());
            assert!(matches!(plan.analysis, SliceKeyAnalysisResult::RightHandSubslice(_)));

            let plan = plan_for(&scattered_keys(60), seed);
            assert!(plan.num_hash_slots.is_some());
            assert_eq!(plan.analysis, SliceKeyAnalysisResult::General);
            assert!(plan.positions.is_some());

            let plan = plan_for(&dense_keys(60), seed);
            assert!(plan.num_hash_slots.is_some());
            assert_eq!((plan.analysis, plan.positions), (SliceKeyAnalysisResult::General, None));
        }
    }

    #[test]
    fn test_string_hash_plan_tells_all_keys_apart() {
        // the first byte is enough for all but the last two keys, which would normally be acceptable
        let gap = "-".repeat(20);
        let keys: Vec<String> = (0..40u8)
            .map(|i| format!("{}{gap}{}{gap}", char::from(b'A' + i.min(38)), i % 2))
            .collect();
        let plan = plan_for(&keys, 1);
        assert!(plan.num_hash_slots.is_some());
        assert_eq!(
            plan.positions.map(|(positions, count, _)| (positions, count)),
            Some(([0, 21, 0, 0], 2))
        );
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_string_hash_plan_without_perfect_hash() {
        // lengths are used as-is, so there is no seed to look for
        let lengths: Vec<String> = (1..10).map(|len| "a".repeat(len)).collect();
        let plan = plan_for(&lengths, 1);
        assert_eq!((plan.analysis, plan.num_hash_slots), (SliceKeyAnalysisResult::Length, None));
        assert!(plan.layout.is_none());

        // with this many irregular keys, the search only works out some of the time
        let bh = StableState::with_seed(9);
        let digit = |n: u64| char::from(b'0' + u8::try_from(n % 75).unwrap());
        let pairs: BTreeSet<(char, char)> = (0..200u32)
            .map(|i| BuildHasher::hash_one(&bh, i))
            .map(|n| (digit(n), digit(n / 75)))
            .collect();
        let gap = "-".repeat(20);
        let range: Vec<String> = pairs.iter().map(|(a, b)| format!("{a}{b}---")).collect();
        let scattered: Vec<String> = pairs.iter().map(|(a, b)| format!("{a}{gap}{b}{gap}")).collect();
        let dense: Vec<String> = pairs.iter().map(|(a, b)| format!("{a}{b}")).collect();
        for keys in [range, scattered, dense] {
            let found = (0..30).filter(|&seed| plan_for(&keys, seed).num_hash_slots.is_some()).count();
            assert!((1..30).contains(&found), "{found}");
        }

        // the most keys we try, and then one too many
        assert!(plan_for(&scattered_keys(MAX_PERFECT_HASH_KEYS), 1).num_hash_slots.is_some());
        let plan = plan_for(&scattered_keys(MAX_PERFECT_HASH_KEYS + 1), 1);
        assert_eq!((plan.analysis, plan.num_hash_slots), (SliceKeyAnalysisResult::General, None));
        assert_eq!(plan.positions, Some(([21, 42, 0, 0], 3, plan.seed | 1)));
        assert!(plan.layout.is_some());

        // one key too many for a perfect layout, and then as many as there can be
        let gap = "-".repeat(20);
        let mut keys: Vec<String> = (0..=MAX_INLINE_LAYOUT_KEYS)
            .map(|i| format!("{:x}{gap}{:x}{gap}{:x}{gap}{:x}", i >> 12, i >> 8 & 15, i >> 4 & 15, i & 15))
            .collect();
        let plan = plan_for(&keys, 1);
        assert_eq!((plan.analysis, plan.num_hash_slots), (SliceKeyAnalysisResult::General, None));
        assert!(plan.positions.is_some());
        assert!(plan.layout.is_none());
        let slices: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        assert!(StringHashPlan::find_perfect_layout(&slices, 1, LetterCase::Sensitive).is_none());

        keys.truncate(MAX_INLINE_LAYOUT_KEYS);
        assert!(plan_for(&keys, 1).layout.is_some());
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_string_hash_plan_with_perfect_layout() {
        for seed in 1..5 {
            let left: Vec<String> = (0..400).map(|i| format!("{i:03}{}", "x".repeat(i % 3 + 2))).collect();
            let plan = plan_for(&left, seed);
            assert!(plan.layout.is_some());
            assert!(matches!(plan.analysis, SliceKeyAnalysisResult::LeftHandSubslice(_)));

            let right: Vec<String> = (0..400).map(|i| format!("{}{i:03}.txt", "x".repeat(i % 3 + 2))).collect();
            let plan = plan_for(&right, seed);
            assert!(plan.layout.is_some());
            assert!(matches!(plan.analysis, SliceKeyAnalysisResult::RightHandSubslice(_)));

            // multipliers have to be odd
            let plan = plan_for(&scattered_keys(400), seed);
            assert!(plan.layout.is_some());
            assert_eq!(plan.positions, Some(([21, 42, 0, 0], 3, plan.seed | 1)));

            // two positions are enough for all but the last two keys
            let gap = "-".repeat(20);
            let letter = |i: u8| char::from(b'A' + i);
            let keys: Vec<String> = (0..400_u16)
                .map(|i| {
                    let j = i.min(398);
                    let [a, b] = [j / 20, j % 20].map(|n| letter(u8::try_from(n).unwrap()));
                    format!("{a}{gap}{b}{gap}{}", i % 2)
                })
                .collect();
            let plan = plan_for(&keys, seed);
            assert!(plan.layout.is_some());
            assert_eq!(plan.positions.map(|(_, count, _)| count), Some(3));
        }

        // too many keys
        let keys: Vec<String> = (0..10_001).map(|i| format!("{i:05}")).collect();
        let plan = plan_for(&keys, 1);
        assert!(plan.layout.is_none() && plan.num_hash_slots.is_none());
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_large_string_collections_dont_clump() {
        // the first 4 characters are different for most keys, but not for 4% of them
        let keys: Vec<String> = (0..10_200)
            .map(|i| {
                if i % 25 == 0 {
                    format!("same-{i:04x}")
                } else {
                    format!("{i:04x}-same")
                }
            })
            .collect();
        let keys: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        let analysis = analyze_slice_keys(keys.iter().copied(), &StableState::with_seed(SEED));
        assert_eq!(analysis, SliceKeyAnalysisResult::LeftHandSubslice(0..4));

        let plan = StringHashPlan::new(&keys, SEED, LetterCase::Sensitive);
        assert_eq!(plan.analysis, SliceKeyAnalysisResult::General);
        assert!(plan.positions.is_none() && plan.num_hash_slots.is_none() && plan.layout.is_none());
        assert!(!has_clumps(plan.hash_codes(&keys)));

        // there's no reason to give up on the first characters here
        let mut keys: Vec<&[u8]> = keys.into_iter().filter(|key| !key.starts_with(b"same")).collect();
        let more: Vec<String> = (20_000..21_000).map(|i| format!("{i:04x}-same")).collect();
        keys.extend(more.iter().map(String::as_bytes));
        let plan = StringHashPlan::new(&keys, SEED, LetterCase::Sensitive);
        assert_eq!(plan.analysis, SliceKeyAnalysisResult::LeftHandSubslice(0..4));
    }
}
