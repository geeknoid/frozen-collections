use proc_macro2::{Ident, TokenStream};
use quote::quote;
use syn::{Data, DataEnum, DataStruct, DeriveInput, Error, Expr, Fields, Index, Member, UnOp, WherePredicate, parse_quote};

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
        Data::Enum(data) => enum_body(&input.ident, data)?,
        Data::Struct(data) => {
            let (body, field_type) = struct_body(&input.ident, data)?;

            // Without type parameters, the compiler's message about a field which isn't a scalar is better without this.
            if input.generics.type_params().next().is_some() {
                let field_bound: WherePredicate = parse_quote!(#field_type: ::frozen_collections::Scalar);

                // The field being a scalar doesn't always imply that the type parameters have what the struct's own derives ask for.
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
fn enum_body(name: &Ident, data: &DataEnum) -> syn::Result<TokenStream> {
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

    let target_dependent = !discriminants.into_iter().all(is_same_on_all_targets);

    Ok(quote! {
        const TARGET_DEPENDENT_INDEX: bool = #target_dependent;

        #[inline]
        fn index(&self) -> usize {
            (*self as i128).wrapping_sub(const { ::frozen_collections::__lowest_discriminant(&[#(Self::#idents as i128),*]) }) as usize
        }
    })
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

    let body = quote! {
        const TARGET_DEPENDENT_INDEX: bool = <#ty as ::frozen_collections::Scalar>::TARGET_DEPENDENT_INDEX;
        const TARGET_DEPENDENT_LOW_BITS: bool = <#ty as ::frozen_collections::Scalar>::TARGET_DEPENDENT_LOW_BITS;

        #[inline]
        fn index(&self) -> usize {
            <#ty as ::frozen_collections::Scalar>::index(&self.#member)
        }
    };

    Ok((body, ty))
}

/// Whether a discriminant is known to have the same value on all targets, as opposed to something like `usize::MAX`.
fn is_same_on_all_targets(discriminant: &Expr) -> bool {
    match discriminant {
        Expr::Lit(_) => true,
        Expr::Unary(unary) => matches!(unary.op, UnOp::Neg(_)) && is_same_on_all_targets(&unary.expr),
        Expr::Binary(binary) => is_same_on_all_targets(&binary.left) && is_same_on_all_targets(&binary.right),
        Expr::Paren(paren) => is_same_on_all_targets(&paren.expr),
        Expr::Group(group) => is_same_on_all_targets(&group.expr),

        // for things like `b'A' as isize`
        Expr::Cast(cast) => matches!(*cast.expr, Expr::Lit(_)),
        _ => false,
    }
}
