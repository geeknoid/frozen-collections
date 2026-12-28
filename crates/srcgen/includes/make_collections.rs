use frozen_collections::emit::{CollectionEmitter, CollectionEntry};
use proc_macro2::TokenStream;
use syn::parse_quote;

/// The keys of the generated hash maps, chosen such that they need all 64 bits.
fn hash_key(i: u32) -> u64 {
    (u64::from(i) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// The keys of the generated collections which ignore case, chosen such that every way of hashing strings is used.
fn case_insensitive_keys() -> Vec<(&'static str, Vec<String>)> {
    // the same numbers every time
    let mut state = 1_u64;
    let mut below = move |limit: usize| {
        state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
        (state >> 33) as u32 as usize % limit
    };

    // makes keys from some random letters
    let mut unique = |count: usize, min: usize, max: usize, make: fn(usize, String) -> String| {
        let mut keys: Vec<String> = Vec::new();
        while keys.len() < count {
            let len = min + below(max - min + 1);
            let letters = (0..len).map(|_| char::from(b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"[below(52)]));
            let key = make(keys.len(), letters.collect());
            if !keys.iter().any(|x| x.eq_ignore_ascii_case(&key)) {
                keys.push(key);
            }
        }
        keys
    };

    // the first and last letter are only unique together
    let pairs = (0..56_u8).map(|i| {
        let letter = |i, first| char::from(if i % 2 == 0 { b'a' + i } else { first + i });
        format!("{}{}{}", letter(i % 8, b'A'), "-".repeat(40), letter(i / 8, b'A'))
    });

    // each of these differs from all others in two places, so there's no shortcut to hashing all of it
    let alike = (0..12)
        .flat_map(|i| (0..i).map(move |j| (i * 8, j * 8)))
        .map(|(i, j)| (0..96).map(|at| if at == i || at == j { 'b' } else { 'A' }).collect())
        .collect();

    vec![
        ("CASE_INSENSITIVE_ONE", vec!["Content-Type".to_string()]),
        ("CASE_INSENSITIVE_THREE", ["A", "@", "É"].map(String::from).to_vec()),
        ("CASE_INSENSITIVE_LENGTHS", (0..8).map(|i| "xYz-[@é".chars().cycle().take(i).collect()).collect()),
        ("CASE_INSENSITIVE_BYTES", (0..=127_u8).filter(|b| !b.is_ascii_uppercase()).map(|b| char::from(b).to_string()).collect()),
        ("CASE_INSENSITIVE_LEFT", unique(60, 3, 3, |i, letters| letters + &"-Customer".repeat(1 + i % 3))),
        ("CASE_INSENSITIVE_RIGHT", unique(60, 3, 3, |i, letters| "Customer-".repeat(1 + i % 3) + &letters)),
        ("CASE_INSENSITIVE_POSITIONS", pairs.collect()),
        ("CASE_INSENSITIVE_PERFECT", unique(400, 5, 14, |_, letters| letters)),
        ("CASE_INSENSITIVE_ALIKE", alike),
    ]
}

#[expect(clippy::unwrap_used, reason = "Build script and test helper panics on emitter failure")]
fn make_static_collections() -> Vec<TokenStream> {
    let mut v = Vec::new();

    let entries = vec![
        CollectionEntry::set_entry("Red", parse_quote! { "Red" }),
        CollectionEntry::set_entry("Green", parse_quote! { "Green" }),
    ];

    v.push(CollectionEmitter::new(&parse_quote! { &'static str })
        .symbol_name("SMALL_STATIC_ORDERED_SET")
        .alias_name("A1")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_ordered_collection(entries)
        .unwrap());

    let entries = vec![
        CollectionEntry::set_entry("Red", parse_quote! { "Red" }),
        CollectionEntry::set_entry("Green", parse_quote! { "Green" }),
        CollectionEntry::set_entry("Blue", parse_quote! { "Blue" }),
        CollectionEntry::set_entry("Yellow", parse_quote! { "Yellow" }),
        CollectionEntry::set_entry("Cyan", parse_quote! { "Cyan" }),
        CollectionEntry::set_entry("Magenta", parse_quote! { "Magenta" }),
        CollectionEntry::set_entry("White", parse_quote! { "White" }),
        CollectionEntry::set_entry("Black", parse_quote! { "Black" }),
        CollectionEntry::set_entry("Grey", parse_quote! { "Gray" }),
    ];

    v.push(CollectionEmitter::new(&parse_quote! { &'static str })
        .symbol_name("MEDIUM_STATIC_ORDERED_SET")
        .alias_name("A2")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_ordered_collection(entries)
        .unwrap());

    let entries = vec![
        CollectionEntry::set_entry("Red", parse_quote! { "Red" }),
        CollectionEntry::set_entry("Green", parse_quote! { "Green" }),
        CollectionEntry::set_entry("Blue", parse_quote! { "Blue" }),
        CollectionEntry::set_entry("Yellow", parse_quote! { "Yellow" }),
        CollectionEntry::set_entry("Cyan", parse_quote! { "Cyan" }),
        CollectionEntry::set_entry("Magenta", parse_quote! { "Magenta" }),
        CollectionEntry::set_entry("White", parse_quote! { "White" }),
        CollectionEntry::set_entry("Black", parse_quote! { "Black" }),
        CollectionEntry::set_entry("Grey", parse_quote! { "Gray" }),

        CollectionEntry::set_entry("1Red", parse_quote! { "1Red" }),
        CollectionEntry::set_entry("1Green", parse_quote! { "1Green" }),
        CollectionEntry::set_entry("1Blue", parse_quote! { "1Blue" }),
        CollectionEntry::set_entry("1Yellow", parse_quote! { "1Yellow" }),
        CollectionEntry::set_entry("1Cyan", parse_quote! { "1Cyan" }),
        CollectionEntry::set_entry("1Magenta", parse_quote! { "1Magenta" }),
        CollectionEntry::set_entry("1White", parse_quote! { "1White" }),
        CollectionEntry::set_entry("1Black", parse_quote! { "1Black" }),
        CollectionEntry::set_entry("1Grey", parse_quote! { "1Gray" }),

        CollectionEntry::set_entry("2Red", parse_quote! { "2Red" }),
        CollectionEntry::set_entry("2Green", parse_quote! { "2Green" }),
        CollectionEntry::set_entry("2Blue", parse_quote! { "2Blue" }),
        CollectionEntry::set_entry("2Yellow", parse_quote! { "2Yellow" }),
        CollectionEntry::set_entry("2Cyan", parse_quote! { "2Cyan" }),
        CollectionEntry::set_entry("2Magenta", parse_quote! { "2Magenta" }),
        CollectionEntry::set_entry("2White", parse_quote! { "2White" }),
        CollectionEntry::set_entry("2Black", parse_quote! { "2Black" }),
        CollectionEntry::set_entry("2Grey", parse_quote! { "2Gray" }),

        CollectionEntry::set_entry("3Red", parse_quote! { "3Red" }),
        CollectionEntry::set_entry("3Green", parse_quote! { "3Green" }),
        CollectionEntry::set_entry("3Blue", parse_quote! { "3Blue" }),
        CollectionEntry::set_entry("3Yellow", parse_quote! { "3Yellow" }),
        CollectionEntry::set_entry("3Cyan", parse_quote! { "3Cyan" }),
        CollectionEntry::set_entry("3Magenta", parse_quote! { "3Magenta" }),
        CollectionEntry::set_entry("3White", parse_quote! { "3White" }),
        CollectionEntry::set_entry("3Black", parse_quote! { "3Black" }),
        CollectionEntry::set_entry("3Grey", parse_quote! { "3Gray" }),

        CollectionEntry::set_entry("4Red", parse_quote! { "4Red" }),
        CollectionEntry::set_entry("4Green", parse_quote! { "4Green" }),
        CollectionEntry::set_entry("4Blue", parse_quote! { "4Blue" }),
        CollectionEntry::set_entry("4Yellow", parse_quote! { "4Yellow" }),
        CollectionEntry::set_entry("4Cyan", parse_quote! { "4Cyan" }),
        CollectionEntry::set_entry("4Magenta", parse_quote! { "4Magenta" }),
        CollectionEntry::set_entry("4White", parse_quote! { "4White" }),
        CollectionEntry::set_entry("4Black", parse_quote! { "4Black" }),
        CollectionEntry::set_entry("4Grey", parse_quote! { "4Gray" }),

        CollectionEntry::set_entry("5Red", parse_quote! { "5Red" }),
        CollectionEntry::set_entry("5Green", parse_quote! { "5Green" }),
        CollectionEntry::set_entry("5Blue", parse_quote! { "5Blue" }),
        CollectionEntry::set_entry("5Yellow", parse_quote! { "5Yellow" }),
        CollectionEntry::set_entry("5Cyan", parse_quote! { "5Cyan" }),
        CollectionEntry::set_entry("5Magenta", parse_quote! { "5Magenta" }),
        CollectionEntry::set_entry("5White", parse_quote! { "5White" }),
        CollectionEntry::set_entry("5Black", parse_quote! { "5Black" }),
        CollectionEntry::set_entry("5Grey", parse_quote! { "5Gray" }),

        CollectionEntry::set_entry("6Red", parse_quote! { "6Red" }),
        CollectionEntry::set_entry("6Green", parse_quote! { "6Green" }),
        CollectionEntry::set_entry("6Blue", parse_quote! { "6Blue" }),
        CollectionEntry::set_entry("6Yellow", parse_quote! { "6Yellow" }),
        CollectionEntry::set_entry("6Cyan", parse_quote! { "6Cyan" }),
        CollectionEntry::set_entry("6Magenta", parse_quote! { "6Magenta" }),
        CollectionEntry::set_entry("6White", parse_quote! { "6White" }),
        CollectionEntry::set_entry("6Black", parse_quote! { "6Black" }),
        CollectionEntry::set_entry("6Grey", parse_quote! { "6Gray" }),

        CollectionEntry::set_entry("7Red", parse_quote! { "7Red" }),
        CollectionEntry::set_entry("7Green", parse_quote! { "7Green" }),
        CollectionEntry::set_entry("7Blue", parse_quote! { "7Blue" }),
        CollectionEntry::set_entry("7Yellow", parse_quote! { "7Yellow" }),
        CollectionEntry::set_entry("7Cyan", parse_quote! { "7Cyan" }),
        CollectionEntry::set_entry("7Magenta", parse_quote! { "7Magenta" }),
        CollectionEntry::set_entry("7White", parse_quote! { "7White" }),
        CollectionEntry::set_entry("7Black", parse_quote! { "7Black" }),
        CollectionEntry::set_entry("7Grey", parse_quote! { "7Gray" }),
    ];

    v.push(CollectionEmitter::new(&parse_quote! { &'static str })
        .symbol_name("LARGE_STATIC_ORDERED_SET")
        .alias_name("A3")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_ordered_collection(entries)
        .unwrap());

    let entries = vec![
        CollectionEntry::set_entry("Red", parse_quote! { "Red" }),
        CollectionEntry::set_entry("Green", parse_quote! { "Green" }),
    ];

    v.push(CollectionEmitter::new(&parse_quote! { &'static str })
        .symbol_name("SMALL_STATIC_HASH_SET")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_hash_collection(entries)
        .unwrap());

    let entries = vec![
        CollectionEntry::set_entry("Red", parse_quote! { "Red" }),
        CollectionEntry::set_entry("Green", parse_quote! { "Green" }),
        CollectionEntry::set_entry("Blue", parse_quote! { "Blue" }),
        CollectionEntry::set_entry("Yellow", parse_quote! { "Yellow" }),
        CollectionEntry::set_entry("Cyan", parse_quote! { "Cyan" }),
        CollectionEntry::set_entry("Magenta", parse_quote! { "Magenta" }),
        CollectionEntry::set_entry("White", parse_quote! { "White" }),
        CollectionEntry::set_entry("Black", parse_quote! { "Black" }),
        CollectionEntry::set_entry("Grey", parse_quote! { "Gray" }),
    ];

    v.push(CollectionEmitter::new(&parse_quote! { &'static str })
        .symbol_name("MEDIUM_STATIC_HASH_SET")
        .static_instance(true)
        .const_values(true)
        .emit_hash_collection(entries)
        .unwrap());

    let scalar_entries = vec![
        CollectionEntry::map_entry(10_i32, parse_quote! { 10 }, parse_quote! { "Ten" }),
        CollectionEntry::map_entry(11_i32, parse_quote! { 11 }, parse_quote! { "Eleven" }),
        CollectionEntry::map_entry(12_i32, parse_quote! { 12 }, parse_quote! { "Twelve" }),
        CollectionEntry::map_entry(13_i32, parse_quote! { 13 }, parse_quote! { "Thirteen" }),
        CollectionEntry::map_entry(14_i32, parse_quote! { 14 }, parse_quote! { "Fourteen" }),
    ];

    v.push(CollectionEmitter::new(&parse_quote! { i32 })
        .value_type(&parse_quote! { &'static str })
        .symbol_name("STATIC_SCALAR_MAP")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_scalar_collection(scalar_entries)
        .unwrap());

    let string_entries = vec![
        CollectionEntry::map_entry("Red".to_string(), parse_quote! { "Red" }, parse_quote! { 1 }),
        CollectionEntry::map_entry("Green".to_string(), parse_quote! { "Green" }, parse_quote! { 2 }),
        CollectionEntry::map_entry("Blue".to_string(), parse_quote! { "Blue" }, parse_quote! { 3 }),
        CollectionEntry::map_entry("Yellow".to_string(), parse_quote! { "Yellow" }, parse_quote! { 4 }),
        CollectionEntry::map_entry("Cyan".to_string(), parse_quote! { "Cyan" }, parse_quote! { 5 }),
    ];

    v.push(CollectionEmitter::new(&parse_quote! { &'static str })
        .value_type(&parse_quote! { i32 })
        .symbol_name("STATIC_STRING_MAP")
        .static_instance(true)
        .const_keys(true)
        .const_values(true)
        .emit_string_collection(string_entries)
        .unwrap());

    for (name, num_keys) in [("REGULAR_STATIC_HASH_MAP", 40), ("PERFECT_STATIC_HASH_MAP", 400)] {
        let hash_entries = (0..num_keys)
            .map(|i| {
                let key = hash_key(i);
                CollectionEntry::map_entry(key, parse_quote! { #key }, parse_quote! { #i })
            })
            .collect();

        v.push(CollectionEmitter::new(&parse_quote! { u64 })
            .value_type(&parse_quote! { u32 })
            .symbol_name(name)
            .static_instance(true)
            .const_keys(true)
            .const_values(true)
            .emit_hash_collection(hash_entries)
            .unwrap());
    }

    for (name, keys) in case_insensitive_keys() {
        let entries = |keys: &[String]| {
            let entries = keys.iter().zip(0_u32..);
            entries
                .map(|(key, i)| CollectionEntry::map_entry(key.clone(), parse_quote! { #key }, parse_quote! { #i }))
                .collect::<Vec<_>>()
        };

        let emitter = CollectionEmitter::new(&parse_quote! { &'static str })
            .static_instance(true)
            .const_keys(true)
            .const_values(true);

        v.push(emitter
            .clone()
            .value_type(&parse_quote! { u32 })
            .symbol_name(&format!("{name}_MAP"))
            .emit_case_insensitive_ascii_string_collection(entries(&keys))
            .unwrap());

        v.push(emitter
            .symbol_name(&format!("{name}_SET"))
            .emit_case_insensitive_ascii_string_collection(entries(&keys))
            .unwrap());
    }

    v
}
