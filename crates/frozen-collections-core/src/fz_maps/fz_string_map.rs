use crate::DefaultBuildHasher;
use crate::fz_maps::decl_macros::string_map_impls;
use crate::fz_maps::string_storage::StringStorage;
use crate::maps::decl_macros::{
    debug_trait_funcs, get_disjoint_mut_funcs, index_trait_funcs, len_trait_funcs, map_iteration_trait_funcs, map_query_trait_funcs,
    partial_eq_trait_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{Len, Map, MapExtras, MapIteration, MapQuery};
use core::array;
use core::fmt::{Debug, Formatter, Result};
use core::hash::BuildHasher;
use core::ops::Index;
use equivalent::Equivalent;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

#[cfg(feature = "compact_str")]
use compact_str::CompactString;

#[cfg(feature = "serde")]
use {
    crate::maps::decl_macros::serialize_trait_funcs,
    crate::utils::cautious_capacity,
    core::marker::PhantomData,
    serde::de::{MapAccess, Visitor},
    serde::ser::SerializeMap,
    serde::{Deserialize, Deserializer, Serialize, Serializer},
};

/// A map optimized for fast read access with string keys.
///
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
#[derive(Clone)]
pub struct FzStringMap<K, V, BH = DefaultBuildHasher> {
    storage: StringStorage<K, V, BH>,
}

impl<K, V, BH> FzStringMap<K, V, BH> {
    fn same_keys(a: &str, b: &str) -> bool {
        a == b
    }

    #[inline]
    fn key_eq(key: &str, other: &K) -> bool
    where
        str: Equivalent<K>,
    {
        key.equivalent(other)
    }

    #[inline]
    fn bytes_eq(key: &[u8], other: &K) -> bool
    where
        K: AsRef<str>,
    {
        key == other.as_ref().as_bytes()
    }
}

string_map_impls!(FzStringMap, where str: Equivalent<K>,);

impl<K, V, MT, BH> PartialEq<MT> for FzStringMap<K, V, BH>
where
    V: PartialEq,
    MT: MapQuery<K, V>,
    BH: BuildHasher,
{
    partial_eq_trait_funcs!();
}

impl<K, V, BH> Eq for FzStringMap<K, V, BH>
where
    K: AsRef<str>,
    V: Eq,
    BH: BuildHasher,
    str: Equivalent<K>,
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{format, vec};

    #[cfg(not(feature = "std"))]
    use alloc::string::String;

    #[test]
    fn finds_all_kinds_of_keys() {
        let dashes = "-".repeat(30);
        let makers: [&dyn Fn(usize) -> String; 3] = [
            &|i| format!("{i}"),
            &|i| format!("{dashes}{i:04}"),
            // hashed whole
            &|i| format!("{}{dashes}{i:04}{dashes}{}", i % 2, i % 3),
        ];

        let len = if cfg!(miri) { 20 } else { 500 };
        for make in makers {
            let mut map = FzStringMap::new((0..len).map(|i| (make(i), i)).collect());
            assert_eq!(map.len(), len);
            for i in 0..len * 2 {
                let key = make(i);
                let mut value = (i < len).then_some(i);
                let entry = value.as_ref().map(|value| (key.clone().into_boxed_str(), *value));
                let entry = entry.as_ref().map(|x| (&x.0, &x.1));
                assert_eq!(map.get(&key), value.as_ref());
                assert_eq!(map.get_unlikely(&key), value.as_ref());
                assert_eq!(map.contains_key_unlikely(&key), value.is_some());
                assert_eq!(map.get_bytes(&key), value.as_ref());
                assert_eq!(map.get_key_value(&key), entry);
                assert_eq!(map.get_key_value_bytes(&key), entry);
                assert_eq!(map.contains_key(&key), value.is_some());
                assert_eq!(map.contains_key_bytes(&key), value.is_some());
                assert_eq!(map.get_mut(&key), value.as_mut());
                assert_eq!(map.get_bytes_mut(&key), value.as_mut());
            }

            let keys = [make(3), make(len), make(5)];
            assert_eq!(map.get_disjoint_mut(keys), [Some(&mut 3), None, Some(&mut 5)]);
        }
    }

    #[test]
    fn keeps_the_last_duplicate() {
        let map = FzStringMap::new(vec![("a", 1), ("b", 2), ("a", 3)]);
        assert_eq!(map.len(), 2);
        assert_eq!(map.get("a"), Some(&3));
        assert_eq!(map.get("b"), Some(&2));
    }

    /// Checks everything which depends on how entries are stored.
    fn check_storage<V>(compact: bool, len: usize, make_key: impl Fn(usize) -> String, make_value: impl Fn(usize) -> V)
    where
        V: Clone + Debug + PartialEq,
    {
        let expected: Vec<(Box<str>, V)> = (0..len).map(|i| (make_key(i).into_boxed_str(), make_value(i))).collect();
        let mut map = FzStringMap::new(expected.clone());
        assert_eq!(matches!(map.storage, StringStorage::Compact(..)), compact);
        assert_eq!(map.len(), len);
        assert_eq!(map.is_empty(), len == 0);
        assert_eq!(map.clone(), map);
        assert_eq!(map.storage.slots_mut().len(), if compact { len } else { 0 });
        assert_eq!(map.storage.pairs_mut().len(), if compact { 0 } else { len });

        // whatever the order, it is always the same one
        let entries: Vec<(Box<str>, V)> = map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        assert_eq!(entries.len(), len);
        assert!(expected.iter().all(|x| entries.contains(x)));
        assert!(map.keys().eq(entries.iter().map(|x| &x.0)));
        assert!(map.values().eq(entries.iter().map(|x| &x.1)));
        assert!(map.clone().into_iter().eq(entries.clone()));
        assert!(map.clone().into_keys().eq(entries.iter().map(|x| x.0.clone())));
        assert!(map.clone().into_values().eq(entries.iter().map(|x| x.1.clone())));

        // swap the values of pairs of entries in various ways
        let (pairs, _) = expected.as_chunks::<2>();
        for [(a, _), (b, _)] in pairs {
            let [x, missing, y] = map.get_disjoint_mut([&**a, "something else entirely", &**b]);
            assert!(missing.is_none());
            core::mem::swap(x.unwrap(), y.unwrap());
        }
        for [(a, x), (b, y)] in pairs {
            assert_eq!(map.get(a), Some(y));
            assert_eq!(map.get(b), Some(x));

            #[expect(unsafe_code, reason = "Tests an unsafe function")]
            // SAFETY: The keys are different.
            let [x, y] = unsafe { map.get_disjoint_unchecked_mut([a, b]) };
            core::mem::swap(x.unwrap(), y.unwrap());
        }

        for value in map.values_mut() {
            *value = make_value(1000);
        }
        assert!(map.values().all(|value| *value == make_value(1000)));

        for (key, value) in &mut map {
            *value = entries.iter().find(|x| x.0 == *key).expect("should be there").1.clone();
        }
        for (key, value) in &expected {
            assert_eq!(map.get(key), Some(value));
            assert_eq!(map.get_key_value(key), Some((key, value)));
        }
    }

    #[test]
    fn stores_values_of_any_size() {
        let lens: &[usize] = if cfg!(miri) { &[1, 6] } else { &[1, 2, 7, 50] };
        for &len in lens {
            let short = |i| format!("{i}");
            check_storage(true, len, short, |_| ());
            check_storage(true, len, short, |i| i % 2 == 0);
            check_storage(true, len, short, |i| i);
            check_storage(true, len, short, |i| format!("value {i}"));
            check_storage(true, len, short, |i| [i as u128; 2]);
            check_storage(false, len, short, |i| ([i as u128; 2], 1_u8));
            check_storage(false, len, short, |i| [i; 20]);
        }

        check_storage(false, 0, |i| format!("{i}"), |i| i);
    }

    #[test]
    fn stores_keys_of_any_length() {
        let len = if cfg!(miri) { 5 } else { 30 };
        for (compact, key_len) in [
            (true, 14),
            (true, 15),
            (false, 16),
            (false, 17),
            (false, 32),
            (false, 33),
            (false, 100),
        ] {
            check_storage(compact, len, |i| format!("{i:0key_len$}"), |i| i);
            check_storage(false, len, |i| format!("{i:0key_len$}"), |i| [i; 20]);

            // a single long key makes a difference
            check_storage(compact, key_len + 1, |i| "a".repeat(i), |i| i);
        }
    }

    #[test]
    #[should_panic(expected = "duplicate keys found")]
    fn rejects_duplicates_with_short_keys() {
        let _ = FzStringMap::new(vec![("a", 1)]).get_disjoint_mut(["a", "a"]);
    }

    #[test]
    #[should_panic(expected = "duplicate keys found")]
    fn rejects_duplicates_with_long_keys() {
        let key = "a".repeat(50);
        let _ = FzStringMap::new(vec![(&key, 1)]).get_disjoint_mut([&key, &key]);
    }

    #[test]
    fn drops_everything_once() {
        use alloc::rc::Rc;

        for key_len in [5, 50] {
            let value = Rc::new(());
            let make = || FzStringMap::new((0..10).map(|i| (format!("{i:0key_len$}"), Rc::clone(&value))).collect());
            let map = make();
            assert_eq!(Rc::strong_count(&value), 11);
            drop(map);
            assert_eq!(Rc::strong_count(&value), 1);

            let mut iter = make().into_iter();
            let _ = iter.next();
            assert_eq!(Rc::strong_count(&value), 10);
            drop(iter);
            drop(make().into_keys());
            drop(make().into_values());
            assert_eq!(Rc::strong_count(&value), 1);
        }
    }

    #[test]
    fn finds_bytes_which_are_not_text() {
        // stored lengths look like bytes, so these are the most likely ones to be mixed up
        let map = FzStringMap::new((0..=15).map(|len| ("\0".repeat(len), len)).collect());
        for len in 0..=16_u8 {
            for last in (0..=255).step_by(if cfg!(miri) { 51 } else { 1 }) {
                let mut key = vec![0; usize::from(len)];
                if let Some(x) = key.last_mut() {
                    *x = last;
                }
                let expected = (len < 16 && (len == 0 || last == 0)).then_some(usize::from(len));
                assert_eq!(map.get_bytes(&key), expected.as_ref(), "{len} {last}");
            }
        }
    }
}
