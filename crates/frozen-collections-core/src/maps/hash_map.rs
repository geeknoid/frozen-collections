//! Implementation of hash map.

use crate::hash_tables::HashTable;
use crate::hashers::BridgeHasher;
use crate::maps::decl_macros::{
    common_primary_funcs, debug_trait_funcs, get_disjoint_mut_funcs, hash_primary_funcs, index_trait_funcs, into_iterator_trait_funcs,
    into_iterator_trait_mut_ref_funcs, into_iterator_trait_ref_funcs, len_trait_funcs, map_extras_trait_funcs, map_iteration_trait_funcs,
    map_query_trait_funcs, partial_eq_trait_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{CollectionMagnitude, Hasher, KeyEq, Len, Map, MapExtras, MapIteration, MapQuery, SmallCollection, StrBytesHasher};
use crate::utils::DeduppedVec;
use core::fmt::{Debug, Formatter, Result};
use core::ops::Index;
use equivalent::Equivalent;

#[cfg(not(feature = "std"))]
use {alloc::string::String, alloc::vec::Vec};

#[cfg(feature = "serde")]
use {
    crate::maps::decl_macros::serialize_trait_funcs,
    serde::ser::SerializeMap,
    serde::{Serialize, Serializer},
};

/// A general-purpose map implemented using a hash table.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
///
pub struct HashMap<K, V, CM = SmallCollection, H = BridgeHasher> {
    entries: HashTable<(K, V), CM>,
    hasher: H,
}

impl<K, V, CM, H> HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    /// Creates a frozen map.
    ///
    /// # Errors
    ///
    /// Fails if the number of entries in the vector, after deduplication, exceeds the
    /// magnitude of the collection as specified by the `CM` generic argument.
    pub fn with_hasher(entries: Vec<(K, V)>, hasher: H) -> core::result::Result<Self, String>
    where
        K: Eq,
        H: Hasher<K>,
    {
        let entries = DeduppedVec::using_hash(entries, |x| hasher.hash_one(&x.0), |x, y| x.0 == y.0);
        Self::from_dedupped(entries, hasher)
    }

    /// Creates a frozen map.
    ///
    /// # Errors
    ///
    /// Fails if the number of entries in the vector, after deduplication, exceeds the
    /// magnitude of the collection as specified by the `CM` generic argument.
    pub(crate) fn from_dedupped(entries: DeduppedVec<(K, V)>, hasher: H) -> core::result::Result<Self, String>
    where
        H: Hasher<K>,
    {
        Self::from_dedupped_with_num_hash_slots(entries, hasher, None)
    }

    /// Creates a frozen map with a specific number of hash slots, or with a suitable number if `None`.
    ///
    /// # Errors
    ///
    /// Fails if the number of entries in the vector exceeds the magnitude of the collection as
    /// specified by the `CM` generic argument.
    pub(crate) fn from_dedupped_with_num_hash_slots(
        entries: DeduppedVec<(K, V)>,
        hasher: H,
        num_hash_slots: Option<usize>,
    ) -> core::result::Result<Self, String>
    where
        H: Hasher<K>,
    {
        let c = &hasher;
        let h = |entry: &(K, V)| c.hash_one(&entry.0);
        Ok(Self {
            entries: HashTable::<(K, V), CM>::with_num_hash_slots(entries, h, num_hash_slots)?,
            hasher,
        })
    }

    /// Returns whether lookups are slow because the hasher doesn't suit the keys.
    pub(crate) fn has_clumps(&self) -> bool {
        self.entries.has_clumps()
    }

    pub(crate) fn into_dedupped(self) -> DeduppedVec<(K, V)> {
        DeduppedVec::from_unique(self.entries.entries.into_vec())
    }

    /// Creates a map with the same entries, but using another hasher.
    pub(crate) fn with_other_hasher<H2>(self, hasher: H2) -> HashMap<K, V, CM, H2>
    where
        H2: Hasher<K>,
    {
        HashMap::from_dedupped(self.into_dedupped(), hasher).unwrap_or_else(|_| unreachable!("the number of entries didn't change"))
    }

    #[cfg(test)]
    pub(crate) fn has_collisions(&self) -> bool {
        self.entries.has_collisions()
    }

    hash_primary_funcs!();
    common_primary_funcs!(non_const_len, entries entries);
}

impl<K, V, CM, H> Clone for HashMap<K, V, CM, H>
where
    K: Clone,
    V: Clone,
    CM: CollectionMagnitude,
    H: Clone,
{
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            hasher: self.hasher.clone(),
        }
    }
}

impl<K, V, CM, H> Default for HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
    H: Default,
{
    fn default() -> Self {
        Self {
            entries: HashTable::default(),
            hasher: H::default(),
        }
    }
}

impl<K, V, Q, CM, H> Map<K, V, Q> for HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
    Q: ?Sized + Equivalent<K>,
    H: KeyEq<Q, K>,
{
}

impl<K, V, Q, CM, H> MapExtras<K, V, Q> for HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
    Q: ?Sized + Equivalent<K>,
    H: KeyEq<Q, K>,
{
    map_extras_trait_funcs!();
}

impl<K, V, Q, CM, H> MapQuery<Q, V> for HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
    Q: ?Sized + Equivalent<K>,
    H: KeyEq<Q, K>,
{
    map_query_trait_funcs!();
}

impl<K, V, CM, H> MapIteration<K, V> for HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    type Iterator<'a>
        = Iter<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a,
        H: 'a;

    type KeyIterator<'a>
        = Keys<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a,
        H: 'a;

    type ValueIterator<'a>
        = Values<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a,
        H: 'a;

    type MutIterator<'a>
        = IterMut<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a,
        H: 'a;

    type ValueMutIterator<'a>
        = ValuesMut<'a, K, V>
    where
        K: 'a,
        V: 'a,
        CM: 'a,
        H: 'a;

    map_iteration_trait_funcs!();
}

impl<K, V, CM, H> Len for HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    len_trait_funcs!();
}

impl<Q, K, V, CM, H> Index<&Q> for HashMap<K, V, CM, H>
where
    Q: ?Sized + Equivalent<K>,
    CM: CollectionMagnitude,
    H: KeyEq<Q, K>,
{
    index_trait_funcs!();
}

impl<K, V, CM, H> IntoIterator for HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_funcs!();
}

impl<'a, K, V, CM, H> IntoIterator for &'a HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V, CM, H> IntoIterator for &'a mut HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, MT, CM, H> PartialEq<MT> for HashMap<K, V, CM, H>
where
    K: PartialEq,
    V: PartialEq,
    MT: MapQuery<K, V>,
    CM: CollectionMagnitude,
    H: KeyEq<K, K>,
{
    partial_eq_trait_funcs!();
}

impl<K, V, CM, H> Eq for HashMap<K, V, CM, H>
where
    K: Eq,
    V: Eq,
    CM: CollectionMagnitude,
    H: KeyEq<K, K>,
{
}

impl<K, V, CM, H> Debug for HashMap<K, V, CM, H>
where
    K: Debug,
    V: Debug,
    CM: CollectionMagnitude,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<K, V, CM, H> Serialize for HashMap<K, V, CM, H>
where
    K: Serialize,
    V: Serialize,
    CM: CollectionMagnitude,
{
    serialize_trait_funcs!();
}

#[cfg(test)]
mod test {
    use crate::hashers::BridgeHasher;
    use crate::maps::HashMap;
    use crate::traits::SmallCollection;

    #[test]
    fn fails_when_not_in_magnitude() {
        let mut input: Vec<(i32, i32)> = Vec::new();
        for i in 0..255 {
            input.push((i, i));
        }

        let _ = HashMap::<_, _, SmallCollection, BridgeHasher>::with_hasher(input, BridgeHasher::default()).unwrap();

        let mut input: Vec<(i32, i32)> = Vec::new();
        for i in 0..256 {
            input.push((i, i));
        }

        let _ = HashMap::<_, _, SmallCollection, BridgeHasher>::with_hasher(input, BridgeHasher::default()).unwrap_err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::LengthHasher;

    #[test]
    fn honors_the_requested_number_of_hash_slots() {
        let entries = || DeduppedVec::using_eq(vec![("a", 1), ("bb", 2)], |x, y| x.0 == y.0);

        let map = HashMap::<_, _, SmallCollection, _>::from_dedupped_with_num_hash_slots(entries(), LengthHasher, Some(64)).unwrap();
        assert_eq!(map.entries.num_hash_slots(), 64);
        assert_eq!(map.get("bb"), Some(&2));

        let map = HashMap::<_, _, SmallCollection, _>::from_dedupped(entries(), LengthHasher).unwrap();
        assert_eq!(map.entries.num_hash_slots(), 2);
    }
}
