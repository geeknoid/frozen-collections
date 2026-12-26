//! Implementation of set.

use crate::macros::parsing::long_form_set::LongFormSet;
use crate::macros::parsing::short_form_set::ShortFormSet;
use syn::parse::Parse;
use syn::{Token, Visibility};

#[expect(
    clippy::large_enum_variant,
    reason = "Parsed once at proc-macro compile time and immediately consumed"
)]
pub(crate) enum Set {
    Short(ShortFormSet),
    Long(LongFormSet),
}

impl Parse for Set {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        let visibility = input.parse::<Visibility>()?;
        if visibility != Visibility::Inherited && !input.peek(Token![static]) {
            return Err(input.error("expected `static`"));
        }

        if input.peek(Token![static]) {
            // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "peek(Token![static]) just succeeded on the same stream, so parsing static cannot fail")]
            _ = input.parse::<Token![static]>()?;
            let mut s = input.parse::<LongFormSet>()?;
            s.visibility = visibility;
            s.is_static = true;
            Ok(Self::Long(s))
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

            let mut s = input.parse::<LongFormSet>()?;
            s.is_mutable = is_mutable;
            Ok(Self::Long(s))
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
        let s = syn::parse2::<Set>(quote!(pub static S: MySet<i32>, {})).unwrap();
        assert!(matches!(s, Set::Long(l) if matches!(l.visibility, Visibility::Public(_)) && l.is_static && !l.is_mutable));

        let s = syn::parse2::<Set>(quote!(let mut S: MySet<i32>, {})).unwrap();
        assert!(matches!(s, Set::Long(l) if l.visibility == Visibility::Inherited && !l.is_static && l.is_mutable));

        let s = syn::parse2::<Set>(quote!(let S: MySet<i32>, {})).unwrap();
        assert!(matches!(s, Set::Long(l) if l.visibility == Visibility::Inherited && !l.is_static && !l.is_mutable));
    }

    #[test]
    fn parse_errors() {
        assert!(syn::parse2::<Set>(quote!(pub(in 123) static S: MySet<i32>, {})).is_err());
        assert!(syn::parse2::<Set>(quote!(let 123)).is_err());
        assert!(syn::parse2::<Set>(quote!(not_braced)).is_err());
    }
}
