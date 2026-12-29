use crate::traits::{Hasher, KeyEq, StrBytesHasher};
use crate::utils::ranged_eq_ignore_ascii_case;

/// Wraps a hasher whose hash codes don't depend on the case of ASCII letters, to compare keys the same way.
///
/// It also records that all the keys in a collection have a length within `MIN..=MAX` bytes.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Copy, Debug, Default)]
pub struct CaseInsensitiveKeys<const MIN: usize, const MAX: usize, H> {
    hasher: H,
}

impl<const MIN: usize, const MAX: usize, H> CaseInsensitiveKeys<MIN, MAX, H> {
    /// Creates a new instance which uses the given hasher to hash keys.
    #[must_use]
    pub const fn new(hasher: H) -> Self {
        Self { hasher }
    }
}

impl<T, const MIN: usize, const MAX: usize, H> Hasher<T> for CaseInsensitiveKeys<MIN, MAX, H>
where
    T: ?Sized,
    H: Hasher<T>,
{
    #[inline]
    fn hash_one(&self, value: &T) -> u64 {
        self.hasher.hash_one(value)
    }
}

impl<const MIN: usize, const MAX: usize, H> StrBytesHasher for CaseInsensitiveKeys<MIN, MAX, H>
where
    H: StrBytesHasher,
{
    #[inline]
    fn bytes_eq(&self, lookup: &[u8], stored: &[u8]) -> bool {
        ranged_eq_ignore_ascii_case::<MIN, MAX>(lookup, stored)
    }
}

impl<K, const MIN: usize, const MAX: usize, H> KeyEq<str, K> for CaseInsensitiveKeys<MIN, MAX, H>
where
    K: AsRef<str>,
    H: Hasher<str>,
{
    #[inline]
    fn key_eq(&self, lookup: &str, stored: &K) -> bool {
        ranged_eq_ignore_ascii_case::<MIN, MAX>(lookup.as_bytes(), stored.as_ref().as_bytes())
    }

    fn same_lookups(&self, a: &str, b: &str) -> bool {
        a.eq_ignore_ascii_case(b)
    }
}

impl<Q, K, const MIN: usize, const MAX: usize, H> KeyEq<Q, K> for CaseInsensitiveKeys<MIN, MAX, H>
where
    Q: AsRef<str>,
    K: AsRef<str>,
    H: Hasher<Q>,
{
    #[inline]
    fn key_eq(&self, lookup: &Q, stored: &K) -> bool {
        ranged_eq_ignore_ascii_case::<MIN, MAX>(lookup.as_ref().as_bytes(), stored.as_ref().as_bytes())
    }

    fn same_lookups(&self, a: &Q, b: &Q) -> bool
    where
        Q: Eq,
    {
        a.as_ref().eq_ignore_ascii_case(b.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::{BytesHasher, CaseInsensitiveState};

    #[test]
    fn compares_and_hashes_without_case() {
        let hasher = CaseInsensitiveKeys::<1, 20, _>::new(BytesHasher::new(CaseInsensitiveState::with_seed(1)));
        let stored = "Content-Type";
        for (lookup, expected) in [
            ("content-type", true),
            ("CONTENT-TYPE", true),
            ("Content-Typ", false),
            ("Content-Typo", false),
            ("Content\rType", false),
        ] {
            assert_eq!(hasher.key_eq(lookup, &stored), expected, "{lookup}");
            assert_eq!(hasher.key_eq(&lookup, &stored), expected, "{lookup}");
            assert_eq!(KeyEq::<str, &str>::same_lookups(&hasher, lookup, stored), expected, "{lookup}");
            assert_eq!(KeyEq::<&str, &str>::same_lookups(&hasher, &lookup, &stored), expected, "{lookup}");
            assert_eq!(hasher.bytes_eq(lookup.as_bytes(), stored.as_bytes()), expected, "{lookup}");
            assert_eq!(hasher.hash_one(lookup) == hasher.hash_one(stored), expected, "{lookup}");
            assert_eq!(hasher.hash_one(lookup), hasher.hash_one(&lookup), "{lookup}");
            assert_eq!(hasher.hash_one(lookup), hasher.hash_one(lookup.as_bytes()), "{lookup}");
        }
    }
}
