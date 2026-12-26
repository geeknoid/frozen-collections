//! Implementation of entry.

use syn::parse::{Parse, ParseStream};
use syn::{Expr, Token};

#[derive(Clone)]
pub(crate) struct Entry {
    pub(crate) key: Expr,
    pub(crate) value: Option<Expr>,
}

impl Parse for Entry {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let key = input.parse::<Expr>()?;
        _ = input.parse::<Token![:]>()?;
        let value = Some(input.parse::<Expr>()?);

        Ok(Self { key, value })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    #[test]
    fn parse_errors() {
        assert!(syn::parse2::<Entry>(quote!(: 1)).is_err());
        assert!(syn::parse2::<Entry>(quote!(1 2)).is_err());
        assert!(syn::parse2::<Entry>(quote!(1:)).is_err());
    }
}
