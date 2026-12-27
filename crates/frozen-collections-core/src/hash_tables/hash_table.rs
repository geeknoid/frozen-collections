use alloc::vec;
use core::ops::Range;

use crate::analyzers::analyze_hash_codes;
#[cfg(any(feature = "emit", feature = "macros"))]
use crate::hash_tables::HashTableSlot;
use crate::hash_tables::filtered_slot::FilteredSlot;
use crate::traits::{CollectionMagnitude, Len, SmallCollection};

use crate::utils::DeduppedVec;
#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::string::String, alloc::string::ToString, alloc::vec::Vec};

/// A general-purpose hash table.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
///
/// The `CM` type parameter is the collection magnitude, which
/// determines the maximum number of entries that can be stored in the hash table.
///
/// This implementation always has a power-of-two number of hash slots. This speeds up
/// lookups by avoiding the need to perform a modulo operation.
pub(crate) struct HashTable<T, CM = SmallCollection> {
    // One more than the number of hash slots, since every slot relies on the next one.
    slots: Box<[FilteredSlot<CM>]>,
    pub(crate) entries: Box<[T]>,
    mask: u64,
}

impl<T, CM> HashTable<T, CM>
where
    CM: CollectionMagnitude,
{
    /// Creates a new hash table.
    ///
    /// This function assumes that there are no duplicates in the input vector.
    #[cfg(test)]
    pub(super) fn new(entries: DeduppedVec<T>, hash: impl Fn(&T) -> u64) -> Result<Self, String> {
        Self::with_num_hash_slots(entries, hash, None)
    }

    /// Creates a new hash table with a specific number of hash slots, or with a suitable number if `None`.
    ///
    /// This function assumes that there are no duplicates in the input vector.
    pub(crate) fn with_num_hash_slots(
        entries: DeduppedVec<T>,
        hash: impl Fn(&T) -> u64,
        num_hash_slots: Option<usize>,
    ) -> Result<Self, String> {
        if entries.is_empty() {
            return Ok(Self::default());
        } else if entries.len() > CM::MAX_CAPACITY {
            return Err("too many entries for the selected collection magnitude".to_string());
        }

        let hashes: Vec<u64> = entries.iter().map(&hash).collect();
        let num_hash_slots = num_hash_slots.unwrap_or_else(|| analyze_hash_codes(hashes.iter().copied()).num_hash_slots);
        debug_assert!(num_hash_slots.is_power_of_two(), "num_hash_slots must be a power of two");
        let mask = (num_hash_slots as u64) - 1;

        // the extra slot stays empty, and marks the end of the last slot's entries
        let mut counts = vec![0usize; num_hash_slots + 1];
        for &hash_code in &hashes {
            #[expect(clippy::cast_possible_truncation, reason = "Truncation ok on 32 bit systems")]
            let slot = (hash_code & mask) as usize;
            counts[slot] += 1;
        }

        let mut slots = Vec::with_capacity(counts.len());
        let mut offsets = Vec::with_capacity(counts.len());
        let mut entry_index = 0;
        for count in counts {
            offsets.push(entry_index);
            slots.push(FilteredSlot::new(Self::to_index(entry_index)));
            entry_index += count;
        }

        let entries = entries.into_vec();
        // #[gamma::skip(range.exclusive_to_inclusive, tag = "equivalent", reason = "An extra trailing None is discarded by flatten() when building final_entries")]
        let mut positioned: Vec<Option<T>> = (0..entries.len()).map(|_| None).collect();
        for (entry, hash_code) in entries.into_iter().zip(hashes) {
            #[expect(clippy::cast_possible_truncation, reason = "Truncation ok on 32 bit systems")]
            let slot = (hash_code & mask) as usize;
            positioned[offsets[slot]] = Some(entry);
            offsets[slot] += 1;
            slots[slot].add(hash_code);
        }

        let final_entries: Box<[T]> = positioned.into_iter().flatten().collect();

        Ok(Self {
            mask,
            slots: slots.into_boxed_slice(),
            entries: final_entries,
        })
    }

    #[expect(clippy::panic, reason = "Defensive: entry_index is bounded by entries.len() <= CM::MAX_CAPACITY")]
    fn to_index(entry_index: usize) -> CM {
        CM::try_from(entry_index).unwrap_or_else(|_| panic!("entry_index exceeds collection magnitude"))
    }

    /// Returns the indices of the entries which may have the given hash code.
    #[inline]
    #[expect(unsafe_code, reason = "Masked slot index")]
    fn candidates(&self, hash_code: u64) -> Option<Range<usize>> {
        #[expect(clippy::cast_possible_truncation, reason = "Truncation ok on 32 bit systems")]
        let hash_slot_index = (hash_code & self.mask) as usize;

        // SAFETY: The hash slot index is guaranteed to be within bounds because of the masking above
        let hash_slot = unsafe { self.slots.get_unchecked(hash_slot_index) };
        if !hash_slot.may_contain(hash_code) {
            return None;
        }

        // SAFETY: There's one more slot than can be selected by the mask
        let next_slot = unsafe { self.slots.get_unchecked(hash_slot_index + 1) };
        Some(hash_slot.first_index()..next_slot.first_index())
    }

    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated slice range")]
    pub(crate) fn find(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<&T> {
        let range = self.candidates(hash_code)?;

        // SAFETY: The range is guaranteed to be within bounds by construction
        let entries = unsafe { self.entries.get_unchecked(range) };
        entries.iter().find(|entry| eq(entry))
    }

    #[inline]
    pub(crate) fn contains(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> bool {
        self.find(hash_code, eq).is_some()
    }

    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated slice range")]
    pub(crate) fn find_mut(&mut self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<&mut T> {
        let range = self.candidates(hash_code)?;

        // SAFETY: The range is guaranteed to be within bounds by construction
        let entries = unsafe { self.entries.get_unchecked_mut(range) };
        entries.iter_mut().find(|entry| eq(entry))
    }

    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated slice range")]
    pub(crate) fn find_index(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<usize> {
        let range = self.candidates(hash_code)?;
        let first = range.start;

        // SAFETY: The range is guaranteed to be within bounds by construction
        let entries = unsafe { self.entries.get_unchecked(range) };
        for (offset, entry) in entries.iter().enumerate() {
            if eq(entry) {
                return Some(first + offset);
            }
        }

        None
    }

    #[inline]
    pub(crate) const fn entries_mut(&mut self) -> &mut [T] {
        &mut self.entries
    }

    #[cfg(test)]
    pub(crate) fn num_hash_slots(&self) -> usize {
        self.slots.len() - 1
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(any(feature = "emit", feature = "macros", test))]
    pub(crate) fn has_collisions(&self) -> bool {
        self.slots
            .iter()
            .zip(self.slots.iter().skip(1))
            .any(|(slot, next_slot)| next_slot.first_index() - slot.first_index() > 1)
    }

    /// Returns whether so many entries share a slot that successful lookups look at more than two entries on average.
    ///
    /// This doesn't happen with a decent hash function, even in a table which is completely full.
    pub(crate) fn has_clumps(&self) -> bool {
        // this doesn't fit in 32 bits when all the entries of a large collection end up in the same slot
        let extra_comparisons: u64 = self
            .slots
            .iter()
            .zip(self.slots.iter().skip(1))
            .map(|(slot, next_slot)| (next_slot.first_index() - slot.first_index()) as u64)
            .map(|count| count * count.saturating_sub(1) / 2)
            .sum();

        extra_comparisons > self.entries.len() as u64
    }

    /// Returns whether so many entries share a single slot that somebody may have picked them on purpose.
    ///
    /// Even with billions of entries, it's very unlikely for a decent hash function to get there.
    pub(crate) fn has_long_slots(&self) -> bool {
        const MAX_ENTRIES_PER_SLOT: usize = 16;

        self.slots
            .iter()
            .zip(self.slots.iter().skip(1))
            .any(|(slot, next_slot)| next_slot.first_index() - slot.first_index() > MAX_ENTRIES_PER_SLOT)
    }

    /// The slots in the form used by inline hash tables.
    #[cfg(any(feature = "emit", feature = "macros"))]
    pub(crate) fn inline_slots(&self) -> Vec<HashTableSlot<CM>> {
        self.slots
            .iter()
            .zip(self.slots.iter().skip(1))
            .map(|(slot, next_slot)| HashTableSlot::new(Self::to_index(slot.first_index()), Self::to_index(next_slot.first_index())))
            .collect()
    }
}

impl<T, CM> Clone for HashTable<T, CM>
where
    T: Clone,
    CM: CollectionMagnitude,
{
    fn clone(&self) -> Self {
        Self {
            slots: self.slots.clone(),
            entries: self.entries.clone(),
            mask: self.mask,
        }
    }
}

impl<T, CM> Default for HashTable<T, CM>
where
    CM: CollectionMagnitude,
{
    fn default() -> Self {
        Self {
            mask: 0,
            slots: vec![FilteredSlot::new(CM::ZERO); 2].into_boxed_slice(),
            entries: Box::new([]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::MediumCollection;

    #[test]
    fn new_rejects_excess_entries_with_exact_error() {
        let entries = DeduppedVec::using_eq((0..=u16::from(SmallCollection::MAX)).collect(), |a, b| a == b);
        let result = HashTable::<u16, SmallCollection>::new(entries, |&x| u64::from(x));
        assert_eq!(
            result.err().as_deref(),
            Some("too many entries for the selected collection magnitude")
        );
    }

    #[cfg(any(feature = "emit", feature = "macros"))]
    #[test]
    fn has_collisions_distinguishes_colliding_and_unique_tables() {
        // 3 distinct hashes in 4 slots -> slots have counts 1, 1, 1, 0 (no collisions, includes empty slot)
        let no_collision_entries = DeduppedVec::using_eq(vec![0u64, 1, 2], |a, b| a == b);
        let no_collision_table = HashTable::<u64, SmallCollection>::new(no_collision_entries, |&x| x).unwrap();
        assert!(!no_collision_table.has_collisions());

        // 2 entries share hash 0 and 1 entry has hash 1 -> one colliding slot (count 2) and non-colliding slots
        let colliding_entries = DeduppedVec::using_eq(vec![(0u64, 'a'), (0u64, 'b'), (1u64, 'c')], |a, b| a == b);
        let colliding_table = HashTable::<(u64, char), SmallCollection>::new(colliding_entries, |&(h, _)| h).unwrap();
        assert!(colliding_table.has_collisions());
    }

    #[test]
    fn with_num_hash_slots_honors_the_requested_size() {
        let entries = || DeduppedVec::using_eq(vec![0u64, 1, 2], |a, b| a == b);
        let table = HashTable::<u64, SmallCollection>::with_num_hash_slots(entries(), |&x| x, Some(16)).unwrap();
        assert_eq!(table.num_hash_slots(), 16);
        assert_eq!(table.find(2, |&x| x == 2), Some(&2));

        let table = HashTable::<u64, SmallCollection>::with_num_hash_slots(entries(), |&x| x, None).unwrap();
        assert_eq!(table.num_hash_slots(), 4);
    }

    #[test]
    fn finds_entries_with_and_without_collisions() {
        for num_hash_slots in [1, 4, 64] {
            let entries = DeduppedVec::using_eq((0..40_u64).map(|x| x * 3).collect(), |a, b| a == b);
            let mut table = HashTable::<u64, SmallCollection>::with_num_hash_slots(entries, |&x| x, Some(num_hash_slots)).unwrap();

            for key in 0..130 {
                let expected = (key % 3 == 0 && key < 120).then_some(key);
                assert_eq!(table.find(key, |&x| x == key).copied(), expected);
                assert_eq!(table.find_mut(key, |&x| x == key).copied(), expected);
                assert_eq!(table.find_index(key, |&x| x == key).map(|i| table.entries[i]), expected);
                assert_eq!(table.contains(key, |&x| x == key), expected.is_some());
            }
        }
    }

    #[test]
    fn skips_entries_which_cannot_match() {
        // everything shares a single slot, so only the filter can tell hash codes apart
        let entries = DeduppedVec::using_eq(vec![5_u64], |a, b| a == b);
        let table = HashTable::<u64, SmallCollection>::with_num_hash_slots(entries, |&x| x, Some(1)).unwrap();

        let compared = (0..800).filter(|&hash_code| table.contains(hash_code, |_| true)).count();
        assert!((80..120).contains(&compared), "{compared}");
    }

    #[test]
    fn default_and_cloned_tables() {
        let table = HashTable::<u64, SmallCollection>::default();
        assert_eq!(table.num_hash_slots(), 1);
        assert_eq!(table.find(0, |_| true), None);

        let entries = DeduppedVec::using_eq(vec![1_u64, 2, 3], |a, b| a == b);
        let original = HashTable::<u64, SmallCollection>::new(entries, |&x| x).unwrap();
        let table = original.clone();
        assert_eq!(table.len(), original.len());
        assert_eq!(table.find(2, |&x| x == 2), Some(&2));
        assert_eq!(table.find(7, |&x| x == 7), None);
    }

    #[cfg(any(feature = "emit", feature = "macros"))]
    #[test]
    fn inline_slots_cover_all_entries() {
        let entries = DeduppedVec::using_eq(vec![0_u64, 1, 5, 3], |a, b| a == b);
        let table = HashTable::<u64, SmallCollection>::with_num_hash_slots(entries, |&x| x, Some(4)).unwrap();
        let ranges: Vec<_> = table.inline_slots().iter().map(|slot| (slot.min_index, slot.max_index)).collect();
        assert_eq!(ranges, [(0, 1), (1, 3), (3, 3), (3, 4)]);
    }

    #[test]
    fn has_clumps_when_too_many_entries_share_slots() {
        let has_clumps = |len: u64, num_hash_slots| {
            let entries = DeduppedVec::using_eq((0..len).collect(), |a, b| a == b);
            HashTable::<u64, SmallCollection>::with_num_hash_slots(entries, |&x| x, Some(num_hash_slots))
                .unwrap()
                .has_clumps()
        };

        // finding the entries in a slot takes 1 comparison for the first one, 2 for the second one, and so on
        assert!(!has_clumps(0, 1));
        assert!(!has_clumps(3, 1), "2 comparisons on average");
        assert!(has_clumps(4, 1), "2.5 comparisons on average");
        assert!(!has_clumps(12, 4));
        assert!(has_clumps(16, 4));
        assert!(!has_clumps(16, 16));
    }

    #[test]
    fn has_long_slots_when_a_single_slot_is_overused() {
        let has_long_slots = |shared: u64| {
            let codes = (0..shared).map(|i| i * 1024).chain(1..1000).collect();
            let table = HashTable::<u64, MediumCollection>::new(DeduppedVec::using_eq(codes, |a, b| a == b), |&x| x).unwrap();
            assert!(!table.has_clumps());
            table.has_long_slots()
        };

        assert!(!has_long_slots(1));
        assert!(!has_long_slots(16));
        assert!(has_long_slots(17));
    }
}
