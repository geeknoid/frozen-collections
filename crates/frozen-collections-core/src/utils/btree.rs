//! Implements search over slices laid out as an implicit B-tree.
//!
//! This generalizes the Eytzinger layout to nodes with `B` keys rather than one. The children of node `k` are the nodes
//! `k * (B + 1) + 1` through `k * (B + 1) + B + 1`, so there's no need for pointers. Only the last node can have less than `B` keys.
//! Since keys which are compared one after the other tend to share a cache line, large collections suffer from fewer cache misses.
//!
//! Refer to this article for more information: [Static B-Trees](https://en.algorithmica.org/hpc/data-structures/s-tree/)

use core::cmp::Ordering;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// Sorts the slice in-place using the B-tree layout.
pub(crate) fn btree_layout<const B: usize, T>(sorted_entries: &mut [T]) {
    /// Visits all slots in and below a node, in the order of their keys.
    fn assign_slots<const B: usize>(node: usize, len: usize, slots: &mut Vec<usize>) {
        let first = node * B;
        // #[gamma::skip(relational.ge_to_gt, tag = "equivalent", reason = "a node which starts at len has no slots, and neither do the nodes below it")]
        if first >= len {
            return;
        }

        for i in 0..=B {
            let child = node * (B + 1) + i + 1;
            debug_assert!(child > node, "must make progress");
            assign_slots::<B>(child, len, slots);

            if i < B && first + i < len {
                debug_assert!(slots.len() < len, "must visit each slot once");
                slots.push(first + i);
            }
        }
    }

    let len = sorted_entries.len();
    let mut slots = Vec::with_capacity(len);
    assign_slots::<B>(0, len, &mut slots);

    // slots[i] says where the entry currently at index i belongs, and every swap puts one entry where it belongs
    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "once all other entries are where they belong, so is the first one")]
    for i in 0..len {
        while slots[i] != i {
            let slot = slots[i];
            debug_assert_ne!(slots[slot], slot, "two entries can't belong in the same slot");
            sorted_entries.swap(i, slot);
            // #[gamma::skip(stmt.delete_call, tag = "timeout", reason = "without updating the slots, the loop never ends")]
            slots.swap(i, slot);
        }
    }
}

/// Searches for a given key.
///
/// The slice must have been previously sorted with the [`btree_layout`] method, using the same `B`.
#[inline]
pub(crate) fn btree_search_by<'a, const B: usize, T: 'a>(data: &'a [T], f: impl Fn(&'a T) -> Ordering) -> Option<usize> {
    let mut first = 0;
    while let Some(rest) = data.get(first..)
        && !rest.is_empty()
    {
        let mut smaller = 0;
        for entry in rest.iter().take(B) {
            match f(entry) {
                Ordering::Less => smaller += 1,
                Ordering::Equal => return Some(first + smaller),
                Ordering::Greater => {
                    // #[gamma::skip(loop.break_to_continue, tag = "equivalent", reason = "the remaining keys in the node are greater too, so looking at them changes nothing")]
                    // #[gamma::skip(loop.delete_break, tag = "equivalent", reason = "the remaining keys in the node are greater too, so looking at them changes nothing")]
                    break;
                }
            }
        }

        // node k starts at index k * B, and its children start at node k * (B + 1) + 1
        let next = first * (B + 1) + (smaller + 1) * B;
        debug_assert!(next > first, "must make progress");
        // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "without moving to another node, the loop never ends")]
        first = next;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::eytzinger_layout;

    fn check<const B: usize>() {
        for len in (0..300_usize).step_by(if cfg!(miri) { 71 } else { 1 }) {
            let mut data: Vec<usize> = (0..len).map(|i| i * 2 + 1).collect();
            btree_layout::<B, _>(&mut data);

            for key in 0..=len * 2 {
                let expected = data.iter().position(|x| *x == key);
                assert_eq!(
                    btree_search_by::<B, _>(&data, |x| x.cmp(&key)),
                    expected,
                    "key={key}, len={len}, B={B}"
                );
            }
        }
    }

    #[test]
    fn finds_every_key() {
        check::<1>();
        check::<2>();
        check::<8>();
    }

    #[test]
    fn layout_matches_expected() {
        let mut data: Vec<i32> = (0..11).collect();
        btree_layout::<2, _>(&mut data);
        assert_eq!(data, [5, 8, 2, 4, 6, 7, 9, 10, 0, 1, 3]);
    }

    #[test]
    fn single_key_nodes_match_eytzinger() {
        for len in 0..100 {
            let mut btree: Vec<i32> = (0..len).collect();
            let mut eytzinger = btree.clone();
            btree_layout::<1, _>(&mut btree);
            eytzinger_layout(&mut eytzinger);
            assert_eq!(btree, eytzinger);
        }
    }
}
