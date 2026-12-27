//! Source generation tests

#![expect(clippy::unreadable_literal, reason = "the generated code has long literals")]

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

// this test runs the same code as the build script to register code coverage
#[test]
fn invoke_emitter() {
    for coll in &make_static_collections() {
        assert!(!coll.is_empty());
    }
}
