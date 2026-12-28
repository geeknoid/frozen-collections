//! Foundational hash table design.

pub(crate) use crate::hash_tables::displacements::Displacements;
pub(crate) use crate::hash_tables::hash_table::HashTable;
pub use crate::hash_tables::hash_table_slot::HashTableSlot;
pub use crate::hash_tables::inline_hash_table::InlineHashTable;
pub use crate::hash_tables::inline_hash_table_no_collisions::InlineHashTableNoCollisions;
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) use crate::hash_tables::inline_layout::{InlineLayout, MAX_INLINE_LAYOUT_KEYS, find_inline_layout};
pub use crate::hash_tables::inline_perfect_hash_table::InlinePerfectHashTable;
pub(crate) use crate::hash_tables::perfect_hash_table::{PerfectHashTable, reorder};
pub(crate) use crate::hash_tables::string_index::{Compact, PackedIndex, StringIndex};

mod decl_macros;
mod displacements;
mod filtered_slot;
mod hash_table;
mod hash_table_slot;
mod inline_hash_table;
mod inline_hash_table_no_collisions;
#[cfg(any(feature = "emit", feature = "macros"))]
mod inline_layout;
mod inline_perfect_hash_table;
mod perfect_hash_table;
#[cfg(any(feature = "emit", feature = "macros"))]
mod pilots;
mod string_index;
