use crate::traits::Hasher;

/// A hasher that also knows how to compare a lookup key with a key stored in a collection.
///
/// Hashers are chosen based on the nature of the keys in a collection, so they are in a good position to
/// provide a comparison that's well suited to those keys.
#[doc(hidden)]
pub trait KeyEq<Q, K>: Hasher<Q>
where
    Q: ?Sized,
{
    /// Returns whether the lookup key is equivalent to the stored key.
    fn key_eq(&self, lookup: &Q, stored: &K) -> bool;

    /// Returns whether two lookup keys count as the same, whether or not there is such a stored key.
    #[inline]
    fn same_lookups(&self, a: &Q, b: &Q) -> bool
    where
        Q: Eq,
    {
        a == b
    }
}

/// Implements [`KeyEq`] in terms of [`Equivalent`](equivalent::Equivalent), for hashers without a specialized comparison.
macro_rules! impl_key_eq_using_equivalent {
    ([$($generics:tt)*] $hasher:ty) => {
        impl<Q, K, $($generics)*> $crate::traits::KeyEq<Q, K> for $hasher
        where
            Q: ?Sized + ::equivalent::Equivalent<K>,
            Self: $crate::traits::Hasher<Q>,
        {
            #[inline]
            fn key_eq(&self, lookup: &Q, stored: &K) -> bool {
                lookup.equivalent(stored)
            }
        }
    };
}

pub(crate) use impl_key_eq_using_equivalent;
