//! Implementation crate for the frozen collections.
//!
//! <div class="warning">
//! This crate is an implementation detail of the `frozen_collections` crate.
//! This crate's API is therefore not stable and may change at any time. Please do not
//! use this crate directly and instead use the public API provided by the
//! `frozen_collections` crate.
//! </div>

#![cfg_attr(not(any(test, feature = "std")), no_std)]

extern crate alloc;

mod analyzers;
mod default_build_hasher;
pub mod fz_maps;
pub mod fz_sets;
pub mod hash_tables;
pub mod hashers;
pub mod inline_maps;
pub mod inline_sets;
pub mod maps;
pub mod sets;
pub mod traits;
mod utils;

#[cfg(feature = "macros")]
pub mod macros;

#[cfg(any(feature = "emit", feature = "macros"))]
pub mod emit;

pub use default_build_hasher::DefaultBuildHasher;

#[cfg(feature = "compact_str")]
pub use compact_str::CompactString;

#[doc(hidden)]
pub use alloc::vec as __vec;
