//! Implementation of perfect hash map.

use crate::hash_tables::PerfectHashTable;
use crate::hashers::BridgeHasher;
use crate::maps::decl_macros::{
    common_primary_funcs, debug_trait_funcs, get_disjoint_mut_funcs, hash_primary_funcs, into_iterator_trait_funcs,
    into_iterator_trait_mut_ref_funcs, into_iterator_trait_ref_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{CollectionMagnitude, Hasher, KeyEq, SmallCollection, StrBytesHasher};
use crate::utils::DeduppedVec;
use core::fmt::{Debug, Formatter, Result};
use equivalent::Equivalent;

/// A map implemented using a perfect hash table.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
///
#[derive(Clone)]
pub struct PerfectHashMap<K, V, CM = SmallCollection, H = BridgeHasher> {
    entries: PerfectHashTable<(K, V), CM>,
    hasher: H,
}

impl<K, V, CM, H> PerfectHashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    /// Creates a frozen map, or gives everything back if the hash codes don't allow for perfect hashing.
    pub(crate) fn from_dedupped(entries: DeduppedVec<(K, V)>, hasher: H) -> core::result::Result<Self, (DeduppedVec<(K, V)>, H)>
    where
        H: Hasher<K>,
    {
        match PerfectHashTable::new(entries, |entry| hasher.hash_one(&entry.0)) {
            Ok(entries) => Ok(Self { entries, hasher }),
            Err(entries) => Err((entries, hasher)),
        }
    }

    hash_primary_funcs!();
    common_primary_funcs!(non_const_len, entries entries);
}

impl<K, V, CM, H> IntoIterator for PerfectHashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_funcs!();
}

impl<'a, K, V, CM, H> IntoIterator for &'a PerfectHashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V, CM, H> IntoIterator for &'a mut PerfectHashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, CM, H> Debug for PerfectHashMap<K, V, CM, H>
where
    K: Debug,
    V: Debug,
    CM: CollectionMagnitude,
{
    debug_trait_funcs!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::BytesHasher;
    use alloc::format;

    #[test]
    fn looks_up_bytes() {
        let entries = DeduppedVec::from_unique(vec![("a", 1), ("b", 2), ("c", 3)]);
        let mut map = PerfectHashMap::<_, _, SmallCollection, _>::from_dedupped(entries, <BytesHasher>::default())
            .ok()
            .unwrap();

        assert_eq!(map.get_bytes(b"b"), Some(&2));
        assert_eq!(map.get_bytes(b"d"), None);
        assert_eq!(map.get_key_value_bytes(b"c"), Some((&"c", &3)));
        assert_eq!(map.get_key_value_bytes(b"d"), None);
        assert!(map.contains_key_bytes(b"a"));
        assert!(!map.contains_key_bytes(b"d"));

        *map.get_bytes_mut(b"b").unwrap() += 10;
        assert_eq!(map.get_bytes_mut(b"d"), None);
        assert_eq!(map.get("b"), Some(&12));
    }

    #[test]
    fn iterates_and_formats() {
        let entries = DeduppedVec::from_unique(vec![(1, 2)]);
        let mut map = PerfectHashMap::<_, _>::from_dedupped(entries, <BridgeHasher>::default())
            .ok()
            .unwrap();

        for (_, value) in &mut map {
            *value += 1;
        }
        assert_eq!((&map).into_iter().collect::<Vec<_>>(), [(&1, &3)]);
        assert_eq!(format!("{map:?}"), "{1: 3}");
    }
}
