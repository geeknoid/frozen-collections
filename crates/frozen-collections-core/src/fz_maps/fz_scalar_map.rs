use crate::analyzers::{ScalarKeyAnalysisResult, TableLimits, analyze_scalar_keys};
use crate::hashers::{ScaledScalarHasher, SpreadScalarHasher};
use crate::maps::decl_macros::{
    debug_trait_funcs, index_trait_funcs, into_iterator_trait_funcs, into_iterator_trait_mut_ref_funcs, into_iterator_trait_ref_funcs,
    len_trait_funcs, map_extras_trait_funcs, map_iteration_trait_funcs, map_query_trait_funcs, partial_eq_trait_funcs,
};
use crate::maps::{
    DenseScalarLookupMap, HashMap, IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, PerfectHashMap, SparseScalarLookupMap, Values,
    ValuesMut,
};
use crate::traits::{LargeCollection, Len, Map, MapExtras, MapIteration, MapQuery, Scalar};
use crate::utils::{SortedAndDeduppedVec, out_of_line};
use core::fmt::{Debug, Formatter, Result};
use core::ops::Index;
use equivalent::Comparable;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

#[cfg(feature = "serde")]
use {
    crate::maps::decl_macros::serialize_trait_funcs,
    crate::utils::cautious_capacity,
    core::marker::PhantomData,
    serde::de::{MapAccess, Visitor},
    serde::ser::SerializeMap,
    serde::{Deserialize, Deserializer, Serialize, Serializer},
};

#[derive(Clone)]
enum MapTypes<K, V> {
    Dense(DenseScalarLookupMap<K, V>),
    Sparse(SparseScalarLookupMap<K, V>),
    Hash(PerfectHashMap<K, V, false, ScaledScalarHasher>),

    /// Used when multiplying the keys doesn't result in decent hash codes.
    Spread(HashMap<K, V, LargeCollection, SpreadScalarHasher>),
}

macro_rules! dispatch_map {
    ($expr:expr, $m:ident => $body:expr) => {
        match $expr {
            MapTypes::Dense($m) => $body,
            MapTypes::Sparse($m) => $body,
            MapTypes::Hash($m) => $body,
            MapTypes::Spread($m) => $body,
        }
    };
}

/// Dispatches a lookup, keeping rarely used code out of the way.
macro_rules! dispatch_lookup {
    ($expr:expr, $m:ident => $body:expr) => {
        match $expr {
            MapTypes::Dense($m) => $body,
            MapTypes::Sparse($m) => $body,
            MapTypes::Hash($m) => $body,
            MapTypes::Spread($m) => out_of_line(move || $body),
        }
    };
}

/// A map optimized for fast read access using scalar keys.
///
/// The keys can be integers, characters, or any other type which implements [`Scalar`]. Use `#[derive(Scalar)]` for your own
/// enums, and for structs which wrap a single scalar, such as `struct UserId(u32)`.
///
#[doc = include_str!("../doc_snippets/about.md")]
///
/// # Alternate Choices
///
/// If your keys are known at compile time, consider using the various `fz_*_map` macros instead of
/// this type as they generally perform better.
#[derive(Clone)]
pub struct FzScalarMap<K, V> {
    map_impl: MapTypes<K, V>,
}

impl<K, V> FzScalarMap<K, V> {
    /// Creates a frozen map.
    #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
    #[must_use]
    #[expect(clippy::missing_panics_doc, reason = "Only panics with more than u32::MAX entries")]
    pub fn new(entries: Vec<(K, V)>) -> Self
    where
        K: Scalar,
    {
        let entries = SortedAndDeduppedVec::new(entries, |x, y| x.0.cmp(&y.0));
        let analysis = analyze_scalar_keys(entries.iter().map(|x| x.0), TableLimits::MAP);

        Self {
            map_impl: match analysis {
                ScalarKeyAnalysisResult::DenseRange => MapTypes::Dense(DenseScalarLookupMap::from_sorted_and_dedupped(entries)),
                ScalarKeyAnalysisResult::SparseRange => MapTypes::Sparse(SparseScalarLookupMap::from_sorted_and_dedupped(entries)),
                ScalarKeyAnalysisResult::General => PerfectHashMap::with_scalar_keys(entries.into()).map_or_else(
                    |entries| {
                        let hasher = SpreadScalarHasher::default();
                        MapTypes::Spread(HashMap::from_dedupped(entries, hasher).expect("failed to create hash map"))
                    },
                    MapTypes::Hash,
                ),
            },
        }
    }

    #[doc = include_str!("../doc_snippets/get.md")]
    #[inline]
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        Q: Scalar + Comparable<K>,
    {
        dispatch_lookup!(&self.map_impl, m => m.get(key))
    }

    #[doc = include_str!("../doc_snippets/get_unlikely.md")]
    #[inline]
    pub fn get_unlikely<Q>(&self, key: &Q) -> Option<&V>
    where
        Q: Scalar + Comparable<K>,
    {
        // #[gamma::skip(match_arm.never_matches, tag = "equivalent", reason = "This only affects performance")]
        match &self.map_impl {
            MapTypes::Hash(m) => m.get_unlikely(key),
            _ => self.get(key),
        }
    }

    #[doc = include_str!("../doc_snippets/get_mut.md")]
    #[inline]
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        Q: Scalar + Comparable<K>,
    {
        dispatch_lookup!(&mut self.map_impl, m => m.get_mut(key))
    }

    #[doc = include_str!("../doc_snippets/get_key_value.md")]
    #[inline]
    pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
    where
        Q: Scalar + Comparable<K>,
    {
        dispatch_lookup!(&self.map_impl, m => m.get_key_value(key))
    }

    #[doc = include_str!("../doc_snippets/contains_key.md")]
    #[inline]
    #[must_use]
    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        Q: Scalar + Comparable<K>,
    {
        dispatch_lookup!(&self.map_impl, m => m.contains_key(key))
    }

    #[doc = include_str!("../doc_snippets/contains_key_unlikely.md")]
    #[inline]
    #[must_use]
    pub fn contains_key_unlikely<Q>(&self, key: &Q) -> bool
    where
        Q: Scalar + Comparable<K>,
    {
        // #[gamma::skip(match_arm.never_matches, tag = "equivalent", reason = "This only affects performance")]
        match &self.map_impl {
            MapTypes::Hash(m) => m.contains_key_unlikely(key),
            _ => self.contains_key(key),
        }
    }

    #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
    #[must_use]
    pub fn get_disjoint_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
    where
        Q: Scalar + Comparable<K>,
    {
        dispatch_map!(&mut self.map_impl, m => m.get_disjoint_mut(keys))
    }

    #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
    #[must_use]
    #[expect(unsafe_code, reason = "Delegates unsafe disjoint mutable lookup to inner map")]
    pub unsafe fn get_disjoint_unchecked_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
    where
        Q: Scalar + Comparable<K>,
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

impl<K, V> Default for FzScalarMap<K, V> {
    fn default() -> Self {
        Self {
            map_impl: MapTypes::Dense(DenseScalarLookupMap::default()),
        }
    }
}

impl<K, V, const N: usize> From<[(K, V); N]> for FzScalarMap<K, V>
where
    K: Scalar,
{
    fn from(entries: [(K, V); N]) -> Self {
        Self::new(Vec::from(entries))
    }
}

impl<K, V> FromIterator<(K, V)> for FzScalarMap<K, V>
where
    K: Scalar,
{
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        Self::new(iter.into_iter().collect())
    }
}

impl<K, V, Q> Map<K, V, Q> for FzScalarMap<K, V> where Q: Scalar + Comparable<K> {}

impl<K, V, Q> MapExtras<K, V, Q> for FzScalarMap<K, V>
where
    Q: Scalar + Comparable<K>,
{
    map_extras_trait_funcs!();
}

impl<K, V, Q> MapQuery<Q, V> for FzScalarMap<K, V>
where
    Q: Scalar + Comparable<K>,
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

impl<K, V> MapIteration<K, V> for FzScalarMap<K, V> {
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

impl<K, V> Len for FzScalarMap<K, V> {
    len_trait_funcs!();
}

impl<Q, V> Index<&Q> for FzScalarMap<Q, V>
where
    Q: Scalar + Eq,
{
    index_trait_funcs!();
}

impl<K, V> IntoIterator for FzScalarMap<K, V> {
    into_iterator_trait_funcs!();
}

impl<'a, K, V> IntoIterator for &'a FzScalarMap<K, V> {
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V> IntoIterator for &'a mut FzScalarMap<K, V> {
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, MT> PartialEq<MT> for FzScalarMap<K, V>
where
    K: Scalar,
    V: PartialEq,
    MT: MapQuery<K, V>,
{
    partial_eq_trait_funcs!();
}

impl<K, V> Eq for FzScalarMap<K, V>
where
    K: Scalar,
    V: Eq,
{
}

impl<K, V> Debug for FzScalarMap<K, V>
where
    K: Debug,
    V: Debug,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<K, V> Serialize for FzScalarMap<K, V>
where
    K: Serialize,
    V: Serialize,
{
    serialize_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<'de, K, V> Deserialize<'de> for FzScalarMap<K, V>
where
    K: Deserialize<'de> + Scalar,
    V: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(MapVisitor { marker: PhantomData })
    }
}

#[cfg(feature = "serde")]
struct MapVisitor<K, V> {
    marker: PhantomData<(K, V)>,
}

#[cfg(feature = "serde")]
impl<'de, K, V> Visitor<'de> for MapVisitor<K, V>
where
    K: Deserialize<'de> + Scalar,
    V: Deserialize<'de>,
{
    type Value = FzScalarMap<K, V>;

    fn expecting(&self, formatter: &mut Formatter) -> Result {
        formatter.write_str("a map with scalar keys")
    }

    fn visit_map<M>(self, mut map: M) -> core::result::Result<Self::Value, M::Error>
    where
        M: MapAccess<'de>,
    {
        let mut v = Vec::with_capacity(cautious_capacity::<(K, V)>(map.size_hint()));
        while let Some(x) = map.next_entry()? {
            v.push(x);
        }

        Ok(FzScalarMap::new(v))
    }
}

// `u64` is only a scalar on 64-bit targets
#[cfg(all(test, target_pointer_width = "64"))]
mod hashing_tests {
    use super::*;

    fn check_implementation(expect_spread: bool, keys: &[u64]) {
        let map = FzScalarMap::new(keys.iter().map(|&key| (key, key + 1)).collect());
        assert_eq!(matches!(map.map_impl, MapTypes::Spread(_)), expect_spread);
        assert_eq!(matches!(map.map_impl, MapTypes::Hash(_)), !expect_spread);

        assert_eq!(map.len(), keys.len());
        for key in keys {
            assert_eq!(map.get(key), Some(&(key + 1)));
            assert_eq!(map.get(&(key + 1)), None);
        }

        let mut found: Vec<u64> = map.keys().copied().collect();
        found.sort_unstable();
        assert_eq!(found, keys);

        let mut found: Vec<u64> = map.into_keys().collect();
        found.sort_unstable();
        assert_eq!(found, keys);
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and other tests cover the same lookups")]
    fn multiplies_keys_with_all_kinds_of_patterns() {
        for step in [4097, 4096, 1 << 32, 1 << 50, 1_000_000_000] {
            let keys: Vec<u64> = (0..500).map(|i| i * step).collect();
            check_implementation(false, &keys);

            let keys: Vec<u64> = (0..3000).map(|i| i * step).collect();
            check_implementation(false, &keys);
        }

        let keys: Vec<u64> = (0..512).map(|i| (i << 40) | (i % 64)).collect();
        check_implementation(false, &keys);
    }

    #[test]
    fn copes_with_hostile_keys() {
        const MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;
        const INVERSE: u64 = 0xF1DE_83E1_9937_733D;
        assert_eq!(MULTIPLIER.wrapping_mul(INVERSE), 1);

        // the products of these all have the same upper bits
        let mut keys: Vec<u64> = (0..1000_u64).map(|i| i.wrapping_mul(INVERSE)).collect();
        keys.sort_unstable();
        check_implementation(true, &keys);
    }
}
