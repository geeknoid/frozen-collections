use crate::maps::decl_macros::map_query_trait_funcs;
use crate::traits::Len;
use core::hash::{BuildHasher, Hash};
use hashbrown::Equivalent;

#[cfg(feature = "std")]
use {alloc::collections::BTreeMap, core::borrow::Borrow};

/// Common query abstractions for maps.
pub trait MapQuery<Q: ?Sized, V>: Len {
    #[doc = include_str!("../doc_snippets/get.md")]
    #[must_use]
    fn get(&self, key: &Q) -> Option<&V>;

    #[doc = include_str!("../doc_snippets/get_mut.md")]
    #[must_use]
    fn get_mut(&mut self, key: &Q) -> Option<&mut V>;

    #[doc = include_str!("../doc_snippets/contains_key.md")]
    #[must_use]
    fn contains_key(&self, key: &Q) -> bool;

    /// Returns a reference to the value corresponding to a key which probably isn’t there.
    ///
    /// This always returns the same result as [`get`](Self::get). In large collections of short strings or integers, it may be
    /// faster if the key isn't there, but slower if it is. By default, this just calls [`get`](Self::get).
    #[inline]
    #[must_use]
    fn get_unlikely(&self, key: &Q) -> Option<&V> {
        self.get(key)
    }

    /// Checks whether the map contains a key which probably isn’t there.
    ///
    /// This always returns the same result as [`contains_key`](Self::contains_key). In large collections of short strings or
    /// integers, it may be faster if the key isn't there, but slower if it is. By default, this just calls
    /// [`contains_key`](Self::contains_key).
    #[inline]
    #[must_use]
    fn contains_key_unlikely(&self, key: &Q) -> bool {
        self.contains_key(key)
    }
}

#[cfg(feature = "std")]
impl<K, V, Q, BH> MapQuery<Q, V> for std::collections::HashMap<K, V, BH>
where
    K: Hash + Eq + Borrow<Q>,
    Q: ?Sized + Hash + Eq,
    BH: BuildHasher,
{
    map_query_trait_funcs!();
}

#[cfg(feature = "std")]
impl<K, V, Q> MapQuery<Q, V> for BTreeMap<K, V>
where
    K: Ord + Borrow<Q>,
    Q: ?Sized + Ord,
{
    map_query_trait_funcs!();
}

impl<K, V, Q, BH> MapQuery<Q, V> for hashbrown::HashMap<K, V, BH>
where
    K: Hash + Eq,
    Q: ?Sized + Hash + Eq + Equivalent<K>,
    BH: BuildHasher,
{
    map_query_trait_funcs!();
}
