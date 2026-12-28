//! Tests for sets.

mod iterators {
    use frozen_collections_core::fz_sets::FzHashSet;
    use frozen_collections_core::traits::SetOps;

    #[test]
    fn test_union_deduplicates_when_s1_longer_than_s2() {
        let s1 = FzHashSet::new(vec![1_i32, 2, 3]);
        let s2 = FzHashSet::new(vec![2_i32, 4]);
        let mut items: Vec<i32> = s1.union(&s2).copied().collect();
        items.sort_unstable();
        assert_eq!(items, vec![1, 2, 3, 4]);
    }
}

mod inline_eytzinger_search_set {
    use frozen_collections_core::inline_maps::InlineEytzingerSearchMap;
    use frozen_collections_core::inline_sets::InlineEytzingerSearchSet;

    #[test]
    fn get_and_contains_present_and_absent() {
        let set = InlineEytzingerSearchSet::new(InlineEytzingerSearchMap::<i32, (), 3>::new(vec![(1, ()), (2, ()), (3, ())]));
        assert_eq!(set.get(&2), Some(&2));
        assert_eq!(set.get(&99), None);
        assert!(set.contains(&1));
        assert!(!set.contains(&99));
    }
}

mod inline_hash_set {
    use frozen_collections_core::hash_tables::{HashTableSlot, InlineHashTable};
    use frozen_collections_core::hashers::ScalarHasher;
    use frozen_collections_core::inline_maps::InlineHashMap;
    use frozen_collections_core::inline_sets::InlineHashSet;
    use frozen_collections_core::traits::SmallCollection;

    #[test]
    fn new_and_contains() {
        let table: InlineHashTable<(i32, ()), 2, 4, SmallCollection> = InlineHashTable::new_raw(
            [
                HashTableSlot::new(0, 0),
                HashTableSlot::new(0, 1),
                HashTableSlot::new(1, 2),
                HashTableSlot::new(0, 0),
            ],
            [(1, ()), (2, ())],
        );
        let set = InlineHashSet::new(InlineHashMap::new_raw(table, ScalarHasher));
        assert_eq!(set.len(), 2);
        assert!(set.contains(&1));
        assert!(set.contains(&2));
        assert!(!set.contains(&3));
    }
}

mod inline_perfect_hash_set {
    use frozen_collections_core::hash_tables::InlinePerfectHashTable;
    use frozen_collections_core::hashers::BridgeHasher;
    use frozen_collections_core::inline_maps::InlinePerfectHashMap;
    use frozen_collections_core::inline_sets::InlinePerfectHashSet;

    #[test]
    fn can_be_created_at_runtime() {
        let map = InlinePerfectHashMap::<_, _, 1, 1, 0, _>::new_raw(
            InlinePerfectHashTable::new_raw([0], [], [(1, ())]),
            <BridgeHasher>::default(),
        );
        let set = InlinePerfectHashSet::new(map);
        assert!(set.contains(&1));
        assert!(!set.contains(&2));
    }
}

mod inline_sparse_scalar_lookup_set {
    use core::fmt::Debug;
    use frozen_collections_core::inline_sets::InlineSparseScalarLookupSet;
    use frozen_collections_core::traits::Scalar;

    #[test]
    #[should_panic(expected = "WORDS must be greater than zero")]
    fn new_raw_panics_on_zero_words() {
        let _ = InlineSparseScalarLookupSet::<usize, 0, 0>::new_raw([], [], 0, 0);
    }

    #[test]
    #[should_panic(expected = "min must not exceed max")]
    fn new_raw_panics_on_min_gt_max() {
        let _ = InlineSparseScalarLookupSet::<usize, 0, 1>::new_raw([], [0], 5, 4);
    }

    #[test]
    #[should_panic(expected = "range size must match bitset word count")]
    fn new_raw_panics_on_word_count_mismatch() {
        let _ = InlineSparseScalarLookupSet::<usize, 1, 2>::new_raw([(1, ())], [1, 0], 1, 10);
    }

    #[test]
    fn get_and_contains_across_words() {
        let set = InlineSparseScalarLookupSet::<usize, 2, 2>::new_raw([(10, ()), (80, ())], [1, 1 << (70 - 64)], 10, 80);
        assert!(set.contains(&10));
        assert!(set.contains(&80));
        assert!(!set.contains(&9));
        assert!(!set.contains(&50));
        assert!(!set.contains(&81));
        assert_eq!(set.get(&10), Some(&10));
        assert_eq!(set.get(&80), Some(&80));
        assert_eq!(set.get(&50), None);

        let full_word = InlineSparseScalarLookupSet::<usize, 2, 1>::new_raw([(0, ()), (63, ())], [1 | (1 << 63)], 0, 63);
        assert!(full_word.contains(&0));
        assert!(full_word.contains(&63));
        assert!(!full_word.contains(&64));
    }

    /// A scalar ordered by rank first, so its `Ord` order differs from its index order.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct Ranked {
        rank: u8,
        index: usize,
    }

    impl Scalar for Ranked {
        fn index(&self) -> usize {
            self.index
        }
    }

    const RANKED: [Ranked; 4] = [
        Ranked { rank: 0, index: 0 },
        Ranked { rank: 1, index: 3 },
        Ranked { rank: 2, index: 1 },
        Ranked { rank: 3, index: 6 },
    ];

    #[test]
    fn get_finds_values_whose_order_differs_from_their_index() {
        let set = InlineSparseScalarLookupSet::<_, 4, 1>::new_raw(RANKED.map(|x| (x, ())), [0b100_1011], 0, 6);
        for value in RANKED {
            assert!(set.contains(&value));
            assert_eq!(set.get(&value), Some(&value));
        }

        let missing = Ranked { rank: 4, index: 2 };
        assert!(!set.contains(&missing));
        assert_eq!(set.get(&missing), None);
    }
}

mod fz_hash_set {
    use frozen_collections_core::fz_sets::FzHashSet;
    use frozen_collections_core::traits::SetExtras;

    #[cfg(feature = "serde")]
    use serde::Deserialize;

    #[test]
    fn get_returns_present_and_absent() {
        let set = FzHashSet::new(vec![1_i32, 2, 3]);
        assert_eq!(set.get(&2), Some(&2));
        assert_eq!(set.get(&99), None);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn deserialize_errors() {
        use serde::de::value::{Error as DeError, I32Deserializer, SeqDeserializer};

        let err = FzHashSet::<i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a set with hashable values");

        let err = FzHashSet::<i32>::deserialize(SeqDeserializer::<_, DeError>::new(["bad"].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

mod fz_ordered_set {
    use frozen_collections_core::fz_sets::FzOrderedSet;

    #[cfg(feature = "serde")]
    use serde::Deserialize;

    #[test]
    fn get_returns_present_and_absent() {
        let set = FzOrderedSet::new(vec![1_i32, 2, 3]);
        assert_eq!(set.get(&2), Some(&2));
        assert_eq!(set.get(&99), None);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn deserialize_errors() {
        use serde::de::value::{Error as DeError, I32Deserializer, SeqDeserializer};

        let err = FzOrderedSet::<i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a set with ordered values");

        let err = FzOrderedSet::<i32>::deserialize(SeqDeserializer::<_, DeError>::new(["bad"].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

mod fz_scalar_set {
    use equivalent::Comparable;
    use frozen_collections_core::fz_sets::FzScalarSet;
    use frozen_collections_core::traits::{Scalar, SetExtras};

    #[cfg(feature = "serde")]
    use serde::Deserialize;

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
        use serde::de::value::{Error as DeError, I32Deserializer, SeqDeserializer};

        let err = FzScalarSet::<i32>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a set with scalar values");

        let err = FzScalarSet::<i32>::deserialize(SeqDeserializer::<_, DeError>::new(["bad"].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

mod fz_string_set {
    use frozen_collections_core::fz_sets::FzStringSet;
    use frozen_collections_core::traits::SetExtras;

    #[cfg(feature = "compact_str")]
    use compact_str::CompactString;

    #[cfg(feature = "serde")]
    use serde::Deserialize;

    #[test]
    fn get_and_set_extras_get() {
        let set = FzStringSet::new(vec!["alpha", "beta"]);
        assert_eq!(set.get("alpha").map(AsRef::as_ref), Some("alpha"));
        assert_eq!(set.get("gamma"), None);

        assert_eq!(SetExtras::get(&set, &"beta").map(AsRef::as_ref), Some("beta"));
        assert_eq!(SetExtras::get(&set, &"gamma"), None);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn deserialize_errors_box_str() {
        use serde::de::value::{Error as DeError, I32Deserializer, SeqDeserializer};

        let err = FzStringSet::<Box<str>>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a set with string values");

        let err = FzStringSet::<Box<str>>::deserialize(SeqDeserializer::<_, DeError>::new([1_i32].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }

    #[cfg(all(feature = "serde", feature = "compact_str"))]
    #[test]
    fn deserialize_errors_compact_str() {
        use serde::de::value::{Error as DeError, I32Deserializer, SeqDeserializer};

        let err = FzStringSet::<CompactString>::deserialize(I32Deserializer::<DeError>::new(0)).unwrap_err();
        assert_eq!(format!("{err}"), "invalid type: integer `0`, expected a set with string values");

        let err = FzStringSet::<CompactString>::deserialize(SeqDeserializer::<_, DeError>::new([1_i32].into_iter())).unwrap_err();
        assert!(format!("{err}").contains("invalid type"));
    }
}

#[test]
#[cfg_attr(miri, ignore = "slow, and smaller sets use the same code")]
fn unlikely_lookups_have_the_same_results() {
    use frozen_collections_core::fz_sets::{FzScalarSet, FzStringSet};

    // around the sizes from which on there are tags
    for len in [0, 1, 10, 1000, 40_000, 70_000] {
        for factor in [1, 2, 0x9E37_79B1] {
            let value = |i: u32| i.wrapping_mul(factor);
            let set = FzScalarSet::new((0..len).map(value).collect());
            for i in 0..len * 2 + 2 {
                assert_eq!(set.contains(&value(i)), i < len);
                assert_eq!(set.contains_unlikely(&value(i)), i < len);
            }
        }

        // these all end up in different kinds of sets
        for prefix in ["", "1234567890", "12345678901234567890", "1234567890123456789012345678901234567890"] {
            let value = |i: u32| format!("{prefix}{i:06}");
            let set = FzStringSet::new((0..len).map(value).collect());
            for i in 0..len * 2 + 2 {
                assert_eq!(set.contains(value(i)), i < len);
                assert_eq!(set.contains_unlikely(value(i)), i < len);
            }
        }
    }
}
