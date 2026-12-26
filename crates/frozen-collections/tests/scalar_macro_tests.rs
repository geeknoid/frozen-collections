#![expect(missing_docs, reason = "Tests")]

use frozen_collections_core::macros::{fz_scalar_map_macro, fz_scalar_set_macro};
use frozen_collections_macros::*;
use quote::quote;
use std::collections::BTreeMap as StdBTreeMap;
use std::collections::BTreeSet as StdBTreeSet;

macro_rules! test_scalar {
    ( $type:ty, $( $arg:expr ),* $(,)?) => {
        {
            _ = fz_scalar_set_macro(quote!({
                $(
                    $arg,
                )*
            })).unwrap();

            let s0 = fz_scalar_set!({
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

            _ = fz_scalar_set_macro(quote!(static S3: Foo< $type >, {
                $(
                    $arg,
                )*
            })).unwrap();

            fz_scalar_set!(static S3: Foo< $type >, {
                $(
                    $arg,
                )*
            });

            _ = fz_scalar_set_macro(quote!(let S4: Bar< $type >, {
                $(
                    $arg,
                )*
            })).unwrap();

            fz_scalar_set!(let s4: Bar< $type >, {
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
        }

        {
            _ = fz_scalar_map_macro(quote!({
                $(
                    $arg: 42,
                )*
            })).unwrap();

            let m0 = fz_scalar_map!({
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

            _ = fz_scalar_map_macro(quote!(static M3: Foo< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            })).unwrap();

            fz_scalar_map!(static M3: Foo< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            });

            _ = fz_scalar_map_macro(quote!(let m4: Bar< $type, i32 >, {
                $(
                    $arg: 42,
                )*
            })).unwrap();

            fz_scalar_map!(let m4: Bar< $type, i32 >, {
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
        }
    }
}

#[test]
fn scalar_i8() {
    test_scalar!(i8, 0_i8);
    test_scalar!(i8, 0_i8, 1,);
    test_scalar!(i8, 0_i8, 1, 2,);
    test_scalar!(i8, 0_i8, 1, 2, 3,);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4,);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5,);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5, 6,);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(i8, 0_i8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);

    // test duplicate logic
    test_scalar!(i8, 0_i8, 1, 2, 1, 1);
}

#[test]
fn scalar_u8() {
    test_scalar!(u8, 0_u8);
    test_scalar!(u8, 0_u8, 1,);
    test_scalar!(u8, 0_u8, 1, 2,);
    test_scalar!(u8, 0_u8, 1, 2, 3,);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4,);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5,);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5, 6,);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(u8, 0_u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_i16() {
    test_scalar!(i16, 0_i16);
    test_scalar!(i16, 0_i16, 1,);
    test_scalar!(i16, 0_i16, 1, 2,);
    test_scalar!(i16, 0_i16, 1, 2, 3,);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4,);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5,);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5, 6,);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(i16, 0_i16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_u16() {
    test_scalar!(u16, 0_u16);
    test_scalar!(u16, 0_u16, 1,);
    test_scalar!(u16, 0_u16, 1, 2,);
    test_scalar!(u16, 0_u16, 1, 2, 3,);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4,);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5,);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5, 6,);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(u16, 0_u16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_i32() {
    test_scalar!(i32, 0_i32);
    test_scalar!(i32, 0_i32, 1,);
    test_scalar!(i32, 0_i32, 1, 2,);
    test_scalar!(i32, 0_i32, 1, 2, 3,);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4,);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5,);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5, 6,);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(i32, 0_i32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_u32() {
    test_scalar!(u32, 0_u32);
    test_scalar!(u32, 0_u32, 1,);
    test_scalar!(u32, 0_u32, 1, 2,);
    test_scalar!(u32, 0_u32, 1, 2, 3,);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4,);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5,);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5, 6,);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(u32, 0_u32, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_i64() {
    test_scalar!(i64, 0_i64);
    test_scalar!(i64, 0_i64, 1,);
    test_scalar!(i64, 0_i64, 1, 2,);
    test_scalar!(i64, 0_i64, 1, 2, 3,);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4,);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5,);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5, 6,);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(i64, 0_i64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_u64() {
    test_scalar!(u64, 0_u64);
    test_scalar!(u64, 0_u64, 1,);
    test_scalar!(u64, 0_u64, 1, 2,);
    test_scalar!(u64, 0_u64, 1, 2, 3,);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4,);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5,);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6,);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_isize() {
    test_scalar!(isize, 0_isize);
    test_scalar!(isize, 0_isize, 1,);
    test_scalar!(isize, 0_isize, 1, 2,);
    test_scalar!(isize, 0_isize, 1, 2, 3,);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4,);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5,);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5, 6,);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(isize, 0_isize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_usize() {
    test_scalar!(usize, 0_usize);
    test_scalar!(usize, 0_usize, 1,);
    test_scalar!(usize, 0_usize, 1, 2,);
    test_scalar!(usize, 0_usize, 1, 2, 3,);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4,);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5,);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5, 6,);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5, 6, 7,);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(usize, 0_usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
}

#[test]
fn scalar_extra() {
    // test sparse case
    test_scalar!(u64, 0_u64);
    test_scalar!(u64, 0_u64, 1,);
    test_scalar!(u64, 0_u64, 2,);
    test_scalar!(u64, 0_u64, 2, 3,);
    test_scalar!(u64, 0_u64, 2, 3, 4,);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5,);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5, 6,);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5, 6, 7,);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5, 6, 7, 8,);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5, 6, 7, 8, 9,);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5, 6, 7, 8, 9, 10,);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);
    test_scalar!(u64, 0_u64, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);

    // test defaulting to hash table
    test_scalar!(u64, 0_u64, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 1500);

    // test default to scan
    test_scalar!(u64, 0_u64, 1500);
}

#[test]
fn duplicates() {
    let map = fz_scalar_map!({0: 1, 0: 2});
    assert_eq!(map.get(&0).unwrap(), &2);

    let map = fz_scalar_map!({0: 1, 1: 2, 0: 2});
    assert_eq!(map.get(&0).unwrap(), &2);

    let map = fz_scalar_map!({0: 1, 1: 2, 2: 3, 0: 2});
    assert_eq!(map.get(&0).unwrap(), &2);

    let map = fz_scalar_map!({0: 1, 1: 2, 2: 3, 3: 4, 0: 2});
    assert_eq!(map.get(&0).unwrap(), &2);

    let map = fz_scalar_map!({0: 1, 1: 2, 2: 3, 3: 4, 4: 5, 0: 2});
    assert_eq!(map.get(&0).unwrap(), &2);
}

#[test]
fn unsuffixed_negative_literals_use_declared_type() {
    type SmallKey = i8;

    fz_scalar_map!(let m: NegI8Map<i8, i32>, { -2: 10, -1: 7, 0: 3 });
    fz_scalar_set!(let s: NegI8Set<i8>, { -2, -1, 0 });
    fz_scalar_map!(let alias_m: AliasI8Map<SmallKey, i32>, { -2: 10, -1: 7, 0: 3 });
    fz_scalar_set!(let alias_s: AliasI8Set<SmallKey>, { -2, -1, 0 });
    fz_scalar_map!(static STATIC_ALIAS_M: StaticAliasI8Map<SmallKey, i32>, { -2: 10, -1: 7, 0: 3 });
    fz_scalar_set!(static STATIC_ALIAS_S: StaticAliasI8Set<SmallKey>, { -2, -1, 0 });
    fz_scalar_map!(static QUAL_M: QualI8Map<::core::primitive::i8, i32>, { -2: 10, -1: 7, 0: 3 });
    fz_scalar_set!(static QUAL_S: QualI8Set<::core::primitive::i8>, { -2, -1, 0 });

    assert_eq!(m.get(&-2), Some(&10));
    assert_eq!(m.get(&-1), Some(&7));
    assert_eq!(m.get(&0), Some(&3));
    assert_eq!(m.get(&1), None);

    assert!(s.contains(&-2));
    assert!(s.contains(&-1));
    assert!(!s.contains(&1));

    assert_eq!(alias_m.get(&-2), Some(&10));
    assert_eq!(alias_m.get(&0), Some(&3));
    assert_eq!(alias_m.get(&1), None);
    assert!(alias_s.contains(&-2));
    assert!(!alias_s.contains(&1));

    assert_eq!(STATIC_ALIAS_M.get(&-2), Some(&10));
    assert_eq!(STATIC_ALIAS_M.get(&0), Some(&3));
    assert_eq!(STATIC_ALIAS_M.get(&1), None);
    assert!(STATIC_ALIAS_S.contains(&-2));
    assert!(!STATIC_ALIAS_S.contains(&1));

    assert_eq!(QUAL_M.get(&-2), Some(&10));
    assert_eq!(QUAL_M.get(&0), Some(&3));
    assert!(QUAL_S.contains(&-2));
    assert!(!QUAL_S.contains(&1));
}
