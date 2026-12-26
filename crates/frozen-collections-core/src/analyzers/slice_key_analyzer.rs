//! Implementation of slice key analyzer.

use core::cmp::{max, min};
use core::hash::{BuildHasher, Hash};
use core::ops::Range;
use hashbrown::HashMap as HashbrownMap;
use hashbrown::HashSet as HashbrownSet;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// How to treat keys which are slices for the best performance.
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum SliceKeyAnalysisResult {
    /// No special optimization possible.
    General,

    /// Hash left-justified subslices
    LeftHandSubslice(Range<usize>),

    /// Hash right-justified subslices
    RightHandSubslice(Range<usize>),

    /// Use the length of the slices as hash codes instead of hashing the slices
    Length,
}

/// Look for well-known patterns we can optimize for when keys are slices.
///
/// The idea here is to find the shortest subslice across all the input slices which are maximally unique. A corresponding
/// subslice range is then applied to incoming slices being hashed to perform lookups. Keeping the subslices as
/// short as possible minimizes the number of bytes involved in hashing, speeding up the whole process.
///
/// What we do here is pretty simple. We loop over the input slices, looking for the shortest subslice with a good
/// enough uniqueness factor. We look at all the slices both left-justified and right-justified as this maximizes
/// the opportunities to find unique subslices, especially in the case of many slices with the same prefix or suffix.
///
/// We also analyze the length of the input slices. If the lengths of the slices are sufficiently unique,
/// we can totally skip hashing and just use their lengths as hash codes.
pub(crate) fn analyze_slice_keys<'a, K, BH>(keys: impl Iterator<Item = &'a [K]>, bh: &BH) -> SliceKeyAnalysisResult
where
    K: Hash + Eq + 'a,
    BH: BuildHasher,
{
    let keys: Vec<&[K]> = keys.collect();

    // first, see if we can just use slice lengths as hash codes
    let result = analyze_lengths(&keys);

    if result == SliceKeyAnalysisResult::General {
        // if we can't use slice lengths, look for suitable subslices
        analyze_subslices(&keys, bh)
    } else {
        result
    }
}

/// See if we can use slice lengths instead of hashing
fn analyze_lengths<T>(keys: &[&[T]]) -> SliceKeyAnalysisResult {
    const ACCEPTABLE_DUPLICATE_RATIO: usize = 20; // 5% duplicates are acceptable

    let max_identical = keys.len() / ACCEPTABLE_DUPLICATE_RATIO;
    let mut lengths = HashbrownMap::<usize, usize>::new();
    for s in keys {
        let v = lengths.get_mut(&s.len());
        if let Some(count) = v {
            if *count >= max_identical {
                return SliceKeyAnalysisResult::General;
            }

            *count += 1;
        } else {
            _ = lengths.insert(s.len(), 1);
        }
    }

    SliceKeyAnalysisResult::Length
}

/// See if we can use subslices to reduce the time spent hashing
fn analyze_subslices<T, BH>(keys: &[&[T]], bh: &BH) -> SliceKeyAnalysisResult
where
    T: Hash + Eq,
    BH: BuildHasher,
{
    // constrain the amount of work we do in this code
    const MAX_SUBSLICE_LENGTH_LIMIT: usize = 16;
    const ACCEPTABLE_DUPLICATE_RATIO: usize = 20; // 5% duplicates are acceptable
    const MAX_OFFSET_PROBES: usize = 64;

    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "When keys is empty, prefix_len and suffix_len remain usize::MAX > min_len - subslice_len, so no inner loop executes and General is returned")]
    if keys.is_empty() {
        return SliceKeyAnalysisResult::General;
    }

    let mut min_len = usize::MAX;
    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "If all keys are empty, min_len == 0 and max_len is never read; otherwise at least one key has len >= 1 so max(0, len) == max(1, len)")]
    let mut max_len = 0;
    let mut prefix_len = usize::MAX;
    let mut suffix_len = usize::MAX;

    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "analyze_subslices is only called with len == 0 (returned above) or len >= 2, and the common prefix/suffix of all keys is the same whether compared against keys[0] or keys[1]")]
    let first_key = keys[0];

    for s in keys {
        min_len = min(min_len, s.len());
        max_len = max(max_len, s.len());

        // #[gamma::skip(relational.lt_to_le, tag = "equivalent", reason = "Assigning prefix_len = s.len() when they are equal is a no-op")]
        if s.len() < prefix_len {
            prefix_len = s.len();
        }

        // #[gamma::skip(relational.lt_to_le, tag = "equivalent", reason = "Assigning suffix_len = s.len() when they are equal is a no-op")]
        if s.len() < suffix_len {
            suffix_len = s.len();
        }

        for i in 0..prefix_len {
            if s[i] != first_key[i] {
                prefix_len = i;
                break;
            }
        }

        for i in 0..suffix_len {
            if s[s.len() - i - 1] != first_key[first_key.len() - i - 1] {
                suffix_len = i;
                break;
            }
        }
    }

    // tolerate a certain number of hash collisions on subslices
    let acceptable_hash_collisions = keys.len() / ACCEPTABLE_DUPLICATE_RATIO;

    // this set is reused for each call to is_sufficiently_unique
    let mut set = HashbrownSet::with_capacity(keys.len());

    let mut remaining_probes = MAX_OFFSET_PROBES;

    // for each subslice length, prefer the shortest length that provides enough uniqueness
    let max_limit = MAX_SUBSLICE_LENGTH_LIMIT;
    let max_subslice_len = min(
        min_len,
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Entering any loop at subslice_len == 16 requires >= 16+15+...+2 = 135 probes in prior lengths, exceeding MAX_OFFSET_PROBES (64)")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Entering any loop at subslice_len == 17 requires >= 17+16+...+2 = 152 probes in prior lengths, exceeding MAX_OFFSET_PROBES (64)")]
        max_limit,
    );

    let mut subslice_len = 1;
    while subslice_len <= max_subslice_len {
        // For each index, get a uniqueness factor for the left-justified subslices.
        // If any is above our threshold, we're done.
        let mut subslice_index = prefix_len;
        while subslice_index <= min_len - subslice_len {
            if remaining_probes == 0 {
                return SliceKeyAnalysisResult::General;
            }
            remaining_probes -= 1;

            if is_sufficiently_unique(keys, subslice_index, subslice_len, true, &mut set, acceptable_hash_collisions, bh) {
                return if subslice_len == max_len {
                    SliceKeyAnalysisResult::General
                } else {
                    SliceKeyAnalysisResult::LeftHandSubslice(subslice_index..subslice_index + subslice_len)
                };
            }

            subslice_index += 1;
        }

        // There were no left-justified slices of this length available.
        // If all the slices are of the same length, then just checking left-justification is sufficient.
        // But if any slices are of different lengths, then we'll get different alignments for left- vs
        // right-justified subslices, and so we also check right-justification.
        if min_len != max_len {
            // For each index, get a uniqueness factor for the right-justified subslices.
            // If any is above our threshold, we're done.
            subslice_index = suffix_len;
            while subslice_index <= min_len - subslice_len {
                if remaining_probes == 0 {
                    return SliceKeyAnalysisResult::General;
                }
                remaining_probes -= 1;

                if is_sufficiently_unique(keys, subslice_index, subslice_len, false, &mut set, acceptable_hash_collisions, bh) {
                    return SliceKeyAnalysisResult::RightHandSubslice(subslice_index..subslice_index + subslice_len);
                }

                subslice_index += 1;
            }
        }

        subslice_len += 1;
    }

    // could not find a subslice that was good enough.
    SliceKeyAnalysisResult::General
}

fn is_sufficiently_unique<T, BH>(
    keys: &[&[T]],
    subslice_index: usize,
    subslice_len: usize,
    left_justified: bool,
    set: &mut HashbrownSet<u64>,
    mut acceptable_hash_collisions: usize,
    bh: &BH,
) -> bool
where
    T: Hash,
    BH: BuildHasher,
{
    set.clear();

    for s in keys {
        let sub = if left_justified {
            &s[subslice_index..subslice_index + subslice_len]
        } else {
            let start = s.len() - subslice_index - subslice_len;
            &s[start..start + subslice_len]
        };

        if !set.insert(bh.hash_one(sub)) {
            if acceptable_hash_collisions == 0 {
                return false;
            }

            acceptable_hash_collisions -= 1;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use foldhash::fast::RandomState;

    struct AnalysisTestCase<'a> {
        slices: &'a [&'a str],
        expected: SliceKeyAnalysisResult,
    }

    #[test]
    fn analyze_string_keys_test() {
        const ANALYSIS_TEST_CASES: [AnalysisTestCase; 9] = [
            AnalysisTestCase {
                slices: &[
                    "AAA", "ABB", "ACC", "ADD", "AEE", "AFF", "AGG", "AHH", "AII", "AJJ", "AKK", "ALL", "AMM", "ANN", "AOO", "APP", "AQQ",
                    "ARR", "ASS", "ATT", "AUU",
                ],
                expected: SliceKeyAnalysisResult::LeftHandSubslice(1..2),
            },
            AnalysisTestCase {
                slices: &["A00", "B00", "C00", "D00"],
                expected: SliceKeyAnalysisResult::LeftHandSubslice(0..1),
            },
            AnalysisTestCase {
                slices: &["A", "B", "C", "D", "E2"],
                expected: SliceKeyAnalysisResult::LeftHandSubslice(0..1),
            },
            AnalysisTestCase {
                slices: &["A", "B", "C", "D", "E2", ""],
                expected: SliceKeyAnalysisResult::General,
            },
            AnalysisTestCase {
                slices: &["XA", "XB", "XC", "XD", "XE2"],
                expected: SliceKeyAnalysisResult::LeftHandSubslice(1..2),
            },
            AnalysisTestCase {
                slices: &["XXA", "XXB", "XXC", "XXD", "XXX", "XXXE"],
                expected: SliceKeyAnalysisResult::RightHandSubslice(0..1),
            },
            AnalysisTestCase {
                slices: &["ABC", "DEFG", "HIJKL", "MNOPQR", "STUVWXY", "YZ"],
                expected: SliceKeyAnalysisResult::Length,
            },
            AnalysisTestCase {
                slices: &["ABC", "DEFG", "HIJKL", "MNOPQR", "STUVWX", "YZ", "D2", "D3", "D4"],
                expected: SliceKeyAnalysisResult::LeftHandSubslice(1..2),
            },
            AnalysisTestCase {
                slices: &["AAA", "1AA", "A1A", "AA1", "BBB", "1BB", "B1B", "BB1"],
                expected: SliceKeyAnalysisResult::General,
            },
        ];

        for case in &ANALYSIS_TEST_CASES {
            let keys = case.slices.iter().map(|x| x.as_bytes());
            assert_eq!(case.expected, analyze_slice_keys(keys, &RandomState::default()));
        }
    }

    #[test]
    fn out_of_range_bug() {
        let mut v = Vec::new();
        for i in 0..30 {
            let mut s = i.to_string();
            s.push('1');
            v.push(s);
        }

        let x = v.iter().map(String::as_bytes);
        let y = &RandomState::default();
        assert_eq!(analyze_slice_keys(x, y), SliceKeyAnalysisResult::General);
    }

    #[test]
    fn multibyte_utf8_keys() {
        let keys = ["αβγ", "αβδ", "αβε", "αβζ"];
        let result = analyze_slice_keys(keys.iter().map(|s| s.as_bytes()), &RandomState::default());
        assert_eq!(result, SliceKeyAnalysisResult::LeftHandSubslice(5..6));

        let emoji_keys = ["🦀a", "🦀b", "🦀c", "🦀d"];
        let result = analyze_slice_keys(emoji_keys.iter().map(|s| s.as_bytes()), &RandomState::default());
        assert_eq!(result, SliceKeyAnalysisResult::LeftHandSubslice(4..5));
    }

    #[test]
    fn long_identical_prefix_respects_probe_budget() {
        let mut keys = Vec::new();
        for i in 0..10_u8 {
            let mut s = alloc::vec![b'a'; 201];
            if i == 0 {
                s[0] = b'b';
                s[200] = b'b';
            }
            s[100] = i;
            keys.push(s);
        }

        let result = analyze_slice_keys(keys.iter().map(Vec::as_slice), &RandomState::default());
        // Distinguishing byte at index 100 is past MAX_OFFSET_PROBES (64) from both ends.
        assert_eq!(result, SliceKeyAnalysisResult::General);

        // Also exercise the probe budget in the right-justified loop (min_len != max_len).
        let mut varied = Vec::new();
        for i in 0..10_u8 {
            let mut s = alloc::vec![b'a'; 50 + usize::from(i % 2)];
            if i == 0 {
                s[0] = b'b';
                let last = s.len() - 1;
                s[last] = b'b';
            }
            varied.push(s);
        }
        assert_eq!(
            analyze_slice_keys(varied.iter().map(Vec::as_slice), &RandomState::default()),
            SliceKeyAnalysisResult::General
        );
    }

    #[test]
    fn too_many_slices() {
        let mut v = Vec::new();
        for i in 0..300 {
            let mut s = i.to_string();
            s.push('1');
            v.push(s);
        }

        let x = v.iter().map(String::as_bytes);
        let y = &RandomState::default();

        assert_eq!(analyze_slice_keys(x, y), SliceKeyAnalysisResult::General);
    }

    #[test]
    fn empty_subslices() {
        let keys: &[&[u8]] = &[];
        assert_eq!(analyze_subslices(keys, &RandomState::default()), SliceKeyAnalysisResult::General);
    }

    #[test]
    fn analyze_lengths_duplicate_thresholds() {
        // 4 keys (max_identical = 0): a single duplicate length rejects Length
        let four: Vec<&[u8]> = alloc::vec![b"a", b"bb", b"cc", b"ddd"];
        assert_eq!(analyze_lengths(&four), SliceKeyAnalysisResult::General);

        // 40 keys (max_identical = 2): 2 keys of length 1 are allowed
        let mut forty_owned: Vec<Vec<u8>> = (1..=39).map(|len| alloc::vec![b'a'; len]).collect();
        forty_owned.push(alloc::vec![b'b'; 1]);
        let forty: Vec<&[u8]> = forty_owned.iter().map(Vec::as_slice).collect();
        assert_eq!(analyze_lengths(&forty), SliceKeyAnalysisResult::Length);

        // 60 keys (max_identical = 3): 3 keys of length 1 are allowed (kills *count += 2)
        let mut sixty_owned: Vec<Vec<u8>> = (2..=58).map(|len| alloc::vec![b'a'; len]).collect();
        sixty_owned.push(alloc::vec![b'a'; 1]);
        sixty_owned.push(alloc::vec![b'b'; 1]);
        sixty_owned.push(alloc::vec![b'c'; 1]);
        let sixty: Vec<&[u8]> = sixty_owned.iter().map(Vec::as_slice).collect();
        assert_eq!(analyze_lengths(&sixty), SliceKeyAnalysisResult::Length);
    }

    #[test]
    fn prefix_and_suffix_skip_and_break_behavior() {
        let bh = RandomState::default();

        // Keys differing at indices 0, 1, 2 where only index 0..1 is unique (kills prefix break deletion)
        let prefix_break = ["A0X", "B1X", "C2Y", "D3Y"];
        assert_eq!(
            analyze_slice_keys(prefix_break.iter().map(|s| s.as_bytes()), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(0..1)
        );

        // 65-byte common prefix exceeds MAX_OFFSET_PROBES (64), so skipping prefix is required
        let mut long_prefix: Vec<Vec<u8>> = Vec::new();
        for i in 0..4u8 {
            let mut s = alloc::vec![b'a'; 67];
            s[65] = i;
            long_prefix.push(s);
        }
        assert_eq!(
            analyze_slice_keys(long_prefix.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(65..66)
        );

        // Keys of different lengths with 35-byte common suffix: left loop uses 37 probes (leaving 27),
        // so skipping the 35-byte suffix is required to reach right index 35 within budget.
        let mut long_suffix: Vec<Vec<u8>> = Vec::new();
        for &(head, len) in &[(&b"p0"[..], 37), (&b"p1"[..], 37), (&b"q02"[..], 38), (&b"q13"[..], 38)] {
            let mut s = head.to_vec();
            s.resize(len, b'a');
            long_suffix.push(s);
        }
        assert_eq!(
            analyze_slice_keys(long_suffix.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::RightHandSubslice(35..36)
        );

        // Keys of different lengths differing at right indices 0, 1, 2 where only right 0..1 is unique
        // (kills suffix break deletion)
        let suffix_break = ["X00A", "X00B", "XX11C", "XX11D"];
        assert_eq!(
            analyze_slice_keys(suffix_break.iter().map(|s| s.as_bytes()), &bh),
            SliceKeyAnalysisResult::RightHandSubslice(0..1)
        );
    }

    #[test]
    fn subslice_probe_budget_and_loop_bounds() {
        let bh = RandomState::default();

        // Exact 64th probe in left-hand loop (len = 64, prefix_len = 0, unique at index 63)
        let mut left_exact: Vec<Vec<u8>> = Vec::new();
        for i in 0..4u8 {
            let mut s = alloc::vec![b'a'; 64];
            s[0] = b'a' + (i / 2);
            s[63] = i;
            left_exact.push(s);
        }
        assert_eq!(
            analyze_slice_keys(left_exact.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(63..64)
        );

        // Equal-length keys (len = 25) needing subslice_len = 2 at index 23..25 (49 probes <= 64).
        // Running the redundant right-hand loop on equal-length keys would exhaust the 64-probe budget.
        let mut equal_len: Vec<Vec<u8>> = Vec::new();
        for i in 0..4u8 {
            let mut s = alloc::vec![b'a'; 25];
            s[0] = b'a' + (i / 2);
            s[23] = b'0' + (i / 2);
            s[24] = b'0' + (i % 2);
            equal_len.push(s);
        }
        assert_eq!(
            analyze_slice_keys(equal_len.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(23..25)
        );

        // Multi-byte subslice_len = 2 on short equal-length keys (kills subslice_len += 1 mutations)
        let len2 = ["000", "010", "100", "110"];
        assert_eq!(
            analyze_slice_keys(len2.iter().map(|s| s.as_bytes()), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(0..2)
        );

        // Right-hand subslice at exact boundary subslice_index == min_len - subslice_len (2 == 3 - 1)
        let right_boundary = ["A00", "B00", "0C00", "0D00"];
        assert_eq!(
            analyze_slice_keys(right_boundary.iter().map(|s| s.as_bytes()), &bh),
            SliceKeyAnalysisResult::RightHandSubslice(2..3)
        );

        // Right-hand subslice at index 1 with suffix_len = 0 (kills right-hand subslice_index += 1 mutations)
        let right_step = ["0A0", "0B0", "00C1", "00D1"];
        assert_eq!(
            analyze_slice_keys(right_step.iter().map(|s| s.as_bytes()), &bh),
            SliceKeyAnalysisResult::RightHandSubslice(1..2)
        );

        // Exact 64th probe in right-hand loop: min_len = 33 (33 left probes -> 31 left), unique at right index 30
        let mut right_exact: Vec<Vec<u8>> = Vec::new();
        for i in 0..4u8 {
            let len = 33 + usize::from(i / 2);
            let mut s = alloc::vec![b'a'; len];
            s[0] = b'a' + (i / 2);
            s[len - 1] = b'a' + (i / 2);
            s[len - 1 - 30] = b'0' + i;
            right_exact.push(s);
        }
        assert_eq!(
            analyze_slice_keys(right_exact.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::RightHandSubslice(30..31)
        );

        // Right-hand unique byte past probe budget (66th probe > 64): must return General
        let mut right_over_budget: Vec<Vec<u8>> = Vec::new();
        for i in 0..4u8 {
            let len = 35 + usize::from(i / 2);
            let mut s = alloc::vec![b'a'; len];
            s[0] = b'a' + (i / 2);
            s[len - 1] = b'a' + (i / 2);
            s[len - 1 - 30] = b'0' + i;
            right_over_budget.push(s);
        }
        assert_eq!(
            analyze_slice_keys(right_over_budget.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::General
        );
    }

    #[test]
    fn acceptable_hash_collisions_tolerated() {
        // 20 keys -> acceptable_hash_collisions = 1; index 0 has 19 distinct bytes + 1 duplicate
        let mut keys: Vec<[u8; 2]> = (0..19u8).map(|i| [i, b'x']).collect();
        keys.push([0, b'y']);
        assert_eq!(
            analyze_slice_keys(keys.iter().map(<[u8; 2]>::as_slice), &RandomState::default()),
            SliceKeyAnalysisResult::LeftHandSubslice(0..1)
        );
    }

    #[test]
    fn analyze_lengths_and_prefix_suffix_break_boundaries() {
        // 20 keys -> max_identical = 20 / 20 = 1; two keys share length 19 so count == max_identical
        // must return General (kills >= -> > and initial count 1 -> 0).
        let owned: Vec<Vec<u8>> = (1..=19).map(|len| alloc::vec![b'a'; len]).chain([alloc::vec![b'b'; 19]]).collect();
        let refs: Vec<&[u8]> = owned.iter().map(Vec::as_slice).collect();
        assert_eq!(analyze_lengths(&refs), SliceKeyAnalysisResult::General);

        // Multiple mismatches in prefix (index 1 and index 2): breaking at index 1 finds range 1..2;
        // skipping break overwrites prefix_len = 2 and picks 2..3 (or misses index 1).
        let prefix_keys: &[&[u8]] = &[b"a1z", b"a2y", b"a3z"];
        assert_eq!(
            analyze_slice_keys(prefix_keys.iter().copied(), &RandomState::default()),
            SliceKeyAnalysisResult::LeftHandSubslice(1..2)
        );

        // Keys 2, 3, 4 mismatch at right-indices (1..=4), (1..=3), (1..=2) respectively so
        // removing `break` leaves suffix_len == 2 instead of 1; all 1-byte left subslices collide.
        let suffix_keys: &[&[u8]] = &[b"ppx1a", b"qqyya2a", b"ppyya3a", b"ppyya4a"];
        assert_eq!(
            analyze_slice_keys(suffix_keys.iter().copied(), &RandomState::default()),
            SliceKeyAnalysisResult::RightHandSubslice(1..2)
        );
    }
}
