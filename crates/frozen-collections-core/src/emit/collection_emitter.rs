//! Implementation of collection emitter.

use crate::analyzers::{
    Effort, MAX_PERFECT_HASH_KEYS, PerfectHash, ScalarKeyAnalysisResult, SliceKeyAnalysisResult, analyze_scalar_keys, analyze_slice_keys,
    find_byte_positions, find_byte_positions_with, find_perfect_hash, find_scalar_magic, find_unique_subslices, has_collisions,
};
#[cfg(feature = "compact_str")]
use crate::analyzers::{StringKeyType, analyze_string_key_type};
use crate::emit::collection_entry::CollectionEntry;
use crate::emit::generator::{Generator, Output, PerfectLayout};
use crate::hash_tables::{HashTable, InlineLayout, MAX_INLINE_LAYOUT_KEYS, find_inline_layout};
use crate::hashers::{
    BridgeHasher, BytesHasher, LeftRangeHasher, LengthHasher, RightRangeHasher, ScalarHasher, StableState, hash_byte_slice,
};
use crate::traits::{Hasher, LargeCollection, Scalar};
use crate::utils::{DeduppedVec, RangedEq, SortedAndDeduppedVec};
use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::{Type, Visibility, parse_quote};

#[cfg(feature = "macros")]
use crate::emit::NonLiteralKey;

#[cfg(not(feature = "std"))]
use {alloc::string::String, alloc::string::ToString, alloc::vec::Vec};

/// Emits frozen collection source code for use within a Rust build script.
///
/// This type makes it possible for a Rust build script to generate frozen collection
/// declarations. The build script can read data from arbitrary sources and then emit
/// it in the efficient frozen collection format. Analysis on the data is performed
/// automatically such that the generated frozen collection uses an optimized layout
/// and lookup algorithm.
///
/// # Example
///
/// ```no_run
/// # use frozen_collections_core::emit::*;
/// use std::env;
/// use std::fs::File;
/// use std::io::{BufWriter, Write};
/// use std::path::Path;
/// use syn::parse_quote;
///
/// fn main() {
///     let out_dir = env::var_os("OUT_DIR").unwrap();
///     let dest_path = Path::new(&out_dir).join("data.rs");
///     let mut file = BufWriter::new(File::create(dest_path).unwrap());
///
///     // Here's the set of entries that will be added to the generated
///     // collection. In this example, it's just a simple literal vector,
///     // but you can imagine getting this data from a JSON file or even
///     // from an online source.
///     let entries = vec![
///         CollectionEntry::map_entry("Hello", parse_quote! { "hello" }, parse_quote! { 42 }),
///         CollectionEntry::map_entry("World", parse_quote! { "world" }, parse_quote! { 24 }),
///     ];
///
///     // Create the emitter, configures it, and runs it. The result is a
///     // `TokenStream` which represents the code needed to create the
///     // frozen collection.
///     let map = CollectionEmitter::new(&parse_quote! { &'static str })
///         .value_type(&parse_quote! { i32 })
///         .symbol_name("MY_MAP")
///         .alias_name("MyMap")
///         .static_instance(true)
///         .emit_hash_collection(entries)
///         .unwrap();
///
///     // Write the generated frozen collection code to the file.
///     writeln!(file, "{map}").unwrap();
///     file.flush().unwrap();
///
///     // giving a directive to cargo to re-run the build script if it changes
///     println!("cargo::rerun-if-changed=build.rs");
/// }
/// ```
///
/// If you put the above in a `build.rs` file, Cargo will automatically execute it and
/// generate a file called `data.rs` in the `target` directory. You can then include
/// this file in your Rust code to access the generated frozen collection. For example:
///
/// ```ignore
/// include!(concat!(env!("OUT_DIR"), "/data.rs"));
///
/// fn main() {
///     println!("{MY_MAP:?}");
/// }
/// ```
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Builder flags represent orthogonal compile-time codegen options"
)]
pub struct CollectionEmitter {
    pub(crate) key_type: Type,
    pub(crate) value_type: Option<Type>,
    symbol_name: Option<String>,
    alias_name: Option<String>,
    const_keys: bool,
    const_values: bool,
    visibility: Visibility,
    is_mutable: bool,
    is_static: bool,
    has_std: bool,

    #[cfg(feature = "macros")]
    pub(crate) inferred_key_type: bool,

    #[cfg(feature = "macros")]
    pub(crate) inferred_value_type: bool,

    #[cfg(feature = "macros")]
    pub(crate) use_compact_str: bool,
}

impl CollectionEmitter {
    /// Creates a new `CollectionEmitter` instance.
    ///
    /// The `key_type` parameter specifies the type of the keys in the collection.
    /// For sets, this represents the type of value in the set.
    ///
    /// # Example
    ///
    /// ```
    /// # use frozen_collections_core::emit::CollectionEmitter;
    /// use syn::parse_quote;
    ///
    /// let emitter = CollectionEmitter::new(&parse_quote! { &'static str });
    /// ```
    #[must_use]
    pub fn new(key_type: &Type) -> Self {
        Self {
            key_type: key_type.clone(),
            value_type: None,
            symbol_name: None,
            alias_name: None,
            const_keys: false,
            const_values: false,
            visibility: Visibility::Inherited,
            is_static: false,
            is_mutable: false,
            has_std: cfg!(feature = "std"),

            #[cfg(feature = "macros")]
            inferred_key_type: false,

            #[cfg(feature = "macros")]
            inferred_value_type: false,

            #[cfg(feature = "macros")]
            use_compact_str: cfg!(feature = "compact_str"),
        }
    }

    #[cfg(feature = "macros")]
    #[must_use]
    pub(crate) fn new_with_inferred_key_type() -> Self {
        let mut result = Self::new(&syn::parse_quote! { _ });
        result.inferred_key_type = true;
        result
    }

    #[cfg(feature = "macros")]
    #[must_use]
    pub(crate) fn new_with_inferred_types() -> Self {
        let mut result = Self::new(&syn::parse_quote! { _ });
        result.value_type = Some(syn::parse_quote! { _ });
        result.inferred_key_type = true;
        result.inferred_value_type = true;
        result
    }

    /// When emitting a map, this specifies the types of the map's values.
    ///
    /// If the emitter's value type is not initialized, then the emitter will emit a set.
    #[must_use]
    pub fn value_type(mut self, value_type: &Type) -> Self {
        self.value_type = Some(value_type.clone());
        self
    }

    /// Specifies the name of the symbol to which the generated frozen collection will be assigned.
    ///
    /// If a symbol name isn't given, then the map will be emitted as an expression rather than
    /// a statement.
    #[must_use]
    pub fn symbol_name(mut self, symbol_name: &str) -> Self {
        self.symbol_name = Some(symbol_name.to_string());
        self
    }

    /// Specifies the name of the alias type that will be generated for the collection.
    ///
    /// This is the name used as an alias to the generated collection type. If
    /// an alias name is not provided, no alias is created. Note that setting an alias also
    /// requires setting a symbol name.
    #[must_use]
    pub fn alias_name(mut self, alias_name: &str) -> Self {
        self.alias_name = Some(alias_name.to_string());
        self
    }

    /// Specifies whether the keys in the collection are `const`.
    #[must_use]
    pub const fn const_keys(mut self, const_keys: bool) -> Self {
        self.const_keys = const_keys;
        self
    }

    /// Specifies whether the values in the collection are `const`.
    #[must_use]
    pub const fn const_values(mut self, const_values: bool) -> Self {
        self.const_values = const_values;
        self
    }

    /// Specifies the visibility of the generated symbol.
    ///
    /// The default is [`Visibility::Inherited`]. Setting a non-inherited visibility is only
    /// valid when emitting a `static` collection with a symbol name; otherwise emitting fails
    /// with an error.
    #[must_use]
    pub fn visibility(mut self, visibility: Visibility) -> Self {
        self.visibility = visibility;
        self
    }

    /// Specifies whether the generated collection is a static instance.
    #[must_use]
    pub const fn static_instance(mut self, static_instance: bool) -> Self {
        self.is_static = static_instance;
        self
    }

    /// Specifies whether the generated collection is mutable.
    #[must_use]
    pub const fn mutable(mut self, mutable: bool) -> Self {
        self.is_mutable = mutable;
        self
    }

    /// Emits a frozen hash collection.
    ///
    /// If the emitter's value type has been set, this emits a map. Otherwise, it emits a set.
    ///
    /// Keys are hashed both here, and by the generated code. When these run on machines with a different pointer size or
    /// byte order, lookups only work if the key's [`Hash`](core::hash::Hash) implementation does the same thing on both.
    /// This is the case for most types, but not for slices and arrays of `usize` or `isize`. Slices and arrays of other
    /// integers only depend on the byte order.
    ///
    /// # Errors
    ///
    /// This function fails if the emitter was misconfigured.
    pub fn emit_hash_collection<K>(&self, mut entries: Vec<CollectionEntry<K>>) -> Result<TokenStream, String>
    where
        K: core::hash::Hash + Eq,
    {
        self.clean_values(&mut entries);

        let seed = SEED;
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "any seed is fine to find duplicates")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "any seed is fine to find duplicates")]
        let hasher = BridgeHasher::new(StableState::with_seed(seed));
        let entries = DeduppedVec::using_hash(entries, |x| hasher.hash_one(&x.key), |x, y| x.key == y.key);

        let mut generator = self.preflight(entries.len())?;
        let output = if entries.len() < 4 {
            generator.gen_inline_scan(entries)
        } else {
            let keys: Vec<&K> = entries.iter().map(|x| &x.key).collect();
            let hash = |seed, i: usize| BridgeHasher::new(StableState::with_seed(seed)).hash_one(keys[i]);
            let mut seed = seed;
            if let Some(perfect) = find_perfect_hash(entries.len(), seed, Effort::COMPILE_TIME, hash) {
                seed = perfect.seed;
                generator.num_hash_slots = Some(perfect.num_hash_slots);
            } else if let Some(layout) = find_inline_layout(entries.len(), seed, hash) {
                seed = layout.seed;
                generator.perfect_layout = Some(PerfectLayout {
                    layout,
                    // comparing a few bytes is as fast as looking at a tag
                    use_tags: size_of::<K>() > size_of::<u64>(),
                });
            }

            let hasher = BridgeHasher::new(StableState::with_seed(seed));
            let seed = Generator::inject_underscores(seed.to_token_stream());
            generator.gen_inline_hash(
                entries,
                &hasher,
                &quote!(::frozen_collections::hashers::BridgeHasher<::frozen_collections::hashers::StableState>),
                &quote!(::frozen_collections::hashers::BridgeHasher::new(::frozen_collections::hashers::StableState::with_seed(#seed))),
            )
        };

        Ok(self.postflight(output))
    }

    /// Emits a frozen ordered collection.
    ///
    /// If the emitter's value type has been set, this emits a map. Otherwise, it emits a set.
    ///
    /// # Errors
    ///
    /// This function fails if the emitter was misconfigured.
    pub fn emit_ordered_collection<K>(&self, mut entries: Vec<CollectionEntry<K>>) -> Result<TokenStream, String>
    where
        K: Ord,
    {
        self.clean_values(&mut entries);

        let entries = SortedAndDeduppedVec::new(entries, |x, y| x.key.cmp(&y.key));

        let generator = self.preflight(entries.len())?;
        let output = if entries.len() < 4 {
            generator.gen_inline_scan(entries.into())
        } else {
            generator.gen_inline_eytzinger_search(entries)
        };

        Ok(self.postflight(output))
    }

    /// Emits a frozen scalar collection.
    ///
    /// If the emitter's value type has been set, this emits a map. Otherwise, it emits a set.
    ///
    /// # Errors
    ///
    /// This function fails if the emitter was misconfigured.
    pub fn emit_scalar_collection<K>(&self, mut entries: Vec<CollectionEntry<K>>) -> Result<TokenStream, String>
    where
        K: Scalar,
    {
        self.clean_values(&mut entries);

        let entries = SortedAndDeduppedVec::new(entries, |x, y| x.key.cmp(&y.key));

        // Tables indexed by key contain the bounds of the indices, which must be the same on the host and on the target.
        let analysis = if K::TARGET_DEPENDENT_INDEX {
            ScalarKeyAnalysisResult::General
        } else {
            analyze_scalar_keys(entries.iter().map(|x| x.key))
        };

        let mut generator = self.preflight(entries.len())?;
        let output = match analysis {
            ScalarKeyAnalysisResult::DenseRange => generator.gen_inline_dense_scalar_lookup(entries),
            ScalarKeyAnalysisResult::SparseRange => generator.gen_inline_sparse_scalar_lookup(entries),
            ScalarKeyAnalysisResult::General => {
                if entries.len() < 8 {
                    generator.gen_inline_scan(entries.into())
                } else {
                    // Magic hashing consumes every index bit, so it needs the index computed here on the host to match the
                    // one computed on the target. ScalarHasher only consumes low-order bits, which match even for `isize`.
                    let magic = if K::TARGET_DEPENDENT_INDEX {
                        None
                    } else {
                        let key_indices: Vec<usize> = entries.iter().map(|e| e.key.index()).collect();
                        let magic = find_scalar_magic(&key_indices);

                        let hash_codes: Vec<u64> = match magic {
                            Some((mul, shift)) => key_indices.iter().map(|&index| (index as u64).wrapping_mul(mul) >> shift).collect(),
                            None => key_indices.iter().map(|&index| index as u64).collect(),
                        };

                        let hash = |seed, i: usize| (key_indices[i] as u64).wrapping_mul(seed | 1);
                        if has_collisions(&hash_codes, None)
                            && let Some(layout) = find_inline_layout(entries.len(), SCALAR_SEED, hash)
                        {
                            let mul = layout.seed | 1;
                            generator.perfect_layout = Some(PerfectLayout { layout, use_tags: false });
                            Some((mul, 0))
                        } else {
                            magic
                        }
                    };

                    if let Some((mul, shift)) = magic {
                        struct MagicHasher {
                            mul: u64,
                            shift: u32,
                        }
                        impl<T: Scalar> Hasher<T> for MagicHasher {
                            fn hash_one(&self, value: &T) -> u64 {
                                (value.index() as u64).wrapping_mul(self.mul) >> self.shift
                            }
                        }

                        let mul_lit = Generator::inject_underscores(mul.to_token_stream());
                        let shift_lit = Generator::inject_underscores(shift.to_token_stream());
                        generator.gen_inline_hash(
                            entries.into(),
                            &MagicHasher { mul, shift },
                            &quote! { ::frozen_collections::hashers::InlineScalarMagicHasher::<#mul_lit, #shift_lit> },
                            &quote! { ::frozen_collections::hashers::InlineScalarMagicHasher::<#mul_lit, #shift_lit> },
                        )
                    } else {
                        generator.gen_inline_hash(
                            entries.into(),
                            &ScalarHasher,
                            &quote! { ::frozen_collections::hashers::ScalarHasher },
                            &quote! { ::frozen_collections::hashers::ScalarHasher {} },
                        )
                    }
                }
            }
        };

        Ok(self.postflight(output))
    }

    /// Emits a frozen string collection.
    ///
    /// If the emitter's value type has been set, this emits a map. Otherwise, it emits a set.
    ///
    /// # Errors
    ///
    /// This function fails if the emitter was misconfigured.
    pub fn emit_string_collection(&self, mut entries: Vec<CollectionEntry<String>>) -> Result<TokenStream, String> {
        self.clean_values(&mut entries);

        #[cfg(feature = "compact_str")]
        let use_compact =
            !self.const_keys && analyze_string_key_type(entries.iter().map(|e| e.key.as_str())) == StringKeyType::CompactString;

        #[cfg(feature = "compact_str")]
        if use_compact {
            for entry in &mut entries {
                let orig = entry.key_expr.clone();
                entry.key_expr = parse_quote!(::frozen_collections::CompactString::from(#orig));
            }
        }

        let entries = DeduppedVec::using_cmp(entries, |x, y| x.key.cmp(&y.key));

        #[cfg(feature = "compact_str")]
        let compact_key_type: Type = parse_quote!(::frozen_collections::CompactString);

        let mut generator = {
            #[cfg(feature = "compact_str")]
            {
                if use_compact {
                    self.preflight_with_key_type(entries.len(), &compact_key_type)?
                } else {
                    self.preflight(entries.len())?
                }
            }

            #[cfg(not(feature = "compact_str"))]
            {
                self.preflight(entries.len())?
            }
        };

        // when the macros infer the type of string keys, they always end up with `&str`
        #[cfg(feature = "macros")]
        let inferred_key_type = self.inferred_key_type;
        #[cfg(not(feature = "macros"))]
        let inferred_key_type = false;

        let key_lengths = || entries.iter().map(|x| x.key.len());
        generator.key_length_range = key_lengths()
            .min()
            .zip(key_lengths().max())
            .filter(|&(min, max)| RangedEq::select(min, max).is_some())
            .filter(|_| inferred_key_type || is_string_type(&generator.key_type));

        let output = if entries.len() < 4 {
            generator.gen_inline_scan(entries)
        } else {
            let key_bytes: Vec<&[u8]> = entries.iter().map(|x| x.key.as_bytes()).collect();
            let StringHashPlan {
                analysis,
                positions,
                seed,
                num_hash_slots,
                layout,
            } = StringHashPlan::new(&key_bytes, SEED);

            generator.num_hash_slots = num_hash_slots;
            generator.perfect_layout = layout.map(|layout| PerfectLayout { layout, use_tags: true });
            let bh = StableState::with_seed(seed);

            match analysis {
                SliceKeyAnalysisResult::LeftHandSubslice(range) => {
                    let hasher = LeftRangeHasher::new(bh, range.clone());
                    let seed = Generator::inject_underscores(seed.to_token_stream());
                    let range_start = Generator::inject_underscores(Literal::usize_unsuffixed(range.start).to_token_stream());
                    let range_end = Generator::inject_underscores(Literal::usize_unsuffixed(range.end).to_token_stream());

                    generator.gen_inline_hash(
                        entries,
                        &hasher,
                        &quote! {::frozen_collections::hashers::InlineLeftRangeHasher::<#range_start, #range_end, ::frozen_collections::hashers::StableState> },
                        &quote! {::frozen_collections::hashers::InlineLeftRangeHasher::<#range_start, #range_end, ::frozen_collections::hashers::StableState>::new(::frozen_collections::hashers::StableState::with_seed(#seed))})
                }

                SliceKeyAnalysisResult::RightHandSubslice(range) => {
                    let hasher = RightRangeHasher::new(bh, range.clone());
                    let seed = Generator::inject_underscores(seed.to_token_stream());
                    let range_start = Generator::inject_underscores(Literal::usize_unsuffixed(range.start).to_token_stream());
                    let range_end = Generator::inject_underscores(Literal::usize_unsuffixed(range.end).to_token_stream());

                    generator.gen_inline_hash(
                        entries,
                        &hasher,
                        &quote! {::frozen_collections::hashers::InlineRightRangeHasher::<#range_start, #range_end, ::frozen_collections::hashers::StableState> },
                        &quote! {::frozen_collections::hashers::InlineRightRangeHasher::<#range_start, #range_end, ::frozen_collections::hashers::StableState>::new(::frozen_collections::hashers::StableState::with_seed(#seed))})
                }

                SliceKeyAnalysisResult::Length => {
                    let hasher = LengthHasher;

                    generator.gen_inline_hash(
                        entries,
                        &hasher,
                        &quote! { ::frozen_collections::hashers::LengthHasher },
                        &quote! { ::frozen_collections::hashers::LengthHasher },
                    )
                }

                SliceKeyAnalysisResult::General => {
                    if let Some((positions, count, mul)) = positions {
                        struct BytePosHasher {
                            positions: [usize; 4],
                            count: usize,
                            mul: u64,
                        }
                        impl Hasher<String> for BytePosHasher {
                            fn hash_one(&self, value: &String) -> u64 {
                                hash_byte_positions(value.as_bytes(), &self.positions[..self.count], self.mul)
                            }
                        }

                        let p0 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[0]).to_token_stream());
                        let p1 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[1]).to_token_stream());
                        let p2 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[2]).to_token_stream());
                        let p3 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[3]).to_token_stream());
                        let count_lit = Generator::inject_underscores(Literal::usize_unsuffixed(count).to_token_stream());
                        let mul_lit = Generator::inject_underscores(mul.to_token_stream());

                        generator.gen_inline_hash(
                            entries,
                            &BytePosHasher { positions, count, mul },
                            &quote!(::frozen_collections::hashers::InlineBytePositionsHasher::<#p0, #p1, #p2, #p3, #count_lit, #mul_lit>),
                            &quote!(::frozen_collections::hashers::InlineBytePositionsHasher::<#p0, #p1, #p2, #p3, #count_lit, #mul_lit>),
                        )
                    } else {
                        let hasher = BytesHasher::new(bh);
                        let seed = Generator::inject_underscores(seed.to_token_stream());

                        generator.gen_inline_hash(entries,
                                                  &hasher,
                                                  &quote!(::frozen_collections::hashers::BytesHasher<::frozen_collections::hashers::StableState>),
                                                  &quote!(::frozen_collections::hashers::BytesHasher::new(::frozen_collections::hashers::StableState::with_seed(#seed))))
                    }
                }
            }
        };

        Ok(self.postflight(output))
    }

    #[cfg(feature = "macros")]
    pub(crate) fn emit_hash_collection_expr(self, entries: Vec<CollectionEntry<NonLiteralKey>>) -> Result<TokenStream, String> {
        let generator = self.preflight(
            // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len, and callers only pass non-empty entries")]
            // #[gamma::skip(expr.increment, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len")]
            entries.len(),
        )?;
        let output = generator.gen_fz_hash(entries);
        Ok(self.postflight(output))
    }

    #[cfg(feature = "macros")]
    pub(crate) fn emit_ordered_collection_expr(self, entries: Vec<CollectionEntry<NonLiteralKey>>) -> Result<TokenStream, String> {
        let generator = self.preflight(
            // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len, and callers only pass non-empty entries")]
            // #[gamma::skip(expr.increment, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len")]
            entries.len(),
        )?;
        let output = generator.gen_fz_ordered(entries);
        Ok(self.postflight(output))
    }

    #[cfg(feature = "macros")]
    pub(crate) fn emit_scalar_collection_expr(self, entries: Vec<CollectionEntry<NonLiteralKey>>) -> Result<TokenStream, String> {
        let generator = self.preflight(
            // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len, and callers only pass non-empty entries")]
            // #[gamma::skip(expr.increment, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len")]
            entries.len(),
        )?;
        let output = generator.gen_fz_scalar(entries);
        Ok(self.postflight(output))
    }

    #[cfg(feature = "macros")]
    pub(crate) fn emit_string_collection_expr(self, entries: Vec<CollectionEntry<NonLiteralKey>>) -> Result<TokenStream, String> {
        if self.inferred_key_type && self.use_compact_str {
            let compact_key_type: Type = parse_quote!(::frozen_collections::CompactString);
            let mut generator = self.preflight_with_key_type(
                // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len, and callers only pass non-empty entries")]
                // #[gamma::skip(expr.increment, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len")]
                entries.len(),
                &compact_key_type,
            )?;
            generator.fz_string_ctor = crate::emit::generator::FzStringCtor::NewCompact;
            let output = generator.gen_fz_string(entries);
            return Ok(self.postflight(output));
        }

        let mut generator = self.preflight(
            // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len, and callers only pass non-empty entries")]
            // #[gamma::skip(expr.increment, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len")]
            entries.len(),
        )?;
        if !self.inferred_key_type {
            generator.fz_string_ctor = crate::emit::generator::FzStringCtor::FromArray;
        }
        let output = generator.gen_fz_string(entries);
        Ok(self.postflight(output))
    }

    fn clean_values<K>(&self, entries: &mut [CollectionEntry<K>]) {
        if self.value_type.is_none() {
            for e in entries.iter_mut() {
                e.value_expr = parse_quote! { () };
            }
        }
    }

    fn preflight(&self, len: usize) -> Result<Generator, String> {
        self.preflight_with_key_type(len, &self.key_type)
    }

    fn preflight_with_key_type(&self, len: usize, key_type: &Type) -> Result<Generator, String> {
        if self.is_static && self.is_mutable {
            Err("mutable is not allowed for static collections".to_string())
        } else if self.is_static && self.symbol_name.is_none() {
            Err("symbol_name is required for static collections".to_string())
        } else if self.is_mutable && self.symbol_name.is_none() {
            Err("symbol_name is required for mutable collections".to_string())
        } else if self.alias_name.is_some() && self.symbol_name.is_none() {
            Err("alias_name cannot be used without symbol_name".to_string())
        } else if !matches!(self.visibility, Visibility::Inherited) && !self.is_static {
            Err("visibility is only allowed for static collections".to_string())
        } else if !self.has_std && self.is_static && !(self.const_keys && self.const_values) {
            Err("static collections with non-const keys or values require the \"std\" feature for LazyLock support".to_string())
        } else {
            Ok(Generator::new(key_type, self.value_type.as_ref(), len))
        }
    }

    #[expect(clippy::option_if_let_else, reason = "Reads better without the recommended sugar")]
    fn postflight(&self, output: Output) -> TokenStream {
        let type_sig = output.type_sig;
        let ctor = output.ctor;
        let visibility = &self.visibility;

        if self.is_static {
            let symbol_name = format_ident!(
                "{}",
                self.symbol_name.as_ref().expect("symbol_name is required for static collections")
            );
            if self.const_keys && self.const_values {
                if let Some(alias_name) = self.alias_name.as_ref() {
                    let alias_name = format_ident!("{}", alias_name);
                    quote!(
                        #visibility type #alias_name = #type_sig;
                        #visibility static #symbol_name: #alias_name = #ctor;
                    )
                } else {
                    quote!(
                        #visibility static #symbol_name: #type_sig = #ctor;
                    )
                }
            } else if let Some(alias_name) = self.alias_name.as_ref() {
                let alias_name = format_ident!("{}", alias_name);
                quote!(
                    #visibility type #alias_name = #type_sig;
                    #visibility static #symbol_name: ::std::sync::LazyLock<#alias_name> = ::std::sync::LazyLock::new(|| { #ctor });
                )
            } else {
                quote!(
                   #visibility static #symbol_name: ::std::sync::LazyLock<#type_sig> = ::std::sync::LazyLock::new(|| { #ctor });
                )
            }
        } else if let Some(symbol_name) = self.symbol_name.as_ref() {
            let symbol_name = format_ident!("{}", symbol_name);
            let mutable = if self.is_mutable { quote!(mut) } else { quote!() };

            if let Some(alias_name) = self.alias_name.as_ref() {
                let alias_name = format_ident!("{}", alias_name);
                quote!(
                    type #alias_name = #type_sig;
                    let #mutable #symbol_name: #alias_name = #ctor;
                )
            } else {
                quote!(
                    let #mutable #symbol_name: #type_sig = #ctor;
                )
            }
        } else {
            ctor
        }
    }
}

/// Returns whether this is a type which is known to compare like a string.
///
/// Other types may have their own idea of what makes them equivalent to a string.
fn is_string_type(ty: &Type) -> bool {
    const PATHS: [&str; 9] = [
        "String",
        "std::string::String",
        "alloc::string::String",
        "Box<str>",
        "std::boxed::Box<str>",
        "alloc::boxed::Box<str>",
        "CompactString",
        "compact_str::CompactString",
        "frozen_collections::CompactString",
    ];

    match ty {
        Type::Reference(reference) => matches!(&*reference.elem, Type::Path(path) if path.path.is_ident("str")),
        Type::Path(path) => {
            let path = path.to_token_stream().to_string().replace(' ', "");
            PATHS.contains(&path.trim_start_matches("::"))
        }
        _ => false,
    }
}

/// Returns whether a hash table would have to look through many keys for a lot of its lookups.
fn has_clumps(hash_codes: Vec<u64>) -> bool {
    HashTable::<u64, LargeCollection>::with_num_hash_slots(DeduppedVec::from_unique(hash_codes), |hash_code| *hash_code, None)
        .is_ok_and(|table| table.has_clumps())
}

/// Where to start looking for seeds, such that the same keys always produce the same code.
const SEED: u64 = 0x_dead_beef;

/// Like [`SEED`], for the multipliers of scalar keys.
const SCALAR_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// How to hash a fixed set of string keys.
struct StringHashPlan {
    analysis: SliceKeyAnalysisResult,

    /// The byte positions to hash along with the multiplier to use, when the analysis result is `General`.
    positions: Option<([usize; 4], usize, u64)>,

    seed: u64,

    /// The number of hash slots which avoids all collisions, if there is one.
    num_hash_slots: Option<usize>,

    /// The layout of a perfect hash table, if a regular one has collisions.
    layout: Option<InlineLayout>,
}

impl StringHashPlan {
    fn new(keys: &[&[u8]], seed: u64) -> Self {
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        let bh = StableState::with_seed(seed);
        let analysis = analyze_slice_keys(keys.iter().copied(), &bh);

        // #[gamma::skip(logical.and_remove_right, tag = "equivalent", reason = "find_perfect_hash checks the number of keys as well, this just avoids needless work")]
        if analysis != SliceKeyAnalysisResult::Length
            && keys.len() <= MAX_PERFECT_HASH_KEYS
            && let Some(plan) = Self::find_perfect(keys, seed)
        {
            return plan;
        }

        let mut plan = Self {
            analysis,
            positions: None,
            seed,
            num_hash_slots: None,
            layout: None,
        };

        if plan.analysis == SliceKeyAnalysisResult::General {
            plan.positions = find_byte_positions(keys);

            if plan.positions.is_none()
                && let Some(perfect) = find_perfect_hash(keys.len(), seed, Effort::COMPILE_TIME, |seed, i| {
                    BytesHasher::new(StableState::with_seed(seed)).hash_one(keys[i])
                })
            {
                // we need to hash whole keys, but at least there won't be any collisions
                plan.seed = perfect.seed;
                plan.num_hash_slots = Some(perfect.num_hash_slots);
            }
        }

        // #[gamma::skip(logical.and_remove_left, tag = "equivalent", reason = "find_inline_layout checks the number of keys as well, this just avoids needless work")]
        if keys.len() <= MAX_INLINE_LAYOUT_KEYS
            && has_collisions(&plan.hash_codes(keys), plan.num_hash_slots)
            && let Some(plan) = Self::find_perfect_layout(keys, seed)
        {
            return plan;
        }

        // This only happens for a lot of keys, or for very unusual ones. Hashing whole keys is slower, but not nearly as slow
        // as looking through many keys which have the same hash code.
        if has_clumps(plan.hash_codes(keys)) {
            plan = Self {
                analysis: SliceKeyAnalysisResult::General,
                positions: None,
                seed,
                num_hash_slots: None,
                layout: None,
            };
        }

        plan
    }

    fn hash_codes(&self, keys: &[&[u8]]) -> Vec<u64> {
        keys.iter()
            .map(|key| Self::hash(&self.analysis, self.positions, self.seed, key))
            .collect()
    }

    /// Hashes a key the way generated code does.
    fn hash(analysis: &SliceKeyAnalysisResult, positions: Option<([usize; 4], usize, u64)>, seed: u64, key: &[u8]) -> u64 {
        let bh = StableState::with_seed(seed);
        match analysis {
            SliceKeyAnalysisResult::LeftHandSubslice(range) => hash_byte_slice(&bh, &key[range.clone()]),
            SliceKeyAnalysisResult::RightHandSubslice(range) => hash_byte_slice(&bh, &key[key.len() - range.end..key.len() - range.start]),
            SliceKeyAnalysisResult::Length => key.len() as u64,
            SliceKeyAnalysisResult::General => match positions {
                Some((positions, count, mul)) => hash_byte_positions(key, &positions[..count], mul),
                None => BytesHasher::new(bh).hash_one(key),
            },
        }
    }

    /// Looks for the cheapest way to hash the keys which tells all of them apart, and lays out a perfect hash table.
    fn find_perfect_layout(keys: &[&[u8]], seed: u64) -> Option<Self> {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        let analysis = find_unique_subslices(keys, &StableState::with_seed(seed));

        // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "positions are ignored for other kinds of analysis results, so this only saves time")]
        let positions = if analysis == SliceKeyAnalysisResult::General {
            find_byte_positions_with(keys, 0)
        } else {
            None
        };

        let with_multiplier = |seed| positions.map(|(positions, count)| (positions, count, seed | 1));
        let hash = |seed, i: usize| Self::hash(&analysis, with_multiplier(seed), seed, keys[i]);
        let layout = find_inline_layout(keys.len(), seed, hash)?;

        Some(Self {
            positions: with_multiplier(layout.seed),
            analysis,
            seed: layout.seed,
            num_hash_slots: None,
            layout: Some(layout),
        })
    }

    /// Looks for a way to hash the keys which doesn't produce any collisions.
    fn find_perfect(keys: &[&[u8]], seed: u64) -> Option<Self> {
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "the analysis only uses hashes to compare subslices, so any seed gives the same result")]
        let analysis = find_unique_subslices(keys, &StableState::with_seed(seed));
        let mut positions = None;

        let PerfectHash { seed, num_hash_slots } = match &analysis {
            SliceKeyAnalysisResult::LeftHandSubslice(range) => find_perfect_hash(keys.len(), seed, Effort::COMPILE_TIME, |seed, i| {
                hash_byte_slice(&StableState::with_seed(seed), &keys[i][range.clone()])
            }),

            SliceKeyAnalysisResult::RightHandSubslice(range) => find_perfect_hash(keys.len(), seed, Effort::COMPILE_TIME, |seed, i| {
                let key = keys[i];
                hash_byte_slice(&StableState::with_seed(seed), &key[key.len() - range.end..key.len() - range.start])
            }),

            SliceKeyAnalysisResult::General | SliceKeyAnalysisResult::Length => {
                let (pos, count) = find_byte_positions_with(keys, 0)?;
                let perfect = find_perfect_hash(keys.len(), seed, Effort::COMPILE_TIME, |seed, i| {
                    hash_byte_positions(keys[i], &pos[..count], seed | 1)
                })?;
                positions = Some((pos, count, perfect.seed | 1));
                Some(perfect)
            }
        }?;

        Some(Self {
            analysis,
            positions,
            seed,
            num_hash_slots: Some(num_hash_slots),
            layout: None,
        })
    }
}

/// Produces the same hash codes as `InlineBytePositionsHasher`.
fn hash_byte_positions(key: &[u8], positions: &[usize], mul: u64) -> u64 {
    let mut packed = (key.len() as u64) << 32;
    for (i, &pos) in positions.iter().enumerate() {
        packed |= u64::from(key.get(pos).copied().unwrap_or(0)) << (i * 8);
    }

    let h = packed.wrapping_mul(mul);
    h ^ (h >> 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(feature = "std"))]
    use alloc::{format, vec};
    use syn::parse_quote;

    #[test]
    fn test_preflight_static_and_mutable() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 }).static_instance(true).mutable(true);
        let result = emitter.preflight(10);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "mutable is not allowed for static collections");
    }

    #[test]
    fn test_preflight_static_without_symbol_name() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 }).static_instance(true);
        let result = emitter.preflight(10);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "symbol_name is required for static collections");
    }

    #[test]
    fn test_preflight_mutable_without_symbol_name() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 }).mutable(true);
        let result = emitter.preflight(10);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "symbol_name is required for mutable collections");
    }

    #[test]
    fn test_preflight_alias_without_symbol_name() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 }).alias_name("Alias");
        let result = emitter.preflight(10);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "alias_name cannot be used without symbol_name");
    }

    #[test]
    fn test_preflight_valid_static() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("SYMBOL")
            .static_instance(true)
            .const_keys(true)
            .const_values(true);
        let result = emitter.preflight(10);
        let _ = result.unwrap();
    }

    #[test]
    fn test_preflight_valid_mutable() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 }).symbol_name("SYMBOL").mutable(true);
        let result = emitter.preflight(10);
        let _ = result.unwrap();
    }

    #[test]
    fn test_preflight_valid_alias() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("SYMBOL")
            .alias_name("Alias");
        let result = emitter.preflight(10);
        let _ = result.unwrap();
    }

    #[test]
    fn test_preflight_valid() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 });
        let result = emitter.preflight(10);
        let _ = result.unwrap();
    }

    #[test]
    fn test_preflight_no_std_static_non_const() {
        let mut emitter = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("SYMBOL")
            .static_instance(true);
        emitter.has_std = false;
        let result = emitter.preflight(10);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "static collections with non-const keys or values require the \"std\" feature for LazyLock support"
        );
    }

    #[test]
    fn test_preflight_no_std_static_const_ok() {
        let mut emitter = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("SYMBOL")
            .static_instance(true)
            .const_keys(true)
            .const_values(true);
        emitter.has_std = false;
        let result = emitter.preflight(10);
        let _ = result.unwrap();
    }

    #[test]
    fn test_preflight_no_std_static_partial_const() {
        let mut emitter = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("SYMBOL")
            .static_instance(true)
            .const_keys(true)
            .const_values(false);
        emitter.has_std = false;
        let result = emitter.preflight(10);
        let _ = result.unwrap_err();
        let v: Vec<CollectionEntry<i32>> = Vec::new();

        let result = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("SYMBOL")
            .emit_hash_collection(v)
            .unwrap()
            .to_string();

        assert_eq!(
            "let SYMBOL : :: frozen_collections :: inline_sets :: InlineScanSet :: < i32 , 0 > = :: frozen_collections :: inline_sets :: InlineScanSet :: < i32 , 0 > :: new (:: frozen_collections :: inline_maps :: InlineScanMap :: < i32 , () , 0 > :: new_raw ([])) ;",
            result
        );
    }

    #[test]
    fn test_preflight_with_key_type_overrides() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 });
        let generator = emitter.preflight_with_key_type(5, &parse_quote! { String }).unwrap();
        let dbg = format!("{generator:?}");
        assert!(dbg.contains("String"), "{dbg}");
        assert!(dbg.contains('5'), "{dbg}");

        let g2 = emitter.preflight(7).unwrap();
        assert!(format!("{g2:?}").contains('7'));
    }

    #[test]
    fn test_preflight_with_key_type_validates() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 }).static_instance(true).mutable(true);
        let result = emitter.preflight_with_key_type(5, &parse_quote! { String });
        _ = result.unwrap_err();
    }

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
        // Empty collections use CompactString since analyze_string_key_type returns CompactString for empty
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
    fn test_new_and_inferred_defaults() {
        let e = CollectionEmitter::new(&parse_quote! { i32 });
        assert!(!e.is_mutable);
        #[cfg(feature = "macros")]
        {
            assert!(!e.inferred_key_type);
            assert!(!e.inferred_value_type);

            let inferred = CollectionEmitter::new_with_inferred_types();
            assert!(inferred.value_type.is_some());
            assert!(inferred.inferred_key_type);
            assert!(inferred.inferred_value_type);
        }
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
    fn test_hash_and_ordered_thresholds_and_errors() {
        let emitter = CollectionEmitter::new(&parse_quote! { i32 }).value_type(&parse_quote! { i32 });

        let entries3 = vec![
            CollectionEntry::map_entry(10, parse_quote!(10), parse_quote!(1)),
            CollectionEntry::map_entry(20, parse_quote!(20), parse_quote!(2)),
            CollectionEntry::map_entry(30, parse_quote!(30), parse_quote!(3)),
        ];
        let entries4 = vec![
            CollectionEntry::map_entry(10, parse_quote!(10), parse_quote!(1)),
            CollectionEntry::map_entry(20, parse_quote!(20), parse_quote!(2)),
            CollectionEntry::map_entry(30, parse_quote!(30), parse_quote!(3)),
            CollectionEntry::map_entry(40, parse_quote!(40), parse_quote!(4)),
        ];

        let hash3 = emitter.emit_hash_collection(entries3.clone()).unwrap().to_string();
        assert!(hash3.contains("InlineScanMap"), "{hash3}");

        let hash4 = emitter.emit_hash_collection(entries4.clone()).unwrap().to_string();
        assert!(hash4.contains("InlineHashMap"), "{hash4}");
        assert!(!hash4.contains("InlineScanMap"), "{hash4}");

        // Verify the hash table layout matches the seed we should end up with
        let keys: Vec<i32> = entries4.iter().map(|x| x.key).collect();
        let perfect = find_perfect_hash(keys.len(), SEED, Effort::COMPILE_TIME, |seed, i| {
            BridgeHasher::new(StableState::with_seed(seed)).hash_one(&keys[i])
        })
        .unwrap();
        let expected_hasher = BridgeHasher::new(StableState::with_seed(perfect.seed));
        let expected_dedup = DeduppedVec::using_hash(entries4.clone(), |x| expected_hasher.hash_one(&x.key), |x, y| x.key == y.key);
        let expected_seed = Generator::inject_underscores(perfect.seed.to_token_stream());
        let mut expected_generator = emitter.preflight(expected_dedup.len()).unwrap();
        expected_generator.num_hash_slots = Some(perfect.num_hash_slots);
        let expected_hash4 = expected_generator
            .gen_inline_hash(
                expected_dedup,
                &expected_hasher,
                &quote!(::frozen_collections::hashers::BridgeHasher<::frozen_collections::hashers::StableState>),
                &quote!(::frozen_collections::hashers::BridgeHasher::new(::frozen_collections::hashers::StableState::with_seed(#expected_seed))),
            )
            .ctor
            .to_string();
        assert_eq!(hash4, expected_hash4);

        #[cfg(feature = "emit")]
        {
            let ord3 = emitter.emit_ordered_collection(entries3).unwrap().to_string();
            assert!(ord3.contains("InlineScanMap"), "{ord3}");

            let ord4 = emitter.emit_ordered_collection(entries4).unwrap().to_string();
            assert!(ord4.contains("InlineEytzingerSearchMap"), "{ord4}");

            let bad = CollectionEmitter::new(&parse_quote! { i32 }).static_instance(true);
            _ = bad.emit_ordered_collection(Vec::<CollectionEntry<i32>>::new()).unwrap_err();
        }
        #[cfg(not(feature = "emit"))]
        {
            let _ = (entries3, entries4);
        }

        // String collection error path with compact_str and seed-exact layout check
        let bad_str = CollectionEmitter::new(&parse_quote! { &'static str }).static_instance(true);
        let short_entries = vec![
            CollectionEntry::set_entry("Hi".to_string(), parse_quote!("Hi")),
            CollectionEntry::set_entry("Lo".to_string(), parse_quote!("Lo")),
        ];
        _ = bad_str.emit_string_collection(short_entries).unwrap_err();

        let str4_entries = vec![
            CollectionEntry::map_entry("alpha".to_string(), parse_quote!("alpha"), parse_quote!(1)),
            CollectionEntry::map_entry("bravo".to_string(), parse_quote!("bravo"), parse_quote!(2)),
            CollectionEntry::map_entry("delta".to_string(), parse_quote!("delta"), parse_quote!(3)),
            CollectionEntry::map_entry("gamma".to_string(), parse_quote!("gamma"), parse_quote!(4)),
        ];
        let str_emitter = CollectionEmitter::new(&parse_quote! { &'static str })
            .value_type(&parse_quote! { i32 })
            .const_keys(true);
        let str4 = str_emitter.emit_string_collection(str4_entries.clone()).unwrap().to_string();
        let expected_dedup_str = DeduppedVec::using_cmp(str4_entries, |x, y| x.key.cmp(&y.key));
        let str4_keys: Vec<&[u8]> = expected_dedup_str.iter().map(|x| x.key.as_bytes()).collect();
        let plan = StringHashPlan::new(&str4_keys, SEED);
        let expected_seed = Generator::inject_underscores(plan.seed.to_token_stream());
        let bh = StableState::with_seed(plan.seed);
        let range = 0..1;
        assert_eq!(plan.analysis, SliceKeyAnalysisResult::LeftHandSubslice(range.clone()));
        let expected_str_hasher = LeftRangeHasher::new(bh, range.clone());
        let rs = Generator::inject_underscores(Literal::usize_unsuffixed(range.start).to_token_stream());
        let re = Generator::inject_underscores(Literal::usize_unsuffixed(range.end).to_token_stream());
        let mut expected_generator = str_emitter.preflight(expected_dedup_str.len()).unwrap();
        expected_generator.num_hash_slots = plan.num_hash_slots;
        let expected_str4 = expected_generator
            .gen_inline_hash(
                expected_dedup_str,
                &expected_str_hasher,
                &quote! {::frozen_collections::hashers::KeyLengthRange::<5, 5, ::frozen_collections::hashers::InlineLeftRangeHasher::<#rs, #re, ::frozen_collections::hashers::StableState> > },
                &quote! {::frozen_collections::hashers::KeyLengthRange::<5, 5, ::frozen_collections::hashers::InlineLeftRangeHasher::<#rs, #re, ::frozen_collections::hashers::StableState> >::new(::frozen_collections::hashers::InlineLeftRangeHasher::<#rs, #re, ::frozen_collections::hashers::StableState>::new(::frozen_collections::hashers::StableState::with_seed(#expected_seed)))},
            )
            .ctor
            .to_string();
        assert_eq!(str4, expected_str4);
    }

    #[cfg(feature = "macros")]
    #[test]
    fn test_emit_expr_variants_and_errors() {
        let entry = || vec![CollectionEntry::set_entry(NonLiteralKey {}, parse_quote!(my_key))];

        let ok_emitter = CollectionEmitter::new(&parse_quote! { i32 });
        let h = ok_emitter.clone().emit_hash_collection_expr(entry()).unwrap().to_string();
        assert!(h.contains("my_key"), "{h}");
        let o = ok_emitter.clone().emit_ordered_collection_expr(entry()).unwrap().to_string();
        assert!(o.contains("my_key"), "{o}");
        let sc = ok_emitter.clone().emit_scalar_collection_expr(entry()).unwrap().to_string();
        assert!(sc.contains("my_key"), "{sc}");
        let st = ok_emitter.emit_string_collection_expr(entry()).unwrap().to_string();
        assert!(
            st.contains("my_key") && st.contains(":: from ([") && !st.contains("new_compact"),
            "{st}"
        );

        let st_ref = CollectionEmitter::new(&parse_quote! { &'static str })
            .emit_string_collection_expr(entry())
            .unwrap()
            .to_string();
        assert!(st_ref.contains(":: from ([") && !st_ref.contains("new_compact"), "{st_ref}");

        #[cfg(feature = "compact_str")]
        {
            let st_inf = CollectionEmitter::new_with_inferred_key_type()
                .emit_string_collection_expr(entry())
                .unwrap()
                .to_string();
            assert!(st_inf.contains("new_compact") && !st_inf.contains(":: from (["), "{st_inf}");
        }

        let bad_emitter = CollectionEmitter::new(&parse_quote! { i32 }).static_instance(true);
        _ = bad_emitter.clone().emit_hash_collection_expr(entry()).unwrap_err();
        _ = bad_emitter.clone().emit_ordered_collection_expr(entry()).unwrap_err();
        _ = bad_emitter.clone().emit_scalar_collection_expr(entry()).unwrap_err();
        _ = bad_emitter.emit_string_collection_expr(entry()).unwrap_err();

        let bad_inferred = CollectionEmitter::new_with_inferred_key_type().static_instance(true);
        _ = bad_inferred.emit_string_collection_expr(entry()).unwrap_err();
    }

    #[test]
    fn test_preflight_no_std_and_postflight_const_combinations() {
        // Non-static with has_std=false and non-const keys/values is allowed
        let mut non_static = CollectionEmitter::new(&parse_quote! { i32 });
        non_static.has_std = false;
        _ = non_static.preflight(1).unwrap();

        // Static with has_std=false, const_keys=false, const_values=true must fail
        let mut static_non_const_keys = CollectionEmitter::new(&parse_quote! { i32 })
            .symbol_name("S")
            .static_instance(true)
            .const_keys(false)
            .const_values(true);
        static_non_const_keys.has_std = false;
        _ = static_non_const_keys.preflight(1).unwrap_err();

        #[cfg(feature = "std")]
        {
            // Default const_values is false: static with const_keys(true) alone must emit LazyLock
            let default_cv_static = CollectionEmitter::new(&parse_quote! { i32 })
                .symbol_name("S")
                .static_instance(true)
                .const_keys(true)
                .emit_hash_collection(Vec::<CollectionEntry<i32>>::new())
                .unwrap()
                .to_string();
            assert!(default_cv_static.contains("LazyLock"), "{default_cv_static}");

            // `postflight` `const_keys && const_values` combinations
            let mk_static = |ck, cv| {
                CollectionEmitter::new(&parse_quote! { i32 })
                    .symbol_name("S")
                    .static_instance(true)
                    .const_keys(ck)
                    .const_values(cv)
                    .emit_hash_collection(Vec::<CollectionEntry<i32>>::new())
                    .unwrap()
                    .to_string()
            };
            assert!(!mk_static(true, true).contains("LazyLock"));
            assert!(mk_static(false, true).contains("LazyLock"));
            assert!(mk_static(true, false).contains("LazyLock"));
        }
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
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_output_is_the_same_in_every_build() {
        let entries = (0..1000)
            .map(|i| {
                let key = format!("key{:x}", i * 7919);
                let expr = parse_quote!(#key);
                CollectionEntry::map_entry(key, expr, parse_quote!(#i))
            })
            .collect();
        let code = CollectionEmitter::new(&parse_quote!(&str))
            .value_type(&parse_quote!(i32))
            .const_keys(true)
            .const_values(true)
            .emit_string_collection(entries)
            .unwrap()
            .to_string();

        // Update this after changing the generated code on purpose. It must never depend on the build or on the machine.
        assert_eq!(hash_byte_slice(&StableState::with_seed(0), code.as_bytes()), 0x1D6F_B60A_23D1_92B8);
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_large_string_collections_dont_clump() {
        // the first 4 characters are different for most keys, but not for 4% of them
        let keys: Vec<String> = (0..10_200)
            .map(|i| {
                if i % 25 == 0 {
                    format!("same-{i:04x}")
                } else {
                    format!("{i:04x}-same")
                }
            })
            .collect();
        let keys: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        let analysis = analyze_slice_keys(keys.iter().copied(), &StableState::with_seed(SEED));
        assert_eq!(analysis, SliceKeyAnalysisResult::LeftHandSubslice(0..4));

        let plan = StringHashPlan::new(&keys, SEED);
        assert_eq!(plan.analysis, SliceKeyAnalysisResult::General);
        assert!(plan.positions.is_none() && plan.num_hash_slots.is_none() && plan.layout.is_none());
        assert!(!has_clumps(plan.hash_codes(&keys)));

        // there's no reason to give up on the first characters here
        let mut keys: Vec<&[u8]> = keys.into_iter().filter(|key| !key.starts_with(b"same")).collect();
        let more: Vec<String> = (20_000..21_000).map(|i| format!("{i:04x}-same")).collect();
        keys.extend(more.iter().map(String::as_bytes));
        let plan = StringHashPlan::new(&keys, SEED);
        assert_eq!(plan.analysis, SliceKeyAnalysisResult::LeftHandSubslice(0..4));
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
    fn test_custom_scalars_only_use_magic_hashing_when_target_independent() {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        struct Offset(isize);
        impl Scalar for Offset {
            fn index(&self) -> usize {
                self.0.index()
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        struct Flag(u32);
        impl Scalar for Flag {
            const TARGET_DEPENDENT_INDEX: bool = false;

            fn index(&self) -> usize {
                self.0.index()
            }
        }

        fn emit<K: Scalar>(make: impl Fn(u32) -> K) -> String {
            let entries = (0..16).map(|i| CollectionEntry::set_entry(make(i), parse_quote!(KEY))).collect();
            CollectionEmitter::new(&parse_quote!(Key))
                .emit_scalar_collection(entries)
                .unwrap()
                .to_string()
        }

        let offsets = emit(|i| Offset(1 << i));
        assert!(offsets.contains(":: ScalarHasher"), "{offsets}");
        assert!(!offsets.contains("InlineScalarMagicHasher"), "{offsets}");

        let flags = emit(|i| Flag(1 << i));
        assert!(flags.contains("InlineScalarMagicHasher"), "{flags}");
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_perfect_hash_tables_replace_collisions() {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        struct Offset(u32);
        impl Scalar for Offset {
            fn index(&self) -> usize {
                self.0.index()
            }
        }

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

        fn hashed<K: core::hash::Hash + Eq>(len: u32, make: impl Fn(u32) -> K) -> String {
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
        let offsets = scalars(Offset);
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

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_perfect_hash_tables_with_another_seed() {
        const NUM: usize = 819;

        /// Finds keys for which the first seed doesn't work out.
        fn find(first_seed: u64, hash: impl Fn(u64, u64) -> u64) -> (Vec<CollectionEntry<u64>>, u64) {
            (0..2000_u64)
                .find_map(|base| {
                    // evenly spaced keys would be too easy
                    let key = |i: usize| {
                        let key = ((base << 32) | i as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                        (key ^ (key >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB)
                    };
                    let layout = find_inline_layout(NUM, first_seed, |seed, i| hash(seed, key(i))).unwrap();
                    (layout.seed != first_seed).then(|| {
                        let entries = (0..NUM).map(|i| CollectionEntry::set_entry(key(i), parse_quote!(KEY))).collect();
                        (entries, layout.seed)
                    })
                })
                .expect("some keys should need another seed")
        }

        let emitter = CollectionEmitter::new(&parse_quote!(Key));
        let literal = |value: u64| Generator::inject_underscores(value.to_token_stream()).to_string();

        let (entries, seed) = find(SEED, |seed, key| BridgeHasher::new(StableState::with_seed(seed)).hash_one(&key));
        let set = emitter.emit_hash_collection(entries).unwrap().to_string();
        assert!(set.contains("InlinePerfectHashSet") && set.contains(&literal(seed)), "{set}");

        // `u64` is only a scalar on 64-bit targets
        #[cfg(target_pointer_width = "64")]
        {
            let (entries, seed) = find(SCALAR_SEED, |seed, key| key.wrapping_mul(seed | 1));
            let set = emitter.emit_scalar_collection(entries).unwrap().to_string();
            assert!(set.contains("InlinePerfectHashSet") && set.contains(&literal(seed | 1)), "{set}");
        }
    }

    #[test]
    fn test_emit_scalar_magic_and_byte_positions_exact_hashes() {
        struct ExpectedMagicHasher {
            mul: u64,
            shift: u32,
        }
        impl Hasher<usize> for ExpectedMagicHasher {
            fn hash_one(&self, value: &usize) -> u64 {
                (*value as u64).wrapping_mul(self.mul) >> self.shift
            }
        }
        struct StrRefAdapter(crate::hashers::InlineBytePositionsHasher<1, 3, 5, 7, 4, 4_354_685_568_672_773_913>);
        impl Hasher<String> for StrRefAdapter {
            fn hash_one(&self, value: &String) -> u64 {
                self.0.hash_one(value.as_str())
            }
        }

        // 16 powers of two trigger General + InlineScalarMagicHasher; verify exact emitted hash table layout.
        let scalar_entries: Vec<CollectionEntry<usize>> = (0..16)
            .map(|i| {
                let k = 1usize << i;
                let k_lit = Literal::usize_unsuffixed(k);
                let v_lit = Literal::i32_unsuffixed(i);
                CollectionEntry::map_entry(k, parse_quote!(#k_lit), parse_quote!(#v_lit))
            })
            .collect();
        let scalar_emitter = CollectionEmitter::new(&parse_quote! { usize }).value_type(&parse_quote! { i32 });
        let actual_scalar = scalar_emitter.emit_scalar_collection(scalar_entries.clone()).unwrap().to_string();

        let sorted_scalar = SortedAndDeduppedVec::new(scalar_entries, |x, y| x.key.cmp(&y.key));
        let key_indices: Vec<usize> = sorted_scalar.iter().map(|e| e.key.index()).collect();
        let (mul, shift) = find_scalar_magic(&key_indices).expect("powers of two should find a magic multiplier");
        let mul_lit = Generator::inject_underscores(mul.to_token_stream());
        let shift_lit = Generator::inject_underscores(shift.to_token_stream());
        let expected_scalar = scalar_emitter
            .preflight(sorted_scalar.len())
            .unwrap()
            .gen_inline_hash(
                sorted_scalar.into(),
                &ExpectedMagicHasher { mul, shift },
                &quote! { ::frozen_collections::hashers::InlineScalarMagicHasher::<#mul_lit, #shift_lit> },
                &quote! { ::frozen_collections::hashers::InlineScalarMagicHasher::<#mul_lit, #shift_lit> },
            )
            .ctor
            .to_string();
        assert_eq!(actual_scalar, expected_scalar);

        // 1 short key ("a") + 16 keys differing at 4 non-contiguous offsets (1, 3, 5, 7)
        // trigger General + InlineBytePositionsHasher with 4 distinct positions and an out-of-bounds byte lookup.
        let mut string_entries = vec![CollectionEntry::map_entry("a".to_string(), parse_quote!("a"), parse_quote!(0))];
        for mask in 0..16u8 {
            let b0 = char::from(b'0' + (mask & 1));
            let b1 = char::from(b'0' + ((mask >> 1) & 1));
            let b2 = char::from(b'0' + ((mask >> 2) & 1));
            let b3 = char::from(b'0' + ((mask >> 3) & 1));
            let key = format!("x{b0}y{b1}z{b2}w{b3}");
            let v_lit = Literal::i32_unsuffixed(i32::from(mask) + 1);
            string_entries.push(CollectionEntry::map_entry(key.clone(), parse_quote!(#key), parse_quote!(#v_lit)));
        }
        let str_emitter = CollectionEmitter::new(&parse_quote! { &'static str })
            .value_type(&parse_quote! { i32 })
            .const_keys(true);
        let actual_str = str_emitter.emit_string_collection(string_entries.clone()).unwrap().to_string();

        let dedup_str = DeduppedVec::using_cmp(string_entries, |x, y| x.key.cmp(&y.key));
        let key_bytes: Vec<&[u8]> = dedup_str.iter().map(|x| x.key.as_bytes()).collect();
        let plan = StringHashPlan::new(&key_bytes, SEED);
        let (positions, count, bp_mul) = plan.positions.expect("scattered keys should find 4 byte positions");
        assert_eq!(positions, [1, 3, 5, 7]);
        assert_eq!(count, 4);
        assert_eq!(bp_mul, 4_354_685_568_672_773_913);

        let expected_hasher = crate::hashers::InlineBytePositionsHasher::<1, 3, 5, 7, 4, 4_354_685_568_672_773_913>;
        let p0 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[0]).to_token_stream());
        let p1 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[1]).to_token_stream());
        let p2 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[2]).to_token_stream());
        let p3 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[3]).to_token_stream());
        let count_lit = Generator::inject_underscores(Literal::usize_unsuffixed(count).to_token_stream());
        let bp_mul_lit = Generator::inject_underscores(bp_mul.to_token_stream());
        let mut expected_generator = str_emitter.preflight(dedup_str.len()).unwrap();
        expected_generator.num_hash_slots = plan.num_hash_slots;
        let expected_str = expected_generator
            .gen_inline_hash(
                dedup_str,
                &StrRefAdapter(expected_hasher),
                &quote!(::frozen_collections::hashers::InlineBytePositionsHasher::<#p0, #p1, #p2, #p3, #count_lit, #bp_mul_lit>),
                &quote!(::frozen_collections::hashers::InlineBytePositionsHasher::<#p0, #p1, #p2, #p3, #count_lit, #bp_mul_lit>),
            )
            .ctor
            .to_string();
        assert_eq!(actual_str, expected_str);
    }

    fn plan_for(keys: &[String], seed: u64) -> StringHashPlan {
        let keys: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        let plan = StringHashPlan::new(&keys, seed);

        if plan.num_hash_slots.is_none() && plan.layout.is_none() {
            assert_eq!(plan.seed, seed);
            return plan;
        }

        // the seed must be one of those the search goes through
        assert!((0..1 << 18).any(|i| 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(i).wrapping_add(seed) == plan.seed));

        // every key must have its own slot, when using the same hashers as generated code
        let bh = StableState::with_seed(plan.seed);
        let slots: std::collections::HashSet<u64> = keys
            .iter()
            .map(|&key| match (&plan.analysis, plan.positions) {
                (SliceKeyAnalysisResult::LeftHandSubslice(range), _) => LeftRangeHasher::new(bh.clone(), range.clone()).hash_one(key),
                (SliceKeyAnalysisResult::RightHandSubslice(range), _) => RightRangeHasher::new(bh.clone(), range.clone()).hash_one(key),
                (_, Some((positions, count, mul))) => hash_byte_positions(key, &positions[..count], mul),
                (_, None) => BytesHasher::new(bh.clone()).hash_one(key),
            })
            .map(|hash| match &plan.layout {
                Some(layout) => {
                    assert_eq!((layout.seed, plan.num_hash_slots), (plan.seed, None));
                    layout.index(hash, keys.len()) as u64
                }
                None => hash % plan.num_hash_slots.unwrap() as u64,
            })
            .collect();
        assert_eq!(slots.len(), keys.len());

        plan
    }

    /// Keys which only differ in bytes that are too far apart to be hashed together.
    fn scattered_keys(num: usize) -> Vec<String> {
        let gap = "-".repeat(20);
        (0..num).map(|i| format!("{}{gap}{}{gap}{}", i / 64, i / 8 % 8, i % 8)).collect()
    }

    /// Keys for which every byte matters.
    fn dense_keys(num: usize) -> Vec<String> {
        (0..num).map(|i| format!("{i:02x}")).collect()
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_string_hash_plan_avoids_collisions() {
        let left: Vec<String> = (0..60).map(|i| format!("{:03}{}", i * 7, "x".repeat(i % 3 + 2))).collect();
        let right: Vec<String> = (0..60).map(|i| format!("{}{:03}.txt", "x".repeat(i % 3 + 2), i * 7)).collect();

        for seed in 0..40 {
            let plan = plan_for(&left, seed);
            assert!(plan.num_hash_slots.is_some());
            assert!(matches!(plan.analysis, SliceKeyAnalysisResult::LeftHandSubslice(_)));

            let plan = plan_for(&right, seed);
            assert!(plan.num_hash_slots.is_some());
            assert!(matches!(plan.analysis, SliceKeyAnalysisResult::RightHandSubslice(_)));

            let plan = plan_for(&scattered_keys(60), seed);
            assert!(plan.num_hash_slots.is_some());
            assert_eq!(plan.analysis, SliceKeyAnalysisResult::General);
            assert!(plan.positions.is_some());

            let plan = plan_for(&dense_keys(60), seed);
            assert!(plan.num_hash_slots.is_some());
            assert_eq!((plan.analysis, plan.positions), (SliceKeyAnalysisResult::General, None));
        }
    }

    #[test]
    fn test_string_hash_plan_tells_all_keys_apart() {
        // the first byte is enough for all but the last two keys, which would normally be acceptable
        let gap = "-".repeat(20);
        let keys: Vec<String> = (0..40u8)
            .map(|i| format!("{}{gap}{}{gap}", char::from(b'A' + i.min(38)), i % 2))
            .collect();
        let plan = plan_for(&keys, 1);
        assert!(plan.num_hash_slots.is_some());
        assert_eq!(
            plan.positions.map(|(positions, count, _)| (positions, count)),
            Some(([0, 21, 0, 0], 2))
        );
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_string_hash_plan_without_perfect_hash() {
        // lengths are used as-is, so there is no seed to look for
        let lengths: Vec<String> = (1..10).map(|len| "a".repeat(len)).collect();
        let plan = plan_for(&lengths, 1);
        assert_eq!((plan.analysis, plan.num_hash_slots), (SliceKeyAnalysisResult::Length, None));
        assert!(plan.layout.is_none());

        // with this many irregular keys, the search only works out some of the time
        let bh = StableState::with_seed(9);
        let digit = |n: u64| char::from(b'0' + u8::try_from(n % 75).unwrap());
        let pairs: std::collections::BTreeSet<(char, char)> = (0..200u32)
            .map(|i| core::hash::BuildHasher::hash_one(&bh, i))
            .map(|n| (digit(n), digit(n / 75)))
            .collect();
        let gap = "-".repeat(20);
        let range: Vec<String> = pairs.iter().map(|(a, b)| format!("{a}{b}---")).collect();
        let scattered: Vec<String> = pairs.iter().map(|(a, b)| format!("{a}{gap}{b}{gap}")).collect();
        let dense: Vec<String> = pairs.iter().map(|(a, b)| format!("{a}{b}")).collect();
        for keys in [range, scattered, dense] {
            let found = (0..30).filter(|&seed| plan_for(&keys, seed).num_hash_slots.is_some()).count();
            assert!((1..30).contains(&found), "{found}");
        }

        // the most keys we try, and then one too many
        assert!(plan_for(&scattered_keys(MAX_PERFECT_HASH_KEYS), 1).num_hash_slots.is_some());
        let plan = plan_for(&scattered_keys(MAX_PERFECT_HASH_KEYS + 1), 1);
        assert_eq!((plan.analysis, plan.num_hash_slots), (SliceKeyAnalysisResult::General, None));
        assert_eq!(plan.positions, Some(([21, 42, 0, 0], 3, plan.seed | 1)));
        assert!(plan.layout.is_some());

        // one key too many for a perfect layout, and then as many as there can be
        let gap = "-".repeat(20);
        let mut keys: Vec<String> = (0..=MAX_INLINE_LAYOUT_KEYS)
            .map(|i| format!("{:x}{gap}{:x}{gap}{:x}{gap}{:x}", i >> 12, i >> 8 & 15, i >> 4 & 15, i & 15))
            .collect();
        let plan = plan_for(&keys, 1);
        assert_eq!((plan.analysis, plan.num_hash_slots), (SliceKeyAnalysisResult::General, None));
        assert!(plan.positions.is_some());
        assert!(plan.layout.is_none());
        let slices: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        assert!(StringHashPlan::find_perfect_layout(&slices, 1).is_none());

        keys.truncate(MAX_INLINE_LAYOUT_KEYS);
        assert!(plan_for(&keys, 1).layout.is_some());
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_string_hash_plan_with_perfect_layout() {
        for seed in 1..5 {
            let left: Vec<String> = (0..400).map(|i| format!("{i:03}{}", "x".repeat(i % 3 + 2))).collect();
            let plan = plan_for(&left, seed);
            assert!(plan.layout.is_some());
            assert!(matches!(plan.analysis, SliceKeyAnalysisResult::LeftHandSubslice(_)));

            let right: Vec<String> = (0..400).map(|i| format!("{}{i:03}.txt", "x".repeat(i % 3 + 2))).collect();
            let plan = plan_for(&right, seed);
            assert!(plan.layout.is_some());
            assert!(matches!(plan.analysis, SliceKeyAnalysisResult::RightHandSubslice(_)));

            // multipliers have to be odd
            let plan = plan_for(&scattered_keys(400), seed);
            assert!(plan.layout.is_some());
            assert_eq!(plan.positions, Some(([21, 42, 0, 0], 3, plan.seed | 1)));

            // two positions are enough for all but the last two keys
            let gap = "-".repeat(20);
            let letter = |i: u8| char::from(b'A' + i);
            let keys: Vec<String> = (0..400_u16)
                .map(|i| {
                    let j = i.min(398);
                    let [a, b] = [j / 20, j % 20].map(|n| letter(u8::try_from(n).unwrap()));
                    format!("{a}{gap}{b}{gap}{}", i % 2)
                })
                .collect();
            let plan = plan_for(&keys, seed);
            assert!(plan.layout.is_some());
            assert_eq!(plan.positions.map(|(_, count, _)| count), Some(3));
        }

        // too many keys
        let keys: Vec<String> = (0..10_001).map(|i| format!("{i:05}")).collect();
        let plan = plan_for(&keys, 1);
        assert!(plan.layout.is_none() && plan.num_hash_slots.is_none());
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn test_emit_string_collection_key_length_range() {
        fn emit_with(emitter: CollectionEmitter, keys: [&str; 4]) -> String {
            let entries = keys
                .iter()
                .map(|k| CollectionEntry::set_entry((*k).to_string(), parse_quote!(#k)))
                .collect();
            emitter.const_keys(true).emit_string_collection(entries).unwrap().to_string()
        }

        let emit = |keys| emit_with(CollectionEmitter::new(&parse_quote! { &'static str }), keys);

        assert!(emit(["alphabet", "bravo", "charlie", "delta"]).contains("KeyLengthRange :: < 5 , 8 ,"));
        assert!(emit(["alpha", "bravo", "crane", "delta"]).contains("KeyLengthRange :: < 5 , 5 ,"));
        assert!(!emit(["a", "bravo", "charlie", "deltas"]).contains("KeyLengthRange"));

        // only types which are known to compare like strings can use this
        let keys = ["alpha", "bravo", "crane", "delta"];
        #[cfg(feature = "macros")]
        assert!(emit_with(CollectionEmitter::new_with_inferred_key_type(), keys).contains("KeyLengthRange"));
        let types: [(Type, bool); 13] = [
            (parse_quote!(&str), true),
            (parse_quote!(String), true),
            (parse_quote!(std::string::String), true),
            (parse_quote!(Box<str>), true),
            (parse_quote!(::frozen_collections::CompactString), true),
            (parse_quote!(::std::boxed::Box<str>), true),
            (parse_quote!(MyKey), false),
            (parse_quote!(my::String), false),
            (parse_quote!(my::CompactString), false),
            (parse_quote!(<MyKey as Trait>::String), false),
            (parse_quote!(Box<MyKey>), false),
            (parse_quote!(&'static MyKey), false),
            (parse_quote!((String, String)), false),
        ];
        for (ty, expected) in types {
            let set = emit_with(CollectionEmitter::new(&ty), keys);
            assert_eq!(set.contains("KeyLengthRange"), expected, "{set}");
        }
    }
}
