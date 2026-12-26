//! Specialized read-only set types.

pub use iterators::{Difference, Intersection, IntoIter, Iter, SymmetricDifference, Union};
pub(crate) use sparse_scalar_lookup_set::SparseScalarLookupSet;

pub(crate) mod decl_macros;
mod iterators;
mod sparse_scalar_lookup_set;
