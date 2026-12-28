//! Tests lookups of unlikely keys with all types of collections that the macros can create.

use frozen_collections::*;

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
