//! Implementation of inline perfect hash map.

use crate::hash_tables::InlinePerfectHashTable;
use crate::hashers::BridgeHasher;
use crate::maps::decl_macros::{
    common_primary_funcs, debug_trait_funcs, get_disjoint_mut_funcs, hash_primary_funcs, index_trait_funcs, into_iterator_trait_funcs,
    into_iterator_trait_mut_ref_funcs, into_iterator_trait_ref_funcs, len_trait_funcs, map_extras_trait_funcs, map_iteration_trait_funcs,
    map_query_trait_funcs, partial_eq_trait_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{KeyEq, Len, Map, MapExtras, MapIteration, MapQuery, StrBytesHasher};
use core::fmt::{Debug, Formatter, Result};
use core::ops::Index;
use equivalent::Equivalent;

#[cfg(feature = "serde")]
use {
    crate::maps::decl_macros::serialize_trait_funcs,
    serde::ser::SerializeMap,
    serde::{Serialize, Serializer},
};

/// A general-purpose map implemented using a perfect hash table.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
///
/// # Type Parameters
///
/// - `K`: The key type.
/// - `V`: The value type.
/// - `SZ`: The number of entries in the map.
/// - `NB`: The number of buckets that hash codes are divided into.
/// - `NT`: The number of tags, which is either `SZ`, or zero to do without them.
/// - `H`: The hasher to generate hash codes.
#[derive(Clone)]
pub struct InlinePerfectHashMap<K, V, const SZ: usize, const NB: usize, const NT: usize, H = BridgeHasher> {
    entries: InlinePerfectHashTable<(K, V), SZ, NB, NT>,
    hasher: H,
}

impl<K, V, const SZ: usize, const NB: usize, const NT: usize, H> InlinePerfectHashMap<K, V, SZ, NB, NT, H> {
    /// Creates a frozen map.
    #[must_use]
    pub const fn new_raw(table: InlinePerfectHashTable<(K, V), SZ, NB, NT>, hasher: H) -> Self {
        Self { entries: table, hasher }
    }

    hash_primary_funcs!();
    common_primary_funcs!(const_len, entries entries);
}

impl<K, V, Q, const SZ: usize, const NB: usize, const NT: usize, H> Map<K, V, Q> for InlinePerfectHashMap<K, V, SZ, NB, NT, H>
where
    Q: ?Sized + Equivalent<K>,
    H: KeyEq<Q, K>,
{
}

impl<K, V, Q, const SZ: usize, const NB: usize, const NT: usize, H> MapExtras<K, V, Q> for InlinePerfectHashMap<K, V, SZ, NB, NT, H>
where
    Q: ?Sized + Equivalent<K>,
    H: KeyEq<Q, K>,
{
    map_extras_trait_funcs!();
}

impl<K, V, Q, const SZ: usize, const NB: usize, const NT: usize, H> MapQuery<Q, V> for InlinePerfectHashMap<K, V, SZ, NB, NT, H>
where
    Q: ?Sized + Equivalent<K>,
    H: KeyEq<Q, K>,
{
    map_query_trait_funcs!();
}

impl<K, V, const SZ: usize, const NB: usize, const NT: usize, H> MapIteration<K, V> for InlinePerfectHashMap<K, V, SZ, NB, NT, H> {
    type Iterator<'a>
        = Iter<'a, K, V>
    where
        K: 'a,
        V: 'a,
        H: 'a;

    type KeyIterator<'a>
        = Keys<'a, K, V>
    where
        K: 'a,
        V: 'a,
        H: 'a;

    type ValueIterator<'a>
        = Values<'a, K, V>
    where
        K: 'a,
        V: 'a,
        H: 'a;

    type MutIterator<'a>
        = IterMut<'a, K, V>
    where
        K: 'a,
        V: 'a,
        H: 'a;

    type ValueMutIterator<'a>
        = ValuesMut<'a, K, V>
    where
        K: 'a,
        V: 'a,
        H: 'a;

    map_iteration_trait_funcs!();
}

impl<K, V, const SZ: usize, const NB: usize, const NT: usize, H> Len for InlinePerfectHashMap<K, V, SZ, NB, NT, H> {
    len_trait_funcs!();
}

impl<Q, K, V, const SZ: usize, const NB: usize, const NT: usize, H> Index<&Q> for InlinePerfectHashMap<K, V, SZ, NB, NT, H>
where
    Q: ?Sized + Equivalent<K>,
    H: KeyEq<Q, K>,
{
    index_trait_funcs!();
}

impl<K, V, const SZ: usize, const NB: usize, const NT: usize, H> IntoIterator for InlinePerfectHashMap<K, V, SZ, NB, NT, H> {
    into_iterator_trait_funcs!();
}

impl<'a, K, V, const SZ: usize, const NB: usize, const NT: usize, H> IntoIterator for &'a InlinePerfectHashMap<K, V, SZ, NB, NT, H> {
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V, const SZ: usize, const NB: usize, const NT: usize, H> IntoIterator for &'a mut InlinePerfectHashMap<K, V, SZ, NB, NT, H> {
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, MT, const SZ: usize, const NB: usize, const NT: usize, H> PartialEq<MT> for InlinePerfectHashMap<K, V, SZ, NB, NT, H>
where
    K: PartialEq,
    V: PartialEq,
    MT: MapQuery<K, V>,
    H: KeyEq<K, K>,
{
    partial_eq_trait_funcs!();
}

impl<K, V, const SZ: usize, const NB: usize, const NT: usize, H> Eq for InlinePerfectHashMap<K, V, SZ, NB, NT, H>
where
    K: Eq,
    V: Eq,
    H: KeyEq<K, K>,
{
}

impl<K, V, const SZ: usize, const NB: usize, const NT: usize, H> Debug for InlinePerfectHashMap<K, V, SZ, NB, NT, H>
where
    K: Debug,
    V: Debug,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<K, V, const SZ: usize, const NB: usize, const NT: usize, H> Serialize for InlinePerfectHashMap<K, V, SZ, NB, NT, H>
where
    K: Serialize,
    V: Serialize,
{
    serialize_trait_funcs!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_be_created_at_runtime() {
        let map = InlinePerfectHashMap::<_, _, 1, 1, 0, _>::new_raw(
            InlinePerfectHashTable::new_raw([0], [], [(1, 2)]),
            <BridgeHasher>::default(),
        );
        assert_eq!(map.get(&1), Some(&2));
        assert_eq!(map.get(&2), None);
    }
}
