//! Implementation of hash table.

use alloc::vec;

use crate::analyzers::analyze_hash_codes;
use crate::hash_tables::HashTableSlot;
use crate::traits::{CollectionMagnitude, Len, SmallCollection};

use crate::hash_tables::decl_macros::hash_table_funcs;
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
#[derive(Clone)]
pub(crate) struct HashTable<T, CM = SmallCollection> {
    pub(crate) slots: Box<[HashTableSlot<CM>]>,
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
    pub(crate) fn new(entries: DeduppedVec<T>, hash: impl Fn(&T) -> u64) -> Result<Self, String> {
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

        let mut counts = vec![0usize; num_hash_slots];
        for &hash_code in &hashes {
            #[expect(clippy::cast_possible_truncation, reason = "Truncation ok on 32 bit systems")]
            let slot = (hash_code & mask) as usize;
            counts[slot] += 1;
        }

        let mut slots = Vec::with_capacity(num_hash_slots);
        let mut offsets = Vec::with_capacity(num_hash_slots);
        let mut entry_index = 0;
        for count in counts {
            offsets.push(entry_index);
            #[expect(clippy::panic, reason = "Defensive: entry_index is bounded by entries.len() <= CM::MAX_CAPACITY")]
            {
                slots.push(HashTableSlot::new(
                    CM::try_from(entry_index).unwrap_or_else(|_| panic!("entry_index exceeds collection magnitude")),
                    CM::try_from(entry_index + count).unwrap_or_else(|_| panic!("entry_index + count exceeds collection magnitude")),
                ));
            }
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
        }

        let final_entries: Box<[T]> = positioned.into_iter().flatten().collect();

        Ok(Self {
            mask,
            slots: slots.into_boxed_slice(),
            entries: final_entries,
        })
    }

    hash_table_funcs!();

    #[inline]
    const fn mask(&self) -> u64 {
        self.mask
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(any(feature = "emit", feature = "macros", test))]
    pub(crate) fn has_collisions(&self) -> bool {
        self.slots.iter().any(|slot| {
            let min = crate::traits::cm_to_usize(slot.min_index);
            let max = crate::traits::cm_to_usize(slot.max_index);
            max - min > 1
        })
    }
}

impl<T, CM> Default for HashTable<T, CM>
where
    CM: CollectionMagnitude,
{
    fn default() -> Self {
        Self {
            mask: 0,
            slots: vec![HashTableSlot::new(CM::ZERO, CM::ZERO)].into_boxed_slice(),
            entries: Box::new([]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(table.slots.len(), 16);
        assert_eq!(table.find(2, |&x| x == 2), Some(&2));

        let table = HashTable::<u64, SmallCollection>::with_num_hash_slots(entries(), |&x| x, None).unwrap();
        assert_eq!(table.slots.len(), 4);
    }
}
