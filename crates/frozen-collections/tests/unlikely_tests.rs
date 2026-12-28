//! Tests lookups of unlikely keys with all types of collections that the macros can create.

use core::cell::Cell;
use core::cmp::Ordering;
use equivalent::{Comparable, Equivalent};
use frozen_collections::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Looks up keys, the first of which is present and the second isn't.
macro_rules! check_map {
    ($map:expr, $present:expr, $missing:expr) => {{
        let map = $map;
        let expected = map.get($present);
        assert!(expected.is_some());
        assert_eq!(map.get_unlikely($present), expected);
        assert_eq!(map.get_unlikely($missing), None);
        assert!(map.contains_key_unlikely($present));
        assert!(!map.contains_key_unlikely($missing));
    }};
}

/// Looks up values, the first of which is present and the second isn't.
macro_rules! check_set {
    ($set:expr, $present:expr, $missing:expr) => {{
        let set = $set;
        assert!(set.contains_unlikely($present));
        assert!(!set.contains_unlikely($missing));
    }};
}

/// Creates a map and a set with the given keys.
macro_rules! check {
    ($map:ident, $set:ident, $present:expr, $missing:expr, $($key:expr),+) => {
        check_map!($map!({ $($key: 1),+ }), $present, $missing);
        check_set!($set!({ $($key),+ }), $present, $missing);
    };
}

#[test]
fn strings() {
    check!(fz_string_map, fz_string_set, "a", "x", "a", "b");
    check!(fz_string_map, fz_string_set, "a", "x", "a", "b", "c", "d", "e", "f", "g");
    check!(
        fz_string_map,
        fz_string_set,
        "fish",
        "bird",
        "ab",
        "fish",
        "horse",
        "elephant",
        "cat",
        "a longer key",
        "z"
    );
    check!(fz_hash_map, fz_hash_set, "a", "x", "a", "b");
    check!(fz_hash_map, fz_hash_set, "a", "x", "a", "b", "c", "d", "e", "f", "g");
    check!(fz_ordered_map, fz_ordered_set, "a", "x", "a", "b");
    check!(fz_ordered_map, fz_ordered_set, "a", "x", "a", "b", "c", "d", "e", "f", "g");

    let a = "a";
    check!(fz_string_map, fz_string_set, "a", "x", a, "b");
    check!(fz_string_map, fz_string_set, "a", "x", a, "b", "c", "d", "e");
    check!(fz_hash_map, fz_hash_set, "a", "x", a);
    check!(fz_hash_map, fz_hash_set, "a", "x", a, "b", "c", "d", "e");
    check!(fz_ordered_map, fz_ordered_set, "a", "x", a, "b");
    check!(fz_ordered_map, fz_ordered_set, "a", "x", a, "b", "c", "d", "e");
}

#[test]
fn scalars() {
    // few, dense, sparse, and random keys
    check!(fz_scalar_map, fz_scalar_set, &1, &2, 1, 1000);
    check!(fz_scalar_map, fz_scalar_set, &1, &9, 1, 2, 3, 4, 5, 6, 7);
    check!(fz_scalar_map, fz_scalar_set, &1, &5, 1, 2, 3, 4, 6, 7, 8, 10);
    check!(
        fz_scalar_map,
        fz_scalar_set,
        &1,
        &2,
        1,
        1000,
        70_000,
        900_000,
        12_345_678,
        55_555_555,
        987_654_321
    );
    check!(fz_hash_map, fz_hash_set, &1, &2, 1, 1000, 70_000, 900_000, 12_345_678);
    check!(fz_ordered_map, fz_ordered_set, &1, &2, 1, 1000, 70_000, 900_000, 12_345_678);

    let one = 1;
    check!(fz_scalar_map, fz_scalar_set, &1, &2, one);
    check!(fz_scalar_map, fz_scalar_set, &1, &2, one, 1000, 70_000, 900_000, 12_345_678);
    check!(fz_hash_map, fz_hash_set, &1, &2, one, 1000, 70_000, 900_000, 12_345_678);
    check!(fz_ordered_map, fz_ordered_set, &1, &2, one, 1000, 70_000, 900_000, 12_345_678);
}

fn check_any_map<Q: ?Sized>(map: &impl MapQuery<Q, i32>, present: &Q, missing: &Q) {
    assert_eq!(map.get_unlikely(present), Some(&1));
    assert_eq!(map.get_unlikely(missing), None);
    assert!(map.contains_key_unlikely(present));
    assert!(!map.contains_key_unlikely(missing));
}

fn check_any_set<Q: ?Sized>(set: &impl SetQuery<Q>, present: &Q, missing: &Q) {
    assert!(set.contains_unlikely(present));
    assert!(!set.contains_unlikely(missing));
}

#[test]
fn traits() {
    check_any_map(&HashMap::from([(1, 1), (2, 2)]), &1, &3);
    check_any_map(&BTreeMap::from([(1, 1), (2, 2)]), &1, &3);
    check_any_map(&FzHashMap::<_, _>::from([(1, 1), (2, 2)]), &1, &3);
    check_any_map(&FzOrderedMap::from([(1, 1), (2, 2)]), &1, &3);
    check_any_map(&FzScalarMap::from([(1, 1), (2, 2)]), &1, &3);
    check_any_map(&FzStringMap::<Box<str>, _>::from([("a", 1), ("b", 2)]), &"a", &"c");
    check_any_map(&fz_scalar_map!({ 1: 1, 2: 2 }), &1, &3);
    check_any_map(&fz_string_map!({ "a": 1, "b": 2 }), "a", "c");

    check_any_set(&HashSet::from([1, 2]), &1, &3);
    check_any_set(&BTreeSet::from([1, 2]), &1, &3);
    check_any_set(&FzHashSet::<_>::from([1, 2]), &1, &3);
    check_any_set(&FzOrderedSet::from([1, 2]), &1, &3);
    check_any_set(&FzScalarSet::from([1, 2]), &1, &3);
    check_any_set(&FzStringSet::<Box<str>>::from(["a", "b"]), &"a", &"c");
    check_any_set(&fz_scalar_set!({ 1, 2 }), &1, &3);
    check_any_set(&fz_string_set!({ "a", "b" }), "a", "c");
}

thread_local! {
    static COMPARISONS: Cell<usize> = const { Cell::new(0) };
}

/// Counts how often it is compared to a key.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Counting(u32);

impl Scalar for Counting {
    fn index(&self) -> usize {
        self.0.index()
    }
}

impl Equivalent<u32> for Counting {
    fn equivalent(&self, key: &u32) -> bool {
        COMPARISONS.set(COMPARISONS.get() + 1);
        self.0 == *key
    }
}

impl Comparable<u32> for Counting {
    fn compare(&self, key: &u32) -> Ordering {
        self.0.cmp(key)
    }
}

#[test]
#[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
fn traits_use_the_fast_lookups() {
    fn count(keys: impl Iterator<Item = u32>, has: impl Fn(&Counting) -> bool) -> usize {
        COMPARISONS.set(0);
        assert!(!keys.map(Counting).any(|key| has(&key)));
        COMPARISONS.get()
    }

    fn check_map(map: &impl MapQuery<Counting, u32>, missing: impl Iterator<Item = u32> + Clone) {
        let len = missing.clone().count();
        assert_eq!(count(missing.clone(), |key| map.contains_key(key)), len);
        assert!(count(missing.clone(), |key| map.contains_key_unlikely(key)) < len / 100);
        assert!(count(missing, |key| map.get_unlikely(key).is_some()) < len / 100);
    }

    fn check_set(set: &impl SetQuery<Counting>, missing: impl Iterator<Item = u32> + Clone) {
        let len = missing.clone().count();
        assert_eq!(count(missing.clone(), |value| set.contains(value)), len);
        assert!(count(missing, |value| set.contains_unlikely(value)) < len / 100);
    }

    let key = |i: u32| i.wrapping_mul(0x9E37_79B1);
    let missing = (100_000..200_000).map(key);
    check_map(&FzScalarMap::new((0..100_000).map(|i| (key(i), i)).collect()), missing.clone());
    check_set(&FzScalarSet::new((0..100_000).map(key).collect()), missing);
}
