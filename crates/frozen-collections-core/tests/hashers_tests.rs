//! Tests for hashers.

mod bytes_hasher {
    use foldhash::fast::FixedState;
    use frozen_collections_core::hashers::BytesHasher;
    use frozen_collections_core::traits::Hasher;

    #[test]
    fn hashes_str_and_bytes_identically() {
        let hasher = BytesHasher::new(FixedState::default());
        assert_eq!(hasher.hash_one("hello"), hasher.hash_one(b"hello".as_slice()));
        assert_eq!(hasher.hash_one(&"hello"), hasher.hash_one(b"hello".as_slice()));
        assert_eq!(hasher.hash_one(&String::from("hello")), hasher.hash_one(b"hello".as_slice()));
        assert_eq!(hasher.hash_one("abcd"), hasher.hash_one(b"abcd".as_slice()));
    }

    #[test]
    fn default_creates_instance() {
        let hasher: BytesHasher = BytesHasher::default();
        assert_eq!(hasher.hash_one("test"), hasher.hash_one(b"test".as_slice()));
    }
}

mod inline_byte_positions_hasher {
    use frozen_collections_core::hashers::InlineBytePositionsHasher;
    use frozen_collections_core::traits::Hasher;

    #[test]
    fn hashes_str_and_bytes_identically_including_short_keys() {
        const MUL: u64 = 0x9E37_79B9_7F4A_7C15;
        let hasher = InlineBytePositionsHasher::<0, 5, 10, 15, 4, MUL>;

        assert_eq!(hasher.hash_one("x"), hasher.hash_one(b"x".as_slice()));
        assert_eq!(hasher.hash_one(&"x"), hasher.hash_one(b"x".as_slice()));
        assert_eq!(
            hasher.hash_one(&String::from("0123456789abcdef")),
            hasher.hash_one(b"0123456789abcdef".as_slice())
        );
        assert_ne!(hasher.hash_one("x"), hasher.hash_one("x\0\0\0\0\0"));

        let h1 = InlineBytePositionsHasher::<0, 0, 0, 0, 1, MUL>;
        let h2 = InlineBytePositionsHasher::<0, 2, 0, 0, 2, MUL>;
        let h3 = InlineBytePositionsHasher::<0, 2, 4, 0, 3, MUL>;
        assert_eq!(h1.hash_one("abcdef"), h1.hash_one(b"abcdef".as_slice()));
        assert_eq!(h2.hash_one("abcdef"), h2.hash_one(b"abcdef".as_slice()));
        assert_eq!(h3.hash_one("abcdef"), h3.hash_one(b"abcdef".as_slice()));
    }

    #[test]
    fn exact_hash_formula_for_counts_one_through_four() {
        const MUL: u64 = 0x9E37_79B9_7F4A_7C15;
        let expected = |len: usize, bytes: &[u8]| -> u64 {
            let mut packed = (len as u64) << 32;
            for (i, &b) in bytes.iter().enumerate() {
                packed |= u64::from(b) << (i * 8);
            }
            let h = packed.wrapping_mul(MUL);
            h ^ (h >> 32)
        };

        let key = b"\x11\x00\x22\x00\x33\x00\x44";
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 1, MUL>.hash_one(key.as_slice()),
            expected(key.len(), &[0x11])
        );
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 2, MUL>.hash_one(key.as_slice()),
            expected(key.len(), &[0x11, 0x22])
        );
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 3, MUL>.hash_one(key.as_slice()),
            expected(key.len(), &[0x11, 0x22, 0x33])
        );
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 4, MUL>.hash_one(key.as_slice()),
            expected(key.len(), &[0x11, 0x22, 0x33, 0x44])
        );

        let short = b"\x11\x00\x22";
        assert_eq!(
            InlineBytePositionsHasher::<0, 2, 4, 6, 4, MUL>.hash_one(short.as_slice()),
            expected(short.len(), &[0x11, 0x22, 0x22, 0x22])
        );
    }
}

mod inline_scalar_magic_hasher {
    use frozen_collections_core::hashers::InlineScalarMagicHasher;
    use frozen_collections_core::traits::Hasher;

    #[test]
    fn hashes_with_multiplier_and_shift() {
        const MUL: u64 = 0x9E37_79B9_7F4A_7C15;
        const SHIFT: u32 = 60;
        let hasher = InlineScalarMagicHasher::<MUL, SHIFT>;
        let val = 42usize;
        assert_eq!(hasher.hash_one(&val), (42u64.wrapping_mul(MUL)) >> SHIFT);
    }
}

mod key_length_range {
    use frozen_collections_core::hashers::{KeyLengthRange, LengthHasher};
    use frozen_collections_core::traits::Hasher;

    #[test]
    fn hashes_like_the_wrapped_hasher() {
        let hasher = KeyLengthRange::<4, 8, _>::new(LengthHasher);
        assert_eq!(hasher.hash_one("hello"), 5);
        assert_eq!(hasher.hash_one(b"hello".as_slice()), 5);
    }
}

mod length_hasher {
    use frozen_collections_core::hashers::LengthHasher;
    use frozen_collections_core::traits::Hasher;

    #[test]
    fn hash_string_returns_length() {
        let hasher = LengthHasher {};
        let value = String::from("hello");
        assert_eq!(hasher.hash_one(&value), 5);
    }

    #[test]
    fn hash_str_returns_length() {
        let hasher = LengthHasher {};
        let value = "world";
        assert_eq!(hasher.hash_one(value), 5);
    }

    #[test]
    fn hash_slice_returns_length() {
        let hasher = LengthHasher {};
        let binding = vec![1_u8, 2, 3, 4];
        let value = binding.as_slice();
        assert_eq!(hasher.hash_one(value), 4);
    }

    #[test]
    fn default_creates_instance() {
        #[expect(clippy::default_constructed_unit_structs, reason = "Testing Default trait")]
        let hasher = LengthHasher::default();

        assert_eq!(hasher.hash_one(&"default"), 7);
    }
}

#[cfg(target_pointer_width = "64")]
mod scalar_hasher {
    use frozen_collections_core::hashers::ScalarHasher;
    use frozen_collections_core::traits::Hasher;

    #[test]
    fn test_scalar_hasher_hash_one() {
        let hasher = ScalarHasher;

        assert_eq!(hasher.hash_one(&42u64), 42u64);
        assert_eq!(hasher.hash_one(&0u64), 0u64);
    }
}

#[cfg(target_pointer_width = "64")]
mod spread_scalar_hasher {
    use frozen_collections_core::hashers::SpreadScalarHasher;
    use frozen_collections_core::traits::Hasher;

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn spreads_evenly_spaced_values() {
        // powers of two, and other steps which cause trouble for simpler functions
        let steps = (0..56)
            .map(|shift| 1_u64 << shift)
            .chain([10, 48, 1000, 7303, 1_000_000_000, 6_669_481_100]);
        for step in steps {
            // random hash codes would use about 226 slots
            let hasher = SpreadScalarHasher::default();
            let slots: std::collections::HashSet<u64> = (0..256).map(|x| hasher.hash_one(&(x * step)) % 1024).collect();
            assert!(slots.len() > 200, "step={step}, {} slots", slots.len());
        }
    }

    /// Otherwise, anyone could come up with keys that end up in the same slot.
    #[test]
    fn hash_codes_are_not_predictable() {
        let hash_codes: std::collections::HashSet<[u64; 4]> = (0..16)
            .map(|_| {
                let hasher = SpreadScalarHasher::default();
                [0_u64, 1, 2, 1 << 40].map(|x| hasher.hash_one(&x))
            })
            .collect();
        assert!(hash_codes.len() > 1);
    }
}

mod stable_state {
    use core::hash::{BuildHasher, Hash, Hasher};
    use foldhash::fast::FixedState;
    use frozen_collections_core::hashers::StableState;

    fn bytes(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 37 + 11).to_le_bytes()[0]).collect()
    }

    /// The reason for having our own implementation is that these must never change from one target to the next.
    #[test]
    fn hash_codes_are_the_same_on_all_targets() {
        let state = StableState::with_seed(42);
        let mut fingerprint = 0;
        for len in 0..600 {
            fingerprint = state.hash_one((fingerprint, bytes(len)));
        }

        assert_eq!(
            [
                state.hash_one(1_u32),
                state.hash_one(1_usize),
                state.hash_one(-1_isize),
                state.hash_one(1_u128 << 100),
                state.hash_one("hello"),
                state.hash_one(Some((-5_i64, "a somewhat longer string"))),
                fingerprint,
            ],
            [
                0x2CEF_7E2A_243C_74B7,
                0x2CEF_7E2A_243C_74B7,
                0xE95C_8541_49B2_CB02,
                0x20A5_9EAD_E8A8_D168,
                0xB848_4854_D28F_2BC2,
                0xE0B5_F2BE_F2F0_AC3A,
                0x72C6_C25D_ED48_2076
            ]
        );
    }

    #[cfg(all(target_pointer_width = "64", target_endian = "little"))]
    #[test]
    fn matches_the_original() {
        /// Bytes without a length prefix.
        struct Raw<'a>(&'a [u8]);
        impl Hash for Raw<'_> {
            fn hash<H: Hasher>(&self, state: &mut H) {
                state.write(self.0);
            }
        }

        fn check(value: impl Hash) {
            for seed in [0, 1, 0x9E37_79B9_7F4A_7C15] {
                assert_eq!(
                    StableState::with_seed(seed).hash_one(&value),
                    FixedState::with_seed(seed).hash_one(&value)
                );
            }
            assert_eq!(StableState::default().hash_one(&value), FixedState::default().hash_one(&value));
        }

        for len in (0..600).step_by(if cfg!(miri) { 23 } else { 1 }) {
            // both with and without a length prefix
            let bytes = bytes(len);
            check(&bytes);
            check(str::from_utf8(&bytes.iter().map(|b| b & 0x7F).collect::<Vec<_>>()).unwrap());
            check(Raw(&bytes));
        }

        check(());
        check(0xAB_u8);
        check(0xABCD_u16);
        check(0xABCD_EF01_u32);
        check(-3_i32);
        check(0xABCD_EF01_2345_6789_u64);
        check(0xABCD_EF01_2345_6789_u128 << 40 | 5);
        check(usize::MAX - 1);
        check(isize::MIN + 1);
        check((1_u64, 2_u64));
        check((1_u64, 2_u32, 3_u32, 4_u8));
        check((1_u8, 2_u16, 3_u32, 4_u64, 5_u8, 6_u64, 7_u128, 8_i8));
        check(Some(("some text", 5_u16, 'x', true)));
    }
}
