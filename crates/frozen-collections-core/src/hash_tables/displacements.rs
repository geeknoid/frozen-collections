use alloc::vec;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

/// Marks a position which no hash code uses yet.
const FREE: u32 = u32::MAX;

/// How often to look for displacements, using more and more buckets, before giving up.
const MAX_ATTEMPTS: u32 = 4;

/// With this many hash codes, the displacements are sure to be in the cache.
const MAX_SMALL_LEN: usize = 1 << 14;

/// A minimal perfect hash function: maps every one of `len` hash codes to a different index less than `len`.
///
/// The upper bits of a hash code pick a bucket. Each bucket has a displacement, a number picked during construction such that
/// all of the hash codes end up with different indices. Since buckets are small and there are no unused indices, this needs
/// very little memory, which is what matters most in large collections.
#[derive(Clone)]
pub(crate) struct Displacements {
    /// One displacement per bucket. The number of buckets is a power of two.
    buckets: Box<[u32]>,

    /// How far to shift hash codes to get the bucket.
    shift: u32,

    /// The number of hash codes.
    len: u64,
}

/// Maps a hash code to an index less than `len`.
#[inline]
#[expect(clippy::cast_possible_truncation, reason = "The result is less than the length")]
const fn displace(hash_code: u64, displacement: u32, len: u64) -> usize {
    // The upper bits of a product depend on all of the bits of the hash code.
    let product = hash_code.wrapping_mul(displacement as u64);
    ((product as u128 * len as u128) >> u64::BITS) as usize
}

impl Displacements {
    /// Finds displacements for the given hash codes. The upper bits matter most.
    ///
    /// Also returns the original positions of the hash codes in their new order.
    ///
    /// Returns `None` if there are no hash codes, if there are too many, or if they aren't good enough.
    pub(crate) fn new(hash_codes: &[u64]) -> Option<(Self, Vec<u32>)> {
        // #[gamma::skip(logical.and_remove_right, tag = "equivalent", reason = "It would take gigabytes of memory to test this")]
        let len = u32::try_from(hash_codes.len()).ok().filter(|&len| len != 0 && len != FREE)?;

        // With more hash codes per bucket, it takes longer to find displacements. But in large collections it's worth it, as there's
        // less that needs to be in the cache. There are at least two buckets since the shift must be less than 64.
        let max_average_len = if hash_codes.len() > MAX_SMALL_LEN { 4 } else { 3 };
        let min_buckets_log2 = hash_codes.len().div_ceil(max_average_len).next_power_of_two().ilog2().max(1);
        (0..MAX_ATTEMPTS).find_map(|attempt| Self::with_buckets(hash_codes, len, min_buckets_log2 + attempt))
    }

    fn with_buckets(hash_codes: &[u64], len: u32, buckets_log2: u32) -> Option<(Self, Vec<u32>)> {
        let shift = u64::BITS - buckets_log2;
        let num_buckets = 1 << buckets_log2;

        // group the hash codes by bucket
        let mut starts = vec![0_u32; num_buckets + 1];
        for &hash_code in hash_codes {
            starts[to_bucket(hash_code, shift) + 1] += 1;
        }

        // decent hash codes never fill a bucket this much
        // #[gamma::skip(try.propagate_to_unwrap, tag = "equivalent", reason = "There is always at least one bucket")]
        let max_bucket_len = *starts.iter().max()?;
        if max_bucket_len > 12 + len.ilog2() {
            return None;
        }

        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "The first bucket always starts at zero")]
        for bucket in 0..num_buckets {
            starts[bucket + 1] += starts[bucket];
        }

        let mut next = starts.clone();
        let mut grouped = vec![0_u32; hash_codes.len()];
        for (&hash_code, position) in hash_codes.iter().zip(0..) {
            let next = &mut next[to_bucket(hash_code, shift)];
            grouped[*next as usize] = position;
            *next += 1;
        }

        // large buckets are the hardest ones to place, so they go first
        let mut by_len = vec![Vec::new(); max_bucket_len as usize + 1];
        for bucket in 0..num_buckets {
            by_len[(starts[bucket + 1] - starts[bucket]) as usize].push(bucket);
        }

        let mut order = vec![FREE; hash_codes.len()];
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "The exact limit is arbitrary")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "The exact limit is arbitrary")]
        let mut remaining_attempts = max_attempts(hash_codes.len());
        let mut displacements = vec![0; num_buckets].into_boxed_slice();
        // #[gamma::skip(literal.int_decrement, tag = "equivalent", reason = "Any displacement works for empty buckets")]
        for buckets in by_len[1..].iter().rev() {
            for &bucket in buckets {
                let members = &grouped[starts[bucket] as usize..starts[bucket + 1] as usize];
                displacements[bucket] = find_displacement(hash_codes, members, &mut order, &mut remaining_attempts)?;
            }
        }

        let len = u64::from(len);
        Some((
            Self {
                buckets: displacements,
                shift,
                len,
            },
            order,
        ))
    }

    /// Returns the index of the only hash code which may match.
    ///
    /// The result is always less than the number of hash codes.
    #[inline]
    #[expect(unsafe_code, reason = "Buckets are within bounds by construction")]
    pub(crate) fn index(&self, hash_code: u64) -> usize {
        // SAFETY: There's a displacement for each value of the upper bits.
        let displacement = unsafe { *self.buckets.get_unchecked(to_bucket(hash_code, self.shift)) };
        displace(hash_code, displacement, self.len)
    }
}

#[inline]
#[expect(clippy::cast_possible_truncation, reason = "There are never more buckets than fit in memory")]
const fn to_bucket(hash_code: u64, shift: u32) -> usize {
    (hash_code >> shift) as usize
}

/// How many displacements to try for all buckets together.
///
/// This is a lot more than it ever takes with decent hash codes. The limit makes sure that the search doesn't take forever with hash
/// codes which were chosen to make it slow.
const fn max_attempts(len: usize) -> usize {
    len.saturating_mul(256).saturating_add(4096)
}

/// Finds a displacement which leads to free positions for all of the given members of a bucket, and uses these positions.
fn find_displacement(hash_codes: &[u64], members: &[u32], order: &mut [u32], remaining_attempts: &mut usize) -> Option<u32> {
    let hash_code = |member: u32| hash_codes[member as usize];
    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "Without this, it just takes longer to fail")]
    // #[gamma::skip(iter.any_to_all, tag = "equivalent", reason = "Without this, it just takes longer to fail")]
    if members
        .iter()
        .enumerate()
        .any(|(i, &x)| members[..i].iter().any(|&y| hash_code(x) == hash_code(y)))
    {
        return None;
    }

    let len = order.len() as u64;
    let mut displacement = 0_u32;
    loop {
        // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "Without a limit, the search may never end")]
        // #[gamma::skip(assign_value.default, tag = "timeout", reason = "Without a limit, the search may never end")]
        // #[gamma::skip(literal.int_decrement, tag = "timeout", reason = "Without a limit, the search may never end")]
        *remaining_attempts = remaining_attempts.checked_sub(1)?;

        // goes through all numbers in a scattered order
        // #[gamma::skip(literal.int_to_one, tag = "equivalent", reason = "This only affects performance")]
        displacement = displacement.wrapping_mul(0x915F_77F5).wrapping_add(1);
        let position = |member| displace(hash_code(member), displacement, len);
        let mut placed = 0;
        for &member in members {
            let position = position(member);
            if order[position] != FREE {
                break;
            }

            order[position] = member;
            placed += 1;
        }

        if placed == members.len() {
            return Some(displacement);
        }

        for &member in &members[..placed] {
            order[position(member)] = FREE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The final step of `SplitMix64`.
    fn split_mix(value: u64) -> u64 {
        let hash = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let hash = (hash ^ (hash >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        hash ^ (hash >> 31)
    }

    fn check(hash_codes: &[u64]) -> Displacements {
        let (displacements, order) = Displacements::new(hash_codes).unwrap();
        assert_eq!(order.len(), hash_codes.len());
        for (index, &position) in order.iter().enumerate() {
            assert_eq!(displacements.index(hash_codes[position as usize]), index);
        }

        // unknown hash codes must lead to valid indices as well
        for i in 0..100 {
            assert!(displacements.index(split_mix(i << 40)) < hash_codes.len());
        }
        assert!(displacements.index(u64::MAX) < hash_codes.len());
        displacements
    }

    #[test]
    fn every_hash_code_has_its_own_index() {
        let max = if cfg!(miri) { 20 } else { 300 };
        for len in (1..max).chain([if cfg!(miri) { 100 } else { 50_000 }]) {
            let hash_codes: Vec<u64> = (0..len).map(|i| split_mix(len << 32 | i)).collect();
            let _ = check(&hash_codes);
        }

        let _ = check(&[0]);
        let _ = check(&[u64::MAX, 0]);
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and other tests cover the same lookups")]
    fn number_of_buckets() {
        let num_buckets = |len: u64| {
            let hash_codes: Vec<u64> = (0..len).map(|i| split_mix(i + 1)).collect();
            check(&hash_codes).buckets.len()
        };
        assert_eq!([1, 6, 7, 12, 13].map(num_buckets), [2, 2, 4, 4, 8]);
        assert_eq!(num_buckets(12_289), 8192);
        assert_eq!(num_buckets(1 << 14), 8192);
        assert_eq!(num_buckets((1 << 14) + 1), 8192);
        assert_eq!(num_buckets(32_768), 8192, "there are up to 4 hash codes per bucket");
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and other tests cover the same lookups")]
    fn tries_more_buckets() {
        // the more upper bits are the same, the fewer buckets are in use
        let num_buckets = |shift: u32| {
            let hash_codes: Vec<u64> = (1..=100).map(|i| split_mix(i) >> shift).collect();
            Displacements::new(&hash_codes).map(|x| x.0.buckets.len())
        };
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(num_buckets),
            [Some(64), Some(64), Some(128), Some(256), Some(512), None]
        );
    }

    #[test]
    fn rejects_bad_hash_codes() {
        assert!(Displacements::new(&[]).is_none());
        assert!(Displacements::new(&[1, 1]).is_none());
        assert!(Displacements::new(&[split_mix(1), split_mix(2), split_mix(3), split_mix(2)]).is_none());

        // these are all in the same bucket, no matter how many there are
        let same_bucket = |len: u64| -> Vec<u64> { (0..len).map(|i| split_mix(i) >> 10).collect() };
        assert!(Displacements::new(&same_bucket(1000)).is_none());

        // 64 hash codes allow for 18 per bucket
        let with_first_bucket_len = |len: u64| {
            let hash_codes: Vec<u64> = (0..64)
                .map(|i| {
                    if i < len {
                        split_mix(i) >> 6
                    } else {
                        split_mix(i) >> 6 | (i % 63 + 1) << 58
                    }
                })
                .collect();
            Displacements::with_buckets(&hash_codes, 64, 6)
        };
        assert!(with_first_bucket_len(18).is_some());
        assert!(with_first_bucket_len(19).is_none());
    }

    #[test]
    fn limits_the_number_of_attempts() {
        assert_eq!([0, 1, 100].map(max_attempts), [4096, 4352, 29_696]);

        // there's a single free position, and this hash code always leads to the other one
        let mut remaining = 10;
        assert_eq!(find_displacement(&[0], &[0], &mut [1, FREE], &mut remaining), None);
        assert_eq!(remaining, 0);
        assert_eq!(find_displacement(&[0], &[0], &mut [FREE, 1], &mut 0), None);
        assert_eq!(find_displacement(&[0], &[0], &mut [FREE, 1], &mut 1), Some(1));
    }
}
