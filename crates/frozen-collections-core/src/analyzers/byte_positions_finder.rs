//! Search for the byte positions which tell keys apart.

use crate::analyzers::slice_key_analyzer::ACCEPTABLE_DUPLICATE_RATIO;
use hashbrown::HashSet as HashbrownSet;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// Greedily selects 1 to 4 non-contiguous byte positions (combined with key length) that
/// achieve the acceptable collision rate for compile-time string collections when no
/// contiguous subslice works (e.g., mixed short/long keys or scattered differing bytes).
pub(crate) fn find_byte_positions(keys: &[&[u8]]) -> Option<([usize; 4], usize, u64)> {
    const MAGIC_MUL: u64 = 0x9E37_79B9_7F4A_7C15;

    find_byte_positions_with(keys, keys.len() / ACCEPTABLE_DUPLICATE_RATIO).map(|(positions, count)| (positions, count, MAGIC_MUL))
}

/// Greedily selects 1 to 4 non-contiguous byte positions (combined with key length), tolerating the given number of duplicates.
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
    use crate::analyzers::slice_key_analyzer::{SliceKeyAnalysisResult, analyze_slice_keys};
    use alloc::vec;
    use foldhash::fast::RandomState;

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

        // 2-byte keys needing 1 position at offset 0 succeed.
        assert_eq!(
            find_byte_positions(&[b"a0", b"b0", b"c0", b"d0"]),
            Some(([0, 0, 0, 0], 1, MAGIC_MUL))
        );

        // 2-byte keys needing both positions (count == max_len == 2) return None.
        assert_eq!(find_byte_positions(&[b"00", b"01", b"10", b"11"]), None);

        // Keys needing > 4 byte positions exhaust MAX_POSITIONS and return None.
        // A fifth position would reduce the collisions.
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
                let mut k = vec![b'a'; 64];
                k[63] = i;
                k
            })
            .collect();
        let at_63_refs: Vec<&[u8]> = at_63.iter().map(Vec::as_slice).collect();
        assert_eq!(find_byte_positions(&at_63_refs), Some(([63, 0, 0, 0], 1, MAGIC_MUL)));

        let at_64: Vec<Vec<u8>> = (0..4u8)
            .map(|i| {
                let mut k = vec![b'a'; 65];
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
        let mut one_unresolvable: Vec<Vec<u8>> = (3..=20).map(|len| vec![b'a'; len]).collect();
        let mut long_a = vec![b'a'; 65];
        let mut long_b = vec![b'a'; 65];
        long_a[64] = b'0';
        long_b[64] = b'1';
        one_unresolvable.push(long_a);
        one_unresolvable.push(long_b);
        let one_unresolvable_refs: Vec<&[u8]> = one_unresolvable.iter().map(Vec::as_slice).collect();
        assert_eq!(find_byte_positions(&one_unresolvable_refs), None);

        // Exact 4-position separation on odd-length (5) keys with 0x00/0x80 at position 3.
        let four_pos: Vec<[u8; 5]> = (0..16u8)
            .map(|m| [m & 1, (m >> 1) & 1, (m >> 2) & 1, if (m >> 3) & 1 != 0 { 0x80 } else { 0x00 }, 0])
            .collect();
        let four_pos_refs: Vec<&[u8]> = four_pos.iter().map(<[u8; 5]>::as_slice).collect();
        assert_eq!(find_byte_positions(&four_pos_refs), Some(([0, 1, 2, 3], 4, MAGIC_MUL)));

        // 2-position separation with bit 7 set in position 0 and bit 0 varying in position 1.
        // The bits of both positions must not overlap.
        let high_bit: &[&[u8]] = &[b"\x00\x00x", b"\x00\x01x", b"\x80\x00x", b"\x80\x01x"];
        assert_eq!(find_byte_positions(high_bit), Some(([0, 1, 0, 0], 2, MAGIC_MUL)));

        // Position 0 reduces collisions from 3 to 1 (non-zero), while position 1 achieves 0 collisions:
        // must not break early on non-zero collisions.
        let best_after_partial: &[&[u8]] = &[b"a0x", b"a1x", b"b2x", b"c3x"];
        assert_eq!(find_byte_positions(best_after_partial), Some(([1, 0, 0, 0], 1, MAGIC_MUL)));
    }
}
