//! Implementation of inline perfect hash set.

use crate::hashers::BridgeHasher;
use crate::inline_maps::InlinePerfectHashMap;
use crate::sets::decl_macros::{
    bitand_trait_funcs, bitor_trait_funcs, bitxor_trait_funcs, common_primary_funcs, debug_trait_funcs, hash_primary_funcs,
    into_iterator_ref_trait_funcs, into_iterator_trait_funcs, partial_eq_trait_funcs, set_extras_trait_funcs, set_iteration_trait_funcs,
    set_query_trait_funcs, sub_trait_funcs,
};
use crate::sets::{IntoIter, Iter};
use crate::traits::{KeyEq, Len, Set, SetExtras, SetIteration, SetOps, SetQuery, StrBytesHasher};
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

/// A general-purpose set implemented using a perfect hash table.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
///
/// # Type Parameters
///
/// - `T`: The value type.
/// - `SZ`: The number of entries in the set.
/// - `NB`: The number of buckets that hash codes are divided into.
/// - `NT`: The number of tags, which is either `SZ`, or zero to do without them.
/// - `H`: The hasher to generate hash codes.
#[derive(Clone)]
pub struct InlinePerfectHashSet<T, const SZ: usize, const NB: usize, const NT: usize, H = BridgeHasher> {
    map: InlinePerfectHashMap<T, (), SZ, NB, NT, H>,
}

impl<T, const SZ: usize, const NB: usize, const NT: usize, H> InlinePerfectHashSet<T, SZ, NB, NT, H> {
    /// Creates a frozen set.
    #[must_use]
    pub const fn new(map: InlinePerfectHashMap<T, (), SZ, NB, NT, H>) -> Self {
        Self { map }
    }

    hash_primary_funcs!();
    common_primary_funcs!(const_len);
}

impl<T, Q, const SZ: usize, const NB: usize, const NT: usize, H> Set<T, Q> for InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    Q: ?Sized + Equivalent<T>,
    H: KeyEq<Q, T>,
{
}

impl<T, Q, const SZ: usize, const NB: usize, const NT: usize, H> SetExtras<T, Q> for InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    Q: ?Sized + Equivalent<T>,
    H: KeyEq<Q, T>,
{
    set_extras_trait_funcs!();
}

impl<T, Q, const SZ: usize, const NB: usize, const NT: usize, H> SetQuery<Q> for InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    Q: ?Sized + Equivalent<T>,
    H: KeyEq<Q, T>,
{
    set_query_trait_funcs!();
}

impl<T, const SZ: usize, const NB: usize, const NT: usize, H> SetIteration<T> for InlinePerfectHashSet<T, SZ, NB, NT, H> {
    type Iterator<'a>
        = Iter<'a, T>
    where
        T: 'a,
        H: 'a;

    set_iteration_trait_funcs!();
}

impl<T, const SZ: usize, const NB: usize, const NT: usize, H> Len for InlinePerfectHashSet<T, SZ, NB, NT, H> {
    len_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NB: usize, const NT: usize, H> BitOr<&ST> for &InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    T: Hash + Eq + Clone,
    ST: Set<T>,
    H: KeyEq<T, T>,
{
    bitor_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NB: usize, const NT: usize, H> BitAnd<&ST> for &InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    T: Hash + Eq + Clone,
    ST: Set<T>,
    H: KeyEq<T, T>,
{
    bitand_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NB: usize, const NT: usize, H> BitXor<&ST> for &InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    T: Hash + Eq + Clone,
    ST: Set<T>,
    H: KeyEq<T, T>,
{
    bitxor_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NB: usize, const NT: usize, H> Sub<&ST> for &InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    T: Hash + Eq + Clone,
    ST: Set<T>,
    H: KeyEq<T, T>,
{
    sub_trait_funcs!();
}

impl<T, const SZ: usize, const NB: usize, const NT: usize, H> IntoIterator for InlinePerfectHashSet<T, SZ, NB, NT, H> {
    into_iterator_trait_funcs!();
}

impl<'a, T, const SZ: usize, const NB: usize, const NT: usize, H> IntoIterator for &'a InlinePerfectHashSet<T, SZ, NB, NT, H> {
    into_iterator_ref_trait_funcs!();
}

impl<T, ST, const SZ: usize, const NB: usize, const NT: usize, H> PartialEq<ST> for InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    T: PartialEq,
    ST: SetQuery<T>,
    H: KeyEq<T, T>,
{
    partial_eq_trait_funcs!();
}

impl<T, const SZ: usize, const NB: usize, const NT: usize, H> Eq for InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    T: Eq,
    H: KeyEq<T, T>,
{
}

impl<T, const SZ: usize, const NB: usize, const NT: usize, H> Debug for InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    T: Debug,
    H: KeyEq<T, T>,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<T, const SZ: usize, const NB: usize, const NT: usize, H> Serialize for InlinePerfectHashSet<T, SZ, NB, NT, H>
where
    T: Serialize,
{
    serialize_trait_funcs!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash_tables::InlinePerfectHashTable;
    #[test]
    fn can_be_created_at_runtime() {
        let map = InlinePerfectHashMap::<_, _, 1, 1, 0, _>::new_raw(
            InlinePerfectHashTable::new_raw([0], [], [(1, ())]),
            <BridgeHasher>::default(),
        );
        let set = InlinePerfectHashSet::new(map);
        assert!(set.contains(&1));
        assert!(!set.contains(&2));
    }
}
