#![expect(missing_docs, reason = "Integration tests do not require rustdoc comments")]
#![cfg(feature = "emit")]

use frozen_collections::emit::{CollectionEmitter, CollectionEntry};
use syn::parse_quote;

fn str_entries() -> Vec<CollectionEntry<String>> {
    vec![
        CollectionEntry::map_entry("Hello".to_string(), parse_quote! { "Hello" }, parse_quote! { 1 }),
        CollectionEntry::map_entry("World".to_string(), parse_quote! { "World" }, parse_quote! { 2 }),
        CollectionEntry::map_entry("Rust".to_string(), parse_quote! { "Rust" }, parse_quote! { 3 }),
        CollectionEntry::map_entry("Frozen".to_string(), parse_quote! { "Frozen" }, parse_quote! { 4 }),
        CollectionEntry::map_entry("Collections".to_string(), parse_quote! { "Collections" }, parse_quote! { 5 }),
    ]
}

fn hash_entries() -> Vec<CollectionEntry<&'static str>> {
    vec![
        CollectionEntry::map_entry("Hello", parse_quote! { "Hello" }, parse_quote! { 1 }),
        CollectionEntry::map_entry("World", parse_quote! { "World" }, parse_quote! { 2 }),
        CollectionEntry::map_entry("Rust", parse_quote! { "Rust" }, parse_quote! { 3 }),
        CollectionEntry::map_entry("Frozen", parse_quote! { "Frozen" }, parse_quote! { 4 }),
        CollectionEntry::map_entry("Collections", parse_quote! { "Collections" }, parse_quote! { 5 }),
    ]
}

fn small_hash_entries() -> Vec<CollectionEntry<&'static str>> {
    vec![
        CollectionEntry::map_entry("A", parse_quote! { "A" }, parse_quote! { 1 }),
        CollectionEntry::map_entry("B", parse_quote! { "B" }, parse_quote! { 2 }),
    ]
}

fn scalar_entries() -> Vec<CollectionEntry<i32>> {
    vec![
        CollectionEntry::map_entry(1, parse_quote! { 1 }, parse_quote! { "one" }),
        CollectionEntry::map_entry(2, parse_quote! { 2 }, parse_quote! { "two" }),
        CollectionEntry::map_entry(3, parse_quote! { 3 }, parse_quote! { "three" }),
        CollectionEntry::map_entry(4, parse_quote! { 4 }, parse_quote! { "four" }),
        CollectionEntry::map_entry(5, parse_quote! { 5 }, parse_quote! { "five" }),
        CollectionEntry::map_entry(6, parse_quote! { 6 }, parse_quote! { "six" }),
        CollectionEntry::map_entry(7, parse_quote! { 7 }, parse_quote! { "seven" }),
        CollectionEntry::map_entry(8, parse_quote! { 8 }, parse_quote! { "eight" }),
        CollectionEntry::map_entry(9, parse_quote! { 9 }, parse_quote! { "nine" }),
        CollectionEntry::map_entry(10, parse_quote! { 10 }, parse_quote! { "ten" }),
    ]
}

fn dense_scalar_entries() -> Vec<CollectionEntry<i32>> {
    vec![
        CollectionEntry::map_entry(0, parse_quote! { 0 }, parse_quote! { "zero" }),
        CollectionEntry::map_entry(1, parse_quote! { 1 }, parse_quote! { "one" }),
        CollectionEntry::map_entry(2, parse_quote! { 2 }, parse_quote! { "two" }),
        CollectionEntry::map_entry(3, parse_quote! { 3 }, parse_quote! { "three" }),
        CollectionEntry::map_entry(4, parse_quote! { 4 }, parse_quote! { "four" }),
    ]
}

fn ordered_entries() -> Vec<CollectionEntry<i32>> {
    vec![
        CollectionEntry::map_entry(10, parse_quote! { 10 }, parse_quote! { "ten" }),
        CollectionEntry::map_entry(20, parse_quote! { 20 }, parse_quote! { "twenty" }),
        CollectionEntry::map_entry(30, parse_quote! { 30 }, parse_quote! { "thirty" }),
        CollectionEntry::map_entry(40, parse_quote! { 40 }, parse_quote! { "forty" }),
        CollectionEntry::map_entry(50, parse_quote! { 50 }, parse_quote! { "fifty" }),
    ]
}

fn set_entries() -> Vec<CollectionEntry<&'static str>> {
    vec![
        CollectionEntry::set_entry("Alpha", parse_quote! { "Alpha" }),
        CollectionEntry::set_entry("Beta", parse_quote! { "Beta" }),
        CollectionEntry::set_entry("Gamma", parse_quote! { "Gamma" }),
        CollectionEntry::set_entry("Delta", parse_quote! { "Delta" }),
        CollectionEntry::set_entry("Epsilon", parse_quote! { "Epsilon" }),
    ]
}

// --- Hash collection tests ---

#[test]
fn emit_hash_map_expression() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert_ne!(tokens, "");
}

#[test]
fn emit_hash_map_let_binding() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("my_map")
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("my_map"));
}

#[test]
fn emit_hash_map_let_mut_binding() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("my_map")
        .mutable(true)
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("mut"));
    assert!(tokens.contains("my_map"));
}

#[test]
fn emit_hash_map_static_const() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("MY_MAP")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("MY_MAP"));
    assert!(tokens.contains("static"));
}

#[test]
fn emit_hash_map_static_lazy() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("MY_MAP")
        .static_instance(true)
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("MY_MAP"));
    assert!(tokens.contains("LazyLock"));
}

#[test]
fn emit_hash_map_with_alias() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("MY_MAP")
        .alias_name("MyMap")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("MyMap"));
    assert!(tokens.contains("MY_MAP"));
}

#[test]
fn emit_hash_map_with_alias_lazy() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("MY_MAP")
        .alias_name("MyMap")
        .static_instance(true)
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("MyMap"));
    assert!(tokens.contains("LazyLock"));
}

#[test]
fn emit_hash_map_let_with_alias() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("my_map")
        .alias_name("MyMap")
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("MyMap"));
    assert!(tokens.contains("my_map"));
}

#[test]
fn emit_small_hash_map_uses_scan() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .emit_hash_collection(small_hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("InlineScanMap"));
}

#[test]
fn emit_hash_set() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str }).emit_hash_collection(set_entries());
    let tokens = result.unwrap().to_string();
    assert_ne!(tokens, "");
}

// --- Scalar collection tests ---

#[test]
fn emit_scalar_map() {
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { &'static str })
        .symbol_name("SCALAR_MAP")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_scalar_collection(scalar_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("SCALAR_MAP"));
}

#[test]
fn emit_dense_scalar_map() {
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { &'static str })
        .symbol_name("DENSE_MAP")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_scalar_collection(dense_scalar_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("DENSE_MAP"));
    assert!(tokens.contains("DenseScalarLookup"));
}

#[test]
fn emit_scalar_set() {
    let entries = vec![
        CollectionEntry::set_entry(1, parse_quote! { 1 }),
        CollectionEntry::set_entry(2, parse_quote! { 2 }),
        CollectionEntry::set_entry(3, parse_quote! { 3 }),
        CollectionEntry::set_entry(4, parse_quote! { 4 }),
        CollectionEntry::set_entry(5, parse_quote! { 5 }),
    ];

    let result = CollectionEmitter::new(&parse_quote! { i32 }).emit_scalar_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    let text = tokens.to_string();
    assert!(text.contains("InlineDenseScalarLookupSet"));
    assert!(text.contains('5'));
}

// --- String collection tests ---

#[test]
fn emit_string_map() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("STRING_MAP")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_string_collection(str_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("STRING_MAP"));
}

#[test]
fn emit_string_set() {
    let entries = vec![
        CollectionEntry::set_entry("Hello".to_string(), parse_quote! { "Hello" }),
        CollectionEntry::set_entry("World".to_string(), parse_quote! { "World" }),
        CollectionEntry::set_entry("Rust".to_string(), parse_quote! { "Rust" }),
        CollectionEntry::set_entry("Frozen".to_string(), parse_quote! { "Frozen" }),
        CollectionEntry::set_entry("Collections".to_string(), parse_quote! { "Collections" }),
    ];

    let result = CollectionEmitter::new(&parse_quote! { &'static str }).emit_string_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    let text = tokens.to_string();
    assert!(text.contains("InlineHashSet"));
    assert!(text.contains("\"Collections\""));
}

// --- Ordered collection tests ---

#[test]
fn emit_ordered_map() {
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { &'static str })
        .symbol_name("ORDERED_MAP")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_ordered_collection(ordered_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("ORDERED_MAP"));
    assert!(tokens.contains("Eytzinger"));
}

#[test]
fn emit_small_ordered_map_uses_scan() {
    let entries = vec![
        CollectionEntry::map_entry(1, parse_quote! { 1 }, parse_quote! { "one" }),
        CollectionEntry::map_entry(2, parse_quote! { 2 }, parse_quote! { "two" }),
    ];

    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { &'static str })
        .emit_ordered_collection(entries);
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("InlineScanMap"));
}

#[test]
fn emit_ordered_set() {
    let entries = vec![
        CollectionEntry::set_entry(10, parse_quote! { 10 }),
        CollectionEntry::set_entry(20, parse_quote! { 20 }),
        CollectionEntry::set_entry(30, parse_quote! { 30 }),
        CollectionEntry::set_entry(40, parse_quote! { 40 }),
        CollectionEntry::set_entry(50, parse_quote! { 50 }),
    ];

    let result = CollectionEmitter::new(&parse_quote! { i32 }).emit_ordered_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    let text = tokens.to_string();
    assert!(text.contains("InlineEytzingerSearchSet"));
    assert!(text.contains("50"));
}

// --- Empty collection tests ---

#[test]
fn emit_empty_hash_map() {
    let entries: Vec<CollectionEntry<&str>> = vec![];
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .emit_hash_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    assert!(tokens.to_string().contains("InlineScanMap"));
}

#[test]
fn emit_empty_scalar_map() {
    let entries: Vec<CollectionEntry<i32>> = vec![];
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { &'static str })
        .emit_scalar_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    assert!(tokens.to_string().contains("InlineScanMap"));
}

#[test]
fn emit_empty_string_map() {
    let entries: Vec<CollectionEntry<String>> = vec![];
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .emit_string_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    assert!(tokens.to_string().contains("InlineScanMap"));
}

#[test]
fn emit_empty_ordered_map() {
    let entries: Vec<CollectionEntry<i32>> = vec![];
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { &'static str })
        .emit_ordered_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    assert!(tokens.to_string().contains("InlineScanMap"));
}

// --- Single entry tests ---

#[test]
fn emit_single_entry_hash_map() {
    let entries = vec![CollectionEntry::map_entry("only", parse_quote! { "only" }, parse_quote! { 42 })];
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .emit_hash_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    let text = tokens.to_string();
    assert!(text.contains("\"only\""));
    assert!(text.contains("42"));
}

#[test]
fn emit_single_entry_scalar_map() {
    let entries = vec![CollectionEntry::map_entry(42, parse_quote! { 42 }, parse_quote! { "answer" })];
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { &'static str })
        .emit_scalar_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    let text = tokens.to_string();
    assert!(text.contains("42"));
    assert!(text.contains("\"answer\""));
}

// --- Duplicate entry tests ---

#[test]
fn emit_hash_map_deduplicates() {
    let entries = vec![
        CollectionEntry::map_entry("A", parse_quote! { "A" }, parse_quote! { 1 }),
        CollectionEntry::map_entry("A", parse_quote! { "A" }, parse_quote! { 2 }),
        CollectionEntry::map_entry("B", parse_quote! { "B" }, parse_quote! { 3 }),
    ];
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .emit_hash_collection(entries);
    let tokens = result.unwrap();
    let _: syn::Expr = syn::parse2(tokens.clone()).unwrap();
    let text = tokens.to_string();
    assert!(text.contains("(\"A\" , 2)"));
    assert!(text.contains("(\"B\" , 3)"));
    assert!(!text.contains("(\"A\" , 1)"));
}

// --- Error condition tests ---

#[test]
fn emit_fails_static_and_mutable() {
    let entries: Vec<CollectionEntry<i32>> = vec![];
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { i32 })
        .symbol_name("BAD")
        .static_instance(true)
        .mutable(true)
        .emit_hash_collection(entries);
    let _ = result.unwrap_err();
}

#[test]
fn emit_fails_static_without_symbol() {
    let entries: Vec<CollectionEntry<i32>> = vec![];
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { i32 })
        .static_instance(true)
        .emit_hash_collection(entries);
    let _ = result.unwrap_err();
}

#[test]
fn emit_fails_mutable_without_symbol() {
    let entries: Vec<CollectionEntry<i32>> = vec![];
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { i32 })
        .mutable(true)
        .emit_hash_collection(entries);
    let _ = result.unwrap_err();
}

#[test]
fn emit_fails_alias_without_symbol() {
    let entries: Vec<CollectionEntry<i32>> = vec![];
    let result = CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { i32 })
        .alias_name("Bad")
        .emit_hash_collection(entries);
    let _ = result.unwrap_err();
}

// --- Visibility tests ---

#[test]
fn emit_pub_static() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("PUB_MAP")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .visibility(parse_quote! { pub })
        .emit_hash_collection(hash_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("pub"));
    assert!(tokens.contains("PUB_MAP"));
}

// --- CompactString integration tests ---

#[cfg(feature = "compact_str")]
fn long_str_entries() -> Vec<CollectionEntry<String>> {
    vec![
        CollectionEntry::map_entry(
            "this_key_exceeds_the_inline_limit_by_far_1".to_string(),
            parse_quote! { "k1" },
            parse_quote! { 1 },
        ),
        CollectionEntry::map_entry(
            "this_key_exceeds_the_inline_limit_by_far_2".to_string(),
            parse_quote! { "k2" },
            parse_quote! { 2 },
        ),
        CollectionEntry::map_entry(
            "this_key_exceeds_the_inline_limit_by_far_3".to_string(),
            parse_quote! { "k3" },
            parse_quote! { 3 },
        ),
        CollectionEntry::map_entry(
            "this_key_exceeds_the_inline_limit_by_far_4".to_string(),
            parse_quote! { "k4" },
            parse_quote! { 4 },
        ),
        CollectionEntry::map_entry(
            "this_key_exceeds_the_inline_limit_by_far_5".to_string(),
            parse_quote! { "k5" },
            parse_quote! { 5 },
        ),
    ]
}

#[cfg(feature = "compact_str")]
fn short_str_set_entries() -> Vec<CollectionEntry<String>> {
    vec![
        CollectionEntry::set_entry("Hi".to_string(), parse_quote! { "Hi" }),
        CollectionEntry::set_entry("Lo".to_string(), parse_quote! { "Lo" }),
        CollectionEntry::set_entry("Go".to_string(), parse_quote! { "Go" }),
        CollectionEntry::set_entry("No".to_string(), parse_quote! { "No" }),
        CollectionEntry::set_entry("Do".to_string(), parse_quote! { "Do" }),
    ]
}

#[cfg(feature = "compact_str")]
#[test]
fn emit_string_map_uses_compact_string_for_short_keys() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("SHORT_MAP")
        .emit_string_collection(str_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("CompactString"), "short keys should use CompactString: {tokens}");
    assert!(tokens.contains("SHORT_MAP"));
}

#[cfg(feature = "compact_str")]
#[test]
fn emit_string_map_skips_compact_string_for_long_keys() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("LONG_MAP")
        .emit_string_collection(long_str_entries());
    let tokens = result.unwrap().to_string();
    assert!(
        !tokens.contains("CompactString"),
        "long keys should NOT use CompactString: {tokens}"
    );
    assert!(tokens.contains("LONG_MAP"));
}

#[cfg(feature = "compact_str")]
#[test]
fn emit_string_set_uses_compact_string_for_short_keys() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .symbol_name("SHORT_SET")
        .emit_string_collection(short_str_set_entries());
    let tokens = result.unwrap().to_string();
    assert!(tokens.contains("CompactString"), "short key set should use CompactString: {tokens}");
    assert!(tokens.contains("SHORT_SET"));
}

#[cfg(feature = "compact_str")]
#[test]
fn emit_string_map_const_keys_no_compact_string() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("CONST_MAP")
        .const_keys(true)
        .const_values(true)
        .emit_string_collection(str_entries());
    let tokens = result.unwrap().to_string();
    assert!(
        !tokens.contains("CompactString"),
        "const_keys=true should NOT use CompactString: {tokens}"
    );
}

#[cfg(feature = "compact_str")]
#[test]
fn emit_string_map_static_compact_string() {
    let result = CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("STATIC_MAP")
        .static_instance(true)
        .emit_string_collection(str_entries());
    let tokens = result.unwrap().to_string();
    assert!(
        tokens.contains("CompactString"),
        "static with short keys should use CompactString: {tokens}"
    );
    assert!(tokens.contains("STATIC_MAP"));
}

#[cfg(feature = "macros")]
#[test]
fn emit_scalar_set_with_derived_scalars() {
    use frozen_collections::Scalar;

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone)]
    struct Id(u32);

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone)]
    enum Code {
        A = -5,
        B = -4,
        C = -3,
    }

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone)]
    #[expect(clippy::enum_clike_unportable_variant, reason = "Testing the extremes")]
    enum Limit {
        Low = isize::MIN,
        High = isize::MIN + 1,
    }

    fn emit<K: Scalar>(keys: &[K]) -> String {
        let entries = keys.iter().map(|&key| CollectionEntry::set_entry(key, parse_quote!(KEY))).collect();
        CollectionEmitter::new(&parse_quote!(Key))
            .emit_scalar_collection(entries)
            .unwrap()
            .to_string()
    }

    assert!(emit(&[Id(3), Id(1), Id(2)]).contains("InlineDenseScalarLookupSet"));
    assert!(emit(&[Id(3), Id(1), Id(9)]).contains("InlineSparseScalarLookupSet"));
    assert!(emit(&[Code::A, Code::B, Code::C]).contains("InlineDenseScalarLookupSet"));

    // The distance between these could be different on the target, so they can't use lookup tables.
    assert!(emit(&[Limit::Low, Limit::High]).contains("InlineScanSet"));
}
