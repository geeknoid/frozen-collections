#![expect(missing_docs, reason = "Tests")]

use frozen_collections::*;
use frozen_collections_core::macros::derive_scalar_macro;
use quote::quote;

#[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone)]
enum Color {
    Red,
    Green,
    Blue,
}

#[test]
fn test_derive_scalar() {
    _ = derive_scalar_macro(quote!(
        enum Color {
            Red,
            Green,
            Blue,
        }
    ))
    .unwrap();

    assert_eq!(Color::index(&Color::Red), 0);
    assert_eq!(Color::index(&Color::Green), 1);
    assert_eq!(Color::index(&Color::Blue), 2);

    // Indices come from declaration order, so they're the same on all targets.
    const { assert!(!Color::TARGET_DEPENDENT_INDEX) };
}
