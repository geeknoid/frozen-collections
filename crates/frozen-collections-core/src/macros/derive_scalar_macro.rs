use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields};

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// Implementation logic for the `Scalar` derive macro.
///
/// # Errors
///
/// Fails if the input isn't an enum, or if it's an enum without variants, with variants that have fields, or with explicit discriminants.
pub fn derive_scalar_macro(args: TokenStream) -> syn::Result<TokenStream> {
    let input: DeriveInput = syn::parse2(args)?;
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let Data::Enum(variants) = &input.data else {
        return Err(Error::new_spanned(name, "Scalar can only be used with enums"));
    };

    if variants.variants.is_empty() {
        return Err(Error::new_spanned(name, "Scalar can only be used with non-empty enums"));
    }

    for v in &variants.variants {
        if v.fields != Fields::Unit {
            return Err(Error::new_spanned(
                &v.ident,
                "Scalar can only be used with enums that only contain unit variants",
            ));
        }

        if v.discriminant.is_some() {
            return Err(Error::new_spanned(
                &v.ident,
                "Scalar can only be used with enums that do not have explicit discriminants",
            ));
        }
    }

    let mut matches = Vec::new();
    for variant in &variants.variants {
        let ident = &variant.ident;

        let index = matches.len();
        matches.push(quote! { #name::#ident => #index});
    }

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::frozen_collections::Scalar for #name #ty_generics #where_clause {
            const TARGET_DEPENDENT_INDEX: bool = false;

            fn index(&self) -> usize {
                match self {
                    #(#matches),*
                }
            }
        }
    })
}
