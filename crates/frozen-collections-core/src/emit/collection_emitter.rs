use crate::analyzers::{
    Effort, ScalarKeyAnalysisResult, SliceKeyAnalysisResult, TableLimits, analyze_scalar_keys, find_perfect_hash, find_scalar_magic,
    has_collisions,
};
#[cfg(feature = "compact_str")]
use crate::analyzers::{StringKeyType, analyze_string_key_type};
use crate::emit::collection_entry::CollectionEntry;
use crate::emit::generator::{Generator, Output, PerfectLayout};
use crate::emit::string_hash_plan::{LetterCase, SEED, StringHashPlan};
use crate::hash_tables::find_inline_layout;
use crate::hashers::{BridgeHasher, ScalarHasher, StableState};
use crate::traits::{Hasher, Scalar};
use crate::utils::{DeduppedVec, RangedEq, SortedAndDeduppedVec};
use core::hash::Hash;
use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::{Type, Visibility, parse_quote};

#[cfg(feature = "macros")]
use crate::emit::{NonLiteralKey, generator::FzStringCtor};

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
    inferred_value_type: bool,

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
        K: Hash + Eq,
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
    /// The order of the keys must be the same on the machine running the emitter and on the target.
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
    /// The order of the keys must be the same on the machine running the emitter and on the target.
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
            let limits = if self.value_type.is_none() {
                TableLimits::SET
            } else {
                TableLimits::MAP
            };
            analyze_scalar_keys(entries.iter().map(|x| x.key), limits)
        };

        let mut generator = self.preflight(entries.len())?;
        let output = match analysis {
            ScalarKeyAnalysisResult::DenseRange => generator.gen_inline_dense_scalar_lookup(entries),
            ScalarKeyAnalysisResult::SparseRange => generator.gen_inline_sparse_scalar_lookup(entries),
            ScalarKeyAnalysisResult::General => {
                if entries.len() < 8 {
                    generator.gen_inline_scan(entries.into())
                } else if K::TARGET_DEPENDENT_LOW_BITS {
                    // The index isn't good for anything, but like for ordered collections, the order of the keys has to be the
                    // same everywhere.
                    generator.gen_inline_eytzinger_search(entries)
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
    pub fn emit_string_collection(&self, entries: Vec<CollectionEntry<String>>) -> Result<TokenStream, String> {
        self.emit_strings(entries, LetterCase::Sensitive)
    }

    /// Emits a frozen string collection which ignores the case of ASCII letters.
    ///
    /// Only the letters `A` to `Z` are the same as `a` to `z`. Keys can contain any other characters, but those need to match exactly. Keys
    /// which only differ by the case of these letters are duplicates, so only the last one is kept.
    ///
    /// If the emitter's value type has been set, this emits a map. Otherwise, it emits a set.
    ///
    /// # Errors
    ///
    /// This function fails if the emitter was misconfigured.
    pub fn emit_case_insensitive_ascii_string_collection(&self, mut entries: Vec<CollectionEntry<String>>) -> Result<TokenStream, String> {
        // the generated code still contains the original keys
        for entry in &mut entries {
            entry.key.make_ascii_lowercase();
        }

        self.emit_strings(entries, LetterCase::InsensitiveAscii)
    }

    fn emit_strings(&self, mut entries: Vec<CollectionEntry<String>>, letter_case: LetterCase) -> Result<TokenStream, String> {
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
        let key_length_range = key_lengths().min().zip(key_lengths().max());
        let case_insensitive = letter_case == LetterCase::InsensitiveAscii;
        if case_insensitive {
            generator.case_insensitive_key_lengths = key_length_range;
        } else {
            generator.key_length_range = key_length_range
                .filter(|&(min, max)| RangedEq::select(min, max).is_some())
                .filter(|_| inferred_key_type || is_string_type(&generator.key_type));
        }

        // scanning compares keys using `Eq`, which doesn't ignore case
        let max_scan_entries = if case_insensitive { 0 } else { 3 };
        let output = if entries.len() <= max_scan_entries {
            generator.gen_inline_scan(entries)
        } else {
            let key_bytes: Vec<&[u8]> = entries.iter().map(|x| x.key.as_bytes()).collect();
            let mut plan = StringHashPlan::new(&key_bytes, SEED, letter_case);
            generator.num_hash_slots = plan.num_hash_slots;
            generator.perfect_layout = plan.layout.take().map(|layout| PerfectLayout { layout, use_tags: true });

            let usize_lit = |x| Generator::inject_underscores(Literal::usize_unsuffixed(x).to_token_stream());
            let state_type = if case_insensitive {
                quote!(::frozen_collections::hashers::CaseInsensitiveState)
            } else {
                quote!(::frozen_collections::hashers::StableState)
            };
            let seed = Generator::inject_underscores(plan.seed.to_token_stream());
            let state = quote!(#state_type::with_seed(#seed));

            let (hasher_type, hasher_ctor) = match &plan.analysis {
                SliceKeyAnalysisResult::LeftHandSubslice(range) => {
                    let (start, end) = (usize_lit(range.start), usize_lit(range.end));
                    let ty = quote!(::frozen_collections::hashers::InlineLeftRangeHasher::<#start, #end, #state_type>);
                    (ty.clone(), quote!(#ty::new(#state)))
                }

                SliceKeyAnalysisResult::RightHandSubslice(range) => {
                    let (start, end) = (usize_lit(range.start), usize_lit(range.end));
                    let ty = quote!(::frozen_collections::hashers::InlineRightRangeHasher::<#start, #end, #state_type>);
                    (ty.clone(), quote!(#ty::new(#state)))
                }

                SliceKeyAnalysisResult::Length => {
                    let ty = quote!(::frozen_collections::hashers::LengthHasher);
                    (ty.clone(), ty)
                }

                SliceKeyAnalysisResult::General => {
                    if let Some((positions, count, mul)) = plan.positions {
                        let positions = positions.map(usize_lit);
                        let count = usize_lit(count);
                        let mul = Generator::inject_underscores(mul.to_token_stream());
                        let ignore_case = case_insensitive.then(|| quote!(, true));
                        let ty =
                            quote!(::frozen_collections::hashers::InlineBytePositionsHasher::<#(#positions,)* #count, #mul #ignore_case>);
                        (ty.clone(), ty)
                    } else {
                        (
                            quote!(::frozen_collections::hashers::BytesHasher<#state_type>),
                            quote!(::frozen_collections::hashers::BytesHasher::new(#state)),
                        )
                    }
                }
            };

            generator.gen_inline_hash(entries, &plan, &hasher_type, &hasher_ctor)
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
        // hashing takes longer than comparing a single key
        let output = if entries.len() < 2 {
            generator.gen_scan(entries)
        } else {
            generator.gen_fz_hash(entries)
        };
        Ok(self.postflight(output))
    }

    #[cfg(feature = "macros")]
    pub(crate) fn emit_ordered_collection_expr(self, entries: Vec<CollectionEntry<NonLiteralKey>>) -> Result<TokenStream, String> {
        let generator = self.preflight(
            // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len, and callers only pass non-empty entries")]
            // #[gamma::skip(expr.increment, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len")]
            entries.len(),
        )?;
        let output = if entries.len() < MIN_FZ_ENTRIES {
            generator.gen_scan(entries)
        } else {
            generator.gen_fz_ordered(entries)
        };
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
            generator.fz_string_ctor = FzStringCtor::NewCompact;
            let output = generator.gen_fz_string(entries);
            return Ok(self.postflight(output));
        }

        let mut generator = self.preflight(
            // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len, and callers only pass non-empty entries")]
            // #[gamma::skip(expr.increment, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len")]
            entries.len(),
        )?;

        // FzStringMap and FzStringSet only support a few types of keys, but small collections don't need them.
        if entries.len() < MIN_FZ_ENTRIES && !is_fz_string_key_type(&self.key_type, self.use_compact_str) {
            // This may be an alias of a type that larger collections support, along with conversions from other strings.
            if !self.inferred_key_type && !is_string_type(&self.key_type) {
                generator.fz_string_ctor = FzStringCtor::FromArray;
            }

            let output = generator.gen_scan(entries);
            return Ok(self.postflight(output));
        }

        if !self.inferred_key_type {
            generator.fz_string_ctor = FzStringCtor::FromArray;
        }
        let output = generator.gen_fz_string(entries);
        Ok(self.postflight(output))
    }

    #[cfg(feature = "macros")]
    pub(crate) fn emit_case_insensitive_ascii_string_collection_expr(
        self,
        entries: Vec<CollectionEntry<NonLiteralKey>>,
    ) -> Result<TokenStream, String> {
        let compact_key_type: Type = parse_quote!(::frozen_collections::CompactString);
        let (key_type, ctor) = match (self.inferred_key_type, self.use_compact_str) {
            (true, true) => (&compact_key_type, FzStringCtor::NewCompact),
            (true, false) => (&self.key_type, FzStringCtor::New),
            (false, _) => (&self.key_type, FzStringCtor::FromArray),
        };

        let mut generator = self.preflight_with_key_type(
            // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len, and callers only pass non-empty entries")]
            // #[gamma::skip(expr.increment, tag = "equivalent", reason = "gen_fz_collection never reads Generator.len")]
            entries.len(),
            key_type,
        )?;
        generator.fz_string_ctor = ctor;
        let output = generator.gen_fz_case_insensitive_ascii_string(entries);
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

/// Returns whether string collections of any size can be created with this type of key.
///
/// This is never the case for inferred types.
#[cfg(feature = "macros")]
fn is_fz_string_key_type(ty: &Type, use_compact_str: bool) -> bool {
    let name = ty.to_token_stream().to_string();
    let is_supported = if name.ends_with("CompactString") {
        use_compact_str
    } else {
        !name.ends_with("String")
    };
    is_supported && is_string_type(ty)
}

/// Scanning is faster than searching or converting keys when there are fewer entries than this.
#[cfg(feature = "macros")]
const MIN_FZ_ENTRIES: usize = 4;

/// Like [`SEED`](crate::emit::string_hash_plan::SEED), for the multipliers of scalar keys.
const SCALAR_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::{InlineBytePositionsHasher, LeftRangeHasher, hash_byte_slice};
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
        let plan = StringHashPlan::new(&str4_keys, SEED, LetterCase::Sensitive);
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
        assert!(st.contains("my_key") && st.contains(":: ScanSet"), "{st}");

        let st_ref = CollectionEmitter::new(&parse_quote! { &'static str })
            .emit_string_collection_expr(entry())
            .unwrap()
            .to_string();
        assert!(st_ref.contains(":: from ([") && !st_ref.contains("new_compact"), "{st_ref}");

        let entries = |len| (0..len).flat_map(|_| entry()).collect::<Vec<_>>();
        for (len, hash, ordered) in [
            (1, ":: ScanSet", ":: ScanSet"),
            (2, ":: FzHashSet", ":: ScanSet"),
            (3, ":: FzHashSet", ":: ScanSet"),
            (4, ":: FzHashSet", ":: FzOrderedSet"),
        ] {
            let emitter = CollectionEmitter::new(&parse_quote! { Key });
            let code = emitter.clone().emit_hash_collection_expr(entries(len)).unwrap().to_string();
            assert!(code.contains(hash), "{code}");
            let code = emitter.emit_ordered_collection_expr(entries(len)).unwrap().to_string();
            assert!(code.contains(ordered), "{code}");
        }

        // other types work as long as FzStringSet isn't needed
        let emit = |emitter: CollectionEmitter, len| emitter.emit_string_collection_expr(entries(len)).unwrap().to_string();
        let string = CollectionEmitter::new(&parse_quote! { String });
        assert!(emit(string.clone(), 3).contains(":: ScanSet"));
        assert!(emit(CollectionEmitter::new(&parse_quote! { std::string::String }), 3).contains(":: ScanSet"));
        assert!(emit(string, 4).contains(":: FzStringSet"));

        // only types we don't know get their keys converted, since that makes it harder for the compiler to infer types
        let converts = |emitter| {
            let code = emit(emitter, 3);
            assert!(code.contains(":: ScanSet"), "{code}");
            code.contains(":: from ([")
        };
        assert!(converts(CollectionEmitter::new(&parse_quote! { Alias })));
        assert!(!converts(CollectionEmitter::new(&parse_quote! { String })));
        let mut inferred = CollectionEmitter::new_with_inferred_key_type();
        inferred.use_compact_str = false;
        assert!(!converts(inferred));

        for use_compact_str in [false, true] {
            let mut compact = CollectionEmitter::new(&parse_quote! { compact_str::CompactString });
            compact.use_compact_str = use_compact_str;
            assert_eq!(emit(compact, 3).contains(":: FzStringSet"), use_compact_str);

            let mut boxed = CollectionEmitter::new(&parse_quote! { Box<str> });
            boxed.use_compact_str = use_compact_str;
            assert!(emit(boxed, 3).contains(":: FzStringSet"));

            let mut inferred = CollectionEmitter::new_with_inferred_key_type();
            inferred.use_compact_str = use_compact_str;
            assert_eq!(emit(inferred.clone(), 3).contains(":: ScanSet"), !use_compact_str);
            let code = emit(inferred, 4);
            assert!(code.contains(":: FzStringSet") && !code.contains(":: from (["), "{code}");
        }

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
        _ = bad_emitter.clone().emit_string_collection_expr(entry()).unwrap_err();
        _ = bad_emitter.emit_case_insensitive_ascii_string_collection_expr(entry()).unwrap_err();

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
        assert_eq!(hash_byte_slice(&StableState::with_seed(0), code.as_bytes()), 0x57E4_86A3_0A99_8977);
    }

    #[test]
    fn test_custom_scalars_only_use_hashing_when_target_independent() {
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
        assert!(offsets.contains("InlineEytzingerSearchSet"), "{offsets}");
        assert_eq!(Offset(1).index(), 1_isize.index(), "nothing else uses the index");

        // only the upper bits depend on the target
        let numbers = emit(|i| 1_isize << i);
        assert!(numbers.contains(":: ScalarHasher"), "{numbers}");

        let flags = emit(|i| Flag(1 << i));
        assert!(flags.contains("InlineScalarMagicHasher"), "{flags}");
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
        struct StrRefAdapter(InlineBytePositionsHasher<1, 3, 5, 7, 4, 4_354_685_568_672_773_913>);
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
        let plan = StringHashPlan::new(&key_bytes, SEED, LetterCase::Sensitive);
        let (positions, count, bp_mul) = plan.positions.expect("scattered keys should find 4 byte positions");
        assert_eq!(positions, [1, 3, 5, 7]);
        assert_eq!(count, 4);
        assert_eq!(bp_mul, 4_354_685_568_672_773_913);

        let expected_hasher = InlineBytePositionsHasher::<1, 3, 5, 7, 4, 4_354_685_568_672_773_913>;
        let p0 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[0]).to_token_stream());
        let p1 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[1]).to_token_stream());
        let p2 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[2]).to_token_stream());
        let p3 = Generator::inject_underscores(Literal::usize_unsuffixed(positions[3]).to_token_stream());
        let count_lit = Generator::inject_underscores(Literal::usize_unsuffixed(count).to_token_stream());
        let bp_mul_lit = Generator::inject_underscores(bp_mul.to_token_stream());
        let mut expected_generator = str_emitter.preflight(dedup_str.len()).unwrap();
        expected_generator.num_hash_slots = plan.num_hash_slots;
        expected_generator.key_length_range = Some((1, 8));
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
        assert!(emit(["a", "bravo", "charlie", "deltas"]).contains("KeyLengthRange :: < 1 , 7 ,"));
        assert!(!emit(["a", "bravo", "charlie", "a string with more than 32 bytes."]).contains("KeyLengthRange"));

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
