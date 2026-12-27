// Included by several benchmarks.

#[allow(clippy::allow_attributes, dead_code, reason = "Not every benchmark uses all of them")]
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// 20 to 49 letters.
    VariedLengths,

    /// 16 letters, where 4% of the keys start with the same 8 letters.
    SharedStart,

    /// 80 letters.
    Long,
}

struct Random(u64);

impl Random {
    /// This is `SplitMix64`.
    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    }

    #[expect(clippy::cast_possible_truncation, reason = "The result is less than the limit")]
    const fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }

    fn letters(&mut self, count: usize) -> String {
        (0..count).map(|_| char::from(b"abcdefghijklmnopqrstuvwxyz"[self.below(26)])).collect()
    }
}

/// Makes keys in random order. Another seed results in other keys.
fn make_keys(shape: Shape, count: usize, seed: u64) -> Vec<String> {
    let mut random = Random(seed << 32);
    (0..count)
        .map(|i| match shape {
            Shape::VariedLengths => random.letters(20 + i % 30),
            Shape::SharedStart if i % 25 == 0 => format!("sameword{}", random.letters(8)),
            Shape::SharedStart => random.letters(16),
            Shape::Long => random.letters(80),
        })
        .collect()
}
