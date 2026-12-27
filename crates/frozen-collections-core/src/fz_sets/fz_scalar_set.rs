//! Implementation of fz scalar set.

use crate::analyzers::{ScalarKeyAnalysisResult, analyze_scalar_keys};
use crate::fz_maps::FzScalarMap;
use crate::hashers::{ScalarHasher, SpreadScalarHasher};
use crate::maps::decl_macros::len_trait_funcs;
use crate::maps::{DenseScalarLookupMap, HashMap};
use crate::sets::decl_macros::{
    bitand_trait_funcs, bitor_trait_funcs, bitxor_trait_funcs, debug_trait_funcs, into_iterator_ref_trait_funcs, into_iterator_trait_funcs,
    partial_eq_trait_funcs, set_extras_trait_funcs, set_iteration_trait_funcs, set_query_trait_funcs, sub_trait_funcs,
};
use crate::sets::{IntoIter, Iter, SparseScalarLookupSet};
use crate::traits::{LargeCollection, Len, Scalar, Set, SetExtras, SetIteration, SetOps, SetQuery};
use crate::utils::SortedAndDeduppedVec;
use core::fmt::Debug;
use core::hash::Hash;
use core::ops::{BitAnd, BitOr, BitXor, Sub};
use equivalent::Comparable;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

#[cfg(feature = "serde")]
use {
    crate::sets::decl_macros::serialize_trait_funcs,
    core::fmt::Formatter,
    core::marker::PhantomData,
    serde::de::{SeqAccess, Visitor},
    serde::ser::SerializeSeq,
    serde::{Deserialize, Deserializer, Serialize, Serializer},
};

#[derive(Clone)]
enum SetTypes<T> {
    Hash(HashMap<T, (), LargeCollection, ScalarHasher>),
    SpreadHash(HashMap<T, (), LargeCollection, SpreadScalarHasher>),
    Dense(DenseScalarLookupMap<T, ()>),
    Sparse(SparseScalarLookupSet<T>),
}

/// A set optimized for fast read access with integer or enum values.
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
        let analysis = analyze_scalar_keys(entries.iter().map(|x| x.0));

        Self {
            set_impl: match analysis {
                ScalarKeyAnalysisResult::DenseRange => SetTypes::Dense(DenseScalarLookupMap::from_sorted_and_dedupped(entries)),
                ScalarKeyAnalysisResult::SparseRange => SetTypes::Sparse(SparseScalarLookupSet::from_sorted_and_dedupped(entries)),
                ScalarKeyAnalysisResult::General => {
                    let set = HashMap::from_dedupped(entries.into(), ScalarHasher {}).expect("failed to create hash map");
                    if set.has_clumps() {
                        SetTypes::SpreadHash(set.with_other_hasher(SpreadScalarHasher::default()))
                    } else {
                        SetTypes::Hash(set)
                    }
                }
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
            SetTypes::SpreadHash(m) => Some(m.get_key_value(value)?.0),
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
            SetTypes::SpreadHash(m) => m.contains_key(value),
            SetTypes::Dense(m) => m.contains_key(value),
            SetTypes::Sparse(s) => s.contains(value),
        }
    }

    #[doc = include_str!("../doc_snippets/len.md")]
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.set_impl {
            SetTypes::Hash(m) => m.len(),
            SetTypes::SpreadHash(m) => m.len(),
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
            SetTypes::SpreadHash(m) => m.is_empty(),
            SetTypes::Dense(m) => m.is_empty(),
            SetTypes::Sparse(s) => s.is_empty(),
        }
    }

    #[doc = include_str!("../doc_snippets/iter.md")]
    #[must_use]
    pub fn iter(&self) -> Iter<'_, T> {
        match &self.set_impl {
            SetTypes::Hash(m) => Iter::new(m.iter()),
            SetTypes::SpreadHash(m) => Iter::new(m.iter()),
            SetTypes::Dense(m) => Iter::new(m.iter()),
            SetTypes::Sparse(s) => s.iter(),
        }
    }

    fn into_iter(self) -> IntoIter<T> {
        match self.set_impl {
            SetTypes::Hash(m) => IntoIter::new(m.into_iter()),
            SetTypes::SpreadHash(m) => IntoIter::new(m.into_iter()),
            SetTypes::Dense(m) => IntoIter::new(m.into_iter()),
            SetTypes::Sparse(s) => s.into_iter(),
        }
    }
}

impl<T> Default for FzScalarSet<T> {
    fn default() -> Self {
        Self {
            set_impl: SetTypes::Hash(HashMap::default()),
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

    fn expecting(&self, formatter: &mut Formatter) -> core::fmt::Result {
        formatter.write_str("a set with scalar values")
    }

    fn visit_seq<M>(self, mut seq: M) -> Result<Self::Value, M::Error>
    where
        M: SeqAccess<'de>,
    {
        let mut v = Vec::with_capacity(crate::utils::cautious_capacity::<T>(seq.size_hint()));
        while let Some(x) = seq.next_element()? {
            v.push(x);
        }

        Ok(FzScalarSet::new(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn get_returns_present_and_absent() {
        let set = FzScalarSet::new(vec![1_i32, 2, 3]);
        assert_eq!(set.get(&2), Some(&2));
        assert_eq!(set.get(&99), None);

        let sparse = FzScalarSet::new(vec![1_i32, 3, 5, 7, 10]);
        assert_eq!(sparse.get(&5), Some(&5));
        assert_eq!(sparse.get(&4), None);

        let hashed = FzScalarSet::new(vec![1_i32, 1000, 100_000]);
        assert_eq!(hashed.get(&1000), Some(&1000));
        assert_eq!(hashed.get(&42), None);
    }

    #[test]
    fn get_only_requires_the_query_to_be_scalar() {
        fn lookup<'a, T, Q: Scalar + Comparable<T>>(set: &'a FzScalarSet<T>, value: &Q) -> [Option<&'a T>; 2] {
            [set.get(value), SetExtras::get(set, value)]
        }

        assert_eq!(lookup(&FzScalarSet::new(vec![1, 3, 5]), &3), [Some(&3); 2]);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn deserialize_errors() {
        use alloc::format;
        use serde::de::value::{Error as DeError, I32Deserializer, SeqDeserializer};

        let err = FzScalarSet::<i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a set with scalar values");

        let err = FzScalarSet::<i32>::deserialize(SeqDeserializer::<_, DeError>::new(["bad"].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

// `u64` is only a scalar on 64-bit targets
#[cfg(all(test, target_pointer_width = "64"))]
mod hashing_tests {
    use super::*;

    fn check_implementation(expect_spread: bool, keys: &[u64]) {
        let set = FzScalarSet::new(keys.to_vec());
        assert_eq!(matches!(set.set_impl, SetTypes::SpreadHash(_)), expect_spread);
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
    fn spreads_clumped_keys() {
        for step in [4096, 1 << 32, 1_000_000_000] {
            let keys: Vec<u64> = (0..500).map(|i| i * step).collect();
            check_implementation(true, &keys);
        }
    }

    #[test]
    fn uses_other_keys_as_they_are() {
        // the low bits are all different
        let keys: Vec<u64> = (0..500).map(|i| i * 4097).collect();
        check_implementation(false, &keys);
    }
}
