//! Implementation of ordered search map.

use crate::maps::decl_macros::{
    debug_trait_funcs, get_disjoint_mut_funcs, index_trait_funcs, into_iterator_trait_funcs, into_iterator_trait_mut_ref_funcs,
    into_iterator_trait_ref_funcs, len_trait_funcs, map_extras_trait_funcs, map_iteration_trait_funcs, map_query_trait_funcs,
    ordered_search_primary_funcs, partial_eq_trait_funcs, split_primary_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{Len, Map, MapExtras, MapIteration, MapQuery};
use crate::utils::{SortedAndDeduppedVec, btree_layout, btree_search_by, eytzinger_layout, eytzinger_search_by};
use core::fmt::{Debug, Formatter, Result};
use core::mem::needs_drop;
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

/// The number of keys in each node of the B-tree layout.
const KEYS_PER_NODE: usize = 8;

/// With fewer entries than this, a B-tree layout doesn't pay off.
const MIN_BTREE_LEN: usize = 32;

/// A general-purpose map implemented using Eytzinger search, or B-tree search for larger maps whose keys are costly to compare.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/ord_warning.md")]
///
#[derive(Clone)]
pub struct OrderedSearchMap<K, V> {
    // Keys and values are kept apart so that searching only pulls keys into the cache.
    keys: Box<[K]>,

    // Always has the same length as `keys`, with the value for `keys[i]` at `values[i]`.
    values: Box<[V]>,
}

impl<K, V> OrderedSearchMap<K, V> {
    /// Creates a frozen map.
    #[must_use]
    pub fn new(entries: Vec<(K, V)>) -> Self
    where
        K: Ord,
    {
        let entries = SortedAndDeduppedVec::new(entries, |x, y| x.0.cmp(&y.0));
        Self::from_sorted_and_dedupped(entries)
    }

    /// Creates a frozen map.
    #[must_use]
    pub(crate) fn from_sorted_and_dedupped(entries: SortedAndDeduppedVec<(K, V)>) -> Self {
        let mut entries = entries.into_vec();
        if Self::use_btree(entries.len()) {
            btree_layout::<KEYS_PER_NODE, _>(&mut entries);
        } else {
            eytzinger_layout(&mut entries);
        }

        let (keys, values): (Vec<K>, Vec<V>) = entries.into_iter().unzip();
        Self {
            keys: keys.into_boxed_slice(),
            values: values.into_boxed_slice(),
        }
    }

    /// Whether a map with this many entries uses a B-tree layout rather than an Eytzinger layout.
    #[inline]
    const fn use_btree(len: usize) -> bool {
        // Keys which own memory, such as strings, are costly to compare and to pull into the cache. Other
        // keys tend to be made of numbers, which are so cheap to compare that Eytzinger search is faster.
        needs_drop::<K>() && len >= MIN_BTREE_LEN
    }

    ordered_search_primary_funcs!();

    #[inline]
    fn find_index<Q>(&self, key: &Q) -> Option<usize>
    where
        Q: ?Sized + Comparable<K>,
    {
        let compare = |k| key.compare(k).reverse();
        if Self::use_btree(self.keys.len()) {
            btree_search_by::<KEYS_PER_NODE, _>(&self.keys, compare)
        } else {
            eytzinger_search_by(&self.keys, compare)
        }
    }

    split_primary_funcs!(non_const_len);
}

impl<K, V> Default for OrderedSearchMap<K, V> {
    fn default() -> Self {
        Self {
            keys: Box::default(),
            values: Box::default(),
        }
    }
}

impl<K, V, Q> Map<K, V, Q> for OrderedSearchMap<K, V> where Q: ?Sized + Comparable<K> {}

impl<K, V, Q> MapExtras<K, V, Q> for OrderedSearchMap<K, V>
where
    Q: ?Sized + Comparable<K>,
{
    map_extras_trait_funcs!();
}

impl<K, V, Q> MapQuery<Q, V> for OrderedSearchMap<K, V>
where
    Q: ?Sized + Comparable<K>,
{
    map_query_trait_funcs!();
}

impl<K, V> MapIteration<K, V> for OrderedSearchMap<K, V> {
    type Iterator<'a>
        = Iter<'a, K, V>
    where
        K: 'a,
        V: 'a;

    type KeyIterator<'a>
        = Keys<'a, K, V>
    where
        K: 'a,
        V: 'a;

    type ValueIterator<'a>
        = Values<'a, K, V>
    where
        K: 'a,
        V: 'a;

    type MutIterator<'a>
        = IterMut<'a, K, V>
    where
        K: 'a,
        V: 'a;

    type ValueMutIterator<'a>
        = ValuesMut<'a, K, V>
    where
        K: 'a,
        V: 'a;

    map_iteration_trait_funcs!();
}

impl<K, V> Len for OrderedSearchMap<K, V> {
    len_trait_funcs!();
}

impl<Q, K, V> Index<&Q> for OrderedSearchMap<K, V>
where
    Q: ?Sized + Comparable<K>,
{
    index_trait_funcs!();
}

impl<K, V> IntoIterator for OrderedSearchMap<K, V> {
    into_iterator_trait_funcs!();
}

impl<'a, K, V> IntoIterator for &'a OrderedSearchMap<K, V> {
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V> IntoIterator for &'a mut OrderedSearchMap<K, V> {
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, MT> PartialEq<MT> for OrderedSearchMap<K, V>
where
    K: Ord,
    V: PartialEq,
    MT: MapQuery<K, V>,
{
    partial_eq_trait_funcs!();
}

impl<K, V> Eq for OrderedSearchMap<K, V>
where
    K: Ord,
    V: Eq,
{
}

impl<K, V> Debug for OrderedSearchMap<K, V>
where
    K: Debug,
    V: Debug,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<K, V> Serialize for OrderedSearchMap<K, V>
where
    K: Serialize,
    V: Serialize,
{
    serialize_trait_funcs!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    #[cfg(not(feature = "std"))]
    use alloc::string::String;

    #[test]
    fn finds_all_keys_whatever_the_layout() {
        for len in (0..200).step_by(if cfg!(miri) { 33 } else { 1 }) {
            let map: OrderedSearchMap<String, usize> = OrderedSearchMap::new((0..len).map(|i| (format!("{:03}", i * 2), i)).collect());
            for i in 0..len {
                assert_eq!(map.get(format!("{:03}", i * 2).as_str()), Some(&i));
                assert_eq!(map.get(format!("{:03}", i * 2 + 1).as_str()), None);
            }

            assert_eq!(map.get(""), None);
            assert_eq!(map.get("~"), None);
        }
    }

    #[test]
    fn picks_a_layout() {
        assert!(!OrderedSearchMap::<String, ()>::use_btree(MIN_BTREE_LEN - 1));
        assert!(OrderedSearchMap::<String, ()>::use_btree(MIN_BTREE_LEN));
        assert!(!OrderedSearchMap::<u128, ()>::use_btree(MIN_BTREE_LEN));
    }
}
