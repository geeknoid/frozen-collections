//! Implementation of fz hash map.

use crate::DefaultBuildHasher;
use crate::hashers::BridgeHasher;
use crate::maps::decl_macros::{
    debug_trait_funcs, index_trait_funcs, into_iterator_trait_funcs, into_iterator_trait_mut_ref_funcs, into_iterator_trait_ref_funcs,
    len_trait_funcs, map_extras_trait_funcs, map_iteration_trait_funcs, map_query_trait_funcs, partial_eq_trait_funcs,
};
use crate::maps::{HashMap, IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, PerfectHashMap, Values, ValuesMut};
use crate::traits::{LargeCollection, Len, Map, MapExtras, MapIteration, MapQuery};
use crate::utils::DeduppedVec;
use core::fmt::{Debug, Formatter, Result};
use core::hash::{BuildHasher, Hash};
use core::ops::Index;
use equivalent::Equivalent;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

#[cfg(feature = "serde")]
use {
    crate::maps::decl_macros::serialize_trait_funcs,
    core::marker::PhantomData,
    serde::de::{MapAccess, Visitor},
    serde::ser::SerializeMap,
    serde::{Deserialize, Deserializer, Serialize, Serializer},
};

#[derive(Clone)]
enum MapTypes<K, V, BH> {
    Perfect(PerfectHashMap<K, V, LargeCollection, BridgeHasher<BH>>),

    /// Used when the hash codes don't allow for perfect hashing.
    Hash(HashMap<K, V, LargeCollection, BridgeHasher<BH>>),
}

macro_rules! dispatch_map {
    ($self:expr, $m:ident => $body:expr) => {
        match $self {
            MapTypes::Perfect($m) => $body,
            MapTypes::Hash($m) => $body,
        }
    };
}

/// Dispatches a lookup.
///
/// Keeping the rarely used code out of the way lets the compiler inline hashing into the other case.
macro_rules! dispatch_lookup {
    ($self:expr, $m:ident => $body:expr) => {
        match $self {
            MapTypes::Perfect($m) => $body,
            MapTypes::Hash($m) => out_of_line(move || $body),
        }
    };
}

#[cold]
#[inline(never)]
fn out_of_line<R>(func: impl FnOnce() -> R) -> R {
    func()
}

/// A map optimized for fast read access with hashable keys.
///
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
///
/// # Alternate Choices
///
/// If your keys are integers or enum variants, you should use the [`FzScalarMap`](crate::fz_maps::FzScalarMap) type instead.
/// If your keys are strings, you should use the [`FzStringMap`](crate::fz_maps::FzStringMap) type instead. Both of these will
/// deliver better performance since they are specifically optimized for those key types.
///
/// If your keys are known at compile time, consider using the various `fz_*_map` macros instead of
/// this type as they generally perform better.
#[derive(Clone)]
pub struct FzHashMap<K, V, BH = DefaultBuildHasher> {
    map_impl: MapTypes<K, V, BH>,
}

impl<K, V> FzHashMap<K, V, DefaultBuildHasher> {
    /// Creates a frozen map.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    pub fn new(entries: Vec<(K, V)>) -> Self
    where
        K: Eq + Hash,
    {
        Self::with_hasher(entries, DefaultBuildHasher::default())
    }
}

impl<K, V, BH> FzHashMap<K, V, BH>
where
    BH: BuildHasher,
{
    /// Creates a frozen map which uses the given hash builder to hash keys.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    #[expect(clippy::missing_panics_doc, reason = "Only panics with more than u32::MAX entries")]
    pub fn with_hasher(entries: Vec<(K, V)>, bh: BH) -> Self
    where
        K: Eq + Hash,
    {
        let entries = DeduppedVec::using_hash(entries, |x| bh.hash_one(&x.0), |x, y| x.0 == y.0);

        Self {
            map_impl: match PerfectHashMap::from_dedupped(entries, BridgeHasher::new(bh)) {
                Ok(map) => MapTypes::Perfect(map),
                Err((entries, hasher)) => MapTypes::Hash(HashMap::from_dedupped(entries, hasher).expect("failed to create hash map")),
            },
        }
    }

    #[doc = include_str!("../doc_snippets/get.md")]
    #[inline]
    #[must_use]
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        dispatch_lookup!(&self.map_impl, m => m.get(key))
    }

    #[doc = include_str!("../doc_snippets/get_mut.md")]
    #[inline]
    #[must_use]
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        dispatch_lookup!(&mut self.map_impl, m => m.get_mut(key))
    }

    #[doc = include_str!("../doc_snippets/get_key_value.md")]
    #[inline]
    #[must_use]
    pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        dispatch_lookup!(&self.map_impl, m => m.get_key_value(key))
    }

    #[doc = include_str!("../doc_snippets/contains_key.md")]
    #[inline]
    #[must_use]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        dispatch_lookup!(&self.map_impl, m => m.contains_key(key))
    }

    #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
    #[must_use]
    pub fn get_disjoint_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
    where
        Q: ?Sized + Hash + Eq + Equivalent<K>,
    {
        dispatch_map!(&mut self.map_impl, m => m.get_disjoint_mut(keys))
    }

    #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
    #[must_use]
    #[expect(unsafe_code, reason = "Delegates unsafe disjoint mutable lookup to inner HashMap")]
    pub unsafe fn get_disjoint_unchecked_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
    where
        Q: ?Sized + Hash + Equivalent<K>,
    {
        // SAFETY: The caller must ensure that the keys are disjoint and valid for the map.
        dispatch_map!(&mut self.map_impl, m => unsafe { m.get_disjoint_unchecked_mut(keys) })
    }

    #[doc = include_str!("../doc_snippets/len.md")]
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        dispatch_map!(&self.map_impl, m => m.len())
    }

    #[doc = include_str!("../doc_snippets/is_empty.md")]
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        dispatch_map!(&self.map_impl, m => m.is_empty())
    }

    #[doc = include_str!("../doc_snippets/iter.md")]
    #[must_use]
    pub fn iter(&self) -> Iter<'_, K, V> {
        dispatch_map!(&self.map_impl, m => m.iter())
    }

    #[doc = include_str!("../doc_snippets/iter_mut.md")]
    #[must_use]
    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        dispatch_map!(&mut self.map_impl, m => m.iter_mut())
    }

    #[must_use]
    fn into_iter(self) -> IntoIter<K, V> {
        dispatch_map!(self.map_impl, m => m.into_iter())
    }

    #[doc = include_str!("../doc_snippets/keys.md")]
    #[must_use]
    pub fn keys(&self) -> Keys<'_, K, V> {
        dispatch_map!(&self.map_impl, m => m.keys())
    }

    #[doc = include_str!("../doc_snippets/into_keys.md")]
    #[must_use]
    pub fn into_keys(self) -> IntoKeys<K, V> {
        dispatch_map!(self.map_impl, m => m.into_keys())
    }

    #[doc = include_str!("../doc_snippets/values.md")]
    #[must_use]
    pub fn values(&self) -> Values<'_, K, V> {
        dispatch_map!(&self.map_impl, m => m.values())
    }

    #[doc = include_str!("../doc_snippets/values_mut.md")]
    #[must_use]
    pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        dispatch_map!(&mut self.map_impl, m => m.values_mut())
    }

    #[doc = include_str!("../doc_snippets/into_values.md")]
    #[must_use]
    pub fn into_values(self) -> IntoValues<K, V> {
        dispatch_map!(self.map_impl, m => m.into_values())
    }
}

impl<K, V, BH> Default for FzHashMap<K, V, BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self {
            map_impl: MapTypes::Hash(HashMap::default()),
        }
    }
}

impl<K, V, const N: usize, BH> From<[(K, V); N]> for FzHashMap<K, V, BH>
where
    K: Eq + Hash,
    BH: BuildHasher + Default,
{
    fn from(entries: [(K, V); N]) -> Self {
        Self::with_hasher(Vec::from(entries), BH::default())
    }
}

impl<K, V, BH> FromIterator<(K, V)> for FzHashMap<K, V, BH>
where
    K: Eq + Hash,
    BH: BuildHasher + Default,
{
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        Self::with_hasher(iter.into_iter().collect(), BH::default())
    }
}

impl<K, V, Q, BH> Map<K, V, Q> for FzHashMap<K, V, BH>
where
    Q: ?Sized + Hash + Equivalent<K>,
    BH: BuildHasher,
{
}

impl<K, V, Q, BH> MapExtras<K, V, Q> for FzHashMap<K, V, BH>
where
    Q: ?Sized + Hash + Equivalent<K>,
    BH: BuildHasher,
{
    map_extras_trait_funcs!();
}

impl<K, V, Q, BH> MapQuery<Q, V> for FzHashMap<K, V, BH>
where
    Q: ?Sized + Hash + Equivalent<K>,
    BH: BuildHasher,
{
    map_query_trait_funcs!();
}

impl<K, V, BH> MapIteration<K, V> for FzHashMap<K, V, BH>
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

impl<K, V, BH> Len for FzHashMap<K, V, BH>
where
    BH: BuildHasher,
{
    len_trait_funcs!();
}

impl<K, V, Q, BH> Index<&Q> for FzHashMap<K, V, BH>
where
    Q: ?Sized + Hash + Equivalent<K>,
    BH: BuildHasher,
{
    index_trait_funcs!();
}

impl<K, V, BH> IntoIterator for FzHashMap<K, V, BH>
where
    BH: BuildHasher,
{
    into_iterator_trait_funcs!();
}

impl<'a, K, V, BH> IntoIterator for &'a FzHashMap<K, V, BH>
where
    BH: BuildHasher,
{
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V, BH> IntoIterator for &'a mut FzHashMap<K, V, BH>
where
    BH: BuildHasher,
{
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, MT, BH> PartialEq<MT> for FzHashMap<K, V, BH>
where
    K: PartialEq + Hash,
    V: PartialEq,
    MT: MapQuery<K, V>,
    BH: BuildHasher,
{
    partial_eq_trait_funcs!();
}

impl<K, V, BH> Eq for FzHashMap<K, V, BH>
where
    K: Eq + Hash,
    V: Eq,
    BH: BuildHasher,
{
}

impl<K, V, BH> Debug for FzHashMap<K, V, BH>
where
    K: Debug,
    V: Debug,
    BH: BuildHasher,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<K, V, BH> Serialize for FzHashMap<K, V, BH>
where
    K: Serialize,
    V: Serialize,
    BH: BuildHasher,
{
    serialize_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<'de, K, V, BH> Deserialize<'de> for FzHashMap<K, V, BH>
where
    K: Deserialize<'de> + Hash + Eq,
    V: Deserialize<'de>,
    BH: BuildHasher + Default,
{
    fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(MapVisitor { marker: PhantomData })
    }
}

#[cfg(feature = "serde")]
struct MapVisitor<K, V, BH> {
    marker: PhantomData<(K, V, BH)>,
}

#[cfg(feature = "serde")]
impl<'de, K, V, BH> Visitor<'de> for MapVisitor<K, V, BH>
where
    K: Deserialize<'de> + Hash + Eq,
    V: Deserialize<'de>,
    BH: BuildHasher + Default,
{
    type Value = FzHashMap<K, V, BH>;

    fn expecting(&self, formatter: &mut Formatter) -> Result {
        formatter.write_str("a map with hashable keys")
    }

    fn visit_map<M>(self, mut map: M) -> core::result::Result<Self::Value, M::Error>
    where
        M: MapAccess<'de>,
    {
        let mut v = Vec::with_capacity(crate::utils::cautious_capacity::<(K, V)>(map.size_hint()));
        while let Some(x) = map.next_entry()? {
            v.push(x);
        }

        Ok(FzHashMap::with_hasher(v, BH::default()))
    }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;
    use alloc::format;
    use serde::de::value::{Error as DeError, I32Deserializer, MapDeserializer};

    #[test]
    fn deserialize_errors() {
        let err = FzHashMap::<i32, i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a map with hashable keys");

        let err = FzHashMap::<i32, i32>::deserialize(MapDeserializer::<_, DeError>::new([(1_i32, "bad")].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

#[cfg(test)]
mod hashing_tests {
    use super::*;
    use foldhash::fast::FixedState;

    /// Produces hash codes whose upper bits are always zero.
    #[derive(Clone, Default)]
    struct WeakState;

    struct WeakHasher(foldhash::fast::FoldHasher<'static>);

    impl BuildHasher for WeakState {
        type Hasher = WeakHasher;

        fn build_hasher(&self) -> WeakHasher {
            WeakHasher(FixedState::with_seed(1).build_hasher())
        }
    }

    impl core::hash::Hasher for WeakHasher {
        fn finish(&self) -> u64 {
            self.0.finish() >> 32
        }

        fn write(&mut self, bytes: &[u8]) {
            self.0.write(bytes);
        }
    }

    fn check<BH: BuildHasher + Clone>(bh: &BH, expect_perfect: bool) {
        for len in [13, 20, 300] {
            let mut map = FzHashMap::with_hasher((0..len).map(|i| (i, i + 1)).collect(), bh.clone());
            assert_eq!(matches!(map.map_impl, MapTypes::Perfect(_)), expect_perfect);
            assert_eq!(map.len(), len);
            assert!(!map.is_empty());

            for key in 0..len * 2 {
                let mut value = (key < len).then_some(key + 1);
                assert_eq!(map.get(&key), value.as_ref());
                assert_eq!(map.get_key_value(&key), value.as_ref().map(|value| (&key, value)));
                assert_eq!(map.contains_key(&key), value.is_some());
                assert_eq!(map.get_mut(&key), value.as_mut());
            }

            for value in map.values_mut() {
                *value += 1;
            }
            for (_, value) in &mut map {
                *value += 1;
            }
            assert_eq!(map.get_disjoint_mut([&3, &len, &5]), [Some(&mut 6), None, Some(&mut 8)]);

            let sorted = |values: Vec<usize>| {
                let mut values = values;
                values.sort_unstable();
                values
            };
            let keys: Vec<_> = (0..len).collect();
            let values: Vec<_> = (3..len + 3).collect();
            let copy = map.clone();
            assert_eq!(copy, map);
            assert_eq!(sorted(map.iter().map(|x| *x.0).collect()), keys);
            assert_eq!(sorted(map.keys().copied().collect()), keys);
            assert_eq!(sorted(map.values().copied().collect()), values);
            assert_eq!(sorted(map.clone().into_iter().map(|x| x.1).collect()), values);
            assert_eq!(sorted(map.clone().into_keys().collect()), keys);
            assert_eq!(sorted(map.into_values().collect()), values);
        }
    }

    #[test]
    fn uses_perfect_hashing_for_good_hash_codes() {
        check(&FixedState::with_seed(1), true);
    }

    #[test]
    fn uses_a_regular_table_for_weak_hash_codes() {
        check(&WeakState, false);
    }
}
