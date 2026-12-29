//! Duplicate removal utility functions for frozen collections.

use core::cmp::Ordering;
use core::ops::Index;
use hashbrown::{HashSet as HashbrownSet, HashTable as HashbrownTable};

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

pub(crate) struct DeduppedVec<T> {
    inner: Vec<T>,
}

impl<T> DeduppedVec<T> {
    /// Wraps entries which are known to be free of duplicates.
    pub(crate) const fn from_unique(entries: Vec<T>) -> Self {
        Self { inner: entries }
    }

    pub(crate) fn using_eq(mut entries: Vec<T>, cmp: impl Fn(&T, &T) -> bool) -> Self {
        let mut write = 0;
        for read in 0..entries.len() {
            let is_dupe = ((read + 1)..entries.len()).any(|j| cmp(&entries[read], &entries[j]));
            if !is_dupe {
                // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "entries.swap(i, i) is a no-op when write == read")]
                if write != read {
                    entries.swap(write, read);
                }
                write += 1;
            }
        }
        entries.truncate(write);

        Self { inner: entries }
    }

    #[cfg(any(feature = "emit", feature = "macros", test))]
    pub(crate) fn using_cmp(entries: Vec<T>, cmp: impl Fn(&T, &T) -> Ordering) -> Self {
        let v = SortedAndDeduppedVec::new(entries, cmp);
        Self { inner: v.inner }
    }

    pub(crate) fn using_hash(mut entries: Vec<T>, hasher: impl Fn(&T) -> u64, eq: impl Fn(&T, &T) -> bool) -> Self {
        if entries.len() >= 2 {
            let mut dupes = HashbrownSet::new();
            let mut keep = HashbrownTable::with_capacity(entries.len());
            for (index, value) in entries.iter().enumerate() {
                let hash = hasher(value);

                let r = keep.find_entry(hash, |other| eq(value, &entries[*other]));
                if let Ok(entry) = r {
                    _ = dupes.insert(*entry.get());
                    _ = entry.remove();
                }

                _ = keep.insert_unique(hash, index, |x| hasher(&entries[*x]));
            }

            // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "When dupes is empty, entries.retain keeps every element unchanged")]
            if !dupes.is_empty() {
                let mut index = 0;
                entries.retain(|_| {
                    let result = !dupes.contains(&index);
                    index += 1;
                    result
                });
            }
        }

        Self { inner: entries }
    }

    pub(crate) fn into_boxed_slice(self) -> Box<[T]> {
        self.inner.into()
    }

    pub(crate) fn into_vec(self) -> Vec<T> {
        self.inner
    }

    pub(crate) fn into_array<const N: usize>(self) -> [T; N] {
        self.inner
            .try_into()
            .unwrap_or_else(|_| unreachable!("cannot convert to array: length mismatch"))
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub(crate) const fn len(&self) -> usize {
        self.inner.len()
    }

    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &T> {
        self.inner.iter()
    }
}

impl<T> From<SortedAndDeduppedVec<T>> for DeduppedVec<T> {
    fn from(sorted_and_dedupped: SortedAndDeduppedVec<T>) -> Self {
        Self {
            inner: sorted_and_dedupped.inner,
        }
    }
}

pub(crate) struct SortedAndDeduppedVec<T> {
    inner: Vec<T>,
}

impl<T> SortedAndDeduppedVec<T> {
    pub(crate) fn new(mut entries: Vec<T>, cmp: impl Fn(&T, &T) -> Ordering) -> Self {
        // Under Miri, sort by indices to avoid Stacked Borrows violations when T
        // contains types with heap indirection (like Box<str>). Sorting entries
        // directly via sort_by causes the sort algorithm's internal raw pointer
        // moves to conflict with Box's deref borrows on heap allocations.
        #[cfg(miri)]
        {
            let mut indices: Vec<usize> = (0..entries.len()).collect();
            indices.sort_by(|&a, &b| cmp(&entries[a], &entries[b]));
            let mut slots: Vec<Option<T>> = entries.into_iter().map(Some).collect();
            entries = Vec::with_capacity(slots.len());
            for i in indices {
                entries.push(slots[i].take().expect("slot already taken during dedup reordering"));
            }
        }

        #[cfg(not(miri))]
        entries.sort_by(|x, y| cmp(x, y));

        let mut write = 0;
        // #[gamma::skip(literal.int_decrement, tag = "equivalent", reason = "At read == 0, write == 0 and `cmp(entries[0], entries[0]) == Equal`, so the iteration is a no-op")]
        let range = 1..entries.len();
        for read in range {
            if cmp(&entries[write], &entries[read]) != Ordering::Equal {
                write += 1;
            }
            // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "entries.swap(i, i) is a no-op when write == read")]
            if write != read {
                entries.swap(write, read);
            }
        }
        entries.truncate(write + 1);

        Self { inner: entries }
    }

    pub(crate) fn into_boxed_slice(self) -> Box<[T]> {
        self.inner.into()
    }

    pub(crate) fn into_vec(self) -> Vec<T> {
        self.inner
    }

    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &T> {
        self.inner.iter()
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub(crate) const fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<T> Index<usize> for SortedAndDeduppedVec<T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.inner[index]
    }
}

/// Returns whether any two values are the same according to a function (assumes `values` is a relatively small array).
pub(crate) fn has_duplicates<T>(values: &[T], same: impl Fn(&T, &T) -> bool) -> bool {
    // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "When i == 0, the inner loop 0..0 executes zero times")]
    let range = 0..values.len();
    for i in range {
        for j in 0..i {
            if same(&values[j], &values[i]) {
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use core::cell::Cell;

    #[test]
    fn test_slow_dedup_by_keep_last_no_duplicates() {
        let vec = vec![(1, "one"), (2, "two"), (3, "three")];
        let entries = DeduppedVec::using_eq(vec, |x, y| x.0.eq(&y.0));
        assert_eq!(entries.inner, vec![(1, "one"), (2, "two"), (3, "three")]);
    }

    #[test]
    fn test_slow_dedup_by_keep_last_with_duplicates() {
        let vec = vec![
            (1, "one"),
            (2, "two"),
            (2, "two duplicate"),
            (3, "three"),
            (3, "three duplicate"),
            (3, "three last"),
        ];

        let entries = DeduppedVec::using_eq(vec, |x, y| x.0.eq(&y.0));
        assert_eq!(entries.inner, vec![(1, "one"), (2, "two duplicate"), (3, "three last")]);
    }

    #[test]
    fn test_slow_dedup_by_keep_last_empty_vector() {
        let vec: Vec<(u32, &str)> = Vec::new();
        let entries = DeduppedVec::using_eq(vec, |x, y| x.0.eq(&y.0));
        assert_eq!(entries.inner, [] as [(u32, &str); 0]);
    }

    #[test]
    fn test_slow_dedup_by_key_keep_last_all_same_entries() {
        let vec = vec![(1, "one"), (1, "one duplicate"), (1, "one last")];
        let entries = DeduppedVec::using_eq(vec, |x, y| x.0.eq(&y.0));
        assert_eq!(entries.inner, vec![(1, "one last")]);
    }

    #[test]
    fn test_find_duplicate_no_duplicates() {
        let vec = vec![1, 2, 3];
        assert!(!has_duplicates(&vec, |x, y| x == y));
    }

    #[test]
    fn test_find_duplicate_with_duplicates() {
        let vec = vec![1, 2, 2, 3];
        assert!(has_duplicates(&vec, |x, y| x == y));
    }

    #[test]
    fn test_find_duplicate_empty_slice() {
        let vec: Vec<i32> = Vec::new();
        assert!(!has_duplicates(&vec, |x, y| x == y));
    }

    #[test]
    fn test_find_duplicate_all_same_entries() {
        let vec = vec![1, 1, 1];
        assert!(has_duplicates(&vec, |x, y| x == y));
    }

    #[test]
    fn test_find_duplicate_by() {
        let same = |x: &i32, y: &i32| x.abs() == y.abs();
        assert!(has_duplicates(&[1, 2, -1], same));
        assert!(!has_duplicates(&[1, 2, -3], same));
    }

    #[test]
    fn test_using_hash_skips_hashing_for_single_entry_and_dedups_two() {
        let hash_calls = Cell::new(0usize);
        let hasher = |&(k, _): &(u64, &str)| {
            hash_calls.set(hash_calls.get() + 1);
            k
        };
        let single = DeduppedVec::using_hash(vec![(1, "one")], hasher, |a, b| a.0 == b.0);
        assert_eq!(single.into_vec(), vec![(1, "one")]);
        assert_eq!(hash_calls.get(), 0);

        let pair = DeduppedVec::using_hash(vec![(1u64, "first"), (1u64, "second")], hasher, |a, b| a.0 == b.0);
        assert_eq!(pair.into_vec(), vec![(1, "second")]);
        assert_eq!(hash_calls.get(), 2);
    }

    #[test]
    fn test_sorted_and_dedupped_pair_and_single() {
        let empty = SortedAndDeduppedVec::new(Vec::<(i32, &str)>::new(), |a, b| a.0.cmp(&b.0));
        assert_eq!(empty.into_vec(), vec![]);

        let single = SortedAndDeduppedVec::new(vec![(1, "one")], |a, b| a.0.cmp(&b.0));
        assert_eq!(single.into_vec(), vec![(1, "one")]);

        let pair = SortedAndDeduppedVec::new(vec![(1, "first"), (1, "second")], |a, b| a.0.cmp(&b.0));
        assert_eq!(pair.into_vec(), vec![(1, "second")]);
    }
}
