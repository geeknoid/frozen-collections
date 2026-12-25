//! Specialized read-only set types.

pub use iterators::{Difference, Intersection, IntoIter, Iter, SymmetricDifference, Union};

pub(crate) mod decl_macros;
mod iterators;
