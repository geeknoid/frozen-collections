//! Implementation of sparse scalar lookup map.

use crate::maps::decl_macros::{
    common_primary_funcs, debug_trait_funcs, get_disjoint_mut_funcs, index_trait_funcs, into_iterator_trait_funcs,
    into_iterator_trait_mut_ref_funcs, into_iterator_trait_ref_funcs, len_trait_funcs, map_extras_trait_funcs, map_iteration_trait_funcs,
    map_query_trait_funcs, partial_eq_trait_funcs, sparse_scalar_lookup_primary_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{CollectionMagnitude, LargeCollection, Len, Map, MapExtras, MapIteration, MapQuery, Scalar};
use crate::utils::SortedAndDeduppedVec;
use alloc::vec;
use core::fmt::{Debug, Formatter, Result};
use core::ops::Index;
use equivalent::Comparable;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

#[cfg(feature = "serde")]
use {
    crate::maps::decl_macros::serialize_trait_funcs,
    serde::ser::SerializeMap,
    serde::{Serialize, Serializer},
};

/// A map whose keys are a sparse range of values from a scalar.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
///
/// # Type Parameters
///
/// - `K`: The key type.
/// - `V`: The value type.
/// - `CM`: The magnitude of the map, one of [`SmallCollection`](crate::traits::SmallCollection),
///   [`MediumCollection`](crate::traits::MediumCollection), or [`LargeCollection`].
#[derive(Clone)]
pub struct SparseScalarLookupMap<K, V, CM = LargeCollection> {
    min: usize,
    max: usize,
    lookup: Box<[CM]>,
    entries: Box<[(K, V)]>,
}

impl<K, V> SparseScalarLookupMap<K, V, LargeCollection> {
    /// Creates a new `SparseScalarLookupMap` from a list of entries using [`LargeCollection`] indices.
    #[must_use]
    pub fn new(entries: Vec<(K, V)>) -> Self
    where
        K: Scalar,
    {
        Self::with_magnitude(entries)
    }
}

impl<K, V, CM> SparseScalarLookupMap<K, V, CM>
where
    CM: CollectionMagnitude,
{
    /// Creates a new `SparseScalarLookupMap` from a list of entries using an explicit [`CollectionMagnitude`].
    #[must_use]
    pub fn with_magnitude(entries: Vec<(K, V)>) -> Self
    where
        K: Scalar,
    {
        let entries = SortedAndDeduppedVec::new(entries, |x, y| x.0.cmp(&y.0));
        if entries.is_empty() {
            return Self::default();
        }

        Self::from_sorted_and_dedupped(entries)
    }

    /// Creates a new frozen map.
    #[must_use]
    pub(crate) fn from_sorted_and_dedupped(entries: SortedAndDeduppedVec<(K, V)>) -> Self
    where
        K: Scalar,
    {
        assert!(entries.len() <= CM::MAX_CAPACITY, "too many entries for collection magnitude");

        let min = entries[0].0.index();
        let max = entries[entries.len() - 1].0.index();
        let span = max.checked_sub(min).expect("keys must be sorted with min <= max");
        let count = span.checked_add(1).expect("key range must not span the full usize space");

        let mut lookup = vec![CM::ZERO; count];

        for (i, entry) in entries.iter().enumerate() {
            let index_in_lookup = entry.0.index().checked_sub(min).expect("key index must be >= min");
            let index_in_entries = CM::try_from(i + 1).ok().expect("entry index fits in collection magnitude");
            lookup[index_in_lookup] = index_in_entries;
        }

        Self {
            min,
            max,
            lookup: lookup.into_boxed_slice(),
            entries: entries.into_boxed_slice(),
        }
    }

    sparse_scalar_lookup_primary_funcs!();
    common_primary_funcs!(non_const_len, entries);
}

impl<K, V, CM> Default for SparseScalarLookupMap<K, V, CM> {
    fn default() -> Self {
        Self {
            // min > max indicates an empty map
            // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "any min > max makes index >= self.min && index <= self.max always false for all usize values")]
            min: 1,
            max: 0,
            lookup: Box::new([]),
            entries: Box::new([]),
        }
    }
}

impl<K, V, Q, CM> Map<K, V, Q> for SparseScalarLookupMap<K, V, CM>
where
    Q: Scalar + Comparable<K>,
    CM: CollectionMagnitude,
{
}

impl<K, V, Q, CM> MapExtras<K, V, Q> for SparseScalarLookupMap<K, V, CM>
where
    Q: Scalar + Comparable<K>,
    CM: CollectionMagnitude,
{
    map_extras_trait_funcs!();
}

impl<K, V, Q, CM> MapQuery<Q, V> for SparseScalarLookupMap<K, V, CM>
where
    Q: Scalar + Comparable<K>,
    CM: CollectionMagnitude,
{
    map_query_trait_funcs!();
}

impl<K, V, CM> MapIteration<K, V> for SparseScalarLookupMap<K, V, CM>
where
    CM: CollectionMagnitude,
{
    type Iterator<'a>
        = Iter<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a;

    type KeyIterator<'a>
        = Keys<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a;

    type ValueIterator<'a>
        = Values<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a;

    type MutIterator<'a>
        = IterMut<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a;

    type ValueMutIterator<'a>
        = ValuesMut<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a;

    map_iteration_trait_funcs!();
}

impl<K, V, CM> Len for SparseScalarLookupMap<K, V, CM>
where
    CM: CollectionMagnitude,
{
    len_trait_funcs!();
}

impl<K, V, Q, CM> Index<&Q> for SparseScalarLookupMap<K, V, CM>
where
    Q: Comparable<K> + Scalar,
    CM: CollectionMagnitude,
{
    index_trait_funcs!();
}

impl<K, V, CM> IntoIterator for SparseScalarLookupMap<K, V, CM>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_funcs!();
}

impl<'a, K, V, CM> IntoIterator for &'a SparseScalarLookupMap<K, V, CM>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V, CM> IntoIterator for &'a mut SparseScalarLookupMap<K, V, CM>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, MT, CM> PartialEq<MT> for SparseScalarLookupMap<K, V, CM>
where
    K: Scalar,
    V: PartialEq,
    MT: MapQuery<K, V>,
    CM: CollectionMagnitude,
{
    partial_eq_trait_funcs!();
}

impl<K, V, CM> Eq for SparseScalarLookupMap<K, V, CM>
where
    K: Scalar,
    V: Eq,
    CM: CollectionMagnitude,
{
}

impl<K, V, CM> Debug for SparseScalarLookupMap<K, V, CM>
where
    K: Debug,
    V: Debug,
    CM: CollectionMagnitude,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<K, V, CM> Serialize for SparseScalarLookupMap<K, V, CM>
where
    K: Serialize + Scalar,
    V: Serialize,
    CM: CollectionMagnitude,
{
    serialize_trait_funcs!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::{MediumCollection, SmallCollection};

    #[test]
    fn test_sparse_lookup() {
        let entries = vec![(1, "a"), (10, "b"), (100, "c"), (1000, "d")];
        let map: SparseScalarLookupMap<usize, &str, SmallCollection> = SparseScalarLookupMap::with_magnitude(entries.clone());

        assert_eq!(map.get(&1), Some(&"a"));
        assert_eq!(map.get(&10), Some(&"b"));
        assert_eq!(map.get(&100), Some(&"c"));
        assert_eq!(map.get(&1000), Some(&"d"));

        assert_eq!(map.lookup.len(), 1000);
        assert_eq!(map.get(&0), None);
        assert_eq!(map.get(&2), None);
        assert_eq!(map.get(&999), None);
        assert_eq!(map.get(&1001), None);

        let medium: SparseScalarLookupMap<usize, &str, MediumCollection> = SparseScalarLookupMap::with_magnitude(entries.clone());
        assert_eq!(medium.get(&1000), Some(&"d"));

        let inferred = SparseScalarLookupMap::new(entries);
        assert_eq!(inferred.get(&1000), Some(&"d"));
    }

    #[test]
    fn default_empty_rejects_zero_and_one() {
        let empty = SparseScalarLookupMap::<usize, u8>::default();
        assert!(!empty.contains_key(&0));
        assert!(!empty.contains_key(&1));
        assert_eq!(empty.get(&0), None);
        assert_eq!(empty.get(&1), None);
    }

    #[test]
    fn with_magnitude_accepts_max_capacity() {
        let entries: Vec<(usize, usize)> = (0..SmallCollection::MAX_CAPACITY).map(|i| (i * 2, i)).collect();
        let map: SparseScalarLookupMap<usize, usize, SmallCollection> = SparseScalarLookupMap::with_magnitude(entries);
        assert_eq!(map.len(), SmallCollection::MAX_CAPACITY);
        assert_eq!(map.get(&0), Some(&0));
    }

    #[test]
    #[should_panic(expected = "too many entries for collection magnitude")]
    fn with_magnitude_panics_before_allocating_when_exceeding_capacity() {
        let mut entries: Vec<(usize, ())> = (0..SmallCollection::MAX_CAPACITY).map(|i| (i, ())).collect();
        entries.push((1_000_000_000, ()));
        let _: SparseScalarLookupMap<usize, (), SmallCollection> = SparseScalarLookupMap::with_magnitude(entries);
    }
}
