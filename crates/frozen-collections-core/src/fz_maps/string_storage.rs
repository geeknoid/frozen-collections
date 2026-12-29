use crate::DefaultBuildHasher;
use crate::hash_tables::{Compact, PackedIndex, StringIndex, reorder};
use crate::maps::{IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut};
use crate::utils::{CaseSensitive, DeduppedVec, LetterCase};
use core::hash::BuildHasher;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

/// The entries of a map with string keys, along with the means to find them.
#[derive(Clone)]
pub(super) enum StringStorage<K, V, BH, C = CaseSensitive> {
    /// Keeps the values next to copies of the keys, for short keys and small values. This way, lookups which find something only need
    /// to read a single slot. There are as many keys as slots.
    Compact(PackedIndex<Compact, V, C>, Box<[K]>),

    /// The index was created for these very entries.
    Pairs(StringIndex<BH, C>, Box<[(K, V)]>),
}

/// The size in bytes of the largest values which are kept next to copies of the keys.
///
/// With larger ones, keys would be too far apart, which slows down lookups which don't find anything.
const MAX_COMPACT_VALUE_SIZE: usize = 32;

/// Keeps the last entry for each key.
fn remove_duplicates<K, V, C>(entries: Vec<(K, V)>) -> DeduppedVec<(K, V)>
where
    K: AsRef<str>,
    C: LetterCase,
{
    fn key<K: AsRef<str>, V>(entry: &(K, V)) -> &[u8] {
        entry.0.as_ref().as_bytes()
    }

    // sorted keys are common, and it's cheap to find out
    // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "this just avoids needless work")]
    // #[gamma::skip(relational.lt_to_gt, tag = "equivalent", reason = "there are no duplicates in strictly descending order either")]
    if entries.is_sorted_by(|x, y| C::cmp(key(x), key(y)).is_lt()) {
        return DeduppedVec::from_unique(entries);
    }

    // This takes forever with a hasher of poor quality, so don't use the one we got from the caller.
    let bh = DefaultBuildHasher::default();
    DeduppedVec::using_hash(entries, |x| C::hash(&bh, key(x)), |x, y| C::eq(key(x), key(y)))
}

impl<K, V, BH, C: LetterCase> StringStorage<K, V, BH, C> {
    /// Keeps the last entry for each key.
    pub(super) fn new(entries: Vec<(K, V)>, bh: BH) -> Self
    where
        BH: BuildHasher,
        K: AsRef<str>,
    {
        let mut entries = remove_duplicates::<_, _, C>(entries).into_vec();
        if size_of::<V>() <= MAX_COMPACT_VALUE_SIZE {
            match PackedIndex::with_keys(entries, |key| key.as_ref().as_bytes()) {
                Ok((index, keys)) => {
                    return Self::Compact(index, keys);
                }
                Err(unsuitable) => entries = unsuitable,
            }
        }

        let keys: Vec<&[u8]> = entries.iter().map(|x| x.0.as_ref().as_bytes()).collect();
        let (index, order) = StringIndex::new(&keys, bh);
        let entries = match order {
            Some(order) => reorder(entries, &order),
            None => entries.into_boxed_slice(),
        };
        Self::Pairs(index, entries)
    }

    /// Returns the slots, or nothing if the map uses pairs.
    pub(super) const fn slots_mut(&mut self) -> &mut [([u64; 2], V)] {
        match self {
            Self::Compact(index, _) => index.slots_mut(),
            Self::Pairs(..) => &mut [],
        }
    }

    /// Returns the entries, or nothing if the map uses slots.
    pub(super) fn pairs_mut(&mut self) -> &mut [(K, V)] {
        match self {
            Self::Compact(..) => &mut [],
            Self::Pairs(_, entries) => entries,
        }
    }

    /// Returns the index of the given key, which is less than the number of entries.
    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    pub(super) fn find_index_with(&self, key: &[u8], eq: impl Fn(&K) -> bool) -> Option<usize>
    where
        BH: BuildHasher,
    {
        match self {
            Self::Compact(index, _) => index.find::<false>(key),

            // SAFETY: The index was created for these very entries, so it only knows about valid indices.
            Self::Pairs(index, entries) => index.find_rare::<false, _>(key, |i| eq(unsafe { &entries.get_unchecked(i).0 }), |i| i),
        }
    }

    /// Passes the entry with the given key to a function.
    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    pub(super) fn find_with<'a, const UNLIKELY: bool, R>(
        &'a self,
        key: &[u8],
        eq: impl Fn(&K) -> bool,
        func: impl FnOnce(Option<(&'a K, &'a V)>) -> R,
    ) -> R
    where
        BH: BuildHasher,
    {
        match self {
            Self::Compact(index, keys) => {
                // SAFETY: The index only returns indices of slots.
                let slot = |i| unsafe { index.slots().get_unchecked(i) };

                // SAFETY: There are as many keys as slots.
                let stored = |i| unsafe { keys.get_unchecked(i) };
                func(index.find::<UNLIKELY>(key).map(|i| (stored(i), &slot(i).1)))
            }
            Self::Pairs(index, entries) => {
                // SAFETY: The index was created for these very entries, so it only knows about valid indices.
                let entry = |i: usize| unsafe { entries.get_unchecked(i) };
                let eq = |i| eq(&entry(i).0);
                let func = |i: Option<usize>| {
                    func(i.map(|i| {
                        let entry = entry(i);
                        (&entry.0, &entry.1)
                    }))
                };

                // With large values, this is where most maps end up.
                // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "This only affects performance")]
                // #[gamma::skip(cond.always_true, tag = "equivalent", reason = "This only affects performance")]
                // #[gamma::skip(cond.negate, tag = "equivalent", reason = "This only affects performance")]
                // #[gamma::skip(relational.gt_to_ge, tag = "equivalent", reason = "This only affects performance")]
                // #[gamma::skip(relational.gt_to_lt, tag = "equivalent", reason = "This only affects performance")]
                if size_of::<V>() > MAX_COMPACT_VALUE_SIZE {
                    index.find::<UNLIKELY, _>(key, eq, func)
                } else {
                    index.find_rare::<UNLIKELY, _>(key, eq, func)
                }
            }
        }
    }

    #[inline]
    pub(super) fn contains_with<const UNLIKELY: bool>(&self, key: &[u8], eq: impl Fn(&K) -> bool) -> bool
    where
        BH: BuildHasher,
    {
        match self {
            Self::Compact(index, _) => index.contains::<UNLIKELY>(key),
            Self::Pairs(..) => self.find_with::<UNLIKELY, _>(key, eq, |entry| entry.is_some()),
        }
    }

    /// Returns the value at an index which comes from `find_index_with`.
    #[inline]
    #[expect(unsafe_code, reason = "Pre-validated entry index")]
    pub(super) fn value_mut(&mut self, index: usize) -> &mut V {
        match self {
            // SAFETY: The index is less than the number of slots.
            Self::Compact(slots, _) => &mut unsafe { slots.slots_mut().get_unchecked_mut(index) }.1,

            // SAFETY: The index is less than the number of entries.
            Self::Pairs(_, entries) => &mut unsafe { entries.get_unchecked_mut(index) }.1,
        }
    }

    #[must_use]
    pub(super) fn iter(&self) -> Iter<'_, K, V> {
        match self {
            Self::Compact(index, keys) => Iter::slots(keys, index.slots()),
            Self::Pairs(_, entries) => Iter::new(entries),
        }
    }

    #[must_use]
    pub(super) fn iter_mut(&mut self) -> IterMut<'_, K, V> {
        match self {
            Self::Compact(index, keys) => IterMut::slots(keys, index.slots_mut()),
            Self::Pairs(_, entries) => IterMut::new(entries),
        }
    }

    #[must_use]
    pub(super) fn into_iter(self) -> IntoIter<K, V> {
        match self {
            Self::Compact(index, keys) => IntoIter::slots(keys, index.into_slots()),
            Self::Pairs(_, entries) => IntoIter::new(entries),
        }
    }

    #[must_use]
    pub(super) fn keys(&self) -> Keys<'_, K, V> {
        match self {
            Self::Compact(_, keys) => Keys::split(keys),
            Self::Pairs(_, entries) => Keys::new(entries),
        }
    }

    #[must_use]
    pub(super) fn into_keys(self) -> IntoKeys<K, V> {
        match self {
            Self::Compact(_, keys) => IntoKeys::split(keys),
            Self::Pairs(_, entries) => IntoKeys::new(entries),
        }
    }

    #[must_use]
    pub(super) fn values(&self) -> Values<'_, K, V> {
        match self {
            Self::Compact(index, _) => Values::slots(index.slots()),
            Self::Pairs(_, entries) => Values::new(entries),
        }
    }

    #[must_use]
    pub(super) fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        match self {
            Self::Compact(index, _) => ValuesMut::slots(index.slots_mut()),
            Self::Pairs(_, entries) => ValuesMut::new(entries),
        }
    }

    #[must_use]
    pub(super) fn into_values(self) -> IntoValues<K, V> {
        match self {
            Self::Compact(index, _) => IntoValues::slots(index.into_slots()),
            Self::Pairs(_, entries) => IntoValues::new(entries),
        }
    }

    #[inline]
    #[must_use]
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Compact(_, keys) => keys.len(),
            Self::Pairs(_, entries) => entries.len(),
        }
    }
}

impl<K, V, BH, C: LetterCase> Default for StringStorage<K, V, BH, C> {
    fn default() -> Self {
        Self::Pairs(StringIndex::default(), Box::default())
    }
}
