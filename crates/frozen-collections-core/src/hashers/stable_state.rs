//! Implementation of a hash builder with the same results on all targets.
//!
//! This is an altered version of the fast variant of the `foldhash` crate, which computes different hash codes depending
//! on the target. The original comes with this notice:
//!
//! Copyright (c) 2024 Orson Peters
//!
//! This software is provided 'as-is', without any express or implied warranty. In no event will the authors be held
//! liable for any damages arising from the use of this software.
//!
//! Permission is granted to anyone to use this software for any purpose, including commercial applications, and to alter
//! it and redistribute it freely, subject to the following restrictions:
//!
//! 1. The origin of this software must not be misrepresented; you must not claim that you wrote the original software. If
//!    you use this software in a product, an acknowledgment in the product documentation would be appreciated but is not
//!    required.
//!
//! 2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the original
//!    software.
//!
//! 3. This notice may not be removed or altered from any source distribution.

#![expect(
    clippy::inline_always,
    reason = "The size of these functions goes down a lot once the type of the key is known"
)]

use core::hash::{BuildHasher, Hasher};

const DEFAULT_SEED: u64 = 0x082e_fa98_ec4e_6c89;

const SEEDS: [u64; 6] = [
    0xc0ac_29b7_c97c_50dd,
    0x3f84_d5b5_b547_0917,
    0x9216_d5d9_8979_fb1b,
    0xd131_0ba6_98df_b5ac,
    0x2ffd_72db_d01a_dfb7,
    0xb8e1_afed_6a26_7e96,
];

/// Builds hashers which produce the same hash codes no matter the target.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
///
/// The layout of generated hash tables is computed on the host, and then used on the target. This only works out if both
/// agree on the hash code of every key.
#[derive(Clone, Debug)]
pub struct StableState {
    seed: u64,
}

impl StableState {
    /// Creates a hash builder with the given seed.
    #[inline]
    #[must_use]
    pub const fn with_seed(seed: u64) -> Self {
        Self { seed: seed ^ DEFAULT_SEED }
    }
}

impl Default for StableState {
    #[inline]
    fn default() -> Self {
        Self::with_seed(0)
    }
}

impl BuildHasher for StableState {
    type Hasher = StableHasher;

    #[inline]
    fn build_hasher(&self) -> StableHasher {
        StableHasher {
            accumulator: self.seed,
            sponge: 0,
            sponge_len: 0,
        }
    }
}

/// The hasher which is built by [`StableState`].
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone, Debug)]
pub struct StableHasher {
    accumulator: u64,
    sponge: u128,
    sponge_len: u32,
}

impl StableHasher {
    #[inline(always)]
    fn write_num(&mut self, value: impl Into<u128>, num_bits: u32) {
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "the number of bits is always a multiple of 8")]
        if self.sponge_len + num_bits > 128 {
            self.accumulator = self.fold_sponge();
            self.sponge = value.into();
            self.sponge_len = num_bits;
        } else {
            self.sponge |= value.into() << self.sponge_len;
            self.sponge_len += num_bits;
        }
    }

    #[inline(always)]
    const fn fold_sponge(&self) -> u64 {
        fold_u128(self.sponge, self.accumulator)
    }
}

impl Hasher for StableHasher {
    #[inline(always)]
    #[expect(clippy::cast_possible_truncation, reason = "Only the lowest bits matter for rotations")]
    fn write(&mut self, bytes: &[u8]) {
        let accumulator = self.accumulator.rotate_right(bytes.len() as u32);
        self.accumulator = if bytes.len() <= 16 {
            hash_bytes_short(bytes, accumulator)
        } else {
            hash_bytes_long(bytes, accumulator)
        };
    }

    #[inline(always)]
    fn write_u8(&mut self, i: u8) {
        self.write_num(i, 8);
    }

    #[inline(always)]
    fn write_u16(&mut self, i: u16) {
        self.write_num(i, 16);
    }

    #[inline(always)]
    fn write_u32(&mut self, i: u32) {
        self.write_num(i, 32);
    }

    #[inline(always)]
    fn write_u64(&mut self, i: u64) {
        self.write_num(i, 64);
    }

    #[inline(always)]
    fn write_u128(&mut self, i: u128) {
        self.accumulator = fold_u128(i, self.accumulator);
    }

    #[inline(always)]
    fn write_usize(&mut self, i: usize) {
        // always hashes as many bits, no matter the size of pointers
        self.write_u64(i as u64);
    }

    #[inline(always)]
    fn write_isize(&mut self, i: isize) {
        // extends the sign, since that's what makes a negative number the same everywhere
        self.write_i64(i as i64);
    }

    #[inline(always)]
    fn finish(&self) -> u64 {
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "the number of bits is always a multiple of 8")]
        if self.sponge_len > 0 {
            self.fold_sponge()
        } else {
            self.accumulator
        }
    }
}

#[inline(always)]
#[expect(clippy::cast_possible_truncation, reason = "Splitting the value in two")]
const fn fold_u128(value: u128, accumulator: u64) -> u64 {
    folded_multiply(value as u64 ^ accumulator, (value >> 64) as u64 ^ SEEDS[0])
}

/// Multiplies two numbers, and combines both halves of the result.
#[inline(always)]
#[expect(clippy::cast_possible_truncation, reason = "Splitting the product in two")]
const fn folded_multiply(x: u64, y: u64) -> u64 {
    let full = (x as u128).wrapping_mul(y as u128);
    full as u64 ^ (full >> 64) as u64
}

/// Hashes up to 16 bytes.
#[inline(always)]
fn hash_bytes_short(bytes: &[u8], accumulator: u64) -> u64 {
    let len = bytes.len();
    let (first, second) = if len >= 8 {
        (
            u64::from_le_bytes(bytes[..8].try_into().expect("there are 8 bytes")),
            u64::from_le_bytes(bytes[len - 8..].try_into().expect("there are 8 bytes")),
        )
    } else if len >= 4 {
        (
            u64::from(u32::from_le_bytes(bytes[..4].try_into().expect("there are 4 bytes"))),
            u64::from(u32::from_le_bytes(bytes[len - 4..].try_into().expect("there are 4 bytes"))),
        )
    } else if len > 0 {
        (u64::from(bytes[0]), u64::from(u16::from_le_bytes([bytes[len / 2], bytes[len - 1]])))
    } else {
        (0, 0)
    };

    folded_multiply(accumulator ^ first, SEEDS[1] ^ second)
}

/// Hashes more than 16 bytes.
#[cold]
#[inline(never)]
fn hash_bytes_long(mut bytes: &[u8], accumulator: u64) -> u64 {
    let mut s = [accumulator; 6];
    for (s, seed) in s[1..].iter_mut().zip(&SEEDS[1..]) {
        *s = s.wrapping_add(*seed);
    }

    if bytes.len() > 128 {
        if bytes.len() > 256 {
            while bytes.len() > 256 {
                for (i, s) in s.iter_mut().enumerate() {
                    *s = mix(*s, bytes, i * 8, 48 + i * 8);
                }
                // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "never ends without making progress")]
                // #[gamma::skip(literal.int_to_zero, tag = "timeout", reason = "never ends without making progress")]
                bytes = &bytes[96..];
            }
            s[0] ^= s[4];
            s[1] ^= s[5];
        }

        while bytes.len() > 128 {
            // #[gamma::skip(range.exclusive_to_inclusive, tag = "equivalent", reason = "the fifth state is not used from here on")]
            // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "the fifth state is not used from here on")]
            for (i, s) in s[..4].iter_mut().enumerate() {
                *s = mix(*s, bytes, i * 8, 32 + i * 8);
            }
            // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "never ends without making progress")]
            // #[gamma::skip(literal.int_to_zero, tag = "timeout", reason = "never ends without making progress")]
            bytes = &bytes[64..];
        }
        s[0] ^= s[2];
        s[1] ^= s[3];
    }

    // What's left is hashed from both ends, 16 bytes at a time, until they meet.
    let [mut s0, mut s1, ..] = s;
    let len = bytes.len();
    for start in [0, 16, 32, 48] {
        if len < start * 2 {
            // #[gamma::skip(loop.break_to_continue, tag = "equivalent", reason = "the remaining iterations would be skipped as well")]
            break;
        }

        s0 = mix(s0, bytes, start, len - start - 16);
        s1 = mix(s1, bytes, start + 8, len - start - 8);
    }

    s0 ^ s1
}

/// Combines the state with the 8 bytes at each of the two offsets, which must both be within bounds.
#[inline(always)]
fn mix(state: u64, bytes: &[u8], first: usize, second: usize) -> u64 {
    #[expect(unsafe_code, reason = "Bounds checks slow this down measurably")]
    let load = |offset: usize| {
        debug_assert!(offset + 8 <= bytes.len(), "offset is out of bounds");

        // SAFETY: The caller guarantees that there are 8 bytes at this offset.
        let ptr = unsafe { bytes.as_ptr().add(offset) };

        // SAFETY: As above, and any alignment is fine.
        u64::from_le_bytes(unsafe { ptr.cast::<[u8; 8]>().read() })
    };

    folded_multiply(load(first) ^ state, load(second) ^ SEEDS[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_sized_numbers_hash_like_64_bits() {
        let state = StableState::default();
        assert_eq!(state.hash_one(7_usize), state.hash_one(7_u64));
        assert_eq!(state.hash_one(-7_isize), state.hash_one(-7_i64));
    }
}
