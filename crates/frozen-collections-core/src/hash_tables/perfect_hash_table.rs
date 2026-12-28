use crate::hash_tables::Displacements;
use crate::utils::{DeduppedVec, branch};

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

/// A hash table where every hash code leads to a single entry.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
///
/// `TAGS` indicates whether to keep part of the hash code of each entry, which avoids nearly all comparisons that fail. This isn't
/// worth it for entries that are very cheap to compare.
#[derive(Clone)]
pub(crate) struct PerfectHashTable<T, const TAGS: bool> {
    displacements: Displacements,

    /// Empty if there are no tags. If `TAGS` isn't set, then only large tables have them, for lookups which are unlikely to find anything.
    tags: Box<[u8]>,

    pub(crate) entries: Box<[T]>,
}

/// Part of a hash code which is mostly unrelated to the entry it leads to. The lowest bits tend to be of poor quality.
#[inline]
#[expect(clippy::cast_possible_truncation, reason = "Only some of the bits are needed")]
pub(super) const fn tag(hash_code: u64) -> u8 {
    (hash_code >> u32::BITS) as u8
}

/// Returns the tag of each hash code, in the given order.
pub(super) fn tags(hash_codes: &[u64], order: &[u32]) -> Box<[u8]> {
    order.iter().map(|&index| tag(hash_codes[index as usize])).collect()
}

/// Puts items in the given order, which must mention each of them once.
pub(crate) fn reorder<T>(items: Vec<T>, order: &[u32]) -> Box<[T]> {
    let mut items: Vec<Option<T>> = items.into_iter().map(Some).collect();
    let result: Box<[T]> = order.iter().filter_map(|&index| items[index as usize].take()).collect();
    assert_eq!(result.len(), items.len(), "every item must be there once");
    result
}

/// With fewer entries than this, looking at tags first takes longer than comparing scalars right away.
const MIN_TAGGED_LEN: usize = 1 << 16;

impl<T, const TAGS: bool> PerfectHashTable<T, TAGS> {
    /// Creates a new hash table.
    ///
    /// This function assumes that there are no duplicates in the input vector.
    ///
    /// Gives the entries back if [`Displacements::new`] fails.
    pub(crate) fn new(entries: DeduppedVec<T>, hash: impl Fn(&T) -> u64) -> Result<Self, DeduppedVec<T>> {
        let hash_codes: Vec<u64> = entries.iter().map(hash).collect();
        let Some((displacements, order)) = Displacements::new(&hash_codes) else {
            return Err(entries);
        };

        Ok(Self {
            displacements,
            tags: if TAGS || entries.len() >= MIN_TAGGED_LEN {
                tags(&hash_codes, &order)
            } else {
                Box::default()
            },
            entries: reorder(entries.into_vec(), &order),
        })
    }

    #[inline]
    pub(crate) fn find_index(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<usize> {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        let (index, entry) = self.candidate(hash_code)?;
        branch(eq(entry), index)
    }

    /// Returns the only entry that may match, along with its index.
    #[inline]
    #[expect(unsafe_code, reason = "Indices are within bounds by construction")]
    fn candidate(&self, hash_code: u64) -> Option<(usize, &T)> {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        let index = self.displacements.index(hash_code);

        // SAFETY: There are as many tags as entries
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        if TAGS && unsafe { *self.tags.get_unchecked(index) } != tag(hash_code) {
            return None;
        }

        // SAFETY: Indices are always less than the number of entries
        Some((index, unsafe { self.entries.get_unchecked(index) }))
    }

    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    pub(crate) fn find(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<&T> {
        // SAFETY: Only valid indices are returned
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        self.find_index(hash_code, eq)
            .map(|index| unsafe { self.entries.get_unchecked(index) })
    }

    #[inline]
    pub(crate) fn contains(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> bool {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        self.candidate(hash_code).is_some_and(|(_, entry)| eq(entry))
    }

    /// Returns whether to look any further for an entry which is unlikely to be there.
    #[inline]
    pub(crate) fn may_contain(&self, hash_code: u64) -> bool {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        self.tags
            .get(self.displacements.index(hash_code))
            .is_none_or(|&other| other == tag(hash_code))
    }

    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    pub(crate) fn find_mut(&mut self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<&mut T> {
        // SAFETY: Only valid indices are returned
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        self.find_index(hash_code, eq)
            .map(|index| unsafe { self.entries.get_unchecked_mut(index) })
    }

    #[inline]
    pub(crate) const fn entries_mut(&mut self) -> &mut [T] {
        &mut self.entries
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use core::cell::Cell;

    const fn hash(value: u64) -> u64 {
        value.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    fn check<const TAGS: bool>() -> usize {
        let mut table = PerfectHashTable::<u64, TAGS>::new(DeduppedVec::from_unique((1..=100).collect()), |x| hash(*x))
            .ok()
            .unwrap();
        assert_eq!(table.len(), 100);
        assert_eq!(table.tags.len(), if TAGS { 100 } else { 0 });

        let comparisons = Cell::new(0);
        for mut value in 1..=1000 {
            let hash_code = hash(value);
            let eq = |x: &u64| {
                comparisons.set(comparisons.get() + 1);
                *x == value
            };
            let index = table.find_index(hash_code, eq);
            assert_eq!(index, table.entries.iter().position(|x| *x == value));
            assert_eq!(table.find(hash_code, |x| *x == value), (value <= 100).then_some(&value));
            assert_eq!(table.contains(hash_code, |x| *x == value), value <= 100);
            let expected = value;
            assert_eq!(table.find_mut(hash_code, |x| *x == expected), (value <= 100).then_some(&mut value));
        }

        table.entries_mut()[0] = 0;
        assert_eq!(table.entries[0], 0);
        comparisons.get()
    }

    #[test]
    fn finds_entries() {
        assert_eq!(check::<false>(), 1000);

        // 900 values are missing, and about one in 256 has the same tag as the entry at its index
        let comparisons = check::<true>();
        assert!((100..115).contains(&comparisons), "{comparisons}");
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and smaller tables use the same code")]
    fn large_tables_have_tags() {
        for len in [MIN_TAGGED_LEN - 1, MIN_TAGGED_LEN] {
            let values = 0..len as u64;
            let entries = DeduppedVec::from_unique(values.clone().collect());
            let table = PerfectHashTable::<u64, false>::new(entries, |x| hash(*x)).ok().unwrap();
            let has_tags = len == MIN_TAGGED_LEN;
            assert_eq!(table.tags.len(), if has_tags { len } else { 0 });
            assert!(values.clone().all(|x| table.may_contain(hash(x))));

            // only about one in 256 of the missing values has the same tag as the entry at its index
            let candidates = values.map(|x| hash(x + len as u64)).filter(|x| table.may_contain(*x)).count();
            assert!(if has_tags { candidates < len / 128 } else { candidates == len }, "{candidates}");
        }
    }

    #[test]
    fn gives_entries_back() {
        let entries = PerfectHashTable::<u64, false>::new(DeduppedVec::from_unique(vec![1, 2, 3]), |_| 1)
            .err()
            .unwrap();
        assert_eq!(entries.into_vec(), [1, 2, 3]);
    }

    #[test]
    fn reorders_items() {
        assert_eq!(*reorder(vec!['a', 'b', 'c'], &[2, 0, 1]), ['c', 'a', 'b']);
        assert_eq!(*tags(&[1 << 32, 0x1FF << 32, 7], &[2, 0, 1]), [0, 1, 0xFF]);
    }

    #[test]
    #[should_panic(expected = "every item must be there once")]
    fn rejects_incomplete_orders() {
        let _ = reorder(vec!['a', 'b', 'c'], &[2, 0, 2]);
    }
}
