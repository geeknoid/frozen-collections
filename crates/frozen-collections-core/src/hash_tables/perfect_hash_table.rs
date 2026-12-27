use crate::hash_tables::pilots::{FREE, find_pilots, reduce, select_slot, tag};
use crate::traits::{CollectionMagnitude, SmallCollection, cm_to_usize};
use crate::utils::DeduppedVec;
use alloc::vec;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::MediumCollection;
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

    #[test]
    fn gives_up_when_it_should() {
        assert!(table([], |&x| mix(x)).is_none(), "no entries");
        assert!(table(0..100, |&x| x).is_none(), "everything in the same bucket");
        assert!(table(0..100, |&x| mix(x / 2)).is_none(), "duplicate hash codes");
        assert!(table(0..8, |_| 0).is_none(), "constant hash codes");
    }
}
