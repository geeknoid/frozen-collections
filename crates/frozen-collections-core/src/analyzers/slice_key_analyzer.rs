use core::cmp::{max, min};
use core::hash::BuildHasher;
use core::ops::Range;
use hashbrown::HashSet as HashbrownSet;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// The number of keys per duplicate we tolerate, such that 5% duplicates are acceptable.
pub(super) const ACCEPTABLE_DUPLICATE_RATIO: usize = 20;

/// How to treat keys which are slices for the best performance.
#[derive(Clone, PartialEq, Eq, Debug)]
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
pub(crate) fn analyze_slice_keys<'a, BH>(keys: impl Iterator<Item = &'a [u8]>, bh: &BH) -> SliceKeyAnalysisResult
where
    BH: BuildHasher,
{
    let keys: Vec<&[u8]> = keys.collect();

    // first, see if we can just use slice lengths as hash codes
    let result = analyze_lengths(&keys);

    if result == SliceKeyAnalysisResult::General {
        // if we can't use slice lengths, look for suitable subslices
        analyze_subslices(&keys, bh, keys.len() / ACCEPTABLE_DUPLICATE_RATIO)
    } else {
        result
    }
}

/// Look for the shortest subslice which is different for every key.
pub(crate) fn find_unique_subslices<BH>(keys: &[&[u8]], bh: &BH) -> SliceKeyAnalysisResult
where
    BH: BuildHasher,
{
    analyze_subslices(keys, bh, 0)
}

/// See if we can use slice lengths instead of hashing
fn analyze_lengths(keys: &[&[u8]]) -> SliceKeyAnalysisResult {
    // all keys count, since many lengths which are each shared by a few keys are as bad as a single one shared by many
    let mut acceptable_duplicates = (keys.len() / ACCEPTABLE_DUPLICATE_RATIO).saturating_sub(1);
    let mut lengths = HashbrownSet::<usize>::new();
    for s in keys {
        if !lengths.insert(s.len()) {
            if acceptable_duplicates == 0 {
                return SliceKeyAnalysisResult::General;
            }

            acceptable_duplicates -= 1;
        }
    }

    SliceKeyAnalysisResult::Length
}

/// See if we can use subslices to reduce the time spent hashing
fn analyze_subslices<BH>(keys: &[&[u8]], bh: &BH, acceptable_hash_collisions: usize) -> SliceKeyAnalysisResult
where
    BH: BuildHasher,
{
    // these limit the amount of work
    const MAX_SUBSLICE_LENGTH_LIMIT: usize = 16;
    const MAX_OFFSET_PROBES: usize = 64;
    const WORD_LENGTHS: [usize; 2] = [4, 8];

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

    // Tries the first and the last few items that aren't the same for all keys, using lengths which are fast to hash.
    let find_word = || {
        let mut set = HashbrownSet::with_capacity(keys.len());
        WORD_LENGTHS.into_iter().filter(|len| *len <= min_len).find_map(|len| {
            let mut is_good = |index, left_justified| {
                index <= min_len - len && is_sufficiently_unique(keys, index, len, left_justified, &mut set, acceptable_hash_collisions, bh)
            };

            if len == max_len {
                // this is all there is
                Some(SliceKeyAnalysisResult::General)
            } else if is_good(prefix_len, true) {
                Some(SliceKeyAnalysisResult::LeftHandSubslice(prefix_len..prefix_len + len))
            } else if is_good(suffix_len, false) {
                Some(SliceKeyAnalysisResult::RightHandSubslice(suffix_len..suffix_len + len))
            } else {
                None
            }
        })
    };

    let mut subslice_len = min_useful_len(keys.len() - acceptable_hash_collisions);

    // Shorter subslices are only faster to hash when a single item is enough. In all other cases, looking for them first is a waste
    // of time. Long keys would even use up all the probes this way.
    let words_first = subslice_len > 1;
    if words_first && let Some(result) = find_word() {
        return result;
    }

    let mut set = HashbrownSet::with_capacity(keys.len());

    let mut remaining_probes = MAX_OFFSET_PROBES;

    // the shortest subslices that are unique enough win
    let max_limit = MAX_SUBSLICE_LENGTH_LIMIT;
    let max_subslice_len = min(
        min_len,
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Entering any loop at subslice_len == 16 requires >= 16+15+...+2 = 135 probes in prior lengths, exceeding MAX_OFFSET_PROBES (64)")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Entering any loop at subslice_len == 17 requires >= 17+16+...+2 = 152 probes in prior lengths, exceeding MAX_OFFSET_PROBES (64)")]
        max_limit,
    );

    'probing: while subslice_len <= max_subslice_len {
        let mut subslice_index = prefix_len;
        while subslice_index <= min_len - subslice_len {
            if remaining_probes == 0 {
                break 'probing;
            }
            remaining_probes -= 1;

            if is_sufficiently_unique(keys, subslice_index, subslice_len, true, &mut set, acceptable_hash_collisions, bh) {
                return if subslice_len == max_len {
                    SliceKeyAnalysisResult::General
                } else {
                    let range = extend_to_word_len(subslice_index..subslice_index + subslice_len, min_len);
                    SliceKeyAnalysisResult::LeftHandSubslice(range)
                };
            }

            subslice_index += 1;
        }

        // When all the slices have the same length, right-justified subslices are the same as left-justified ones.
        if min_len != max_len {
            subslice_index = suffix_len;
            while subslice_index <= min_len - subslice_len {
                if remaining_probes == 0 {
                    break 'probing;
                }
                remaining_probes -= 1;

                if is_sufficiently_unique(keys, subslice_index, subslice_len, false, &mut set, acceptable_hash_collisions, bh) {
                    let range = extend_to_word_len(subslice_index..subslice_index + subslice_len, min_len);
                    return SliceKeyAnalysisResult::RightHandSubslice(range);
                }

                subslice_index += 1;
            }
        }

        subslice_len += 1;
    }

    if !words_first && let Some(result) = find_word() {
        return result;
    }

    SliceKeyAnalysisResult::General
}

/// Returns the length from which on there are enough different subslices to tell apart the given number of keys.
fn min_useful_len(num_keys: usize) -> usize {
    let needed_bits = num_keys.next_power_of_two().trailing_zeros();
    needed_bits.div_ceil(u8::BITS).max(1) as usize
}

fn extend_to_word_len(range: Range<usize>, min_len: usize) -> Range<usize> {
    let len = range.end - range.start;
    let target_len = match len {
        3 if min_len >= 4 => 4,
        5..=7 if min_len >= 8 => 8,
        _ => return range,
    };
    let extra = target_len - len;
    let extend_right = extra.min(min_len - range.end);
    let extend_left = extra - extend_right;
    (range.start - extend_left)..(range.end + extend_right)
}

fn is_sufficiently_unique<BH>(
    keys: &[&[u8]],
    subslice_index: usize,
    subslice_len: usize,
    left_justified: bool,
    set: &mut HashbrownSet<u64>,
    mut acceptable_hash_collisions: usize,
    bh: &BH,
) -> bool
where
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
    use crate::analyzers::byte_positions_finder::{find_byte_positions, find_byte_positions_with};
    use alloc::{format, vec};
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
            let mut s = vec![b'a'; 201];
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
            let mut s = vec![b'a'; 50 + usize::from(i % 2)];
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
    fn unsuitable_subslices_are_rejected() {
        // Going by the start, the first two are the same. Going by the end, the first and the last are.
        let keys: [&[u8]; 3] = [b"Xaaa", b"Xaaaa", b"XXaaa"];
        let analyze = |collisions| analyze_subslices(&keys, &RandomState::default(), collisions);
        assert_eq!(analyze(0), SliceKeyAnalysisResult::General);
        assert_eq!(analyze(1), SliceKeyAnalysisResult::LeftHandSubslice(1..2));
    }

    #[test]
    fn empty_subslices() {
        let keys: &[&[u8]] = &[];
        assert_eq!(analyze_subslices(keys, &RandomState::default(), 0), SliceKeyAnalysisResult::General);
    }

    #[test]
    fn analyze_lengths_duplicate_thresholds() {
        // 4 keys (max_identical = 0): a single duplicate length rejects Length
        let four: Vec<&[u8]> = vec![b"a", b"bb", b"cc", b"ddd"];
        assert_eq!(analyze_lengths(&four), SliceKeyAnalysisResult::General);

        // 40 keys (max_identical = 2): 2 keys of length 1 are allowed
        let mut forty_owned: Vec<Vec<u8>> = (1..=39).map(|len| vec![b'a'; len]).collect();
        forty_owned.push(vec![b'b'; 1]);
        let forty: Vec<&[u8]> = forty_owned.iter().map(Vec::as_slice).collect();
        assert_eq!(analyze_lengths(&forty), SliceKeyAnalysisResult::Length);

        // 60 keys (max_identical = 3): 3 keys of length 1 are allowed
        let mut sixty_owned: Vec<Vec<u8>> = (2..=58).map(|len| vec![b'a'; len]).collect();
        sixty_owned.push(vec![b'a'; 1]);
        sixty_owned.push(vec![b'b'; 1]);
        sixty_owned.push(vec![b'c'; 1]);
        let sixty: Vec<&[u8]> = sixty_owned.iter().map(Vec::as_slice).collect();
        assert_eq!(analyze_lengths(&sixty), SliceKeyAnalysisResult::Length);

        // 60 keys where 3 lengths are used twice: this is one too many, even though no length is used a lot
        let mut pairs: Vec<&[u8]> = sixty_owned[..57].iter().map(Vec::as_slice).collect();
        pairs.extend([&b"xx"[..], b"xxx", b"xxxx"]);
        assert_eq!(analyze_lengths(&pairs), SliceKeyAnalysisResult::General);
    }

    #[test]
    fn prefix_and_suffix_skip_and_break_behavior() {
        let bh = RandomState::default();

        // Keys differing at indices 0, 1, 2 where only index 0..1 is unique
        let prefix_break = ["A0X", "B1X", "C2Y", "D3Y"];
        assert_eq!(
            analyze_slice_keys(prefix_break.iter().map(|s| s.as_bytes()), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(0..1)
        );

        // 65-byte common prefix exceeds MAX_OFFSET_PROBES (64), so skipping prefix is required
        let mut long_prefix: Vec<Vec<u8>> = Vec::new();
        for i in 0..4u8 {
            let mut s = vec![b'a'; 67];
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
            let mut s = vec![b'a'; 64];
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
            let mut s = vec![b'a'; 25];
            s[0] = b'a' + (i / 2);
            s[23] = b'0' + (i / 2);
            s[24] = b'0' + (i % 2);
            equal_len.push(s);
        }
        assert_eq!(
            analyze_slice_keys(equal_len.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(23..25)
        );

        // Multi-byte subslice_len = 2 on short equal-length keys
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

        // Right-hand subslice at index 1 with suffix_len = 0
        let right_step = ["0A0", "0B0", "00C1", "00D1"];
        assert_eq!(
            analyze_slice_keys(right_step.iter().map(|s| s.as_bytes()), &bh),
            SliceKeyAnalysisResult::RightHandSubslice(1..2)
        );

        // Exact 64th probe in right-hand loop: min_len = 33 (33 left probes -> 31 left), unique at right index 30
        let mut right_exact: Vec<Vec<u8>> = Vec::new();
        for i in 0..4u8 {
            let len = 33 + usize::from(i / 2);
            let mut s = vec![b'a'; len];
            s[0] = b'a' + (i / 2);
            s[len - 1] = b'a' + (i / 2);
            s[len - 1 - 30] = b'0' + i;
            right_exact.push(s);
        }
        assert_eq!(
            analyze_slice_keys(right_exact.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::RightHandSubslice(30..31)
        );

        // Right-hand unique byte past probe budget (66th probe > 64): must fall back to a longer range
        let mut right_over_budget: Vec<Vec<u8>> = Vec::new();
        for i in 0..4u8 {
            let len = 35 + usize::from(i / 2);
            let mut s = vec![b'a'; len];
            s[0] = b'a' + (i / 2);
            s[len - 1] = b'a' + (i / 2);
            s[len - 1 - 30] = b'0' + i;
            right_over_budget.push(s);
        }
        assert_eq!(
            analyze_slice_keys(right_over_budget.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(0..8)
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
        // must return General.
        let owned: Vec<Vec<u8>> = (1..=19).map(|len| vec![b'a'; len]).chain([vec![b'b'; 19]]).collect();
        let refs: Vec<&[u8]> = owned.iter().map(Vec::as_slice).collect();
        assert_eq!(analyze_lengths(&refs), SliceKeyAnalysisResult::General);

        // Multiple mismatches in prefix (index 1 and index 2): the prefix ends at the first one.
        let prefix_keys: &[&[u8]] = &[b"a1z", b"a2y", b"a3z"];
        assert_eq!(
            analyze_slice_keys(prefix_keys.iter().copied(), &RandomState::default()),
            SliceKeyAnalysisResult::LeftHandSubslice(1..2)
        );

        // Keys 2, 3, 4 mismatch at right-indices (1..=4), (1..=3), (1..=2) respectively,
        // so suffix_len is 1. All 1-byte left subslices collide.
        let suffix_keys: &[&[u8]] = &[b"ppx1a", b"qqyya2a", b"ppyya3a", b"ppyya4a"];
        assert_eq!(
            analyze_slice_keys(suffix_keys.iter().copied(), &RandomState::default()),
            SliceKeyAnalysisResult::RightHandSubslice(1..2)
        );
    }

    #[test]
    fn extend_to_word_len_cases() {
        assert_eq!(extend_to_word_len(1..4, 10), 1..5);
        assert_eq!(extend_to_word_len(0..3, 4), 0..4);
        assert_eq!(extend_to_word_len(1..4, 4), 0..4);
        assert_eq!(extend_to_word_len(2..5, 5), 1..5);
        assert_eq!(extend_to_word_len(0..3, 3), 0..3);
        assert_eq!(extend_to_word_len(1..6, 10), 1..9);
        assert_eq!(extend_to_word_len(3..8, 8), 0..8);
        assert_eq!(extend_to_word_len(1..6, 7), 1..6);
        assert_eq!(extend_to_word_len(0..2, 10), 0..2);
    }

    #[cfg(any(feature = "emit", feature = "macros"))]
    #[test]
    fn unique_variants_do_not_tolerate_duplicates() {
        // the last two keys share the same first byte
        let keys: Vec<[u8; 3]> = (0..40u8).map(|i| [i.min(38), i % 2, 0xff]).collect();
        let keys: Vec<&[u8]> = keys.iter().map(<[u8; 3]>::as_slice).collect();
        let bh = RandomState::default();

        assert_eq!(
            analyze_slice_keys(keys.iter().copied(), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(0..1)
        );
        assert_eq!(find_unique_subslices(&keys, &bh), SliceKeyAnalysisResult::LeftHandSubslice(0..2));

        assert_eq!(find_byte_positions(&keys).map(|(p, c, _)| (p, c)), Some(([0, 0, 0, 0], 1)));
        assert_eq!(find_byte_positions_with(&keys, 0), Some(([0, 1, 0, 0], 2)));
    }

    #[test]
    fn min_useful_len_cases() {
        for (num_keys, expected) in [(0, 1), (1, 1), (2, 1), (256, 1), (257, 2), (65_536, 2), (65_537, 3)] {
            assert_eq!(min_useful_len(num_keys), expected, "{num_keys} keys");
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn long_keys_use_longer_subslices() {
        fn letters(state: &mut u64, len: usize) -> Vec<u8> {
            (0..len)
                .map(|_| {
                    *state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(1);
                    b'a' + ((*state >> 33) % 26) as u8
                })
                .collect()
        }

        fn padding(i: usize, len: usize) -> &'static [u8] {
            &[[b'a'; 80], [b'b'; 80]][i % 2][..len]
        }

        let bh = RandomState::default();
        let mut state = 1;

        // no 2-letter subslice will do, and there are too many of them to get to longer ones
        let keys: Vec<Vec<u8>> = (0..1000).map(|_| letters(&mut state, 80)).collect();
        assert_eq!(
            analyze_slice_keys(keys.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(0..4)
        );

        // all keys start with the same letters, and 4 more aren't enough
        let keys: Vec<Vec<u8>> = keys
            .iter()
            .enumerate()
            .map(|(i, key)| [b"start", padding(i, 4), key, padding(i, 4)].concat())
            .collect();
        assert_eq!(
            analyze_slice_keys(keys.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::LeftHandSubslice(5..13)
        );

        // only the ends are different
        let keys: Vec<Vec<u8>> = (0..1000)
            .map(|i| [padding(i, 80), &b"xy"[..i % 2], &letters(&mut state, 8), b"end"].concat())
            .collect();
        assert_eq!(
            analyze_slice_keys(keys.iter().map(Vec::as_slice), &bh),
            SliceKeyAnalysisResult::RightHandSubslice(3..7)
        );
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn prefers_words_when_one_byte_is_not_enough() {
        fn check(num: u16, expected: &SliceKeyAnalysisResult, make: impl Fn(u16) -> Vec<u8>) {
            let keys: Vec<Vec<u8>> = (0..num).map(make).collect();
            let analysis = analyze_slice_keys(keys.iter().map(Vec::as_slice), &RandomState::default());
            assert_eq!(&analysis, expected);
        }

        // a few keys which start with the same byte are fine
        check(260, &SliceKeyAnalysisResult::LeftHandSubslice(0..1), |i| {
            [&i.to_le_bytes()[..], b"------"].concat()
        });

        // 2 bytes would do, but hashing 4 is just as fast
        check(1000, &SliceKeyAnalysisResult::LeftHandSubslice(0..4), |i| {
            [&i.to_le_bytes()[..], b"------"].concat()
        });

        // this also works when the shortest keys have just 4 bytes
        check(1000, &SliceKeyAnalysisResult::LeftHandSubslice(0..4), |i| {
            [&i.to_le_bytes()[..], &b"---"[..2 + usize::from(i % 2)]].concat()
        });

        // there's no point in picking a range when it's the whole key
        check(1000, &SliceKeyAnalysisResult::General, |i| [i.to_le_bytes(), *b"--"].concat());

        // the first 4 bytes aren't enough, but the last ones are
        check(1000, &SliceKeyAnalysisResult::RightHandSubslice(0..4), |i| {
            format!("{}{i:04x}", if i % 2 == 0 { "" } else { "-" }).into_bytes()
        });
    }
}
