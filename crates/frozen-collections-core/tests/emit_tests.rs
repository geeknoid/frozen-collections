//! Tests for the emitter used by build scripts.

#![cfg(feature = "emit")]

mod collection_emitter {
    use core::hash::Hash;
    use frozen_collections_core::emit::{CollectionEmitter, CollectionEntry};
    use frozen_collections_core::traits::Scalar;
    use quote::ToTokens;
    use syn::{Expr, parse_quote};

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_emit_string_map_compact_short_keys() {
        let entries = vec![
            CollectionEntry::map_entry("Hi".to_string(), parse_quote! { "Hi" }, parse_quote! { 1 }),
            CollectionEntry::map_entry("Lo".to_string(), parse_quote! { "Lo" }, parse_quote! { 2 }),
            CollectionEntry::map_entry("Go".to_string(), parse_quote! { "Go" }, parse_quote! { 3 }),
            CollectionEntry::map_entry("No".to_string(), parse_quote! { "No" }, parse_quote! { 4 }),
        ];
        let result = CollectionEmitter::new(&parse_quote! { &'static str })
            .value_type(&parse_quote! { i32 })
            .emit_string_collection(entries)
            .unwrap()
            .to_string();
        assert!(result.contains("CompactString"), "short keys should use CompactString: {result}");
    }

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_emit_string_set_compact_short_keys() {
        let entries = vec![
            CollectionEntry::set_entry("Hi".to_string(), parse_quote! { "Hi" }),
            CollectionEntry::set_entry("Lo".to_string(), parse_quote! { "Lo" }),
            CollectionEntry::set_entry("Go".to_string(), parse_quote! { "Go" }),
            CollectionEntry::set_entry("No".to_string(), parse_quote! { "No" }),
        ];
        let result = CollectionEmitter::new(&parse_quote! { &'static str })
            .emit_string_collection(entries)
            .unwrap()
            .to_string();
        assert!(result.contains("CompactString"), "short key set should use CompactString: {result}");
    }

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_emit_string_map_compact_long_keys() {
        let entries = vec![
            CollectionEntry::map_entry(
                "this_is_a_very_long_key_exceeding_limit_1".to_string(),
                parse_quote! { "k1" },
                parse_quote! { 1 },
            ),
            CollectionEntry::map_entry(
                "this_is_a_very_long_key_exceeding_limit_2".to_string(),
                parse_quote! { "k2" },
                parse_quote! { 2 },
            ),
            CollectionEntry::map_entry(
                "this_is_a_very_long_key_exceeding_limit_3".to_string(),
                parse_quote! { "k3" },
                parse_quote! { 3 },
            ),
            CollectionEntry::map_entry(
                "this_is_a_very_long_key_exceeding_limit_4".to_string(),
                parse_quote! { "k4" },
                parse_quote! { 4 },
            ),
        ];
        let result = CollectionEmitter::new(&parse_quote! { &'static str })
            .value_type(&parse_quote! { i32 })
            .emit_string_collection(entries)
            .unwrap()
            .to_string();
        assert!(
            !result.contains("CompactString"),
            "long keys should NOT use CompactString: {result}"
        );
    }

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_emit_string_map_const_keys_skips_compact() {
        let entries = vec![
            CollectionEntry::map_entry("Hi".to_string(), parse_quote! { "Hi" }, parse_quote! { 1 }),
            CollectionEntry::map_entry("Lo".to_string(), parse_quote! { "Lo" }, parse_quote! { 2 }),
            CollectionEntry::map_entry("Go".to_string(), parse_quote! { "Go" }, parse_quote! { 3 }),
            CollectionEntry::map_entry("No".to_string(), parse_quote! { "No" }, parse_quote! { 4 }),
        ];
        let result = CollectionEmitter::new(&parse_quote! { &'static str })
            .value_type(&parse_quote! { i32 })
            .const_keys(true)
            .const_values(true)
            .emit_string_collection(entries)
            .unwrap()
            .to_string();
        assert!(
            !result.contains("CompactString"),
            "const_keys=true should skip CompactString: {result}"
        );
    }

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_emit_string_map_compact_small_collection() {
        // < 4 entries triggers gen_inline_scan path
        let entries = vec![
            CollectionEntry::map_entry("A".to_string(), parse_quote! { "A" }, parse_quote! { 1 }),
            CollectionEntry::map_entry("B".to_string(), parse_quote! { "B" }, parse_quote! { 2 }),
        ];
        let result = CollectionEmitter::new(&parse_quote! { &'static str })
            .value_type(&parse_quote! { i32 })
            .emit_string_collection(entries)
            .unwrap()
            .to_string();
        assert!(
            result.contains("CompactString"),
            "small collection with short keys should use CompactString: {result}"
        );
        assert!(
            result.contains("InlineScanMap"),
            "small collection should use InlineScanMap: {result}"
        );
    }

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_emit_string_map_compact_empty_collection() {
        let entries: Vec<CollectionEntry<String>> = vec![];
        let result = CollectionEmitter::new(&parse_quote! { &'static str })
            .value_type(&parse_quote! { i32 })
            .emit_string_collection(entries)
            .unwrap()
            .to_string();
        assert!(
            result.contains("CompactString"),
            "empty collection should default to CompactString: {result}"
        );
    }

    #[cfg(feature = "compact_str")]
    #[test]
    fn test_emit_string_map_compact_wraps_key_exprs() {
        let entries = vec![
            CollectionEntry::map_entry("Hi".to_string(), parse_quote! { "Hi" }, parse_quote! { 1 }),
            CollectionEntry::map_entry("Lo".to_string(), parse_quote! { "Lo" }, parse_quote! { 2 }),
            CollectionEntry::map_entry("Go".to_string(), parse_quote! { "Go" }, parse_quote! { 3 }),
            CollectionEntry::map_entry("No".to_string(), parse_quote! { "No" }, parse_quote! { 4 }),
        ];
        let result = CollectionEmitter::new(&parse_quote! { &'static str })
            .value_type(&parse_quote! { i32 })
            .emit_string_collection(entries)
            .unwrap()
            .to_string();
        assert!(
            result.contains("CompactString :: from"),
            "key exprs should be wrapped in CompactString::from: {result}"
        );
    }

    #[test]
    fn test_clean_values_for_sets() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 });

        let hash_tokens = emitter
            .emit_hash_collection(vec![CollectionEntry::map_entry(1, parse_quote!(1), parse_quote!(999))])
            .unwrap()
            .to_string();
        assert!(!hash_tokens.contains("999") && hash_tokens.contains("()"), "{hash_tokens}");

        #[cfg(feature = "emit")]
        {
            let ordered_tokens = emitter
                .emit_ordered_collection(vec![CollectionEntry::map_entry(1, parse_quote!(1), parse_quote!(999))])
                .unwrap()
                .to_string();
            assert!(!ordered_tokens.contains("999") && ordered_tokens.contains("()"), "{ordered_tokens}");
        }

        let scalar_tokens = emitter
            .emit_scalar_collection(vec![CollectionEntry::map_entry(1, parse_quote!(1), parse_quote!(999))])
            .unwrap()
            .to_string();
        assert!(!scalar_tokens.contains("999") && scalar_tokens.contains("()"), "{scalar_tokens}");

        let str_emitter = CollectionEmitter::new(&parse_quote! { &'static str });
        let str_tokens = str_emitter
            .emit_string_collection(vec![CollectionEntry::map_entry(
                "a".to_string(),
                parse_quote!("a"),
                parse_quote!(999),
            )])
            .unwrap()
            .to_string();
        assert!(!str_tokens.contains("999") && str_tokens.contains("()"), "{str_tokens}");
    }

    #[test]
    fn test_visibility_rejected_for_non_static_collections() {
        let err = CollectionEmitter::new(&parse_quote! { i32 })
            .visibility(parse_quote! { pub })
            .emit_hash_collection(Vec::<CollectionEntry<i32>>::new())
            .unwrap_err();
        assert_eq!(err, "visibility is only allowed for static collections");

        let err = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("local_set")
            .visibility(parse_quote! { pub(crate) })
            .emit_hash_collection(Vec::<CollectionEntry<i32>>::new())
            .unwrap_err();
        assert_eq!(err, "visibility is only allowed for static collections");

        let ok = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("PUB_SET")
            .static_instance(true)
            .const_keys(true)
            .const_values(true)
            .visibility(parse_quote! { pub })
            .emit_hash_collection(Vec::<CollectionEntry<i32>>::new())
            .unwrap()
            .to_string();
        assert!(ok.contains("pub static PUB_SET"), "{ok}");
    }

    #[test]
    fn test_target_dependent_scalars_dont_use_lookup_tables() {
        fn emit<K: Scalar + ToTokens>(keys: &[K]) -> String {
            let entries = keys
                .iter()
                .map(|&key| CollectionEntry::set_entry(key, parse_quote!(#key)))
                .collect();
            CollectionEmitter::new(&parse_quote!(Key))
                .emit_scalar_collection(entries)
                .unwrap()
                .to_string()
        }

        assert!(emit(&[1_i32, 2, 3]).contains("InlineDenseScalarLookupSet"));
        assert!(emit(&[1_isize, 2, 3]).contains("InlineScanSet"));

        assert!(emit(&[1_i32, 2, 3, 4, 5, 6, 7, 9]).contains("InlineSparseScalarLookupSet"));
        let sparse = emit(&[1_isize, 2, 3, 4, 5, 6, 7, 9]);
        assert!(sparse.contains(":: ScalarHasher"), "{sparse}");
    }

    #[test]
    fn test_case_insensitive_strings() {
        let entry = |key: &str, value: i32| CollectionEntry::map_entry(key.to_string(), parse_quote!(#key), parse_quote!(#value));
        let entries = vec![entry("GET", 11), entry("Post", 22), entry("get", 33)];
        let emitter = CollectionEmitter::new(&parse_quote!(&'static str)).value_type(&parse_quote!(i32));
        let map = emitter.emit_case_insensitive_ascii_string_collection(entries).unwrap().to_string();
        assert!(map.contains("CaseInsensitiveKeys :: < 3 , 4 ,"), "{map}");
        assert!(
            map.contains("\"Post\"") && map.contains("\"get\"") && !map.contains("\"GET\""),
            "{map}"
        );
        assert!(map.contains("22") && map.contains("33") && !map.contains("11"), "{map}");

        let empty = emitter.emit_case_insensitive_ascii_string_collection(vec![]).unwrap().to_string();
        assert!(empty.contains("InlineScanMap"), "{empty}");
    }

    #[test]
    fn test_sets_have_larger_lookup_tables_than_maps() {
        fn emit(gap: i32, value: Option<&Expr>) -> String {
            let entries = (0..20)
                .map(|i| CollectionEntry::map_entry(i * gap, parse_quote!(KEY), value.cloned().unwrap_or_else(|| parse_quote!(()))))
                .collect();
            let mut emitter = CollectionEmitter::new(&parse_quote!(i32));
            if value.is_some() {
                emitter = emitter.value_type(&parse_quote!(i32));
            }
            emitter.emit_scalar_collection(entries).unwrap().to_string()
        }

        let value = parse_quote!(1);
        assert!(emit(9, Some(&value)).contains("InlineSparseScalarLookupMap"));
        assert!(!emit(50, Some(&value)).contains("InlineSparseScalarLookupMap"));
        assert!(emit(50, None).contains("InlineSparseScalarLookupSet"));
        assert!(!emit(70, None).contains("InlineSparseScalarLookupSet"));
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_perfect_hash_tables_replace_collisions() {
        fn scattered(i: u32) -> u32 {
            i.wrapping_mul(i).wrapping_mul(0x9E37_79B9) >> 1
        }

        fn scalars<K: Scalar>(make: impl Fn(u32) -> K) -> String {
            let entries = (1..=200)
                .map(|i| CollectionEntry::set_entry(make(scattered(i)), parse_quote!(KEY)))
                .collect();
            CollectionEmitter::new(&parse_quote!(Key))
                .emit_scalar_collection(entries)
                .unwrap()
                .to_string()
        }

        fn hashed<K: Hash + Eq>(len: u32, make: impl Fn(u32) -> K) -> String {
            let entries = (1..=len).map(|i| CollectionEntry::set_entry(make(i), parse_quote!(KEY))).collect();
            CollectionEmitter::new(&parse_quote!(Key))
                .emit_hash_collection(entries)
                .unwrap()
                .to_string()
        }

        // integers don't need any tags
        let numbers = scalars(|i| i);
        assert!(
            numbers.contains("InlinePerfectHashSet :: < Key , 200 , 128 , 0 , :: frozen_collections :: hashers :: InlineScalarMagicHasher"),
            "{numbers}"
        );

        // the layout would depend on the target
        let offsets = scalars(|i| isize::try_from(i).unwrap());
        assert!(
            offsets.contains("InlineHashSet ::") && offsets.contains(":: ScalarHasher"),
            "{offsets}"
        );

        // tags are for keys that take more than a single word
        let words = hashed(300, u64::from);
        assert!(words.contains("InlinePerfectHashSet :: < Key , 300 , 256 , 0 ,"), "{words}");
        let pairs = hashed(300, |i| (u64::from(i), 0_u8));
        assert!(pairs.contains("InlinePerfectHashSet :: < Key , 300 , 256 , 300 ,"), "{pairs}");

        // no need for anything special without collisions
        let few = hashed(20, u64::from);
        assert!(few.contains("InlineHashSetNoCollisions ::"), "{few}");

        // too many keys
        let many = hashed(10_001, u64::from);
        assert!(many.contains("InlineHashSet ::"));
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_perfect_hash_tables_for_strings() {
        let entries: Vec<_> = (0..300)
            .map(|i| CollectionEntry::map_entry(format!("{i}"), parse_quote!(KEY), parse_quote!(0)))
            .collect();
        let map = CollectionEmitter::new(&parse_quote!(Key))
            .value_type(&parse_quote!(u8))
            .const_keys(true)
            .const_values(true)
            .emit_string_collection(entries)
            .unwrap()
            .to_string();
        assert!(map.contains("InlinePerfectHashMap :: < Key , u8 , 300 , 256 , 300 ,"), "{map}");
        assert!(!map.contains("InlinePerfectHashSet"), "{map}");
    }
}

mod collection_entry {
    use frozen_collections_core::emit::CollectionEntry;
    use proc_macro2::TokenStream;
    use quote::ToTokens;
    use syn::{Expr, parse_quote};

    #[test]
    fn test_to_tokens() {
        let key_expr: Expr = parse_quote!(key);
        let value_expr: Expr = parse_quote!(value);
        let entry = CollectionEntry::map_entry("key", key_expr, value_expr);
        let mut tokens = TokenStream::new();
        entry.to_tokens(&mut tokens);

        assert_eq!(tokens.to_string(), "(key , value)");
    }

    #[test]
    fn test_debug() {
        let key = "key";
        let key_expr: Expr = parse_quote!(key);
        let value_expr: Expr = parse_quote!(value);
        let entry = CollectionEntry::map_entry(key, key_expr, value_expr);
        let debug_str = format!("{entry:?}");

        assert_eq!(debug_str, "CollectionEntry { key: \"key\", key_expr 'key', value_expr: 'value'}");
    }
}
