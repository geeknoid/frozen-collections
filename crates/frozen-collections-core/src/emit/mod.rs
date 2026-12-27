//! Implementation logic for build script emitter features.

pub use collection_emitter::CollectionEmitter;
pub use collection_entry::CollectionEntry;
#[cfg(feature = "macros")]
pub(crate) use collection_entry::NonLiteralKey;

mod collection_emitter;
mod collection_entry;
mod generator;
mod string_hash_plan;
