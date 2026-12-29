use crate::DefaultBuildHasher;
use crate::fz_maps::FzStringMap;
use crate::fz_sets::decl_macros::string_set_impls;
use crate::maps::decl_macros::len_trait_funcs;
use crate::sets::decl_macros::{debug_trait_funcs, partial_eq_trait_funcs, set_query_trait_funcs};
use crate::sets::{IntoIter, Iter};
use crate::traits::{Len, Set, SetExtras, SetIteration, SetOps, SetQuery};
use core::fmt::Debug;
use core::hash::{BuildHasher, Hash};
use core::ops::{BitAnd, BitOr, BitXor, Sub};
use equivalent::Equivalent;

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

/// A set optimized for fast read access with string values.
///
#[doc = include_str!("../doc_snippets/about.md")]
#[doc = include_str!("../doc_snippets/hash_warning.md")]
#[derive(Clone)]
pub struct FzStringSet<T, BH = DefaultBuildHasher> {
    map: FzStringMap<T, (), BH>,
}

string_set_impls!(FzStringSet, FzStringMap, where str: Equivalent<T>,);

impl<T, ST, BH> PartialEq<ST> for FzStringSet<T, BH>
where
    ST: SetQuery<T>,
    BH: BuildHasher + Default,
{
    partial_eq_trait_funcs!();
}

impl<T, BH> Eq for FzStringSet<T, BH>
where
    T: AsRef<str>,
    BH: BuildHasher + Default,
    str: Equivalent<T>,
{
}
