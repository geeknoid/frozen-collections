use crate::macros::processor::declared_scalar_type;
use proc_macro2::{Ident, TokenStream};
use quote::quote;
use syn::punctuated::Punctuated;
use syn::{
    Attribute, BinOp, Data, DataEnum, DataStruct, DeriveInput, Error, Expr, ExprLit, Fields, Index, Lit, Member, Meta, Token, UnOp,
    WherePredicate, parse_quote,
};

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// Implementation logic for the `Scalar` derive macro.
///
/// # Errors
///
/// Fails if the input is neither an enum nor a struct, if it's an enum without variants or with variants that have fields, or if it's a
/// struct that doesn't have exactly one field.
pub fn derive_scalar_macro(args: TokenStream) -> syn::Result<TokenStream> {
    let mut input: DeriveInput = syn::parse2(args)?;

    let body = match &input.data {
        Data::Enum(data) => enum_body(&input, data)?,
        Data::Struct(data) => {
            let (body, field_type) = struct_body(&input.ident, data)?;

            // Without parameters, the compiler's message about a field which isn't a scalar is better without this.
            if !input.generics.params.is_empty() {
                let field_bound: WherePredicate = parse_quote!(#field_type: ::frozen_collections::Scalar);

                // The field being a scalar doesn't always imply that the parameters have what the struct's own derives ask for.
                let self_bound = parse_quote!(Self: ::core::cmp::Ord + ::core::marker::Copy);

                input.generics.make_where_clause().predicates.extend([field_bound, self_bound]);
            }

            body
        }
        Data::Union(_) => return Err(Error::new_spanned(&input.ident, "Scalar can only be used with enums and structs")),
    };

    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::frozen_collections::Scalar for #name #ty_generics #where_clause {
            #body
        }
    })
}

/// Uses a value's distance from the enum's lowest value as its index, which puts the indices in the same order as a derived `Ord`.
fn enum_body(input: &DeriveInput, data: &DataEnum) -> syn::Result<TokenStream> {
    let name = &input.ident;
    if data.variants.is_empty() {
        return Err(Error::new_spanned(name, "Scalar can only be used with non-empty enums"));
    }

    for v in &data.variants {
        if v.fields != Fields::Unit {
            return Err(Error::new_spanned(
                &v.ident,
                "Scalar can only be used with enums that only contain unit variants",
            ));
        }
    }

    let idents: Vec<_> = data.variants.iter().map(|v| &v.ident).collect();
    let discriminants: Vec<_> = data
        .variants
        .iter()
        .filter_map(|v| v.discriminant.as_ref())
        .map(|(_, expr)| expr)
        .collect();

    if discriminants.is_empty() {
        let indices = 0_usize..;

        return Ok(quote! {
            const TARGET_DEPENDENT_INDEX: bool = false;

            #[inline]
            fn index(&self) -> usize {
                match self {
                    #(#name::#idents => #indices),*
                }
            }
        });
    }

    let from_u128 = input.attrs.iter().any(is_repr_u128);
    let target_dependent = !discriminants.into_iter().all(is_same_on_all_targets);

    Ok(quote! {
        const TARGET_DEPENDENT_INDEX: bool = #target_dependent;

        #[inline]
        fn index(&self) -> usize {
            (*self as i128).wrapping_sub(const { ::frozen_collections::__lowest_discriminant(&[#(Self::#idents as i128),*], #from_u128) }) as usize
        }
    })
}

/// Whether this is something like `#[repr(u128)]` or `#[repr(C, u128)]`.
fn is_repr_u128(attribute: &Attribute) -> bool {
    attribute.path().is_ident("repr")
        && attribute
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .is_ok_and(|args| args.iter().any(|arg| arg.path().is_ident("u128")))
}

/// Uses the index of the struct's only field. Also returns the type of that field.
fn struct_body<'a>(name: &Ident, data: &'a DataStruct) -> syn::Result<(TokenStream, &'a syn::Type)> {
    let mut fields = data.fields.iter();
    let (Some(field), None) = (fields.next(), fields.next()) else {
        return Err(Error::new_spanned(
            name,
            "Scalar can only be used with structs that have exactly one field",
        ));
    };

    let ty = &field.ty;
    let member = field.ident.clone().map_or_else(|| Member::Unnamed(Index::from(0)), Member::Named);

    // This copies the field, since it's not possible to borrow the fields of packed structs.
    let body = quote! {
        const TARGET_DEPENDENT_INDEX: bool = <#ty as ::frozen_collections::Scalar>::TARGET_DEPENDENT_INDEX;
        const TARGET_DEPENDENT_LOW_BITS: bool = <#ty as ::frozen_collections::Scalar>::TARGET_DEPENDENT_LOW_BITS;

        #[inline]
        fn index(&self) -> usize {
            <#ty as ::frozen_collections::Scalar>::index(&{ self.#member })
        }
    };

    Ok((body, ty))
}

/// Whether a discriminant is known to have the same value on all targets, as opposed to something like `usize::MAX`.
///
/// Discriminants are of type `isize` by default. Most calculations which overflow on a 32-bit target don't compile there, but shifts
/// and casts silently drop bits instead.
fn is_same_on_all_targets(discriminant: &Expr) -> bool {
    match discriminant {
        Expr::Lit(_) => true,
        Expr::Unary(unary) => matches!(unary.op, UnOp::Neg(_)) && is_same_on_all_targets(&unary.expr),
        Expr::Binary(binary) if matches!(binary.op, BinOp::Shl(_)) => is_small_shift(&binary.left, &binary.right),
        Expr::Binary(binary) => is_same_on_all_targets(&binary.left) && is_same_on_all_targets(&binary.right),
        Expr::Paren(paren) => is_same_on_all_targets(&paren.expr),
        Expr::Group(group) => is_same_on_all_targets(&group.expr),
        Expr::Cast(cast) => {
            // other types may be aliases, which could be different on each target
            matches!(&*cast.expr, Expr::Lit(literal) if matches!(literal.lit, Lit::Byte(_) | Lit::Char(_)))
                && declared_scalar_type(&cast.ty).is_some()
        }
        _ => false,
    }
}

/// Whether this shifts one literal by another, with a result that fits in 32 bits.
fn is_small_shift(value: &Expr, amount: &Expr) -> bool {
    let (Expr::Lit(ExprLit { lit: Lit::Int(value), .. }), Expr::Lit(ExprLit { lit: Lit::Int(amount), .. })) = (value, amount) else {
        return false;
    };

    let max_value = amount.base10_parse().ok().and_then(|amount| i32::MAX.checked_shr(amount));
    value.base10_parse::<i32>().is_ok_and(|value| Some(value) <= max_value)
}
