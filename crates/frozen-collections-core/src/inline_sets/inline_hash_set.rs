//! Implementation of inline hash set.

use crate::hashers::BridgeHasher;
use crate::inline_maps::InlineHashMap;
use crate::sets::decl_macros::{
    bitand_trait_funcs, bitor_trait_funcs, bitxor_trait_funcs, common_primary_funcs, debug_trait_funcs, hash_primary_funcs,
    into_iterator_ref_trait_funcs, into_iterator_trait_funcs, partial_eq_trait_funcs, set_extras_trait_funcs, set_iteration_trait_funcs,
    set_query_trait_funcs, sub_trait_funcs,
};
use crate::sets::{IntoIter, Iter};
use crate::traits::{CollectionMagnitude, KeyEq, Len, Set, SetExtras, SetIteration, SetOps, SetQuery, SmallCollection, StrBytesHasher};
use core::fmt::Debug;
use core::hash::Hash;
use core::ops::{BitAnd, BitOr, BitXor, Sub};
use equivalent::Equivalent;

use crate::maps::decl_macros::len_trait_funcs;
#[cfg(feature = "serde")]
use {
    crate::sets::decl_macros::serialize_trait_funcs,
    serde::ser::SerializeSeq,
    serde::{Serialize, Serializer},
};

/// A general-purpose set implemented using a hash table.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
///
/// # Type Parameters
///
/// - `T`: The value type.
/// - `CM`: The magnitude of the set, one of [`SmallCollection`](SmallCollection), [`MediumCollection`](crate::traits::MediumCollection), or [`LargeCollection`](crate::traits::LargeCollection).
/// - `SZ`: The number of entries in the set.
/// - `NHS`: The number of hash table slots.
/// - `H`: The hasher to generate hash codes.
#[derive(Clone)]
pub struct InlineHashSet<T, const SZ: usize, const NHS: usize, CM = SmallCollection, H = BridgeHasher> {
    map: InlineHashMap<T, (), SZ, NHS, CM, H>,
}

impl<T, const SZ: usize, const NHS: usize, CM, H> InlineHashSet<T, SZ, NHS, CM, H>
where
    CM: CollectionMagnitude,
{
    /// Creates a frozen set.
    #[must_use]
    pub const fn new(map: InlineHashMap<T, (), SZ, NHS, CM, H>) -> Self {
        Self { map }
    }

    hash_primary_funcs!();
    common_primary_funcs!(const_len);
}

impl<T, Q, const SZ: usize, const NHS: usize, CM, H> Set<T, Q> for InlineHashSet<T, SZ, NHS, CM, H>
where
    Q: ?Sized + Equivalent<T>,
    CM: CollectionMagnitude,
    H: KeyEq<Q, T>,
{
}

impl<T, Q, const SZ: usize, const NHS: usize, CM, H> SetExtras<T, Q> for InlineHashSet<T, SZ, NHS, CM, H>
where
    Q: ?Sized + Equivalent<T>,
    CM: CollectionMagnitude,
    H: KeyEq<Q, T>,
{
    set_extras_trait_funcs!();
}

impl<T, Q, const SZ: usize, const NHS: usize, CM, H> SetQuery<Q> for InlineHashSet<T, SZ, NHS, CM, H>
where
    Q: ?Sized + Equivalent<T>,
    CM: CollectionMagnitude,
    H: KeyEq<Q, T>,
{
    set_query_trait_funcs!();
}

impl<T, const SZ: usize, const NHS: usize, CM, H> SetIteration<T> for InlineHashSet<T, SZ, NHS, CM, H>
where
    CM: CollectionMagnitude,
{
    type Iterator<'a>
        = Iter<'a, T>
    where
        T: 'a,
        CM: 'a,
        H: 'a;

    set_iteration_trait_funcs!();
}

impl<T, const SZ: usize, const NHS: usize, CM, H> Len for InlineHashSet<T, SZ, NHS, CM, H>
where
    CM: CollectionMagnitude,
{
    len_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NHS: usize, CM, H> BitOr<&ST> for &InlineHashSet<T, SZ, NHS, CM, H>
where
    T: Hash + Eq + Clone,
    ST: Set<T>,
    CM: CollectionMagnitude,
    H: KeyEq<T, T>,
{
    bitor_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NHS: usize, CM, H> BitAnd<&ST> for &InlineHashSet<T, SZ, NHS, CM, H>
where
    T: Hash + Eq + Clone,
    ST: Set<T>,
    CM: CollectionMagnitude,
    H: KeyEq<T, T>,
{
    bitand_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NHS: usize, CM, H> BitXor<&ST> for &InlineHashSet<T, SZ, NHS, CM, H>
where
    T: Hash + Eq + Clone,
    ST: Set<T>,
    CM: CollectionMagnitude,
    H: KeyEq<T, T>,
{
    bitxor_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NHS: usize, CM, H> Sub<&ST> for &InlineHashSet<T, SZ, NHS, CM, H>
where
    T: Hash + Eq + Clone,
    ST: Set<T>,
    CM: CollectionMagnitude,
    H: KeyEq<T, T>,
{
    sub_trait_funcs!();
}

impl<T, const SZ: usize, const NHS: usize, CM, H> IntoIterator for InlineHashSet<T, SZ, NHS, CM, H>
where
    CM: CollectionMagnitude,
{
    into_iterator_trait_funcs!();
}

impl<'a, T, const SZ: usize, const NHS: usize, CM, H> IntoIterator for &'a InlineHashSet<T, SZ, NHS, CM, H>
where
    CM: CollectionMagnitude,
{
    into_iterator_ref_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NHS: usize, CM, H> PartialEq<ST> for InlineHashSet<T, SZ, NHS, CM, H>
where
    T: PartialEq,
    ST: SetQuery<T>,
    CM: CollectionMagnitude,
    H: KeyEq<T, T>,
{
    partial_eq_trait_funcs!();
}

impl<T, const SZ: usize, const NHS: usize, CM, H> Eq for InlineHashSet<T, SZ, NHS, CM, H>
where
    T: Eq,
    CM: CollectionMagnitude,
    H: KeyEq<T, T>,
{
}

impl<T, const SZ: usize, const NHS: usize, CM, H> Debug for InlineHashSet<T, SZ, NHS, CM, H>
where
    T: Debug,
    CM: CollectionMagnitude,
    H: KeyEq<T, T>,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<T, const SZ: usize, const NHS: usize, CM, H> Serialize for InlineHashSet<T, SZ, NHS, CM, H>
where
    T: Serialize,
    CM: CollectionMagnitude,
{
    serialize_trait_funcs!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash_tables::{HashTableSlot, InlineHashTable};
    use crate::hashers::ScalarHasher;

    #[test]
    fn new_and_contains() {
        let table: InlineHashTable<(i32, ()), 2, 4, SmallCollection> = InlineHashTable::new_raw(
            [
                HashTableSlot::new(0, 0),
                HashTableSlot::new(0, 1),
                HashTableSlot::new(1, 2),
                HashTableSlot::new(0, 0),
            ],
            [(1, ()), (2, ())],
        );
        let set = InlineHashSet::new(InlineHashMap::new_raw(table, ScalarHasher));
        assert_eq!(set.len(), 2);
        assert!(set.contains(&1));
        assert!(set.contains(&2));
        assert!(!set.contains(&3));
    }
}
