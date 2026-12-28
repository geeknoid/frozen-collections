//! Finds the position of a set bit among all set bits.

/// Counts the bits which are set before each word.
///
/// # Panics
///
/// Panics if the slices don't have the same length, or if there are more than `u32::MAX` such bits.
pub(crate) const fn count_bits_before(words: &[u64], counts: &mut [u32]) {
    assert!(words.len() == counts.len(), "every word must have a count");

    let mut count = 0_u32;
    let mut i = 0;
    while i < words.len() {
        counts[i] = count;
        count = count.checked_add(words[i].count_ones()).expect("too many values");
        i += 1;
    }
}

/// Returns how many bits are set before the given one, or `None` if that one isn't set.
///
/// The counts are those from [`count_bits_before`].
#[inline]
pub(crate) fn rank_of_bit(words: &[u64], counts: &[u32], index: usize) -> Option<usize> {
    let (word, count) = words.get(index / 64).zip(counts.get(index / 64))?;
    let bit = 1 << (index % 64);
    if word & bit == 0 {
        return None;
    }

    Some((count + (word & (bit - 1)).count_ones()) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_rank() {
        let words = [0b1011, 0, u64::MAX, 1 << 63];
        let mut counts = [0; 4];
        count_bits_before(&words, &mut counts);
        assert_eq!(counts, [0, 3, 3, 67]);

        let mut rank = 0;
        for index in 0..300 {
            let is_set = words.get(index / 64).is_some_and(|word| word >> (index % 64) & 1 == 1);
            assert_eq!(rank_of_bit(&words, &counts, index), is_set.then_some(rank), "{index}");
            rank += usize::from(is_set);
        }
        assert_eq!(rank, 68);
        assert_eq!(rank_of_bit(&[], &[], 0), None);
    }

    #[test]
    #[should_panic(expected = "every word must have a count")]
    fn needs_a_count_for_every_word() {
        count_bits_before(&[1, 2], &mut [0]);
    }
}
