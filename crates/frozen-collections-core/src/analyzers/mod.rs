//! Logic to analyze collection input data to assess the best implementation choices.

pub(crate) use hash_code_analyzer::*;
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) use perfect_hash_finder::*;
pub(crate) use scalar_key_analyzer::*;
pub(crate) use slice_key_analyzer::*;
#[cfg(all(feature = "compact_str", any(feature = "emit", feature = "macros")))]
pub(crate) use string_key_analyzer::*;

mod hash_code_analyzer;
#[cfg(any(feature = "emit", feature = "macros"))]
mod perfect_hash_finder;
mod scalar_key_analyzer;
mod slice_key_analyzer;
#[cfg(all(feature = "compact_str", any(feature = "emit", feature = "macros")))]
mod string_key_analyzer;
