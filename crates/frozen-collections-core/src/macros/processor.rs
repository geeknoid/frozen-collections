//! Implementation of processor.

use crate::emit::{CollectionEmitter, CollectionEntry, NonLiteralKey};
use crate::macros::parsing::entry::Entry;
use crate::macros::parsing::payload::Payload;
use crate::traits::Scalar;
use alloc::format;
use core::fmt::Display;
use core::str::FromStr;
use proc_macro2::{Span, TokenStream};
use quote::ToTokens;
use syn::{Expr, ExprLit, Lit, LitInt, LitStr, parse_str, parse2};

#[cfg(not(feature = "std"))]
use alloc::string::{String, ToString};
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum MacroKind {
    Scalar,
    String,
    Hashed,
    Ordered,
}

#[derive(Eq, PartialEq)]
enum ScalarType {
    I8,
    I16,
    I32,
    I64,
    ISize,
    U8,
    U16,
    U32,
    U64,
    USize,
    Undecided,
}

#[derive(Eq, PartialEq)]
enum DiscoveredKeyKind {
    LiteralScalar(ScalarType),
    LiteralString,
    Expression,
}

enum EffectiveKeyKind {
    AllLiteralScalars(ScalarType),
    LiteralAndExpressionScalars,
    AllLiteralStrings,
    LiteralAndExpressionStrings,
    Hashed,
    Ordered,
}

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
            Some(ScalarType::Undecided) | None if !emitter.inferred_key_type => handle_unresolved_literal_scalar_keys(emitter, entries),
            Some(ScalarType::Undecided) | None => handle_literal_scalar_keys::<i32>(emitter, entries, "i32"),
        },
        EffectiveKeyKind::LiteralAndExpressionScalars => handle_expr_keys(emitter, entries, CollectionEmitter::emit_scalar_collection_expr),
        EffectiveKeyKind::AllLiteralStrings => handle_literal_string_keys(emitter, entries),
        EffectiveKeyKind::LiteralAndExpressionStrings => handle_expr_keys(emitter, entries, CollectionEmitter::emit_string_collection_expr),
        EffectiveKeyKind::Hashed => handle_expr_keys(emitter, entries, CollectionEmitter::emit_hash_collection_expr),
        EffectiveKeyKind::Ordered => handle_expr_keys(emitter, entries, CollectionEmitter::emit_ordered_collection_expr),
    }
}

fn declared_scalar_type(ty: &syn::Type) -> Option<ScalarType> {
    let syn::Type::Path(path) = ty else {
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

fn assess_keys(entries: &[Entry], macro_kind: MacroKind) -> syn::Result<EffectiveKeyKind> {
    let mut num_strings = 0;
    let mut num_scalars = 0;
    let mut scalar_type: ScalarType = ScalarType::Undecided;

    for entry in entries {
        let discovered_key_kind = match &entry.key {
            Expr::Lit(expr) => eval_literal_expr(expr)?,
            Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Neg(_)) => match &*unary.expr {
                Expr::Lit(expr) => eval_negated_literal_expr(expr)?,
                _ => DiscoveredKeyKind::Expression,
            },
            Expr::Group(group) => match &*group.expr {
                Expr::Lit(expr) => eval_literal_expr(expr)?,
                Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Neg(_)) => match &*unary.expr {
                    Expr::Lit(expr) => eval_negated_literal_expr(expr)?,
                    _ => DiscoveredKeyKind::Expression,
                },
                _ => DiscoveredKeyKind::Expression,
            },
            _ => DiscoveredKeyKind::Expression,
        };

        if macro_kind == MacroKind::Scalar && discovered_key_kind == DiscoveredKeyKind::LiteralString {
            return Err(syn::Error::new(Span::call_site(), "scalar macro cannot contain string keys"));
        } else if macro_kind == MacroKind::String
            && discovered_key_kind != DiscoveredKeyKind::LiteralString
            && discovered_key_kind != DiscoveredKeyKind::Expression
        {
            return Err(syn::Error::new(Span::call_site(), "string macro cannot contain scalar keys"));
        }

        match discovered_key_kind {
            DiscoveredKeyKind::LiteralScalar(ScalarType::Undecided) => num_scalars += 1,
            DiscoveredKeyKind::LiteralScalar(discovered_scalar_type) => {
                num_scalars += 1;
                if scalar_type == ScalarType::Undecided {
                    scalar_type = discovered_scalar_type;
                } else if discovered_scalar_type != scalar_type {
                    return Err(syn::Error::new(Span::call_site(), "incompatible scalar literal type"));
                }
            }

            DiscoveredKeyKind::LiteralString => num_strings += 1,
            DiscoveredKeyKind::Expression => {}
        }
    }

    Ok(if num_scalars == entries.len() {
        EffectiveKeyKind::AllLiteralScalars(scalar_type)
    } else if num_scalars > 0 && num_strings == 0 {
        EffectiveKeyKind::LiteralAndExpressionScalars
    } else if num_strings == entries.len() {
        EffectiveKeyKind::AllLiteralStrings
    } else if num_strings > 0 {
        EffectiveKeyKind::LiteralAndExpressionStrings
    } else {
        match macro_kind {
            MacroKind::Scalar => EffectiveKeyKind::LiteralAndExpressionScalars,
            MacroKind::String => EffectiveKeyKind::LiteralAndExpressionStrings,
            MacroKind::Hashed => EffectiveKeyKind::Hashed,
            MacroKind::Ordered => EffectiveKeyKind::Ordered,
        }
    })
}

fn eval_literal_expr(expr: &ExprLit) -> syn::Result<DiscoveredKeyKind> {
    let kind = match &expr.lit {
        Lit::Str(_) => DiscoveredKeyKind::LiteralString,
        Lit::Int(expr) => match expr.suffix() {
            "i8" => DiscoveredKeyKind::LiteralScalar(ScalarType::I8),
            "i16" => DiscoveredKeyKind::LiteralScalar(ScalarType::I16),
            "i32" => DiscoveredKeyKind::LiteralScalar(ScalarType::I32),
            "i64" => DiscoveredKeyKind::LiteralScalar(ScalarType::I64),
            "isize" => DiscoveredKeyKind::LiteralScalar(ScalarType::ISize),
            "u8" => DiscoveredKeyKind::LiteralScalar(ScalarType::U8),
            "u16" => DiscoveredKeyKind::LiteralScalar(ScalarType::U16),
            "u32" => DiscoveredKeyKind::LiteralScalar(ScalarType::U32),
            "u64" => DiscoveredKeyKind::LiteralScalar(ScalarType::U64),
            "usize" => DiscoveredKeyKind::LiteralScalar(ScalarType::USize),
            "" => DiscoveredKeyKind::LiteralScalar(ScalarType::Undecided),
            _ => {
                return Err(syn::Error::new_spanned(
                    expr,
                    format!("unknown suffix {} for scalar value", expr.suffix()),
                ));
            }
        },
        _ => {
            return Err(syn::Error::new_spanned(expr, "invalid literal, expecting a scalar or string value"));
        }
    };

    Ok(kind)
}

fn eval_negated_literal_expr(expr: &ExprLit) -> syn::Result<DiscoveredKeyKind> {
    let Lit::Int(lit) = &expr.lit else {
        return Ok(DiscoveredKeyKind::Expression);
    };
    let kind = match lit.suffix() {
        "i8" => DiscoveredKeyKind::LiteralScalar(ScalarType::I8),
        "i16" => DiscoveredKeyKind::LiteralScalar(ScalarType::I16),
        "i32" => DiscoveredKeyKind::LiteralScalar(ScalarType::I32),
        "i64" => DiscoveredKeyKind::LiteralScalar(ScalarType::I64),
        "isize" => DiscoveredKeyKind::LiteralScalar(ScalarType::ISize),
        "" => DiscoveredKeyKind::LiteralScalar(ScalarType::Undecided),
        _ => {
            return Err(syn::Error::new_spanned(
                lit,
                format!("cannot negate scalar literal with suffix {}", lit.suffix()),
            ));
        }
    };
    Ok(kind)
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

fn handle_unresolved_literal_scalar_keys(emitter: CollectionEmitter, entries: Vec<Entry>) -> syn::Result<TokenStream> {
    let coll_entries = parse_literal_scalar_entries::<i128>(entries, "")?;

    emitter
        .const_keys(true)
        .const_values(true)
        .emit_ordered_collection(coll_entries)
        .map_err(|e| syn::Error::new(Span::call_site(), e.as_str()))
}

fn extract_scalar_lit(expr: &Expr) -> syn::Result<(bool, LitInt)> {
    let inner = match expr {
        Expr::Group(group) => &*group.expr,
        other => other,
    };
    match inner {
        Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Neg(_)) => {
            let lit = parse2::<LitInt>(unary.expr.to_token_stream())?;
            Ok((true, lit))
        }
        other => {
            let lit = parse2::<LitInt>(other.to_token_stream())?;
            Ok((false, lit))
        }
    }
}

fn handle_literal_string_keys(emitter: CollectionEmitter, entries: Vec<Entry>) -> syn::Result<TokenStream> {
    let mut coll_entries = Vec::with_capacity(entries.len());
    for entry in entries {
        let ls = parse2::<LitStr>(entry.key.to_token_stream())?;

        if let Some(value) = entry.value {
            coll_entries.push(CollectionEntry::map_entry(ls.value(), entry.key, value));
        } else {
            coll_entries.push(CollectionEntry::set_entry(ls.value(), entry.key));
        }
    }

    emitter
        .const_keys(true)
        .const_values(true)
        .emit_string_collection(coll_entries)
        .map_err(|e| syn::Error::new(Span::call_site(), e.as_str()))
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
    use syn::{ExprGroup, parse_quote};

    #[cfg(not(feature = "std"))]
    use alloc::boxed::Box;

    #[test]
    fn extract_scalar_lit_unwraps_expr_group() {
        let grouped = Expr::Group(ExprGroup {
            attrs: Vec::new(),
            group_token: syn::token::Group::default(),
            expr: Box::new(parse_quote!(-7_i32)),
        });
        let (negated, lit) = extract_scalar_lit(&grouped).unwrap();
        assert!(negated);
        assert_eq!(lit.base10_digits(), "7");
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
    fn assess_keys_handles_unary_and_grouped_and_mixed_entries() {
        let wrap = |expr: Expr| {
            Expr::Group(ExprGroup {
                attrs: Vec::new(),
                group_token: syn::token::Group::default(),
                expr: Box::new(expr),
            })
        };

        // Non-negation unary is an expression, not a negated scalar literal
        let res = assess_keys(
            &[Entry {
                key: parse_quote!(!1_i32),
                value: None,
            }],
            MacroKind::Hashed,
        )
        .unwrap();
        assert!(matches!(res, EffectiveKeyKind::Hashed));

        // Grouped literal scalar
        let res = assess_keys(
            &[Entry {
                key: wrap(parse_quote!(1_i32)),
                value: None,
            }],
            MacroKind::Hashed,
        )
        .unwrap();
        assert!(matches!(res, EffectiveKeyKind::AllLiteralScalars(ScalarType::I32)));

        // Grouped invalid literal propagates error
        assert!(
            assess_keys(
                &[Entry {
                    key: wrap(parse_quote!(1.5_f64)),
                    value: None,
                }],
                MacroKind::Hashed,
            )
            .is_err()
        );

        // Grouped negated literal scalar
        let res = assess_keys(
            &[Entry {
                key: wrap(parse_quote!(-1_i32)),
                value: None,
            }],
            MacroKind::Hashed,
        )
        .unwrap();
        assert!(matches!(res, EffectiveKeyKind::AllLiteralScalars(ScalarType::I32)));

        // Grouped non-negation unary is an expression
        let res = assess_keys(
            &[Entry {
                key: wrap(parse_quote!(!1_i32)),
                value: None,
            }],
            MacroKind::Hashed,
        )
        .unwrap();
        assert!(matches!(res, EffectiveKeyKind::Hashed));

        // Grouped negated unsigned literal propagates error
        assert!(
            assess_keys(
                &[Entry {
                    key: wrap(parse_quote!(-1_u32)),
                    value: None,
                }],
                MacroKind::Hashed,
            )
            .is_err()
        );

        // Mixed scalar and string literals -> LiteralAndExpressionStrings
        let res = assess_keys(
            &[
                Entry {
                    key: parse_quote!(1_i32),
                    value: None,
                },
                Entry {
                    key: parse_quote!("a"),
                    value: None,
                },
            ],
            MacroKind::Hashed,
        )
        .unwrap();
        assert!(matches!(res, EffectiveKeyKind::LiteralAndExpressionStrings));

        // Single scalar + expression -> LiteralAndExpressionScalars
        let res = assess_keys(
            &[
                Entry {
                    key: parse_quote!(1_i32),
                    value: None,
                },
                Entry {
                    key: parse_quote!(x),
                    value: None,
                },
            ],
            MacroKind::Hashed,
        )
        .unwrap();
        assert!(matches!(res, EffectiveKeyKind::LiteralAndExpressionScalars));

        // Single string + expression -> LiteralAndExpressionStrings
        let res = assess_keys(
            &[
                Entry {
                    key: parse_quote!("a"),
                    value: None,
                },
                Entry {
                    key: parse_quote!(x),
                    value: None,
                },
            ],
            MacroKind::Hashed,
        )
        .unwrap();
        assert!(matches!(res, EffectiveKeyKind::LiteralAndExpressionStrings));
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
            let ty: syn::Type = parse_str(ty_str).unwrap();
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
        let alias_ty: syn::Type = parse_quote!(KeyAlias);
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
