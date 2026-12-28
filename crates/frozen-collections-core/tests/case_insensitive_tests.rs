//! Tests string maps and sets which ignore case.

use core::hash::{BuildHasherDefault, Hasher};
use frozen_collections_core::fz_maps::FzCaseInsensitiveAsciiStringMap;
use frozen_collections_core::fz_sets::FzCaseInsensitiveAsciiStringSet;
use std::collections::BTreeMap;

struct Random(u64);

impl Random {
    const fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (x >> 33) as u32 as usize % limit
    }
}

/// Has the same hash code for all keys.
#[derive(Default)]
struct Constant;

impl Hasher for Constant {
    fn finish(&self) -> u64 {
        1
    }

    fn write(&mut self, _: &[u8]) {}
}

const CHARS: [char; 16] = [
    'a', 'A', 'z', 'Z', 'k', 'K', '@', '`', '[', '{', '_', '0', 'é', 'É', 'К', '\u{212A}',
];

fn key(random: &mut Random, len: usize) -> String {
    (0..len).map(|_| CHARS[random.below(CHARS.len())]).collect()
}

fn swap_case(random: &mut Random, key: &str) -> String {
    key.chars()
        .map(|c| match random.below(3) {
            0 => c.to_ascii_uppercase(),
            1 => c.to_ascii_lowercase(),
            _ => c,
        })
        .collect()
}

fn check<V: Copy + PartialEq + core::fmt::Debug>(keys: &[String], random: &mut Random, value: impl Fn(usize) -> V) {
    let entries: Vec<(&String, V)> = keys.iter().enumerate().map(|(i, key)| (key, value(i))).collect();
    let expected: BTreeMap<String, V> = entries.iter().map(|(key, value)| (key.to_ascii_lowercase(), *value)).collect();
    let mut map = FzCaseInsensitiveAsciiStringMap::new(entries.clone());
    let set = FzCaseInsensitiveAsciiStringSet::new(keys.to_vec());
    let poor = FzCaseInsensitiveAsciiStringMap::with_hasher(entries, BuildHasherDefault::<Constant>::default());
    assert_eq!(map.len(), expected.len());
    assert_eq!(poor.len(), expected.len());
    for (key, value) in &map {
        assert!(keys.iter().any(|x| **x == **key), "{key}");
        assert_eq!(expected.get(&key.to_ascii_lowercase()), Some(value));
    }

    for key in keys {
        for query in [
            key.clone(),
            swap_case(random, key),
            key.to_uppercase(),
            key.replacen('@', "`", 1),
            key.replacen('é', "É", 1),
            key.replacen('_', "\u{7F}", 1),
            format!("{key}a"),
            key.chars().skip(1).collect(),
        ] {
            let mut copy = expected.get(&query.to_ascii_lowercase()).copied();
            let value = copy.as_ref();
            assert_eq!(map.get(&query), value, "{query:?} {key:?}");
            assert_eq!(poor.get(&query), value, "{query:?} {key:?}");
            assert_eq!(map.get_bytes(&query), value);
            assert_eq!(map.contains_key(&query), value.is_some());
            assert_eq!(map.get_unlikely(&query), value);
            assert_eq!(map.contains_key_unlikely(&query), value.is_some());
            assert_eq!(map.contains_key_bytes(&query), value.is_some());

            let entry = map.get_key_value(&query);
            assert_eq!(map.get_key_value_bytes(&query), entry);
            assert_eq!(entry.map(|x| x.1), value);
            assert!(entry.is_none_or(|x| x.0.eq_ignore_ascii_case(&query)));

            assert_eq!(set.get(&query), entry.map(|x| x.0));
            assert_eq!(set.get_bytes(&query), entry.map(|x| x.0));
            assert_eq!(set.contains(&query), value.is_some());
            assert_eq!(set.contains_unlikely(&query), value.is_some());
            assert_eq!(set.contains_bytes(&query), value.is_some());

            assert_eq!(map.get_mut(&query), copy.as_mut());
            assert_eq!(map.get_bytes_mut(&query), copy.as_mut());
        }
    }
}

#[test]
fn matches_lowercase_keys() {
    let mut random = Random(1);
    let lengths = [(0, 7), (1, 15), (8, 32), (30, 200), (0, 3), (4, 16), (0, 60)];
    for &(min, max) in &lengths[..if cfg!(miri) { 4 } else { lengths.len() }] {
        for size in if cfg!(miri) { vec![5] } else { vec![1, 3, 10, 100, 1_000] } {
            let keys: Vec<String> = (0..size)
                .map(|_| {
                    let len = min + random.below(max - min + 1);
                    key(&mut random, len)
                })
                .collect();
            check(&keys, &mut random, |i| u32::try_from(i).unwrap());
            check(&keys, &mut random, |i| [i; 8]);
        }
    }
}

#[test]
fn last_duplicate_wins() {
    let map = FzCaseInsensitiveAsciiStringMap::new(vec![("GET", 1), ("post", 2), ("get", 3)]);
    assert_eq!(map.len(), 2);
    assert_eq!(map.get_key_value("Get").map(|(k, v)| (&**k, *v)), Some(("get", 3)));
}

#[test]
fn empty() {
    let map = FzCaseInsensitiveAsciiStringMap::<Box<str>, i32>::new(Vec::<(&str, i32)>::new());
    assert!(map.is_empty() && map.get("").is_none() && map.get("a").is_none());
}
