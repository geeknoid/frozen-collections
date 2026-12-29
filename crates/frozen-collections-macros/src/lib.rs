#![cfg_attr(coverage_nightly, feature(coverage_attribute))]
#![expect(missing_docs, reason = "This is an implementation crate, not a public API crate")]

//! Implementation crate for the frozen collections.
//!
//! <div class="warning">
//! This crate is an implementation detail of the `frozen_collections` crate.
//! This crate's API is therefore not stable and may change at any time. Please do not
//! use this crate directly and instead use the public API provided by the
//! `frozen_collections` crate.
//! </div>

use frozen_collections_core::macros::{MacroOptions, derive_scalar_macro, fz_scalar_map_macro, fz_scalar_set_macro};
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;

const MACRO_OPTIONS: MacroOptions = MacroOptions {
    use_compact_str: cfg!(feature = "compact_str"),
};

// Error branches of proc-macro entry points are verified by `compile_fail` doc tests
// in `crates/frozen-collections/src/lib.rs`, which run outside standard `llvm-cov` test targets.
#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_hash_map(item: TokenStream) -> TokenStream {
    MACRO_OPTIONS
        .fz_hash_map(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_hash_set(item: TokenStream) -> TokenStream {
    MACRO_OPTIONS
        .fz_hash_set(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_ordered_map(item: TokenStream) -> TokenStream {
    MACRO_OPTIONS
        .fz_ordered_map(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_ordered_set(item: TokenStream) -> TokenStream {
    MACRO_OPTIONS
        .fz_ordered_set(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_string_map(item: TokenStream) -> TokenStream {
    MACRO_OPTIONS
        .fz_string_map(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_case_insensitive_ascii_string_map(item: TokenStream) -> TokenStream {
    MACRO_OPTIONS
        .fz_case_insensitive_ascii_string_map(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_string_set(item: TokenStream) -> TokenStream {
    MACRO_OPTIONS
        .fz_string_set(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_case_insensitive_ascii_string_set(item: TokenStream) -> TokenStream {
    MACRO_OPTIONS
        .fz_case_insensitive_ascii_string_set(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_scalar_map(item: TokenStream) -> TokenStream {
    fz_scalar_map_macro(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro]
pub fn fz_scalar_set(item: TokenStream) -> TokenStream {
    fz_scalar_set_macro(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[proc_macro_derive(Scalar)]
pub fn derive_scalar(item: TokenStream) -> TokenStream {
    derive_scalar_macro(TokenStream2::from(item))
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}
