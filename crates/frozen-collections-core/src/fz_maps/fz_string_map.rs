//! Implementation of fz string map.

use crate::DefaultBuildHasher;
use crate::analyzers::{
    Effort, SliceKeyAnalysisResult, analyze_slice_keys, find_perfect_hash, find_unique_subslices, num_slots_for_random_hash_codes,
};
use crate::hashers::{BytesHasher, LeftRangeHasher, LengthHasher, RemixedHasher, RightRangeHasher, remix};
use crate::maps::HashMap;
use crate::maps::decl_macros::{
    debug_trait_funcs, index_trait_funcs, len_trait_funcs, map_iteration_trait_funcs, map_query_trait_funcs, partial_eq_trait_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{
    CollectionMagnitude, Hasher, LargeCollection, Len, Map, MapExtras, MapIteration, MapQuery, MediumCollection, SmallCollection,
};
use crate::utils::DeduppedVec;
use core::array;
use core::fmt::{Debug, Formatter, Result};
use core::hash::{BuildHasher, Hash};
use core::ops::Index;
use equivalent::Equivalent;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

#[cfg(feature = "compact_str")]
use compact_str::CompactString;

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
    BridgeSmall(HashMap<K, V, SmallCollection, RemixedHasher<BytesHasher<BH>>>),
    LengthSmall(HashMap<K, V, SmallCollection, LengthHasher>),
    LeftRangeSmall(HashMap<K, V, SmallCollection, RemixedHasher<LeftRangeHasher<BH>>>),
    RightRangeSmall(HashMap<K, V, SmallCollection, RemixedHasher<RightRangeHasher<BH>>>),

    BridgeMedium(HashMap<K, V, MediumCollection, BytesHasher<BH>>),
    LengthMedium(HashMap<K, V, MediumCollection, LengthHasher>),
    LeftRangeMedium(HashMap<K, V, MediumCollection, LeftRangeHasher<BH>>),
    RightRangeMedium(HashMap<K, V, MediumCollection, RightRangeHasher<BH>>),

    BridgeLarge(HashMap<K, V, LargeCollection, BytesHasher<BH>>),
    LengthLarge(HashMap<K, V, LargeCollection, LengthHasher>),
    LeftRangeLarge(HashMap<K, V, LargeCollection, LeftRangeHasher<BH>>),
    RightRangeLarge(HashMap<K, V, LargeCollection, RightRangeHasher<BH>>),
}

macro_rules! match_map_types {
    ($self:expr, $m:ident => $body:expr) => {
        match $self {
            MapTypes::BridgeSmall($m) => $body,
            MapTypes::BridgeMedium($m) => $body,
            MapTypes::BridgeLarge($m) => $body,
            MapTypes::LengthSmall($m) => $body,
            MapTypes::LengthMedium($m) => $body,
            MapTypes::LengthLarge($m) => $body,
            MapTypes::LeftRangeSmall($m) => $body,
            MapTypes::LeftRangeMedium($m) => $body,
            MapTypes::LeftRangeLarge($m) => $body,
            MapTypes::RightRangeSmall($m) => $body,
            MapTypes::RightRangeMedium($m) => $body,
            MapTypes::RightRangeLarge($m) => $body,
        }
    };
}

/// A map optimized for fast read access with string keys.
///
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
#[derive(Clone)]
pub struct FzStringMap<K, V, BH = DefaultBuildHasher> {
    map_impl: MapTypes<K, V, BH>,
}

#[derive(Clone, Copy)]
enum Magnitude {
    Small,
    Medium,
    Large,
}

/// With fewer keys than this, collisions are rare enough that looking for a perfect hash doesn't pay off.
const MIN_PERFECT_HASH_KEYS: usize = 20;

const fn magnitude_for_len(len: usize) -> Magnitude {
    if len <= SmallCollection::MAX_CAPACITY {
        Magnitude::Small
    } else if len <= MediumCollection::MAX_CAPACITY {
        Magnitude::Medium
    } else {
        Magnitude::Large
    }
}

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

fn make_map<K, V, BH>(entries: DeduppedVec<(K, V)>, analysis: SliceKeyAnalysisResult, bh: BH) -> MapTypes<K, V, BH>
where
    BH: BuildHasher + Clone,
    K: AsRef<str> + Hash + Len,
{
    let (analysis, magnitude) = match (analysis, magnitude_for_len(entries.len())) {
        (SliceKeyAnalysisResult::Length, magnitude) => (SliceKeyAnalysisResult::Length, magnitude),

        // small maps spend extra effort to avoid collisions, which isn't worth it when there are few keys, so use a medium map instead
        (analysis, Magnitude::Small) if entries.len() < MIN_PERFECT_HASH_KEYS => (analysis, Magnitude::Medium),

        (analysis, Magnitude::Small) => (refine_small_analysis(&entries, analysis, &bh), Magnitude::Small),
        (analysis, magnitude) => (analysis, magnitude),
    };

    let is_whole_key = analysis == SliceKeyAnalysisResult::General;
    let map = make_map_with_magnitude(entries, analysis, magnitude, bh.clone());
    // #[gamma::skip(logical.or_remove_left, tag = "equivalent", reason = "this just avoids creating the same map again")]
    if is_whole_key || !match_map_types!(&map, m => m.has_clumps()) {
        return map;
    }

    // Too many keys only differ in ways that the hasher ignores. Hashing whole keys is slower, but not nearly as slow as looking
    // through many keys for each lookup.
    let entries = match_map_types!(map, m => m.into_dedupped());
    make_map_with_magnitude(entries, SliceKeyAnalysisResult::General, magnitude, bh)
}

fn make_map_with_magnitude<K, V, BH>(
    entries: DeduppedVec<(K, V)>,
    analysis: SliceKeyAnalysisResult,
    magnitude: Magnitude,
    bh: BH,
) -> MapTypes<K, V, BH>
where
    BH: BuildHasher,
    K: AsRef<str> + Hash + Len,
{
    match (analysis, magnitude) {
        (SliceKeyAnalysisResult::General, Magnitude::Small) => MapTypes::BridgeSmall(make_small_map(entries, BytesHasher::new(bh))),
        (SliceKeyAnalysisResult::General, Magnitude::Medium) => MapTypes::BridgeMedium(make_large_map(entries, BytesHasher::new(bh))),
        (SliceKeyAnalysisResult::General, Magnitude::Large) => MapTypes::BridgeLarge(make_large_map(entries, BytesHasher::new(bh))),
        (SliceKeyAnalysisResult::Length, Magnitude::Small) => {
            MapTypes::LengthSmall(HashMap::from_dedupped(entries, LengthHasher).expect("failed to create hash map"))
        }
        (SliceKeyAnalysisResult::Length, Magnitude::Medium) => {
            MapTypes::LengthMedium(HashMap::from_dedupped(entries, LengthHasher).expect("failed to create hash map"))
        }
        (SliceKeyAnalysisResult::Length, Magnitude::Large) => {
            MapTypes::LengthLarge(HashMap::from_dedupped(entries, LengthHasher).expect("failed to create hash map"))
        }
        (SliceKeyAnalysisResult::LeftHandSubslice(range), Magnitude::Small) => {
            MapTypes::LeftRangeSmall(make_small_map(entries, LeftRangeHasher::new(bh, range)))
        }
        (SliceKeyAnalysisResult::LeftHandSubslice(range), Magnitude::Medium) => {
            MapTypes::LeftRangeMedium(make_large_map(entries, LeftRangeHasher::new(bh, range)))
        }
        (SliceKeyAnalysisResult::LeftHandSubslice(range), Magnitude::Large) => {
            MapTypes::LeftRangeLarge(make_large_map(entries, LeftRangeHasher::new(bh, range)))
        }
        (SliceKeyAnalysisResult::RightHandSubslice(range), Magnitude::Small) => {
            MapTypes::RightRangeSmall(make_small_map(entries, RightRangeHasher::new(bh, range)))
        }
        (SliceKeyAnalysisResult::RightHandSubslice(range), Magnitude::Medium) => {
            MapTypes::RightRangeMedium(make_large_map(entries, RightRangeHasher::new(bh, range)))
        }
        (SliceKeyAnalysisResult::RightHandSubslice(range), Magnitude::Large) => {
            MapTypes::RightRangeLarge(make_large_map(entries, RightRangeHasher::new(bh, range)))
        }
    }
}

/// Prefers subslices which are different for every key, since that makes it possible to avoid all collisions.
fn refine_small_analysis<K, V, BH>(entries: &DeduppedVec<(K, V)>, analysis: SliceKeyAnalysisResult, bh: &BH) -> SliceKeyAnalysisResult
where
    BH: BuildHasher,
    K: AsRef<str>,
{
    const MAX_WHOLE_KEY_LEN: usize = 64;

    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "tolerating duplicates only makes it easier to find a subslice, so the analysis below would find nothing either")]
    if analysis == SliceKeyAnalysisResult::General {
        return analysis;
    }

    let keys: Vec<&[u8]> = entries.iter().map(|x| x.0.as_ref().as_bytes()).collect();
    match find_unique_subslices(&keys, bh) {
        // hashing whole keys is worth it to avoid collisions, unless the keys are long
        SliceKeyAnalysisResult::General if keys.iter().any(|k| k.len() > MAX_WHOLE_KEY_LEN) => analysis,
        unique => unique,
    }
}

/// Creates a map using a hasher whose hash codes are as good as random.
fn make_large_map<K, V, CM, H>(entries: DeduppedVec<(K, V)>, hasher: H) -> HashMap<K, V, CM, H>
where
    CM: CollectionMagnitude,
    H: Hasher<K>,
{
    let num_hash_slots = num_slots_for_random_hash_codes(entries.len());
    HashMap::from_dedupped_with_num_hash_slots(entries, hasher, num_hash_slots).expect("failed to create hash map")
}

/// Creates a small hash map, trying to avoid any collisions.
fn make_small_map<K, V, H>(entries: DeduppedVec<(K, V)>, hasher: H) -> HashMap<K, V, SmallCollection, RemixedHasher<H>>
where
    H: Hasher<K>,
{
    const FIRST_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

    let codes: Vec<u64> = entries.iter().map(|x| hasher.hash_one(&x.0)).collect();

    let mut unique_codes = codes.clone();
    // #[gamma::skip(iter.remove_sort, tag = "equivalent", reason = "without this, we would look for a perfect hash in vain before getting the same result")]
    unique_codes.sort_unstable();
    // #[gamma::skip(iter.remove_dedup, tag = "equivalent", reason = "without this, we would look for a perfect hash in vain before getting the same result")]
    unique_codes.dedup();

    // when some hash codes are the same, collisions can't be avoided so don't even try
    // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "without this, we would look for a perfect hash in vain before getting the same result")]
    // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "any seed works, this one is merely a good starting point")]
    // #[gamma::skip(expr.increment, tag = "equivalent", reason = "any seed works, this one is merely a good starting point")]
    let perfect = if unique_codes.len() == codes.len() {
        find_perfect_hash(codes.len(), FIRST_SEED, Effort::RUNTIME, |seed, i| remix(codes[i], seed | 1))
    } else {
        None
    };

    // #[gamma::skip(fallback.map_or_to_default, tag = "equivalent", reason = "any odd multiplier gives correct results when there is no perfect hash")]
    // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "any odd multiplier gives correct results when there is no perfect hash")]
    // #[gamma::skip(expr.increment, tag = "equivalent", reason = "any odd multiplier gives correct results when there is no perfect hash")]
    let multiplier = perfect.map_or(FIRST_SEED, |p| p.seed) | 1;

    HashMap::from_dedupped_with_num_hash_slots(entries, RemixedHasher::new(hasher, multiplier), perfect.map(|p| p.num_hash_slots))
        .expect("failed to create hash map")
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
        let entries = remove_duplicates(entries);

        let analysis = analyze_slice_keys(entries.iter().map(|x| x.0.as_bytes()), &bh);

        Self {
            map_impl: make_map(entries, analysis, bh),
        }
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
        let entries = remove_duplicates(entries);
        let analysis = analyze_slice_keys(entries.iter().map(|x| x.0.as_bytes()), &bh);

        Self {
            map_impl: make_map(entries, analysis, bh),
        }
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
        let entries = remove_duplicates(entries);
        let analysis = analyze_slice_keys(entries.iter().map(|x| x.0.as_bytes()), &bh);

        Self {
            map_impl: make_map(entries, analysis, bh),
        }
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
        match_map_types!(&self.map_impl, m => m.get(key.as_ref()))
    }

    #[doc = include_str!("../doc_snippets/get_mut.md")]
    #[inline]
    pub fn get_mut(&mut self, key: impl AsRef<str>) -> Option<&mut V>
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        match_map_types!(&mut self.map_impl, m => m.get_mut(key.as_ref()))
    }

    #[doc = include_str!("../doc_snippets/get_key_value.md")]
    #[inline]
    pub fn get_key_value(&self, key: impl AsRef<str>) -> Option<(&K, &V)>
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        match_map_types!(&self.map_impl, m => m.get_key_value(key.as_ref()))
    }

    #[doc = include_str!("../doc_snippets/contains_key.md")]
    #[inline]
    #[must_use]
    pub fn contains_key(&self, key: impl AsRef<str>) -> bool
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        match_map_types!(&self.map_impl, m => m.contains_key(key.as_ref()))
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
        match_map_types!(&self.map_impl, m => m.get_bytes(key.as_ref()))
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
        match_map_types!(&mut self.map_impl, m => m.get_bytes_mut(key.as_ref()))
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
        match_map_types!(&self.map_impl, m => m.get_key_value_bytes(key.as_ref()))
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
        match_map_types!(&self.map_impl, m => m.contains_key_bytes(key.as_ref()))
    }

    #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
    #[expect(clippy::needless_pass_by_value, reason = "By design")]
    pub fn get_disjoint_mut<const N: usize>(&mut self, keys: [impl AsRef<str>; N]) -> [Option<&mut V>; N]
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        let keys: [&str; N] = array::from_fn(|i| keys[i].as_ref());
        match_map_types!(&mut self.map_impl, m => m.get_disjoint_mut(keys))
    }

    #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "Accepts owned or borrowed AsRef<str> arrays ergonomically"
    )]
    #[expect(unsafe_code, reason = "Delegates unsafe disjoint mutable lookup to inner map")]
    pub unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [impl AsRef<str>; N]) -> [Option<&mut V>; N]
    where
        BH: BuildHasher,
        str: Equivalent<K>,
    {
        let keys: [&str; N] = array::from_fn(|i| keys[i].as_ref());
        // SAFETY: The caller must ensure that the keys are disjoint.
        match_map_types!(&mut self.map_impl, m => unsafe { m.get_disjoint_unchecked_mut(keys) })
    }

    #[doc = include_str!("../doc_snippets/len.md")]
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        match_map_types!(&self.map_impl, m => m.len())
    }

    #[doc = include_str!("../doc_snippets/is_empty.md")]
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match_map_types!(&self.map_impl, m => m.is_empty())
    }

    #[doc = include_str!("../doc_snippets/iter.md")]
    #[must_use]
    pub fn iter(&self) -> Iter<'_, K, V> {
        match_map_types!(&self.map_impl, m => m.iter())
    }

    #[doc = include_str!("../doc_snippets/iter_mut.md")]
    #[must_use]
    pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        match_map_types!(&mut self.map_impl, m => m.iter_mut())
    }

    #[must_use]
    fn into_iter(self) -> IntoIter<K, V> {
        match_map_types!(self.map_impl, m => m.into_iter())
    }

    #[doc = include_str!("../doc_snippets/keys.md")]
    #[must_use]
    pub fn keys(&self) -> Keys<'_, K, V> {
        match_map_types!(&self.map_impl, m => m.keys())
    }

    #[doc = include_str!("../doc_snippets/into_keys.md")]
    #[must_use]
    pub fn into_keys(self) -> IntoKeys<K, V> {
        match_map_types!(self.map_impl, m => m.into_keys())
    }

    #[doc = include_str!("../doc_snippets/values.md")]
    #[must_use]
    pub fn values(&self) -> Values<'_, K, V> {
        match_map_types!(&self.map_impl, m => m.values())
    }

    #[doc = include_str!("../doc_snippets/values_mut.md")]
    #[must_use]
    pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        match_map_types!(&mut self.map_impl, m => m.values_mut())
    }

    #[doc = include_str!("../doc_snippets/into_values.md")]
    #[must_use]
    pub fn into_values(self) -> IntoValues<K, V> {
        match_map_types!(self.map_impl, m => m.into_values())
    }
}

impl<V, BH> Default for FzStringMap<Box<str>, V, BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self {
            map_impl: MapTypes::BridgeMedium(HashMap::default()),
        }
    }
}

impl<V, BH> Default for FzStringMap<&str, V, BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self {
            map_impl: MapTypes::BridgeMedium(HashMap::default()),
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
            map_impl: MapTypes::BridgeMedium(HashMap::default()),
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
        let mut v: Vec<(Box<str>, V)> = Vec::with_capacity(crate::utils::cautious_capacity::<(Box<str>, V)>(map.size_hint()));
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
        let mut v: Vec<(CompactString, V)> = Vec::with_capacity(crate::utils::cautious_capacity::<(CompactString, V)>(map.size_hint()));
        while let Some(x) = map.next_entry()? {
            v.push(x);
        }

        Ok(FzStringMap::with_hasher_compact_owned(v, BH::default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn magnitude_for_len_tiers() {
        assert!(matches!(magnitude_for_len(0), Magnitude::Small));
        assert!(matches!(magnitude_for_len(SmallCollection::MAX_CAPACITY), Magnitude::Small));
        assert!(matches!(magnitude_for_len(SmallCollection::MAX_CAPACITY + 1), Magnitude::Medium));
        assert!(matches!(magnitude_for_len(MediumCollection::MAX_CAPACITY), Magnitude::Medium));
        assert!(matches!(magnitude_for_len(MediumCollection::MAX_CAPACITY + 1), Magnitude::Large));
    }

    #[test]
    fn make_map_all_analysis_and_magnitude_variants() {
        let magnitudes = [Magnitude::Small, Magnitude::Medium, Magnitude::Large];
        for magnitude in magnitudes {
            for analysis in [
                SliceKeyAnalysisResult::General,
                SliceKeyAnalysisResult::Length,
                SliceKeyAnalysisResult::LeftHandSubslice(0..1),
                SliceKeyAnalysisResult::RightHandSubslice(0..1),
            ] {
                let entries = DeduppedVec::using_cmp(vec![("alpha", 1_i32), ("beta", 2_i32)], |x, y| x.0.cmp(y.0));
                let map = FzStringMap {
                    map_impl: make_map_with_magnitude(entries, analysis, magnitude, DefaultBuildHasher::default()),
                };
                assert_eq!(map.get("alpha"), Some(&1));
                assert_eq!(map.get("beta"), Some(&2));
                assert_eq!(map.get("gamma"), None);
            }
        }
    }

    #[test]
    fn length_hashing_ignores_custom_len() {
        #[derive(PartialEq, Eq, Hash)]
        struct CharCounted(&'static str);

        impl AsRef<str> for CharCounted {
            fn as_ref(&self) -> &str {
                self.0
            }
        }

        impl Len for CharCounted {
            fn len(&self) -> usize {
                self.0.chars().count()
            }
        }

        impl Equivalent<CharCounted> for str {
            fn equivalent(&self, key: &CharCounted) -> bool {
                self == key.0
            }
        }

        // 1, 2, and 4 bytes, but all a single character
        let keys = ["a", "é", "🦀"];
        assert!(keys.iter().all(|k| CharCounted(k).len() == 1));

        let entries = DeduppedVec::using_cmp(keys.iter().map(|k| (CharCounted(k), k.len())).collect(), |x, y| x.0.0.cmp(y.0.0));
        let map = FzStringMap {
            map_impl: make_map_with_magnitude(
                entries,
                SliceKeyAnalysisResult::Length,
                Magnitude::Small,
                DefaultBuildHasher::default(),
            ),
        };

        for key in keys {
            assert_eq!(map.get(key), Some(&key.len()));
            assert_eq!(map.get_bytes(key), Some(&key.len()));
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn deserialize_errors_box_str() {
        use alloc::format;
        use serde::de::value::{Error as DeError, I32Deserializer, MapDeserializer};

        let err = FzStringMap::<Box<str>, i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a map with string keys");

        let err = FzStringMap::<Box<str>, i32>::deserialize(MapDeserializer::<_, DeError>::new([("a", "bad")].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }

    #[cfg(all(feature = "serde", feature = "compact_str"))]
    #[test]
    fn deserialize_errors_compact_str() {
        use alloc::format;
        use serde::de::value::{Error as DeError, I32Deserializer, MapDeserializer};

        let err = FzStringMap::<CompactString, i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a map with string keys");

        let err =
            FzStringMap::<CompactString, i32>::deserialize(MapDeserializer::<_, DeError>::new([("a", "bad")].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }

    /// Describes the implementation used by a map, and whether it has any collisions.
    fn implementation<V, BH>(map: &FzStringMap<Box<str>, V, BH>) -> (&'static str, bool) {
        match &map.map_impl {
            MapTypes::BridgeSmall(m) => ("whole small", m.has_collisions()),
            MapTypes::LeftRangeSmall(m) => ("left small", m.has_collisions()),
            MapTypes::RightRangeSmall(m) => ("right small", m.has_collisions()),
            MapTypes::LengthSmall(m) => ("length small", m.has_collisions()),
            MapTypes::LeftRangeMedium(m) => ("left medium", m.has_collisions()),
            _ => ("other", false),
        }
    }

    fn check_implementation(expected: (&str, bool), keys: &[String]) {
        // the outcome shouldn't depend on getting lucky with the seed
        for seed in 0..20 {
            let entries = keys.iter().enumerate().map(|(i, k)| (k, i)).collect();
            let map = FzStringMap::with_hasher(entries, foldhash::fast::FixedState::with_seed(seed));
            assert_eq!(implementation(&map), expected, "{} keys, seed {seed}", keys.len());

            for (i, key) in keys.iter().enumerate() {
                assert_eq!(map.get(key), Some(&i));
                assert_eq!(map.get_bytes(key), Some(&i));
                assert_eq!(map.get(format!("{key}!")), None);
                assert_eq!(map.get(format!("!{key}")), None);
            }
        }
    }

    #[test]
    fn small_maps_avoid_collisions() {
        let nums: &[usize] = if cfg!(miri) { &[20] } else { &[20, 40, 80] };
        for &num in nums {
            let left: Vec<String> = (0..num).map(|i| format!("{:03}{}", i * 7, "x".repeat(i % 3 + 2))).collect();
            check_implementation(("left small", false), &left);

            let right: Vec<String> = (0..num).map(|i| format!("{}{:03}.txt", "x".repeat(i % 3 + 2), i * 7)).collect();
            check_implementation(("right small", false), &right);

            // every byte matters
            let whole: Vec<String> = (0..num).map(|i| format!("{i:02x}")).collect();
            check_implementation(("whole small", false), &whole);
        }

        // lengths are already as good as it gets
        let lengths: Vec<String> = (1..30).map(|len| "a".repeat(len)).collect();
        check_implementation(("length small", false), &lengths);
    }

    #[test]
    fn only_some_sizes_avoid_collisions() {
        let make = |num: usize| {
            let entries = (0..num).map(|i| (format!("{i:03}-key"), i)).collect();
            implementation(&FzStringMap::with_hasher(entries, foldhash::fast::FixedState::with_seed(1))).0
        };

        assert_eq!(make(19), "left medium");
        assert_eq!(make(20), "left small");
        assert_eq!(make(255), "left small");
        assert_eq!(make(256), "left medium");

        let entries = (0..19).map(|i| (format!("{i:02x}"), i)).collect();
        assert_eq!(implementation(&FzStringMap::new(entries)).0, "other");
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and other tests cover the same lookups")]
    fn small_maps_only_hash_short_keys_whole() {
        // the first byte is enough for all but the last two keys, whose other difference is too far away to hash them together
        let make = |padding: usize| -> Vec<String> {
            let gap = "-".repeat(padding);
            (0..40u8)
                .map(|i| format!("{}{gap}{}{gap}", char::from(b'A' + i.min(38)), i % 2))
                .collect()
        };

        assert_eq!(make(31)[0].len(), 64);
        check_implementation(("whole small", false), &make(31));

        // here we live with a collision instead
        check_implementation(("left small", true), &make(32));

        // a single long key makes the difference
        let mut keys = make(31);
        keys.push(format!("z{}", "-".repeat(64)));
        check_implementation(("left small", true), &keys);
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and other tests cover the same lookups")]
    fn falls_back_to_hashing_whole_keys() {
        // 4% of the keys start the same, which is few enough that the analysis picks these characters
        let shared_start = |num: usize| -> Vec<String> {
            (0..num)
                .map(|i| {
                    if i % 25 == 0 {
                        format!("same-{i:04x}")
                    } else {
                        format!("{i:04x}-same")
                    }
                })
                .collect()
        };
        let varied_lengths = |num: usize| -> Vec<String> { (0..num).map(|i| format!("{i:04x}{}", "-".repeat(i % 30))).collect() };

        for num in [1000, 10_200, 65_536] {
            for keys in [shared_start(num), varied_lengths(num)] {
                let map = FzStringMap::with_hasher(
                    keys.iter().enumerate().map(|(i, k)| (k, i)).collect(),
                    foldhash::fast::FixedState::with_seed(1),
                );
                assert!(!match_map_types!(&map.map_impl, m => m.has_clumps()), "{num} keys like {}", keys[1]);
                assert_eq!(map.len(), num);
                for (i, key) in keys.iter().enumerate() {
                    assert_eq!(map.get(key), Some(&i));
                }
            }
        }
    }

    #[test]
    fn last_duplicate_wins() {
        let unsorted = vec![("a", 1), ("b", 2), ("a", 3), ("c", 4), ("a", 5)];
        let sorted = vec![("a", 1), ("a", 5), ("b", 2), ("c", 4)];
        for entries in [unsorted, sorted] {
            let map = FzStringMap::new(entries.clone());
            assert_eq!(["a", "b", "c"].map(|k| map.get(k)), [Some(&5), Some(&2), Some(&4)]);
            assert_eq!(map.len(), 3);

            let map = FzStringMap::new_for_str(entries);
            assert_eq!(["a", "b", "c"].map(|k| map.get(k)), [Some(&5), Some(&2), Some(&4)]);
            assert_eq!(map.len(), 3);
        }
    }
}
