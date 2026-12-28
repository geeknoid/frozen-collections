//! Source generation tests

#![expect(clippy::unreadable_literal, reason = "the generated code has long literals")]

use frozen_collections::{Map, Set};

include!(concat!(env!("OUT_DIR"), "/data.rs"));
include!("../includes/make_collections.rs");

// this test validates that the build script has generated the collections
#[test]
fn check_collections_exist() {
    assert_eq!(SMALL_STATIC_ORDERED_SET.len(), 2);
    let _: &A1 = &SMALL_STATIC_ORDERED_SET;
    assert!(SMALL_STATIC_ORDERED_SET.contains(&"Red"));

    assert_eq!(MEDIUM_STATIC_ORDERED_SET.len(), 9);
    let _: &A2 = &MEDIUM_STATIC_ORDERED_SET;
    assert!(MEDIUM_STATIC_ORDERED_SET.contains(&"Red"));

    assert_eq!(LARGE_STATIC_ORDERED_SET.len(), 72);
    let _: &A3 = &LARGE_STATIC_ORDERED_SET;
    assert!(LARGE_STATIC_ORDERED_SET.contains(&"1Red"));

    assert_eq!(SMALL_STATIC_HASH_SET.len(), 2);
    assert!(SMALL_STATIC_HASH_SET.contains(&"Red"));

    assert_eq!(MEDIUM_STATIC_HASH_SET.len(), 9);
    assert!(MEDIUM_STATIC_HASH_SET.contains(&"Red"));

    assert_eq!(STATIC_SCALAR_MAP.len(), 5);
    assert_eq!(STATIC_SCALAR_MAP.get(&10), Some(&"Ten"));
    assert_eq!(STATIC_SCALAR_MAP.get(&14), Some(&"Fourteen"));
    assert_eq!(STATIC_SCALAR_MAP.get(&99), None);

    assert_eq!(STATIC_STRING_MAP.len(), 5);
    assert_eq!(STATIC_STRING_MAP.get("Red"), Some(&1));
    assert_eq!(STATIC_STRING_MAP.get("Cyan"), Some(&5));
    assert_eq!(STATIC_STRING_MAP.get("Missing"), None);
}

// this test validates that hash codes computed by the build script match those computed at runtime
#[test]
fn check_generated_hash_maps() {
    fn type_name<T>(_: &T) -> &'static str {
        core::any::type_name::<T>()
    }

    assert!(!type_name(&REGULAR_STATIC_HASH_MAP).contains("InlinePerfectHashMap"));
    assert_eq!(REGULAR_STATIC_HASH_MAP.len(), 40);
    for i in 0..40 {
        assert_eq!(REGULAR_STATIC_HASH_MAP.get(&hash_key(i)), Some(&i));
        assert_eq!(REGULAR_STATIC_HASH_MAP.get(&(hash_key(i) + 1)), None);
    }

    assert!(type_name(&PERFECT_STATIC_HASH_MAP).contains("InlinePerfectHashMap"));
    assert_eq!(PERFECT_STATIC_HASH_MAP.len(), 400);
    for i in 0..400 {
        assert_eq!(PERFECT_STATIC_HASH_MAP.get(&hash_key(i)), Some(&i));
        assert_eq!(PERFECT_STATIC_HASH_MAP.get(&(hash_key(i) + 1)), None);
    }
}

/// Checks that a map and a set find all of their keys, no matter how these are written, but nothing else.
fn check_case_insensitive<M, S>(name: &str, map: &M, set: &S, hasher: &str)
where
    M: Map<&'static str, u32, str> + Clone,
    S: Set<&'static str, str>,
{
    let keys = case_insensitive_keys()
        .into_iter()
        .find(|x| x.0 == name)
        .expect("the name exists")
        .1;
    assert_eq!(map.len(), keys.len(), "{name}");
    assert_eq!(set.len(), keys.len(), "{name}");

    let type_name = core::any::type_name::<M>();
    assert!(type_name.contains(hasher), "{name} is a {type_name}");

    let index_of = |query: &str| keys.iter().position(|key| key.eq_ignore_ascii_case(query));
    for (key, i) in keys.iter().zip(0..) {
        let swapped: String = key
            .chars()
            .map(|c| {
                if c.is_ascii_uppercase() {
                    c.to_ascii_lowercase()
                } else {
                    c.to_ascii_uppercase()
                }
            })
            .collect();
        for query in [key.clone(), key.to_ascii_uppercase(), key.to_ascii_lowercase(), swapped] {
            assert_eq!(map.get(&query), Some(&i), "{name}: {query}");
            assert!(set.contains(&query), "{name}: {query}");

            // these have the original case
            assert_eq!(map.get_key_value(&query), Some((&key.as_str(), &i)), "{name}: {query}");
            assert_eq!(set.get(&query), Some(&key.as_str()), "{name}: {query}");

            // changes which look like a change of case, but aren't
            let mut variants = vec![format!("{query}a"), format!("a{query}"), query.to_uppercase()];
            for at in 0..query.len() {
                for bit in [0x20, 0x80, 0x01] {
                    let mut bytes = query.clone().into_bytes();
                    bytes[at] ^= bit;
                    variants.extend(String::from_utf8(bytes));
                }
            }
            for variant in variants {
                let expected = index_of(&variant).map(|i| u32::try_from(i).expect("there are few keys"));
                assert_eq!(map.get(&variant).copied(), expected, "{name}: {variant}");
                assert_eq!(set.contains(&variant), expected.is_some(), "{name}: {variant}");
            }
        }
    }
}

#[test]
fn check_case_insensitive_collections() {
    macro_rules! check {
        ($($name:literal, $map:ident, $set:ident, $hasher:literal;)+) => {
            $(check_case_insensitive($name, &$map, &$set, $hasher);)+
        };
    }

    check! {
        "CASE_INSENSITIVE_ONE", CASE_INSENSITIVE_ONE_MAP, CASE_INSENSITIVE_ONE_SET, "";
        "CASE_INSENSITIVE_THREE", CASE_INSENSITIVE_THREE_MAP, CASE_INSENSITIVE_THREE_SET, "";
        "CASE_INSENSITIVE_LENGTHS", CASE_INSENSITIVE_LENGTHS_MAP, CASE_INSENSITIVE_LENGTHS_SET, "LengthHasher";
        "CASE_INSENSITIVE_BYTES", CASE_INSENSITIVE_BYTES_MAP, CASE_INSENSITIVE_BYTES_SET, "BytesHasher";
        "CASE_INSENSITIVE_LEFT", CASE_INSENSITIVE_LEFT_MAP, CASE_INSENSITIVE_LEFT_SET, "InlineLeftRangeHasher";
        "CASE_INSENSITIVE_RIGHT", CASE_INSENSITIVE_RIGHT_MAP, CASE_INSENSITIVE_RIGHT_SET, "InlineRightRangeHasher";
        "CASE_INSENSITIVE_POSITIONS", CASE_INSENSITIVE_POSITIONS_MAP, CASE_INSENSITIVE_POSITIONS_SET, "InlineBytePositionsHasher";
        "CASE_INSENSITIVE_PERFECT", CASE_INSENSITIVE_PERFECT_MAP, CASE_INSENSITIVE_PERFECT_SET, "InlinePerfectHashMap";
        "CASE_INSENSITIVE_ALIKE", CASE_INSENSITIVE_ALIKE_MAP, CASE_INSENSITIVE_ALIKE_SET, "BytesHasher";
    }
}

// this test runs the same code as the build script to register code coverage
#[test]
fn invoke_emitter() {
    for coll in &make_static_collections() {
        assert!(!coll.is_empty());
    }
}
