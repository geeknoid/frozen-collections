//! Implementation of filtered slot.

use crate::traits::{CollectionMagnitude, cm_to_usize};

/// An individual slot in a runtime hash table.
///
/// Entries are grouped by slot, so a slot's entries end where those of the next slot start. Relying on this
/// makes room for a filter, which shows that most missing keys are missing without looking at any entries.
///
/// This is packed so that the filter doesn't introduce any padding.
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub(crate) struct FilteredSlot<CM> {
    first_index: CM,
    filter: u8,
}

impl<CM> FilteredSlot<CM>
where
    CM: CollectionMagnitude,
{
    /// Creates a new slot, whose entries start at the given index.
    pub(crate) const fn new(first_index: CM) -> Self {
        Self { first_index, filter: 0 }
    }

    /// The index of the first entry in this slot.
    #[inline]
    pub(crate) const fn first_index(&self) -> usize {
        cm_to_usize(self.first_index)
    }

    /// Records that this slot has an entry with the given hash code.
    pub(crate) const fn add(&mut self, hash_code: u64) {
        self.filter |= flag(hash_code);
    }

    /// Returns `false` if there's definitely no entry with the given hash code in this slot.
    #[inline]
    pub(crate) const fn may_contain(&self, hash_code: u64) -> bool {
        self.filter & flag(hash_code) != 0
    }
}

/// Picks one of the 8 flags in a filter.
///
/// All entries in a slot have the same low bits in their hash codes, and some hash codes only have interesting low bits.
/// The multiplication lets all bits have a say.
#[inline]
const fn flag(hash_code: u64) -> u8 {
    1 << (hash_code.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 61)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::{LargeCollection, MediumCollection, SmallCollection};

    #[test]
    fn slots_have_no_padding() {
        assert_eq!(size_of::<FilteredSlot<SmallCollection>>(), 2);
        assert_eq!(size_of::<FilteredSlot<MediumCollection>>(), 3);
        assert_eq!(size_of::<FilteredSlot<LargeCollection>>(), 5);
    }

    #[test]
    fn empty_slots_contain_nothing() {
        let slot = FilteredSlot::<MediumCollection>::new(1234);
        assert_eq!(slot.first_index(), 1234);
        assert!((0..100).all(|hash_code| !slot.may_contain(hash_code)));
    }

    #[test]
    fn filters_out_most_hash_codes() {
        // whichever bits differ between hash codes, about 1 in 8 hash codes should share a flag
        for shift in [0, 8, 32, 48] {
            let mut slot = FilteredSlot::<SmallCollection>::new(0);
            slot.add(3 << shift);
            assert!(slot.may_contain(3 << shift));

            let matches = (0..8000_u64).filter(|x| slot.may_contain(x << shift)).count();
            assert!((800..1200).contains(&matches), "shift={shift}, matches={matches}");
        }
    }

    #[test]
    fn remembers_all_hash_codes() {
        let mut slot = FilteredSlot::<LargeCollection>::new(7);
        for hash_code in 0..50 {
            slot.add(hash_code);
            assert!((0..=hash_code).all(|x| slot.may_contain(x)));
        }

        assert_eq!(slot.first_index(), 7);
    }
}
