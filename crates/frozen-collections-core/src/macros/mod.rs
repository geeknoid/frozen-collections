//! Implementation logic for frozen collection macros.

pub use derive_scalar_macro::derive_scalar_macro;
pub use macro_api::{
    MacroOptions, fz_case_insensitive_ascii_string_map_macro, fz_case_insensitive_ascii_string_set_macro, fz_hash_map_macro,
    fz_hash_set_macro, fz_ordered_map_macro, fz_ordered_set_macro, fz_scalar_map_macro, fz_scalar_set_macro, fz_string_map_macro,
    fz_string_set_macro,
};

mod derive_scalar_macro;
mod key_assessment;
mod macro_api;
mod parsing;
mod processor;
