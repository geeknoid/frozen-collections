//! Implements search over slices laid out as an implicit tree with large leaves.
//!
//! The inner nodes have `B` keys each and are laid out by level. The children of node `k` are the nodes `k * (B + 1) + 1` through
//! `k * (B + 1) + B + 1`, so there's no need for pointers. Children past the last inner node are leaves, which are stored after the
//! inner nodes and all have about the same size.
//!
//! Finding the right leaf takes comparisons which tell what comes first. These are costly for keys such as strings, and it's hard for
//! CPUs to predict their outcome. Within a leaf, it's enough to know whether keys are equal, which is much cheaper. So looking at more
//! keys that way is still a lot faster.

use core::cmp::Ordering;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// Describes how a slice is laid out.
#[derive(Clone, Debug, Default)]
pub(crate) struct SearchTree<const B: usize> {
    /// The number of keys in inner nodes.
    inner_len: usize,

    /// The size of most leaves.
    leaf_len: usize,

    /// The number of leaves at the start which have one more key.
    longer_leaves: usize,
}

impl<const B: usize> SearchTree<B> {
    /// Sorts the slice in-place, such that leaves have up to `max_leaf_len` keys.
    pub(crate) fn new<T>(sorted_entries: &mut [T], max_leaf_len: usize) -> Self {
        let len = sorted_entries.len();
        let mut num_nodes = 0;
        // #[gamma::skip(arith.sub_to_add, tag = "timeout", reason = "The search for the number of nodes never ends")]
        while len - num_nodes * B > (num_nodes * B + 1) * max_leaf_len {
            // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "The search for the number of nodes never ends")]
            // #[gamma::skip(literal.int_decrement, tag = "timeout", reason = "The search for the number of nodes never ends")]
            num_nodes += 1;
        }

        let inner_len = num_nodes * B;
        let num_leaves = inner_len + 1;
        let result = Self {
            inner_len,
            leaf_len: (len - inner_len) / num_leaves,
            longer_leaves: (len - inner_len) % num_leaves,
        };

        let mut slots = Vec::with_capacity(len);
        result.assign_slots(0, &mut slots);

        // slots[i] says where the entry currently at index i belongs, and every swap puts one entry where it belongs
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Once all other entries are where they belong, so is the first one")]
        for i in 0..len {
            while slots[i] != i {
                let slot = slots[i];
                debug_assert_ne!(slots[slot], slot, "two entries can't belong in the same slot");
                sorted_entries.swap(i, slot);
                // #[gamma::skip(stmt.delete_call, tag = "timeout", reason = "The loop never ends")]
                slots.swap(i, slot);
            }
        }

        result
    }

    /// Visits all slots in and below a node, in the order of their keys.
    fn assign_slots(&self, node: usize, slots: &mut Vec<usize>) {
        let first = node * B;
        if first >= self.inner_len {
            let (start, len) = self.leaf(first);
            slots.extend(start..start + len);
            return;
        }

        for i in 0..=B {
            self.assign_slots(node * (B + 1) + i + 1, slots);
            if i < B {
                slots.push(first + i);
            }
        }
    }

    /// Returns where a leaf starts and how many keys it has, given where the node would start if it was an inner one.
    #[inline]
    const fn leaf(&self, first: usize) -> (usize, usize) {
        let leaf = (first - self.inner_len) / B;
        let is_longer = leaf < self.longer_leaves;
        let longer_before = if is_longer { leaf } else { self.longer_leaves };
        (
            self.inner_len + leaf * self.leaf_len + longer_before,
            self.leaf_len + is_longer as usize,
        )
    }

    /// Searches for a given key.
    ///
    /// The slice must be the one which was passed to [`Self::new`].
    #[inline]
    pub(crate) fn find<'a, T>(&self, data: &'a [T], compare: impl Fn(&'a T) -> Ordering, eq: impl Fn(&'a T) -> bool) -> Option<usize> {
        // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "This just avoids needless work")]
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Looking at all entries finds the same one")]
        if self.inner_len == 0 {
            // there's a single leaf, no need to figure out which one to use
            return data.iter().position(eq);
        }

        let mut first = 0;
        while first < self.inner_len {
            let mut smaller = 0;
            // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "The slice always has all of the entries")]
            for entry in data.get(first..first + B)? {
                match compare(entry) {
                    Ordering::Less => smaller += 1,
                    Ordering::Equal => return Some(first + smaller),
                    Ordering::Greater => break,
                }
            }

            // node k starts at index k * B, and its children start at node k * (B + 1) + 1
            // #[gamma::skip(arith.mul_to_div, tag = "timeout", reason = "The search never gets to a leaf")]
            // #[gamma::skip(arith.add_to_sub, tag = "timeout", reason = "The search never gets to a leaf")]
            // #[gamma::skip(literal.int_decrement, tag = "timeout", reason = "The search never gets to a leaf")]
            // #[gamma::skip(arith.add_to_mul, tag = "timeout", reason = "The search never gets to a leaf")]
            first = first * (B + 1) + (smaller + 1) * B;
        }

        let (start, len) = self.leaf(first);
        // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "The slice always has all of the entries")]
        let leaf = data.get(start..start + len)?;
        leaf.iter().position(eq).map(|i| start + i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    fn check<const B: usize>(max_leaf_len: usize, lens: impl Iterator<Item = usize>) {
        for len in lens {
            let mut entries: Vec<usize> = (0..len).map(|i| i * 2 + 1).collect();
            let tree = SearchTree::<B>::new(&mut entries, max_leaf_len);
            for key in 0..=len * 2 {
                let expected = entries.iter().position(|x| *x == key);
                assert_eq!(expected.is_some(), key % 2 == 1);
                assert_eq!(tree.find(&entries, |x| x.cmp(&key), |x| *x == key), expected, "{key} out of {len}");
            }
        }
    }

    #[test]
    fn finds_every_entry() {
        let scale = if cfg!(miri) { 10 } else { 1 };
        check::<1>(1, 0..200 / scale);
        check::<2>(3, 0..300 / scale);
        check::<8>(32, (0..600).step_by(scale * scale));
        check::<8>(32, [3000 / scale].into_iter());
    }

    #[test]
    fn has_as_few_inner_nodes_as_possible() {
        let shape = |len| {
            let mut entries: Vec<usize> = (0..len).collect();
            let tree = SearchTree::<2>::new(&mut entries, 4);
            (tree.inner_len, tree.leaf_len, tree.longer_leaves)
        };

        assert_eq!(shape(0), (0, 0, 0));
        assert_eq!(shape(4), (0, 4, 0));
        assert_eq!(shape(5), (2, 1, 0));
        assert_eq!(shape(6), (2, 1, 1));
        assert_eq!(shape(14), (2, 4, 0));
        assert_eq!(shape(15), (4, 2, 1));
    }

    #[test]
    fn orders_as_few_keys_as_possible() {
        let mut entries: Vec<usize> = (0..14).collect();
        let tree = SearchTree::<2>::new(&mut entries, 4);
        assert_eq!(entries[..2], [4, 9]);

        for (key, expected) in [(0, 1), (4, 1), (5, 2), (9, 2), (13, 2)] {
            let count = Cell::new(0);
            let compare = |x: &usize| {
                count.set(count.get() + 1);
                x.cmp(&key)
            };
            assert!(tree.find(&entries, compare, |x| *x == key).is_some());
            assert_eq!(count.get(), expected, "{key}");
        }

        // a single leaf doesn't need any
        let mut entries = [3, 4, 5];
        let tree = SearchTree::<2>::new(&mut entries, 4);
        assert_eq!(
            tree.find(&entries, |_| unreachable!("there are no inner nodes"), |x| *x == 5),
            Some(2)
        );
    }
}
