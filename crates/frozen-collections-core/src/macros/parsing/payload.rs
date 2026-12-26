//! Implementation of payload.

use crate::macros::parsing::entry::Entry;
use crate::macros::parsing::long_form_set::SetEntry;
use syn::parse::Parse;
use syn::{Token, braced};

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// Data associated with a frozen collection macro.
pub(crate) struct Payload {
    pub(crate) entries: Vec<Entry>,
}

pub(crate) fn parse_set_payload(input: syn::parse::ParseStream) -> syn::Result<Payload> {
    // { value, value, ... };
    let content;
    _ = braced!(content in input);

    Ok(Payload {
        entries: content
            .parse_terminated(SetEntry::parse, Token![,])?
            .into_iter()
            .map(|x| Entry { key: x.value, value: None })
            .collect(),
    })
}

pub(crate) fn parse_map_payload(input: syn::parse::ParseStream) -> syn::Result<Payload> {
    // { key: value, key: value, ... };
    let content;
    _ = braced!(content in input);

    Ok(Payload {
        entries: content.parse_terminated(Entry::parse, Token![,])?.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;
    use syn::parse::Parser;

    #[test]
    fn parse_payload_errors() {
        assert!(parse_set_payload.parse2(quote!({ : })).is_err());
        assert!(parse_map_payload.parse2(quote!({ 1 })).is_err());
    }
}
