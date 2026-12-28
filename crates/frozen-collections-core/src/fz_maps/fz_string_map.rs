use crate::DefaultBuildHasher;
use crate::hash_tables::{Compact, PackedIndex, StringIndex, reorder};
use crate::maps::decl_macros::{
    debug_trait_funcs, get_disjoint_mut_funcs, index_trait_funcs, len_trait_funcs, map_iteration_trait_funcs, map_query_trait_funcs,
    partial_eq_trait_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{Len, Map, MapExtras, MapIteration, MapQuery};
use crate::utils::DeduppedVec;
use core::array;
use core::fmt::{Debug, Formatter, Result};
use core::hash::BuildHasher;
use core::ops::Index;
use equivalent::Equivalent;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

#[cfg(feature = "compact_str")]
use compact_str::CompactString;

#[cfg(feature = "serde")]
use {
    crate::maps::decl_macros::serialize_trait_funcs,
    crate::utils::cautious_capacity,
    core::marker::PhantomData,
    serde::de::{MapAccess, Visitor},
    serde::ser::SerializeMap,
    serde::{Deserialize, Deserializer, Serialize, Serializer},
};

/// A map optimized for fast read access with string keys.
///
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
#[derive(Clone)]
pub struct FzStringMap<K, V, BH = DefaultBuildHasher> {
    storage: Storage<K, V, BH>,
}

#[derive(Clone)]
enum Storage<K, V, BH> {
    /// Keeps the values next to copies of the keys, for short keys and small values. This way, lookups which find something only need
    /// to read a single slot. There are as many keys as slots.
    Compact(PackedIndex<Compact, V>, Box<[K]>),

    /// The index was created for these very entries.
    Pairs(StringIndex<BH>, Box<[(K, V)]>),
}

/// The size in bytes of the largest values which are kept next to copies of the keys.
///
/// With larger ones, keys would be too far apart, which slows down lookups which don't find anything.
const MAX_COMPACT_VALUE_SIZE: usize = 32;

/// Keeps the last entry for each key.
fn remove_duplicates<K, V>(entries: Vec<(K, V)>) -> DeduppedVec<(K, V)>
where
    K: AsRef<str>,
{
    // sorted keys are common, and it's cheap to find out
    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "this just avoids needless work")]
    // #[gamma::skip(relational.lt_to_gt, tag = "equivalent", reason = "there are no duplicates in strictly descending order either")]
    if entries.is_sorted_by(|x, y| x.0.as_ref() < y.0.as_ref()) {
        return DeduppedVec::from_unique(entries);
    }

    // This takes forever with a hasher of poor quality, so don't use the one we got from the caller.
    let bh = DefaultBuildHasher::default();
    DeduppedVec::using_hash(entries, |x| bh.hash_one(x.0.as_ref()), |x, y| x.0.as_ref() == y.0.as_ref())
}

impl<'a, V> FzStringMap<&'a str, V, DefaultBuildHasher> {
    /// Creates a frozen map.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    pub fn new_for_str(entries: Vec<(&'a str, V)>) -> Self {
        Self::with_hasher_for_str(entries, DefaultBuildHasher::default())
    }
}

impl<'a, V, BH> FzStringMap<&'a str, V, BH> {
    /// Creates a frozen map which uses the given hash builder to hash keys.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    pub fn with_hasher_for_str(entries: Vec<(&'a str, V)>, bh: BH) -> Self
    where
        BH: BuildHasher + Clone + Send + Sync + 'static,
    {
        Self::from_dedupped(remove_duplicates(entries), bh)
    }
}

impl<V> FzStringMap<Box<str>, V, DefaultBuildHasher> {
    /// Creates a frozen map.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    pub fn new(entries: Vec<(impl AsRef<str>, V)>) -> Self {
        Self::with_hasher(entries, DefaultBuildHasher::default())
    }
}

impl<V, BH> FzStringMap<Box<str>, V, BH> {
    /// Creates a frozen map which uses the given hash builder to hash keys.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    pub fn with_hasher(entries: Vec<(impl AsRef<str>, V)>, bh: BH) -> Self
    where
        BH: BuildHasher + Clone + Send + Sync + 'static,
    {
        let entries: Vec<(Box<str>, V)> = entries.into_iter().map(|(k, v)| (Box::from(k.as_ref()), v)).collect();
        Self::with_hasher_owned(entries, bh)
    }

    pub(crate) fn with_hasher_owned(entries: Vec<(Box<str>, V)>, bh: BH) -> Self
    where
        BH: BuildHasher + Clone + Send + Sync + 'static,
    {
        Self::from_dedupped(remove_duplicates(entries), bh)
    }
}

#[cfg(feature = "compact_str")]
impl<V> FzStringMap<CompactString, V, DefaultBuildHasher> {
    /// Creates a frozen map with `CompactString` keys.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    pub fn new_compact(entries: Vec<(impl AsRef<str>, V)>) -> Self {
        Self::with_hasher_compact(entries, DefaultBuildHasher::default())
    }
}

#[cfg(feature = "compact_str")]
impl<V, BH> FzStringMap<CompactString, V, BH> {
    /// Creates a frozen map with `CompactString` keys which uses the given hash builder to hash keys.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    pub fn with_hasher_compact(entries: Vec<(impl AsRef<str>, V)>, bh: BH) -> Self
    where
        BH: BuildHasher + Clone + Send + Sync + 'static,
    {
        let entries: Vec<(CompactString, V)> = entries
            .into_iter()
            .map(|(k, v)| {
                let mut cs = CompactString::from(k.as_ref());
                // #[gamma::skip(stmt.delete_call, tag = "equivalent", reason = "CompactString::from(&str) already allocates exact capacity for heap strings and inline storage for short strings, so shrink_to_fit has no observable effect")]
                cs.shrink_to_fit();
                (cs, v)
            })
            .collect();

        Self::with_hasher_compact_owned(entries, bh)
    }

    pub(crate) fn with_hasher_compact_owned(entries: Vec<(CompactString, V)>, bh: BH) -> Self
    where
        BH: BuildHasher + Clone + Send + Sync + 'static,
    {
        Self::from_dedupped(remove_duplicates(entries), bh)
    }
}

impl<K, V, BH> FzStringMap<K, V, BH> {
    #[doc = include_str!("../doc_snippets/get.md")]
    #[inline]
    pub fn get(&self, key: impl AsRef<str>) -> Option<&V>
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.find::<false, _>(key.as_ref(), |entry| Some(entry?.1))
    }

    #[doc = include_str!("../doc_snippets/get_unlikely.md")]
    #[inline]
    pub fn get_unlikely(&self, key: impl AsRef<str>) -> Option<&V>
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.find::<true, _>(key.as_ref(), |entry| Some(entry?.1))
    }

    #[doc = include_str!("../doc_snippets/get_mut.md")]
    #[inline]
    pub fn get_mut(&mut self, key: impl AsRef<str>) -> Option<&mut V>
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.find_index(key.as_ref()).map(|index| self.value_mut(index))
    }

    #[doc = include_str!("../doc_snippets/get_key_value.md")]
    #[inline]
    pub fn get_key_value(&self, key: impl AsRef<str>) -> Option<(&K, &V)>
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.find::<false, _>(key.as_ref(), |entry| entry)
    }

    #[doc = include_str!("../doc_snippets/contains_key.md")]
    #[inline]
    #[must_use]
    pub fn contains_key(&self, key: impl AsRef<str>) -> bool
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.contains::<false>(key.as_ref())
    }

    #[doc = include_str!("../doc_snippets/contains_key_unlikely.md")]
    #[inline]
    #[must_use]
    pub fn contains_key_unlikely(&self, key: impl AsRef<str>) -> bool
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.contains::<true>(key.as_ref())
    }

    /// Returns a reference to the value corresponding to the raw UTF-8 byte slice key,
    /// without requiring UTF-8 validation of the query slice.
    #[inline]
    #[must_use]
    pub fn get_bytes(&self, key: impl AsRef<[u8]>) -> Option<&V>
    where
        K: AsRef<str>,
        BH: BuildHasher,
    {
        self.find_bytes(key.as_ref(), |entry| Some(entry?.1))
    }

    /// Returns a mutable reference to the value corresponding to the raw UTF-8 byte slice key,
    /// without requiring UTF-8 validation of the query slice.
    #[inline]
    #[must_use]
    pub fn get_bytes_mut(&mut self, key: impl AsRef<[u8]>) -> Option<&mut V>
    where
        K: AsRef<str>,
        BH: BuildHasher,
    {
        let key = key.as_ref();
        let index = self.find_index_with(key, |other| key == other.as_ref().as_bytes())?;
        Some(self.value_mut(index))
    }

    /// Returns the key-value pair corresponding to the raw UTF-8 byte slice key,
    /// without requiring UTF-8 validation of the query slice.
    #[inline]
    #[must_use]
    pub fn get_key_value_bytes(&self, key: impl AsRef<[u8]>) -> Option<(&K, &V)>
    where
        K: AsRef<str>,
        BH: BuildHasher,
    {
        self.find_bytes(key.as_ref(), |entry| entry)
    }

    /// Returns `true` if the map contains a value for the raw UTF-8 byte slice key,
    /// without requiring UTF-8 validation of the query slice.
    #[inline]
    #[must_use]
    pub fn contains_key_bytes(&self, key: impl AsRef<[u8]>) -> bool
    where
        K: AsRef<str>,
        BH: BuildHasher,
    {
        let key = key.as_ref();
        self.contains_with::<false>(key, |other| key == other.as_ref().as_bytes())
    }

    #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
    #[expect(clippy::needless_pass_by_value, reason = "By design")]
    pub fn get_disjoint_mut<const N: usize>(&mut self, keys: [impl AsRef<str>; N]) -> [Option<&mut V>; N]
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        let keys: [&str; N] = array::from_fn(|i| keys[i].as_ref());
        if let Storage::Compact(..) = self.storage {
            get_disjoint_mut_funcs!(@safe_body, self, keys, self.slots_mut(), .1);
        }

        get_disjoint_mut_funcs!(@safe_body, self, keys, self.pairs_mut(), .1);
    }

    #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "Accepts owned or borrowed AsRef<str> arrays ergonomically"
    )]
    #[expect(unsafe_code, reason = "Unsafe API for caller-guaranteed disjoint keys")]
    pub unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [impl AsRef<str>; N]) -> [Option<&mut V>; N]
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        let keys: [&str; N] = array::from_fn(|i| keys[i].as_ref());
        if let Storage::Compact(..) = self.storage {
            get_disjoint_mut_funcs!(@unsafe_body, self, keys, self.slots_mut(), .1);
        }

        get_disjoint_mut_funcs!(@unsafe_body, self, keys, self.pairs_mut(), .1);
    }

    fn from_dedupped(entries: DeduppedVec<(K, V)>, bh: BH) -> Self
    where
        BH: BuildHasher,
        K: AsRef<str>,
    {
        let mut entries = entries.into_vec();
        if size_of::<V>() <= MAX_COMPACT_VALUE_SIZE {
            match PackedIndex::with_keys(entries, |key| key.as_ref().as_bytes()) {
                Ok((index, keys)) => {
                    return Self {
                        storage: Storage::Compact(index, keys),
                    };
                }
                Err(unsuitable) => entries = unsuitable,
            }
        }

        let keys: Vec<&[u8]> = entries.iter().map(|x| x.0.as_ref().as_bytes()).collect();
        let (index, order) = StringIndex::new(&keys, bh);
        let entries = match order {
            Some(order) => reorder(entries, &order),
            None => entries.into_boxed_slice(),
        };
        Self {
            storage: Storage::Pairs(index, entries),
        }
    }

    /// Returns the slots, or nothing if the map uses pairs.
    const fn slots_mut(&mut self) -> &mut [([u64; 2], V)] {
        match &mut self.storage {
            Storage::Compact(index, _) => index.slots_mut(),
            Storage::Pairs(..) => &mut [],
        }
    }

    /// Returns the entries, or nothing if the map uses slots.
    fn pairs_mut(&mut self) -> &mut [(K, V)] {
        match &mut self.storage {
            Storage::Compact(..) => &mut [],
            Storage::Pairs(_, entries) => entries,
        }
    }

    #[inline]
    fn find_index(&self, key: &str) -> Option<usize>
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.find_index_with(key.as_bytes(), |other| key.equivalent(other))
    }

    /// Returns the index of the given key, which is less than the number of entries.
    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    fn find_index_with(&self, key: &[u8], eq: impl Fn(&K) -> bool) -> Option<usize>
    where
        BH: BuildHasher,
    {
        match &self.storage {
            Storage::Compact(index, _) => index.find::<false>(key),

            // SAFETY: The index was created for these very entries, so it only knows about valid indices.
            Storage::Pairs(index, entries) => index.find_rare::<false, _>(key, |i| eq(unsafe { &entries.get_unchecked(i).0 }), |i| i),
        }
    }

    /// Passes the entry with the given key to a function.
    #[inline]
    fn find<'a, const UNLIKELY: bool, R>(&'a self, key: &str, func: impl FnOnce(Option<(&'a K, &'a V)>) -> R) -> R
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.find_with::<UNLIKELY, R>(key.as_bytes(), |other| key.equivalent(other), func)
    }

    /// Passes the entry with the given key to a function.
    #[inline]
    fn find_bytes<'a, R>(&'a self, key: &[u8], func: impl FnOnce(Option<(&'a K, &'a V)>) -> R) -> R
    where
        K: AsRef<str>,
        BH: BuildHasher,
    {
        self.find_with::<false, R>(key, |other| key == other.as_ref().as_bytes(), func)
    }

    /// Passes the entry with the given key to a function.
    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    fn find_with<'a, const UNLIKELY: bool, R>(
        &'a self,
        key: &[u8],
        eq: impl Fn(&K) -> bool,
        func: impl FnOnce(Option<(&'a K, &'a V)>) -> R,
    ) -> R
    where
        BH: BuildHasher,
    {
        match &self.storage {
            Storage::Compact(index, keys) => {
                // SAFETY: The index only returns indices of slots.
                let slot = |i| unsafe { index.slots().get_unchecked(i) };

                // SAFETY: There are as many keys as slots.
                let stored = |i| unsafe { keys.get_unchecked(i) };
                func(index.find::<UNLIKELY>(key).map(|i| (stored(i), &slot(i).1)))
            }
            Storage::Pairs(index, entries) => {
                // SAFETY: The index was created for these very entries, so it only knows about valid indices.
                let entry = |i: usize| unsafe { entries.get_unchecked(i) };
                let eq = |i| eq(&entry(i).0);
                let func = |i: Option<usize>| {
                    func(i.map(|i| {
                        let entry = entry(i);
                        (&entry.0, &entry.1)
                    }))
                };

                // With large values, this is where most maps end up.
                // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "This only affects performance")]
                // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "This only affects performance")]
                // #[gamma::skip(cond.negate, tag = "equivalent", reason = "This only affects performance")]
                // #[gamma::skip(relational.gt_to_ge, tag = "equivalent", reason = "This only affects performance")]
                // #[gamma::skip(relational.gt_to_lt, tag = "equivalent", reason = "This only affects performance")]
                if size_of::<V>() > MAX_COMPACT_VALUE_SIZE {
                    index.find::<UNLIKELY, _>(key, eq, func)
                } else {
                    index.find_rare::<UNLIKELY, _>(key, eq, func)
                }
            }
        }
    }

    #[inline]
    fn contains<const UNLIKELY: bool>(&self, key: &str) -> bool
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        self.contains_with::<UNLIKELY>(key.as_bytes(), |other| key.equivalent(other))
    }

    #[inline]
    fn contains_with<const UNLIKELY: bool>(&self, key: &[u8], eq: impl Fn(&K) -> bool) -> bool
    where
        BH: BuildHasher,
    {
        match &self.storage {
            Storage::Compact(index, _) => index.contains::<UNLIKELY>(key),
            Storage::Pairs(..) => self.find_with::<UNLIKELY, _>(key, eq, |entry| entry.is_some()),
        }
    }

    /// Returns the value at an index which comes from `find_index_with`.
    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    fn value_mut(&mut self, index: usize) -> &mut V {
        match &mut self.storage {
            // SAFETY: The index is less than the number of slots.
            Storage::Compact(slots, _) => &mut unsafe { slots.slots_mut().get_unchecked_mut(index) }.1,

            // SAFETY: The index is less than the number of entries.
            Storage::Pairs(_, entries) => &mut unsafe { entries.get_unchecked_mut(index) }.1,
        }
    }

    #[doc = include_str!("../doc_snippets/iter.md")]
    #[must_use]
    pub fn iter(&self) -> Iter<'_, K, V> {
        match &self.storage {
            Storage::Compact(index, keys) => Iter::slots(keys, index.slots()),
            Storage::Pairs(_, entries) => Iter::new(entries),
        }
    }

    #[doc = include_str!("../doc_snippets/iter_mut.md")]
    #[must_use]
    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        match &mut self.storage {
            Storage::Compact(index, keys) => IterMut::slots(keys, index.slots_mut()),
            Storage::Pairs(_, entries) => IterMut::new(entries),
        }
    }

    #[must_use]
    fn into_iter(self) -> IntoIter<K, V> {
        match self.storage {
            Storage::Compact(index, keys) => IntoIter::slots(keys, index.into_slots()),
            Storage::Pairs(_, entries) => IntoIter::new(entries),
        }
    }

    #[doc = include_str!("../doc_snippets/keys.md")]
    #[must_use]
    pub fn keys(&self) -> Keys<'_, K, V> {
        match &self.storage {
            Storage::Compact(_, keys) => Keys::split(keys),
            Storage::Pairs(_, entries) => Keys::new(entries),
        }
    }

    #[doc = include_str!("../doc_snippets/into_keys.md")]
    #[must_use]
    pub fn into_keys(self) -> IntoKeys<K, V> {
        match self.storage {
            Storage::Compact(_, keys) => IntoKeys::split(keys),
            Storage::Pairs(_, entries) => IntoKeys::new(entries),
        }
    }

    #[doc = include_str!("../doc_snippets/values.md")]
    #[must_use]
    pub fn values(&self) -> Values<'_, K, V> {
        match &self.storage {
            Storage::Compact(index, _) => Values::slots(index.slots()),
            Storage::Pairs(_, entries) => Values::new(entries),
        }
    }

    #[doc = include_str!("../doc_snippets/values_mut.md")]
    #[must_use]
    pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        match &mut self.storage {
            Storage::Compact(index, _) => ValuesMut::slots(index.slots_mut()),
            Storage::Pairs(_, entries) => ValuesMut::new(entries),
        }
    }

    #[doc = include_str!("../doc_snippets/into_values.md")]
    #[must_use]
    pub fn into_values(self) -> IntoValues<K, V> {
        match self.storage {
            Storage::Compact(index, _) => IntoValues::slots(index.into_slots()),
            Storage::Pairs(_, entries) => IntoValues::new(entries),
        }
    }

    #[doc = include_str!("../doc_snippets/len.md")]
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.storage {
            Storage::Compact(_, keys) => keys.len(),
            Storage::Pairs(_, entries) => entries.len(),
        }
    }

    #[doc = include_str!("../doc_snippets/is_empty.md")]
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<V, BH> Default for FzStringMap<Box<str>, V, BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self {
            storage: Storage::Pairs(StringIndex::default(), Box::default()),
        }
    }
}

impl<V, BH> Default for FzStringMap<&str, V, BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self {
            storage: Storage::Pairs(StringIndex::default(), Box::default()),
        }
    }
}

#[cfg(feature = "compact_str")]
impl<V, BH> Default for FzStringMap<CompactString, V, BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self {
            storage: Storage::Pairs(StringIndex::default(), Box::default()),
        }
    }
}

impl<KI, V, const N: usize, BH> From<[(KI, V); N]> for FzStringMap<Box<str>, V, BH>
where
    KI: AsRef<str>,
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    fn from(entries: [(KI, V); N]) -> Self {
        Self::with_hasher(Vec::from(entries), BH::default())
    }
}

impl<'a, V, const N: usize, BH> From<[(&'a str, V); N]> for FzStringMap<&'a str, V, BH>
where
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    fn from(entries: [(&'a str, V); N]) -> Self {
        Self::with_hasher_for_str(Vec::from(entries), BH::default())
    }
}

#[cfg(feature = "compact_str")]
impl<KI, V, const N: usize, BH> From<[(KI, V); N]> for FzStringMap<CompactString, V, BH>
where
    KI: Into<CompactString>,
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    fn from(entries: [(KI, V); N]) -> Self {
        Self::from_iter(entries)
    }
}

impl<KI, V, BH> FromIterator<(KI, V)> for FzStringMap<Box<str>, V, BH>
where
    KI: AsRef<str>,
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    fn from_iter<T: IntoIterator<Item = (KI, V)>>(iter: T) -> Self {
        Self::with_hasher(iter.into_iter().collect(), BH::default())
    }
}

impl<'a, V, BH> FromIterator<(&'a str, V)> for FzStringMap<&'a str, V, BH>
where
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    fn from_iter<T: IntoIterator<Item = (&'a str, V)>>(iter: T) -> Self {
        Self::with_hasher_for_str(iter.into_iter().collect(), BH::default())
    }
}

#[cfg(feature = "compact_str")]
impl<KI, V, BH> FromIterator<(KI, V)> for FzStringMap<CompactString, V, BH>
where
    KI: Into<CompactString>,
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    fn from_iter<T: IntoIterator<Item = (KI, V)>>(iter: T) -> Self {
        let entries: Vec<(CompactString, V)> = iter
            .into_iter()
            .map(|(k, v)| {
                let mut cs = k.into();
                // #[gamma::skip(stmt.delete_call, tag = "equivalent", reason = "shrink_to_fit only reduces heap capacity and has no observable effect on map behavior")]
                CompactString::shrink_to_fit(&mut cs);
                (cs, v)
            })
            .collect();
        Self::with_hasher_compact_owned(entries, BH::default())
    }
}

impl<K, V, Q, BH> Map<K, V, Q> for FzStringMap<K, V, BH>
where
    Q: AsRef<str>,
    BH: BuildHasher,
    str: Equivalent<K>,
{
}

impl<K, V, Q, BH> MapExtras<K, V, Q> for FzStringMap<K, V, BH>
where
    Q: AsRef<str>,
    BH: BuildHasher,
    str: Equivalent<K>,
{
    fn get_key_value(&self, key: &Q) -> Option<(&K, &V)> {
        self.get_key_value(key)
    }

    fn get_disjoint_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
    where
        Q: Eq,
    {
        self.get_disjoint_mut(keys)
    }

    #[expect(unsafe_code, reason = "Delegates unsafe disjoint mutable lookup to inherent method")]
    unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N] {
        // SAFETY: The caller must ensure that the keys are disjoint.
        unsafe { self.get_disjoint_unchecked_mut(keys) }
    }
}

impl<K, V, Q, BH> MapQuery<Q, V> for FzStringMap<K, V, BH>
where
    Q: AsRef<str>,
    BH: BuildHasher,
    str: Equivalent<K>,
{
    map_query_trait_funcs!();

    #[inline]
    fn get_unlikely(&self, key: &Q) -> Option<&V> {
        self.get_unlikely(key)
    }

    #[inline]
    fn contains_key_unlikely(&self, key: &Q) -> bool {
        self.contains_key_unlikely(key)
    }
}

impl<K, V, BH> MapIteration<K, V> for FzStringMap<K, V, BH>
where
    BH: BuildHasher,
{
    type Iterator<'a>
        = Iter<'a, K, V>
    where
        K: 'a,
        V: 'a,
        BH: 'a;

    type KeyIterator<'a>
        = Keys<'a, K, V>
    where
        K: 'a,
        V: 'a,
        BH: 'a;

    type ValueIterator<'a>
        = Values<'a, K, V>
    where
        K: 'a,
        V: 'a,
        BH: 'a;

    type MutIterator<'a>
        = IterMut<'a, K, V>
    where
        K: 'a,
        V: 'a,
        BH: 'a;

    type ValueMutIterator<'a>
        = ValuesMut<'a, K, V>
    where
        K: 'a,
        V: 'a,
        BH: 'a;

    map_iteration_trait_funcs!();
}

impl<K, V, BH> Len for FzStringMap<K, V, BH> {
    len_trait_funcs!();
}

impl<K, V, Q, BH> Index<&Q> for FzStringMap<K, V, BH>
where
    Q: AsRef<str>,
    BH: BuildHasher,
    str: Equivalent<K>,
{
    index_trait_funcs!();
}

impl<K, V, BH> IntoIterator for FzStringMap<K, V, BH> {
    type Item = (K, V);
    type IntoIter = IntoIter<K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.into_iter()
    }
}

impl<'a, K, V, BH> IntoIterator for &'a FzStringMap<K, V, BH> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, K, V, BH> IntoIterator for &'a mut FzStringMap<K, V, BH> {
    type Item = (&'a K, &'a mut V);
    type IntoIter = IterMut<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<K, V, MT, BH> PartialEq<MT> for FzStringMap<K, V, BH>
where
    V: PartialEq,
    MT: MapQuery<K, V>,
    BH: BuildHasher,
{
    partial_eq_trait_funcs!();
}

impl<K, V, BH> Eq for FzStringMap<K, V, BH>
where
    K: AsRef<str>,
    V: Eq,
    BH: BuildHasher,
    str: Equivalent<K>,
{
}

impl<K, V, BH> Debug for FzStringMap<K, V, BH>
where
    K: Debug,
    V: Debug,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<K, V, BH> Serialize for FzStringMap<K, V, BH>
where
    K: Serialize,
    V: Serialize,
{
    serialize_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<'de, V, BH> Deserialize<'de> for FzStringMap<Box<str>, V, BH>
where
    V: Deserialize<'de>,
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(StrMapVisitor { marker: PhantomData })
    }
}

#[cfg(feature = "serde")]
struct StrMapVisitor<V, BH> {
    marker: PhantomData<(V, BH)>,
}

#[cfg(feature = "serde")]
impl<'de, V, BH> Visitor<'de> for StrMapVisitor<V, BH>
where
    V: Deserialize<'de>,
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    type Value = FzStringMap<Box<str>, V, BH>;

    fn expecting(&self, formatter: &mut Formatter) -> Result {
        formatter.write_str("a map with string keys")
    }

    fn visit_map<M>(self, mut map: M) -> core::result::Result<Self::Value, M::Error>
    where
        M: MapAccess<'de>,
    {
        let mut v: Vec<(Box<str>, V)> = Vec::with_capacity(cautious_capacity::<(Box<str>, V)>(map.size_hint()));
        while let Some(x) = map.next_entry()? {
            v.push(x);
        }

        Ok(FzStringMap::with_hasher_owned(v, BH::default()))
    }
}

#[cfg(all(feature = "serde", feature = "compact_str"))]
impl<'de, V, BH> Deserialize<'de> for FzStringMap<CompactString, V, BH>
where
    V: Deserialize<'de>,
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(CompactStrMapVisitor { marker: PhantomData })
    }
}

#[cfg(all(feature = "serde", feature = "compact_str"))]
struct CompactStrMapVisitor<V, BH> {
    marker: PhantomData<(V, BH)>,
}

#[cfg(all(feature = "serde", feature = "compact_str"))]
impl<'de, V, BH> Visitor<'de> for CompactStrMapVisitor<V, BH>
where
    V: Deserialize<'de>,
    BH: BuildHasher + Default + Clone + Send + Sync + 'static,
{
    type Value = FzStringMap<CompactString, V, BH>;

    fn expecting(&self, formatter: &mut Formatter) -> Result {
        formatter.write_str("a map with string keys")
    }

    fn visit_map<M>(self, mut map: M) -> core::result::Result<Self::Value, M::Error>
    where
        M: MapAccess<'de>,
    {
        let mut v: Vec<(CompactString, V)> = Vec::with_capacity(cautious_capacity::<(CompactString, V)>(map.size_hint()));
        while let Some(x) = map.next_entry()? {
            v.push(x);
        }

        Ok(FzStringMap::with_hasher_compact_owned(v, BH::default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{format, vec};

    #[cfg(not(feature = "std"))]
    use alloc::string::String;

    #[test]
    fn finds_all_kinds_of_keys() {
        let dashes = "-".repeat(30);
        let makers: [&dyn Fn(usize) -> String; 3] = [
            &|i| format!("{i}"),
            &|i| format!("{dashes}{i:04}"),
            // hashed whole
            &|i| format!("{}{dashes}{i:04}{dashes}{}", i % 2, i % 3),
        ];

        let len = if cfg!(miri) { 20 } else { 500 };
        for make in makers {
            let mut map = FzStringMap::new((0..len).map(|i| (make(i), i)).collect());
            assert_eq!(map.len(), len);
            for i in 0..len * 2 {
                let key = make(i);
                let mut value = (i < len).then_some(i);
                let entry = value.as_ref().map(|value| (key.clone().into_boxed_str(), *value));
                let entry = entry.as_ref().map(|x| (&x.0, &x.1));
                assert_eq!(map.get(&key), value.as_ref());
                assert_eq!(map.get_unlikely(&key), value.as_ref());
                assert_eq!(map.contains_key_unlikely(&key), value.is_some());
                assert_eq!(map.get_bytes(&key), value.as_ref());
                assert_eq!(map.get_key_value(&key), entry);
                assert_eq!(map.get_key_value_bytes(&key), entry);
                assert_eq!(map.contains_key(&key), value.is_some());
                assert_eq!(map.contains_key_bytes(&key), value.is_some());
                assert_eq!(map.get_mut(&key), value.as_mut());
                assert_eq!(map.get_bytes_mut(&key), value.as_mut());
            }

            let keys = [make(3), make(len), make(5)];
            assert_eq!(map.get_disjoint_mut(keys), [Some(&mut 3), None, Some(&mut 5)]);
        }
    }

    #[test]
    fn keeps_the_last_duplicate() {
        let map = FzStringMap::new(vec![("a", 1), ("b", 2), ("a", 3)]);
        assert_eq!(map.len(), 2);
        assert_eq!(map.get("a"), Some(&3));
        assert_eq!(map.get("b"), Some(&2));
    }

    /// Checks everything which depends on how entries are stored.
    fn check_storage<V>(compact: bool, len: usize, make_key: impl Fn(usize) -> String, make_value: impl Fn(usize) -> V)
    where
        V: Clone + Debug + PartialEq,
    {
        let expected: Vec<(Box<str>, V)> = (0..len).map(|i| (make_key(i).into_boxed_str(), make_value(i))).collect();
        let mut map = FzStringMap::new(expected.clone());
        assert_eq!(matches!(map.storage, Storage::Compact(..)), compact);
        assert_eq!(map.len(), len);
        assert_eq!(map.is_empty(), len == 0);
        assert_eq!(map.clone(), map);
        assert_eq!(map.slots_mut().len(), if compact { len } else { 0 });
        assert_eq!(map.pairs_mut().len(), if compact { 0 } else { len });

        // whatever the order, it is always the same one
        let entries: Vec<(Box<str>, V)> = map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        assert_eq!(entries.len(), len);
        assert!(expected.iter().all(|x| entries.contains(x)));
        assert!(map.keys().eq(entries.iter().map(|x| &x.0)));
        assert!(map.values().eq(entries.iter().map(|x| &x.1)));
        assert!(map.clone().into_iter().eq(entries.clone()));
        assert!(map.clone().into_keys().eq(entries.iter().map(|x| x.0.clone())));
        assert!(map.clone().into_values().eq(entries.iter().map(|x| x.1.clone())));

        // swap the values of pairs of entries in various ways
        let (pairs, _) = expected.as_chunks::<2>();
        for [(a, _), (b, _)] in pairs {
            let [x, missing, y] = map.get_disjoint_mut([&**a, "something else entirely", &**b]);
            assert!(missing.is_none());
            core::mem::swap(x.unwrap(), y.unwrap());
        }
        for [(a, x), (b, y)] in pairs {
            assert_eq!(map.get(a), Some(y));
            assert_eq!(map.get(b), Some(x));

            #[expect(unsafe_code, reason = "Tests an unsafe function")]
            // SAFETY: The keys are different.
            let [x, y] = unsafe { map.get_disjoint_unchecked_mut([a, b]) };
            core::mem::swap(x.unwrap(), y.unwrap());
        }

        for value in map.values_mut() {
            *value = make_value(1000);
        }
        assert!(map.values().all(|value| *value == make_value(1000)));

        for (key, value) in &mut map {
            *value = entries.iter().find(|x| x.0 == *key).expect("should be there").1.clone();
        }
        for (key, value) in &expected {
            assert_eq!(map.get(key), Some(value));
            assert_eq!(map.get_key_value(key), Some((key, value)));
        }
    }

    #[test]
    fn stores_values_of_any_size() {
        let lens: &[usize] = if cfg!(miri) { &[1, 6] } else { &[1, 2, 7, 50] };
        for &len in lens {
            let short = |i| format!("{i}");
            check_storage(true, len, short, |_| ());
            check_storage(true, len, short, |i| i % 2 == 0);
            check_storage(true, len, short, |i| i);
            check_storage(true, len, short, |i| format!("value {i}"));
            check_storage(true, len, short, |i| [i as u128; 2]);
            check_storage(false, len, short, |i| ([i as u128; 2], 1_u8));
            check_storage(false, len, short, |i| [i; 20]);
        }

        check_storage(false, 0, |i| format!("{i}"), |i| i);
    }

    #[test]
    fn stores_keys_of_any_length() {
        let len = if cfg!(miri) { 5 } else { 30 };
        for (compact, key_len) in [
            (true, 14),
            (true, 15),
            (false, 16),
            (false, 17),
            (false, 32),
            (false, 33),
            (false, 100),
        ] {
            check_storage(compact, len, |i| format!("{i:0key_len$}"), |i| i);
            check_storage(false, len, |i| format!("{i:0key_len$}"), |i| [i; 20]);

            // a single long key makes a difference
            check_storage(compact, key_len + 1, |i| "a".repeat(i), |i| i);
        }
    }

    #[test]
    #[should_panic(expected = "duplicate keys found")]
    fn rejects_duplicates_with_short_keys() {
        let _ = FzStringMap::new(vec![("a", 1)]).get_disjoint_mut(["a", "a"]);
    }

    #[test]
    #[should_panic(expected = "duplicate keys found")]
    fn rejects_duplicates_with_long_keys() {
        let key = "a".repeat(50);
        let _ = FzStringMap::new(vec![(&key, 1)]).get_disjoint_mut([&key, &key]);
    }

    #[test]
    fn drops_everything_once() {
        use alloc::rc::Rc;

        for key_len in [5, 50] {
            let value = Rc::new(());
            let make = || FzStringMap::new((0..10).map(|i| (format!("{i:0key_len$}"), Rc::clone(&value))).collect());
            let map = make();
            assert_eq!(Rc::strong_count(&value), 11);
            drop(map);
            assert_eq!(Rc::strong_count(&value), 1);

            let mut iter = make().into_iter();
            let _ = iter.next();
            assert_eq!(Rc::strong_count(&value), 10);
            drop(iter);
            drop(make().into_keys());
            drop(make().into_values());
            assert_eq!(Rc::strong_count(&value), 1);
        }
    }

    #[test]
    fn finds_bytes_which_are_not_text() {
        // stored lengths look like bytes, so these are the most likely ones to be mixed up
        let map = FzStringMap::new((0..=15).map(|len| ("\0".repeat(len), len)).collect());
        for len in 0..=16_u8 {
            for last in (0..=255).step_by(if cfg!(miri) { 51 } else { 1 }) {
                let mut key = vec![0; usize::from(len)];
                if let Some(x) = key.last_mut() {
                    *x = last;
                }
                let expected = (len < 16 && (len == 0 || last == 0)).then_some(usize::from(len));
                assert_eq!(map.get_bytes(&key), expected.as_ref(), "{len} {last}");
            }
        }
    }
}
