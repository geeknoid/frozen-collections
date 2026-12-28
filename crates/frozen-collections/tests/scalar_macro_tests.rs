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

#[test]
fn magic_multiplier_perfect_hash_scalar_collections() {
    // 16 powers of two: raw ScalarHasher collides heavily on low bits (12 collisions in 16 slots),
    // whereas InlineScalarMagicHasher produces a collision-free InlineHashMapNoCollisions / Set.
    let expanded_map = fz_scalar_map_macro(quote!({
        1: 0, 2: 1, 4: 2, 8: 3, 16: 4, 32: 5, 64: 6, 128: 7,
        256: 8, 512: 9, 1024: 10, 2048: 11, 4096: 12, 8192: 13, 16384: 14, 32768: 15,
    }))
    .unwrap()
    .to_string();
    assert!(
        expanded_map.contains("InlineScalarMagicHasher") && expanded_map.contains("InlineHashMapNoCollisions"),
        "expected collision-free magic hash map, got: {expanded_map}"
    );

    let pow2_map = fz_scalar_map!({
        1_u32: 0, 2_u32: 1, 4_u32: 2, 8_u32: 3, 16_u32: 4, 32_u32: 5, 64_u32: 6, 128_u32: 7,
        256_u32: 8, 512_u32: 9, 1024_u32: 10, 2048_u32: 11, 4096_u32: 12, 8192_u32: 13, 16384_u32: 14, 32768_u32: 15,
    });
    for i in 0..16u32 {
        assert_eq!(pow2_map.get(&(1u32 << i)), Some(&i.cast_signed()));
        assert_eq!(pow2_map.get(&((1u32 << i) + 5)), None);
    }

    // `isize` indices depend on the target's pointer width, so a table generated on a host with a different
    // pointer width would be laid out for the wrong hashes. These must stay on ScalarHasher.
    let expanded_isize = fz_scalar_set_macro(quote!({
        1_isize, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768,
    }))
    .unwrap()
    .to_string();
    assert!(
        expanded_isize.contains(":: ScalarHasher") && !expanded_isize.contains("InlineScalarMagicHasher"),
        "expected target-independent hashing for isize keys, got: {expanded_isize}"
    );

    let isize_set = fz_scalar_set!({
        1_isize, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768,
    });
    for i in 0..16 {
        assert!(isize_set.contains(&(1_isize << i)));
        assert!(!isize_set.contains(&-(1_isize << i)));
    }

    // 16 multiples of 256 (aligned sparse keys): every key has low 8 bits == 0.
    let expanded_set = fz_scalar_set_macro(quote!({
        0, 256, 512, 768, 1024, 1280, 1536, 1792, 2048, 2304, 2560, 2816, 3072, 3328, 3584, 3840,
    }))
    .unwrap()
    .to_string();
    assert!(
        expanded_set.contains("InlineScalarMagicHasher") && expanded_set.contains("InlineHashSetNoCollisions"),
        "expected collision-free magic hash set, got: {expanded_set}"
    );

    let aligned_set = fz_scalar_set!({
        0_i32, 256, 512, 768, 1024, 1280, 1536, 1792, 2048, 2304, 2560, 2816, 3072, 3328, 3584, 3840,
    });
    for i in 0..16i32 {
        assert!(aligned_set.contains(&(i * 256)));
        assert!(!aligned_set.contains(&(i * 256 + 1)));
    }
    assert!(!aligned_set.contains(&-256));
    assert!(!aligned_set.contains(&4096));
}

#[test]
fn sets_with_gaps() {
    fz_scalar_set!(static SET: SetType<i32>, { -100, -60, 0, 1, 35, 99, 150, 200, 263, 264, 500 });

    let values = [-100, -60, 0, 1, 35, 99, 150, 200, 263, 264, 500];
    for value in -200..700 {
        let expected = values.iter().find(|x| **x == value);
        assert_eq!(SET.get(&value), expected);
        assert_eq!(SET.contains(&value), expected.is_some());
    }
}
