//! Fixed-width byte-slice hashing helper for range hashers.

use core::hash::BuildHasher;

/// Hashes a byte subslice using a fixed-width integer load when its length is 1, 2, 4, or 8 bytes.
#[inline]
pub(crate) fn hash_byte_slice<BH: BuildHasher>(bh: &BH, sub: &[u8]) -> u64 {
    match *sub {
        [b0] => bh.hash_one(b0),
        [b0, b1] => bh.hash_one(u16::from_ne_bytes([b0, b1])),
        [b0, b1, b2, b3] => bh.hash_one(u32::from_ne_bytes([b0, b1, b2, b3])),
        [b0, b1, b2, b3, b4, b5, b6, b7] => bh.hash_one(u64::from_ne_bytes([b0, b1, b2, b3, b4, b5, b6, b7])),
        _ => bh.hash_one(sub),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use foldhash::fast::FixedState;

    #[test]
    fn hashes_fixed_widths_and_fallback() {
        let bh = FixedState::default();
        assert_eq!(hash_byte_slice(&bh, b"a"), bh.hash_one(b'a'));
        assert_eq!(hash_byte_slice(&bh, b"ab"), bh.hash_one(u16::from_ne_bytes(*b"ab")));
        assert_eq!(hash_byte_slice(&bh, b"abc"), bh.hash_one(&b"abc"[..]));
        assert_eq!(hash_byte_slice(&bh, b"abcd"), bh.hash_one(u32::from_ne_bytes(*b"abcd")));
        assert_eq!(hash_byte_slice(&bh, b"abcdefgh"), bh.hash_one(u64::from_ne_bytes(*b"abcdefgh")));
    }
}
