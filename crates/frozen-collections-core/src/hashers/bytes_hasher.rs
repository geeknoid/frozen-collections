use crate::DefaultBuildHasher;
use crate::hashers::hash_byte_slice;
use crate::traits::{Hasher, StrBytesHasher, impl_key_eq_using_equivalent};
use core::hash::BuildHasher;

/// Hashes byte slices and string types consistently by their underlying bytes.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct BytesHasher<BH = DefaultBuildHasher> {
    bh: BH,
}

impl<BH> BytesHasher<BH> {
    /// Creates a new `BytesHasher` with the given `BuildHasher`.
    #[must_use]
    pub const fn new(bh: BH) -> Self {
        Self { bh }
    }
}

impl<BH: BuildHasher> BytesHasher<BH> {
    #[inline]
    pub(crate) fn hash_with<C: crate::utils::LetterCase>(&self, key: &[u8]) -> u64 {
        C::hash(&self.bh, key)
    }
}

impl<BH> Hasher<[u8]> for BytesHasher<BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &[u8]) -> u64 {
        hash_byte_slice(&self.bh, value)
    }
}

impl<BH> Hasher<str> for BytesHasher<BH>
where
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &str) -> u64 {
        self.hash_one(value.as_bytes())
    }
}

impl<AR, BH> Hasher<AR> for BytesHasher<BH>
where
    AR: AsRef<str>,
    BH: BuildHasher,
{
    #[inline]
    fn hash_one(&self, value: &AR) -> u64 {
        self.hash_one(value.as_ref().as_bytes())
    }
}

impl<BH> Default for BytesHasher<BH>
where
    BH: Default,
{
    fn default() -> Self {
        Self::new(BH::default())
    }
}

impl<BH> StrBytesHasher for BytesHasher<BH> where BH: BuildHasher {}

impl_key_eq_using_equivalent!([BH] BytesHasher<BH>);
