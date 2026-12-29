//! Hasher implementations for various situations.

pub use crate::hashers::bridge_hasher::BridgeHasher;
pub(crate) use crate::hashers::byte_slice_hash::hash_byte_slice;
pub use crate::hashers::bytes_hasher::BytesHasher;
pub use crate::hashers::case_insensitive_hasher::{CaseInsensitiveHasher, CaseInsensitiveState};
pub use crate::hashers::case_insensitive_keys::CaseInsensitiveKeys;
pub use crate::hashers::inline_byte_positions_hasher::InlineBytePositionsHasher;
pub use crate::hashers::inline_left_range_hasher::InlineLeftRangeHasher;
pub use crate::hashers::inline_right_range_hasher::InlineRightRangeHasher;
pub use crate::hashers::inline_scalar_magic_hasher::InlineScalarMagicHasher;
pub use crate::hashers::key_length_range::KeyLengthRange;
pub use crate::hashers::left_range_hasher::LeftRangeHasher;
pub use crate::hashers::length_hasher::LengthHasher;
pub use crate::hashers::remixed_hasher::RemixedHasher;
pub use crate::hashers::right_range_hasher::RightRangeHasher;
pub use crate::hashers::scalar_hasher::ScalarHasher;
pub(crate) use crate::hashers::scaled_scalar_hasher::ScaledScalarHasher;
pub use crate::hashers::spread_scalar_hasher::SpreadScalarHasher;
pub use crate::hashers::stable_state::{StableHasher, StableState};

mod bridge_hasher;
mod byte_slice_hash;
mod bytes_hasher;
mod case_insensitive_hasher;
mod case_insensitive_keys;
mod inline_byte_positions_hasher;
mod inline_left_range_hasher;
mod inline_right_range_hasher;
mod inline_scalar_magic_hasher;
mod key_length_range;
mod left_range_hasher;
mod length_hasher;
mod remixed_hasher;
mod right_range_hasher;
mod scalar_hasher;
mod scaled_scalar_hasher;
mod spread_scalar_hasher;
mod stable_state;
