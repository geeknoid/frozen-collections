use crate::analyzers::{ScalarKeyAnalysisResult, TableLimits, analyze_scalar_keys};
use crate::fz_maps::FzScalarMap;
use crate::hashers::{ScaledScalarHasher, SpreadScalarHasher};
use crate::maps::decl_macros::len_trait_funcs;
use crate::maps::{DenseScalarLookupMap, HashMap, PerfectHashMap};
use crate::sets::decl_macros::{
    bitand_trait_funcs, bitor_trait_funcs, bitxor_trait_funcs, debug_trait_funcs, into_iterator_ref_trait_funcs, into_iterator_trait_funcs,
    partial_eq_trait_funcs, set_extras_trait_funcs, set_iteration_trait_funcs, set_query_trait_funcs, sub_trait_funcs,
};
use crate::sets::{IntoIter, Iter, SparseScalarLookupSet};
use crate::traits::{LargeCollection, Len, Scalar, Set, SetExtras, SetIteration, SetOps, SetQuery};
use crate::utils::{SortedAndDeduppedVec, out_of_line};
use core::fmt::Debug;
use core::hash::Hash;
use core::ops::{BitAnd, BitOr, BitXor, Sub};
use equivalent::Comparable;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

#[cfg(feature = "serde")]
use {
    crate::sets::decl_macros::serialize_trait_funcs,
    crate::utils::cautious_capacity,
    core::fmt::{self, Formatter},
    core::marker::PhantomData,
    serde::de::{SeqAccess, Visitor},
    serde::ser::SerializeSeq,
    serde::{Deserialize, Deserializer, Serialize, Serializer},
};

#[derive(Clone)]
enum SetTypes<T> {
    Dense(DenseScalarLookupMap<T, ()>),
    Sparse(SparseScalarLookupSet<T>),
    Hash(PerfectHashMap<T, (), false, ScaledScalarHasher>),

    /// Used when multiplying the values doesn't result in decent hash codes.
    Spread(HashMap<T, (), LargeCollection, SpreadScalarHasher>),
}

/// A set optimized for fast read access with scalar values.
///
/// The values can be integers, characters, or any other type which implements [`Scalar`]. Use `#[derive(Scalar)]` for your own
/// enums, and for structs which wrap a single scalar, such as `struct UserId(u32)`.
///
#[doc = include_str!("../doc_snippets/about.md")]
///
/// # Alternate Choices
///
/// If your values are known at compile time, consider using the various `fz_*_set` macros instead of
/// this type as they generally perform better.
#[derive(Clone)]
pub struct FzScalarSet<T> {
    set_impl: SetTypes<T>,
}

impl<T> FzScalarSet<T> {
    /// Creates a new frozen set.
    #[doc = include_str!("../doc_snippets/duplicate_values.md")]
    #[must_use]
    #[expect(clippy::missing_panics_doc, reason = "Only panics with more than u32::MAX entries")]
    pub fn new(entries: Vec<T>) -> Self
    where
        T: Scalar,
    {
        let entries = SortedAndDeduppedVec::new(entries.into_iter().map(|x| (x, ())).collect(), |x, y| x.0.cmp(&y.0));
        let analysis = analyze_scalar_keys(entries.iter().map(|x| x.0), TableLimits::SET);

        Self {
            set_impl: match analysis {
                ScalarKeyAnalysisResult::DenseRange => SetTypes::Dense(DenseScalarLookupMap::from_sorted_and_dedupped(entries)),
                ScalarKeyAnalysisResult::SparseRange => SetTypes::Sparse(SparseScalarLookupSet::from_sorted_and_dedupped(entries)),
                ScalarKeyAnalysisResult::General => PerfectHashMap::with_scalar_keys(entries.into()).map_or_else(
                    |entries| {
                        let hasher = SpreadScalarHasher::default();
                        SetTypes::Spread(HashMap::from_dedupped(entries, hasher).expect("failed to create hash map"))
                    },
                    SetTypes::Hash,
                ),
            },
        }
    }

    #[doc = include_str!("../doc_snippets/get_from_set.md")]
    #[inline]
    pub fn get<Q>(&self, value: &Q) -> Option<&T>
    where
        Q: Scalar + Comparable<T>,
    {
        match &self.set_impl {
            SetTypes::Hash(m) => Some(m.get_key_value(value)?.0),
            SetTypes::Spread(m) => out_of_line(move || Some(m.get_key_value(value)?.0)),
            SetTypes::Dense(m) => Some(m.get_key_value(value)?.0),
            SetTypes::Sparse(s) => s.get(value),
        }
    }

    #[doc = include_str!("../doc_snippets/contains.md")]
    #[inline]
    #[must_use]
    pub fn contains<Q>(&self, value: &Q) -> bool
    where
        Q: Scalar + Comparable<T>,
    {
        match &self.set_impl {
            SetTypes::Hash(m) => m.contains_key(value),
            SetTypes::Spread(m) => out_of_line(move || m.contains_key(value)),
            SetTypes::Dense(m) => m.contains_key(value),
            SetTypes::Sparse(s) => s.contains(value),
        }
    }

    #[doc = include_str!("../doc_snippets/contains_unlikely.md")]
    #[inline]
    #[must_use]
    pub fn contains_unlikely<Q>(&self, value: &Q) -> bool
    where
        Q: Scalar + Comparable<T>,
    {
        // #[gamma::skip(match_arm.never_matches, tag = "equivalent", reason = "This only affects performance")]
        match &self.set_impl {
            SetTypes::Hash(m) => m.contains_key_unlikely(value),
            _ => self.contains(value),
        }
    }

    #[doc = include_str!("../doc_snippets/len.md")]
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.set_impl {
            SetTypes::Hash(m) => m.len(),
            SetTypes::Spread(m) => m.len(),
            SetTypes::Dense(m) => m.len(),
            SetTypes::Sparse(s) => s.len(),
        }
    }

    #[doc = include_str!("../doc_snippets/is_empty.md")]
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match &self.set_impl {
            SetTypes::Hash(m) => m.is_empty(),
            SetTypes::Spread(m) => m.is_empty(),
            SetTypes::Dense(m) => m.is_empty(),
            SetTypes::Sparse(s) => s.is_empty(),
        }
    }

    #[doc = include_str!("../doc_snippets/iter.md")]
    #[must_use]
    pub fn iter(&self) -> Iter<'_, T> {
        match &self.set_impl {
            SetTypes::Hash(m) => Iter::new(m.iter()),
            SetTypes::Spread(m) => Iter::new(m.iter()),
            SetTypes::Dense(m) => Iter::new(m.iter()),
            SetTypes::Sparse(s) => s.iter(),
        }
    }

    fn into_iter(self) -> IntoIter<T> {
        match self.set_impl {
            SetTypes::Hash(m) => IntoIter::new(m.into_iter()),
            SetTypes::Spread(m) => IntoIter::new(m.into_iter()),
            SetTypes::Dense(m) => IntoIter::new(m.into_iter()),
            SetTypes::Sparse(s) => s.into_iter(),
        }
    }
}

impl<T> Default for FzScalarSet<T> {
    fn default() -> Self {
        Self {
            set_impl: SetTypes::Dense(DenseScalarLookupMap::default()),
        }
    }
}

impl<T> From<FzScalarMap<T, ()>> for FzScalarSet<T>
where
    T: Scalar,
{
    fn from(map: FzScalarMap<T, ()>) -> Self {
        Self::new(map.into_keys().collect())
    }
}

impl<T, const N: usize> From<[T; N]> for FzScalarSet<T>
where
    T: Scalar,
{
    fn from(entries: [T; N]) -> Self {
        Self::new(Vec::from(entries))
    }
}

impl<T> FromIterator<T> for FzScalarSet<T>
where
    T: Scalar,
{
    fn from_iter<IT: IntoIterator<Item = T>>(iter: IT) -> Self {
        Self::new(iter.into_iter().collect())
    }
}

impl<T> Set<T, T> for FzScalarSet<T> where T: Scalar {}

impl<T, Q> SetExtras<T, Q> for FzScalarSet<T>
where
    Q: Scalar + Comparable<T>,
{
    set_extras_trait_funcs!();
}

impl<T, Q> SetQuery<Q> for FzScalarSet<T>
where
    Q: Scalar + Comparable<T>,
{
    set_query_trait_funcs!();

    #[inline]
    fn contains_unlikely(&self, value: &Q) -> bool {
        self.contains_unlikely(value)
    }
}

impl<T> SetIteration<T> for FzScalarSet<T> {
    type Iterator<'a>
        = Iter<'a, T>
    where
        T: 'a;

    set_iteration_trait_funcs!();
}

impl<T> Len for FzScalarSet<T> {
    len_trait_funcs!();
}

impl<T, ST> BitOr<&ST> for &FzScalarSet<T>
where
    T: Hash + Scalar + Clone,
    ST: Set<T>,
{
    bitor_trait_funcs!();
}

impl<T, ST> BitAnd<&ST> for &FzScalarSet<T>
where
    T: Hash + Scalar + Clone,
    ST: Set<T>,
{
    bitand_trait_funcs!();
}

impl<T, ST> BitXor<&ST> for &FzScalarSet<T>
where
    T: Hash + Scalar + Clone,
    ST: Set<T>,
{
    bitxor_trait_funcs!();
}

impl<T, ST> Sub<&ST> for &FzScalarSet<T>
where
    T: Hash + Scalar + Clone,
    ST: Set<T>,
{
    sub_trait_funcs!();
}

impl<T> IntoIterator for FzScalarSet<T> {
    into_iterator_trait_funcs!();
}

impl<'a, T> IntoIterator for &'a FzScalarSet<T> {
    into_iterator_ref_trait_funcs!();
}

impl<T, ST> PartialEq<ST> for FzScalarSet<T>
where
    T: Scalar,
    ST: SetQuery<T>,
{
    partial_eq_trait_funcs!();
}

impl<T> Eq for FzScalarSet<T> where T: Scalar {}

impl<T> Debug for FzScalarSet<T>
where
    T: Debug,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<T> Serialize for FzScalarSet<T>
where
    T: Serialize,
{
    serialize_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<'de, T> Deserialize<'de> for FzScalarSet<T>
where
    T: Deserialize<'de> + Scalar,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(SetVisitor { marker: PhantomData })
    }
}

#[cfg(feature = "serde")]
struct SetVisitor<T> {
    marker: PhantomData<T>,
}

#[cfg(feature = "serde")]
impl<'de, T> Visitor<'de> for SetVisitor<T>
where
    T: Deserialize<'de> + Scalar,
{
    type Value = FzScalarSet<T>;

    fn expecting(&self, formatter: &mut Formatter) -> fmt::Result {
        formatter.write_str("a set with scalar values")
    }

    fn visit_seq<M>(self, mut seq: M) -> Result<Self::Value, M::Error>
    where
        M: SeqAccess<'de>,
    {
        let mut v = Vec::with_capacity(cautious_capacity::<T>(seq.size_hint()));
        while let Some(x) = seq.next_element()? {
            v.push(x);
        }

        Ok(FzScalarSet::new(v))
    }
}

// `u64` is only a scalar on 64-bit targets
#[cfg(all(test, target_pointer_width = "64"))]
mod hashing_tests {
    use super::*;

    fn check_implementation(expect_spread: bool, keys: &[u64]) {
        let set = FzScalarSet::new(keys.to_vec());
        assert_eq!(matches!(set.set_impl, SetTypes::Spread(_)), expect_spread);
        assert_eq!(matches!(set.set_impl, SetTypes::Hash(_)), !expect_spread);

        assert_eq!(set.len(), keys.len());
        assert!(!set.is_empty());
        for key in keys {
            assert!(set.contains(key));
            assert_eq!(set.get(key), Some(key));
            assert!(!set.contains(&(key + 1)));
            assert_eq!(set.get(&(key + 1)), None);
        }

        let mut found: Vec<u64> = set.iter().copied().collect();
        found.sort_unstable();
        assert_eq!(found, keys);

        let mut found: Vec<u64> = set.into_iter().collect();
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
