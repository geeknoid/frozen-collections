//! Search for the pilots of perfect hash tables.

use crate::utils::has_duplicates;
use alloc::vec;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

/// Marks a slot which no bucket uses.
pub(super) const FREE: u32 = u32::MAX;

/// How often to look for pilots, using more and more buckets, before giving up.
const MAX_ATTEMPTS: usize = 4;

/// Maps a hash code to a number less than `len`, mostly based on the hash code's upper bits.
#[inline]
#[expect(clippy::cast_possible_truncation, reason = "The result is less than len")]
pub(super) const fn reduce(hash_code: u64, len: usize) -> usize {
    ((hash_code as u128 * len as u128) >> 64) as usize
}

#[inline]
pub(super) fn select_slot(hash_code: u64, pilot: u8, num_slots: usize) -> usize {
    // What flipping these bits does to the product depends on the hash code, so another pilot rearranges the entries.
    let mixed = hash_code ^ (u64::from(pilot) << 28);
    reduce(mixed.wrapping_mul(0xBF58_476D_1CE4_E5B9), num_slots)
}

/// Uses the lower bits of the hash code, since the upper ones mostly select the bucket.
#[inline]
#[expect(clippy::cast_possible_truncation, reason = "Only some of the bits are needed")]
pub(super) const fn tag(hash_code: u64) -> u8 {
    hash_code as u8
}

#[expect(clippy::cast_possible_truncation, reason = "There are never more than u32::MAX buckets")]
const fn to_u32(value: usize) -> u32 {
    value as u32
}

/// Hash codes grouped by bucket.
pub(super) struct Buckets {
    hashes: Vec<u64>,
    starts: Vec<usize>,
}

impl Buckets {
    /// Returns `None` if there can't be any suitable pilots.
    pub(super) fn new(hashes: &[u64], num_buckets: usize) -> Option<Self> {
        let mut starts = vec![0; num_buckets + 1];
        for &hash_code in hashes {
            starts[reduce(hash_code, num_buckets) + 1] += 1;
        }

        // Decent hash codes never fill a bucket this much.
        let max_bucket_len = 8 + hashes.len().ilog2() as usize;
        if starts.iter().any(|&len| len > max_bucket_len) {
            return None;
        }

        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "The first bucket always starts at zero")]
        for bucket in 0..num_buckets {
            starts[bucket + 1] += starts[bucket];
        }

        let mut next = starts.clone();
        let mut grouped = vec![0; hashes.len()];
        for &hash_code in hashes {
            let position = &mut next[reduce(hash_code, num_buckets)];
            grouped[*position] = hash_code;
            *position += 1;
        }

        let result = Self { hashes: grouped, starts };
        let duplicates = (0..num_buckets).any(|bucket| has_duplicates(result.get(bucket)));
        (!duplicates).then_some(result)
    }

    fn get(&self, bucket: usize) -> &[u64] {
        &self.hashes[self.starts[bucket]..self.starts[bucket + 1]]
    }

    fn len(&self, bucket: usize) -> usize {
        // #[gamma::skip(arith.sub_to_add, tag = "timeout", reason = "With the wrong costs, buckets keep evicting each other for a very long time")]
        self.starts[bucket + 1] - self.starts[bucket]
    }
}

/// Returns the pilot of each bucket, along with the bucket which uses each slot.
pub(super) fn find_pilots(hashes: &[u64], num_slots: usize) -> Option<(Box<[u8]>, Vec<u32>)> {
    let mut num_buckets = hashes.len() / 2 + 1;
    for _ in 0..MAX_ATTEMPTS {
        let buckets = Buckets::new(hashes, num_buckets)?;
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "The exact limit is arbitrary, and one step hardly ever matters")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "The exact limit is arbitrary, and one step hardly ever matters")]
        if let Some(result) = try_find_pilots(&buckets, num_buckets, num_slots, max_steps(num_buckets)) {
            return Some(result);
        }

        num_buckets = more_buckets(num_buckets);
    }

    None
}

/// Smaller buckets are easier to place.
const fn more_buckets(num_buckets: usize) -> usize {
    num_buckets + num_buckets / 4 + 1
}

/// How many buckets to place, including the ones which get evicted, before giving up.
pub(super) const fn max_steps(num_buckets: usize) -> usize {
    num_buckets * 8 + 64
}

pub(super) fn try_find_pilots(
    buckets: &Buckets,
    num_buckets: usize,
    num_slots: usize,
    mut remaining_steps: usize,
) -> Option<(Box<[u8]>, Vec<u32>)> {
    let max_len = (0..num_buckets).map(|bucket| buckets.len(bucket)).max().unwrap_or_default();

    // Large buckets are the hardest ones to place, so they go first.
    let mut by_len: Vec<Vec<u32>> = vec![Vec::new(); max_len + 1];
    for bucket in 0..num_buckets {
        by_len[buckets.len(bucket)].push(to_u32(bucket));
    }

    let mut owners = vec![FREE; num_slots];
    let mut pilots = vec![0_u8; num_buckets].into_boxed_slice();
    let mut slots = Vec::with_capacity(max_len);
    let mut random = 0_u64;

    // empty buckets don't need a pilot
    let mut len = max_len;
    while len > 0 {
        let Some(bucket) = by_len[len].pop() else {
            // #[gamma::skip(literal.int_decrement, tag = "timeout", reason = "Never gets to the smaller buckets")]
            // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "Never gets to the smaller buckets")]
            len -= 1;
            continue;
        };

        // #[gamma::skip(literal.int_decrement, tag = "timeout", reason = "Without a limit, the search may never end")]
        // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "Without a limit, the search may never end")]
        // #[gamma::skip(assign_value.default, tag = "timeout", reason = "Without a limit, the search may never end")]
        remaining_steps = remaining_steps.checked_sub(1)?;

        // Starting anywhere makes it unlikely that buckets keep evicting each other.
        // #[gamma::skip(stmt.delete_assign, tag = "timeout", reason = "When always starting with the same pilot, buckets keep evicting each other for a very long time")]
        random = random.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let first_pilot = tag(random.wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 56);
        let hashes = buckets.get(bucket as usize);
        let pilot = find_pilot(buckets, hashes, &owners, &mut slots, first_pilot)?;
        pilots[bucket as usize] = pilot;

        for &hash_code in hashes {
            let evicted = owners[select_slot(hash_code, pilot, num_slots)];
            if evicted != FREE {
                let evicted_hashes = buckets.get(evicted as usize);
                for &evicted_hash in evicted_hashes {
                    owners[select_slot(evicted_hash, pilots[evicted as usize], num_slots)] = FREE;
                }

                by_len[evicted_hashes.len()].push(evicted);
                len = len.max(evicted_hashes.len());
            }
        }

        for &hash_code in hashes {
            owners[select_slot(hash_code, pilot, num_slots)] = bucket;
        }
    }

    Some((pilots, owners))
}

/// Returns the pilot which sends the hash codes to different slots and evicts as little as possible.
// #[gamma::skip(parameter.default_shadow, tag = "timeout", reason = "When always starting with the same pilot, buckets keep evicting each other for a very long time")]
fn find_pilot(buckets: &Buckets, hashes: &[u64], owners: &[u32], slots: &mut Vec<usize>, first_pilot: u8) -> Option<u8> {
    let mut best = None;
    let mut best_cost = usize::MAX;

    'pilots: for offset in 0..=u8::MAX {
        let pilot = first_pilot.wrapping_add(offset);
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Adding the same amount to every cost does not change which one is the lowest")]
        let mut cost = 0;
        slots.clear();
        for &hash_code in hashes {
            let slot = select_slot(hash_code, pilot, owners.len());
            let owner = owners[slot];
            if owner != FREE {
                cost += buckets.len(owner as usize).pow(2);
            }

            if cost >= best_cost || slots.contains(&slot) {
                continue 'pilots;
            }

            slots.push(slot);
        }

        best = Some(pilot);
        best_cost = cost;
        // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "No other pilot can cost less than nothing")]
        if cost == 0 {
            // #[gamma::skip(loop.break_to_continue, tag = "equivalent", reason = "No other pilot can cost less than nothing")]
            // #[gamma::skip(loop.delete_break, tag = "equivalent", reason = "No other pilot can cost less than nothing")]
            break;
        }
    }

    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The final step of `SplitMix64`, such that the layouts don't depend on any dependency.
    fn split_mix(value: u64) -> u64 {
        let hash = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let hash = (hash ^ (hash >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        hash ^ (hash >> 31)
    }

    /// Any layout is fine as far as correctness goes. This is here to notice when a change affects the search for
    /// pilots, since that can make construction slower or fail more often. Measure both before updating the numbers.
    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn layouts_are_stable() {
        let layouts = [10_u64, 100, 1000, 5000].map(|len| {
            let mut fingerprint = 0;
            for seed in 1..=if len > 100 { 1 } else { 20 } {
                let hashes: Vec<u64> = (0..len).map(|i| split_mix((seed << 32) + i)).collect();
                let (pilots, owners) = find_pilots(&hashes, hashes.len() + hashes.len() / 20).unwrap();
                for value in pilots.iter().map(|&pilot| u32::from(pilot)).chain(owners) {
                    fingerprint = split_mix(fingerprint ^ u64::from(value)).wrapping_add(1);
                }
            }
            fingerprint
        });
        assert_eq!(
            layouts,
            [
                0x7FCE_40E3_AD07_C06F,
                0xDA4D_EA24_D0DE_F2E6,
                0x71C0_0D67_F0F5_61B1,
                0x41D7_9EAA_CE87_C945
            ]
        );
    }

    #[test]
    fn rejects_overfull_buckets_and_duplicates() {
        // the upper bit selects the bucket
        let buckets = |first: u64, second: u64| {
            let hashes: Vec<u64> = (0..first).chain((0..second).map(|i| i | 1 << 63)).collect();
            Buckets::new(&hashes, 2)
        };

        let result = buckets(12, 4).unwrap();
        assert_eq!((result.len(0), result.len(1)), (12, 4));
        assert_eq!(result.get(1), [1 << 63, 1 << 63 | 1, 1 << 63 | 2, 1 << 63 | 3]);
        assert!(buckets(13, 3).is_none(), "16 entries allow for 12 per bucket");
        assert!(buckets(3, 13).is_none());

        assert!(Buckets::new(&[5, 5, 1 << 63], 2).is_none());
        assert!(Buckets::new(&[5, 1 << 63, 1 << 63], 2).is_none());
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn retries_with_more_buckets() {
        assert_eq!([1, 2, 100].map(more_buckets), [2, 3, 126]);
        assert_eq!([1, 100].map(max_steps), [72, 864]);

        // The products of these pairs with the multiplier are too close to ever get different slots. So they
        // need different buckets, which happens with 2, 3, 4, 6, or 8 of them.
        let mut found = [false; 9];
        for multiple in 1..5000_u64 {
            // the inverse of the multiplier
            let distance = inverse(0xBF58_476D_1CE4_E5B9).wrapping_mul(multiple);
            for i in 0..20 {
                let first = split_mix(i);
                let second = first.wrapping_add(distance);
                if (0..=u8::MAX).any(|pilot| select_slot(first, pilot, 2) != select_slot(second, pilot, 2)) {
                    continue;
                }

                let needed = [2, 3, 4, 6, 8].into_iter().find(|&len| reduce(first, len) != reduce(second, len));
                let actual = find_pilots(&[first, second], 2).map(|(pilots, _)| pilots.len());
                assert_eq!(actual, needed.filter(|&len| len < 8));
                found[needed.unwrap_or_default()] = true;
            }
        }
        assert_eq!(found, [true, false, true, true, true, false, true, false, true]);
    }

    fn inverse(odd: u64) -> u64 {
        // each step doubles the number of correct bits, starting with 3
        (0..5).fold(odd, |x, _| x.wrapping_mul(2_u64.wrapping_sub(odd.wrapping_mul(x))))
    }

    #[test]
    fn limits_the_number_of_steps() {
        // a single entry per bucket, and plenty of slots, so nothing gets evicted
        let hashes = [1 << 61, 3 << 61, 5 << 61, 7 << 61];
        let buckets = Buckets::new(&hashes, 4).unwrap();
        assert!(try_find_pilots(&buckets, 4, 100, 4).is_some());
        assert!(try_find_pilots(&buckets, 4, 100, 3).is_none());
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn evicts_as_little_as_possible() {
        // Buckets with 1, 2, 3, 4, and 10 entries, which use up all of the slots. The small ones are rare enough that
        // the best choice is often a compromise.
        let buckets = Buckets {
            hashes: vec![0; 20],
            starts: vec![0, 1, 3, 6, 10, 20],
        };

        for seed in 0..500_u64 {
            let owners: Vec<u32> = (0..200).map(|i| (split_mix(seed << 32 | i) >> 58).min(4) as u32).collect();
            let hashes = [split_mix(seed), split_mix(seed + 1000)];

            // it's a lot easier to find another place for several small buckets than for a large one
            let cost = |pilot: u8| {
                let slots = hashes.map(|hash_code| select_slot(hash_code, pilot, owners.len()));
                let costs = slots.map(|slot| [1, 4, 9, 16, 100][owners[slot] as usize]);
                (slots[0] != slots[1]).then_some(costs[0] + costs[1])
            };

            let pilot = find_pilot(&buckets, &hashes, &owners, &mut Vec::new(), 0).unwrap();
            assert_eq!(cost(pilot), (0..=u8::MAX).filter_map(cost).min());
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn considers_every_pilot() {
        let buckets = Buckets::new(&[1], 1).unwrap();
        let hash_code = split_mix(1);
        for expected in 0..=u8::MAX {
            // only a single slot is free
            let mut owners = vec![0; 100_000];
            owners[select_slot(hash_code, expected, 100_000)] = FREE;
            let pilot = find_pilot(&buckets, &[hash_code], &owners, &mut Vec::new(), expected.wrapping_add(1));
            assert_eq!(pilot, Some(expected));
        }
    }
}
