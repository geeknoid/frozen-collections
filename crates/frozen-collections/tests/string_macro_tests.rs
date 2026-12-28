#![expect(missing_docs, reason = "Tests")]

use frozen_collections_core::macros::{fz_string_map_macro, fz_string_set_macro};
use frozen_collections_macros::*;
use quote::quote;
use std::collections::BTreeMap as StdBTreeMap;
use std::collections::BTreeSet as StdBTreeSet;

macro_rules! test_string {
    ( $type:ty, $( $arg:expr ),* $(,)?) => {
        {
            _ = fz_string_set_macro(quote!({
                $(
                    $arg,
                )*
            })).unwrap();

            let s0 = fz_string_set!({
                $(
                    $arg,
                )*
            });

            let v = vec![
                $(
                    $arg,
                )*
            ];

            let mut s2 = StdBTreeSet::new();
            for x in v.into_iter() {
                _ = s2.insert(x);
            }

            _ = fz_string_set_macro(quote!(static S3: Foo< $type >, {
                $(
                    $arg,
                )*
            })).unwrap();

            fz_string_set!(static S3: Foo< $type >, {
                $(
                    $arg,
                )*
            });

            _ = fz_string_set_macro(quote!(let s4: Bar< $type >, {
                $(
                    $arg,
                )*
            })).unwrap();

            fz_string_set!(let s4: Bar< $type >, {
                $(
                    $arg,
                )*
            });

            _ = fz_string_set_macro(quote!(let mut s5: Baz< $type >, {
                $(
                    $arg,
                )*
            })).unwrap();

            fz_string_set!(let mut s5: Baz< $type >, {
                $(
                    $arg,
                )*
            });

            assert_eq!(s0, s2);
            assert_eq!(S3.len(), s2.len());
            for x in &s2 {
                assert!(S3.contains(x));
            }
            assert_eq!(s0, s4);
            assert_eq!(s0, s5);
        }

        {
            _ = fz_string_map_macro(quote!({
                $(
                    $arg: 42,
                )*
            })).unwrap();

            let m0 = fz_string_map!({
                $(
                    $arg: 42,
                )*
            });

            let v = vec![
                $(
                    ($arg, 42),
                )*
            ];

            let mut m2 = StdBTreeMap::new();
            for x in v.into_iter() {
                _ = m2.insert(x.0, x.1);
            }

            _ = fz_string_map_macro(quote!(static M3: Foo< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            })).unwrap();

            fz_string_map!(static M3: Foo< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            });

            _ = fz_string_map_macro(quote!(let m4: Bar< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            })).unwrap();

            fz_string_map!(let m4: Bar< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            });

            _ = fz_string_map_macro(quote!(let mut m5: Baz< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            })).unwrap();

            fz_string_map!(let mut m5: Baz< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            });

            assert_eq!(m0, m2);
            assert_eq!(M3.len(), m2.len());
            for (k, v) in &m2 {
                assert_eq!(M3.get(k), Some(v));
            }
            assert_eq!(m0, m4);
            assert_eq!(m0, m5);
        }
    }
}

#[test]
fn string() {
    test_string!(&'static str, "0");
    test_string!(&'static str, "0", "1");
    test_string!(&'static str, "0", "1", "2");
    test_string!(&'static str, "0", "1", "2", "3");
    test_string!(&'static str, "0", "1", "2", "3", "4");
    test_string!(&'static str, "0", "1", "2", "3", "4", "5");
    test_string!(&'static str, "0", "1", "2", "3", "4", "5", "6");
    test_string!(&'static str, "0", "1", "2", "3", "4", "5", "6", "7");
    test_string!(&'static str, "0", "1", "2", "3", "4", "5", "6", "7", "8");
    test_string!(&'static str, "0", "1", "2", "3", "4", "5", "6", "7", "8", "9");
    test_string!(&'static str, "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10");
    test_string!(&'static str, "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11");
    test_string!(&'static str, "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12");
    test_string!(
        &'static str,
        "0",
        "1",
        "2",
        "3",
        "4",
        "5",
        "6",
        "7",
        "8",
        "9",
        "10",
        "11",
        "12",
        "13"
    );

    // test duplicate logic
    test_string!(&'static str, "0", "1", "0", "0");

    test_string!(
        &'static str,
        "ColorRed",
        "ColorGreen",
        "ColorBlue",
        "ColorYellow",
        "ColorCyan",
        "ColorMagenta"
    );

    test_string!(
        &'static str,
        "RedColor",
        "GreenColor",
        "BlueColor",
        "YellowColor",
        "CyanColor",
        "MagentaColor"
    );

    test_string!(
        &'static str,
        "ColorRed1111",
        "ColorGreen22",
        "ColorBlue333",
        "ColorYellow4",
        "ColorCyan555",
        "ColorMagenta"
    );

    test_string!(&'static str, "XXA", "XXB", "XXC", "XXD", "XXE", "XXF", "XXG", "XXH", "XXHI");
}

#[test]
fn non_literal_key_string_map() {
    let s0 = "Zero";
    let s1 = "One";
    let s2 = "Two";
    let s3 = "Three";
    let m = fz_string_map!({s0: 2, s1: 3, s2: 4, s3: 3});
    assert_eq!(m.len(), 4);
    assert!(m.contains_key(s0));
    assert!(m.contains_key(s1));
    assert!(!m.contains_key("Foo"));

    let _ = fz_string_map_macro(quote!({s0: 2, s1: 3, s2: 4, s3: 3})).unwrap();
}

#[test]
fn non_literal_key_string_set() {
    let s0 = "Zero";
    let s1 = "One";
    let s2 = "Two";
    let s3 = "Three";
    let s = fz_string_set!({s0, s1, s2, s3});
    assert_eq!(s.len(), 4);
    assert!(s.contains(s0));
    assert!(s.contains(s1));
    assert!(s.contains(s2));
    assert!(s.contains(s3));
    assert!(!s.contains("Foo"));

    let _ = fz_string_set_macro(quote!({s0, s1, s2, s3})).unwrap();
}

#[test]
fn non_literal_key_string_map_large() {
    let s0 = "Zero";
    let s1 = "One";
    let s2 = "Two";
    let s3 = "Three";
    let s4 = "Four";
    let s5 = "Five";
    let m = fz_string_map!({s0: 0, s1: 1, s2: 2, s3: 3, s4: 4, s5: 5});
    assert_eq!(m.len(), 6);
    assert_eq!(m.get(s0), Some(&0));
    assert_eq!(m.get(s5), Some(&5));
    assert!(!m.contains_key("Foo"));

    let _ = fz_string_map_macro(quote!({s0: 0, s1: 1, s2: 2, s3: 3, s4: 4, s5: 5})).unwrap();
}

#[test]
fn non_literal_key_string_set_large() {
    let s0 = "Zero";
    let s1 = "One";
    let s2 = "Two";
    let s3 = "Three";
    let s4 = "Four";
    let s5 = "Five";
    let s = fz_string_set!({s0, s1, s2, s3, s4, s5});
    assert_eq!(s.len(), 6);
    assert!(s.contains(s0));
    assert!(s.contains(s3));
    assert!(s.contains(s5));
    assert!(!s.contains("Foo"));

    let _ = fz_string_set_macro(quote!({s0, s1, s2, s3, s4, s5})).unwrap();
}

#[test]
fn non_literal_key_string_map_explicit_types() {
    let s0 = "Zero";
    let s1 = "One";
    fz_string_map!(let m_str: StrMap<&'static str, i32>, { s0: 1, s1: 2 });
    assert_eq!(m_str.get("Zero"), Some(&1));
    assert_eq!(m_str.get("One"), Some(&2));
    assert_eq!(m_str.get("Missing"), None);

    fz_string_set!(let s_str: StrSet<&'static str>, { s0, s1 });
    assert!(s_str.contains("Zero"));
    assert!(!s_str.contains("Missing"));

    fz_string_map!(let m_box: BoxMap<Box<str>, i32>, { s0: 1, s1: 2 });
    assert_eq!(m_box.get("Zero"), Some(&1));
    assert_eq!(m_box.get("One"), Some(&2));

    type StrAlias = &'static str;
    fz_string_map!(let m_alias: AliasMap<StrAlias, i32>, { s0: 1, s1: 2 });
    assert_eq!(m_alias.get("Zero"), Some(&1));
    fz_string_set!(let s_alias: AliasSet<StrAlias>, { s0, s1 });
    assert!(s_alias.contains("Zero"));

    let _ = fz_string_map_macro(quote!(let m: StrMap<&'static str, i32>, { s0: 1, s1: 2 })).unwrap();
    let _ = fz_string_map_macro(quote!(let m: BoxMap<Box<str>, i32>, { s0: 1, s1: 2 })).unwrap();

    #[cfg(feature = "compact_str")]
    {
        use compact_str::CompactString;

        fz_string_map!(let m_cs: CsMap<CompactString, i32>, { s0: 1, s1: 2 });
        assert_eq!(m_cs.get("Zero"), Some(&1));
        assert_eq!(m_cs.get("One"), Some(&2));

        fz_string_set!(let s_cs: CsSet<CompactString>, { s0, s1 });
        assert!(s_cs.contains("Zero"));
        assert!(!s_cs.contains("Missing"));
    }
}

#[test]
fn byte_slice_lookups_on_string_collections() {
    use frozen_collections::{FzStringMap, FzStringSet};

    let invalid_utf8: &[u8] = &[0xFF, 0xFE, 0x80, 0x81];

    // 1. Inline scan (< 4 entries) + empty
    fz_string_map!(let empty_map: EmptyMap<&'static str, i32>, {});
    assert_eq!(empty_map.get_bytes(b"a"), None);
    assert!(!empty_map.contains_key_bytes(b"a"));

    fz_string_set!(let empty_set: EmptySet<&'static str>, {});
    assert_eq!(empty_set.get_bytes(b"a"), None);
    assert!(!empty_set.contains_bytes(b"a"));

    let mut scan_map = fz_string_map!({ "alpha": 1, "🦀": 2 });
    assert_eq!(scan_map.get_bytes(b"alpha"), Some(&1));
    assert_eq!(scan_map.get_bytes("🦀".as_bytes()), Some(&2));
    assert_eq!(scan_map.get_bytes(b"missing"), None);
    assert_eq!(scan_map.get_bytes(invalid_utf8), None);
    assert_eq!(scan_map.get_key_value_bytes(b"alpha"), Some((&"alpha", &1)));
    assert!(scan_map.contains_key_bytes(b"alpha"));
    assert!(!scan_map.contains_key_bytes(invalid_utf8));
    *scan_map.get_bytes_mut(b"alpha").unwrap() = 10;
    assert_eq!(scan_map.get_bytes(b"alpha"), Some(&10));
    assert_eq!(scan_map.get_bytes_mut(invalid_utf8), None);

    let scan_set = fz_string_set!({ "alpha", "🦀" });
    assert_eq!(scan_set.get_bytes(b"alpha"), Some(&"alpha"));
    assert!(scan_set.contains_bytes("🦀".as_bytes()));
    assert!(!scan_set.contains_bytes(invalid_utf8));

    // 2. Inline hash: left-range, right-range, length, and general (BytesHasher)
    let mut left_map = fz_string_map!({ "pre_a": 1, "pre_b": 2, "pre_c": 3, "pre_d": 4, "pre_e": 5 });
    assert_eq!(left_map.get_bytes(b"pre_c"), Some(&3));
    assert_eq!(left_map.get_key_value_bytes(b"pre_e"), Some((&"pre_e", &5)));
    assert!(left_map.contains_key_bytes(b"pre_a"));
    assert!(!left_map.contains_key_bytes(invalid_utf8));
    *left_map.get_bytes_mut(b"pre_b").unwrap() = 20;
    assert_eq!(left_map.get_bytes(b"pre_b"), Some(&20));

    let right_set = fz_string_set!({ "xxA", "xxB", "xxC", "xxD", "xxx", "xxxE" });
    assert!(right_set.contains_bytes(b"xxxE"));
    assert_eq!(right_set.get_bytes(b"xxA"), Some(&"xxA"));
    assert!(!right_set.contains_bytes(invalid_utf8));

    let len_set = fz_string_set!({ "a", "bb", "ccc", "dddd", "eeeee", "ffffff" });
    assert!(len_set.contains_bytes(b"dddd"));
    assert!(!len_set.contains_bytes(b"xxxx"));
    assert!(!len_set.contains_bytes(invalid_utf8));

    let gen_map = fz_string_map!({ "AAA": 1, "1AA": 2, "A1A": 3, "AA1": 4, "BBB": 5, "1BB": 6, "B1B": 7, "BB1": 8 });
    assert_eq!(gen_map.get_bytes(b"A1A"), Some(&3));
    assert_eq!(gen_map.get_bytes(b"BB1"), Some(&8));
    assert_eq!(gen_map.get_bytes(invalid_utf8), None);

    // 3. Runtime FzStringMap / FzStringSet across all 4 strategies
    let strategies: [&[&str]; 4] = [
        &["pre_a", "pre_b", "pre_c", "pre_d", "pre_e"],
        &["xxA", "xxB", "xxC", "xxD", "xxx", "xxxE"],
        &["a", "bb", "ccc", "dddd", "eeeee", "ffffff"],
        &["AAA", "1AA", "A1A", "AA1", "BBB", "1BB", "B1B", "BB1"],
    ];

    for keys in strategies {
        let entries: Vec<(&str, usize)> = keys.iter().enumerate().map(|(i, &k)| (k, i)).collect();
        let mut map = FzStringMap::new(entries);
        let set = FzStringSet::new(keys.to_vec());

        for (i, &k) in keys.iter().enumerate() {
            let bytes = k.as_bytes();
            assert_eq!(map.get_bytes(bytes), Some(&i));
            assert_eq!(map.get_key_value_bytes(bytes).map(|(ek, v)| (ek.as_ref(), *v)), Some((k, i)));
            assert!(map.contains_key_bytes(bytes));
            *map.get_bytes_mut(bytes).unwrap() = i + 100;
            assert_eq!(map.get_bytes(bytes), Some(&(i + 100)));

            assert!(set.contains_bytes(bytes));
            assert_eq!(set.get_bytes(bytes).map(AsRef::as_ref), Some(k));
        }

        assert_eq!(map.get_bytes(b"not_present"), None);
        assert_eq!(map.get_bytes(invalid_utf8), None);
        assert_eq!(map.get_bytes_mut(invalid_utf8), None);
        assert!(!map.contains_key_bytes(invalid_utf8));
        assert!(!set.contains_bytes(invalid_utf8));
        assert_eq!(set.get_bytes(invalid_utf8), None);
    }
}

#[test]
fn non_contiguous_byte_positions_string_collections() {
    // Mixed short key ("x") + long shared-prefix URLs: contiguous subslice fails,
    // InlineBytePositionsHasher picks offset 26 (1 byte + len) instead of hashing all 32 bytes.
    let expanded = fz_string_set_macro(quote!({
        "x",
        "http://example.com/api/v1/users",
        "http://example.com/api/v1/posts",
        "http://example.com/api/v1/comments",
        "http://example.com/api/v1/likes",
        "http://example.com/api/v1/tags",
    }))
    .unwrap()
    .to_string();
    assert!(
        expanded.contains("InlineBytePositionsHasher"),
        "expected InlineBytePositionsHasher, got: {expanded}"
    );

    let url_set = fz_string_set!({
        "x",
        "http://example.com/api/v1/users",
        "http://example.com/api/v1/posts",
        "http://example.com/api/v1/comments",
        "http://example.com/api/v1/likes",
        "http://example.com/api/v1/tags",
    });
    assert!(url_set.contains("x"));
    assert!(url_set.contains("http://example.com/api/v1/comments"));
    assert!(url_set.contains_bytes(b"http://example.com/api/v1/likes"));
    assert!(!url_set.contains("http://example.com/api/v1/other"));
    assert!(!url_set.contains_bytes([0xFF, 0xFE]));

    // Scattered differing bytes at non-contiguous offsets (2 and 6) in 8-byte keys.
    let scattered_map = fz_string_map!({
        "aa0bbb0z": 1, "aa0bbb1z": 2, "aa1bbb0z": 3, "aa1bbb1z": 4,
        "aa2bbb0z": 5, "aa2bbb1z": 6, "aa3bbb0z": 7, "aa3bbb1z": 8,
    });
    assert_eq!(scattered_map.get("aa1bbb0z"), Some(&3));
    assert_eq!(scattered_map.get_bytes(b"aa3bbb1z"), Some(&8));
    assert_eq!(scattered_map.get("aa9bbb9z"), None);
}

/// `FzStringMap` and `FzStringSet` don't support `String`, but collections with fewer than 4 entries don't need them.
#[test]
fn small_collections_support_any_key_type() {
    let key = |s: &str| s.to_string();

    fz_string_map!(let mut map: StringMap<String, i32>, { key("a"): 1, key("b"): 2, key("a"): 3 });
    assert_eq!(map.len(), 2);
    assert_eq!(map.get("a"), Some(&3));
    assert_eq!(map.get("c"), None);
    assert_eq!(map.get_bytes(b"b"), Some(&2));
    *map.get_mut("b").unwrap() = 4;
    let mut entries: Vec<(String, i32)> = map.into_iter().collect();
    entries.sort_unstable();
    assert_eq!(entries, [(key("a"), 3), (key("b"), 4)]);

    fz_string_set!(let set: StringSet<String>, { key("a"), key("b"), key("a") });
    assert_eq!(set.len(), 2);
    assert_eq!(set.get("a"), Some(&key("a")));
    assert!(!set.contains("c"));
    assert!(!set.is_empty());
    assert_eq!(set.get_bytes(b"b"), Some(&key("b")));
    assert_eq!(set.get_bytes(b"c"), None);
    assert!(set.contains_bytes(b"a"));
    assert!(!set.contains_bytes(b"c"));
}

#[cfg(not(feature = "compact_str"))]
#[test]
fn small_collections_keep_the_type_of_their_keys() {
    let owned = String::from("a");
    let borrowed = owned.as_str();

    let map = fz_string_map!({ owned.clone(): 1 });
    let key: &String = map.iter().next().unwrap().0;
    assert_eq!(key, "a");

    // these outlive the collections, so they must be the original keys
    let keys: [&str; 6] = [
        *fz_string_map!({ borrowed: 1, "b": 2 }).get_key_value("a").unwrap().0,
        *fz_hash_map!({ borrowed: 1, "b": 2 }).get_key_value("a").unwrap().0,
        *fz_ordered_map!({ borrowed: 1, "b": 2 }).get_key_value("a").unwrap().0,
        *fz_string_set!({ borrowed, "b" }).get("a").unwrap(),
        *fz_hash_set!({ borrowed, "b" }).get("a").unwrap(),
        *fz_ordered_set!({ borrowed, "b" }).get("a").unwrap(),
    ];
    assert_eq!(keys, ["a"; 6]);
}

/// The macros can't tell what these stand for.
type BoxedKey = Box<str>;
type OwnedKey = String;
type BorrowedKey = &'static str;

#[test]
fn small_collections_support_aliases_of_key_types() {
    let key = "a";
    let owned = || String::from("b");

    fz_string_map!(let map: Map1<BoxedKey, i32>, { key: 1, "b": 2 });
    assert_eq!((map.get("a"), map.get("b"), map.get("c")), (Some(&1), Some(&2), None));

    fz_string_map!(let map: Map2<BoxedKey, i32>, { owned(): 1 });
    assert_eq!((map.get("a"), map.get("b")), (None, Some(&1)));

    fz_string_map!(let map: Map3<OwnedKey, i32>, { owned(): 1 });
    assert_eq!((map.get("a"), map.get("b")), (None, Some(&1)));

    fz_string_map!(let map: Map4<BorrowedKey, i32>, { key: 1 });
    assert_eq!((map.get("a"), map.get("b")), (Some(&1), None));

    fz_string_set!(let set: Set5<BoxedKey>, { key });
    assert!(set.contains("a") && !set.contains("b"));

    fz_string_set!(let set: Set6<OwnedKey>, { owned() });
    assert!(set.contains("b") && !set.contains("a"));

    // large enough for `FzStringMap`
    fz_string_map!(let map: Map7<BoxedKey, i32>, { key: 1, "b": 2, "c": 3, "d": 4 });
    assert_eq!((map.len(), map.get("a"), map.get("e")), (4, Some(&1), None));
}
