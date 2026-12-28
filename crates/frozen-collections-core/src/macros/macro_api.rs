use crate::emit::CollectionEmitter;
use crate::macros::key_assessment::MacroKind;
use crate::macros::parsing::map::Map;
use crate::macros::parsing::set::Set;
use crate::macros::processor::process;
use proc_macro2::TokenStream;
use syn::parse2;

#[cfg(not(feature = "std"))]
use alloc::string::ToString;

/// Target-side feature configuration passed explicitly from proc-macro crates.
///
/// Passing this explicitly prevents host-side Cargo feature unification (for example,
/// enabling `emit` + `compact_str` only in `[build-dependencies]`) from leaking into
/// proc-macro expansions for targets that did not opt into `compact_str`.
#[derive(Clone, Copy, Debug)]
pub struct MacroOptions {
    /// Whether the target crate opted into `compact_str`.
    pub use_compact_str: bool,
}

impl MacroOptions {
    const DEFAULT: Self = Self {
        use_compact_str: cfg!(feature = "compact_str"),
    };

    /// Implementation logic for the `fz_hash_map!` macro.
    ///
    /// # Errors
    ///
    /// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
    /// which can't be used as a key, or if numeric literals have different types.
    pub fn fz_hash_map(self, args: TokenStream) -> syn::Result<TokenStream> {
        fz_map_macro(args, MacroKind::Hashed, self)
    }

    /// Implementation logic for the `fz_ordered_map!` macro.
    ///
    /// # Errors
    ///
    /// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
    /// which can't be used as a key, or if numeric literals have different types.
    pub fn fz_ordered_map(self, args: TokenStream) -> syn::Result<TokenStream> {
        fz_map_macro(args, MacroKind::Ordered, self)
    }

    /// Implementation logic for the `fz_string_map!` macro.
    ///
    /// # Errors
    ///
    /// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
    /// which can't be used as a key, if numeric literals have different types, or if any keys are literal numbers.
    pub fn fz_string_map(self, args: TokenStream) -> syn::Result<TokenStream> {
        fz_map_macro(args, MacroKind::String, self)
    }

    /// Implementation logic for the `fz_case_insensitive_ascii_string_map!` macro.
    ///
    /// # Errors
    ///
    /// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
    /// which can't be used as a key, if numeric literals have different types, or if any keys are literal numbers.
    pub fn fz_case_insensitive_ascii_string_map(self, args: TokenStream) -> syn::Result<TokenStream> {
        fz_map_macro(args, MacroKind::CaseInsensitiveAsciiString, self)
    }

    /// Implementation logic for the `fz_hash_set!` macro.
    ///
    /// # Errors
    ///
    /// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
    /// which can't be used as a key, or if numeric literals have different types.
    pub fn fz_hash_set(self, args: TokenStream) -> syn::Result<TokenStream> {
        fz_set_macro(args, MacroKind::Hashed, self)
    }

    /// Implementation logic for the `fz_ordered_set!` macro.
    ///
    /// # Errors
    ///
    /// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
    /// which can't be used as a key, or if numeric literals have different types.
    pub fn fz_ordered_set(self, args: TokenStream) -> syn::Result<TokenStream> {
        fz_set_macro(args, MacroKind::Ordered, self)
    }

    /// Implementation logic for the `fz_string_set!` macro.
    ///
    /// # Errors
    ///
    /// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
    /// which can't be used as a key, if numeric literals have different types, or if any keys are literal numbers.
    pub fn fz_string_set(self, args: TokenStream) -> syn::Result<TokenStream> {
        fz_set_macro(args, MacroKind::String, self)
    }

    /// Implementation logic for the `fz_case_insensitive_ascii_string_set!` macro.
    ///
    /// # Errors
    ///
    /// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
    /// which can't be used as a key, if numeric literals have different types, or if any keys are literal numbers.
    pub fn fz_case_insensitive_ascii_string_set(self, args: TokenStream) -> syn::Result<TokenStream> {
        fz_set_macro(args, MacroKind::CaseInsensitiveAsciiString, self)
    }
}

/// Implementation logic for the `fz_hash_map!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, or if numeric literals have different types.
pub fn fz_hash_map_macro(args: TokenStream) -> syn::Result<TokenStream> {
    MacroOptions::DEFAULT.fz_hash_map(args)
}

/// Implementation logic for the `fz_ordered_map!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, or if numeric literals have different types.
pub fn fz_ordered_map_macro(args: TokenStream) -> syn::Result<TokenStream> {
    MacroOptions::DEFAULT.fz_ordered_map(args)
}

/// Implementation logic for the `fz_string_map!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, if numeric literals have different types, or if any keys are literal numbers.
pub fn fz_string_map_macro(args: TokenStream) -> syn::Result<TokenStream> {
    MacroOptions::DEFAULT.fz_string_map(args)
}

/// Implementation logic for the `fz_case_insensitive_ascii_string_map!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, if numeric literals have different types, or if any keys are literal numbers.
pub fn fz_case_insensitive_ascii_string_map_macro(args: TokenStream) -> syn::Result<TokenStream> {
    MacroOptions::DEFAULT.fz_case_insensitive_ascii_string_map(args)
}

/// Implementation logic for the `fz_scalar_map!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, if numeric literals have different types, or if any keys are literal strings.
pub fn fz_scalar_map_macro(args: TokenStream) -> syn::Result<TokenStream> {
    fz_map_macro(args, MacroKind::Scalar, MacroOptions::DEFAULT)
}

/// Implementation logic for the `fz_hash_set!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, or if numeric literals have different types.
pub fn fz_hash_set_macro(args: TokenStream) -> syn::Result<TokenStream> {
    MacroOptions::DEFAULT.fz_hash_set(args)
}

/// Implementation logic for the `fz_ordered_set!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, or if numeric literals have different types.
pub fn fz_ordered_set_macro(args: TokenStream) -> syn::Result<TokenStream> {
    MacroOptions::DEFAULT.fz_ordered_set(args)
}

/// Implementation logic for the `fz_string_set!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, if numeric literals have different types, or if any keys are literal numbers.
pub fn fz_string_set_macro(args: TokenStream) -> syn::Result<TokenStream> {
    MacroOptions::DEFAULT.fz_string_set(args)
}

/// Implementation logic for the `fz_case_insensitive_ascii_string_set!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, if numeric literals have different types, or if any keys are literal numbers.
pub fn fz_case_insensitive_ascii_string_set_macro(args: TokenStream) -> syn::Result<TokenStream> {
    MacroOptions::DEFAULT.fz_case_insensitive_ascii_string_set(args)
}

/// Implementation logic for the `fz_scalar_set!` macro.
///
/// # Errors
///
/// Fails if the input is malformed, if it's empty and doesn't specify the types to use, if there's a literal
/// which can't be used as a key, if numeric literals have different types, or if any keys are literal strings.
pub fn fz_scalar_set_macro(args: TokenStream) -> syn::Result<TokenStream> {
    fz_set_macro(args, MacroKind::Scalar, MacroOptions::DEFAULT)
}

fn fz_map_macro(args: TokenStream, macro_kind: MacroKind, options: MacroOptions) -> syn::Result<TokenStream> {
    let input = parse2::<Map>(args)?;

    match input {
        Map::Short(map) => {
            let mut emitter = CollectionEmitter::new_with_inferred_types();
            emitter.use_compact_str = options.use_compact_str;
            process(map.payload, emitter, macro_kind)
        }
        Map::Long(map) => {
            let emitter = CollectionEmitter::new(&map.key_type)
                .value_type(&map.value_type)
                .alias_name(map.type_name.to_string().as_str())
                .symbol_name(map.var_name.to_string().as_str())
                .mutable(map.is_mutable)
                .static_instance(map.is_static)
                .visibility(map.visibility);

            process(map.payload, emitter, macro_kind)
        }
    }
}

fn fz_set_macro(args: TokenStream, macro_kind: MacroKind, options: MacroOptions) -> syn::Result<TokenStream> {
    let input = parse2::<Set>(args)?;

    match input {
        Set::Short(set) => {
            let mut emitter = CollectionEmitter::new_with_inferred_key_type();
            emitter.use_compact_str = options.use_compact_str;
            process(set.payload, emitter, macro_kind)
        }
        Set::Long(set) => {
            let emitter = CollectionEmitter::new(&set.value_type)
                .alias_name(set.type_name.to_string().as_str())
                .symbol_name(set.var_name.to_string().as_str())
                .mutable(set.is_mutable)
                .static_instance(set.is_static)
                .visibility(set.visibility);

            process(set.payload, emitter, macro_kind)
        }
    }
}
