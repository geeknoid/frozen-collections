//! Logic to analyze collection input data to assess the best implementation choices.

#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) use byte_positions_finder::*;
pub(crate) use hash_code_analyzer::*;
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) use perfect_hash_finder::*;
pub(crate) use scalar_key_analyzer::*;
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) use scalar_magic_finder::*;
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) use slice_key_analyzer::*;
#[cfg(all(feature = "compact_str", any(feature = "emit", feature = "macros")))]
pub(crate) use string_key_analyzer::*;

#[cfg(any(feature = "emit", feature = "macros", test))]
mod byte_positions_finder;
mod hash_code_analyzer;
#[cfg(any(feature = "emit", feature = "macros", test))]
mod perfect_hash_finder;
mod scalar_key_analyzer;
#[cfg(any(feature = "emit", feature = "macros", test))]
mod scalar_magic_finder;
#[cfg(any(feature = "emit", feature = "macros", test))]
mod slice_key_analyzer;
#[cfg(all(feature = "compact_str", any(feature = "emit", feature = "macros")))]
mod string_key_analyzer;
