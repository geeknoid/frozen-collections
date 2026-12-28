//! Tests collections with characters and byte literals.

use frozen_collections::*;
use std::collections::BTreeMap;

/// Checks a map and a set with the given keys, all of which are literals, for one kind of macro.
macro_rules! check_literals {
    ($map:ident, $set:ident, $ty:ty, $others:expr, $($key:literal),+) => {{
        fz_scalar_map!(static STATIC: StaticMap<$ty, usize>, { $($key: line!() as usize),+ });
        let map = $map!({ $($key: line!() as usize),+ });
        let set = $set!({ $($key),+ });
        let keys: &[$ty] = &[$($key),+];
        for key in keys {
            assert!(map.contains_key(key) && set.contains(key) && STATIC.contains_key(key), "{key:?}");
            assert_eq!(set.get(key), Some(key));
        }

        for other in $others {
            let expected = keys.contains(&other);
            assert_eq!(map.contains_key(&other), expected, "{other:?}");
            assert_eq!(set.contains(&other), expected, "{other:?}");
            assert_eq!(STATIC.contains_key(&other), expected, "{other:?}");
        }
    }};
}

macro_rules! check_all_macros {
    ($ty:ty, $others:expr, $($key:literal),+) => {
        check_literals!(fz_scalar_map, fz_scalar_set, $ty, $others, $($key),+);
        check_literals!(fz_hash_map, fz_hash_set, $ty, $others, $($key),+);
        check_literals!(fz_ordered_map, fz_ordered_set, $ty, $others, $($key),+);
    };
}

#[test]
fn character_literals() {
    let others = || '\0'..='\u{3000}';
    check_all_macros!(char, others(), 'x');
    check_all_macros!(char, others(), 'a', 'b', 'c', 'd', 'e');
    check_all_macros!(char, others(), '!', '"', '\'', '(', ')', ',', '-', '.', ':', ';', '?', '\\', '\n');

    // too far apart for lookup tables
    check_all_macros!(char, others(), '\0', '\u{D7FF}', '\u{E000}', '\u{10FFFF}');
    check_all_macros!(
        char,
        others(),
        '\0',
        'a',
        'ß',
        'Ω',
        'я',
        'א',
        '€',
        '→',
        '√',
        'あ',
        '中',
        '語',
        '한',
        '\u{D7FF}',
        '\u{E000}',
        '🦀',
        '\u{10FFFF}'
    );
}

#[test]
fn byte_literals() {
    let others = || 0..=u8::MAX;
    check_all_macros!(u8, others(), b'x');
    check_all_macros!(u8, others(), b'a', b'b', b'c', b'd', b'e');
    check_all_macros!(u8, others(), b'\0', b'\n', b' ', b'"', b'\\', b'z', b'\xFF');

    // together with integers
    check_all_macros!(u8, others(), b'a', 0, 7_u8, 0xFF, 0x62);
}

#[test]
fn values_belong_to_their_keys() {
    fz_scalar_map!(static ESCAPES: Escapes<char, char>, { 'n': '\n', 't': '\t', '0': '\0', 'r': '\r', '\\': '\\' });
    assert_eq!(ESCAPES.get(&'n'), Some(&'\n'));
    assert_eq!(ESCAPES.get(&'0'), Some(&'\0'));
    assert_eq!(ESCAPES.get(&'x'), None);

    let map = fz_scalar_map!({ b'a': 1, b'b': 2, b'a': 3 });
    assert_eq!(map.len(), 2);
    assert_eq!(map.get(&b'a'), Some(&3));
}

#[test]
fn other_expressions() {
    const FIRST: char = 'a';
    const BYTE: u8 = b'a';

    let map = fz_scalar_map!({ FIRST: 1, 'b': 2, '€': 3 });
    assert_eq!(map.get(&'a'), Some(&1));
    assert_eq!(map.get(&'€'), Some(&3));
    assert_eq!(map.get(&'c'), None);

    let set = fz_scalar_set!({ BYTE, b'b' });
    assert!(set.contains(&b'a') && set.contains(&b'b') && !set.contains(&b'c'));
}

#[test]
fn runtime_collections() {
    let ranges = [('a', 'z'), ('\u{4E00}', '\u{9FFF}'), ('\u{D000}', '\u{E100}')];
    for (first, last) in ranges {
        for step in [1, 2, 50, 100] {
            let expected: BTreeMap<char, usize> = (first..=last).step_by(step).zip(0..).collect();
            let map = FzScalarMap::new(expected.iter().map(|(key, value)| (*key, *value)).collect());
            let set = FzScalarSet::new(expected.keys().copied().collect());
            assert_eq!(map.len(), expected.len());
            for key in ('\0'..='\u{F000}').chain([char::MAX]) {
                assert_eq!(map.get(&key), expected.get(&key), "{key:?}");
                assert_eq!(set.contains(&key), expected.contains_key(&key), "{key:?}");
            }
        }
    }
}
