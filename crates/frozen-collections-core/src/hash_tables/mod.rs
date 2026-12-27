//! Foundational hash table design.

pub(crate) use crate::hash_tables::hash_table::HashTable;
pub use crate::hash_tables::hash_table_slot::HashTableSlot;
pub use crate::hash_tables::inline_hash_table::InlineHashTable;
pub use crate::hash_tables::inline_hash_table_no_collisions::InlineHashTableNoCollisions;
pub use crate::hash_tables::inline_perfect_hash_table::InlinePerfectHashTable;
pub(crate) use crate::hash_tables::perfect_hash_table::PerfectHashTable;
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) use crate::hash_tables::perfect_hash_table::{InlineLayout, MAX_INLINE_LAYOUT_KEYS, find_inline_layout};

mod decl_macros;
mod filtered_slot;
mod hash_table;
mod hash_table_slot;
mod inline_hash_table;
mod inline_hash_table_no_collisions;
mod inline_perfect_hash_table;
mod perfect_hash_table;
