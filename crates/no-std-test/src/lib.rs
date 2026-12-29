//! Compile-time verification that frozen-collections-core works without std.
//!
//! This crate's lib target is compiled as `#![no_std]`. If any `std`-only
//! code leaks into the non-std build, this crate will fail to compile.
//! The integration tests exercise the API from a std test harness.

#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec;
use frozen_collections::{
    FzCaseInsensitiveAsciiStringMap, FzCaseInsensitiveAsciiStringSet, FzHashMap, FzHashSet, FzOrderedMap, FzOrderedSet, FzScalarMap,
    FzScalarSet, FzStringMap, FzStringSet, fz_case_insensitive_ascii_string_map, fz_case_insensitive_ascii_string_set, fz_hash_map,
    fz_hash_set, fz_ordered_map, fz_ordered_set, fz_scalar_map, fz_scalar_set, fz_string_map, fz_string_set,
};

// === Runtime-constructed collections ===

/// Creates a [`FzHashMap`] with sample data.
#[must_use]
pub fn make_hash_map() -> FzHashMap<i64, &'static str> {
    FzHashMap::new(
        // #[gamma::skip(collection.reverse_vec, tag = "equivalent", reason = "all keys are distinct so input order does not change the resulting map")]
        vec![(1, "one"), (2, "two"), (3, "three")],
    )
}

/// Creates a [`FzOrderedMap`] with sample data.
#[must_use]
pub fn make_ordered_map() -> FzOrderedMap<i64, &'static str> {
    FzOrderedMap::new(
        // #[gamma::skip(collection.reverse_vec, tag = "equivalent", reason = "all keys are distinct so input order does not change the resulting map")]
        vec![(1, "one"), (2, "two"), (3, "three")],
    )
}

/// Creates a [`FzScalarMap`] with sample data.
#[must_use]
pub fn make_scalar_map() -> FzScalarMap<i32, &'static str> {
    FzScalarMap::new(
        // #[gamma::skip(collection.reverse_vec, tag = "equivalent", reason = "all keys are distinct so input order does not change the resulting map")]
        vec![(1, "one"), (2, "two"), (3, "three")],
    )
}

/// Creates a [`FzStringMap`] with sample data.
#[must_use]
pub fn make_string_map() -> FzStringMap<alloc::boxed::Box<str>, i32> {
    FzStringMap::new(
        // #[gamma::skip(collection.reverse_vec, tag = "equivalent", reason = "all keys are distinct so input order does not change the resulting map")]
        vec![(String::from("one"), 1), (String::from("two"), 2), (String::from("three"), 3)],
    )
}

/// Creates a [`FzCaseInsensitiveAsciiStringMap`] with sample data.
#[must_use]
pub fn make_case_insensitive_map() -> FzCaseInsensitiveAsciiStringMap<alloc::boxed::Box<str>, i32> {
    // #[gamma::skip(collection.reverse_array, tag = "equivalent", reason = "all keys are distinct so input order does not change the resulting map")]
    FzCaseInsensitiveAsciiStringMap::from([("One", 1), ("TWO", 2), ("three", 3)])
}

/// Creates a [`FzCaseInsensitiveAsciiStringSet`] with sample data.
#[must_use]
pub fn make_case_insensitive_set() -> FzCaseInsensitiveAsciiStringSet<alloc::boxed::Box<str>> {
    // #[gamma::skip(collection.reverse_array, tag = "equivalent", reason = "all values are distinct so input order does not change the resulting set")]
    FzCaseInsensitiveAsciiStringSet::from(["One", "TWO", "three"])
}

/// Creates a [`FzHashSet`] with sample data.
#[must_use]
pub fn make_hash_set() -> FzHashSet<i64> {
    FzHashSet::new(
        // #[gamma::skip(collection.reverse_vec, tag = "equivalent", reason = "all values are distinct so input order does not change the resulting set")]
        vec![1, 2, 3],
    )
}

/// Creates a [`FzOrderedSet`] with sample data.
#[must_use]
pub fn make_ordered_set() -> FzOrderedSet<i64> {
    FzOrderedSet::new(
        // #[gamma::skip(collection.reverse_vec, tag = "equivalent", reason = "all values are distinct so input order does not change the resulting set")]
        vec![1, 2, 3],
    )
}

/// Creates a [`FzScalarSet`] with sample data.
#[must_use]
pub fn make_scalar_set() -> FzScalarSet<i32> {
    FzScalarSet::new(
        // #[gamma::skip(collection.reverse_vec, tag = "equivalent", reason = "all values are distinct so input order does not change the resulting set")]
        vec![1, 2, 3],
    )
}

/// Creates a [`FzStringSet`] with sample data.
#[must_use]
pub fn make_string_set() -> FzStringSet<alloc::boxed::Box<str>> {
    FzStringSet::new(
        // #[gamma::skip(collection.reverse_vec, tag = "equivalent", reason = "all values are distinct so input order does not change the resulting set")]
        vec![String::from("one"), String::from("two"), String::from("three")],
    )
}

// === Macro-constructed collections ===

/// Exercises [`fz_hash_map!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed map doesn't contain the expected entry.
#[must_use]
pub fn macro_hash_map() -> usize {
    let m = fz_hash_map!({
        1_i64: "one",
        2_i64: "two",
        3_i64: "three",
    });

    assert_eq!(m.get(&1), Some(&"one"));
    m.len()
}

/// Exercises [`fz_ordered_map!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed map doesn't contain the expected entry.
#[must_use]
pub fn macro_ordered_map() -> usize {
    let m = fz_ordered_map!({
        1_i64: "one",
        2_i64: "two",
        3_i64: "three",
    });

    assert_eq!(m.get(&1), Some(&"one"));
    m.len()
}

/// Exercises [`fz_scalar_map!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed map doesn't contain the expected entry.
#[must_use]
pub fn macro_scalar_map() -> usize {
    let m = fz_scalar_map!({
        1_i32: "one",
        2_i32: "two",
        3_i32: "three",
    });

    assert_eq!(m.get(&1), Some(&"one"));
    m.len()
}

/// Exercises [`fz_string_map!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed map doesn't contain the expected entry.
#[must_use]
pub fn macro_string_map() -> usize {
    let m = fz_string_map!({
        "one": 1,
        "two": 2,
        "three": 3,
    });

    assert_eq!(m.get("one"), Some(&1));
    m.len()
}

/// Exercises [`fz_hash_set!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed set doesn't contain the expected entry.
#[must_use]
pub fn macro_hash_set() -> usize {
    let s = fz_hash_set!({1_i64, 2_i64, 3_i64});
    assert!(s.contains(&1));
    s.len()
}

/// Exercises [`fz_ordered_set!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed set doesn't contain the expected entry.
#[must_use]
pub fn macro_ordered_set() -> usize {
    let s = fz_ordered_set!({1_i64, 2_i64, 3_i64});
    assert!(s.contains(&1));
    s.len()
}

/// Exercises [`fz_scalar_set!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed set doesn't contain the expected entry.
#[must_use]
pub fn macro_scalar_set() -> usize {
    let s = fz_scalar_set!({1_i32, 2_i32, 3_i32});
    assert!(s.contains(&1));
    s.len()
}

/// Exercises [`fz_case_insensitive_ascii_string_map!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed map doesn't contain the expected entry.
#[must_use]
pub fn macro_case_insensitive_map() -> usize {
    let m = fz_case_insensitive_ascii_string_map!({ "One": 1, "TWO": 2, "three": 3, "Four": 4 });
    assert_eq!(m.get("two"), Some(&2));
    m.len()
}

/// Exercises [`fz_case_insensitive_ascii_string_set!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed set doesn't contain the expected entry.
#[must_use]
pub fn macro_case_insensitive_set() -> usize {
    let s = fz_case_insensitive_ascii_string_set!({ "One", "TWO", "three" });
    assert!(s.contains("two"));
    s.len()
}

/// Exercises [`fz_string_set!`] under `no_std`. Returns the number of entries.
///
/// # Panics
///
/// Panics if the macro-constructed set doesn't contain the expected entry.
#[must_use]
pub fn macro_string_set() -> usize {
    let s = fz_string_set!({"one", "two", "three"});
    assert!(s.contains("one"));
    s.len()
}

/// Exercises negative scalar literals in a `static` under `no_std`.
///
/// # Panics
///
/// Panics if the static map does not contain the expected negative keys.
#[must_use]
pub fn macro_negative_scalar_static() -> usize {
    type ScalarAlias = i32;
    type SmallAlias = i8;

    fz_scalar_map!(static NEG_MAP: NegMap<i8, &'static str>, {
        -128_i8: "min",
        -127_i8: "next",
        -126_i8: "third",
    });

    fz_scalar_map!(static ALIAS_MAP: AliasMap<ScalarAlias, i32>, {
        -1: 10,
        0: 20,
    });

    fz_scalar_map!(static SMALL_ALIAS_MAP: SmallAliasMap<SmallAlias, i32>, {
        -128: 1,
        -1: 10,
        0: 20,
    });

    fz_scalar_set!(static SMALL_ALIAS_SET: SmallAliasSet<SmallAlias>, {
        -128,
        -1,
        0,
    });

    assert_eq!(NEG_MAP.get(&-128_i8), Some(&"min"));
    assert_eq!(NEG_MAP.get(&-126_i8), Some(&"third"));
    assert_eq!(ALIAS_MAP.get(&-1), Some(&10));
    assert_eq!(SMALL_ALIAS_MAP.get(&-128), Some(&1));
    assert_eq!(SMALL_ALIAS_MAP.get(&-1), Some(&10));
    assert!(SMALL_ALIAS_SET.contains(&-128));
    assert!(!SMALL_ALIAS_SET.contains(&1));

    NEG_MAP.len()
}

mod no_vec_import {
    use frozen_collections::fz_hash_map;

    pub(crate) fn run(k1: i32, k2: i32) -> usize {
        let m = fz_hash_map!({
            k1: "a",
            k2: "b",
        });
        assert!(m.contains_key(&k1));
        m.len()
    }
}

/// Exercises non-literal macro keys in a module without `use alloc::vec;`.
///
/// # Panics
///
/// Panics if the map does not contain the expected runtime key.
#[must_use]
pub fn macro_non_literal_no_vec_import(k1: i32, k2: i32) -> usize {
    no_vec_import::run(k1, k2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_literal_keys_detect_default_shadowing() {
        assert_eq!(macro_non_literal_no_vec_import(0, 1), 2);
        assert_eq!(macro_non_literal_no_vec_import(1, 0), 2);
    }
}
