#![expect(missing_docs, reason = "Integration tests do not require rustdoc comments")]

use frozen_collections::*;
use std::collections::{BTreeMap, HashMap};

fn map() -> FzCaseInsensitiveAsciiStringMap<Box<str>, i32> {
    FzCaseInsensitiveAsciiStringMap::new(vec![("Accept", 1), ("ETag", 2), ("Straße", 3)])
}

fn set() -> FzCaseInsensitiveAsciiStringSet<Box<str>> {
    FzCaseInsensitiveAsciiStringSet::new(vec!["Accept", "ETag", "Straße"])
}

/// Works for all kinds of maps with the keys above.
fn check_map<K: AsRef<str> + PartialEq + core::fmt::Debug>(map: &mut impl Map<K, i32, str>) {
    assert_eq!(map.len(), 3);
    assert_eq!(map.get("ACCEPT"), Some(&1));
    assert_eq!(map.get_unlikely("etag"), Some(&2));
    assert_eq!(map.get_key_value("eTaG").map(|(k, v)| (k.as_ref(), *v)), Some(("ETag", 2)));
    assert_eq!(map.get("STRAßE"), Some(&3));
    assert_eq!(map.get("STRASSE"), None);
    assert!(map.contains_key("accept"));
    assert!(map.contains_key_unlikely("accept"));
    assert!(!map.contains_key("accept "));

    *map.get_mut("ACCEPT").expect("the key exists") += 10;
    let [a, b, c] = map.get_disjoint_mut(["ETAG", "missing", "accept"]);
    assert_eq!((a.copied(), b, c.copied()), (Some(2), None, Some(11)));
    *map.get_mut("accept").expect("the key exists") -= 10;

    let mut entries: Vec<_> = map.iter().map(|(k, v)| (*v, k.as_ref())).collect();
    entries.sort_unstable();
    assert_eq!(entries, [(1, "Accept"), (2, "ETag"), (3, "Straße")]);
}

fn check_set<T: AsRef<str>>(set: &impl Set<T, str>) {
    assert_eq!(set.len(), 3);
    assert!(set.contains("ACCEPT"));
    assert!(set.contains_unlikely("etag"));
    assert_eq!(set.get("etag").map(AsRef::as_ref), Some("ETag"));
    assert!(!set.contains("STRASSE"));
}

/// Gives access to a map with `AsRef<str>` queries through the same trait as the generated maps.
macro_rules! check_runtime_map {
    ($map:expr) => {{
        let mut map = $map;
        assert_eq!(map.len(), 3);
        assert_eq!(map[&"ACCEPT"], 1);
        assert_eq!(MapQuery::<&str, _>::get(&map, &"etag"), Some(&2));
        assert_eq!(MapQuery::<&str, _>::get_unlikely(&map, &"etag"), Some(&2));
        assert!(MapQuery::<&str, _>::contains_key(&map, &"etag"));
        assert!(MapQuery::<&str, _>::contains_key_unlikely(&map, &"etag"));
        assert_eq!(
            MapExtras::<_, _, &str>::get_key_value(&map, &"etag").map(|(k, v)| (&**k, *v)),
            Some(("ETag", 2))
        );
        assert_eq!(
            MapExtras::get_disjoint_mut(&mut map, [&"ETAG", &"accept"]),
            [Some(&mut 2), Some(&mut 1)]
        );
        assert_eq!(map.get_disjoint_mut(["ETAG", "accept", "?"]), [Some(&mut 2), Some(&mut 1), None]);

        let expected: BTreeMap<String, i32> = [("Accept", 1), ("ETag", 2), ("Straße", 3)].map(|(k, v)| (k.to_string(), v)).into();
        let collect = |entries: &mut dyn Iterator<Item = (String, i32)>| entries.collect::<BTreeMap<_, _>>();
        assert_eq!(collect(&mut map.iter().map(|(k, v)| (k.to_string(), *v))), expected);
        assert_eq!(collect(&mut (&map).into_iter().map(|(k, v)| (k.to_string(), *v))), expected);
        assert_eq!(collect(&mut (&mut map).into_iter().map(|(k, v)| (k.to_string(), *v))), expected);
        assert_eq!(collect(&mut map.keys().map(|k| (k.to_string(), map[k]))), expected);
        assert_eq!(collect(&mut map.clone().into_iter().map(|(k, v)| (k.to_string(), v))), expected);
        assert_eq!(map.values().sum::<i32>(), 6);
        assert_eq!(map.values_mut().map(|x| *x).sum::<i32>(), 6);
        assert_eq!(map.clone().into_values().sum::<i32>(), 6);
        assert_eq!(map.clone().into_keys().count(), 3);
        assert_eq!(format!("{map:?}").len(), format!("{expected:?}").len());
        assert_eq!(map, self::map());
    }};
}

#[test]
fn runtime_maps() {
    let entries = [("Accept", 1), ("ETag", 2), ("Straße", 3)];
    check_runtime_map!(map());
    check_runtime_map!(FzCaseInsensitiveAsciiStringMap::new_for_str(entries.to_vec()));
    check_runtime_map!(FzCaseInsensitiveAsciiStringMap::<Box<str>, _>::from(entries));
    check_runtime_map!(FzCaseInsensitiveAsciiStringMap::<&str, _>::from(entries));
    check_runtime_map!(entries.into_iter().collect::<FzCaseInsensitiveAsciiStringMap<Box<str>, _>>());
    check_runtime_map!(entries.into_iter().collect::<FzCaseInsensitiveAsciiStringMap<&str, _>>());

    #[cfg(feature = "compact_str")]
    {
        check_runtime_map!(FzCaseInsensitiveAsciiStringMap::new_compact(entries.to_vec()));
        check_runtime_map!(FzCaseInsensitiveAsciiStringMap::<CompactString, _>::from(entries));
        check_runtime_map!(entries.into_iter().collect::<FzCaseInsensitiveAsciiStringMap<CompactString, _>>());
        assert_eq!(FzCaseInsensitiveAsciiStringMap::<CompactString, i32>::default().get(""), None);
    }

    assert_eq!(FzCaseInsensitiveAsciiStringMap::<Box<str>, i32>::default().get(""), None);
    assert_eq!(FzCaseInsensitiveAsciiStringMap::<&str, i32>::default().len(), 0);
}

#[test]
fn runtime_sets() {
    let values = ["Accept", "ETag", "Straße"];
    macro_rules! check {
        ($set:expr) => {{
            let set = $set;
            assert_eq!(set.len(), 3);
            assert!(!set.is_empty());
            assert!(set.contains("ACCEPT"));
            assert!(SetQuery::<&str>::contains(&set, &"etag"));
            assert!(SetQuery::<&str>::contains_unlikely(&set, &"etag"));
            assert_eq!(SetExtras::<_, &str>::get(&set, &"etag").map(|x| &**x), Some("ETag"));

            let sorted = |values: &mut dyn Iterator<Item = String>| {
                let mut values: Vec<_> = values.collect();
                values.sort_unstable();
                values
            };
            assert_eq!(sorted(&mut set.iter().map(|x| x.to_string())), values);
            assert_eq!(sorted(&mut (&set).into_iter().map(|x| x.to_string())), values);
            assert_eq!(sorted(&mut set.clone().into_iter().map(|x| x.to_string())), values);
            assert_eq!(
                format!("{set:?}").len(),
                format!("{:?}", BTreeMap::from(values.map(|x| (x, ()))).keys()).len()
            );
            assert_eq!(set, self::set());
        }};
    }

    check!(set());
    check!(FzCaseInsensitiveAsciiStringSet::new_for_str(values.to_vec()));
    check!(FzCaseInsensitiveAsciiStringSet::<Box<str>>::from(values));
    check!(FzCaseInsensitiveAsciiStringSet::<&str>::from(values));
    check!(values.into_iter().collect::<FzCaseInsensitiveAsciiStringSet<Box<str>>>());
    check!(values.into_iter().collect::<FzCaseInsensitiveAsciiStringSet<&str>>());

    #[cfg(feature = "compact_str")]
    {
        check!(FzCaseInsensitiveAsciiStringSet::new_compact(values.to_vec()));
        check!(FzCaseInsensitiveAsciiStringSet::<CompactString>::from(values));
        check!(values.into_iter().collect::<FzCaseInsensitiveAsciiStringSet<CompactString>>());
        assert!(FzCaseInsensitiveAsciiStringSet::<CompactString>::default().is_empty());
    }

    assert!(!FzCaseInsensitiveAsciiStringSet::<Box<str>>::default().contains(""));
    assert!(FzCaseInsensitiveAsciiStringSet::<&str>::default().is_empty());
}

#[test]
fn equality_ignores_case() {
    let new = |entries: Vec<(&'static str, i32)>| FzCaseInsensitiveAsciiStringMap::new_for_str(entries);
    assert_eq!(map(), new(vec![("etag", 2), ("STRAßE", 3), ("accept", 1)]));
    assert_ne!(map(), new(vec![("etag", 2), ("STRAßE", 3), ("accept", 4)]));
    assert_ne!(map(), new(vec![("etag", 2), ("STRASSE", 3), ("accept", 1)]));
    assert_ne!(map(), new(vec![("etag", 2), ("accept", 1)]));
    assert_ne!(new(vec![("etag", 2), ("accept", 1)]), map());

    assert_eq!(set(), FzCaseInsensitiveAsciiStringSet::<&str>::from(["etag", "STRAßE", "accept"]));
    assert_ne!(set(), FzCaseInsensitiveAsciiStringSet::<&str>::from(["etag", "STRASSE", "accept"]));
}

#[test]
fn set_operations_ignore_case() {
    let a = FzCaseInsensitiveAsciiStringSet::new_for_str(vec!["a", "B", "c"]);
    let b = FzCaseInsensitiveAsciiStringSet::new_for_str(vec!["b", "C", "D", "E"]);
    let lowercase = |values: hashbrown::HashSet<&str>| {
        let mut values: Vec<_> = values.iter().map(|x| x.to_ascii_lowercase()).collect();
        values.sort_unstable();
        values.concat()
    };
    assert_eq!(lowercase(&a | &b), "abcde");
    assert_eq!(lowercase(&a & &b), "bc");
    assert_eq!(lowercase(&a ^ &b), "ade");
    assert_eq!(lowercase(&a - &b), "a");
    assert!(!a.is_disjoint(&b));
    assert!(FzCaseInsensitiveAsciiStringSet::new_for_str(vec!["C", "A"]).is_subset(&a));
}

#[test]
#[should_panic(expected = "duplicate keys found")]
fn different_spellings_of_a_key_are_not_disjoint() {
    let _ = map().get_disjoint_mut(["ETag", "etag"]);
}

#[test]
#[should_panic(expected = "duplicate keys found")]
fn different_spellings_of_a_missing_key_are_not_disjoint() {
    let _ = map().get_disjoint_mut(["missing", "MISSING"]);
}

#[test]
#[should_panic(expected = "duplicate keys found")]
fn the_same_missing_key_is_not_disjoint_in_exact_maps() {
    let _ = FzStringMap::new_for_str(vec![("etag", 1)]).get_disjoint_mut(["missing", "missing"]);
}

#[test]
fn different_spellings_are_disjoint_in_exact_maps() {
    let mut map = FzStringMap::new_for_str(vec![("etag", 1)]);
    assert_eq!(map.get_disjoint_mut(["etag", "ETAG", "a", "A"]), [Some(&mut 1), None, None, None]);
}

#[test]
#[should_panic(expected = "duplicate keys found")]
fn different_spellings_of_a_long_key_are_not_disjoint() {
    let long = "a".repeat(50);
    let mut map = FzCaseInsensitiveAsciiStringMap::from([(long.as_str(), 1)]);
    let _: [Option<&mut i32>; 2] = FzCaseInsensitiveAsciiStringMap::<&str, i32>::get_disjoint_mut(&mut map, [&long, &long.to_uppercase()]);
}

#[test]
#[expect(unsafe_code, reason = "Testing an unsafe function")]
fn unchecked_disjoint_lookups() {
    let mut map = map();
    // SAFETY: These are different keys.
    let values = unsafe { map.get_disjoint_unchecked_mut(["etag", "ACCEPT", "?"]) };
    assert_eq!(values, [Some(&mut 2), Some(&mut 1), None]);

    // SAFETY: These are different keys.
    let values = unsafe { MapExtras::get_disjoint_unchecked_mut(&mut map, [&"etag", &"ACCEPT"]) };
    assert_eq!(values, [Some(&mut 2), Some(&mut 1)]);

    let long = "a".repeat(50);
    let mut map = FzCaseInsensitiveAsciiStringMap::<Box<str>, i32>::from([(&long, 1)]);
    // SAFETY: There is just one key.
    assert_eq!(unsafe { map.get_disjoint_unchecked_mut([long.to_uppercase()]) }, [Some(&mut 1)]);
}

#[cfg(feature = "serde")]
#[test]
fn serialization() {
    macro_rules! check {
        ($($key:ty),+) => {$(
            let json = serde_json::to_string(&map()).unwrap();
            assert_eq!(serde_json::from_str::<FzCaseInsensitiveAsciiStringMap<$key, i32>>(&json).unwrap(), map());
            let json = r#"{"a": 1, "A": 2}"#;
            let map = serde_json::from_str::<FzCaseInsensitiveAsciiStringMap<$key, i32>>(json).unwrap();
            assert_eq!((map.len(), map[&"a"]), (1, 2));
            assert!(serde_json::from_str::<FzCaseInsensitiveAsciiStringMap<$key, i32>>("[1]").is_err());
            assert!(serde_json::from_str::<FzCaseInsensitiveAsciiStringMap<$key, i32>>(r#"{"a": "b"}"#).is_err());

            let json = serde_json::to_string(&set()).unwrap();
            assert_eq!(serde_json::from_str::<FzCaseInsensitiveAsciiStringSet<$key>>(&json).unwrap(), set());
            assert!(serde_json::from_str::<FzCaseInsensitiveAsciiStringSet<$key>>("{}").is_err());
            assert!(serde_json::from_str::<FzCaseInsensitiveAsciiStringSet<$key>>("[1]").is_err());
        )+};
    }

    check!(Box<str>);
    #[cfg(feature = "compact_str")]
    check!(CompactString);
}

#[cfg(feature = "macros")]
mod macros {
    use super::*;

    fz_case_insensitive_ascii_string_map!(pub static STATIC_MAP: StaticMap<&'static str, i32>, { "Accept": 1, "ETag": 2, "Straße": 3 });
    fz_case_insensitive_ascii_string_set!(static STATIC_SET: StaticSet<&'static str>, { "Accept", "ETag", "Straße" });

    #[test]
    fn literal_keys() {
        check_map(&mut STATIC_MAP.clone());
        check_set(&STATIC_SET);
        assert_eq!(STATIC_MAP.get_bytes(b"ACCEPT"), Some(&1));
        assert!(STATIC_SET.contains_bytes(b"ACCEPT"));

        fz_case_insensitive_ascii_string_map!(let mut map: LocalMap<&'static str, i32>, { "Accept": 1, "ETag": 2, "Straße": 3 });
        check_map(&mut map);
        fz_case_insensitive_ascii_string_set!(let set: LocalSet<&'static str>, { "Accept", "ETag", "Straße" });
        check_set(&set);

        check_map(&mut fz_case_insensitive_ascii_string_map!({ "Accept": 1, "ETag": 2, "Straße": 3 }));
        check_set(&fz_case_insensitive_ascii_string_set!({ "Accept", "ETag", "Straße" }));
    }

    #[test]
    fn the_last_duplicate_wins() {
        let map = fz_case_insensitive_ascii_string_map!({ "GET": 1, "POST": 2, "get": 3 });
        assert_eq!(map.len(), 2);
        assert_eq!(map.get_key_value("Get"), Some((&"get", &3)));
        assert_eq!(
            fz_case_insensitive_ascii_string_set!({ "a", "A" }).iter().collect::<Vec<_>>(),
            [&"A"]
        );
    }

    #[test]
    fn no_keys() {
        fz_case_insensitive_ascii_string_map!(let map: EmptyMap<&'static str, i32>, {});
        assert_eq!(map.get("a"), None);
        fz_case_insensitive_ascii_string_set!(let set: EmptySet<&'static str>, {});
        assert!(!set.contains("a"));
    }

    #[test]
    fn other_keys() {
        let accept = "Accept".to_string();
        let map = fz_case_insensitive_ascii_string_map!({ accept.as_str(): 1, "ETag": 2, "Straße": 3 });
        assert_eq!(map, self::map());
        assert_eq!(fz_case_insensitive_ascii_string_set!({ accept.as_str(), "ETag", "Straße" }), set());
        assert_eq!(
            fz_case_insensitive_ascii_string_map!({ accept: 1, "ACCEPT".to_string(): 2 }).len(),
            1
        );

        let accept = "Accept";
        fz_case_insensitive_ascii_string_map!(let map: StrMap<&'static str, i32>, { accept: 1, "ETag": 2, "Straße": 3 });
        assert_eq!(map, self::map());
        fz_case_insensitive_ascii_string_set!(let set: BoxSet<Box<str>>, { accept, "ETag", "Straße" });
        assert_eq!(set, self::set());
    }

    #[test]
    #[should_panic(expected = "duplicate keys found")]
    fn different_spellings_of_a_generated_key_are_not_disjoint() {
        let _ = STATIC_MAP.clone().get_disjoint_mut(["ETag", "etag"]);
    }

    #[test]
    #[should_panic(expected = "duplicate keys found")]
    fn different_spellings_of_a_missing_generated_key_are_not_disjoint() {
        let _ = STATIC_MAP.clone().get_disjoint_mut(["missing", "MISSING"]);
    }

    #[test]
    #[should_panic(expected = "duplicate keys found")]
    fn different_spellings_of_borrowed_keys_are_not_disjoint() {
        let _ = STATIC_MAP.clone().get_disjoint_mut([&"missing", &"MISSING"]);
    }

    #[test]
    #[should_panic(expected = "duplicate keys found")]
    fn the_same_missing_key_is_not_disjoint_in_exact_generated_maps() {
        let mut map = fz_string_map!({ "a": 1, "b": 2, "c": 3, "d": 4, "e": 5 });
        let _ = map.get_disjoint_mut(["missing", "missing"]);
    }

    /// Documents what happens, since there's no way to prevent these comparisons.
    #[test]
    fn exact_maps_look_up_their_keys() {
        let lowercase = HashMap::from([("accept", 1), ("etag", 2), ("straße", 3)]);
        assert_eq!(FzStringMap::new_for_str(lowercase.into_iter().collect()), STATIC_MAP);
    }
}
