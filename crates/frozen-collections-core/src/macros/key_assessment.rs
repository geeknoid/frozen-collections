//! Finding out what kind of keys a macro got.

use crate::macros::parsing::entry::Entry;
use alloc::format;
use proc_macro2::Span;
use syn::{Expr, ExprLit, Lit, UnOp};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum MacroKind {
    Scalar,
    String,
    CaseInsensitiveAsciiString,
    Hashed,
    Ordered,
}

#[derive(Eq, PartialEq)]
pub(super) enum ScalarType {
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
    Char,
    Undecided,
}

#[derive(Eq, PartialEq)]
pub(super) enum DiscoveredKeyKind {
    LiteralScalar(ScalarType),
    LiteralString,
    Expression,
}

pub(super) enum EffectiveKeyKind {
    AllLiteralScalars(ScalarType),
    LiteralAndExpressionScalars,
    AllLiteralStrings,
    LiteralAndExpressionStrings,
    Hashed,
    Ordered,
}
pub(super) fn assess_keys(entries: &[Entry], macro_kind: MacroKind) -> syn::Result<EffectiveKeyKind> {
    let mut num_strings = 0;
    let mut num_scalars = 0;
    let mut scalar_type: ScalarType = ScalarType::Undecided;

    for entry in entries {
        let discovered_key_kind = match &entry.key {
            Expr::Lit(expr) => eval_literal_expr(expr)?,
            Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => match &*unary.expr {
                Expr::Lit(expr) => eval_negated_literal_expr(expr)?,
                _ => DiscoveredKeyKind::Expression,
            },
            Expr::Group(group) => match &*group.expr {
                Expr::Lit(expr) => eval_literal_expr(expr)?,
                Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => match &*unary.expr {
                    Expr::Lit(expr) => eval_negated_literal_expr(expr)?,
                    _ => DiscoveredKeyKind::Expression,
                },
                _ => DiscoveredKeyKind::Expression,
            },
            _ => DiscoveredKeyKind::Expression,
        };

        if macro_kind == MacroKind::Scalar && discovered_key_kind == DiscoveredKeyKind::LiteralString {
            return Err(syn::Error::new(Span::call_site(), "scalar macro cannot contain string keys"));
        } else if matches!(macro_kind, MacroKind::String | MacroKind::CaseInsensitiveAsciiString)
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
            MacroKind::String | MacroKind::CaseInsensitiveAsciiString => EffectiveKeyKind::LiteralAndExpressionStrings,
            MacroKind::Hashed => EffectiveKeyKind::Hashed,
            MacroKind::Ordered => EffectiveKeyKind::Ordered,
        }
    })
}

fn eval_literal_expr(expr: &ExprLit) -> syn::Result<DiscoveredKeyKind> {
    let kind = match &expr.lit {
        Lit::Str(_) => DiscoveredKeyKind::LiteralString,
        Lit::Char(_) => DiscoveredKeyKind::LiteralScalar(ScalarType::Char),
        Lit::Byte(_) => DiscoveredKeyKind::LiteralScalar(ScalarType::U8),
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

#[cfg(test)]
mod tests {
    use super::*;
    use syn::token::Group;
    use syn::{ExprGroup, parse_quote};

    #[cfg(not(feature = "std"))]
    use {alloc::boxed::Box, alloc::vec::Vec};

    #[test]
    fn assess_keys_handles_unary_and_grouped_and_mixed_entries() {
        let wrap = |expr: Expr| {
            Expr::Group(ExprGroup {
                attrs: Vec::new(),
                group_token: Group::default(),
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
}
