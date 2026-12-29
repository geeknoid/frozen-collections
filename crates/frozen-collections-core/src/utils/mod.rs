//! Utility functions and types for internal use.

pub(crate) use bit_ranks::*;
pub(crate) use bitvec::*;
#[cfg(feature = "serde")]
pub(crate) use cautious_capacity::cautious_capacity;
pub(crate) use dedup::*;
pub(crate) use eytzinger::*;
pub(crate) use hints::*;
pub(crate) use letter_case::*;
pub(crate) use ranged_eq::*;
pub(crate) use search_tree::SearchTree;
pub(crate) use string_types::*;

mod bit_ranks;
mod bitvec;
#[cfg(feature = "serde")]
mod cautious_capacity;
mod dedup;
mod eytzinger;
mod hints;
mod letter_case;
mod ranged_eq;
mod search_tree;
mod string_types;
