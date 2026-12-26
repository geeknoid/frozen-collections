//! Implementation of inline sparse scalar lookup set.

use crate::maps::decl_macros::len_trait_funcs;
use crate::maps::{IntoIter as MapIntoIter, Iter as MapIter};
use crate::sets::decl_macros::{
    bitand_trait_funcs, bitor_trait_funcs, bitxor_trait_funcs, debug_trait_funcs, into_iterator_ref_trait_funcs, into_iterator_trait_funcs,
    partial_eq_trait_funcs, set_extras_trait_funcs, set_iteration_trait_funcs, set_query_trait_funcs, sub_trait_funcs,
};
use crate::sets::{IntoIter, Iter};
use crate::traits::{Len, Scalar, Set, SetExtras, SetIteration, SetOps, SetQuery};
use core::fmt::Debug;
use core::hash::Hash;
use core::ops::{BitAnd, BitOr, BitXor, Sub};
use equivalent::Comparable;

#[cfg(feature = "serde")]
use {
    crate::sets::decl_macros::serialize_trait_funcs,
    serde::ser::SerializeSeq,
    serde::{Serialize, Serializer},
};

/// A set whose values are a sparse range of scalars, backed by a 1-bit-per-key bitset.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
///
/// # Type Parameters
///
/// - `T`: The value type.
/// - `SZ`: The number of entries in the set.
/// - `WORDS`: The number of `u64` words in the bitset (`(max - min) / 64 + 1`).
#[derive(Clone)]
pub struct InlineSparseScalarLookupSet<T, const SZ: usize, const WORDS: usize> {
    min: usize,
    len_bits: usize,
    bits: [u64; WORDS],
    entries: [(T, ()); SZ],
}

impl<T, const SZ: usize, const WORDS: usize> InlineSparseScalarLookupSet<T, SZ, WORDS> {
    /// Creates a frozen set.
    ///
    /// # Panics
    ///
    /// Panics if `WORDS` is zero, if `min > max`, or if `(max - min) / 64 + 1` does not equal `WORDS`.
    ///
    /// # Expectations
    ///
    /// Callers must ensure:
    /// - Entries are sorted and deduplicated.
    #[must_use]
    pub const fn new_raw(sorted_and_dedupped_entries: [(T, ()); SZ], bits: [u64; WORDS], min: usize, max: usize) -> Self {
        assert!(WORDS > 0, "WORDS must be greater than zero");
        assert!(min <= max, "min must not exceed max");
        let span = max - min;
        assert!(span / 64 + 1 == WORDS, "range size must match bitset word count");
        let len_bits = span.checked_add(1).expect("range must not span the full usize space");

        Self {
            min,
            len_bits,
            bits,
            entries: sorted_and_dedupped_entries,
        }
    }

    #[doc = include_str!("../doc_snippets/get_from_set.md")]
    #[inline]
    #[must_use]
    pub fn get<Q>(&self, value: &Q) -> Option<&T>
    where
        T: Scalar,
        Q: Comparable<T> + Scalar,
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

    #[doc = include_str!("../doc_snippets/contains.md")]
    #[inline]
    #[must_use]
    pub fn contains<Q>(&self, value: &Q) -> bool
    where
        Q: Comparable<T> + Scalar,
    {
        let offset = value.index().wrapping_sub(self.min);
        if offset < self.len_bits {
            // SAFETY: offset < len_bits <= WORDS * 64, so (offset >> 6) < WORDS.
            #[expect(unsafe_code, reason = "Bit word index validated against len_bits and bitset length")]
            let word = unsafe { *self.bits.get_unchecked(offset >> 6) };
            (word & (1u64 << (offset & 63))) != 0
        } else {
            false
        }
    }

    #[doc = include_str!("../doc_snippets/iter.md")]
    #[must_use]
    pub fn iter(&self) -> Iter<'_, T> {
        Iter::new(MapIter::new(&self.entries))
    }

    #[must_use]
    fn into_iter(self) -> IntoIter<T> {
        IntoIter::new(MapIntoIter::new(self.entries.into()))
    }

    #[doc = include_str!("../doc_snippets/len.md")]
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    #[doc = include_str!("../doc_snippets/is_empty.md")]
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<T, Q, const SZ: usize, const WORDS: usize> Set<T, Q> for InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Scalar,
    Q: Comparable<T> + Scalar,
{
}

impl<T, Q, const SZ: usize, const WORDS: usize> SetExtras<T, Q> for InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Scalar,
    Q: Scalar + Comparable<T>,
{
    set_extras_trait_funcs!();
}

impl<T, Q, const SZ: usize, const WORDS: usize> SetQuery<Q> for InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    Q: Scalar + Comparable<T>,
{
    set_query_trait_funcs!();
}

impl<T, const SZ: usize, const WORDS: usize> SetIteration<T> for InlineSparseScalarLookupSet<T, SZ, WORDS> {
    type Iterator<'a>
        = Iter<'a, T>
    where
        T: 'a;

    set_iteration_trait_funcs!();
}

impl<T, const SZ: usize, const WORDS: usize> Len for InlineSparseScalarLookupSet<T, SZ, WORDS> {
    len_trait_funcs!();
}

impl<T, ST, const SZ: usize, const WORDS: usize> BitOr<&ST> for &InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Scalar + Hash,
    ST: Set<T>,
{
    bitor_trait_funcs!();
}

impl<T, ST, const SZ: usize, const WORDS: usize> BitAnd<&ST> for &InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Scalar + Hash,
    ST: Set<T>,
{
    bitand_trait_funcs!();
}

impl<T, ST, const SZ: usize, const WORDS: usize> BitXor<&ST> for &InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Scalar + Hash,
    ST: Set<T>,
{
    bitxor_trait_funcs!();
}

impl<T, ST, const SZ: usize, const WORDS: usize> Sub<&ST> for &InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Scalar + Hash,
    ST: Set<T>,
{
    sub_trait_funcs!();
}

impl<T, const SZ: usize, const WORDS: usize> IntoIterator for InlineSparseScalarLookupSet<T, SZ, WORDS> {
    into_iterator_trait_funcs!();
}

impl<'a, T, const SZ: usize, const WORDS: usize> IntoIterator for &'a InlineSparseScalarLookupSet<T, SZ, WORDS> {
    into_iterator_ref_trait_funcs!();
}

impl<T, ST, const SZ: usize, const WORDS: usize> PartialEq<ST> for InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Scalar,
    ST: SetQuery<T>,
{
    partial_eq_trait_funcs!();
}

impl<T, const SZ: usize, const WORDS: usize> Eq for InlineSparseScalarLookupSet<T, SZ, WORDS> where T: Scalar {}

impl<T, const SZ: usize, const WORDS: usize> Debug for InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Debug,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<T, const SZ: usize, const WORDS: usize> Serialize for InlineSparseScalarLookupSet<T, SZ, WORDS>
where
    T: Serialize,
{
    serialize_trait_funcs!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "WORDS must be greater than zero")]
    fn new_raw_panics_on_zero_words() {
        let _ = InlineSparseScalarLookupSet::<usize, 0, 0>::new_raw([], [], 0, 0);
    }

    #[test]
    #[should_panic(expected = "min must not exceed max")]
    fn new_raw_panics_on_min_gt_max() {
        let _ = InlineSparseScalarLookupSet::<usize, 0, 1>::new_raw([], [0], 5, 4);
    }

    #[test]
    #[should_panic(expected = "range size must match bitset word count")]
    fn new_raw_panics_on_word_count_mismatch() {
        let _ = InlineSparseScalarLookupSet::<usize, 1, 2>::new_raw([(1, ())], [1, 0], 1, 10);
    }

    #[test]
    fn get_and_contains_across_words() {
        let set = InlineSparseScalarLookupSet::<usize, 2, 2>::new_raw([(10, ()), (80, ())], [1, 1 << (70 - 64)], 10, 80);
        assert!(set.contains(&10));
        assert!(set.contains(&80));
        assert!(!set.contains(&9));
        assert!(!set.contains(&50));
        assert!(!set.contains(&81));
        assert_eq!(set.get(&10), Some(&10));
        assert_eq!(set.get(&80), Some(&80));
        assert_eq!(set.get(&50), None);

        let full_word = InlineSparseScalarLookupSet::<usize, 2, 1>::new_raw([(0, ()), (63, ())], [1 | (1 << 63)], 0, 63);
        assert!(full_word.contains(&0));
        assert!(full_word.contains(&63));
        assert!(!full_word.contains(&64));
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
        let set = InlineSparseScalarLookupSet::<_, 4, 1>::new_raw(RANKED.map(|x| (x, ())), [0b100_1011], 0, 6);
        for value in RANKED {
            assert!(set.contains(&value));
            assert_eq!(set.get(&value), Some(&value));
        }

        let missing = Ranked { rank: 4, index: 2 };
        assert!(!set.contains(&missing));
        assert_eq!(set.get(&missing), None);
    }
}
