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
