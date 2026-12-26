//! Implementation of short form set.

use crate::macros::parsing::payload::{Payload, parse_set_payload};
use syn::parse::{Parse, ParseStream};

pub(crate) struct ShortFormSet {
    pub(crate) payload: Payload,
}

impl Parse for ShortFormSet {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            payload: parse_set_payload(input)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    #[test]
    fn parse_error() {
        assert!(syn::parse2::<ShortFormSet>(quote!(not_braced)).is_err());
    }
}
