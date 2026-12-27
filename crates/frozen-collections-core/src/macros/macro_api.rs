//! Implementation of macro api.

use crate::emit::CollectionEmitter;
use crate::macros::parsing::map::Map;
use crate::macros::parsing::set::Set;
use crate::macros::processor::{MacroKind, process};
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

#[cfg(test)]
mod tests {
    use super::*;
    use proc_macro2::Delimiter::Brace;
    use proc_macro2::{Group, TokenTree};
    use quote::{ToTokens, TokenStreamExt, quote};

    #[test]
    fn missing_static_in_map() {
        let r = fz_scalar_map_macro(quote!(
            pub Bar<i32, i43>, { 1 : 2, 2 : 3 }
        ));

        assert_eq!("expected `static`", r.unwrap_err().to_string());
    }

    #[test]
    fn no_entries() {
        let r = fz_scalar_set_macro(quote!({}));

        assert_eq!("no collection entries supplied", r.unwrap_err().to_string());
    }

    #[test]
    fn invalid_suffix() {
        let r = fz_scalar_set_macro(quote!(
            { 123iXXX, 234iXXX }
        ));

        assert_eq!("unknown suffix iXXX for scalar value", r.unwrap_err().to_string());
    }

    #[test]
    fn incompatible_literal_types() {
        let r = fz_scalar_set_macro(quote!(
            { 1i8, 2i16 }
        ));

        assert_eq!("incompatible scalar literal type", r.unwrap_err().to_string());
    }

    #[test]
    fn invalid_literal() {
        let r = fz_scalar_set_macro(quote!(
            { 123.0, 234.0 }
        ));

        assert_eq!("invalid literal, expecting a scalar or string value", r.unwrap_err().to_string());

        let r = fz_string_set_macro(quote!(
            { 1, 2 }
        ));

        assert_eq!("string macro cannot contain scalar keys", r.unwrap_err().to_string());

        let r = fz_scalar_set_macro(quote!(
            { "1", "2" }
        ));

        assert_eq!("scalar macro cannot contain string keys", r.unwrap_err().to_string());
    }

    #[test]
    fn missing_static_in_set() {
        let r = fz_scalar_set_macro(quote!(
            pub Bar<i32>, { 1, 2 }
        ));

        assert_eq!("expected `static`", r.unwrap_err().to_string());
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn magnitude() {
        test_magnitude(255, "SmallCollection");
        test_magnitude(256, "MediumCollection");
        test_magnitude(65535, "MediumCollection");
        test_magnitude(65536, "LargeCollection");
    }

    fn test_magnitude(count: i32, expected: &str) {
        let mut s = TokenStream::new();

        for i in 1..count {
            s.append_all(quote!(#i,));
        }

        // uses the only hash slot which is still free
        s.append_all(quote!(16777216));
        let s = TokenTree::Group(Group::new(Brace, s)).to_token_stream();

        let r = fz_scalar_set_macro(s).unwrap();
        assert!(r.to_string().contains(expected), "{}", expected);
    }

    #[test]
    fn test_selected_string_set_implementation_types() {
        fn check_impl(expected: &str, ts: TokenStream) {
            let r = fz_string_set_macro(ts).unwrap().to_string();
            assert!(r.contains(expected), "{r} doesn't contain {expected}");
        }

        check_impl(":: InlineScanSet", quote!({ "1", "2", "3", }));
        check_impl(":: InlineHashSet", quote!({ "1", "2", "3", "4" }));

        check_impl(":: BytesHasher", quote!({ "1", "2", "3", "4", "5", "6", "7" }));

        check_impl(
            ":: LengthHasher",
            quote!({ "1", "22", "333", "4444", "55555", "666666", "7777777" }),
        );

        check_impl(
            ":: InlineLeftRangeHasher",
            quote!({ "1111", "1112", "1113", "1114", "1115", "1116", "1117" }),
        );

        check_impl(":: FzStringSet", quote!({ x, "2", "3", }));
        check_impl(":: FzStringSet", quote!({ x, "2", "3", "4" }));

        check_impl(":: FzStringSet", quote!({ x, y, z, a, b, c, d }));

        // When compact_str is enabled, expression-key string collections use CompactString
        #[cfg(feature = "compact_str")]
        {
            fn check_compact(ts: TokenStream) {
                let r = fz_string_set_macro(ts).unwrap().to_string();
                assert!(r.contains("CompactString"), "{r} doesn't contain CompactString");
                assert!(r.contains("new_compact"), "expression-key set should use new_compact: {r}");
            }

            check_compact(quote!({ x, "2", "3", }));
            check_compact(quote!({ x, "2", "3", "4" }));
            check_compact(quote!({ x, y, z, a, b, c, d }));
        }
    }

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_selected_string_map_compact_str() {
        // Verify CompactString is used for expression-key string MAPS (not just sets)
        fn check_compact_map(ts: TokenStream) {
            let r = fz_string_map_macro(ts).unwrap().to_string();
            assert!(r.contains("CompactString"), "{r} doesn't contain CompactString");
            assert!(r.contains("new_compact"), "expression-key map should use new_compact: {r}");
        }

        check_compact_map(quote!({ x: 1, "2": 2, "3": 3 }));
        check_compact_map(quote!({ x: 1, "2": 2, "3": 3, "4": 4 }));
    }

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_literal_string_keys_no_compact_str() {
        // All-literal string keys use const_keys=true, so CompactString is NOT used
        let r = fz_string_set_macro(quote!({ "a", "b", "c", "d" })).unwrap().to_string();
        assert!(
            !r.contains("CompactString"),
            "literal string keys should not use CompactString: {r}"
        );

        let r = fz_string_map_macro(quote!({ "a": 1, "b": 2, "c": 3, "d": 4 })).unwrap().to_string();
        assert!(
            !r.contains("CompactString"),
            "literal string map keys should not use CompactString: {r}"
        );
    }

    #[test]
    fn test_selected_scalar_set_implementation_types() {
        fn check_impl(expected: &str, ts: TokenStream) {
            let r = fz_scalar_set_macro(ts).unwrap().to_string();
            assert!(r.contains(expected), "{r} doesn't contain {expected}");
        }

        check_impl(":: InlineDenseScalarLookupSet", quote!({ 1, 2, 3, }));
        check_impl(":: InlineSparseScalarLookupSet", quote!({ 1, 2, 3, 4, 6 }));
        check_impl(":: InlineScanSet", quote!({ 1, 2, 3, 4, 5, 60000, 70000 }));
        check_impl(":: InlineHashSet", quote!({ 1, 2, 3, 4, 5, 60000, 70000, 80000 }));

        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7 }));
        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7, 8 }));
    }

    #[test]
    fn test_selected_ordered_set_implementation_types() {
        fn check_impl(expected: &str, ts: TokenStream) {
            let r = fz_ordered_set_macro(ts).unwrap().to_string();
            assert!(r.contains(expected), "{r} doesn't contain {expected}");
        }

        check_impl(":: InlineDenseScalarLookupSet", quote!({ 1, 2, 3, }));
        check_impl(":: InlineSparseScalarLookupSet", quote!({ 1, 2, 3, 4, 6 }));
        check_impl(":: InlineScanSet", quote!({ 1, 2, 3, 4, 5, 60000, 70000 }));
        check_impl(":: InlineHashSet", quote!({ 1, 2, 3, 4, 5, 60000, 70000, 80000 }));

        check_impl(":: InlineScanSet", quote!({ "1", "2", "3", }));
        check_impl(":: InlineHashSet", quote!({ "1", "2", "3", "4" }));

        check_impl(":: FzOrderedSet", quote!({ Foo(1), Foo(2), Foo(3),}));
        check_impl(":: FzOrderedSet", quote!({ Foo(1), Foo(2), Foo(3), Foo(4) }));

        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7 }));
        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7, 8 }));

        check_impl(":: FzStringSet", quote!({ x, "2", "3", }));
        check_impl(":: FzStringSet", quote!({ x, "2", "3", "4" }));
    }

    #[test]
    fn test_selected_hash_set_implementation_types() {
        fn check_impl(expected: &str, ts: TokenStream) {
            let r = fz_hash_set_macro(ts).unwrap().to_string();
            assert!(r.contains(expected), "{r} doesn't contain {expected}");
        }

        check_impl(":: InlineDenseScalarLookupSet", quote!({ 1, 2, 3, }));
        check_impl(":: InlineSparseScalarLookupSet", quote!({ 1, 2, 3, 4, 6 }));
        check_impl(":: InlineScanSet", quote!({ 1, 2, 3, 4, 5, 60000, 70000 }));
        check_impl(":: InlineHashSet", quote!({ 1, 2, 3, 4, 5, 60000, 70000, 80000 }));

        check_impl(":: InlineScanSet", quote!({ "1", "2", "3", }));
        check_impl(":: InlineHashSet", quote!({ "1", "2", "3", "4" }));

        check_impl(":: FzHashSet", quote!({ Foo(1), Foo(2), Foo(3), }));
        check_impl(":: FzHashSet", quote!({ Foo(1), Foo(2), Foo(3), Foo(4) }));

        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7 }));
        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7, 8 }));

        check_impl(":: FzStringSet", quote!({ x, "2", "3", }));
        check_impl(":: FzStringSet", quote!({ x, "2", "3", "4" }));
    }

    #[test]
    fn test_non_literal_scalar_set_is_built_directly() {
        let r = fz_scalar_set_macro(quote!({ x, 2, 3 })).unwrap().to_string();
        assert!(
            r.contains("FzScalarSet :: < _ > :: new (:: frozen_collections :: __vec ! [x , 2 , 3 ,])"),
            "{r}"
        );
        assert!(!r.contains("FzScalarMap"), "{r}");
    }

    #[test]
    fn test_scalar_suffixes() {
        let r = fz_scalar_set_macro(quote!({ 1i8, 2, 3, 4, 5, 6 })).unwrap().to_string();
        assert!(r.contains("1i8"));

        let r = fz_scalar_set_macro(quote!({ 1, 2, 3, 4, 5, 6 })).unwrap().to_string();
        assert!(!r.contains("1i8"));
        assert!(r.contains("1i32"));
    }

    #[test]
    fn test_negated_and_grouped_literals() {
        // Negated signed suffixes and plain negative literals
        _ = fz_scalar_set_macro(quote!({ -5_i8, -4 })).unwrap();
        _ = fz_scalar_set_macro(quote!({ -5_i16, -4 })).unwrap();
        _ = fz_scalar_set_macro(quote!({ -5_i32, -4 })).unwrap();
        _ = fz_scalar_set_macro(quote!({ -5_i64, -4 })).unwrap();
        _ = fz_scalar_set_macro(quote!({ -5_isize, -4 })).unwrap();
        let r = fz_scalar_set_macro(quote!({ -2, -1 })).unwrap().to_string();
        assert!(r.contains("-2i32") || r.contains("- 2i32"));

        // Negated unsigned suffix is rejected
        let err = fz_scalar_set_macro(quote!({ -1_u8 })).unwrap_err().to_string();
        assert!(err.contains("cannot negate scalar literal with suffix u8"));

        // Negated non-literal expression and negated non-integer literal fall back to Expression
        _ = fz_scalar_set_macro(quote!({ -x, 1 })).unwrap();
        _ = fz_hash_set_macro(quote!({ -"a", x })).unwrap();

        // Invisible-delimiter `Expr::Group` wrapping negated literal and negated non-literal
        let grouped_neg_lit = TokenTree::Group(Group::new(proc_macro2::Delimiter::None, quote!(-3_i32)));
        let grouped_neg_expr = TokenTree::Group(Group::new(proc_macro2::Delimiter::None, quote!(-x)));
        _ = fz_scalar_set_macro(quote!({ #grouped_neg_lit, 1 })).unwrap();
        _ = fz_scalar_set_macro(quote!({ #grouped_neg_expr, 1 })).unwrap();

        // Empty non-inferred collection with conflicting static+mut triggers emitter error path
        let err = fz_hash_set_macro(quote!(static mut BAD: Foo<i32>, {})).unwrap_err().to_string();
        assert_ne!(err, "");

        // Literal string collection with conflicting static+mut triggers string emitter error path
        let err = fz_string_set_macro(quote!(static mut BAD: Foo<&str>, { "a", "b" }))
            .unwrap_err()
            .to_string();
        assert_ne!(err, "");
    }

    #[test]
    fn macro_options_control_compact_str_independently_of_host_feature() {
        let disabled = MacroOptions { use_compact_str: false };
        let enabled = MacroOptions { use_compact_str: true };

        for map_tokens in [
            disabled.fz_string_map(quote!({ x: 1, "a": 2 })).unwrap().to_string(),
            disabled.fz_hash_map(quote!({ x: 1, "a": 2 })).unwrap().to_string(),
            disabled.fz_ordered_map(quote!({ x: 1, "a": 2 })).unwrap().to_string(),
        ] {
            assert!(!map_tokens.contains("CompactString"), "{map_tokens}");
            assert!(!map_tokens.contains("new_compact"), "{map_tokens}");
            assert!(map_tokens.contains(":: new ("), "{map_tokens}");
        }

        for set_tokens in [
            disabled.fz_string_set(quote!({ x, "a" })).unwrap().to_string(),
            disabled.fz_hash_set(quote!({ x, "a" })).unwrap().to_string(),
            disabled.fz_ordered_set(quote!({ x, "a" })).unwrap().to_string(),
        ] {
            assert!(!set_tokens.contains("CompactString"), "{set_tokens}");
            assert!(!set_tokens.contains("new_compact"), "{set_tokens}");
            assert!(set_tokens.contains(":: new ("), "{set_tokens}");
        }

        for map_tokens in [
            enabled.fz_string_map(quote!({ x: 1, "a": 2 })).unwrap().to_string(),
            enabled.fz_hash_map(quote!({ x: 1, "a": 2 })).unwrap().to_string(),
            enabled.fz_ordered_map(quote!({ x: 1, "a": 2 })).unwrap().to_string(),
        ] {
            assert!(map_tokens.contains("CompactString"), "{map_tokens}");
            assert!(map_tokens.contains("new_compact"), "{map_tokens}");
        }

        for set_tokens in [
            enabled.fz_string_set(quote!({ x, "a" })).unwrap().to_string(),
            enabled.fz_hash_set(quote!({ x, "a" })).unwrap().to_string(),
            enabled.fz_ordered_set(quote!({ x, "a" })).unwrap().to_string(),
        ] {
            assert!(set_tokens.contains("CompactString"), "{set_tokens}");
            assert!(set_tokens.contains("new_compact"), "{set_tokens}");
        }
    }
}
