use crate::DefaultBuildHasher;
use crate::fz_maps::FzCaseInsensitiveAsciiStringMap;
use crate::fz_sets::decl_macros::string_set_impls;
use crate::maps::decl_macros::len_trait_funcs;
use crate::sets::decl_macros::{debug_trait_funcs, set_query_trait_funcs};
use crate::sets::{IntoIter, Iter};
use crate::traits::{Len, Set, SetExtras, SetIteration, SetOps, SetQuery};
use core::fmt::Debug;
use core::hash::{BuildHasher, Hash};
use core::ops::{BitAnd, BitOr, BitXor, Sub};

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

#[cfg(feature = "compact_str")]
use compact_str::CompactString;

#[cfg(feature = "serde")]
use {
    crate::sets::decl_macros::serialize_trait_funcs,
    crate::utils::cautious_capacity,
    core::fmt::{self, Formatter},
    core::marker::PhantomData,
    serde::de::{SeqAccess, Visitor},
    serde::ser::SerializeSeq,
    serde::{Deserialize, Deserializer, Serialize, Serializer},
};

#[cfg(not(feature = "std"))]
use alloc::boxed::Box;

/// A set optimized for fast read access with string values, which ignores the case of ASCII letters.
///
/// Lookups find a value no matter which of its letters are in uppercase or lowercase. This suits values such as the names of HTTP headers,
/// file extensions, or keywords.
///
/// ```
/// use frozen_collections_core::fz_sets::FzCaseInsensitiveAsciiStringSet;
///
/// let set = FzCaseInsensitiveAsciiStringSet::new(vec!["Content-Type", "ETag"]);
///
/// assert!(set.contains("content-type"));
/// assert!(set.contains("CONTENT-TYPE"));
///
/// // values are returned the way they were originally written
/// assert_eq!(set.get("etag"), Some(&"ETag".into()));
/// ```
///
/// # Which characters are the same
///
/// **Only the letters `A` to `Z` are the same as `a` to `z`.** Values can contain any other characters, but those need to match exactly.
/// For example, `STRASSE` finds `strasse`, but `É` doesn't find `é`. This is also what
/// [`str::eq_ignore_ascii_case`](prim@str#method.eq_ignore_ascii_case) does.
///
/// Values which only differ by the case of these letters are duplicates, so only the last one is kept.
///
/// # Comparing and combining sets
///
/// Two of these sets are equal if they have the same values, ignoring case. There is no such comparison with other types of sets. Those may
/// still accept this type on the right-hand side of `==`, since they compare themselves with anything that implements [`SetQuery`]. The
/// result isn't meaningful unless the case of all values is the same.
///
/// The same goes for operations such as [`union`](SetOps::union) and [`difference`](SetOps::difference). They ignore case if both sets do, and
/// return each value the way it's written in either of them. Combining this type with a set that doesn't ignore case gives results
/// which depend on the order of the two.
///
#[doc = include_str!("../doc_snippets/about.md")]
#[derive(Clone)]
pub struct FzCaseInsensitiveAsciiStringSet<T, BH = DefaultBuildHasher> {
    map: FzCaseInsensitiveAsciiStringMap<T, (), BH>,
}

string_set_impls!(FzCaseInsensitiveAsciiStringSet, FzCaseInsensitiveAsciiStringMap, where T: AsRef<str>,);

impl<T, TO, BH, BHO> PartialEq<FzCaseInsensitiveAsciiStringSet<TO, BHO>> for FzCaseInsensitiveAsciiStringSet<T, BH>
where
    T: AsRef<str>,
    TO: AsRef<str>,
    BHO: BuildHasher,
{
    fn eq(&self, other: &FzCaseInsensitiveAsciiStringSet<TO, BHO>) -> bool {
        self.map == other.map
    }
}

impl<T, BH> Eq for FzCaseInsensitiveAsciiStringSet<T, BH>
where
    T: AsRef<str>,
    BH: BuildHasher,
{
}
