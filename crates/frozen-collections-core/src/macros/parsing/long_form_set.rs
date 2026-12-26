//! Implementation of long form set.

use crate::macros::parsing::payload::{Payload, parse_set_payload};
use proc_macro2::Ident;
use syn::parse::{Parse, ParseStream};
use syn::{Expr, Token, Type, Visibility};

pub(crate) struct LongFormSet {
    pub(crate) var_name: Ident,
    pub(crate) type_name: Ident,
    pub(crate) value_type: Type,
    pub(crate) payload: Payload,

    pub(crate) visibility: Visibility,
    pub(crate) is_static: bool,
    pub(crate) is_mutable: bool,
}

impl Parse for LongFormSet {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // var_name: type_name
        let var_name = input.parse::<Ident>()?;
        _ = input.parse::<Token![:]>()?;
        let type_name = input.parse::<Ident>()?;

        // <value_type>
        _ = input.parse::<Token![<]>()?;
        let value_type = input.parse()?;
        _ = input.parse::<Token![>]>()?;
        _ = input.parse::<Token![,]>()?;

        Ok(Self {
            var_name,
            type_name,
            value_type,
            payload: parse_set_payload(input)?,

            // these get overridden by the caller
            visibility: Visibility::Inherited,
            is_static: false,
            is_mutable: false,
        })
    }
}

pub(crate) struct SetEntry {
    pub(crate) value: Expr,
}

impl Parse for SetEntry {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            value: input.parse::<Expr>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    #[test]
    fn parse_valid_defaults() {
        let s = syn::parse2::<LongFormSet>(quote!(S: MySet<i32>, {})).unwrap();
        assert_eq!(s.visibility, Visibility::Inherited);
        assert!(!s.is_static);
        assert!(!s.is_mutable);
    }

    #[test]
    fn parse_errors() {
        assert!(syn::parse2::<LongFormSet>(quote!(S MySet<i32>, {})).is_err());
        assert!(syn::parse2::<LongFormSet>(quote!(S: 123<i32>, {})).is_err());
        assert!(syn::parse2::<LongFormSet>(quote!(S: MySet(i32), {})).is_err());
        assert!(syn::parse2::<LongFormSet>(quote!(S: MySet<123>, {})).is_err());
        assert!(syn::parse2::<LongFormSet>(quote!(S: MySet<i32, {})).is_err());
        assert!(syn::parse2::<LongFormSet>(quote!(S: MySet<i32> {})).is_err());
        assert!(syn::parse2::<LongFormSet>(quote!(S: MySet<i32>, not_braced)).is_err());
        assert!(syn::parse2::<SetEntry>(quote!(:)).is_err());
    }
}
