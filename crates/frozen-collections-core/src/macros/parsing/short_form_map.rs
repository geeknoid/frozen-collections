//! Implementation of short form map.

use crate::macros::parsing::payload::{Payload, parse_map_payload};
use syn::parse::{Parse, ParseStream};

pub(crate) struct ShortFormMap {
    pub(crate) payload: Payload,
}

impl Parse for ShortFormMap {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        Ok(Self {
            payload: parse_map_payload(input)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    #[test]
    fn parse_error() {
        assert!(syn::parse2::<ShortFormMap>(quote!(not_braced)).is_err());
    }
}
