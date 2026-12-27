//! Implementation of hash table slot.

#[cfg(any(feature = "emit", feature = "macros"))]
use crate::traits::LargeCollection;
use crate::traits::{CollectionMagnitude, cm_to_usize};

/// An individual slot in a hash table.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
///
/// A slot contains the range of indices in the table's entry vector
/// that contain entries that hash to this slot.
#[derive(Clone, Debug)]
pub struct HashTableSlot<CM> {
    pub(crate) min_index: CM,
    pub(crate) max_index: CM,
}

impl<CM> HashTableSlot<CM>
where
    CM: CollectionMagnitude,
{
    /// Creates a new hash table slot with the specified minimum and maximum indices.
    pub const fn new(min_index: CM, max_index: CM) -> Self {
        debug_assert!(cm_to_usize(min_index) <= cm_to_usize(max_index));
        Self { min_index, max_index }
    }

    /// Returns whether the hash slot is completely empty.
    #[cfg(any(feature = "emit", feature = "macros"))]
    pub(crate) fn is_empty(&self) -> bool {
        self.max_index == self.min_index
    }
}

#[cfg(any(feature = "macros", feature = "emit"))]
impl quote::ToTokens for HashTableSlot<LargeCollection> {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        let min_index = proc_macro2::Literal::u32_unsuffixed(self.min_index);
        let max_index = proc_macro2::Literal::u32_unsuffixed(self.max_index);

        tokens.extend(quote::quote!(::frozen_collections::hash_tables::HashTableSlot::new(#min_index, #max_index)));
    }
}

#[cfg(all(test, any(feature = "emit", feature = "macros")))]
mod tests {
    use super::*;
    #[cfg(not(feature = "std"))]
    use alloc::string::ToString;

    #[test]
    fn test_is_empty() {
        let slot: HashTableSlot<u8> = HashTableSlot::new(0, 0);
        assert!(slot.is_empty());

        let slot: HashTableSlot<u8> = HashTableSlot::new(0, 1);
        assert!(!slot.is_empty());

        let slot: HashTableSlot<u8> = HashTableSlot::new(5, 5);
        assert!(slot.is_empty());

        let slot: HashTableSlot<u8> = HashTableSlot::new(3, 7);
        assert!(!slot.is_empty());
    }

    #[test]
    fn test_to_tokens() {
        let slot: HashTableSlot<LargeCollection> = HashTableSlot::new(1, 3);
        let tokens = quote::ToTokens::to_token_stream(&slot).to_string();
        assert_eq!(tokens, ":: frozen_collections :: hash_tables :: HashTableSlot :: new (1 , 3)");
    }
}
