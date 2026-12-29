use crate::emit::{CollectionEmitter, CollectionEntry, NonLiteralKey};
use crate::macros::key_assessment::{EffectiveKeyKind, MacroKind, ScalarType, assess_keys};
use crate::macros::parsing::entry::Entry;
use crate::macros::parsing::payload::Payload;
use crate::traits::Scalar;
use alloc::format;
use core::fmt::Display;
use core::str::FromStr;
use proc_macro2::{Span, TokenStream};
use quote::ToTokens;
use syn::{Expr, ExprLit, Lit, LitChar, LitInt, LitStr, Type, UnOp, parse_str, parse2};

#[cfg(not(feature = "std"))]
use alloc::string::{String, ToString};
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

pub(super) fn process(payload: Payload, emitter: CollectionEmitter, macro_kind: MacroKind) -> syn::Result<TokenStream> {
    let entries = payload.entries;
    if entries.is_empty() {
        return if emitter.inferred_key_type {
            Err(syn::Error::new(Span::call_site(), "no collection entries supplied"))
        } else {
            emitter
                .const_keys(true)
                .const_values(true)
                .emit_hash_collection(Vec::<CollectionEntry<i32>>::new())
                .map_err(|e| syn::Error::new(Span::call_site(), e.as_str()))
        };
    }

    match assess_keys(&entries, macro_kind)? {
        EffectiveKeyKind::AllLiteralScalars(ScalarType::I8) => handle_literal_scalar_keys::<i8>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::I16) => handle_literal_scalar_keys::<i16>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::I32) => handle_literal_scalar_keys::<i32>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::I64) => handle_literal_scalar_keys::<i64>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::ISize) => handle_literal_scalar_keys::<isize>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::U8) => handle_literal_scalar_keys::<u8>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::U16) => handle_literal_scalar_keys::<u16>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::U32) => handle_literal_scalar_keys::<u32>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::U64) => handle_literal_scalar_keys::<u64>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::USize) => handle_literal_scalar_keys::<usize>(emitter, entries, ""),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::Char) => handle_literal_char_keys(emitter, entries),
        EffectiveKeyKind::AllLiteralScalars(ScalarType::Undecided) => match declared_scalar_type(&emitter.key_type) {
            Some(ScalarType::I8) => handle_literal_scalar_keys::<i8>(emitter, entries, ""),
            Some(ScalarType::I16) => handle_literal_scalar_keys::<i16>(emitter, entries, ""),
            Some(ScalarType::I32) => handle_literal_scalar_keys::<i32>(emitter, entries, ""),
            Some(ScalarType::I64) => handle_literal_scalar_keys::<i64>(emitter, entries, ""),
            Some(ScalarType::ISize) => handle_literal_scalar_keys::<isize>(emitter, entries, ""),
            Some(ScalarType::U8) => handle_literal_scalar_keys::<u8>(emitter, entries, ""),
            Some(ScalarType::U16) => handle_literal_scalar_keys::<u16>(emitter, entries, ""),
            Some(ScalarType::U32) => handle_literal_scalar_keys::<u32>(emitter, entries, ""),
            Some(ScalarType::U64) => handle_literal_scalar_keys::<u64>(emitter, entries, ""),
            Some(ScalarType::USize) => handle_literal_scalar_keys::<usize>(emitter, entries, ""),
            Some(ScalarType::Char | ScalarType::Undecided) | None if !emitter.inferred_key_type => {
                handle_unresolved_literal_scalar_keys(emitter, entries)
            }
            Some(ScalarType::Char | ScalarType::Undecided) | None => handle_literal_scalar_keys::<i32>(emitter, entries, "i32"),
        },
        EffectiveKeyKind::LiteralAndExpressionScalars => handle_expr_keys(emitter, entries, CollectionEmitter::emit_scalar_collection_expr),
        EffectiveKeyKind::AllLiteralStrings => handle_literal_string_keys(emitter, entries, macro_kind),
        EffectiveKeyKind::LiteralAndExpressionStrings if macro_kind == MacroKind::CaseInsensitiveAsciiString => handle_expr_keys(
            emitter,
            entries,
            CollectionEmitter::emit_case_insensitive_ascii_string_collection_expr,
        ),
        EffectiveKeyKind::LiteralAndExpressionStrings => handle_expr_keys(emitter, entries, CollectionEmitter::emit_string_collection_expr),
        EffectiveKeyKind::Hashed => handle_expr_keys(emitter, entries, CollectionEmitter::emit_hash_collection_expr),
        EffectiveKeyKind::Ordered => handle_expr_keys(emitter, entries, CollectionEmitter::emit_ordered_collection_expr),
    }
}

pub(super) fn declared_scalar_type(ty: &Type) -> Option<ScalarType> {
    let Type::Path(path) = ty else {
        return None;
    };
    let ident = if let Some(ident) = path.path.get_ident() {
        ident
    } else {
        let mut segs = path.path.segments.iter();
        let (Some(first), Some(second), Some(third), None) = (segs.next(), segs.next(), segs.next(), segs.next()) else {
            return None;
        };
        if (first.ident != "core" && first.ident != "std") || second.ident != "primitive" {
            return None;
        }
        &third.ident
    };
    if ident == "i8" {
        Some(ScalarType::I8)
    } else if ident == "i16" {
        Some(ScalarType::I16)
    } else if ident == "i32" {
        Some(ScalarType::I32)
    } else if ident == "i64" {
        Some(ScalarType::I64)
    } else if ident == "isize" {
        Some(ScalarType::ISize)
    } else if ident == "u8" {
        Some(ScalarType::U8)
    } else if ident == "u16" {
        Some(ScalarType::U16)
    } else if ident == "u32" {
        Some(ScalarType::U32)
    } else if ident == "u64" {
        Some(ScalarType::U64)
    } else if ident == "usize" {
        Some(ScalarType::USize)
    } else {
        None
    }
}

fn parse_literal_scalar_entries<K>(entries: Vec<Entry>, suffix: &str) -> syn::Result<Vec<CollectionEntry<K>>>
where
    K: FromStr,
    K::Err: Display,
{
    let mut coll_entries = Vec::with_capacity(entries.len());
    for entry in entries {
        let (negated, lit) = extract_scalar_lit(&entry.key)?;
        let raw = if negated {
            format!("-{}", lit.base10_digits())
        } else {
            lit.base10_digits().to_string()
        };
        let k = raw.parse::<K>().map_err(|e| syn::Error::new_spanned(&lit, e))?;

        let key =
            // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "when suffix is empty, re-parsing the formatted LitInt produces the same expression tokens; this branch only avoids redundant formatting")]
            if suffix.is_empty() {
                entry.key
            } else if negated {
                // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "process only passes suffix \"i32\" when lit has no suffix, so formatting a negated LitInt with \"i32\" always parses as an expression")]
                parse_str::<Expr>(&format!("-{lit}{suffix}"))?
            } else {
                // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "process only passes suffix \"i32\" when lit has no suffix, so formatting a LitInt with \"i32\" always parses as an expression")]
                parse_str::<Expr>(&format!("{lit}{suffix}"))?
            };

        if let Some(value) = entry.value {
            coll_entries.push(CollectionEntry::map_entry(k, key, value));
        } else {
            coll_entries.push(CollectionEntry::set_entry(k, key));
        }
    }

    Ok(coll_entries)
}

fn handle_literal_scalar_keys<K>(emitter: CollectionEmitter, entries: Vec<Entry>, suffix: &str) -> syn::Result<TokenStream>
where
    K: Scalar + Ord + FromStr,
    K::Err: Display,
{
    let coll_entries = parse_literal_scalar_entries::<K>(entries, suffix)?;

    emitter
        .const_keys(true)
        .const_values(true)
        .emit_scalar_collection(coll_entries)
        .map_err(|e| syn::Error::new(Span::call_site(), e.as_str()))
}

fn handle_literal_char_keys(emitter: CollectionEmitter, entries: Vec<Entry>) -> syn::Result<TokenStream> {
    let mut coll_entries = Vec::with_capacity(entries.len());
    for entry in entries {
        let k = parse2::<LitChar>(entry.key.to_token_stream())?.value();

        if let Some(value) = entry.value {
            coll_entries.push(CollectionEntry::map_entry(k, entry.key, value));
        } else {
            coll_entries.push(CollectionEntry::set_entry(k, entry.key));
        }
    }

    emitter
        .const_keys(true)
        .const_values(true)
        .emit_scalar_collection(coll_entries)
        .map_err(|e| syn::Error::new(Span::call_site(), e.as_str()))
}

fn handle_unresolved_literal_scalar_keys(emitter: CollectionEmitter, entries: Vec<Entry>) -> syn::Result<TokenStream> {
    let coll_entries = parse_literal_scalar_entries::<i128>(entries, "")?;

    emitter
        .const_keys(true)
        .const_values(true)
        .emit_ordered_collection(coll_entries)
        .map_err(|e| syn::Error::new(Span::call_site(), e.as_str()))
}

/// Returns whether an integer literal is negated, along with the literal itself. Byte literals are converted to integers.
fn extract_scalar_lit(expr: &Expr) -> syn::Result<(bool, LitInt)> {
    let inner = match expr {
        Expr::Group(group) => &*group.expr,
        other => other,
    };
    match inner {
        Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => {
            let lit = parse2::<LitInt>(unary.expr.to_token_stream())?;
            Ok((true, lit))
        }
        Expr::Lit(ExprLit { lit: Lit::Byte(lit), .. }) => Ok((false, LitInt::new(&lit.value().to_string(), lit.span()))),
        other => {
            let lit = parse2::<LitInt>(other.to_token_stream())?;
            Ok((false, lit))
        }
    }
}

fn handle_literal_string_keys(emitter: CollectionEmitter, entries: Vec<Entry>, macro_kind: MacroKind) -> syn::Result<TokenStream> {
    let mut coll_entries = Vec::with_capacity(entries.len());
    for entry in entries {
        let ls = parse2::<LitStr>(entry.key.to_token_stream())?;

        if let Some(value) = entry.value {
            coll_entries.push(CollectionEntry::map_entry(ls.value(), entry.key, value));
        } else {
            coll_entries.push(CollectionEntry::set_entry(ls.value(), entry.key));
        }
    }

    let emitter = emitter.const_keys(true).const_values(true);
    let result = if macro_kind == MacroKind::CaseInsensitiveAsciiString {
        emitter.emit_case_insensitive_ascii_string_collection(coll_entries)
    } else {
        emitter.emit_string_collection(coll_entries)
    };
    result.map_err(|e| syn::Error::new(Span::call_site(), e.as_str()))
}

fn handle_expr_keys(
    emitter: CollectionEmitter,
    entries: Vec<Entry>,
    emit: impl FnOnce(CollectionEmitter, Vec<CollectionEntry<NonLiteralKey>>) -> Result<TokenStream, String>,
) -> syn::Result<TokenStream> {
    let mut coll_entries = Vec::with_capacity(entries.len());
    for entry in entries {
        if let Some(value) = entry.value {
            coll_entries.push(CollectionEntry::map_entry(NonLiteralKey {}, entry.key, value));
        } else {
            coll_entries.push(CollectionEntry::set_entry(NonLiteralKey {}, entry.key));
        }
    }

    emit(emitter.const_keys(false).const_values(false), coll_entries).map_err(|e| syn::Error::new(Span::call_site(), e.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use syn::token::Group;
    use syn::{ExprGroup, parse_quote};

    #[cfg(not(feature = "std"))]
    use alloc::boxed::Box;

    #[test]
    fn extract_scalar_lit_unwraps_expr_group() {
        let grouped = Expr::Group(ExprGroup {
            attrs: Vec::new(),
            group_token: Group::default(),
            expr: Box::new(parse_quote!(-7_i32)),
        });
        let (negated, lit) = extract_scalar_lit(&grouped).unwrap();
        assert!(negated);
        assert_eq!(lit.base10_digits(), "7");

        let (negated, lit) = extract_scalar_lit(&parse_quote!(b'a')).unwrap();
        assert!(!negated);
        assert_eq!(lit.base10_digits(), "97");
    }

    #[test]
    fn process_propagates_emitter_errors_for_empty_and_string_collections() {
        let bad_emitter = CollectionEmitter::new(&parse_quote!(i32)).static_instance(true);
        let err = process(Payload { entries: Vec::new() }, bad_emitter, MacroKind::Hashed).unwrap_err();
        assert_eq!(err.to_string(), "symbol_name is required for static collections");

        let bad_string_emitter = CollectionEmitter::new(&parse_quote!(&'static str)).static_instance(true);
        let entries = vec![Entry {
            key: parse_quote!("alpha"),
            value: None,
        }];
        let err = process(Payload { entries }, bad_string_emitter, MacroKind::String).unwrap_err();
        assert_eq!(err.to_string(), "symbol_name is required for static collections");

        let bad_scalar_emitter = CollectionEmitter::new(&parse_quote!(i32)).static_instance(true);
        let entries = vec![Entry {
            key: parse_quote!(1_i32),
            value: None,
        }];
        let err = process(Payload { entries }, bad_scalar_emitter, MacroKind::Scalar).unwrap_err();
        assert_eq!(err.to_string(), "symbol_name is required for static collections");

        let bad_char_emitter = CollectionEmitter::new(&parse_quote!(char)).static_instance(true);
        let entries = vec![Entry {
            key: parse_quote!('a'),
            value: None,
        }];
        let err = process(Payload { entries }, bad_char_emitter, MacroKind::Scalar).unwrap_err();
        assert_eq!(err.to_string(), "symbol_name is required for static collections");

        let entries = vec![Entry {
            key: parse_quote!(1),
            value: None,
        }];
        let err = handle_literal_char_keys(CollectionEmitter::new(&parse_quote!(char)), entries).unwrap_err();
        assert_eq!(err.to_string(), "expected character literal");
    }

    #[test]
    fn process_empty_non_inferred_static_is_const() {
        let emitter = CollectionEmitter::new(&parse_quote!(i32)).symbol_name("M").static_instance(true);
        let tokens = process(Payload { entries: Vec::new() }, emitter, MacroKind::Hashed)
            .unwrap()
            .to_string();
        assert!(tokens.contains("static M"), "{tokens}");
        assert!(!tokens.contains("LazyLock"), "{tokens}");
    }

    #[test]
    fn process_all_typed_scalar_literals_preserve_suffix() {
        let cases: &[(&str, Expr)] = &[
            ("1i8", parse_quote!(1i8)),
            ("1i16", parse_quote!(1i16)),
            ("1i32", parse_quote!(1i32)),
            ("1i64", parse_quote!(1i64)),
            ("1isize", parse_quote!(1isize)),
            ("1u8", parse_quote!(1u8)),
            ("1u16", parse_quote!(1u16)),
            ("1u32", parse_quote!(1u32)),
            ("1u64", parse_quote!(1u64)),
            ("1usize", parse_quote!(1usize)),
        ];
        for (expected, expr) in cases {
            let emitter = CollectionEmitter::new(&parse_quote!(i32));
            let entries = vec![Entry {
                key: expr.clone(),
                value: None,
            }];
            let tokens = process(Payload { entries }, emitter, MacroKind::Scalar).unwrap().to_string();
            assert!(tokens.contains(expected), "expected {expected} in {tokens}");
            assert!(!tokens.contains("xyzzy"), "unexpected suffix in {tokens}");
        }
    }

    #[test]
    fn handle_literal_scalar_and_string_keys_paths() {
        // Error paths in handle_literal_scalar_keys & extract_scalar_lit
        let emitter = CollectionEmitter::new(&parse_quote!(i32));
        _ = handle_literal_scalar_keys::<i32>(
            emitter.clone(),
            vec![Entry {
                key: parse_quote!(foo),
                value: None,
            }],
            "",
        )
        .unwrap_err();
        _ = handle_literal_scalar_keys::<i8>(
            emitter.clone(),
            vec![Entry {
                key: parse_quote!(999_i8),
                value: None,
            }],
            "",
        )
        .unwrap_err();
        _ = extract_scalar_lit(&parse_quote!(!1_i32)).unwrap_err();
        _ = extract_scalar_lit(&parse_quote!(-foo)).unwrap_err();
        _ = extract_scalar_lit(&parse_quote!(foo)).unwrap_err();

        // Negated vs positive keys stay distinct (not collapsed by dedup)
        let tokens = handle_literal_scalar_keys::<i32>(
            emitter.clone(),
            vec![
                Entry {
                    key: parse_quote!(-1_i32),
                    value: None,
                },
                Entry {
                    key: parse_quote!(1_i32),
                    value: None,
                },
            ],
            "",
        )
        .unwrap()
        .to_string();
        assert!(
            tokens.contains("- 1_i32") && tokens.contains("InlineSparseScalarLookupSet :: < i32 , 2 ,"),
            "{tokens}"
        );

        // Undecided positive literal gets positive i32 suffix (not negated)
        let tokens = handle_literal_scalar_keys::<i32>(
            emitter,
            vec![Entry {
                key: parse_quote!(5),
                value: None,
            }],
            "i32",
        )
        .unwrap()
        .to_string();
        assert!(tokens.contains("5i32") && !tokens.contains("- 5i32"), "{tokens}");

        // Static literal scalar map emits map value and is const (no LazyLock)
        let static_scalar_map = CollectionEmitter::new(&parse_quote!(i32))
            .value_type(&parse_quote!(&'static str))
            .symbol_name("M")
            .static_instance(true);
        let tokens = process(
            Payload {
                entries: vec![Entry {
                    key: parse_quote!(1_i32),
                    value: Some(parse_quote!("one")),
                }],
            },
            static_scalar_map,
            MacroKind::Scalar,
        )
        .unwrap()
        .to_string();
        assert!(tokens.contains("\"one\"") && !tokens.contains("LazyLock"), "{tokens}");

        // String key error path and static string map const_values + map entry
        _ = handle_literal_string_keys(
            CollectionEmitter::new(&parse_quote!(&'static str)),
            vec![Entry {
                key: parse_quote!(foo),
                value: None,
            }],
            MacroKind::String,
        )
        .unwrap_err();
        let static_str_map = CollectionEmitter::new(&parse_quote!(&'static str))
            .value_type(&parse_quote!(i32))
            .symbol_name("S")
            .static_instance(true);
        let tokens = process(
            Payload {
                entries: vec![Entry {
                    key: parse_quote!("alpha"),
                    value: Some(parse_quote!(42)),
                }],
            },
            static_str_map,
            MacroKind::String,
        )
        .unwrap()
        .to_string();
        assert!(
            tokens.contains("\"alpha\"") && tokens.contains("42") && !tokens.contains("LazyLock"),
            "{tokens}"
        );
    }

    #[test]
    fn handle_expr_keys_sets_non_const_and_pushes_entries() {
        let emitter = CollectionEmitter::new(&parse_quote!(i32)).const_keys(true).const_values(true);

        let map_entries = vec![Entry {
            key: parse_quote!(k1),
            value: Some(parse_quote!(v1)),
        }];
        let _ = handle_expr_keys(emitter.clone(), map_entries, |e, ce| {
            let dbg = format!("{e:?}");
            assert!(dbg.contains("const_keys: false"), "{dbg}");
            assert!(dbg.contains("const_values: false"), "{dbg}");
            assert_eq!(ce.len(), 1);
            Ok(TokenStream::new())
        })
        .unwrap();

        let set_entries = vec![Entry {
            key: parse_quote!(k1),
            value: None,
        }];
        let _ = handle_expr_keys(emitter, set_entries, |_, ce| {
            assert_eq!(ce.len(), 1);
            Ok(TokenStream::new())
        })
        .unwrap();
    }

    #[test]
    fn undecided_literals_resolve_declared_scalar_type() {
        let cases: &[(&str, &str)] = &[
            ("i8", "i8"),
            ("i16", "i16"),
            ("i32", "i32"),
            ("i64", "i64"),
            ("isize", "isize"),
            ("u8", "u8"),
            ("u16", "u16"),
            ("u32", "u32"),
            ("u64", "u64"),
            ("usize", "usize"),
        ];
        for &(ty_str, expected) in cases {
            let ty: Type = parse_str(ty_str).unwrap();
            let emitter = CollectionEmitter::new(&ty).value_type(&parse_quote!(i32));
            let key: Expr = if ty_str.starts_with('i') {
                parse_quote!(-1)
            } else {
                parse_quote!(1)
            };
            let tokens = process(
                Payload {
                    entries: vec![Entry {
                        key,
                        value: Some(parse_quote!(7)),
                    }],
                },
                emitter,
                MacroKind::Scalar,
            )
            .unwrap()
            .to_string();
            // the indices of `isize` depend on the target
            let implementation = if ty_str == "isize" {
                "InlineScanMap"
            } else {
                "InlineDenseScalarLookupMap"
            };
            let expected_entry = if ty_str.starts_with('i') { "(- 1 , 7)" } else { "(1 , 7)" };
            assert!(
                tokens.contains(implementation) && tokens.contains(expected) && tokens.contains(expected_entry) && !tokens.contains("1i32"),
                "{ty_str}: {tokens}"
            );
        }

        // types we don't know aren't hashed
        for (ty, implementation) in [("isize", "InlineHashSet"), ("KeyAlias", "InlineEytzingerSearchSet")] {
            let entries = (0..10)
                .map(|i| Entry {
                    key: parse_str(&(i * i * 100_000).to_string()).unwrap(),
                    value: None,
                })
                .collect();
            let emitter = CollectionEmitter::new(&parse_str(ty).unwrap());
            let tokens = process(Payload { entries }, emitter, MacroKind::Scalar).unwrap().to_string();
            assert!(tokens.contains(implementation), "{ty}: {tokens}");
        }

        // Qualified primitive paths resolve directly to their primitive scalar type
        for ty in [parse_quote!(::core::primitive::i8), parse_quote!(std::primitive::i16)] {
            let emitter = CollectionEmitter::new(&ty)
                .value_type(&parse_quote!(i32))
                .symbol_name("S")
                .static_instance(true);
            let tokens = process(
                Payload {
                    entries: vec![Entry {
                        key: parse_quote!(-1),
                        value: Some(parse_quote!(7)),
                    }],
                },
                emitter,
                MacroKind::Scalar,
            )
            .unwrap()
            .to_string();
            assert!(
                tokens.contains("InlineDenseScalarLookupMap") && !tokens.contains("1i32") && !tokens.contains("LazyLock"),
                "{tokens}"
            );
        }

        // Unresolved declared scalar types (both local and static) emit const ordered inline collections
        // without forcing i32 suffixes or i32 scalar lookup bounds.
        for ty in [
            parse_quote!(KeyAlias),
            parse_quote!(foo::primitive::i8),
            parse_quote!(core::other::i8),
            parse_quote!(a::b),
            parse_quote!(&i32),
        ] {
            let emitter = CollectionEmitter::new(&ty)
                .value_type(&parse_quote!(i32))
                .symbol_name("S")
                .static_instance(true);
            let tokens = process(
                Payload {
                    entries: vec![Entry {
                        key: parse_quote!(-1),
                        value: Some(parse_quote!(7)),
                    }],
                },
                emitter,
                MacroKind::Scalar,
            )
            .unwrap()
            .to_string();
            assert!(
                tokens.contains("InlineScanMap")
                    && tokens.contains("(- 1 , 7)")
                    && !tokens.contains("1i32")
                    && !tokens.contains("LazyLock"),
                "{tokens}"
            );
        }

        // Error propagation from parse_literal_scalar_entries::<i128> (overflow) and emit_ordered_collection (static+mut)
        let alias_ty: Type = parse_quote!(KeyAlias);
        let overflow_err = process(
            Payload {
                entries: vec![Entry {
                    key: parse_quote!(9999999999999999999999999999999999999999),
                    value: Some(parse_quote!(7)),
                }],
            },
            CollectionEmitter::new(&alias_ty).value_type(&parse_quote!(i32)),
            MacroKind::Scalar,
        )
        .unwrap_err()
        .to_string();
        assert_ne!(overflow_err, "");

        let bad_emitter = CollectionEmitter::new(&alias_ty)
            .value_type(&parse_quote!(i32))
            .symbol_name("S")
            .static_instance(true)
            .mutable(true);
        let err = process(
            Payload {
                entries: vec![Entry {
                    key: parse_quote!(-1),
                    value: Some(parse_quote!(7)),
                }],
            },
            bad_emitter,
            MacroKind::Scalar,
        )
        .unwrap_err()
        .to_string();
        assert_ne!(err, "");
    }
}
