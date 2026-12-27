//! Implementation of perfect hash table.

use alloc::vec;

use crate::traits::{CollectionMagnitude, SmallCollection, cm_to_usize};
use crate::utils::DeduppedVec;
#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

/// Marks a slot which no bucket uses.
const FREE: u32 = u32::MAX;

/// How often to look for pilots, using more and more buckets, before giving up.
const MAX_ATTEMPTS: usize = 4;

/// A hash table where every hash code leads to a single entry.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
///
/// Hash codes are divided into small buckets. Each bucket has a pilot, a number picked during construction such that all
/// the entries end up in different slots. So a lookup reads the pilot, and then knows the one entry which can match.
///
/// Having a few more slots than entries makes it a lot easier to find pilots. The slots past the end of the
/// entries are redirected to the entries which would otherwise be unused, so entries are stored without gaps.
///
/// The `CM` type parameter is the collection magnitude, which
/// determines the maximum number of entries that can be stored in the hash table.
#[derive(Clone)]
pub(crate) struct PerfectHashTable<T, CM = SmallCollection> {
    /// One pilot per bucket.
    pilots: Box<[u8]>,

    /// The entry indices of the slots which are past the end of the entries.
    redirects: Box<[CM]>,

    /// Part of the hash code of each entry, which avoids looking at most entries that can't match.
    tags: Box<[u8]>,

    pub(crate) entries: Box<[T]>,
}

impl<T, CM> PerfectHashTable<T, CM>
where
    CM: CollectionMagnitude,
{
    /// Creates a new hash table.
    ///
    /// This function assumes that there are no duplicates in the input vector.
    ///
    /// Gives the entries back if there are none, if there are too many of them for the
    /// collection magnitude, or if the hash codes aren't good enough.
    pub(crate) fn new(entries: DeduppedVec<T>, hash: impl Fn(&T) -> u64) -> Result<Self, DeduppedVec<T>> {
        let len = entries.len();
        if len == 0 || len > CM::MAX_CAPACITY {
            return Err(entries);
        }

        let hashes: Vec<u64> = entries.iter().map(hash).collect();
        // Small tables don't get additional slots, since the unpredictable redirects would cost them more than they gain.
        let num_slots = len + len / 20;
        let Some((pilots, owners)) = find_pilots(&hashes, num_slots) else {
            return Err(entries);
        };

        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "If the first entry is unused and gets skipped, then the last redirect runs out of entries and leads to the first one")]
        // #[gamma::skip(range.exclusive_to_inclusive, tag = "equivalent", reason = "There are exactly as many redirects as unused entries, so the additional one is never needed")]
        let mut unused = (0..len).filter(|&slot| owners[slot] == FREE);
        let redirects: Box<[CM]> = owners[len..]
            .iter()
            .map(|&owner| {
                if owner == FREE {
                    CM::ZERO
                } else {
                    unused.next().and_then(|index| CM::try_from(index).ok()).unwrap_or(CM::ZERO)
                }
            })
            .collect();

        let mut tags = vec![0; len].into_boxed_slice();
        // #[gamma::skip(range.exclusive_to_inclusive, tag = "equivalent", reason = "An extra trailing None is discarded by flatten() when building the entries")]
        let mut positioned: Vec<Option<T>> = (0..len).map(|_| None).collect();
        for (entry, hash_code) in entries.into_vec().into_iter().zip(hashes) {
            let pilot = pilots[reduce(hash_code, pilots.len())];
            let slot = select_slot(hash_code, pilot, num_slots);
            let index = if slot < len { slot } else { cm_to_usize(redirects[slot - len]) };
            debug_assert!(positioned[index].is_none(), "every entry must have its own slot");
            tags[index] = tag(hash_code);
            positioned[index] = Some(entry);
        }

        // Lookups rely on there being as many entries as before.
        let entries: Box<[T]> = positioned.into_iter().flatten().collect();
        assert_eq!(entries.len(), len, "every entry must have its own slot");

        Ok(Self {
            pilots,
            redirects,
            tags,
            entries,
        })
    }

    /// Returns the index of the only entry which may have the given hash code.
    #[inline]
    #[expect(unsafe_code, reason = "Indices are within bounds by construction")]
    fn candidate(&self, hash_code: u64) -> Option<usize> {
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Only the upper bits select a bucket")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Only the upper bits select a bucket")]
        // SAFETY: Reducing a hash code gives a number which is less than the number of pilots, and there's at least one.
        let pilot = unsafe { *self.pilots.get_unchecked(reduce(hash_code, self.pilots.len())) };

        let len = self.entries.len();
        let mut index = select_slot(hash_code, pilot, len + self.redirects.len());
        if index >= len {
            // SAFETY: The slot is less than the number of entries and redirects combined.
            index = cm_to_usize(unsafe { *self.redirects.get_unchecked(index - len) });
        }

        // SAFETY: There are as many tags as entries, and redirects are always valid entry indices.
        (unsafe { *self.tags.get_unchecked(index) } == tag(hash_code)).then_some(index)
    }

    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    pub(crate) fn find(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<&T> {
        let index = self.candidate(hash_code)?;

        // SAFETY: Candidates are always valid entry indices
        let entry = unsafe { self.entries.get_unchecked(index) };
        eq(entry).then_some(entry)
    }

    #[inline]
    pub(crate) fn contains(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> bool {
        self.find(hash_code, eq).is_some()
    }

    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    pub(crate) fn find_mut(&mut self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<&mut T> {
        let index = self.candidate(hash_code)?;

        // SAFETY: Candidates are always valid entry indices
        let entry = unsafe { self.entries.get_unchecked_mut(index) };
        eq(entry).then_some(entry)
    }

    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    pub(crate) fn find_index(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<usize> {
        let index = self.candidate(hash_code)?;

        // SAFETY: Candidates are always valid entry indices
        let entry = unsafe { self.entries.get_unchecked(index) };
        eq(entry).then_some(index)
    }

    #[inline]
    pub(crate) const fn entries_mut(&mut self) -> &mut [T] {
        &mut self.entries
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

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

/// The layout of an [`InlinePerfectHashTable`](crate::hash_tables::InlinePerfectHashTable).
#[cfg(any(feature = "emit", feature = "macros"))]
#[derive(Clone, Debug)]
pub(crate) struct InlineLayout {
    /// The seed that produces the hash function.
    pub(crate) seed: u64,

    /// One pilot per bucket. There's always a power of two of them.
    pub(crate) pilots: Box<[u8]>,
}

#[cfg(any(feature = "emit", feature = "macros"))]
impl InlineLayout {
    /// Returns the index of the entry with the given hash code.
    pub(crate) fn index(&self, hash_code: u64, num_entries: usize) -> usize {
        select_slot(hash_code, self.pilots[reduce(hash_code, self.pilots.len())], num_entries)
    }

    pub(crate) const fn tag(hash_code: u64) -> u8 {
        tag(hash_code)
    }
}

/// The most keys for which [`find_inline_layout`] looks for a perfect hash table.
///
/// Without additional slots, it gets ever harder to place the last few keys. Up to this limit, the search hardly matters: according
/// to the `emitter` benchmark, it adds well under a millisecond to the nearly 20 it takes to generate a collection of 10,000 strings.
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) const MAX_INLINE_LAYOUT_KEYS: usize = 10_000;

/// Tries a number of seeds, looking for one which allows for a perfect hash table with exactly one slot per key.
///
/// The `hash` function produces the hash code of the key at the given index, for the given seed.
#[cfg(any(feature = "emit", feature = "macros"))]
pub(crate) fn find_inline_layout(num_keys: usize, first_seed: u64, hash: impl Fn(u64, usize) -> u64) -> Option<InlineLayout> {
    // the first one usually works, so this only matters for unusual keys
    const MAX_SEEDS: u64 = 8;

    if num_keys == 0 || num_keys > MAX_INLINE_LAYOUT_KEYS {
        return None;
    }

    // between 0.8 and 1.6 keys per bucket
    let num_buckets = (num_keys * 5 / 8).next_power_of_two();
    (0..MAX_SEEDS).find_map(|i| {
        let seed = first_seed.wrapping_add(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let hashes: Vec<u64> = (0..num_keys).map(|index| hash(seed, index)).collect();
        let buckets = Buckets::new(&hashes, num_buckets)?;
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "the limit on the effort is arbitrary")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "the limit on the effort is arbitrary")]
        let (pilots, _) = try_find_pilots(&buckets, num_buckets, num_keys, max_steps(num_buckets))?;
        Some(InlineLayout { seed, pilots })
    })
}

/// Hash codes grouped by bucket.
struct Buckets {
    hashes: Vec<u64>,
    starts: Vec<usize>,
}

impl Buckets {
    /// Returns `None` if there can't be any suitable pilots.
    fn new(hashes: &[u64], num_buckets: usize) -> Option<Self> {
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
        let has_duplicates = (0..num_buckets).any(|bucket| crate::utils::has_duplicates(result.get(bucket)));
        (!has_duplicates).then_some(result)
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
fn find_pilots(hashes: &[u64], num_slots: usize) -> Option<(Box<[u8]>, Vec<u32>)> {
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
const fn max_steps(num_buckets: usize) -> usize {
    num_buckets * 8 + 64
}

fn try_find_pilots(buckets: &Buckets, num_buckets: usize, num_slots: usize, mut remaining_steps: usize) -> Option<(Box<[u8]>, Vec<u32>)> {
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
    use crate::traits::MediumCollection;
    #[cfg(any(feature = "emit", feature = "macros"))]
    use core::cell::Cell;
    use core::hash::BuildHasher;
    use foldhash::fast::FixedState;

    fn mix(value: u64) -> u64 {
        FixedState::with_seed(1).hash_one(value)
    }

    fn table(values: impl IntoIterator<Item = u64>, hash: impl Fn(&u64) -> u64) -> Option<PerfectHashTable<u64, MediumCollection>> {
        PerfectHashTable::new(DeduppedVec::from_unique(values.into_iter().collect()), hash).ok()
    }

    #[test]
    fn finds_all_entries() {
        let is_enabled = |len: &u64| !cfg!(miri) || [1, 2, 10, 100].contains(len);
        for len in (1..200).chain([1000, 5000]).filter(is_enabled) {
            let mut table = table(0..len, |&x| mix(x)).unwrap();
            assert_eq!(table.len() as u64, len);

            for key in 0..len * 2 {
                let expected = (key < len).then_some(key);
                assert_eq!(table.find(mix(key), |&x| x == key).copied(), expected);
                assert_eq!(table.find_mut(mix(key), |&x| x == key).copied(), expected);
                assert_eq!(table.find_index(mix(key), |&x| x == key).map(|i| table.entries[i]), expected);
                assert_eq!(table.contains(mix(key), |&x| x == key), expected.is_some());
            }
        }
    }

    #[test]
    fn respects_the_magnitude() {
        let table = |len: u64| PerfectHashTable::<u64, SmallCollection>::new(DeduppedVec::from_unique((0..len).collect()), |&x| mix(x));

        // the last redirect may lead to any of the entries
        let table_at_capacity = table(255).ok().unwrap();
        assert!((0..255).all(|key| table_at_capacity.contains(mix(key), |&x| x == key)));

        let entries = table(256).err().unwrap();
        assert_eq!(entries.into_vec(), (0..256).collect::<Vec<_>>());
    }

    #[test]
    fn tags_skip_most_entries() {
        let table = table(0..1000, |&x| mix(x)).unwrap();
        let compared = (1000..11_000).filter(|&key| table.contains(mix(key), |_| true)).count();
        assert!((10..80).contains(&compared), "{compared}");
    }

    #[test]
    fn adds_slots_in_proportion() {
        for (len, expected) in [(1, 0), (19, 0), (20, 1), (39, 1), (40, 2), (1000, 50)] {
            assert_eq!(table(0..len, |&x| mix(x)).unwrap().redirects.len(), expected);
        }
    }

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

    #[test]
    fn gives_up_when_it_should() {
        assert!(table([], |&x| mix(x)).is_none(), "no entries");
        assert!(table(0..100, |&x| x).is_none(), "everything in the same bucket");
        assert!(table(0..100, |&x| mix(x / 2)).is_none(), "duplicate hash codes");
        assert!(table(0..8, |_| 0).is_none(), "constant hash codes");
    }

    #[cfg(any(feature = "emit", feature = "macros"))]
    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn inline_layouts_fill_all_slots() {
        for (len, num_buckets) in [(1, 1), (4, 2), (5, 4), (12, 8), (13, 8), (14, 8), (100, 64), (1000, 1024)] {
            let hash = |seed: u64, i: usize| split_mix(seed.wrapping_add(i as u64));
            let layout = find_inline_layout(len, 7, hash).unwrap();
            assert_eq!(layout.pilots.len(), num_buckets, "{len}");

            let mut slots: Vec<usize> = (0..len).map(|i| layout.index(hash(layout.seed, i), len)).collect();
            slots.sort_unstable();
            assert_eq!(slots, (0..len).collect::<Vec<_>>());
        }
    }

    #[cfg(any(feature = "emit", feature = "macros"))]
    #[test]
    fn inline_layouts_use_the_pilot_of_the_bucket() {
        let layout = InlineLayout {
            seed: 0,
            pilots: Box::new([1, 2]),
        };
        assert_eq!(layout.index((1 << 63) - 1, 1000), select_slot((1 << 63) - 1, 1, 1000));
        assert_eq!(layout.index(1 << 63, 1000), select_slot(1 << 63, 2, 1000));
    }

    #[cfg(any(feature = "emit", feature = "macros"))]
    #[test]
    fn inline_layouts_try_several_seeds() {
        const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
        let find = |good_seed: u64| {
            let calls = Cell::new(0);
            let layout = find_inline_layout(4, 7, |seed, i| {
                calls.set(calls.get() + 1);
                // without the right seed, all the hash codes are the same
                if seed == good_seed { split_mix(i as u64 + 1) } else { 0 }
            });
            (layout.map(|layout| layout.seed), calls.get())
        };

        assert_eq!(find(7), (Some(7), 4));
        let last = STEP.wrapping_mul(7).wrapping_add(7);
        assert_eq!(find(last), (Some(last), 32));
        assert_eq!(find(STEP.wrapping_mul(8).wrapping_add(7)), (None, 32));
    }

    #[cfg(any(feature = "emit", feature = "macros"))]
    #[test]
    #[cfg_attr(miri, ignore)]
    fn inline_layouts_have_a_maximum_size() {
        let hash = |seed: u64, i: usize| split_mix(seed.wrapping_add(i as u64));
        assert!(find_inline_layout(0, 7, hash).is_none());
        assert!(find_inline_layout(10_000, 7, hash).is_some());
        assert!(find_inline_layout(10_001, 7, |_, _| unreachable!()).is_none());
    }
}
