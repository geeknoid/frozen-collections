//! Implementation of the key length range hasher adapter.

use crate::traits::{Hasher, KeyEq, StrBytesHasher};
use crate::utils::{are_same_string_type, ranged_eq};
use core::borrow::Borrow;
use equivalent::Equivalent;

/// Wraps a string hasher to record that all the keys in a collection have a length within `MIN..=MAX` bytes.
///
/// This makes it possible to select how keys are compared at compile time.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Copy, Debug, Default)]
pub struct KeyLengthRange<const MIN: usize, const MAX: usize, H> {
    hasher: H,
}

impl<const MIN: usize, const MAX: usize, H> KeyLengthRange<MIN, MAX, H> {
    /// Creates a new instance which uses the given hasher to hash keys.
    #[must_use]
    pub const fn new(hasher: H) -> Self {
        Self { hasher }
    }
}

impl<T, const MIN: usize, const MAX: usize, H> Hasher<T> for KeyLengthRange<MIN, MAX, H>
where
    T: ?Sized,
    H: Hasher<T>,
{
    #[inline]
    fn hash_one(&self, value: &T) -> u64 {
        self.hasher.hash_one(value)
    }
}

impl<const MIN: usize, const MAX: usize, H> StrBytesHasher for KeyLengthRange<MIN, MAX, H>
where
    H: StrBytesHasher,
{
    #[inline]
    fn bytes_eq(&self, lookup: &[u8], stored: &[u8]) -> bool {
        ranged_eq::<MIN, MAX>(lookup, stored)
    }
}

// With `Borrow`, strings are always equivalent to stored keys which have the same bytes. Without it, stored keys could decide
// for themselves how they compare with strings.
impl<K, const MIN: usize, const MAX: usize, H> KeyEq<str, K> for KeyLengthRange<MIN, MAX, H>
where
    K: Borrow<str>,
    H: Hasher<str>,
{
    #[inline]
    fn key_eq(&self, lookup: &str, stored: &K) -> bool {
        ranged_eq::<MIN, MAX>(lookup.as_bytes(), stored.borrow().as_bytes())
    }
}

// Any type can be used for lookups, so we need to respect how it chooses to compare itself with the stored keys, unless we know
// that it only compares text.
impl<Q, K, const MIN: usize, const MAX: usize, H> KeyEq<Q, K> for KeyLengthRange<MIN, MAX, H>
where
    Q: AsRef<str> + Equivalent<K>,
    K: Borrow<str>,
    H: Hasher<Q>,
{
    #[inline]
    fn key_eq(&self, lookup: &Q, stored: &K) -> bool {
        // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "Both comparisons give the same result for these types, one is just faster")]
        if are_same_string_type::<Q, K>() {
            ranged_eq::<MIN, MAX>(lookup.as_ref().as_bytes(), stored.borrow().as_bytes())
        } else {
            lookup.equivalent(stored)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::LengthHasher;

    #[cfg(not(feature = "std"))]
    use alloc::string::String;

    #[test]
    fn hashes_like_the_wrapped_hasher() {
        let hasher = KeyLengthRange::<4, 8, _>::new(LengthHasher);
        assert_eq!(hasher.hash_one("hello"), 5);
        assert_eq!(hasher.hash_one(b"hello".as_slice()), 5);
    }

    #[test]
    fn compares_every_kind_of_key() {
        let hasher = KeyLengthRange::<4, 8, _>::new(LengthHasher);
        for (lookup, expected) in [("hello", true), ("hellO", false), ("Hello", false), ("hello!", false), ("", false)] {
            assert_eq!(hasher.key_eq(lookup, &"hello"), expected, "{lookup}");
            assert_eq!(hasher.key_eq(&lookup, &"hello"), expected, "{lookup}");
            assert_eq!(hasher.key_eq(&String::from(lookup), &String::from("hello")), expected, "{lookup}");
            assert_eq!(hasher.bytes_eq(lookup.as_bytes(), b"hello"), expected, "{lookup}");
        }
    }

    #[test]
    fn respects_custom_equivalence() {
        /// Looks like a string, but is only equivalent to the stored key when `matches` is set.
        struct Query {
            text: &'static str,
            matches: bool,
        }

        impl AsRef<str> for Query {
            fn as_ref(&self) -> &str {
                self.text
            }
        }

        impl Equivalent<&str> for Query {
            fn equivalent(&self, _key: &&str) -> bool {
                self.matches
            }
        }

        let hasher = KeyLengthRange::<4, 8, _>::new(LengthHasher);
        for matches in [false, true] {
            let query = Query { text: "hello", matches };
            assert_eq!(hasher.hash_one(&query), 5);
            assert_eq!(hasher.key_eq(&query, &"hello"), matches);
        }
    }
}
