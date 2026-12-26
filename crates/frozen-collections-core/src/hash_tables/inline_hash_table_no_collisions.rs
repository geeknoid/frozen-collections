//! Implementation of inline hash table no collisions.

use crate::traits::{CollectionMagnitude, SmallCollection, cm_to_usize};

/// A specialized hash table that stores its entries inline and doesn't tolerate hash collisions.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
///
/// # Type Parameters
///
/// - `T`: The data held in the hash table.
/// - `CM`: The magnitude of the collection.
/// - `SZ`: The number of entries in the hash table.
/// - `NHS`: The number of hash table slots. This must be a power of two.
///
/// This implementation always has a power-of-two number of hash slots. This speeds up
/// lookups by avoiding the need to perform a modulo operation.
#[derive(Clone, Debug)]
pub struct InlineHashTableNoCollisions<T, const SZ: usize, const NHS: usize, CM = SmallCollection> {
    slots: [CM; NHS],
    pub(crate) entries: [T; SZ],
}

impl<T, const SZ: usize, const NHS: usize, CM: CollectionMagnitude> InlineHashTableNoCollisions<T, SZ, NHS, CM> {
    /// Creates a new hash table.
    ///
    /// Slot values use 1-based indexing: 0 means empty, N means `entries[N-1]`.
    ///
    /// # Panics
    ///
    /// Panics if `NHS` is zero or not a power of two, or if any non-zero
    /// slot value exceeds `SZ`.
    pub const fn new_raw(slots: [CM; NHS], processed_entries: [T; SZ]) -> Self {
        assert!(NHS > 0, "number of hash slots must be greater than zero");
        assert!(NHS.is_power_of_two(), "number of hash slots must be a power of two");

        let mut i = 0;
        while i < NHS {
            let v = cm_to_usize(slots[i]);
            assert!(v <= SZ, "slot value exceeds number of entries");
            i += 1;
        }

        Self {
            slots,
            entries: processed_entries,
        }
    }
}

impl<T, const SZ: usize, const NHS: usize, CM> InlineHashTableNoCollisions<T, SZ, NHS, CM>
where
    CM: CollectionMagnitude,
{
    const MASK: u64 = (NHS - 1) as u64;

    #[inline]
    #[expect(unsafe_code, reason = "Masked slot index and pre-validated entry index")]
    pub(crate) fn find(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<&T> {
        #[expect(clippy::cast_possible_truncation, reason = "Truncation on 32 bit systems is fine")]
        let hash_slot_index = (hash_code & Self::MASK) as usize;

        // SAFETY: The hash slot index is guaranteed to be within bounds because of the modulo above
        let index_in_entries: usize = unsafe { (*self.slots.get_unchecked(hash_slot_index)).into() };

        if index_in_entries > 0 {
            // SAFETY: The range is guaranteed to be valid by construction
            let entry = unsafe { self.entries.get_unchecked(index_in_entries - 1) };

            if eq(entry) {
                return Some(entry);
            }
        }

        None
    }

    #[inline]
    #[expect(unsafe_code, reason = "Masked slot index and pre-validated entry index")]
    pub(crate) fn contains(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> bool {
        #[expect(clippy::cast_possible_truncation, reason = "Truncation on 32 bit systems is fine")]
        let hash_slot_index = (hash_code & Self::MASK) as usize;

        // SAFETY: The hash slot index is guaranteed to be within bounds because of the modulo above
        let index_in_entries: usize = unsafe { (*self.slots.get_unchecked(hash_slot_index)).into() };

        if index_in_entries > 0 {
            // SAFETY: The range is guaranteed to be valid by construction
            let entry = unsafe { self.entries.get_unchecked(index_in_entries - 1) };
            return eq(entry);
        }

        false
    }

    #[inline]
    #[expect(unsafe_code, reason = "Masked slot index and pre-validated entry index")]
    pub(crate) fn find_mut(&mut self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<&mut T> {
        #[expect(clippy::cast_possible_truncation, reason = "Truncation on 32 bit systems is fine")]
        let hash_slot_index = (hash_code & Self::MASK) as usize;

        // SAFETY: The hash slot index is guaranteed to be within bounds because of the modulo above
        let index_in_entries: usize = unsafe { (*self.slots.get_unchecked(hash_slot_index)).into() };

        if index_in_entries > 0 {
            // SAFETY: The range is guaranteed to be valid by construction
            let entry = unsafe { self.entries.get_unchecked_mut(index_in_entries - 1) };

            if eq(entry) {
                return Some(entry);
            }
        }

        None
    }

    #[inline]
    #[expect(unsafe_code, reason = "Masked slot index and pre-validated entry index")]
    pub(crate) fn find_index(&self, hash_code: u64, eq: impl Fn(&T) -> bool) -> Option<usize> {
        #[expect(clippy::cast_possible_truncation, reason = "Truncation on 32 bit systems is fine")]
        let hash_slot_index = (hash_code & Self::MASK) as usize;

        // SAFETY: The hash slot index is guaranteed to be within bounds because of the modulo above
        let index_in_entries: usize = unsafe { (*self.slots.get_unchecked(hash_slot_index)).into() };

        if index_in_entries > 0 {
            let idx = index_in_entries - 1;
            // SAFETY: The index is guaranteed to be valid by construction
            let entry = unsafe { self.entries.get_unchecked(idx) };
            if eq(entry) {
                return Some(idx);
            }
        }

        None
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

    #[test]
    fn contains_returns_false_for_empty_slot() {
        // 2 entries, 4 slots (power-of-two). Slots at indices 2 and 3 are empty (0).
        let table: InlineHashTableNoCollisions<i32, 2, 4, SmallCollection> = InlineHashTableNoCollisions::new_raw([1, 2, 0, 0], [10, 20]);

        // Hash code 0 → slot 0 → entry index 1 → entries[0] = 10
        assert!(table.contains(0, |e| *e == 10));
        // Hash code 1 → slot 1 → entry index 2 → entries[1] = 20
        assert!(table.contains(1, |e| *e == 20));
        // Hash codes >= NHS wrap modulo NHS via Self::MASK (NHS - 1 == 3)
        assert_eq!(table.find(4, |e| *e == 10), Some(&10));
        assert_eq!(table.find(5, |e| *e == 20), Some(&20));
        // Hash code 2 → slot 2 → entry index 0 → empty, must return false
        assert!(!table.contains(2, |_| true));
        // Hash code 3 → slot 3 → entry index 0 → empty, must return false
        assert!(!table.contains(3, |_| true));

        // Occupied slot where predicate matches returns exact 0-based entry index
        assert_eq!(table.find_index(0, |e| *e == 10), Some(0));
        assert_eq!(table.find_index(1, |e| *e == 20), Some(1));

        // Occupied slot where predicate matches or does not match for find_mut and find_index
        let mut table = table;
        assert_eq!(table.find_mut(0, |e| *e == 10), Some(&mut 10));
        assert_eq!(table.find_mut(1, |e| *e == 20), Some(&mut 20));
        assert!(table.find_mut(0, |e| *e == 999).is_none());
        assert!(table.find_mut(2, |_| true).is_none());
        assert!(table.find_index(0, |e| *e == 999).is_none());
        assert!(table.find_index(2, |_| true).is_none());
    }

    #[test]
    #[should_panic(expected = "slot value exceeds number of entries")]
    fn new_raw_panics_on_slot_value_exceeding_entries() {
        // Slot value 3 exceeds SZ=2
        let _table: InlineHashTableNoCollisions<i32, 2, 4, SmallCollection> = InlineHashTableNoCollisions::new_raw([1, 3, 0, 0], [10, 20]);
    }

    #[test]
    #[should_panic(expected = "number of hash slots must be greater than zero")]
    fn new_raw_panics_on_zero_hash_slots() {
        let _table: InlineHashTableNoCollisions<i32, 0, 0, SmallCollection> = InlineHashTableNoCollisions::new_raw([], []);
    }

    #[test]
    #[should_panic(expected = "number of hash slots must be a power of two")]
    fn new_raw_panics_on_non_power_of_two_hash_slots() {
        let _table: InlineHashTableNoCollisions<i32, 2, 3, SmallCollection> = InlineHashTableNoCollisions::new_raw([1, 2, 0], [10, 20]);
    }
}
