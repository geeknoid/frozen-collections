use crate::hash_tables::PerfectHashTable;
use crate::hashers::ScaledScalarHasher;
use crate::maps::decl_macros::{
    common_primary_funcs, debug_trait_funcs, get_disjoint_mut_funcs, hash_primary_funcs, into_iterator_trait_funcs,
    into_iterator_trait_mut_ref_funcs, into_iterator_trait_ref_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{Hasher, KeyEq, Scalar, StrBytesHasher};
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
pub(crate) struct PerfectHashMap<K, V, const TAGS: bool, H> {
    entries: PerfectHashTable<(K, V), TAGS>,
    hasher: H,
}

#[expect(dead_code, unreachable_pub, reason = "These macros are mostly for public types")]
impl<K, V, const TAGS: bool, H> PerfectHashMap<K, V, TAGS, H> {
    /// Creates a frozen map, or gives everything back if the hash codes aren't good enough.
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

impl<K, V> PerfectHashMap<K, V, false, ScaledScalarHasher>
where
    K: Scalar,
{
    /// Creates a frozen map, or gives the entries back if multiplying the keys doesn't result in decent hash codes.
    pub(crate) fn with_scalar_keys(entries: DeduppedVec<(K, V)>) -> core::result::Result<Self, DeduppedVec<(K, V)>> {
        Self::from_dedupped(entries, ScaledScalarHasher).map_err(|(entries, _)| entries)
    }
}

impl<K, V> PerfectHashMap<K, V, false, ScaledScalarHasher> {
    #[doc = include_str!("../doc_snippets/get_unlikely.md")]
    #[inline]
    pub(crate) fn get_unlikely<Q>(&self, key: &Q) -> Option<&V>
    where
        Q: Scalar + Equivalent<K>,
    {
        // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "This only affects performance")]
        if self.may_contain(key) { self.get(key) } else { None }
    }

    #[doc = include_str!("../doc_snippets/contains_key_unlikely.md")]
    #[inline]
    pub(crate) fn contains_key_unlikely<Q>(&self, key: &Q) -> bool
    where
        Q: Scalar + Equivalent<K>,
    {
        // #[gamma::skip(logical.and_remove_left, tag = "equivalent", reason = "This only affects performance")]
        self.may_contain(key) && self.contains_key(key)
    }

    // #[gamma::skip(fn_value.bool_true, tag = "equivalent", reason = "This only affects performance")]
    #[inline]
    fn may_contain<Q>(&self, key: &Q) -> bool
    where
        Q: Scalar,
    {
        self.entries.may_contain(self.hasher.hash_one(key))
    }
}

impl<K, V, const TAGS: bool, H> IntoIterator for PerfectHashMap<K, V, TAGS, H> {
    into_iterator_trait_funcs!();
}

impl<'a, K, V, const TAGS: bool, H> IntoIterator for &'a PerfectHashMap<K, V, TAGS, H> {
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V, const TAGS: bool, H> IntoIterator for &'a mut PerfectHashMap<K, V, TAGS, H> {
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, const TAGS: bool, H> Debug for PerfectHashMap<K, V, TAGS, H>
where
    K: Debug,
    V: Debug,
{
    debug_trait_funcs!();
}
