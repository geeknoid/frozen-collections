//! Implementation of set ops.

use crate::sets::{Difference, Intersection, SymmetricDifference, Union};
use crate::traits::Set;

/// Common operations on sets.
pub trait SetOps<T> {
    /// Visits the values representing the union,
    /// i.e., all the values in `self` or `other`, without duplicates.
    #[must_use]
    fn union<'a, ST>(&'a self, other: &'a ST) -> Union<'a, Self, ST, T>
    where
        ST: Set<T>,
        Self: Sized + Set<T>,
    {
        Union::new(self, other)
    }

    /// Visits the values representing the symmetric difference,
    /// i.e., the values that are in `self` or in `other` but not in both.
    #[must_use]
    fn symmetric_difference<'a, ST>(&'a self, other: &'a ST) -> SymmetricDifference<'a, Self, ST, T>
    where
        ST: Set<T>,
        Self: Sized + Set<T>,
    {
        SymmetricDifference::new(self, other)
    }

    /// Visits the values representing the difference,
    /// i.e., the values that are in `self` but not in `other`.
    #[must_use]
    fn difference<'a, ST>(&'a self, other: &'a ST) -> Difference<'a, Self, ST, T>
    where
        ST: Set<T>,
        Self: Sized + Set<T>,
    {
        Difference::new(self, other)
    }

    /// Visits the values representing the intersection,
    /// i.e., the values that are both in `self` and `other`.
    ///
    /// When an equal element is present in `self` and `other`,
    /// then the resulting `Intersection` may yield references to
    /// one or the other. This can be relevant if `T` contains fields which
    /// are not compared by its `Eq` implementation and may hold different
    /// values between the two equal copies of `T` in the two sets.
    #[must_use]
    fn intersection<'a, ST>(&'a self, other: &'a ST) -> Intersection<'a, Self, ST, T>
    where
        ST: Set<T>,
        Self: Sized + Set<T>,
    {
        Intersection::new(self, other)
    }

    /// Returns `true` if `self` has no entries in common with `other`.
    /// This is equivalent to checking for an empty intersection.
    #[must_use]
    fn is_disjoint<'a, ST>(&'a self, other: &'a ST) -> bool
    where
        ST: Set<T>,
        Self: Sized + Set<T>,
    {
        if self.len() <= other.len() {
            self.iter().all(|v| !other.contains(v))
        } else {
            other.iter().all(|v| !self.contains(v))
        }
    }

    /// Returns `true` if the set is a subset of another,
    /// i.e., `other` contains at least all the values in `self`.
    #[must_use]
    fn is_subset<'a, ST>(&'a self, other: &'a ST) -> bool
    where
        ST: Set<T>,
        Self: Sized + Set<T>,
    {
        self.len() <= other.len() && self.iter().all(|v| other.contains(v))
    }

    /// Returns `true` if the set is a superset of another,
    /// i.e., `self` contains at least all the values in `other`.
    #[must_use]
    fn is_superset<'a, ST>(&'a self, other: &'a ST) -> bool
    where
        ST: Set<T>,
        Self: Sized + Set<T>,
    {
        other.len() <= self.len() && other.iter().all(|v| self.contains(v))
    }
}

impl<ST, T> SetOps<T> for ST where ST: Set<T> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fz_sets::FzOrderedSet;
    use crate::sets::{IntoIter, Iter};
    use crate::traits::{Len, SetExtras, SetIteration, SetQuery};
    use alloc::vec;
    use core::cell::Cell;

    #[cfg(not(feature = "std"))]
    use alloc::vec::Vec;

    struct CountingSet {
        inner: FzOrderedSet<i32>,
        contains_calls: Cell<usize>,
    }

    impl CountingSet {
        fn new(items: Vec<i32>) -> Self {
            Self {
                inner: FzOrderedSet::new(items),
                contains_calls: Cell::new(0),
            }
        }

        fn contains_calls(&self) -> usize {
            self.contains_calls.get()
        }
    }

    impl Len for CountingSet {
        fn len(&self) -> usize {
            self.inner.len()
        }
    }

    impl SetQuery<i32> for CountingSet {
        fn contains(&self, value: &i32) -> bool {
            self.contains_calls.set(self.contains_calls.get() + 1);
            self.inner.contains(value)
        }
    }

    impl SetExtras<i32> for CountingSet {
        fn get(&self, value: &i32) -> Option<&i32> {
            self.inner.get(value)
        }
    }

    impl IntoIterator for CountingSet {
        type Item = i32;
        type IntoIter = IntoIter<i32>;

        fn into_iter(self) -> Self::IntoIter {
            self.inner.into_iter()
        }
    }

    impl SetIteration<i32> for CountingSet {
        type Iterator<'a> = Iter<'a, i32>;

        fn iter(&self) -> Self::Iterator<'_> {
            self.inner.iter()
        }
    }

    impl Set<i32> for CountingSet {}

    #[test]
    fn is_disjoint_iterates_smaller_or_equal_set() {
        let s1 = CountingSet::new(vec![1]);
        let s2 = CountingSet::new(vec![2, 3]);
        assert_eq!(s1.get(&1), Some(&1));
        assert!(s1.is_disjoint(&s2));
        assert_eq!(s1.contains_calls(), 0);
        assert_eq!(s2.contains_calls(), 1);
        assert_eq!(s1.into_iter().count(), 1);

        let s1 = CountingSet::new(vec![1, 2]);
        let s2 = CountingSet::new(vec![3, 4]);
        assert!(s1.is_disjoint(&s2));
        assert_eq!(s1.contains_calls(), 0);
        assert_eq!(s2.contains_calls(), 2);

        let s1 = CountingSet::new(vec![1, 2, 3]);
        let s2 = CountingSet::new(vec![4]);
        assert!(s1.is_disjoint(&s2));
        assert_eq!(s1.contains_calls(), 1);
        assert_eq!(s2.contains_calls(), 0);
    }

    #[test]
    fn is_subset_and_is_superset_short_circuit_on_len() {
        let larger = CountingSet::new(vec![1, 2, 3]);
        let smaller = CountingSet::new(vec![1]);
        assert!(!larger.is_subset(&smaller));
        assert_eq!(smaller.contains_calls(), 0);

        let smaller = CountingSet::new(vec![1]);
        let larger = CountingSet::new(vec![1, 2, 3]);
        assert!(!smaller.is_superset(&larger));
        assert_eq!(smaller.contains_calls(), 0);
    }
}
