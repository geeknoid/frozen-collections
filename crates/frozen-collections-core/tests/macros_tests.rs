//! Tests for the implementation of the macros.

#![cfg(feature = "macros")]

mod derive_scalar_macro {
    use frozen_collections_core::macros::derive_scalar_macro;
    use quote::quote;

    #[test]
    fn basic() {
        let tokens = derive_scalar_macro(quote!(
            enum Color {
                Red,
                Green,
                Blue,
            }
        ))
        .unwrap()
        .to_string();

        assert!(tokens.contains("Color :: Red => 0usize"), "{tokens}");
        assert!(tokens.contains("Color :: Green => 1usize"), "{tokens}");
        assert!(tokens.contains("Color :: Blue => 2usize"), "{tokens}");
    }

    #[test]
    fn invalid_syntax() {
        let r = derive_scalar_macro(quote!(not valid rust syntax));
        _ = r.unwrap_err();
    }

    #[test]
    fn only_with_enums_and_structs() {
        let r = derive_scalar_macro(quote!(
            union Color {
                rgb: u32,
            }
        ));

        assert_eq!("Scalar can only be used with enums and structs", r.unwrap_err().to_string());
    }

    #[test]
    fn only_structs_with_one_field() {
        for tokens in [
            quote!(
                struct Color;
            ),
            quote!(
                struct Color {}
            ),
            quote!(
                struct Color(u8, u8);
            ),
            quote!(
                struct Color {
                    red: i32,
                    green: i32,
                    blue: i32,
                }
            ),
        ] {
            assert_eq!(
                "Scalar can only be used with structs that have exactly one field",
                derive_scalar_macro(tokens).unwrap_err().to_string()
            );
        }
    }

    #[test]
    fn structs_use_the_index_of_their_field() {
        let tuple = derive_scalar_macro(quote!(
            struct Id(u32);
        ));
        assert!(tuple.unwrap().to_string().contains(":: index (& { self . 0 })"));

        let named = derive_scalar_macro(quote!(
            struct Id {
                value: u32,
            }
        ));
        assert!(named.unwrap().to_string().contains(":: index (& { self . value })"));
    }

    #[test]
    fn only_generic_structs_get_bounds() {
        let plain = derive_scalar_macro(quote!(
            struct Id(u32);
        ));
        assert!(!plain.unwrap().to_string().contains("where"));

        let generic = derive_scalar_macro(quote!(
            struct Id<T: Copy>(T);
        ));
        assert!(
            generic.unwrap().to_string().contains(
                "for Id < T > where T : :: frozen_collections :: Scalar , Self : :: core :: cmp :: Ord + :: core :: marker :: Copy"
            )
        );
    }

    #[test]
    fn non_empty_enums() {
        let r = derive_scalar_macro(quote!(
            enum Color {}
        ));

        assert_eq!("Scalar can only be used with non-empty enums", r.unwrap_err().to_string());
    }

    #[test]
    fn only_unit_variants() {
        let r = derive_scalar_macro(quote!(
            enum Color {
                Red,
                Green(i32),
                Blue,
            }
        ));

        assert_eq!(
            "Scalar can only be used with enums that only contain unit variants",
            r.unwrap_err().to_string()
        );
    }

    #[test]
    fn discriminants_which_may_depend_on_the_target() {
        for (discriminant, expected) in [
            (quote!(2), false),
            (quote!(-2), false),
            (quote!(-(3 + 4 * 2)), false),
            (quote!(1 << 4), false),
            (quote!(1 << 30), false),
            (quote!(1 << 31), true),
            (quote!(1 << 32), true),
            (quote!(3 << 29), false),
            (quote!(4 << 29), true),
            (quote!(0x4000_0000_isize << 1), true),
            (quote!(0x8000_0000 << 0), true),
            (quote!(1 << (3 + 1)), true),
            (quote!((1 + 1) << 3), true),
            (quote!(1 + (1 << 31)), true),
            (quote!(LIMIT + 1), true),
            (quote!(1 + LIMIT), true),
            (quote!(256 >> 3), false),
            (quote!(b'A' as isize), false),
            (quote!('A' as isize), false),
            (quote!(b'A' as u8 as isize), true),
            (quote!(b'A' as Alias), true),
            (quote!(8 >> ((b'\xff' as core::ffi::c_char / 32) & 1)), true),
            (quote!(0xffff_ffff_u64 as isize), true),
            (quote!(isize::MAX), true),
            (quote!(-LIMIT), true),
            (quote!(!0), true),
            (quote!(1 << SHIFT), true),
            (quote!(SHIFT << 1), true),
            (quote!((LIMIT)), true),
            (quote!(LIMIT as isize), true),
            (quote!(size_of::<usize>()), true),
        ] {
            let tokens = derive_scalar_macro(quote!(
                enum Color {
                    Red,
                    Green = #discriminant,
                    Blue = 100,
                }
            ))
            .unwrap()
            .to_string();

            assert!(
                tokens.contains(&format!("TARGET_DEPENDENT_INDEX : bool = {expected}")),
                "{discriminant}: {tokens}"
            );
        }
    }

    #[test]
    fn unsigned_128_bit_discriminants() {
        for (attribute, expected) in [
            (quote!(), false),
            (quote!(#[doc(u128)]), false),
            (quote!(#[repr(i128)]), false),
            (quote!(#[repr(u64)]), false),
            (quote!(#[repr(u128)]), true),
            (quote!(#[repr(align(8), u128)]), true),
            (quote!(#[repr(align(8))] #[repr(u128)]), true),
        ] {
            let tokens = derive_scalar_macro(quote!(
                #attribute
                enum Color {
                    Red = 1,
                }
            ))
            .unwrap()
            .to_string();

            assert!(tokens.contains(&format!(", {expected}) }}")), "{attribute}: {tokens}");
        }
    }

    #[test]
    fn grouped_discriminants() {
        // This is how discriminants look when they come from a macro's arguments.
        for (discriminant, expected) in [(quote!(2), false), (quote!(LIMIT), true)] {
            let group = proc_macro2::Group::new(proc_macro2::Delimiter::None, discriminant);
            let tokens = derive_scalar_macro(quote!(
                enum Color {
                    Red = #group,
                }
            ))
            .unwrap()
            .to_string();

            assert!(tokens.contains(&format!("TARGET_DEPENDENT_INDEX : bool = {expected}")), "{tokens}");
        }
    }
}

mod macro_api {
    use frozen_collections_core::macros::{
        MacroOptions, fz_case_insensitive_ascii_string_map_macro, fz_case_insensitive_ascii_string_set_macro, fz_hash_set_macro,
        fz_ordered_set_macro, fz_scalar_map_macro, fz_scalar_set_macro, fz_string_map_macro, fz_string_set_macro,
    };
    use proc_macro2::Delimiter::Brace;
    use proc_macro2::{Group, TokenStream, TokenTree};
    use quote::{ToTokens, TokenStreamExt, quote};

    /// What macros use when there are fewer than 4 strings, and not all of them are literals.
    const SMALL_STRING_SET: &str = if cfg!(feature = "compact_str") {
        ":: FzStringSet"
    } else {
        ":: ScanSet"
    };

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
    fn character_and_byte_literals_use_lookup_tables() {
        for keys in [quote!({ 'b', 'a', 'c' }), quote!({ b'b', b'a', b'c' })] {
            let r = fz_scalar_set_macro(keys).unwrap().to_string();
            assert!(r.contains("InlineDenseScalarLookupSet"), "{r}");
            assert!(r.contains("97usize , 99usize"), "{r}");
        }

        for (ty, a, c) in [(quote!(char), quote!('a'), quote!('c')), (quote!(u8), quote!(b'a'), quote!(b'c'))] {
            let r = fz_scalar_map_macro(quote!(static M: MT<#ty, i32>, { #a: 11, #c: 22 }))
                .unwrap()
                .to_string();
            assert!(r.contains("InlineSparseScalarLookupMap"), "{r}");
            assert!(r.contains(&format!("({a} , 11) , ({c} , 22)")), "{r}");
            assert!(!r.contains("LazyLock"), "{r}");
        }
    }

    #[test]
    fn characters_dont_mix_with_other_types() {
        for keys in [quote!({ 'a', 1_u32 }), quote!({ 'a', b'b' }), quote!({ b'a', 1_i32 })] {
            assert_eq!(
                "incompatible scalar literal type",
                fz_scalar_set_macro(keys).unwrap_err().to_string()
            );
        }

        let r = fz_string_set_macro(quote!({ 'a', 'b' }));
        assert_eq!("string macro cannot contain scalar keys", r.unwrap_err().to_string());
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

        let r = fz_scalar_set_macro(s).expect("the input is valid");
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

        check_impl(SMALL_STRING_SET, quote!({ x, "2", "3", }));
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
    fn case_insensitive_strings() {
        fn check(expected: &str, unexpected: &str, keys: TokenStream) {
            let set = fz_case_insensitive_ascii_string_set_macro(keys).unwrap().to_string();
            assert!(set.contains(expected), "{set}");
            assert!(!set.contains(unexpected), "{set}");
        }

        // these compare keys without case, no matter how few there are
        check(":: CaseInsensitiveKeys :: < 1 , 1 ,", "ScanSet", quote!({ "a" }));
        check(":: CaseInsensitiveState", "StableState", quote!({ "Alpha", "Bravo" }));
        check(":: LengthHasher", "ScanSet", quote!({ "a", "Bb", "Ccc", "Dddd" }));

        // the last spelling is the only one left
        check("\"get\"", "\"GET\"", quote!({ "GET", "Post", "get" }));

        for keys in [quote!({ x }), quote!({ x, "2", "3", "4" })] {
            check(":: FzCaseInsensitiveAsciiStringSet", "FzStringSet", keys);
        }

        let map = fz_case_insensitive_ascii_string_map_macro(quote!({ "A": 1, "b": 2 })).unwrap();
        assert!(map.to_string().contains("CaseInsensitiveKeys"), "{map}");
        let map = fz_case_insensitive_ascii_string_map_macro(quote!({ x: 1, "b": 2 }))
            .unwrap()
            .to_string();
        assert!(
            map.contains(":: FzCaseInsensitiveAsciiStringMap") && map.contains("(x , 1)"),
            "{map}"
        );

        let compact = MacroOptions { use_compact_str: true };
        let set = compact
            .fz_case_insensitive_ascii_string_set(quote!({ x, "b" }))
            .unwrap()
            .to_string();
        assert!(set.contains("new_compact") && set.contains(":: CompactString"), "{set}");
        let map = compact
            .fz_case_insensitive_ascii_string_map(quote!({ x: 1, "b": 2 }))
            .unwrap()
            .to_string();
        assert!(map.contains("new_compact") && map.contains(":: CompactString"), "{map}");

        let regular = MacroOptions { use_compact_str: false };
        let set = regular
            .fz_case_insensitive_ascii_string_set(quote!({ x, "b" }))
            .unwrap()
            .to_string();
        assert!(set.contains(":: new (") && !set.contains("CompactString"), "{set}");

        // declared types stay what they are
        let map = compact
            .fz_case_insensitive_ascii_string_map(quote!(static M: MT<&'static str, i32>, { x: 1, "b": 2 }))
            .unwrap()
            .to_string();
        assert!(map.contains(":: from (") && !map.contains("CompactString"), "{map}");

        for r in [
            fz_case_insensitive_ascii_string_set_macro(quote!({ 1, 2 })),
            fz_case_insensitive_ascii_string_map_macro(quote!({ 'a': 2 })),
        ] {
            assert_eq!("string macro cannot contain scalar keys", r.unwrap_err().to_string());
        }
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

        check_impl(":: ScanSet", quote!({ Foo(1), Foo(2), Foo(3),}));
        check_impl(":: FzOrderedSet", quote!({ Foo(1), Foo(2), Foo(3), Foo(4) }));

        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7 }));
        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7, 8 }));

        check_impl(SMALL_STRING_SET, quote!({ x, "2", "3", }));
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

        check_impl(":: ScanSet", quote!({ Foo(1), }));
        check_impl(":: FzHashSet", quote!({ Foo(1), Foo(2), }));

        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7 }));
        check_impl(":: FzScalarSet", quote!({ x, 2, 3, 4, 5, 6, 7, 8 }));

        check_impl(SMALL_STRING_SET, quote!({ x, "2", "3", }));
        check_impl(":: FzStringSet", quote!({ x, "2", "3", "4" }));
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
            assert!(map_tokens.contains(":: ScanMap"), "{map_tokens}");
            assert!(map_tokens.contains(":: new ("), "{map_tokens}");
        }

        for set_tokens in [
            disabled.fz_string_set(quote!({ x, "a" })).unwrap().to_string(),
            disabled.fz_hash_set(quote!({ x, "a" })).unwrap().to_string(),
            disabled.fz_ordered_set(quote!({ x, "a" })).unwrap().to_string(),
        ] {
            assert!(!set_tokens.contains("CompactString"), "{set_tokens}");
            assert!(!set_tokens.contains("new_compact"), "{set_tokens}");
            assert!(set_tokens.contains(":: ScanSet"), "{set_tokens}");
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

    #[test]
    fn test_non_literal_scalar_set_is_built_directly() {
        let r = fz_scalar_set_macro(quote!({ x, 2, 3 })).unwrap().to_string();
        assert!(
            r.contains("FzScalarSet :: < _ > :: new (:: frozen_collections :: __vec ! [x , 2 , 3 ,])"),
            "{r}"
        );
        assert!(!r.contains("FzScalarMap"), "{r}");
    }
}
