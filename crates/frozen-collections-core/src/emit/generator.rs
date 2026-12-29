#![expect(clippy::needless_pass_by_value, reason = "Expected in syn-related code")]

use crate::emit::collection_entry::CollectionEntry;
use crate::hash_tables::{HashTable, InlineLayout};
use crate::traits::{CollectionMagnitude, Hasher, LargeCollection, MediumCollection, Scalar, SmallCollection};
use crate::utils::{DeduppedVec, SortedAndDeduppedVec, eytzinger_layout};
use alloc::vec;
use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, quote};
use syn::{Type, parse_quote, parse_str};

#[cfg(not(feature = "std"))]
use {alloc::string::String, alloc::string::ToString, alloc::vec::Vec};

#[cfg(feature = "macros")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FzStringCtor {
    New,
    FromArray,
    NewCompact,
}

#[derive(Debug)]
pub(super) struct Generator {
    pub(super) key_type: Type,
    value_type: Type,
    len: TokenStream,
    gen_set: bool,

    /// The range of key lengths in bytes, when string keys can benefit from a specialized comparison.
    pub(super) key_length_range: Option<(usize, usize)>,

    /// The range of key lengths in bytes, when the case of string keys doesn't matter.
    pub(super) case_insensitive_key_lengths: Option<(usize, usize)>,

    /// The number of hash slots to use for hash tables, when known to produce no collisions.
    pub(super) num_hash_slots: Option<usize>,

    /// The layout to use for a perfect hash table, when regular hash tables have collisions.
    pub(super) perfect_layout: Option<PerfectLayout>,

    #[cfg(feature = "macros")]
    pub(super) fz_string_ctor: FzStringCtor,
}

#[derive(Debug)]
pub(super) struct PerfectLayout {
    pub(super) layout: InlineLayout,

    /// Whether keys are slow enough to compare to make tags worthwhile.
    pub(super) use_tags: bool,
}

pub(super) struct Output {
    pub ctor: TokenStream,
    pub type_sig: TokenStream,
}

impl Generator {
    pub(super) fn new(key_type: &Type, value_type: Option<&Type>, len: usize) -> Self {
        Self {
            key_type: (*key_type).clone(),
            value_type: value_type.map_or_else(|| parse_quote!(()), Clone::clone),
            len: Self::inject_underscores(Literal::usize_unsuffixed(len).to_token_stream()),
            gen_set: value_type.is_none(),
            key_length_range: None,
            case_insensitive_key_lengths: None,
            num_hash_slots: None,
            perfect_layout: None,
            #[cfg(feature = "macros")]
            fz_string_ctor: FzStringCtor::New,
        }
    }

    #[cfg(feature = "macros")]
    pub(super) fn gen_fz_hash<K>(self, entries: Vec<CollectionEntry<K>>) -> Output {
        self.gen_fz_collection(
            entries,
            quote!(::frozen_collections::FzHashMap),
            quote!(::frozen_collections::FzHashSet),
        )
    }

    #[cfg(feature = "macros")]
    pub(super) fn gen_fz_scalar<K>(self, entries: Vec<CollectionEntry<K>>) -> Output {
        if self.gen_set {
            // Unlike other sets, FzScalarSet isn't a wrapper around a map, so going through a map would build everything twice.
            let key_type = &self.key_type;
            let keys = entries.iter().map(|x| &x.key_expr);
            let type_sig = quote!(::frozen_collections::FzScalarSet::<#key_type>);
            let ctor = quote!(#type_sig::new(::frozen_collections::__vec![#(#keys,)*]));
            return Output { ctor, type_sig };
        }

        self.gen_fz_collection(
            entries,
            quote!(::frozen_collections::FzScalarMap),
            quote!(::frozen_collections::FzScalarSet),
        )
    }

    #[cfg(feature = "macros")]
    pub(super) fn gen_fz_string<K>(self, entries: Vec<CollectionEntry<K>>) -> Output {
        self.gen_fz_collection(
            entries,
            quote!(::frozen_collections::FzStringMap),
            quote!(::frozen_collections::FzStringSet),
        )
    }

    #[cfg(feature = "macros")]
    pub(super) fn gen_fz_case_insensitive_ascii_string<K>(self, entries: Vec<CollectionEntry<K>>) -> Output {
        self.gen_fz_collection(
            entries,
            quote!(::frozen_collections::FzCaseInsensitiveAsciiStringMap),
            quote!(::frozen_collections::FzCaseInsensitiveAsciiStringSet),
        )
    }

    /// Generates a collection that accepts keys of any type, and which tolerates duplicates.
    #[cfg(feature = "macros")]
    pub(super) fn gen_scan<K>(self, entries: Vec<CollectionEntry<K>>) -> Output {
        self.gen_fz_collection(
            entries,
            quote!(::frozen_collections::maps::ScanMap),
            quote!(::frozen_collections::sets::ScanSet),
        )
    }

    #[cfg(feature = "macros")]
    fn gen_fz_collection<K>(self, entries: Vec<CollectionEntry<K>>, map_type: TokenStream, set_type: TokenStream) -> Output {
        let key_type = &self.key_type;
        let value_type = &self.value_type;

        let mut ty = map_type;
        let mut generics = quote!(<#key_type, #value_type>);
        let mut type_sig = quote!(#ty::#generics);
        let mut ctor = match self.fz_string_ctor {
            FzStringCtor::NewCompact => quote!(#type_sig::new_compact(::frozen_collections::__vec![
                #(
                    #entries,
                )*
            ])),
            FzStringCtor::FromArray => quote!(#type_sig::from([
                #(
                    #entries,
                )*
            ])),
            FzStringCtor::New => quote!(#type_sig::new(::frozen_collections::__vec![
                #(
                    #entries,
                )*
            ])),
        };

        if self.gen_set {
            ty = set_type;
            generics = quote!(<#key_type>);
            type_sig = quote!(#ty::#generics);
            ctor = quote!(#type_sig::from(#ctor));
        }

        Output { ctor, type_sig }
    }

    pub(super) fn gen_inline_dense_scalar_lookup<K>(&self, entries: SortedAndDeduppedVec<CollectionEntry<K>>) -> Output
    where
        K: Scalar,
    {
        let entries = entries.into_vec();

        let key_type = &self.key_type;
        let value_type = &self.value_type;
        let len = &self.len;
        let min_key = Self::inject_underscores(entries[0].key.index().to_token_stream());
        let max_key = Self::inject_underscores(entries[entries.len() - 1].key.index().to_token_stream());

        let mut ty = quote!(::frozen_collections::inline_maps::InlineDenseScalarLookupMap);
        let mut generics = quote!(<#key_type, #value_type, #len>);
        let mut type_sig = quote!(#ty::#generics);
        let mut ctor = quote!(#type_sig::new_raw([
            #(
                #entries,
            )*
        ], #min_key, #max_key));

        if self.gen_set {
            ty = quote!(::frozen_collections::inline_sets::InlineDenseScalarLookupSet);
            generics = quote!(<#key_type, #len>);
            type_sig = quote!(#ty::#generics);
            ctor = quote!(#type_sig::new(#ctor));
        }

        Output { ctor, type_sig }
    }

    pub(super) fn gen_inline_eytzinger_search<K>(&self, entries: SortedAndDeduppedVec<CollectionEntry<K>>) -> Output {
        let mut entries = entries.into_vec();
        eytzinger_layout(&mut entries);

        let keys = entries.iter().map(|x| &x.key_expr);
        let values = entries.iter().map(|x| &x.value_expr);

        let key_type = &self.key_type;
        let value_type = &self.value_type;
        let len = &self.len;

        let mut ty = quote!(::frozen_collections::inline_maps::InlineEytzingerSearchMap);
        let mut generics = quote!(<#key_type, #value_type, #len>);
        let mut type_sig = quote!(#ty::#generics);
        let mut ctor = quote!(#type_sig::new_raw([#(#keys,)*], [#(#values,)*]));

        if self.gen_set {
            ty = quote!(::frozen_collections::inline_sets::InlineEytzingerSearchSet);
            generics = quote!(<#key_type, #len>);
            type_sig = quote!(#ty::#generics);
            ctor = quote!(#type_sig::new(#ctor));
        }

        Output { ctor, type_sig }
    }

    #[cfg(feature = "macros")]
    pub(super) fn gen_fz_ordered<K>(self, entries: Vec<CollectionEntry<K>>) -> Output {
        self.gen_fz_collection(
            entries,
            quote!(::frozen_collections::FzOrderedMap),
            quote!(::frozen_collections::FzOrderedSet),
        )
    }

    pub(super) fn gen_inline_hash<K, H>(
        &self,
        entries: DeduppedVec<CollectionEntry<K>>,
        hasher: &H,
        hasher_type: &TokenStream,
        hasher_ctor: &TokenStream,
    ) -> Output
    where
        H: Hasher<K>,
    {
        let key_type = &self.key_type;
        let value_type = &self.value_type;
        let len = &self.len;
        let wrapper = if let Some((min, max)) = self.case_insensitive_key_lengths {
            Some((quote!(::frozen_collections::hashers::CaseInsensitiveKeys), min, max))
        } else {
            self.key_length_range
                .map(|(min, max)| (quote!(::frozen_collections::hashers::KeyLengthRange), min, max))
        };
        let (hasher_type, hasher_ctor) = if let Some((wrapper, min, max)) = wrapper {
            let min = Self::inject_underscores(Literal::usize_unsuffixed(min).to_token_stream());
            let max = Self::inject_underscores(Literal::usize_unsuffixed(max).to_token_stream());
            let wrapper = quote!(#wrapper::<#min, #max, #hasher_type>);
            (wrapper.clone(), quote!(#wrapper::new(#hasher_ctor)))
        } else {
            (hasher_type.clone(), hasher_ctor.clone())
        };

        if let Some(perfect) = &self.perfect_layout {
            return self.gen_inline_perfect_hash(entries, hasher, &hasher_type, &hasher_ctor, perfect);
        }

        let (ht, magnitude, num_slots, collisions) = self.gen_inline_hash_table_components(entries, hasher);
        let mut ty = if collisions {
            quote!(::frozen_collections::inline_maps::InlineHashMap)
        } else {
            quote!(::frozen_collections::inline_maps::InlineHashMapNoCollisions)
        };

        let mut generics = quote!(<#key_type, #value_type, #len, #num_slots, #magnitude, #hasher_type>);
        let mut type_sig = quote!(#ty::#generics);
        let mut ctor = quote!(#type_sig::new_raw(#ht, #hasher_ctor));

        if self.gen_set {
            ty = if collisions {
                quote!(::frozen_collections::inline_sets::InlineHashSet)
            } else {
                quote!(::frozen_collections::inline_sets::InlineHashSetNoCollisions)
            };

            generics = quote!(<#key_type, #len, #num_slots, #magnitude, #hasher_type>);
            type_sig = quote!(#ty::#generics);
            ctor = quote!(#type_sig::new(#ctor));
        }

        Output { ctor, type_sig }
    }

    fn gen_inline_perfect_hash<K, H>(
        &self,
        entries: DeduppedVec<CollectionEntry<K>>,
        hasher: &H,
        hasher_type: &TokenStream,
        hasher_ctor: &TokenStream,
        perfect: &PerfectLayout,
    ) -> Output
    where
        H: Hasher<K>,
    {
        let key_type = &self.key_type;
        let value_type = &self.value_type;
        let len = &self.len;

        let num_entries = entries.len();
        let mut entries: Vec<_> = entries
            .into_vec()
            .into_iter()
            .map(|entry| (hasher.hash_one(&entry.key), entry))
            .collect();
        entries.sort_by_key(|(hash_code, _)| perfect.layout.index(*hash_code, num_entries));

        // better to fail here than to generate a collection which can't find its keys
        assert!(
            entries
                .iter()
                .enumerate()
                .all(|(i, (hash_code, _))| perfect.layout.index(*hash_code, num_entries) == i),
            "the layout must have been made for the same hash codes"
        );

        let pilots = perfect.layout.pilots.iter().map(|&pilot| Literal::u8_unsuffixed(pilot));
        let num_buckets = Literal::usize_unsuffixed(perfect.layout.pilots.len());

        let tags: Vec<_> = if perfect.use_tags {
            entries
                .iter()
                .map(|(hash_code, _)| Literal::u8_unsuffixed(InlineLayout::tag(*hash_code)))
                .collect()
        } else {
            Vec::new()
        };
        let num_tags = Literal::usize_unsuffixed(tags.len());
        let entries = entries.iter().map(|(_, entry)| entry);

        let table = quote!(::frozen_collections::hash_tables::InlinePerfectHashTable::<(#key_type, #value_type), #len, #num_buckets, #num_tags>::new_raw(
            [
            #(
                #pilots,
            )*
            ],
            [
            #(
                #tags,
            )*
            ],
            [
            #(
                #entries,
            )*
            ],
        ));

        let mut type_sig = quote!(::frozen_collections::inline_maps::InlinePerfectHashMap::<#key_type, #value_type, #len, #num_buckets, #num_tags, #hasher_type>);
        let mut ctor = quote!(#type_sig::new_raw(#table, #hasher_ctor));

        if self.gen_set {
            type_sig =
                quote!(::frozen_collections::inline_sets::InlinePerfectHashSet::<#key_type, #len, #num_buckets, #num_tags, #hasher_type>);
            ctor = quote!(#type_sig::new(#ctor));
        }

        Output { ctor, type_sig }
    }

    pub(super) fn gen_inline_scan<K>(&self, entries: DeduppedVec<CollectionEntry<K>>) -> Output {
        let entries = entries.into_vec();

        let key_type = &self.key_type;
        let value_type = &self.value_type;
        let len = &self.len;

        let mut ty = quote!(::frozen_collections::inline_maps::InlineScanMap);
        let mut generics = quote!(<#key_type, #value_type, #len>);
        let mut type_sig = quote!(#ty::#generics);
        let mut ctor = quote!(#type_sig::new_raw([
            #(
                #entries,
            )*
        ]));

        if self.gen_set {
            ty = quote!(::frozen_collections::inline_sets::InlineScanSet);
            generics = quote!(<#key_type, #len>);
            type_sig = quote!(#ty::#generics);
            ctor = quote!(#type_sig::new(#ctor));
        }

        Output { ctor, type_sig }
    }

    pub(super) fn gen_inline_sparse_scalar_lookup<K>(&self, entries: SortedAndDeduppedVec<CollectionEntry<K>>) -> Output
    where
        K: Scalar,
    {
        let min_key = &entries[0].key.index();
        let max_key = &entries[entries.len() - 1].key.index();

        let key_type = &self.key_type;
        let len = &self.len;

        if self.gen_set {
            let num_words = (max_key - min_key) / 64 + 1;
            let mut bits = vec![0u64; num_words];
            for entry in entries.iter() {
                let offset = entry.key.index() - min_key;
                bits[offset >> 6] |= 1u64 << (offset & 63);
            }

            let entries = entries.into_vec();
            let bits = bits.iter().map(|&w| Literal::u64_unsuffixed(w));
            let num_words = Literal::usize_unsuffixed(num_words);

            let ty = quote!(::frozen_collections::inline_sets::InlineSparseScalarLookupSet);
            let generics = quote!(<#key_type, #len, #num_words>);
            let type_sig = quote!(#ty::#generics);
            let ctor = quote!(#type_sig::new_raw([
                #(
                    #entries,
                )*
            ],
            [
                #(
                    #bits,
                )*
            ], #min_key, #max_key));

            return Output { ctor, type_sig };
        }

        let count = max_key - min_key + 1;
        let mut lookup = vec![0; count];

        for (i, entry) in entries.iter().enumerate() {
            let index_in_lookup = entry.key.index() - min_key;
            let index_in_entries = i + 1;
            lookup[index_in_lookup] = index_in_entries;
        }

        let entries = entries.into_vec();

        let value_type = &self.value_type;
        let magnitude = Self::collection_magnitude(entries.len());
        let lookup = lookup.iter().map(|x| Literal::usize_unsuffixed(*x));
        let num_slots = Literal::usize_unsuffixed(lookup.len());

        let ty = quote!(::frozen_collections::inline_maps::InlineSparseScalarLookupMap);
        let generics = quote!(<#key_type, #value_type, #len, #num_slots, #magnitude>);
        let type_sig = quote!(#ty::#generics);
        let ctor = quote!(#type_sig::new_raw([
            #(
                #entries,
            )*
        ],
        [
            #(
                #lookup,
            )*
        ], #min_key, #max_key));

        Output { ctor, type_sig }
    }

    fn gen_inline_hash_table_components<K, H>(
        &self,
        entries: DeduppedVec<CollectionEntry<K>>,
        hasher: &H,
    ) -> (TokenStream, TokenStream, Literal, bool)
    where
        H: Hasher<K>,
    {
        let key_type = &self.key_type;
        let value_type = &self.value_type;
        let len = &self.len;

        let ht = HashTable::<_, LargeCollection>::with_num_hash_slots(entries, |x| hasher.hash_one(&x.key), self.num_hash_slots)
            .expect("failed to create hash table");
        let collisions = ht.has_collisions();
        let slots = ht.inline_slots();
        let num_slots = Literal::usize_unsuffixed(slots.len());
        let entries = ht.entries;
        let magnitude = Self::collection_magnitude(entries.len());

        if collisions {
            (
                quote!(::frozen_collections::hash_tables::InlineHashTable::<(#key_type, #value_type), #len, #num_slots, #magnitude>::new_raw(
                    [
                    #(
                        #slots,
                    )*
                    ],
                    [
                    #(
                        #entries,
                    )*
                    ],
                )),
                magnitude,
                parse_quote!(#num_slots),
                true,
            )
        } else {
            let slots = slots.iter().map(|s| {
                if s.is_empty() {
                    Literal::u32_unsuffixed(0)
                } else {
                    Literal::u32_unsuffixed(s.min_index + 1)
                }
            });

            (
                quote!(::frozen_collections::hash_tables::InlineHashTableNoCollisions::<(#key_type, #value_type), #len, #num_slots, #magnitude>::new_raw(
                    [
                    #(
                        #slots,
                    )*
                    ],
                    [
                    #(
                        #entries,
                    )*
                    ],
                )),
                magnitude,
                parse_quote!(#num_slots),
                false,
            )
        }
    }

    fn collection_magnitude(len: usize) -> TokenStream {
        if len <= SmallCollection::MAX_CAPACITY {
            quote!(::frozen_collections::SmallCollection)
        } else if len <= MediumCollection::MAX_CAPACITY {
            quote!(::frozen_collections::MediumCollection)
        } else {
            quote!(::frozen_collections::LargeCollection)
        }
    }

    pub(super) fn inject_underscores(v: TokenStream) -> TokenStream {
        let mut full: Vec<char> = v.to_string().chars().collect();
        let mut suffix_index = None;
        for (index, c) in full.iter().enumerate() {
            if !c.is_ascii_digit() {
                suffix_index = Some(index);
                break;
            }
        }

        let number = if let Some(index) = suffix_index {
            &mut full[0..index]
        } else {
            full.as_mut_slice()
        };

        number.reverse();
        let mut output = Vec::new();
        for (index, c) in number.iter().enumerate() {
            if index % 3 == 0 && index != 0 {
                output.push('_');
            }
            output.push(*c);
        }
        output.reverse();

        if let Some(index) = suffix_index {
            output.extend_from_slice(&full[index..]);
        }

        parse_str(&output.into_iter().collect::<String>()).expect("failed to parse generated code")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    #[cfg(feature = "macros")]
    #[test]
    fn gen_fz_collection_uses_new_by_default() {
        let generator = Generator::new(&parse_quote! { String }, Some(&parse_quote! { i32 }), 2);
        let entries = vec![
            CollectionEntry::map_entry((), parse_quote! { "a" }, parse_quote! { 1 }),
            CollectionEntry::map_entry((), parse_quote! { "b" }, parse_quote! { 2 }),
        ];
        let output = generator.gen_fz_collection(
            entries,
            quote!(::frozen_collections::FzStringMap),
            quote!(::frozen_collections::FzStringSet),
        );
        let s = output.ctor.to_string();
        assert!(s.contains(":: new ("), "default should use new(): {s}");
        assert!(!s.contains("new_compact"), "default should NOT use new_compact: {s}");
    }

    #[cfg(all(feature = "macros", feature = "compact_str"))]
    #[test]
    fn gen_fz_collection_uses_new_compact_when_flag_set() {
        let mut generator = Generator::new(&parse_quote! { String }, Some(&parse_quote! { i32 }), 2);
        generator.fz_string_ctor = FzStringCtor::NewCompact;
        let entries = vec![
            CollectionEntry::map_entry((), parse_quote! { "a" }, parse_quote! { 1 }),
            CollectionEntry::map_entry((), parse_quote! { "b" }, parse_quote! { 2 }),
        ];
        let output = generator.gen_fz_collection(
            entries,
            quote!(::frozen_collections::FzStringMap),
            quote!(::frozen_collections::FzStringSet),
        );
        let s = output.ctor.to_string();
        assert!(s.contains("new_compact"), "use_compact_str=true should use new_compact: {s}");
    }

    #[cfg(all(feature = "macros", feature = "compact_str"))]
    #[test]
    fn gen_fz_collection_set_with_compact_str() {
        let mut generator = Generator::new(&parse_quote! { String }, None, 2);
        generator.fz_string_ctor = FzStringCtor::NewCompact;
        let entries = vec![
            CollectionEntry::set_entry((), parse_quote! { "a" }),
            CollectionEntry::set_entry((), parse_quote! { "b" }),
        ];
        let output = generator.gen_fz_collection(
            entries,
            quote!(::frozen_collections::FzStringMap),
            quote!(::frozen_collections::FzStringSet),
        );
        let s = output.ctor.to_string();
        assert!(s.contains("new_compact"), "set with compact_str should use new_compact: {s}");
        assert!(s.contains("FzStringSet"), "should create a FzStringSet: {s}");
    }

    #[cfg(feature = "macros")]
    #[test]
    fn gen_fz_string_delegates_to_fz_collection() {
        let generator = Generator::new(&parse_quote! { String }, Some(&parse_quote! { i32 }), 2);
        let entries = vec![
            CollectionEntry::map_entry((), parse_quote! { "a" }, parse_quote! { 1 }),
            CollectionEntry::map_entry((), parse_quote! { "b" }, parse_quote! { 2 }),
        ];
        let output = generator.gen_fz_string(entries);
        let s = output.ctor.to_string();
        assert!(s.contains("FzStringMap"), "gen_fz_string should reference FzStringMap: {s}");
    }

    #[test]
    fn use_compact_str_defaults_to_false() {
        let generator = Generator::new(&parse_quote! { i32 }, Some(&parse_quote! { String }), 42);
        #[cfg(feature = "macros")]
        assert_eq!(generator.fz_string_ctor, FzStringCtor::New);
        assert!(!generator.gen_set);
        assert_eq!(generator.value_type, parse_quote! { String });
        assert_eq!(generator.len.to_string(), "42");
    }

    #[cfg(feature = "macros")]
    #[test]
    fn gen_fz_variants_emit_entries_and_types() {
        let mk_entry = || vec![CollectionEntry::map_entry((), parse_quote! { "a" }, parse_quote! { 1 })];

        let hash_map = Generator::new(&parse_quote! { String }, Some(&parse_quote! { i32 }), 1).gen_fz_hash(mk_entry());
        assert_eq!(
            hash_map.type_sig.to_string(),
            ":: frozen_collections :: FzHashMap :: < String , i32 >"
        );
        assert!(hash_map.ctor.to_string().contains("\"a\""));

        let scalar_map = Generator::new(&parse_quote! { i32 }, Some(&parse_quote! { i32 }), 1).gen_fz_scalar(mk_entry());
        assert_eq!(
            scalar_map.type_sig.to_string(),
            ":: frozen_collections :: FzScalarMap :: < i32 , i32 >"
        );
        assert!(scalar_map.ctor.to_string().contains("\"a\""));

        let string_map = Generator::new(&parse_quote! { String }, Some(&parse_quote! { i32 }), 1).gen_fz_string(mk_entry());
        assert_eq!(
            string_map.type_sig.to_string(),
            ":: frozen_collections :: FzStringMap :: < String , i32 >"
        );
        assert!(string_map.ctor.to_string().contains("\"a\""));

        let ordered_map = Generator::new(&parse_quote! { i32 }, Some(&parse_quote! { i32 }), 1).gen_fz_ordered(mk_entry());
        assert_eq!(
            ordered_map.type_sig.to_string(),
            ":: frozen_collections :: FzOrderedMap :: < i32 , i32 >"
        );
        assert!(ordered_map.ctor.to_string().contains("\"a\""));

        let string_set =
            Generator::new(&parse_quote! { String }, None, 1).gen_fz_string(vec![CollectionEntry::set_entry((), parse_quote! { "a" })]);
        assert_eq!(
            string_set.type_sig.to_string(),
            ":: frozen_collections :: FzStringSet :: < String >"
        );
    }

    #[test]
    fn gen_inline_dense_eytzinger_scan_and_sparse() {
        // Dense scalar map and set
        let dense_entries = SortedAndDeduppedVec::new(
            vec![
                CollectionEntry::map_entry(10_usize, parse_quote! { 10 }, parse_quote! { 100 }),
                CollectionEntry::map_entry(11_usize, parse_quote! { 11 }, parse_quote! { 110 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let dense_map =
            Generator::new(&parse_quote! { usize }, Some(&parse_quote! { i32 }), 2).gen_inline_dense_scalar_lookup(dense_entries);
        assert_eq!(
            dense_map.type_sig.to_string(),
            ":: frozen_collections :: inline_maps :: InlineDenseScalarLookupMap :: < usize , i32 , 2 >"
        );

        let dense_set_entries = SortedAndDeduppedVec::new(
            vec![
                CollectionEntry::set_entry(10_usize, parse_quote! { 10 }),
                CollectionEntry::set_entry(11_usize, parse_quote! { 11 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let dense_set = Generator::new(&parse_quote! { usize }, None, 2).gen_inline_dense_scalar_lookup(dense_set_entries);
        assert_eq!(
            dense_set.type_sig.to_string(),
            ":: frozen_collections :: inline_sets :: InlineDenseScalarLookupSet :: < usize , 2 >"
        );

        // Eytzinger search map (checks eytzinger_layout reorders [1, 2, 3] -> [2, 1, 3]) and set
        #[cfg(feature = "emit")]
        {
            let eytz_entries = SortedAndDeduppedVec::new(
                vec![
                    CollectionEntry::map_entry(1_i32, parse_quote! { 1 }, parse_quote! { 10 }),
                    CollectionEntry::map_entry(2_i32, parse_quote! { 2 }, parse_quote! { 20 }),
                    CollectionEntry::map_entry(3_i32, parse_quote! { 3 }, parse_quote! { 30 }),
                ],
                |a, b| a.key.cmp(&b.key),
            );
            let eytz_map = Generator::new(&parse_quote! { i32 }, Some(&parse_quote! { i32 }), 3).gen_inline_eytzinger_search(eytz_entries);
            assert_eq!(
                eytz_map.type_sig.to_string(),
                ":: frozen_collections :: inline_maps :: InlineEytzingerSearchMap :: < i32 , i32 , 3 >"
            );
            assert!(
                eytz_map.ctor.to_string().contains("new_raw ([2 , 1 , 3 ,] , [20 , 10 , 30 ,])"),
                "{}",
                eytz_map.ctor
            );

            let eytz_set_entries = SortedAndDeduppedVec::new(
                vec![
                    CollectionEntry::set_entry(1_i32, parse_quote! { 1 }),
                    CollectionEntry::set_entry(2_i32, parse_quote! { 2 }),
                    CollectionEntry::set_entry(3_i32, parse_quote! { 3 }),
                ],
                |a, b| a.key.cmp(&b.key),
            );
            let eytz_set = Generator::new(&parse_quote! { i32 }, None, 3).gen_inline_eytzinger_search(eytz_set_entries);
            assert_eq!(
                eytz_set.type_sig.to_string(),
                ":: frozen_collections :: inline_sets :: InlineEytzingerSearchSet :: < i32 , 3 >"
            );
        }

        // Inline scan map
        let scan_entries = DeduppedVec::using_cmp(
            vec![
                CollectionEntry::map_entry(1_i32, parse_quote! { 1 }, parse_quote! { 10 }),
                CollectionEntry::map_entry(2_i32, parse_quote! { 2 }, parse_quote! { 20 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let scan_map = Generator::new(&parse_quote! { i32 }, Some(&parse_quote! { i32 }), 2).gen_inline_scan(scan_entries);
        assert_eq!(
            scan_map.type_sig.to_string(),
            ":: frozen_collections :: inline_maps :: InlineScanMap :: < i32 , i32 , 2 >"
        );

        // Sparse scalar map and set (keys 10, 12 -> count 3, lookup [1, 0, 2])
        let sparse_entries = SortedAndDeduppedVec::new(
            vec![
                CollectionEntry::map_entry(10_usize, parse_quote! { 10 }, parse_quote! { 100 }),
                CollectionEntry::map_entry(12_usize, parse_quote! { 12 }, parse_quote! { 120 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let sparse_map =
            Generator::new(&parse_quote! { usize }, Some(&parse_quote! { i32 }), 2).gen_inline_sparse_scalar_lookup(sparse_entries);
        assert_eq!(
            sparse_map.type_sig.to_string(),
            ":: frozen_collections :: inline_maps :: InlineSparseScalarLookupMap :: < usize , i32 , 2 , 3 , :: frozen_collections :: SmallCollection >"
        );
        assert!(sparse_map.ctor.to_string().contains("[1 , 0 , 2 ,]"), "{}", sparse_map.ctor);

        let sparse_set_entries = SortedAndDeduppedVec::new(
            vec![
                CollectionEntry::set_entry(10_usize, parse_quote! { 10 }),
                CollectionEntry::set_entry(12_usize, parse_quote! { 12 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let sparse_set = Generator::new(&parse_quote! { usize }, None, 2).gen_inline_sparse_scalar_lookup(sparse_set_entries);
        assert_eq!(
            sparse_set.type_sig.to_string(),
            ":: frozen_collections :: inline_sets :: InlineSparseScalarLookupSet :: < usize , 2 , 1 >"
        );
        assert!(sparse_set.ctor.to_string().contains("[5 ,]"), "{}", sparse_set.ctor);

        // Sparse scalar set at exact 1-word boundary (span 63 -> 1 word)
        let sparse_set_63_entries = SortedAndDeduppedVec::new(
            vec![
                CollectionEntry::set_entry(100_usize, parse_quote! { 100 }),
                CollectionEntry::set_entry(101_usize, parse_quote! { 101 }),
                CollectionEntry::set_entry(102_usize, parse_quote! { 102 }),
                CollectionEntry::set_entry(163_usize, parse_quote! { 163 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let sparse_set_63 = Generator::new(&parse_quote! { usize }, None, 4).gen_inline_sparse_scalar_lookup(sparse_set_63_entries);
        assert_eq!(
            sparse_set_63.type_sig.to_string(),
            ":: frozen_collections :: inline_sets :: InlineSparseScalarLookupSet :: < usize , 4 , 1 >"
        );
        assert!(
            sparse_set_63.ctor.to_string().contains("[9223372036854775815 ,]"),
            "{}",
            sparse_set_63.ctor
        );

        // Sparse scalar set at exact 2-word boundary (span 64 -> 2 words)
        let sparse_set_64_entries = SortedAndDeduppedVec::new(
            vec![
                CollectionEntry::set_entry(100_usize, parse_quote! { 100 }),
                CollectionEntry::set_entry(164_usize, parse_quote! { 164 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let sparse_set_64 = Generator::new(&parse_quote! { usize }, None, 2).gen_inline_sparse_scalar_lookup(sparse_set_64_entries);
        assert_eq!(
            sparse_set_64.type_sig.to_string(),
            ":: frozen_collections :: inline_sets :: InlineSparseScalarLookupSet :: < usize , 2 , 2 >"
        );
        assert!(sparse_set_64.ctor.to_string().contains("[1 , 1 ,]"), "{}", sparse_set_64.ctor);

        // Multi-word sparse scalar set with non-zero bit offsets in both words
        let sparse_set_multi_entries = SortedAndDeduppedVec::new(
            vec![
                CollectionEntry::set_entry(100_usize, parse_quote! { 100 }),
                CollectionEntry::set_entry(102_usize, parse_quote! { 102 }),
                CollectionEntry::set_entry(165_usize, parse_quote! { 165 }),
                CollectionEntry::set_entry(166_usize, parse_quote! { 166 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let sparse_set_multi = Generator::new(&parse_quote! { usize }, None, 4).gen_inline_sparse_scalar_lookup(sparse_set_multi_entries);
        assert_eq!(
            sparse_set_multi.type_sig.to_string(),
            ":: frozen_collections :: inline_sets :: InlineSparseScalarLookupSet :: < usize , 4 , 2 >"
        );
        assert!(sparse_set_multi.ctor.to_string().contains("[5 , 6 ,]"), "{}", sparse_set_multi.ctor);
    }

    #[test]
    fn gen_inline_hash_with_and_without_collisions() {
        struct ConstHasher;
        impl Hasher<usize> for ConstHasher {
            fn hash_one(&self, _value: &usize) -> u64 {
                0
            }
        }

        struct IdentityHasher;
        impl Hasher<usize> for IdentityHasher {
            fn hash_one(&self, value: &usize) -> u64 {
                *value as u64
            }
        }

        let ht = quote!(H);
        let hc = quote!(H);

        // Map with collisions
        let coll_entries = DeduppedVec::using_cmp(
            vec![
                CollectionEntry::map_entry(0_usize, parse_quote! { 0 }, parse_quote! { 10 }),
                CollectionEntry::map_entry(1_usize, parse_quote! { 1 }, parse_quote! { 20 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let coll_map =
            Generator::new(&parse_quote! { usize }, Some(&parse_quote! { i32 }), 2).gen_inline_hash(coll_entries, &ConstHasher, &ht, &hc);
        assert!(
            coll_map.type_sig.to_string().contains("InlineHashMap :: <"),
            "{}",
            coll_map.type_sig
        );
        assert!(coll_map.ctor.to_string().contains("InlineHashTable :: <"), "{}", coll_map.ctor);

        // Set with collisions
        let coll_set_entries = DeduppedVec::using_cmp(
            vec![
                CollectionEntry::set_entry(0_usize, parse_quote! { 0 }),
                CollectionEntry::set_entry(1_usize, parse_quote! { 1 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let coll_set = Generator::new(&parse_quote! { usize }, None, 2).gen_inline_hash(coll_set_entries, &ConstHasher, &ht, &hc);
        assert!(
            coll_set.type_sig.to_string().contains("InlineHashSet :: < usize , 2 ,"),
            "{}",
            coll_set.type_sig
        );

        // Map without collisions (keys 0 and 4 require 8 slots so empty slots=0 and non-empty slots=1,2 are both present)
        let no_coll_entries = DeduppedVec::using_cmp(
            vec![
                CollectionEntry::map_entry(0_usize, parse_quote! { 0 }, parse_quote! { 10 }),
                CollectionEntry::map_entry(4_usize, parse_quote! { 4 }, parse_quote! { 40 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let no_coll_map = Generator::new(&parse_quote! { usize }, Some(&parse_quote! { i32 }), 2).gen_inline_hash(
            no_coll_entries,
            &IdentityHasher,
            &ht,
            &hc,
        );
        assert!(
            no_coll_map.type_sig.to_string().contains("InlineHashMapNoCollisions :: <"),
            "{}",
            no_coll_map.type_sig
        );
        assert!(
            no_coll_map.ctor.to_string().contains("InlineHashTableNoCollisions :: <"),
            "{}",
            no_coll_map.ctor
        );
        assert!(
            no_coll_map.ctor.to_string().contains("[1 , 0 , 0 , 0 , 2 , 0 , 0 , 0 ,]"),
            "{}",
            no_coll_map.ctor
        );

        // Set without collisions
        let no_coll_set_entries = DeduppedVec::using_cmp(
            vec![
                CollectionEntry::set_entry(0_usize, parse_quote! { 0 }),
                CollectionEntry::set_entry(4_usize, parse_quote! { 4 }),
            ],
            |a, b| a.key.cmp(&b.key),
        );
        let no_coll_set = Generator::new(&parse_quote! { usize }, None, 2).gen_inline_hash(no_coll_set_entries, &IdentityHasher, &ht, &hc);
        assert!(
            no_coll_set
                .type_sig
                .to_string()
                .contains("InlineHashSetNoCollisions :: < usize , 2 ,"),
            "{}",
            no_coll_set.type_sig
        );
    }

    #[test]
    fn inject_underscores_formats_numbers_and_suffixes() {
        assert_eq!(Generator::inject_underscores(quote!(123)).to_string(), "123");
        assert_eq!(Generator::inject_underscores(quote!(1234)).to_string(), "1_234");
        assert_eq!(Generator::inject_underscores(quote!(1234567)).to_string(), "1_234_567");
        assert_eq!(Generator::inject_underscores(quote!(123usize)).to_string(), "123usize");
        assert_eq!(Generator::inject_underscores(quote!(1234567usize)).to_string(), "1_234_567usize");
        assert_eq!(Generator::inject_underscores(quote!(1234567u64)).to_string(), "1_234_567u64");
    }
}
