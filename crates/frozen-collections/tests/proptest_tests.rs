//! Property-based differential tests and regression tests for frozen collections.

use frozen_collections::{FzHashMap, FzHashSet, FzOrderedMap, FzOrderedSet, FzScalarMap, FzScalarSet, FzStringMap, FzStringSet, SetOps};
#[cfg(feature = "macros")]
use frozen_collections::{fz_hash_map, fz_ordered_map, fz_scalar_map, fz_scalar_set, fz_string_map};
use proptest::prelude::*;
use serde::de::{Deserialize, MapAccess, SeqAccess, Visitor};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

fn assert_size_hint_valid<I: Iterator>(mut iter: I) -> Vec<I::Item> {
    let mut collected = Vec::new();
    let mut hints = Vec::new();
    hints.push(iter.size_hint());
    while let Some(item) = iter.next() {
        collected.push(item);
        hints.push(iter.size_hint());
    }

    let total = collected.len();
    for (yielded, (low, high)) in hints.into_iter().enumerate() {
        let remaining = total - yielded;
        assert!(low <= remaining, "size_hint lower bound {low} exceeded remaining {remaining}");
        if let Some(hi) = high {
            assert!(remaining <= hi, "remaining {remaining} exceeded size_hint upper bound {hi}");
        }
    }

    collected
}

proptest! {
    #[test]
    fn prop_fz_hash_map_and_set(
        entries in prop::collection::vec((any::<i16>(), any::<i32>()), 0..40),
        probes in prop::collection::vec(any::<i16>(), 0..20),
    ) {
        let expected: HashMap<i16, i32> = entries.iter().copied().collect();
        let map = FzHashMap::new(entries.clone());

        prop_assert_eq!(map.len(), expected.len());
        for (k, v) in &expected {
            prop_assert_eq!(map.get(k), Some(v));
        }
        for k in &probes {
            prop_assert_eq!(map.get(k), expected.get(k));
        }

        let json = serde_json::to_string(&map).unwrap();
        let roundtrip: FzHashMap<i16, i32> = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(map, roundtrip);

        let set_entries: Vec<i16> = entries.iter().map(|(k, _)| *k).collect();
        let expected_set: HashSet<i16> = set_entries.iter().copied().collect();
        let set = FzHashSet::new(set_entries);
        prop_assert_eq!(set.len(), expected_set.len());
        for k in &probes {
            prop_assert_eq!(set.contains(k), expected_set.contains(k));
        }

        let set_json = serde_json::to_string(&set).unwrap();
        let set_rt: FzHashSet<i16> = serde_json::from_str(&set_json).unwrap();
        prop_assert_eq!(set, set_rt);
    }

    #[test]
    fn prop_fz_ordered_map_and_set(
        entries in prop::collection::vec((any::<i32>(), any::<i32>()), 0..40),
        probes in prop::collection::vec(any::<i32>(), 0..20),
    ) {
        let expected: BTreeMap<i32, i32> = entries.iter().copied().collect();
        let map = FzOrderedMap::new(entries.clone());

        prop_assert_eq!(map.len(), expected.len());
        for (k, v) in &expected {
            prop_assert_eq!(map.get(k), Some(v));
        }
        for k in &probes {
            prop_assert_eq!(map.get(k), expected.get(k));
        }

        let json = serde_json::to_string(&map).unwrap();
        let roundtrip: FzOrderedMap<i32, i32> = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(map, roundtrip);

        let set_entries: Vec<i32> = entries.iter().map(|(k, _)| *k).collect();
        let expected_set: BTreeSet<i32> = set_entries.iter().copied().collect();
        let set = FzOrderedSet::new(set_entries);
        prop_assert_eq!(set.len(), expected_set.len());
        for k in &probes {
            prop_assert_eq!(set.contains(k), expected_set.contains(k));
        }
    }

    #[test]
    fn prop_fz_scalar_map_and_set(
        entries in prop::collection::vec((any::<i8>(), any::<i32>()), 0..40),
        probes in prop::collection::vec(any::<i8>(), 0..20),
    ) {
        let expected: BTreeMap<i8, i32> = entries.iter().copied().collect();
        let map = FzScalarMap::new(entries.clone());

        prop_assert_eq!(map.len(), expected.len());
        for (k, v) in &expected {
            prop_assert_eq!(map.get(k), Some(v));
        }
        for k in &probes {
            prop_assert_eq!(map.get(k), expected.get(k));
        }

        let json = serde_json::to_string(&map).unwrap();
        let roundtrip: FzScalarMap<i8, i32> = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(map, roundtrip);

        let set_entries: Vec<i8> = entries.iter().map(|(k, _)| *k).collect();
        let expected_set: BTreeSet<i8> = set_entries.iter().copied().collect();
        let set = FzScalarSet::new(set_entries);
        prop_assert_eq!(set.len(), expected_set.len());
        for k in &probes {
            prop_assert_eq!(set.contains(k), expected_set.contains(k));
        }
    }

    #[test]
    fn prop_fz_string_map_and_set_utf8_and_serde(
        entries in prop::collection::vec((".{0,16}", any::<i32>()), 0..30),
        probes in prop::collection::vec(".{0,16}", 0..15),
    ) {
        let expected: HashMap<Box<str>, i32> = entries
            .iter()
            .map(|(k, v)| (Box::from(k.as_str()), *v))
            .collect();
        let map = FzStringMap::new(entries.clone());

        prop_assert_eq!(map.len(), expected.len());
        for (k, v) in &expected {
            prop_assert_eq!(map.get(k.as_ref()), Some(v));
        }
        for k in &probes {
            prop_assert_eq!(map.get(k.as_str()), expected.get(k.as_str()));
        }

        // Round-trip through both from_str and from_reader (exercises escaped & non-borrowed strings).
        let json = serde_json::to_string(&map).unwrap();
        let from_str_map: FzStringMap<Box<str>, i32> = serde_json::from_str(&json).unwrap();
        let from_reader_map: FzStringMap<Box<str>, i32> = serde_json::from_reader(json.as_bytes()).unwrap();
        prop_assert_eq!(&map, &from_str_map);
        prop_assert_eq!(&map, &from_reader_map);

        let set_entries: Vec<String> = entries.iter().map(|(k, _)| k.clone()).collect();
        let expected_set: HashSet<Box<str>> = set_entries.iter().map(|k| Box::from(k.as_str())).collect();
        let set = FzStringSet::new(set_entries);
        prop_assert_eq!(set.len(), expected_set.len());
        for k in &probes {
            prop_assert_eq!(set.contains(k.as_str()), expected_set.contains(k.as_str()));
        }

        let set_json = serde_json::to_string(&set).unwrap();
        let from_reader_set: FzStringSet<Box<str>> = serde_json::from_reader(set_json.as_bytes()).unwrap();
        prop_assert_eq!(set, from_reader_set);
    }

    #[test]
    fn prop_set_iterators_size_hint(
        a in prop::collection::vec(0_i32..20, 0..25),
        b in prop::collection::vec(0_i32..20, 0..25),
    ) {
        let s1 = FzHashSet::new(a.clone());
        let s2 = FzHashSet::new(b.clone());
        let r1: HashSet<i32> = a.into_iter().collect();
        let r2: HashSet<i32> = b.into_iter().collect();

        let union: HashSet<i32> = assert_size_hint_valid(s1.union(&s2)).into_iter().copied().collect();
        let expected_union: HashSet<i32> = r1.union(&r2).copied().collect();
        prop_assert_eq!(union, expected_union);

        let inter: HashSet<i32> = assert_size_hint_valid(s1.intersection(&s2)).into_iter().copied().collect();
        let expected_inter: HashSet<i32> = r1.intersection(&r2).copied().collect();
        prop_assert_eq!(inter, expected_inter);

        let diff: HashSet<i32> = assert_size_hint_valid(s1.difference(&s2)).into_iter().copied().collect();
        let expected_diff: HashSet<i32> = r1.difference(&r2).copied().collect();
        prop_assert_eq!(diff, expected_diff);

        let sym: HashSet<i32> = assert_size_hint_valid(s1.symmetric_difference(&s2)).into_iter().copied().collect();
        let expected_sym: HashSet<i32> = r1.symmetric_difference(&r2).copied().collect();
        prop_assert_eq!(sym, expected_sym);
    }
}

#[test]
fn escaped_json_strings_roundtrip() {
    let json_map = r#"{"a\"b": 1, "line1\nline2": 2, "tab\there": 3}"#;
    let map: FzStringMap<Box<str>, i32> = serde_json::from_str(json_map).unwrap();
    assert_eq!(map.get("a\"b"), Some(&1));
    assert_eq!(map.get("line1\nline2"), Some(&2));
    assert_eq!(map.get("tab\there"), Some(&3));

    let map_from_reader: FzStringMap<Box<str>, i32> = serde_json::from_reader(json_map.as_bytes()).unwrap();
    assert_eq!(map, map_from_reader);

    let json_set = r#"["a\"b", "line1\nline2", "tab\there"]"#;
    let set: FzStringSet<Box<str>> = serde_json::from_str(json_set).unwrap();
    assert!(set.contains("a\"b"));
    assert!(set.contains("line1\nline2"));
    assert!(set.contains("tab\there"));

    let set_from_reader: FzStringSet<Box<str>> = serde_json::from_reader(json_set.as_bytes()).unwrap();
    assert_eq!(set, set_from_reader);
}

#[cfg(feature = "macros")]
#[test]
fn duplicate_non_literal_macro_keys_do_not_panic() {
    let k1 = 10_i32;
    let k2 = 10_i32;
    let k3 = 20_i32;

    let hm = fz_hash_map!({ k1: "first", k2: "second", k3: "third" });
    assert_eq!(hm.len(), 2);
    assert_eq!(hm.get(&10), Some(&"second"));

    let om = fz_ordered_map!({ k1: "first", k2: "second", k3: "third" });
    assert_eq!(om.len(), 2);
    assert_eq!(om.get(&10), Some(&"second"));

    let sm = fz_scalar_map!({ k1: "first", k2: "second", k3: "third" });
    assert_eq!(sm.len(), 2);
    assert_eq!(sm.get(&10), Some(&"second"));

    let s1 = "dup";
    let s2 = "dup";
    let s3 = "other";
    let strm = fz_string_map!({ s1: 1, s2: 2, s3: 3 });
    assert_eq!(strm.len(), 2);
    assert_eq!(strm.get("dup"), Some(&2));
}

#[cfg(feature = "macros")]
#[test]
fn negative_scalar_literals_compile_as_static() {
    fz_scalar_map!(static DENSE_NEG: DenseNeg<i8, &'static str>, {
        -128_i8: "min",
        -127_i8: "min_plus_1",
        -126_i8: "min_plus_2",
        -125_i8: "min_plus_3",
        -124_i8: "min_plus_4",
    });

    assert_eq!(DENSE_NEG.get(&-128_i8), Some(&"min"));
    assert_eq!(DENSE_NEG.get(&-124_i8), Some(&"min_plus_4"));
    assert_eq!(DENSE_NEG.get(&0_i8), None);

    fz_scalar_set!(static SPARSE_NEG: SparseNeg<i32>, {
        -10_i32,
        -8_i32,
        -5_i32,
        -2_i32,
        0_i32,
    });

    assert!(SPARSE_NEG.contains(&-10_i32));
    assert!(SPARSE_NEG.contains(&0_i32));
    assert!(!SPARSE_NEG.contains(&-9_i32));
}

#[test]
fn deserialize_handles_untrusted_huge_size_hint() {
    struct HugeHintMapDeserializer;

    impl<'de> serde::Deserializer<'de> for HugeHintMapDeserializer {
        type Error = serde::de::value::Error;

        fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            self.deserialize_map(visitor)
        }

        fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            struct EmptyHugeMap;
            impl<'de> MapAccess<'de> for EmptyHugeMap {
                type Error = serde::de::value::Error;

                fn next_key_seed<K: serde::de::DeserializeSeed<'de>>(&mut self, _seed: K) -> Result<Option<K::Value>, Self::Error> {
                    Ok(None)
                }

                fn next_value_seed<V: serde::de::DeserializeSeed<'de>>(&mut self, _seed: V) -> Result<V::Value, Self::Error> {
                    unreachable!()
                }

                fn size_hint(&self) -> Option<usize> {
                    Some(usize::MAX)
                }
            }

            visitor.visit_map(EmptyHugeMap)
        }

        fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            struct EmptyHugeSeq;
            impl<'de> SeqAccess<'de> for EmptyHugeSeq {
                type Error = serde::de::value::Error;

                fn next_element_seed<T: serde::de::DeserializeSeed<'de>>(&mut self, _seed: T) -> Result<Option<T::Value>, Self::Error> {
                    Ok(None)
                }

                fn size_hint(&self) -> Option<usize> {
                    Some(usize::MAX)
                }
            }

            visitor.visit_seq(EmptyHugeSeq)
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
            bytes byte_buf option unit unit_struct newtype_struct tuple
            tuple_struct struct enum identifier ignored_any
        }
    }

    let hm = FzHashMap::<i32, i32>::deserialize(HugeHintMapDeserializer).unwrap();
    assert!(hm.is_empty());
    let om = FzOrderedMap::<i32, i32>::deserialize(HugeHintMapDeserializer).unwrap();
    assert!(om.is_empty());
    let sm = FzScalarMap::<i32, i32>::deserialize(HugeHintMapDeserializer).unwrap();
    assert!(sm.is_empty());
    let str_map = FzStringMap::<Box<str>, i32>::deserialize(HugeHintMapDeserializer).unwrap();
    assert!(str_map.is_empty());

    let hs = FzHashSet::<i32>::deserialize(HugeHintMapDeserializer).unwrap();
    assert!(hs.is_empty());
    let os = FzOrderedSet::<i32>::deserialize(HugeHintMapDeserializer).unwrap();
    assert!(os.is_empty());
    let ss = FzScalarSet::<i32>::deserialize(HugeHintMapDeserializer).unwrap();
    assert!(ss.is_empty());
    let str_set = FzStringSet::<Box<str>>::deserialize(HugeHintMapDeserializer).unwrap();
    assert!(str_set.is_empty());
}
