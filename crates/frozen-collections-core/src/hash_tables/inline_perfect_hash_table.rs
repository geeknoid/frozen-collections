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

/// A hash table that stores its entries inline, where every hash code leads to a single entry.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
///
/// Hash codes are divided into small buckets. Each bucket has a pilot, a number picked at compile time such that all
/// the entries end up in different slots. So a lookup reads the pilot, and then knows the one entry which can match.
///
/// # Type Parameters
///
/// - `T`: The data held in the hash table.
/// - `SZ`: The number of entries in the hash table.
/// - `NB`: The number of buckets. Lookups are faster if this is a power of two.
/// - `NT`: The number of tags, which is either `SZ`, or zero to do without them. A tag is a part of an entry's hash
///   code, which avoids looking at most entries that can't match. That's worth it for keys which are slow to compare.
#[derive(Clone, Debug)]
pub struct InlinePerfectHashTable<T, const SZ: usize, const NB: usize, const NT: usize> {
    pilots: [u8; NB],
    tags: [u8; NT],
    pub(crate) entries: [T; SZ],
}

impl<T, const SZ: usize, const NB: usize, const NT: usize> InlinePerfectHashTable<T, SZ, NB, NT> {
    /// Creates a new hash table.
    ///
    /// # Panics
    ///
    /// Panics if there are no buckets or no entries, or if there are some tags, but not as many as there are entries.
    pub const fn new_raw(pilots: [u8; NB], tags: [u8; NT], processed_entries: [T; SZ]) -> Self {
        assert!(NB > 0, "number of buckets must be greater than zero");
        assert!(SZ > 0, "number of entries must be greater than zero");
        assert!(NT == 0 || NT == SZ, "number of tags must be zero or match the number of entries");

        Self {
            pilots,
            tags,
            entries: processed_entries,
        }
    }

    /// Returns the index of the only entry which may have the given hash code.
    #[inline]
    #[expect(unsafe_code, reason = "Indices are within bounds by construction")]
    fn candidate(&self, hash_code: u64) -> Option<usize> {
        // SAFETY: Reducing a hash code gives a number which is less than the number of buckets, which isn't zero.
        let pilot = unsafe { *self.pilots.get_unchecked(reduce(hash_code, NB)) };
        let index = select_slot(hash_code, pilot, SZ);

        // SAFETY: Slots are less than the number of entries, and there are as many tags unless there are none.
        if NT > 0 && unsafe { *self.tags.get_unchecked(index) } != tag(hash_code) {
            return None;
        }

        Some(index)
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
    pub(crate) const fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    /// Hash codes for two buckets, which all have different tags. The first two are where one bucket ends and the other
    /// one starts.
    const HASHES: [u64; 5] = [
        0x7FFF_FFFF_FFFF_FFFF,
        0x8000_0000_0000_0000,
        0x8765_4321_0FED_CB03,
        0x9876_5432_10FE_DC04,
        0xFEDC_BA98_7654_3205,
    ];

    /// Not in the table.
    const MISSING: u64 = 0x3456_789A_BCDE_F001;

    fn table<const NT: usize>(tags: impl Fn([u64; 5]) -> [u8; NT]) -> InlinePerfectHashTable<u64, 5, 2, NT> {
        let slot = |hash, pilots: [u8; 2]| select_slot(hash, pilots[reduce(hash, 2)], 5);
        let pilots = (0..=u8::MAX)
            .flat_map(|a| (0..=u8::MAX).map(move |b| [a, b]))
            .filter(|&[a, b]| HASHES[..2].iter().all(|&hash| slot(hash, [a, b]) != slot(hash, [b, a])))
            .find(|&pilots| (0..5).all(|i| HASHES.iter().any(|&hash| slot(hash, pilots) == i)))
            .unwrap();

        let mut entries = HASHES;
        entries.sort_by_key(|&hash| slot(hash, pilots));
        InlinePerfectHashTable::new_raw(pilots, tags(entries), entries)
    }

    fn check<const NT: usize>(mut table: InlinePerfectHashTable<u64, 5, 2, NT>) {
        assert_eq!(table.len(), 5);
        for (index, hash) in table.entries.into_iter().enumerate() {
            assert_eq!(table.find(hash, |&x| x == hash), Some(&hash));
            assert_eq!(table.find_mut(hash, |&x| x == hash), Some(&mut hash.clone()));
            assert_eq!(table.find_index(hash, |&x| x == hash), Some(index));
            assert!(table.contains(hash, |&x| x == hash));

            // a matching hash code isn't enough
            assert_eq!(table.find(hash, |_| false), None);
            assert_eq!(table.find_mut(hash, |_| false), None);
            assert_eq!(table.find_index(hash, |_| false), None);
            assert!(!table.contains(hash, |_| false));
        }

        let copy = table.entries;
        assert_eq!(table.entries_mut(), copy);
    }

    #[test]
    fn finds_all_entries() {
        check(table(|_| []));
        check(table(|entries| entries.map(tag)));
    }

    #[test]
    fn tags_avoid_comparisons() {
        fn comparisons<const NT: usize>(table: &InlinePerfectHashTable<u64, 5, 2, NT>, hash: u64) -> usize {
            let count = Cell::new(0);
            assert!(!table.contains(hash, |_| {
                count.set(count.get() + 1);
                false
            }));
            count.get()
        }

        let untagged = table(|_| []);
        let mut tagged = table(|entries| entries.map(tag));
        for lower_bits in 0..=u64::from(u8::MAX) {
            let hash = (MISSING & !0xFF) | lower_bits;
            let index = untagged.candidate(hash).unwrap();
            let same_tag = tag(untagged.entries[index]) == tag(hash);
            assert_eq!(comparisons(&untagged, hash), 1);
            assert_eq!(comparisons(&tagged, hash), usize::from(same_tag));
            assert_eq!(tagged.find_index(hash, |_| true), same_tag.then_some(index));
            assert_eq!(tagged.find_mut(hash, |_| true).is_some(), same_tag);
        }

        // also when there's only one
        let single = InlinePerfectHashTable::<u64, 1, 1, 1>::new_raw([0], [5], [0]);
        assert_eq!(single.candidate(5), Some(0));
        assert_eq!(single.candidate(6), None);
    }
}
