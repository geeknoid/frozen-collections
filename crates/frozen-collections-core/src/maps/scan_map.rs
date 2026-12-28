use crate::maps::decl_macros::{
    common_primary_funcs, debug_trait_funcs, get_disjoint_mut_funcs, index_trait_funcs, into_iterator_trait_funcs,
    into_iterator_trait_mut_ref_funcs, into_iterator_trait_ref_funcs, len_trait_funcs, map_extras_trait_funcs, map_iteration_trait_funcs,
    map_query_trait_funcs, partial_eq_trait_funcs, scan_primary_funcs, unlikely_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{Len, Map, MapExtras, MapIteration, MapQuery};
use crate::utils::DeduppedVec;
use core::fmt::{Debug, Formatter, Result};
use core::ops::Index;
use equivalent::Equivalent;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

#[cfg(feature = "serde")]
use {
    crate::maps::decl_macros::serialize_trait_funcs,
    serde::ser::SerializeMap,
    serde::{Serialize, Serializer},
};

/// A general-purpose map implemented using linear scanning.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[doc = include_str!("../doc_snippets/about.md")]
///
#[derive(Clone, Eq)]
pub struct ScanMap<K, V> {
    entries: Box<[(K, V)]>,
}

impl<K, V> ScanMap<K, V> {
    /// Creates a frozen map.
    #[must_use]
    pub fn new(entries: Vec<(K, V)>) -> Self
    where
        K: Eq,
    {
        Self::from_dedupped(DeduppedVec::using_eq(entries, |x, y| x.0.eq(&y.0)))
    }

    /// Creates a frozen map.
    #[must_use]
    pub(crate) fn from_dedupped(entries: DeduppedVec<(K, V)>) -> Self {
        Self {
            entries: entries.into_boxed_slice(),
        }
    }

    scan_primary_funcs!();
    unlikely_funcs!(Q: ?Sized + Equivalent<K>,);
    common_primary_funcs!(non_const_len, entries);
}

impl<K, V> Default for ScanMap<K, V> {
    fn default() -> Self {
        Self { entries: Box::default() }
    }
}

impl<KI, K, V, const N: usize> From<[(KI, V); N]> for ScanMap<K, V>
where
    KI: Into<K>,
    K: Eq,
{
    fn from(entries: [(KI, V); N]) -> Self {
        Self::new(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
}

impl<K, V, Q> Map<K, V, Q> for ScanMap<K, V> where Q: ?Sized + Equivalent<K> {}

impl<K, V, Q> MapExtras<K, V, Q> for ScanMap<K, V>
where
    Q: ?Sized + Equivalent<K>,
{
    map_extras_trait_funcs!();
}

impl<K, V, Q> MapQuery<Q, V> for ScanMap<K, V>
where
    Q: ?Sized + Equivalent<K>,
{
    map_query_trait_funcs!();
}

impl<K, V> MapIteration<K, V> for ScanMap<K, V> {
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

impl<K, V> Len for ScanMap<K, V> {
    len_trait_funcs!();
}

impl<Q, K, V> Index<&Q> for ScanMap<K, V>
where
    Q: ?Sized + Equivalent<K>,
{
    index_trait_funcs!();
}

impl<K, V> IntoIterator for ScanMap<K, V> {
    into_iterator_trait_funcs!();
}

impl<'a, K, V> IntoIterator for &'a ScanMap<K, V> {
    into_iterator_trait_ref_funcs!();
}

impl<'a, K, V> IntoIterator for &'a mut ScanMap<K, V> {
    into_iterator_trait_mut_ref_funcs!();
}

impl<K, V, MT> PartialEq<MT> for ScanMap<K, V>
where
    K: PartialEq,
    V: PartialEq,
    MT: MapQuery<K, V>,
{
    partial_eq_trait_funcs!();
}

impl<K, V> Debug for ScanMap<K, V>
where
    K: Debug,
    V: Debug,
{
    debug_trait_funcs!();
}

#[cfg(feature = "serde")]
impl<K, V> Serialize for ScanMap<K, V>
where
    K: Serialize,
    V: Serialize,
{
    serialize_trait_funcs!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inline_maps::InlineScanMap;
    use alloc::rc::Rc;
    use alloc::vec;
    use core::cell::Cell;

    #[cfg(not(feature = "std"))]
    use alloc::string::String;

    /// Counts how often it is compared or read.
    struct Counting<K> {
        key: K,
        count: Rc<Cell<usize>>,
    }

    impl<K> Counting<K> {
        fn increment(&self) {
            self.count.set(self.count.get() + 1);
        }
    }

    impl<K: PartialEq> PartialEq for Counting<K> {
        fn eq(&self, other: &Self) -> bool {
            self.key == other.key
        }
    }

    impl<K: Eq> Eq for Counting<K> {}

    impl AsRef<str> for Counting<String> {
        fn as_ref(&self) -> &str {
            self.increment();
            &self.key
        }
    }

    /// Finds a number, counting the comparisons.
    #[derive(PartialEq, Eq)]
    struct Query<'a>(i32, &'a Cell<usize>);

    impl Equivalent<i32> for Query<'_> {
        fn equivalent(&self, key: &i32) -> bool {
            self.1.set(self.1.get() + 1);
            self.0 == *key
        }
    }

    impl Equivalent<Box<i32>> for Query<'_> {
        fn equivalent(&self, key: &Box<i32>) -> bool {
            self.equivalent(&**key)
        }
    }

    /// Returns how many comparisons it took to run a function.
    fn count(count: &Cell<usize>, func: impl FnOnce()) -> usize {
        count.set(0);
        func();
        count.get()
    }

    macro_rules! check_numbers {
        ($map:expr, $first:expr, $second:expr) => {{
            let mut map = $map;
            let comparisons = Cell::new(0);
            for (key, value, expected) in [(1, Some(10), $first), (2, Some(20), $second), (3, Some(30), 3), (4, None, 3)] {
                let query = Query(key, &comparisons);
                let check = |func: &mut dyn FnMut()| assert_eq!(count(&comparisons, func), expected, "{key}");
                check(&mut || assert_eq!(map.get(&query), value.as_ref()));
                check(&mut || assert_eq!(map.get_mut(&query).copied(), value));
                check(&mut || assert_eq!(map.get_key_value(&query).map(|x| *x.1), value));
                check(&mut || assert_eq!(map.contains_key(&query), value.is_some()));
                check(&mut || assert_eq!(map.get_disjoint_mut([&query]).map(|x| x.copied()), [value]));
            }
        }};
    }

    #[test]
    fn stops_early_if_keys_own_memory() {
        let entries = || vec![(Box::new(1), 10), (Box::new(2), 20), (Box::new(3), 30)];
        check_numbers!(ScanMap::new(entries()), 1, 2);
        check_numbers!(InlineScanMap::<_, _, 3>::new(entries()), 1, 2);
    }

    #[test]
    fn converts_keys() {
        let map = ScanMap::<Box<str>, i32>::from([("a", 1), ("b", 2), ("a", 3)]);
        assert_eq!(map.len(), 2);
        assert_eq!(map.get_bytes("a"), Some(&3));
        assert_eq!(map.get_bytes("b"), Some(&2));
    }

    #[test]
    fn compares_all_keys_if_they_are_simple() {
        let entries = || vec![(1, 10), (2, 20), (3, 30)];
        check_numbers!(ScanMap::new(entries()), 3, 3);
        check_numbers!(InlineScanMap::<_, _, 3>::new(entries()), 3, 3);
    }

    #[test]
    fn stops_early_when_looking_up_bytes() {
        let reads = Rc::new(Cell::new(0));
        let entry = |key: &str, value| {
            let key = Counting {
                key: String::from(key),
                count: Rc::clone(&reads),
            };
            (key, value)
        };

        let mut map = ScanMap::new(vec![entry("a", 1), entry("bb", 2), entry("ccc", 3)]);
        for (key, value, expected) in [("a", Some(1), 1), ("bb", Some(2), 2), ("ccc", Some(3), 3), ("d", None, 3)] {
            let check = |func: &mut dyn FnMut()| assert_eq!(count(&reads, func), expected, "{key}");
            check(&mut || assert_eq!(map.get_bytes(key), value.as_ref()));
            check(&mut || assert_eq!(map.get_bytes_mut(key).copied(), value));
            check(&mut || assert_eq!(map.get_key_value_bytes(key).map(|x| *x.1), value));
            check(&mut || assert_eq!(map.contains_key_bytes(key), value.is_some()));
        }
    }
}
