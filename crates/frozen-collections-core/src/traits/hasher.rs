//! Implementation of hasher.

/// Hashes values of a specific type.
///
/// This provides a hashing mechanism which is orthogonal to the normal
/// [`Hash`] trait. This allows for the creation of hashers that are
/// specialized for specific types and can be used in contexts where the
/// standard `Hash` trait is not desirable.
pub trait Hasher<T>
where
    T: ?Sized,
{
    /// Produce a hash value for the given value.
    fn hash_one(&self, value: &T) -> u64;
}

/// Marker for hashers which hash a string and its raw UTF-8 bytes to the same value.
///
/// Raw byte-slice lookups on string collections hash the query as `[u8]` while the stored keys
/// were hashed as strings. Implementing `Hasher<[u8]>` alone doesn't guarantee that the two agree:
/// [`BridgeHasher`](crate::hashers::BridgeHasher) defers to [`Hash`], which encodes `str` and `[u8]`
/// differently. This trait makes that guarantee explicit.
///
/// Implementations must ensure that for any `s: AsRef<str>` the hasher supports, hashing `s` produces
/// the same value as hashing `s.as_ref().as_bytes()`.
///
/// ```
/// use frozen_collections_core::hashers::BytesHasher;
/// use frozen_collections_core::maps::HashMap;
/// use frozen_collections_core::traits::SmallCollection;
///
/// let map = HashMap::<_, _, SmallCollection, _>::with_hasher(vec![("a", 1)], <BytesHasher>::default()).unwrap();
/// assert_eq!(map.get_bytes(b"a"), Some(&1));
/// ```
///
/// ```compile_fail,E0277
/// use frozen_collections_core::hashers::BridgeHasher;
/// use frozen_collections_core::maps::HashMap;
/// use frozen_collections_core::traits::SmallCollection;
///
/// let map = HashMap::<_, _, SmallCollection, _>::with_hasher(vec![("a", 1)], <BridgeHasher>::default()).unwrap();
/// assert_eq!(map.get_bytes(b"a"), Some(&1));
/// ```
pub trait StrBytesHasher: Hasher<[u8]> {
    /// Returns whether the bytes of a lookup key match the bytes of a key stored in a collection.
    #[inline]
    fn bytes_eq(&self, lookup: &[u8], stored: &[u8]) -> bool {
        lookup == stored
    }
}
