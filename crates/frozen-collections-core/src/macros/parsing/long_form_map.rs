//! Implementation of long form map.

use crate::macros::parsing::payload::{Payload, parse_map_payload};
use proc_macro2::Ident;
use syn::parse::{Parse, ParseStream};
use syn::{Token, Type, Visibility};

pub(crate) struct LongFormMap {
    pub(crate) var_name: Ident,
    pub(crate) type_name: Ident,

    pub(crate) key_type: Type,
    pub(crate) value_type: Type,
    pub(crate) payload: Payload,

    pub(crate) visibility: Visibility,
    pub(crate) is_static: bool,
    pub(crate) is_mutable: bool,
}

impl Parse for LongFormMap {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // var_name: type_name
        let var_name = input.parse::<Ident>()?;
        _ = input.parse::<Token![:]>()?;
        let type_name = input.parse::<Ident>()?;

        // <key_type, value_type>
        _ = input.parse::<Token![<]>()?;
        let key_type = input.parse()?;
        _ = input.parse::<Token![,]>()?;
        let value_type = input.parse()?;
        _ = input.parse::<Token![>]>()?;
        _ = input.parse::<Token![,]>()?;

        Ok(Self {
            var_name,
            type_name,
            key_type,
            value_type,
            payload: parse_map_payload(input)?,

            // these get overridden by the caller
            visibility: Visibility::Inherited,
            is_static: false,
            is_mutable: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    #[test]
    fn parse_valid_defaults() {
        let m = syn::parse2::<LongFormMap>(quote!(M: MyMap<i32, i32>, {})).unwrap();
        assert_eq!(m.visibility, Visibility::Inherited);
        assert!(!m.is_static);
        assert!(!m.is_mutable);
    }

    #[test]
    fn parse_errors() {
        assert!(syn::parse2::<LongFormMap>(quote!(123: MyMap<i32, i32>, {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M MyMap<i32, i32>, {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M: 123<i32, i32>, {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M: MyMap(i32, i32), {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M: MyMap<123, i32>, {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M: MyMap<i32 i32>, {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M: MyMap<i32, 123>, {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M: MyMap<i32, i32, {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M: MyMap<i32, i32> {})).is_err());
        assert!(syn::parse2::<LongFormMap>(quote!(M: MyMap<i32, i32>, not_braced)).is_err());
    }
}
