use crate::hashers::StableState;
use crate::utils::lowercase;
use core::hash::{BuildHasher, Hasher};

/// Passes everything on to another hasher after converting ASCII letters to lowercase.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct CaseInsensitiveHasher<H> {
    hasher: H,
}

impl<H> CaseInsensitiveHasher<H> {
    pub(crate) const fn new(hasher: H) -> Self {
        Self { hasher }
    }
}

/// Integers are parts of strings which are hashed several bytes at a time.
#[expect(clippy::cast_possible_truncation, reason = "The remaining bits are always 0")]
impl<H> Hasher for CaseInsensitiveHasher<H>
where
    H: Hasher,
{
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        const LEN: usize = 64;

        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "This gets overwritten before it's read")]
        let mut buffer = [0; LEN];
        for chunk in bytes.chunks(LEN) {
            let buffer = &mut buffer[..chunk.len()];
            buffer.copy_from_slice(chunk);
            buffer.make_ascii_lowercase();
            self.hasher.write(buffer);
        }
    }

    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.hasher.write_u8(i.to_ascii_lowercase());
    }

    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.hasher.write_u16(lowercase(u64::from(i)) as u16);
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.hasher.write_u32(lowercase(u64::from(i)) as u32);
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.hasher.write_u64(lowercase(i));
    }

    /// This is the length of a string.
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.hasher.write_usize(i);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.hasher.finish()
    }
}

/// Like [`StableState`], for strings whose case doesn't matter.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct CaseInsensitiveState {
    state: StableState,
}

impl CaseInsensitiveState {
    /// Creates a hash builder with the given seed.
    #[inline]
    #[must_use]
    pub const fn with_seed(seed: u64) -> Self {
        Self {
            state: StableState::with_seed(seed),
        }
    }
}

impl BuildHasher for CaseInsensitiveState {
    type Hasher = CaseInsensitiveHasher<<StableState as BuildHasher>::Hasher>;

    #[inline]
    fn build_hasher(&self) -> Self::Hasher {
        CaseInsensitiveHasher::new(self.state.build_hasher())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashers::hash_byte_slice;

    #[cfg(not(feature = "std"))]
    use alloc::vec::Vec;

    #[test]
    fn hashes_strings_like_lowercase_ones() {
        let exact = StableState::with_seed(5);
        let insensitive = CaseInsensitiveState::with_seed(5);
        for len in 1..=64 {
            let key: Vec<u8> = (0..len).map(|i| b"aZ@[`{K9\xC9"[i % 9]).collect();
            let expected = hash_byte_slice(&exact, &key.to_ascii_lowercase());
            assert_eq!(hash_byte_slice(&insensitive, &key), expected, "{len}");
            assert_eq!(hash_byte_slice(&insensitive, &key.to_ascii_uppercase()), expected, "{len}");
            assert_ne!(hash_byte_slice(&exact, &key.to_ascii_uppercase()), expected, "{len}");
        }
    }

    #[test]
    fn hashes_all_of_long_strings() {
        let state = CaseInsensitiveState::with_seed(5);
        for len in [65, 127, 128, 129, 200] {
            let key = b"k".repeat(len);
            let expected = hash_byte_slice(&state, &key);
            assert_eq!(hash_byte_slice(&state, &key.to_ascii_uppercase()), expected);
            for i in (0..len).step_by(if cfg!(miri) { 20 } else { 1 }) {
                let mut other = key.clone();
                other[i] = b'x';
                assert_ne!(hash_byte_slice(&state, &other), expected, "{len} {i}");
            }
        }
    }

    #[test]
    fn lengths_have_no_case() {
        let hash = |len: usize| {
            let mut hasher = CaseInsensitiveState::with_seed(5).build_hasher();
            hasher.write_usize(len);
            hasher.finish()
        };
        assert_ne!(hash(usize::from(b'a')), hash(usize::from(b'A')));
    }
}
