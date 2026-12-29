use crate::DefaultBuildHasher;
use crate::fz_maps::decl_macros::string_map_impls;
use crate::fz_maps::string_storage::StringStorage;
use crate::maps::decl_macros::{
    debug_trait_funcs, get_disjoint_mut_funcs, index_trait_funcs, len_trait_funcs, map_iteration_trait_funcs, map_query_trait_funcs,
};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::traits::{Len, Map, MapExtras, MapIteration, MapQuery};
use crate::utils::{IgnoreAsciiCase, LetterCase};
use core::array;
use core::fmt::{Debug, Formatter, Result};
use core::hash::BuildHasher;
use core::ops::Index;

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

/// A map optimized for fast read access with string keys, which ignores the case of ASCII letters.
///
/// Lookups find a key no matter which of its letters are in uppercase or lowercase. This suits keys such as the names of HTTP headers,
/// file extensions, or keywords.
///
/// ```
/// use frozen_collections_core::fz_maps::FzCaseInsensitiveAsciiStringMap;
///
/// let map = FzCaseInsensitiveAsciiStringMap::new(vec![("Content-Type", 1), ("ETag", 2)]);
///
/// assert_eq!(map.get("content-type"), Some(&1));
/// assert_eq!(map.get("CONTENT-TYPE"), Some(&1));
///
/// // keys are returned the way they were originally written
/// assert_eq!(map.get_key_value("etag"), Some((&"ETag".into(), &2)));
/// ```
///
/// # Which characters are the same
///
/// **Only the letters `A` to `Z` are the same as `a` to `z`.** Keys can contain any other characters, but those need to match exactly.
/// For example, `STRASSE` finds `strasse`, but `É` doesn't find `é`. This is also what
/// [`str::eq_ignore_ascii_case`](prim@str#method.eq_ignore_ascii_case) does.
///
/// Keys which only differ by the case of these letters are duplicates, so only the last one is kept.
///
/// # Comparing maps
///
/// Two of these maps are equal if they have the same entries, ignoring the case of the keys. There is no such comparison with other types of
/// maps. Those may still accept this type on the right-hand side of `==`, since they compare themselves with anything that implements
/// [`MapQuery`]. The result isn't meaningful unless the case of all keys is the same, so convert keys to lowercase first if it might differ.
///
#[doc = include_str!("../doc_snippets/about.md")]
#[derive(Clone)]
pub struct FzCaseInsensitiveAsciiStringMap<K, V, BH = DefaultBuildHasher> {
    storage: StringStorage<K, V, BH, IgnoreAsciiCase>,
}

impl<K, V, BH> FzCaseInsensitiveAsciiStringMap<K, V, BH>
where
    K: AsRef<str>,
{
    const fn same_keys(a: &str, b: &str) -> bool {
        a.eq_ignore_ascii_case(b)
    }

    #[inline]
    fn key_eq(key: &str, other: &K) -> bool {
        Self::bytes_eq(key.as_bytes(), other)
    }

    #[inline]
    fn bytes_eq(key: &[u8], other: &K) -> bool {
        IgnoreAsciiCase::eq(key, other.as_ref().as_bytes())
    }
}

string_map_impls!(FzCaseInsensitiveAsciiStringMap, where K: AsRef<str>,);

impl<K, KO, V, BH, BHO> PartialEq<FzCaseInsensitiveAsciiStringMap<KO, V, BHO>> for FzCaseInsensitiveAsciiStringMap<K, V, BH>
where
    K: AsRef<str>,
    KO: AsRef<str>,
    V: PartialEq,
    BHO: BuildHasher,
{
    fn eq(&self, other: &FzCaseInsensitiveAsciiStringMap<KO, V, BHO>) -> bool {
        self.len() == other.len() && self.iter().all(|(key, value)| other.get(key) == Some(value))
    }
}

impl<K, V, BH> Eq for FzCaseInsensitiveAsciiStringMap<K, V, BH>
where
    K: AsRef<str>,
    V: Eq,
    BH: BuildHasher,
{
}
