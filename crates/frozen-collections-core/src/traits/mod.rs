//! Traits to support frozen collections.

pub(crate) use crate::traits::collection_magnitude::cm_to_usize;
pub use crate::traits::collection_magnitude::{CollectionMagnitude, LargeCollection, MediumCollection, SmallCollection};
pub use crate::traits::hasher::{Hasher, StrBytesHasher};
pub use crate::traits::key_eq::KeyEq;
pub(crate) use crate::traits::key_eq::impl_key_eq_using_equivalent;
pub use crate::traits::len::Len;
pub use crate::traits::map::Map;
pub use crate::traits::map_extras::MapExtras;
pub use crate::traits::map_iteration::MapIteration;
pub use crate::traits::map_query::MapQuery;
pub use crate::traits::scalar::{Scalar, lowest_discriminant};
pub use crate::traits::set::Set;
pub use crate::traits::set_extras::SetExtras;
pub use crate::traits::set_iteration::SetIteration;
pub use crate::traits::set_ops::SetOps;
pub use crate::traits::set_query::SetQuery;

mod collection_magnitude;
mod hasher;
mod key_eq;
mod len;
mod map;
mod map_extras;
mod map_iteration;
mod map_query;
mod scalar;
mod set;
mod set_extras;
mod set_iteration;
mod set_ops;
mod set_query;
