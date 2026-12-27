//! Implementation of slice key analyzer.

use core::cmp::{max, min};
use core::hash::BuildHasher;
use core::ops::Range;
use hashbrown::HashSet as HashbrownSet;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// The number of keys per duplicate we tolerate, such that 5% duplicates are acceptable.
const ACCEPTABLE_DUPLICATE_RATIO: usize = 20;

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
    // constrain the amount of work we do in this code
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

    'probing: while subslice_len <= max_subslice_len {
        // For each index, get a uniqueness factor for the left-justified subslices.
        // If any is above our threshold, we're done.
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

/// Greedily selects 1 to 4 non-contiguous byte positions (combined with key length) that
/// achieve the acceptable collision rate for compile-time string collections when no
/// contiguous subslice works (e.g., mixed short/long keys or scattered differing bytes).
#[cfg(any(feature = "emit", feature = "macros", test))]
pub(crate) fn find_byte_positions(keys: &[&[u8]]) -> Option<([usize; 4], usize, u64)> {
    const MAGIC_MUL: u64 = 0x9E37_79B9_7F4A_7C15;

    find_byte_positions_with(keys, keys.len() / ACCEPTABLE_DUPLICATE_RATIO).map(|(positions, count)| (positions, count, MAGIC_MUL))
}

/// Greedily selects 1 to 4 non-contiguous byte positions (combined with key length), tolerating the given number of duplicates.
#[cfg(any(feature = "emit", feature = "macros", test))]
pub(crate) fn find_byte_positions_with(keys: &[&[u8]], acceptable: usize) -> Option<([usize; 4], usize)> {
    const MAX_POSITIONS: usize = 4;
    const MAX_CANDIDATE_OFFSET: usize = 64;

    let max_len = keys.iter().map(|k| k.len()).max()?;
    let max_offset = max_len.min(MAX_CANDIDATE_OFFSET);
    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "When max_offset <= 1, max_len <= 1, so round 0 either finds no position (max_len == 0) or fails count < max_len (1 < 1) and round 1 has no remaining position")]
    // #[gamma::skip(relational.le_to_lt, tag = "equivalent", reason = "When max_offset == 1, max_len == 1, so count < max_len (1 < 1) is always false and the loop returns None")]
    // #[gamma::skip(literal.int_decrement, tag = "equivalent", reason = "When max_offset == 1, max_len == 1, so count < max_len (1 < 1) is always false and the loop returns None")]
    if max_offset <= 1 {
        return None;
    }

    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Bits 32..64 and 33..64 are both disjoint from the 4 packed bytes (bits 0..32) and packed is only tested for equality in seen, so << 33 is equivalent for all keys shorter than 2^31 bytes")]
    let mut packed: Vec<u64> = keys.iter().map(|k| (k.len() as u64) << 32).collect();
    let mut seen = HashbrownSet::with_capacity(keys.len());

    let mut current_collisions = {
        let mut c = 0;
        for &v in &packed {
            if !seen.insert(v) {
                c += 1;
            }
        }
        c
    };

    let mut positions = [0usize; MAX_POSITIONS];
    let mut count = 0usize;

    for round in 0..MAX_POSITIONS {
        let shift = round * 8;
        let mut best_pos = None;
        let mut best_collisions = current_collisions;

        for pos in 0..max_offset {
            // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "Re-testing an already-selected position yields collisions == current_collisions >= best_collisions and never updates `best_pos`")]
            // #[gamma::skip(loop.delete_continue, tag = "equivalent", reason = "Re-testing an already-selected position yields collisions == current_collisions >= best_collisions and never updates `best_pos`")]
            if positions[..count].contains(&pos) {
                continue;
            }

            seen.clear();
            let mut collisions = 0;
            for (i, key) in keys.iter().enumerate() {
                // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Fallback only applies when key.len() <= position; keys of different lengths already differ in bits 32..64, so any constant fallback preserves equality in seen")]
                let b = u64::from(key.get(pos).copied().unwrap_or(0));
                if !seen.insert(packed[i] | (b << shift)) {
                    collisions += 1;
                    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "collisions only increases, so skipping this early exit still leaves collisions >= best_collisions")]
                    // #[gamma::skip(relational.ge_to_gt, tag = "equivalent", reason = "collisions only increases, so breaking at > instead of >= still leaves collisions >= best_collisions")]
                    // #[gamma::skip(loop.break_to_continue, tag = "equivalent", reason = "collisions only increases, so continuing instead of breaking still leaves collisions >= best_collisions")]
                    // #[gamma::skip(loop.delete_break, tag = "equivalent", reason = "collisions only increases, so omitting break still leaves collisions >= best_collisions")]
                    if collisions >= best_collisions {
                        break;
                    }
                }
            }

            if collisions < best_collisions {
                best_collisions = collisions;
                best_pos = Some(pos);
                // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "best_collisions is already 0, so no subsequent position can achieve collisions < 0")]
                // #[gamma::skip(loop.break_to_continue, tag = "equivalent", reason = "best_collisions is already 0, so no subsequent position can achieve collisions < 0")]
                // #[gamma::skip(loop.delete_break, tag = "equivalent", reason = "best_collisions is already 0, so no subsequent position can achieve collisions < 0")]
                if collisions == 0 {
                    break;
                }
            }
        }

        let pos = best_pos?;
        positions[count] = pos;
        count += 1;
        for (i, key) in keys.iter().enumerate() {
            // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Fallback only applies when key.len() <= position; keys of different lengths already differ in bits 32..64, so any constant fallback preserves equality in seen")]
            let b = u64::from(key.get(pos).copied().unwrap_or(0));
            packed[i] |= b << shift;
        }
        current_collisions = best_collisions;

        if current_collisions <= acceptable {
            if count < max_len {
                return Some((positions, count));
            }
            return None;
        }
    }

    None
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
        assert_eq!(analyze_subslices(keys, &RandomState::default(), 0), SliceKeyAnalysisResult::General);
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

        // 60 keys where 3 lengths are used twice: this is one too many, even though no length is used a lot
        let mut pairs: Vec<&[u8]> = sixty_owned[..57].iter().map(Vec::as_slice).collect();
        pairs.extend([&b"xx"[..], b"xxx", b"xxxx"]);
        assert_eq!(analyze_lengths(&pairs), SliceKeyAnalysisResult::General);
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

        // Right-hand unique byte past probe budget (66th probe > 64): must fall back to a longer range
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

    #[test]
    fn find_byte_positions_mixed_length_and_scattered() {
        const MAGIC_MUL: u64 = 0x9E37_79B9_7F4A_7C15;

        // Mixed short key ("x") + long shared-prefix keys: contiguous subslice fails, 1 byte at offset 26 succeeds.
        let mixed: &[&[u8]] = &[
            b"x",
            b"http://example.com/api/v1/users",
            b"http://example.com/api/v1/posts",
            b"http://example.com/api/v1/comments",
            b"http://example.com/api/v1/likes",
            b"http://example.com/api/v1/tags",
        ];
        assert_eq!(
            analyze_slice_keys(mixed.iter().copied(), &RandomState::default()),
            SliceKeyAnalysisResult::General
        );
        assert_eq!(find_byte_positions(mixed), Some(([26, 0, 0, 0], 1, MAGIC_MUL)));

        // Scattered differing bytes at non-contiguous offsets (2 and 6) in 8-byte keys:
        // 2 non-contiguous positions separate all 8 keys (strictly fewer than max_len = 8).
        let scattered: &[&[u8]] = &[
            b"aa0bbb0z",
            b"aa0bbb1z",
            b"aa1bbb0z",
            b"aa1bbb1z",
            b"aa2bbb0z",
            b"aa2bbb1z",
            b"aa3bbb0z",
            b"aa3bbb1z",
        ];
        assert_eq!(find_byte_positions(scattered), Some(([2, 6, 0, 0], 2, MAGIC_MUL)));

        // 1-byte keys (count == max_len) return None so BytesHasher handles them directly.
        assert_eq!(find_byte_positions(&[b"1", b"2", b"3", b"4"]), None);

        // 2-byte keys needing 1 position at offset 0 succeed (tests max_offset <= 1, position 0, and positions[..count]).
        assert_eq!(
            find_byte_positions(&[b"a0", b"b0", b"c0", b"d0"]),
            Some(([0, 0, 0, 0], 1, MAGIC_MUL))
        );

        // 2-byte keys needing both positions (count == max_len == 2) return None.
        assert_eq!(find_byte_positions(&[b"00", b"01", b"10", b"11"]), None);

        // Keys needing > 4 byte positions exhaust MAX_POSITIONS and return None.
        // Length 6 (even) ensures round 4 (shift = 32) would reduce collisions if MAX_POSITIONS were incremented.
        let many_bits: Vec<[u8; 6]> = (0..32u8)
            .map(|m| [m & 1, (m >> 1) & 1, (m >> 2) & 1, (m >> 3) & 1, (m >> 4) & 1, 0])
            .collect();
        let many_refs: Vec<&[u8]> = many_bits.iter().map(<[u8; 6]>::as_slice).collect();
        assert_eq!(find_byte_positions(&many_refs), None);

        // Empty or all-empty keys return None.
        assert_eq!(find_byte_positions(&[]), None);
        assert_eq!(find_byte_positions(&[b""]), None);
    }

    #[test]
    fn find_byte_positions_boundaries_and_packing() {
        const MAGIC_MUL: u64 = 0x9E37_79B9_7F4A_7C15;

        // MAX_CANDIDATE_OFFSET = 64: offset 63 is inspected, offset 64 is not.
        let at_63: Vec<Vec<u8>> = (0..4u8)
            .map(|i| {
                let mut k = alloc::vec![b'a'; 64];
                k[63] = i;
                k
            })
            .collect();
        let at_63_refs: Vec<&[u8]> = at_63.iter().map(Vec::as_slice).collect();
        assert_eq!(find_byte_positions(&at_63_refs), Some(([63, 0, 0, 0], 1, MAGIC_MUL)));

        let at_64: Vec<Vec<u8>> = (0..4u8)
            .map(|i| {
                let mut k = alloc::vec![b'a'; 65];
                k[64] = i;
                k
            })
            .collect();
        let at_64_refs: Vec<&[u8]> = at_64.iter().map(Vec::as_slice).collect();
        assert_eq!(find_byte_positions(&at_64_refs), None);

        // Length is encoded in packed (bits 32..64): keys with identical zero-padded bytes
        // at all offsets differ by length plus offset 0.
        let zero_padded: &[&[u8]] = &[b"a\0\0", b"a\0", b"a", b"b\0\0", b"b\0", b"b"];
        assert_eq!(find_byte_positions(zero_padded), Some(([0, 0, 0, 0], 1, MAGIC_MUL)));

        // All distinct lengths have 0 initial collisions, so no byte position reduces collisions.
        assert_eq!(find_byte_positions(&[b"aa", b"bbb", b"cccc"]), None);

        // 20 keys (acceptable = 1) with 1 unsolvable collision (two 65-byte keys differing only
        // at offset 64) and 18 unique lengths: initial current_collisions is 1, so no position in
        // 0..64 improves on it and None is returned.
        let mut one_unresolvable: Vec<Vec<u8>> = (3..=20).map(|len| alloc::vec![b'a'; len]).collect();
        let mut long_a = alloc::vec![b'a'; 65];
        let mut long_b = alloc::vec![b'a'; 65];
        long_a[64] = b'0';
        long_b[64] = b'1';
        one_unresolvable.push(long_a);
        one_unresolvable.push(long_b);
        let one_unresolvable_refs: Vec<&[u8]> = one_unresolvable.iter().map(Vec::as_slice).collect();
        assert_eq!(find_byte_positions(&one_unresolvable_refs), None);

        // Exact 4-position separation on odd-length (5) keys with 0x00/0x80 at position 3:
        // exercises all 4 rounds, non-zero shift in packed update, << 32 vs << 31, and round * 8 vs round * 9.
        let four_pos: Vec<[u8; 5]> = (0..16u8)
            .map(|m| [m & 1, (m >> 1) & 1, (m >> 2) & 1, if (m >> 3) & 1 != 0 { 0x80 } else { 0x00 }, 0])
            .collect();
        let four_pos_refs: Vec<&[u8]> = four_pos.iter().map(<[u8; 5]>::as_slice).collect();
        assert_eq!(find_byte_positions(&four_pos_refs), Some(([0, 1, 2, 3], 4, MAGIC_MUL)));

        // 2-position separation with bit 7 set in position 0 and bit 0 varying in position 1:
        // exercises round * 8 vs round * 7 (no bit overlap between round 0 and round 1).
        let high_bit: &[&[u8]] = &[b"\x00\x00x", b"\x00\x01x", b"\x80\x00x", b"\x80\x01x"];
        assert_eq!(find_byte_positions(high_bit), Some(([0, 1, 0, 0], 2, MAGIC_MUL)));

        // Position 0 reduces collisions from 3 to 1 (non-zero), while position 1 achieves 0 collisions:
        // must not break early on non-zero collisions.
        let best_after_partial: &[&[u8]] = &[b"a0x", b"a1x", b"b2x", b"c3x"];
        assert_eq!(find_byte_positions(best_after_partial), Some(([1, 0, 0, 0], 1, MAGIC_MUL)));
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
            alloc::format!("{}{i:04x}", if i % 2 == 0 { "" } else { "-" }).into_bytes()
        });
    }
}
