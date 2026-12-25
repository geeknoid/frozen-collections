//! Implementation of map extras.

use core::hash::{BuildHasher, Hash};

#[cfg(feature = "std")]
use {crate::maps::decl_macros::map_extras_trait_funcs, core::borrow::Borrow};

/// Extra abstractions for maps.
pub trait MapExtras<K, V, Q: ?Sized = K> {
    #[doc = include_str!("../doc_snippets/get_key_value.md")]
    #[must_use]
    fn get_key_value(&self, key: &Q) -> Option<(&K, &V)>;

    #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
    #[must_use]
    fn get_disjoint_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
    where
        Q: Eq;

    /// # Safety
    ///
    /// The caller must ensure that no two keys in `keys` refer to the same key.
    /// Using duplicate keys is undefined behavior.
    #[must_use]
    #[expect(unsafe_code, reason = "Unsafe trait method mirrors std/hashbrown get_disjoint_unchecked_mut")]
    unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N];
}

#[cfg(feature = "std")]
impl<K, V, Q, BH> MapExtras<K, V, Q> for std::collections::HashMap<K, V, BH>
where
    K: Hash + Eq + Borrow<Q>,
    Q: ?Sized + Hash + Eq,
    BH: BuildHasher,
{
    map_extras_trait_funcs!();
}

#[cfg(feature = "std")]
impl<K, V, Q> MapExtras<K, V, Q> for alloc::collections::BTreeMap<K, V>
where
    K: Ord + Borrow<Q>,
    Q: ?Sized + Ord,
{
    fn get_key_value(&self, key: &Q) -> Option<(&K, &V)> {
        self.get_key_value(key)
    }

    fn get_disjoint_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N] {
        if crate::utils::has_duplicates(&keys) {
            // #[gamma::skip(stmt.delete_call, tag = "equivalent", reason = "cold() is an empty branch-prediction hint with no observable behavior")]
            crate::utils::cold();
            #[expect(
                clippy::panic,
                reason = "Documented panic on duplicate keys matching std::collections::HashMap::get_disjoint_mut"
            )]
            {
                panic!("duplicate keys found");
            }
        }

        // SAFETY: We've validated that the caller isn't asking for duplicate keys.
        #[expect(unsafe_code, reason = "Keys verified disjoint above")]
        unsafe {
            self.get_disjoint_unchecked_mut(keys)
        }
    }

    #[expect(unsafe_code, reason = "Implements unsafe MapExtras trait method")]
    unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N] {
        let mut results: [Option<&mut V>; N] = core::array::from_fn(|_| None);
        let mut remaining = N;
        // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "Early exit for N == 0 is a performance optimization; iterating with empty keys produces the same empty results")]
        if remaining == 0 {
            return results;
        }
        // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "O(log n) fast path for N == 1 is a performance optimization with identical results")]
        // #[gamma::skip(literal.int_decrement, tag = "equivalent", reason = "N == 0 already returned above, so N == 0 is equivalent to skipping the O(log n) fast path")]
        if N == 1 {
            results[0] = self.get_mut(keys[0]);
            return results;
        }
        for (k, v) in self.iter_mut() {
            for (i, key) in keys.iter().enumerate() {
                if k.borrow() == *key {
                    results[i] = Some(v);
                    // #[gamma::skip(assign.sub_to_add, tag = "equivalent", reason = "Early exit once all N disjoint keys are found is a performance optimization with identical results")]
                    // #[gamma::skip(stmt.delete_assign, tag = "equivalent", reason = "Early exit once all N disjoint keys are found is a performance optimization with identical results")]
                    // #[gamma::skip(literal.int_decrement, tag = "equivalent", reason = "Early exit once all N disjoint keys are found is a performance optimization with identical results")]
                    remaining -= 1;
                    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "Early exit once all N disjoint keys are found is a performance optimization with identical results")]
                    if remaining == 0 {
                        return results;
                    }
                    break;
                }
            }
        }
        results
    }
}

impl<K, V, Q, BH> MapExtras<K, V, Q> for hashbrown::HashMap<K, V, BH>
where
    K: Hash + Eq,
    Q: ?Sized + Hash + hashbrown::Equivalent<K>,
    BH: BuildHasher,
{
    fn get_key_value(&self, key: &Q) -> Option<(&K, &V)> {
        self.get_key_value(key)
    }

    fn get_disjoint_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N] {
        self.get_disjoint_mut(keys)
    }

    #[expect(unsafe_code, reason = "Delegates to hashbrown::HashMap::get_disjoint_unchecked_mut")]
    unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N] {
        // SAFETY: This method is unsafe because it assumes that the keys are disjoint and valid.
        unsafe { self.get_disjoint_unchecked_mut(keys) }
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use alloc::collections::BTreeMap;

    #[test]
    fn btreemap_get_disjoint_mut_empty_and_single() {
        let mut map = BTreeMap::from([(1, 10), (2, 20), (3, 30)]);
        let empty: [Option<&mut i32>; 0] = MapExtras::get_disjoint_mut(&mut map, []);
        assert_eq!(empty.len(), 0);

        let [v] = MapExtras::get_disjoint_mut(&mut map, [&1]);
        assert_eq!(v.copied(), Some(10));

        let [missing] = MapExtras::get_disjoint_mut(&mut map, [&99]);
        assert_eq!(missing.copied(), None);
    }
}
