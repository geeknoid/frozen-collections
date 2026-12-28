//! Tests for maps.

#[cfg(feature = "std")]
mod decl_macros {
    use core::cmp::Ordering;
    use core::hash::{Hash, Hasher};
    use core::panic::AssertUnwindSafe;
    use equivalent::{Comparable, Equivalent};
    use frozen_collections_core::hashers::BridgeHasher;
    use frozen_collections_core::maps::{HashMap, OrderedSearchMap, ScanMap};
    use std::panic::catch_unwind;

    #[derive(Eq, PartialEq)]
    struct AliasQuery {
        id: u8,
        key: i32,
    }

    impl Hash for AliasQuery {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.key.hash(state);
        }
    }

    impl Equivalent<i32> for AliasQuery {
        fn equivalent(&self, key: &i32) -> bool {
            self.key == *key
        }
    }

    impl Comparable<i32> for AliasQuery {
        fn compare(&self, key: &i32) -> Ordering {
            self.key.cmp(key)
        }
    }

    #[test]
    fn get_disjoint_mut_panics_on_distinct_aliasing_queries() {
        let q1 = AliasQuery { id: 1, key: 1 };
        let q2 = AliasQuery { id: 2, key: 1 };
        assert!(q1 != q2);

        let mut hash_map = HashMap::<i32, i32>::with_hasher(vec![(1, 10), (2, 20)], BridgeHasher::default()).unwrap();
        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _ = hash_map.get_disjoint_mut([&q1, &q2]);
            }))
            .is_err()
        );

        let mut ordered_map = OrderedSearchMap::<i32, i32>::new(vec![(1, 10), (2, 20)]);
        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _ = ordered_map.get_disjoint_mut([&q1, &q2]);
            }))
            .is_err()
        );

        let mut scan_map = ScanMap::<i32, i32>::new(vec![(1, 10), (2, 20)]);
        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _ = scan_map.get_disjoint_mut([&q1, &q2]);
            }))
            .is_err()
        );
    }
}

mod dense_scalar_lookup_map {
    use frozen_collections_core::maps::DenseScalarLookupMap;

    #[test]
    fn error_in_new() {
        let map = DenseScalarLookupMap::<u8, u8>::new(vec![(1, 1), (2, 2), (4, 3)]);
        assert_eq!(map, Err("keys must be in a contiguous range <= usize::MAX in size".to_string()));
    }

    #[test]
    fn valid_new_and_default_empty() {
        let map = DenseScalarLookupMap::new(vec![(10_usize, "a"), (11, "b")]).unwrap();
        assert_eq!(map.get(&10), Some(&"a"));
        assert_eq!(map.get(&11), Some(&"b"));
        assert_eq!(map.get(&9), None);

        let empty = DenseScalarLookupMap::<usize, u8>::default();
        assert!(!empty.contains_key(&0));
        assert!(!empty.contains_key(&1));
        assert_eq!(empty.get(&0), None);
        assert_eq!(empty.get(&1), None);
    }
}

mod hash_map {
    use frozen_collections_core::hashers::BridgeHasher;
    use frozen_collections_core::maps::HashMap;
    use frozen_collections_core::traits::SmallCollection;

    #[test]
    fn fails_when_not_in_magnitude() {
        let mut input: Vec<(i32, i32)> = Vec::new();
        for i in 0..255 {
            input.push((i, i));
        }

        let _ = HashMap::<_, _, SmallCollection, BridgeHasher>::with_hasher(input, BridgeHasher::default()).unwrap();

        let mut input: Vec<(i32, i32)> = Vec::new();
        for i in 0..256 {
            input.push((i, i));
        }

        let _ = HashMap::<_, _, SmallCollection, BridgeHasher>::with_hasher(input, BridgeHasher::default()).unwrap_err();
    }
}

mod ordered_search_map {
    use frozen_collections_core::maps::OrderedSearchMap;

    #[test]
    fn finds_all_keys_whatever_the_layout() {
        for len in (0..200).step_by(if cfg!(miri) { 33 } else { 1 }) {
            let map: OrderedSearchMap<String, usize> = OrderedSearchMap::new((0..len).map(|i| (format!("{:03}", i * 2), i)).collect());
            for i in 0..len {
                assert_eq!(map.get(format!("{:03}", i * 2).as_str()), Some(&i));
                assert_eq!(map.get(format!("{:03}", i * 2 + 1).as_str()), None);
            }

            assert_eq!(map.get(""), None);
            assert_eq!(map.get("~"), None);
        }
    }
}

mod sparse_scalar_lookup_map {
    use frozen_collections_core::maps::SparseScalarLookupMap;
    use frozen_collections_core::traits::{CollectionMagnitude, SmallCollection};

    #[test]
    fn default_empty_rejects_zero_and_one() {
        let empty = SparseScalarLookupMap::<usize, u8>::default();
        assert!(!empty.contains_key(&0));
        assert!(!empty.contains_key(&1));
        assert_eq!(empty.get(&0), None);
        assert_eq!(empty.get(&1), None);
    }

    #[test]
    fn with_magnitude_accepts_max_capacity() {
        let entries: Vec<(usize, usize)> = (0..SmallCollection::MAX_CAPACITY).map(|i| (i * 2, i)).collect();
        let map: SparseScalarLookupMap<usize, usize, SmallCollection> = SparseScalarLookupMap::with_magnitude(entries);
        assert_eq!(map.len(), SmallCollection::MAX_CAPACITY);
        assert_eq!(map.get(&0), Some(&0));
    }

    #[test]
    #[should_panic(expected = "too many entries for collection magnitude")]
    fn with_magnitude_panics_before_allocating_when_exceeding_capacity() {
        let mut entries: Vec<(usize, ())> = (0..SmallCollection::MAX_CAPACITY).map(|i| (i, ())).collect();
        entries.push((1_000_000_000, ()));
        let _: SparseScalarLookupMap<usize, (), SmallCollection> = SparseScalarLookupMap::with_magnitude(entries);
    }
}

mod inline_dense_scalar_lookup_map {
    use frozen_collections_core::inline_maps::InlineDenseScalarLookupMap;

    #[test]
    #[should_panic(expected = "SZ must be greater than zero")]
    fn new_raw_panics_on_zero_sz() {
        let _map: InlineDenseScalarLookupMap<i32, i32, 0> = InlineDenseScalarLookupMap::new_raw([], 0, 0);
    }

    #[test]
    #[should_panic(expected = "min must not exceed max")]
    fn new_raw_panics_on_min_exceeding_max() {
        let _map: InlineDenseScalarLookupMap<i32, i32, 2> = InlineDenseScalarLookupMap::new_raw([(1, 10), (2, 20)], 3, 1);
    }

    #[test]
    #[should_panic(expected = "range size must equal number of entries")]
    fn new_raw_panics_on_mismatched_range_size() {
        let _map: InlineDenseScalarLookupMap<i32, i32, 2> = InlineDenseScalarLookupMap::new_raw([(1, 10), (2, 20)], 1, 5);
    }
}

mod inline_eytzinger_search_map {
    use frozen_collections_core::inline_maps::InlineEytzingerSearchMap;

    #[test]
    fn new_deduplicates_and_builds_eytzinger_layout() {
        let map: InlineEytzingerSearchMap<i32, i32, 3> = InlineEytzingerSearchMap::new(vec![(3, 30), (1, 10), (2, 20), (1, 11)]);
        assert_eq!(map.len(), 3);
        assert_eq!(map.get(&1), Some(&11));
        assert_eq!(map.get(&2), Some(&20));
        assert_eq!(map.get(&3), Some(&30));
        assert_eq!(map.get(&4), None);
    }

    #[test]
    #[should_panic(expected = "cannot convert to array: length mismatch")]
    fn new_panics_on_length_mismatch() {
        let _map: InlineEytzingerSearchMap<i32, i32, 3> = InlineEytzingerSearchMap::new(vec![(1, 10), (2, 20)]);
    }
}

mod inline_hash_map {
    use frozen_collections_core::hash_tables::{HashTableSlot, InlineHashTable};
    use frozen_collections_core::hashers::ScalarHasher;
    use frozen_collections_core::inline_maps::InlineHashMap;
    use frozen_collections_core::traits::SmallCollection;

    #[test]
    fn new_raw_and_lookup() {
        let table: InlineHashTable<(i32, &str), 2, 4, SmallCollection> = InlineHashTable::new_raw(
            [
                HashTableSlot::new(0, 0),
                HashTableSlot::new(0, 1),
                HashTableSlot::new(1, 2),
                HashTableSlot::new(0, 0),
            ],
            [(1, "one"), (2, "two")],
        );
        let map = InlineHashMap::new_raw(table, ScalarHasher);
        assert_eq!(map.len(), 2);
        assert_eq!(map.get(&1), Some(&"one"));
        assert_eq!(map.get(&2), Some(&"two"));
        assert_eq!(map.get(&3), None);
    }
}

mod inline_perfect_hash_map {
    use frozen_collections_core::hash_tables::InlinePerfectHashTable;
    use frozen_collections_core::hashers::BridgeHasher;
    use frozen_collections_core::inline_maps::InlinePerfectHashMap;

    #[test]
    fn can_be_created_at_runtime() {
        let map = InlinePerfectHashMap::<_, _, 1, 1, 0, _>::new_raw(
            InlinePerfectHashTable::new_raw([0], [], [(1, 2)]),
            <BridgeHasher>::default(),
        );
        assert_eq!(map.get(&1), Some(&2));
        assert_eq!(map.get(&2), None);
    }
}

mod inline_scan_map {
    use frozen_collections_core::inline_maps::InlineScanMap;

    #[test]
    fn new_deduplicates_and_builds_scan_map() {
        let map: InlineScanMap<i32, i32, 2> = InlineScanMap::new(vec![(1, 10), (2, 20), (1, 11)]);
        assert_eq!(map.len(), 2);
        assert_eq!(map.get(&1), Some(&11));
        assert_eq!(map.get(&2), Some(&20));
        assert_eq!(map.get(&3), None);
    }

    #[test]
    #[should_panic(expected = "cannot convert to array: length mismatch")]
    fn new_panics_on_length_mismatch() {
        let _map: InlineScanMap<i32, i32, 2> = InlineScanMap::new(vec![(1, 10)]);
    }
}

mod inline_sparse_scalar_lookup_map {
    use frozen_collections_core::inline_maps::InlineSparseScalarLookupMap;
    use frozen_collections_core::traits::SmallCollection;

    #[test]
    #[should_panic(expected = "lookup value exceeds number of entries")]
    fn new_raw_panics_on_lookup_value_exceeding_entries() {
        // Lookup value 3 exceeds SZ=2
        let _map: InlineSparseScalarLookupMap<i32, i32, 2, 3, SmallCollection> =
            InlineSparseScalarLookupMap::new_raw([(1, 10), (2, 20)], [1, 3, 0], 1, 3);
    }

    #[test]
    #[should_panic(expected = "lookup table must not contain more keys than there are entries")]
    fn new_raw_panics_on_repeated_lookup_values() {
        let _map: InlineSparseScalarLookupMap<i32, i32, 2, 3, SmallCollection> =
            InlineSparseScalarLookupMap::new_raw([(1, 10), (2, 20)], [1, 2, 2], 1, 3);
    }

    #[test]
    fn finds_keys_with_and_without_gaps() {
        let gaps: InlineSparseScalarLookupMap<usize, i32, 2, 3, SmallCollection> =
            InlineSparseScalarLookupMap::new_raw([(1, 10), (3, 30)], [1, 0, 2], 1, 3);
        let full: InlineSparseScalarLookupMap<usize, i32, 2, 2, SmallCollection> =
            InlineSparseScalarLookupMap::new_raw([(1, 10), (2, 20)], [1, 2], 1, 2);

        assert_eq!(
            [0, 1, 2, 3, 4, 5, usize::MAX].map(|key| gaps.get(&key).copied()),
            [None, Some(10), None, Some(30), None, None, None]
        );
        assert_eq!(
            [0, 1, 2, 3, 4, 5, usize::MAX].map(|key| full.get(&key).copied()),
            [None, Some(10), Some(20), None, None, None, None]
        );
    }

    #[test]
    #[should_panic(expected = "LTSZ must be greater than zero")]
    fn new_raw_panics_on_zero_ltsz() {
        let _map: InlineSparseScalarLookupMap<i32, i32, 0, 0, SmallCollection> = InlineSparseScalarLookupMap::new_raw([], [], 0, 0);
    }

    #[test]
    #[should_panic(expected = "min must not exceed max")]
    fn new_raw_panics_on_min_exceeding_max() {
        let _map: InlineSparseScalarLookupMap<i32, i32, 2, 3, SmallCollection> =
            InlineSparseScalarLookupMap::new_raw([(1, 10), (2, 20)], [1, 2, 0], 5, 1);
    }

    #[test]
    #[should_panic(expected = "range size must equal lookup table size")]
    fn new_raw_panics_on_mismatched_range_size() {
        let _map: InlineSparseScalarLookupMap<i32, i32, 2, 3, SmallCollection> =
            InlineSparseScalarLookupMap::new_raw([(1, 10), (2, 20)], [1, 2, 0], 1, 10);
    }
}

#[cfg(feature = "serde")]
mod fz_hash_map {
    use frozen_collections_core::fz_maps::FzHashMap;
    use serde::de::value::{Error as DeError, I32Deserializer, MapDeserializer};

    #[cfg(feature = "serde")]
    use serde::Deserialize;

    #[test]
    fn deserialize_errors() {
        let err = FzHashMap::<i32, i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a map with hashable keys");

        let err = FzHashMap::<i32, i32>::deserialize(MapDeserializer::<_, DeError>::new([(1_i32, "bad")].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

#[cfg(feature = "serde")]
mod fz_ordered_map {
    use frozen_collections_core::fz_maps::FzOrderedMap;
    use serde::de::value::{Error as DeError, I32Deserializer, MapDeserializer};

    #[cfg(feature = "serde")]
    use serde::Deserialize;

    #[test]
    fn deserialize_errors() {
        let err = FzOrderedMap::<i32, i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a map with ordered keys");

        let err = FzOrderedMap::<i32, i32>::deserialize(MapDeserializer::<_, DeError>::new([(1_i32, "bad")].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

#[cfg(feature = "serde")]
mod fz_scalar_map {
    use frozen_collections_core::fz_maps::FzScalarMap;

    #[cfg(feature = "serde")]
    use serde::Deserialize;

    #[test]
    fn deserialize_errors() {
        use serde::de::value::{Error as DeError, I32Deserializer, MapDeserializer};

        let err = FzScalarMap::<i32, i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a map with scalar keys");

        let err = FzScalarMap::<i32, i32>::deserialize(MapDeserializer::<_, DeError>::new([(1_i32, "bad")].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

mod fz_string_map {
    use frozen_collections_core::fz_maps::FzStringMap;

    #[cfg(feature = "compact_str")]
    use compact_str::CompactString;

    #[cfg(feature = "serde")]
    use serde::Deserialize;

    #[cfg(feature = "serde")]
    #[test]
    fn deserialize_errors_box_str() {
        use serde::de::value::{Error as DeError, I32Deserializer, MapDeserializer};

        let err = FzStringMap::<Box<str>, i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a map with string keys");

        let err = FzStringMap::<Box<str>, i32>::deserialize(MapDeserializer::<_, DeError>::new([("a", "bad")].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }

    #[cfg(all(feature = "serde", feature = "compact_str"))]
    #[test]
    fn deserialize_errors_compact_str() {
        use serde::de::value::{Error as DeError, I32Deserializer, MapDeserializer};

        let err = FzStringMap::<CompactString, i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a map with string keys");

        let err =
            FzStringMap::<CompactString, i32>::deserialize(MapDeserializer::<_, DeError>::new([("a", "bad")].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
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

#[test]
#[cfg_attr(miri, ignore = "slow, and smaller maps use the same code")]
fn unlikely_lookups_have_the_same_results() {
    use frozen_collections_core::fz_maps::{FzScalarMap, FzStringMap};

    // around the sizes from which on there are tags
    for len in [0, 1, 10, 1000, 40_000, 70_000] {
        for factor in [1, 2, 0x9E37_79B1] {
            let key = |i: u32| i.wrapping_mul(factor);
            let map = FzScalarMap::new((0..len).map(|i| (key(i), i)).collect());
            for i in 0..len * 2 + 2 {
                let expected = (i < len).then_some(i);
                assert_eq!(map.get(&key(i)), expected.as_ref());
                assert_eq!(map.get_unlikely(&key(i)), expected.as_ref());
                assert_eq!(map.contains_key(&key(i)), expected.is_some());
                assert_eq!(map.contains_key_unlikely(&key(i)), expected.is_some());
            }
        }

        // these all end up in different kinds of maps
        for prefix in ["", "1234567890", "12345678901234567890", "1234567890123456789012345678901234567890"] {
            let key = |i: u32| format!("{prefix}{i:06}");
            let map = FzStringMap::new((0..len).map(|i| (key(i), i)).collect());
            for i in 0..len * 2 + 2 {
                let expected = (i < len).then_some(i);
                assert_eq!(map.get(key(i)), expected.as_ref());
                assert_eq!(map.get_unlikely(key(i)), expected.as_ref());
                assert_eq!(map.contains_key(key(i)), expected.is_some());
                assert_eq!(map.contains_key_unlikely(key(i)), expected.is_some());
            }
        }
    }
}

#[test]
#[cfg_attr(miri, ignore = "slow, and other tests cover the same lookups")]
fn integers_with_gaps() {
    use frozen_collections_core::fz_maps::FzScalarMap;

    // The last ones have the same gaps, but only one of them is small enough for a lookup table.
    for (len, gap) in [
        (1_u32, 9),
        (100, 2),
        (100, 9),
        (100, 10),
        (5000, 9),
        (5000, 10),
        (200_000, 5),
        (220_000, 5),
    ] {
        let map = FzScalarMap::new((0..len).rev().map(|i| (1000 + i * gap, i)).collect());
        assert_eq!(map.len(), len as usize);
        for key in 0..2000 + len * gap {
            let expected = (key >= 1000 && (key - 1000) % gap == 0)
                .then(|| (key - 1000) / gap)
                .filter(|&i| i < len);
            assert_eq!(map.get(&key).copied(), expected, "{len} keys with gaps of {gap}");
        }
    }
}
