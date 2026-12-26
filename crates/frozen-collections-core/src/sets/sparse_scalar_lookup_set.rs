//! Implementation of sparse scalar lookup set backed by a 1-bit-per-key bitset.

use crate::maps::{IntoIter as MapIntoIter, Iter as MapIter};
use crate::sets::{IntoIter, Iter};
use crate::traits::Scalar;
use crate::utils::SortedAndDeduppedVec;
use alloc::vec;
use equivalent::Comparable;

#[cfg(not(feature = "std"))]
use alloc::boxed::Box;

/// A set whose values are a sparse range of values from a scalar, backed by a bitset.
#[derive(Clone)]
pub(crate) struct SparseScalarLookupSet<T> {
    min: usize,
    len_bits: usize,
    bits: Box<[u64]>,
    entries: Box<[(T, ())]>,
}

impl<T> SparseScalarLookupSet<T> {
    /// Creates a new frozen set from sorted, deduplicated entries.
    #[must_use]
    pub(crate) fn from_sorted_and_dedupped(entries: SortedAndDeduppedVec<(T, ())>) -> Self
    where
        T: Scalar,
    {
        if entries.is_empty() {
            return Self::default();
        }

        let min = entries[0].0.index();
        let max = entries[entries.len() - 1].0.index();
        let span = max.checked_sub(min).expect("keys must be sorted with min <= max");
        let len_bits = span.checked_add(1).expect("key range must not span the full usize space");
        let num_words = span / 64 + 1;
        let mut bits = vec![0u64; num_words];

        for entry in entries.iter() {
            let offset = entry.0.index().checked_sub(min).expect("key index must be >= min");
            bits[offset >> 6] |= 1u64 << (offset & 63);
        }

        Self {
            min,
            len_bits,
            bits: bits.into_boxed_slice(),
            entries: entries.into_boxed_slice(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn get<Q>(&self, value: &Q) -> Option<&T>
    where
        T: Scalar,
        Q: Scalar + Comparable<T>,
    {
        // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "Fast-path bitset check before binary search; missing keys still return None from binary_search_by.")]
        if self.contains(value) {
            // Entries are sorted by Ord, which custom scalars may define differently from their index order.
            self.entries
                .binary_search_by(|entry| value.compare(&entry.0).reverse())
                .ok()
                .map(|i| &self.entries[i].0)
        } else {
            None
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn contains<Q>(&self, value: &Q) -> bool
    where
        Q: Scalar + Comparable<T>,
    {
        let offset = value.index().wrapping_sub(self.min);
        if offset < self.len_bits {
            // SAFETY: offset < len_bits <= bits.len() * 64, so (offset >> 6) < self.bits.len().
            #[expect(unsafe_code, reason = "Bit word index validated against len_bits and bitset length")]
            let word = unsafe { *self.bits.get_unchecked(offset >> 6) };
            (word & (1u64 << (offset & 63))) != 0
        } else {
            false
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    #[inline]
    #[must_use]
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub(crate) fn iter(&self) -> Iter<'_, T> {
        Iter::new(MapIter::new(&self.entries))
    }

    #[must_use]
    pub(crate) fn into_iter(self) -> IntoIter<T> {
        IntoIter::new(MapIntoIter::new(self.entries))
    }
}

impl<T> Default for SparseScalarLookupSet<T> {
    fn default() -> Self {
        Self {
            min: 0,
            len_bits: 0,
            bits: Box::new([]),
            entries: Box::new([]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_default_bitset() {
        let empty = SparseScalarLookupSet::<usize>::from_sorted_and_dedupped(SortedAndDeduppedVec::new(Vec::new(), |a, b| a.0.cmp(&b.0)));
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.min, 0);
        assert_eq!(empty.len_bits, 0);
        assert!(empty.bits.is_empty());
        assert!(!empty.contains(&0));
        assert_eq!(empty.get(&0), None);
        assert_eq!(empty.iter().count(), 0);
        assert_eq!(empty.into_iter().count(), 0);
    }

    #[test]
    fn word_boundary_and_len_bits_invariants() {
        let entries_63 = SortedAndDeduppedVec::new(vec![(0_usize, ()), (63_usize, ())], |a, b| a.0.cmp(&b.0));
        let set_63 = SparseScalarLookupSet::from_sorted_and_dedupped(entries_63);
        assert_eq!(set_63.len_bits, 64);
        assert_eq!(set_63.bits.len(), 1);
        assert!(set_63.contains(&0));
        assert!(set_63.contains(&63));
        assert!(!set_63.contains(&64));

        let entries_64 = SortedAndDeduppedVec::new(vec![(0_usize, ()), (64_usize, ())], |a, b| a.0.cmp(&b.0));
        let set_64 = SparseScalarLookupSet::from_sorted_and_dedupped(entries_64);
        assert_eq!(set_64.len_bits, 65);
        assert_eq!(set_64.bits.len(), 2);
        assert!(set_64.contains(&0));
        assert!(set_64.contains(&64));
        assert!(!set_64.contains(&65));
    }

    #[test]
    fn lookup_across_multiple_words() {
        let entries = SortedAndDeduppedVec::new(vec![(10, ()), (12, ()), (74, ()), (140, ())], |a, b| a.0.cmp(&b.0));
        let set = SparseScalarLookupSet::from_sorted_and_dedupped(entries);
        assert_eq!(set.len(), 4);
        assert!(!set.is_empty());

        for k in [10, 12, 74, 140] {
            assert!(set.contains(&k));
            assert_eq!(set.get(&k), Some(&k));
        }
        for k in [9, 11, 73, 75, 139, 141] {
            assert!(!set.contains(&k));
            assert_eq!(set.get(&k), None);
        }

        let collected: Vec<i32> = set.iter().copied().collect();
        assert_eq!(collected, vec![10, 12, 74, 140]);
        let cloned = set.clone();
        assert_eq!(cloned.get(&74), Some(&74));
        assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![10, 12, 74, 140]);
    }

    /// A scalar ordered by rank first, so its `Ord` order differs from its index order.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct Ranked {
        rank: u8,
        index: usize,
    }

    impl Scalar for Ranked {
        fn index(&self) -> usize {
            self.index
        }
    }

    const RANKED: [Ranked; 4] = [
        Ranked { rank: 0, index: 0 },
        Ranked { rank: 1, index: 3 },
        Ranked { rank: 2, index: 1 },
        Ranked { rank: 3, index: 6 },
    ];

    #[test]
    fn get_finds_values_whose_order_differs_from_their_index() {
        let entries = SortedAndDeduppedVec::new(RANKED.map(|x| (x, ())).to_vec(), |a, b| a.0.cmp(&b.0));
        let set = SparseScalarLookupSet::from_sorted_and_dedupped(entries);
        for value in RANKED {
            assert!(set.contains(&value));
            assert_eq!(set.get(&value), Some(&value));
        }

        let missing = Ranked { rank: 4, index: 2 };
        assert!(!set.contains(&missing));
        assert_eq!(set.get(&missing), None);
    }
}
