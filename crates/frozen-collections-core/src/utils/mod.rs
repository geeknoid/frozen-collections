//! Utility functions and types for internal use.

pub(crate) use bitvec::*;
pub(crate) use btree::*;
#[cfg(feature = "serde")]
pub(crate) use cautious_capacity::cautious_capacity;
pub(crate) use dedup::*;
pub(crate) use eytzinger::*;
pub(crate) use hints::*;
pub(crate) use ranged_eq::*;
pub(crate) use string_types::*;

mod bitvec;
mod btree;
#[cfg(feature = "serde")]
mod cautious_capacity;
mod dedup;
mod eytzinger;
mod hints;
mod ranged_eq;
mod string_types;
