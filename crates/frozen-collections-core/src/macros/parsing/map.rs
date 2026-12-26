//! Implementation of map.

use crate::macros::parsing::long_form_map::LongFormMap;
use crate::macros::parsing::short_form_map::ShortFormMap;
use syn::parse::Parse;
use syn::{Token, Visibility};

#[expect(
    clippy::large_enum_variant,
    reason = "Parsed once at proc-macro compile time and immediately consumed"
)]
pub(crate) enum Map {
    Short(ShortFormMap),
    Long(LongFormMap),
}

impl Parse for Map {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        let visibility = input.parse::<Visibility>()?;
        if visibility != Visibility::Inherited && !input.peek(Token![static]) {
            return Err(input.error("expected `static`"));
        }

        if input.peek(Token![static]) {
            // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "peek(Token![static]) just succeeded on the same stream, so parsing static cannot fail")]
            _ = input.parse::<Token![static]>()?;
            let mut m = input.parse::<LongFormMap>()?;
            m.visibility = visibility;
            m.is_static = true;
            Ok(Self::Long(m))
        } else if input.peek(Token![let]) {
            // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "peek(Token![let]) just succeeded on the same stream, so parsing let cannot fail")]
            _ = input.parse::<Token![let]>()?;

            let is_mutable = if input.peek(Token![mut]) {
                // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "peek(Token![mut]) just succeeded on the same stream, so parsing mut cannot fail")]
                _ = input.parse::<Token![mut]>()?;
                true
            } else {
                false
            };

            let mut m = input.parse::<LongFormMap>()?;
            m.is_mutable = is_mutable;
            Ok(Self::Long(m))
        } else {
            Ok(Self::Short(input.parse()?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    #[test]
    fn parse_forms_and_flags() {
        let m = syn::parse2::<Map>(quote!(pub static M: MyMap<i32, i32>, {})).unwrap();
        assert!(matches!(m, Map::Long(l) if matches!(l.visibility, Visibility::Public(_)) && l.is_static && !l.is_mutable));

        let m = syn::parse2::<Map>(quote!(let mut M: MyMap<i32, i32>, {})).unwrap();
        assert!(matches!(m, Map::Long(l) if l.visibility == Visibility::Inherited && !l.is_static && l.is_mutable));

        let m = syn::parse2::<Map>(quote!(let M: MyMap<i32, i32>, {})).unwrap();
        assert!(matches!(m, Map::Long(l) if l.visibility == Visibility::Inherited && !l.is_static && !l.is_mutable));
    }

    #[test]
    fn parse_errors() {
        assert!(syn::parse2::<Map>(quote!(pub(in 123) static M: MyMap<i32, i32>, {})).is_err());
        assert!(syn::parse2::<Map>(quote!(static 123)).is_err());
        assert!(syn::parse2::<Map>(quote!(let 123)).is_err());
        assert!(syn::parse2::<Map>(quote!(not_braced)).is_err());
    }
}
