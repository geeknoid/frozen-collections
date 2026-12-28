use crate::hash_tables::perfect_hash_table::{tag, tags};
use crate::hash_tables::{Displacements, reorder};
use crate::hashers::BytesHasher;
use crate::utils::{CaseSensitive, LetterCase, branch, out_of_line, read_8_to_32, read_bytes};
use core::hash::BuildHasher;
use core::marker::PhantomData;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::vec::Vec};

/// The size of the pieces of keys which get hashed.
const WORD_LEN: usize = 8;

/// The length in bytes of the longest strings which fit in [`Packed`].
const MAX_PACKED_LEN: usize = 16;

/// The length in bytes of the longest strings which fit in [`Compact`].
const MAX_COMPACT_LEN: usize = 15;

/// The length in bytes of the longest strings which fit in [`WidePacked`].
const MAX_WIDE_PACKED_LEN: usize = 32;

/// With more keys than this, copies of longer strings take up too much of the cache to be worth it.
const MAX_WIDE_PACKED_KEYS: usize = 1 << 15;

/// With fewer short strings than this, their copies are sure to be in the cache, so there's no need for tags.
const MIN_TAGGED_LEN: usize = 1 << 15;

/// Two large odd numbers. Reading them from an index takes fewer instructions than making them from scratch.
const MULTIPLIERS: [u64; 2] = [0x9E37_79B9_7F4A_7C15, 0xBF58_476D_1CE4_E5B9];

/// Four large numbers.
///
/// In shorter keys, some of the words are the same, which amounts to adding up their multipliers. The more often a sum can be divided
/// by two, the more of the upper bits of such words get lost. These numbers are picked such that the first and last two of them, as well
/// as all four, only lose the uppermost bit at most. There are no two valid strings which only differ by that.
const WIDE_MULTIPLIERS: [u64; 4] = [MULTIPLIERS[0], 0xD134_2543_DE82_EF96, 0x94D0_49BB_1331_11EB, 0xC4CE_B9FE_1A85_EC53];

/// Finds the indices of strings.
///
#[doc = include_str!("../doc_snippets/private_api_warning.md")]
#[derive(Clone)]
pub(crate) enum StringIndex<BH, C = CaseSensitive> {
    /// All keys are short enough to be packed.
    Packed(PackedIndex<Packed, (), C>),

    /// Like `Packed`, but for somewhat longer keys.
    WidePacked(PackedIndex<WidePacked, (), C>),

    /// Hashes two words taken from each key.
    Words(TaggedIndex, WordsHasher),

    /// Hashes whole keys using the caller's hasher.
    Whole(TaggedIndex, BytesHasher<BH>),

    /// Hashes whole keys using our own hasher, since the caller's one is bad.
    Rehashed(TaggedIndex, BytesHasher),

    /// Not even that works, which hardly ever happens. Contains hash codes in ascending order, and the matching indices.
    Sorted(Box<[(u64, usize)]>, BytesHasher),
}

/// Finds entries by their hash code.
#[derive(Clone)]
pub(crate) struct TaggedIndex {
    displacements: Displacements,

    /// Part of the hash code of each entry.
    tags: Box<[u8]>,
}

impl TaggedIndex {
    fn new(hash_codes: &[u64]) -> Option<(Self, Vec<u32>)> {
        let (displacements, order) = Displacements::new(hash_codes)?;
        let tags = tags(hash_codes, &order);
        Some((Self { displacements, tags }, order))
    }

    #[inline]
    #[expect(unsafe_code, reason = "Indices are within bounds by construction")]
    fn find(&self, hash_code: u64, eq: impl Fn(usize) -> bool) -> Option<usize> {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        let index = self.displacements.index(hash_code);

        // SAFETY: There are as many tags as hash codes
        // #[gamma::skip(cond.always_false, tag = "equivalent", reason = "This just avoids needless comparisons")]
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close lead to the same entry")]
        if unsafe { *self.tags.get_unchecked(index) } != tag(hash_code) {
            return None;
        }

        branch(eq(index), index)
    }
}

impl<BH, C> StringIndex<BH, C>
where
    BH: BuildHasher,
    C: LetterCase,
{
    /// Creates an index for keys which are all different.
    ///
    /// Also returns the original positions of the keys in their new order, or `None` if they stay where they are.
    pub(crate) fn new(keys: &[&[u8]], bh: BH) -> (Self, Option<Vec<u32>>) {
        if keys.is_empty() {
            return (Self::default(), None);
        }

        if let Some((index, order)) = PackedIndex::new(keys) {
            return (Self::Packed(index), Some(order));
        }

        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "This only affects performance")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "This only affects performance")]
        if keys.len() <= MAX_WIDE_PACKED_KEYS
            && let Some((index, order)) = PackedIndex::new(keys)
        {
            return (Self::WidePacked(index), Some(order));
        }

        if let Some((index, hasher, order)) = WordsHasher::with_index::<C>(keys) {
            return (Self::Words(index, hasher), Some(order));
        }

        let hasher = BytesHasher::new(bh);
        if let Some((index, order)) = Self::with_hasher(keys, &hasher) {
            return (Self::Whole(index, hasher), Some(order));
        }

        let hasher = <BytesHasher>::default();
        if let Some((index, order)) = Self::with_hasher(keys, &hasher) {
            return (Self::Rehashed(index, hasher), Some(order));
        }

        (Self::sorted(keys, hasher), None)
    }

    fn with_hasher(keys: &[&[u8]], hasher: &BytesHasher<impl BuildHasher>) -> Option<(TaggedIndex, Vec<u32>)> {
        let hash_codes: Vec<u64> = keys.iter().map(|key| hasher.hash_with::<C>(key)).collect();
        TaggedIndex::new(&hash_codes)
    }

    fn sorted(keys: &[&[u8]], hasher: BytesHasher) -> Self {
        let mut hash_codes: Vec<(u64, usize)> = keys.iter().enumerate().map(|(i, key)| (hasher.hash_with::<C>(key), i)).collect();
        hash_codes.sort_unstable();
        Self::Sorted(hash_codes.into_boxed_slice(), hasher)
    }

    /// Looks for the given key and passes its index to `func`, or `None` if the key isn't there.
    ///
    /// `eq` returns whether the key is the same as the one at some index, which is always the index of one of the keys.
    ///
    /// Taking a function makes it possible to finish the job out of line for long keys. Comparing those involves calls, which would
    /// also slow down the other lookups if they were done here.
    #[inline]
    pub(crate) fn find<const UNLIKELY: bool, R>(&self, key: &[u8], eq: impl Fn(usize) -> bool, func: impl FnOnce(Option<usize>) -> R) -> R {
        // #[gamma::skip(match_arm.never_matches, tag = "equivalent", reason = "find_rare returns the same results, only slower")]
        match self {
            Self::Packed(index) => func(index.find::<UNLIKELY>(key)),
            _ => self.find_rare::<UNLIKELY, R>(key, eq, func),
        }
    }

    /// Like `find`, but keeps the caller small, for when most maps don't get here.
    #[inline]
    pub(crate) fn find_rare<const UNLIKELY: bool, R>(
        &self,
        key: &[u8],
        eq: impl Fn(usize) -> bool,
        func: impl FnOnce(Option<usize>) -> R,
    ) -> R {
        match self {
            Self::Packed(index) => func(index.find_out_of_line::<UNLIKELY>(key)),
            Self::WidePacked(index) => func(index.find_out_of_line::<false>(key)),
            _ => self.find_long(key, eq, func),
        }
    }

    #[inline(never)]
    fn find_long<R>(&self, key: &[u8], eq: impl Fn(usize) -> bool, func: impl FnOnce(Option<usize>) -> R) -> R {
        func(match self {
            Self::Words(index, hasher) => index.find(hasher.hash::<C>(key), eq),
            _ => out_of_line(move || match self {
                Self::Whole(index, hasher) => index.find(hasher.hash_with::<C>(key), eq),
                Self::Rehashed(index, hasher) => index.find(hasher.hash_with::<C>(key), eq),
                Self::Sorted(hash_codes, hasher) => {
                    let hash_code = hasher.hash_with::<C>(key);
                    let first = hash_codes.partition_point(|x| x.0 < hash_code);
                    let mut candidates = hash_codes[first..].iter().take_while(|x| x.0 == hash_code);
                    candidates.find(|x| eq(x.1)).map(|x| x.1)
                }
                _ => None,
            }),
        })
    }
}

impl<BH, C: LetterCase> Default for StringIndex<BH, C> {
    fn default() -> Self {
        Self::Packed(PackedIndex::empty())
    }
}

/// The content of a short string, or parts of a longer one.
#[derive(Clone, Copy)]
pub(crate) struct Packed {
    first: u64,
    last: u64,
    len: u64,
}

impl Packed {
    /// Packs a string of up to [`MAX_PACKED_LEN`] bytes such that different strings never have the same result.
    #[inline]
    fn new(key: &[u8]) -> Option<Self> {
        // #[gamma::skip(relational.lt_to_le, tag = "equivalent", reason = "Four bytes and more are dealt with first, and different values for empty keys work just as well")]
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Four bytes and more are dealt with first, and different values for empty keys work just as well")]
        let (first, last) = if key.len().wrapping_sub(4) <= MAX_PACKED_LEN - 4 {
            four_words(key)
        } else if let (Some(&a), Some(&b)) = (key.first(), key.last())
            && key.len() < 4
        {
            (u64::from(a) | u64::from(key[key.len() / 2]) << 8 | u64::from(b) << 16, 0)
        } else if key.is_empty() {
            (0, 0)
        } else {
            return None;
        };

        Some(Self {
            first,
            last,
            len: key.len() as u64,
        })
    }

    #[inline]
    const fn hash(self, multipliers: [u64; 2]) -> u64 {
        let first = self.first.wrapping_mul(multipliers[0]);
        let last = (self.last ^ !self.len).wrapping_mul(multipliers[1]);
        first.wrapping_add(last)
    }
}

/// Reads four words which cover all of a key of 4 to 16 bytes, no matter its length.
///
/// The words overlap in most cases. The point is to not depend on a branch, as keys of various lengths would make it
/// unpredictable.
#[inline]
#[expect(unsafe_code, reason = "The compiler can't tell that these offsets are within bounds")]
fn four_words(key: &[u8]) -> (u64, u64) {
    debug_assert!((4..=MAX_PACKED_LEN).contains(&key.len()), "unsupported length");

    // 0 for less than 8 bytes, 4 for less than 16 bytes, else 8
    let inner = (key.len() >> 3) << 2;
    let last = key.len() - 4;
    let read = |offset| {
        // SAFETY: The length is at least 4, and `inner` is at most half of the length and at most `last`. So all of the offsets below
        // are within `0..=last`.
        u64::from(u32::from_le_bytes(unsafe { read_bytes(key, offset) }))
    };

    (read(0) | read(inner) << 32, read(last) | read(last - inner) << 32)
}

/// Like [`Packed`], but takes up less space since it only works for strings of up to [`MAX_COMPACT_LEN`] bytes.
#[derive(Clone, Copy)]
pub(crate) struct Compact(Packed);

/// The content of a string of up to [`MAX_WIDE_PACKED_LEN`] bytes.
#[derive(Clone, Copy)]
pub(crate) struct WidePacked {
    words: [u64; 4],
    len: u64,
}

/// A copy of a string which is fast to hash and to compare.
pub(crate) trait PackedKey: Copy {
    type Multipliers: Copy;

    /// What the index keeps for each key, possibly without the length.
    type Stored: Copy;

    const MULTIPLIERS: Self::Multipliers;

    /// Holds the result of [`PackedKey::tag`].
    type Tag: Copy + Eq;

    /// Whether to always look at tags first, which avoids pulling copies of other keys into the cache.
    ///
    /// Otherwise, they are only used by lookups which are unlikely to find anything.
    const TAGS: bool;

    /// Packs a string such that different strings never have the same result, or returns `None` if it's too long.
    fn pack(key: &[u8]) -> Option<Self>;

    /// Makes keys the same if they only differ by case and that doesn't matter.
    #[must_use]
    fn fold<C: LetterCase>(self) -> Self;

    fn hash_code(self, multipliers: Self::Multipliers) -> u64;

    /// Returns part of the hash code, along with the length if [`PackedKey::Stored`] lacks it.
    fn tag(self, hash_code: u64) -> Self::Tag;

    fn stored(self) -> Self::Stored;

    /// Compares keys, which must have the same tag if [`PackedKey::TAGS`] is set.
    fn is_same(self, other: &Self::Stored) -> bool;
}

impl PackedKey for Packed {
    type Multipliers = [u64; 2];
    type Stored = Self;

    const MULTIPLIERS: Self::Multipliers = MULTIPLIERS;
    type Tag = u8;

    const TAGS: bool = false;

    #[inline]
    fn pack(key: &[u8]) -> Option<Self> {
        Self::new(key)
    }

    #[inline]
    fn fold<C: LetterCase>(self) -> Self {
        Self {
            first: C::fold(self.first),
            last: C::fold(self.last),
            len: self.len,
        }
    }

    #[inline]
    fn hash_code(self, multipliers: Self::Multipliers) -> u64 {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Any hash function works, as long as it is always the same one")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Any hash function works, as long as it is always the same one")]
        self.hash(multipliers)
    }

    #[inline]
    fn tag(self, hash_code: u64) -> u8 {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close have the same tag")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close have the same tag")]
        tag(hash_code)
    }

    #[inline]
    fn stored(self) -> Self {
        self
    }

    #[inline]
    fn is_same(self, other: &Self) -> bool {
        ((self.first ^ other.first) | (self.last ^ other.last) | (self.len ^ other.len)) == 0
    }
}

impl PackedKey for Compact {
    type Multipliers = [u64; 2];

    /// The length is in the uppermost byte.
    type Stored = [u64; 2];

    const MULTIPLIERS: Self::Multipliers = MULTIPLIERS;
    type Tag = u8;

    const TAGS: bool = false;

    /// Also accepts strings of 16 bytes, which are never the same as a shorter one.
    #[inline]
    fn pack(key: &[u8]) -> Option<Self> {
        Packed::new(key).map(Self)
    }

    #[inline]
    fn fold<C: LetterCase>(self) -> Self {
        Self(self.0.fold::<C>())
    }

    #[inline]
    fn hash_code(self, multipliers: Self::Multipliers) -> u64 {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Any hash function works, as long as it is always the same one")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Any hash function works, as long as it is always the same one")]
        self.0.hash(multipliers)
    }

    #[inline]
    fn tag(self, hash_code: u64) -> u8 {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Hash codes this close have the same tag")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Hash codes this close have the same tag")]
        tag(hash_code)
    }

    #[inline]
    fn stored(self) -> [u64; 2] {
        let Packed { first, last, len } = self.0;

        // Puts the bytes in their original order, and makes space for the length by dropping the first one. That one isn't needed: the
        // last 7 bytes along with the first 8 are enough. With fewer than 8 bytes, this still keeps the last 4.
        [first, last.rotate_left(32) >> 8 | len << 56]
    }

    #[inline]
    fn is_same(self, other: &[u64; 2]) -> bool {
        let [first, last] = self.stored();
        ((first ^ other[0]) | (last ^ other[1])) == 0
    }
}

impl PackedKey for WidePacked {
    type Multipliers = [u64; 4];

    /// The length is part of the tag. This way, two keys fit in a cache line.
    type Stored = [u64; 4];

    const MULTIPLIERS: Self::Multipliers = WIDE_MULTIPLIERS;
    type Tag = u16;

    const TAGS: bool = true;

    #[inline]
    #[expect(unsafe_code, reason = "Avoids unpredictable branches")]
    fn pack(key: &[u8]) -> Option<Self> {
        let words = if key.len().wrapping_sub(WORD_LEN) <= MAX_WIDE_PACKED_LEN - WORD_LEN {
            // SAFETY: The length was just checked.
            unsafe { read_8_to_32(key) }
        } else {
            // very short, or else too long
            let packed = Packed::new(key)?;
            // #[gamma::skip(collection.reverse_array, tag = "equivalent", reason = "The order doesn't matter, as long as it is always the same one")]
            // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Any constant works")]
            [packed.first, packed.last, 0, 0]
        };

        Some(Self {
            words,
            len: key.len() as u64,
        })
    }

    #[inline]
    fn fold<C: LetterCase>(self) -> Self {
        Self {
            words: self.words.map(C::fold),
            len: self.len,
        }
    }

    #[inline]
    fn hash_code(self, multipliers: Self::Multipliers) -> u64 {
        let [a, b, c, d] = self.words;
        let [ma, mb, mc, md] = multipliers;
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Any hash function works, as long as it is always the same one")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Any hash function works, as long as it is always the same one")]
        (a ^ !self.len)
            .wrapping_mul(ma)
            .wrapping_add(b.wrapping_mul(mb))
            .wrapping_add(c.wrapping_mul(mc))
            .wrapping_add(d.wrapping_mul(md))
    }

    #[inline]
    #[expect(clippy::cast_possible_truncation, reason = "The length is small")]
    fn tag(self, hash_code: u64) -> u16 {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Any tag works, as long as different lengths have different ones")]
        (self.len as u16) << 8 | u16::from(tag(hash_code))
    }

    #[inline]
    fn stored(self) -> [u64; 4] {
        self.words
    }

    #[inline]
    fn is_same(self, other: &[u64; 4]) -> bool {
        let [a, b, c, d] = self.words;
        ((a ^ other[0]) | (b ^ other[1]) | (c ^ other[2]) | (d ^ other[3])) == 0
    }
}

/// Finds short strings using copies of them.
#[derive(Clone)]
pub(crate) struct PackedIndex<P: PackedKey, V = (), C = CaseSensitive> {
    displacements: Displacements,

    /// The tag of each entry, or empty if there are too few entries for this to be worth it.
    tags: Box<[P::Tag]>,

    /// In the order of the entries, along with their values if those are kept here. There's always at least one.
    slots: Box<[(P::Stored, V)]>,

    multipliers: P::Multipliers,
    letter_case: PhantomData<C>,
}

impl<P: PackedKey, C: LetterCase> PackedIndex<P, (), C> {
    fn new(keys: &[&[u8]]) -> Option<(Self, Vec<u32>)> {
        let keys: Vec<P> = keys.iter().map(|key| P::pack(key).map(P::fold::<C>)).collect::<Option<_>>()?;
        let hash_codes: Vec<u64> = keys.iter().map(|key| key.hash_code(P::MULTIPLIERS)).collect();
        let (displacements, order) = Displacements::new(&hash_codes)?;
        let keys = reorder(keys, &order);
        let result = Self {
            displacements,
            tags: if P::TAGS || keys.len() >= MIN_TAGGED_LEN {
                keys.iter().map(|key| key.tag(key.hash_code(P::MULTIPLIERS))).collect()
            } else {
                Box::default()
            },
            slots: keys.iter().map(|key| (key.stored(), ())).collect(),
            multipliers: P::MULTIPLIERS,
            letter_case: PhantomData,
        };
        Some((result, order))
    }

    /// Puts a value next to each key.
    fn with_values<V>(self, values: Box<[V]>) -> PackedIndex<P, V, C> {
        assert_eq!(self.slots.len(), values.len(), "every key must have a value");
        PackedIndex {
            displacements: self.displacements,
            tags: self.tags,
            slots: self.slots.iter().zip(values).map(|(slot, value)| (slot.0, value)).collect(),
            multipliers: self.multipliers,
            letter_case: PhantomData,
        }
    }
}

impl<V, C: LetterCase> PackedIndex<Compact, V, C> {
    /// Creates an index which also contains the values.
    ///
    /// Also returns the keys in the order of the slots. Gives the entries back if the keys aren't suitable.
    #[expect(clippy::type_complexity, reason = "It's only used once")]
    pub(crate) fn with_keys<K>(entries: Vec<(K, V)>, bytes: impl Fn(&K) -> &[u8]) -> Result<(Self, Box<[K]>), Vec<(K, V)>> {
        let keys: Vec<&[u8]> = entries.iter().map(|x| bytes(&x.0)).collect();
        if keys.iter().any(|key| key.len() > MAX_COMPACT_LEN) {
            return Err(entries);
        }

        let Some((index, order)) = PackedIndex::<Compact, (), C>::new(&keys) else {
            return Err(entries);
        };

        let (keys, values): (Vec<K>, Vec<V>) = reorder(entries, &order).into_iter().unzip();
        Ok((index.with_values(values.into_boxed_slice()), keys.into_boxed_slice()))
    }
}

impl<P: PackedKey, V, C: LetterCase> PackedIndex<P, V, C> {
    pub(crate) const fn slots(&self) -> &[(P::Stored, V)] {
        &self.slots
    }

    pub(crate) const fn slots_mut(&mut self) -> &mut [(P::Stored, V)] {
        &mut self.slots
    }

    pub(crate) fn into_slots(self) -> Box<[(P::Stored, V)]> {
        self.slots
    }

    /// Returns the index of a key.
    ///
    /// `UNLIKELY` makes this faster if the key isn't there, but slower if it is.
    #[inline]
    pub(crate) fn find<const UNLIKELY: bool>(&self, key: &[u8]) -> Option<usize> {
        let (key, index, stored) = self.candidate::<UNLIKELY>(key)?;
        branch(key.is_same(stored), index)
    }

    /// Like `find`, but without a branch that depends on whether the keys are the same.
    #[inline]
    pub(crate) fn contains<const UNLIKELY: bool>(&self, key: &[u8]) -> bool {
        self.candidate::<UNLIKELY>(key).is_some_and(|(key, _, stored)| key.is_same(stored))
    }

    /// Packs a key, and returns it along with the only index it may have and what is stored there.
    #[inline]
    #[expect(unsafe_code, reason = "Indices are within bounds by construction")]
    fn candidate<const UNLIKELY: bool>(&self, key: &[u8]) -> Option<(P, usize, &P::Stored)> {
        let key = P::pack(key)?.fold::<C>();
        let hash_code = key.hash_code(self.multipliers);
        let index = self.displacements.index(hash_code);

        if P::TAGS {
            // SAFETY: There are as many tags as hash codes.
            if unsafe { *self.tags.get_unchecked(index) } != key.tag(hash_code) {
                return None;
            }
        } else if UNLIKELY && self.tags.get(index).is_some_and(|&tag| tag != key.tag(hash_code)) {
            return None;
        }

        // SAFETY: There are as many packed keys as hash codes.
        let slot = unsafe { self.slots.get_unchecked(index) };
        Some((key, index, &slot.0))
    }

    #[inline(never)]
    fn find_out_of_line<const UNLIKELY: bool>(&self, key: &[u8]) -> Option<usize> {
        self.find::<UNLIKELY>(key)
    }
}

impl<C: LetterCase> PackedIndex<Packed, (), C> {
    fn empty() -> Self {
        // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "Only the length matters")]
        // no key ever has this length
        let unused = Packed {
            first: 0,
            last: 0,
            len: u64::MAX,
        };

        let (displacements, _) = Displacements::new(&[0]).expect("a single hash code always works");
        Self {
            displacements,
            tags: Box::default(),
            slots: Box::new([(unused, ())]),
            multipliers: MULTIPLIERS,
            letter_case: PhantomData,
        }
    }
}

/// Hashes the length of a key along with two words, one near the start and one near the end.
#[derive(Clone)]
pub(crate) struct WordsHasher {
    /// The number of bytes to skip at the start.
    skip_first: usize,

    /// The number of bytes between the start of the last word and the end.
    last: usize,

    /// Keys with fewer bytes than this may not contain the words.
    min_len: usize,

    multipliers: [u64; 2],
}

impl WordsHasher {
    #[inline]
    fn words(&self, key: &[u8]) -> Packed {
        if key.len() >= self.min_len {
            // SAFETY: The constructor ensures that both words are within the first or last `min_len` bytes.
            #[expect(unsafe_code, reason = "The compiler doesn't know that these offsets are within bounds")]
            let read = |offset| u64::from_ne_bytes(unsafe { read_bytes(key, offset) });
            Packed {
                first: read(self.skip_first),
                last: read(key.len() - self.last),
                len: key.len() as u64,
            }
        } else {
            // when there are keys like this, then they are short enough
            // #[gamma::skip(literal.int_increment, tag = "equivalent", reason = "No key is like this, so any value works")]
            Packed::new(key).unwrap_or(Packed { first: 0, last: 0, len: 0 })
        }
    }

    #[inline]
    fn hash<C: LetterCase>(&self, key: &[u8]) -> u64 {
        // #[gamma::skip(expr.increment, tag = "equivalent", reason = "Any hash function works, as long as it is always the same one")]
        // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "Any hash function works, as long as it is always the same one")]
        self.words(key).fold::<C>().hash(self.multipliers)
    }
}

impl WordsHasher {
    /// Returns `None` if there are no words which tell the keys apart.
    fn with_index<C: LetterCase>(keys: &[&[u8]]) -> Option<(TaggedIndex, Self, Vec<u32>)> {
        let min_len = keys.iter().map(|key| key.len()).min().unwrap_or_default();
        let spare = min_len.saturating_sub(WORD_LEN);
        let common_prefix = common_len(keys.iter().map(|key| key.iter().copied().map(C::fold_byte)));
        let common_suffix = common_len(keys.iter().map(|key| key.iter().rev().copied().map(C::fold_byte)));
        let skip_first = common_prefix.min(spare);
        let skip_last = common_suffix.min(spare);
        let candidates = [
            (skip_first, skip_last),
            (spare.min(skip_first + WORD_LEN), skip_last),
            (skip_first, spare.min(skip_last + WORD_LEN)),
        ];

        candidates.into_iter().find_map(|(skip_first, skip_last)| {
            let last = skip_last + WORD_LEN;
            let hasher = Self {
                skip_first,
                last,
                min_len: last.max(skip_first + WORD_LEN),
                multipliers: MULTIPLIERS,
            };
            let hash_codes: Vec<u64> = keys.iter().map(|key| hasher.hash::<C>(key)).collect();
            let (index, order) = TaggedIndex::new(&hash_codes)?;
            Some((index, hasher, order))
        })
    }
}

/// Returns how many items are the same at the start of all sequences.
fn common_len<I>(mut sequences: impl Iterator<Item = I>) -> usize
where
    I: Iterator<Item = u8> + Clone,
{
    let Some(first) = sequences.next() else {
        return 0;
    };

    // #[gamma::skip(expr.decrement, tag = "equivalent", reason = "No sequence is this long")]
    sequences.fold(usize::MAX, |len, sequence| {
        first.clone().zip(sequence).take(len).take_while(|(a, b)| a == b).count()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::Hasher as _;
    use alloc::format;
    use foldhash::fast::FixedState;

    #[cfg(not(feature = "std"))]
    use alloc::{string::String, vec};

    /// Gives the same hash code to all keys.
    #[derive(Clone, Default)]
    struct Constant;

    impl BuildHasher for Constant {
        type Hasher = Self;

        fn build_hasher(&self) -> Self {
            Self
        }
    }

    impl core::hash::Hasher for Constant {
        fn finish(&self) -> u64 {
            1
        }

        fn write(&mut self, _bytes: &[u8]) {}
    }

    fn check_index<BH: BuildHasher>(index: &StringIndex<BH>, keys: &[String]) {
        let find = |key: &str| index.find::<false, _>(key.as_bytes(), |i| keys[i] == key, |index| index);
        for (i, key) in keys.iter().enumerate() {
            assert_eq!(find(key), Some(i), "{key}");
            for missing in [
                format!("{key}!"),
                format!("!{key}"),
                key.replacen(|_| true, "~", 1),
                key.chars().skip(1).collect(),
            ] {
                assert_eq!(find(&missing), keys.iter().position(|x| *x == missing), "{missing}");
            }
        }
    }

    fn kind<BH>(index: &StringIndex<BH>) -> &'static str {
        match index {
            StringIndex::Packed(_) => "packed",
            StringIndex::WidePacked(_) => "wide",
            StringIndex::Words(..) => "words",
            StringIndex::Whole(..) => "whole",
            StringIndex::Rehashed(..) => "rehashed",
            StringIndex::Sorted(..) => "sorted",
        }
    }

    fn check<BH: BuildHasher>(expected: &str, keys: &[String], bh: BH) {
        let bytes: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        let (index, order) = StringIndex::<_>::new(&bytes, bh);
        assert_eq!(kind(&index), expected, "{} keys like {:?}", keys.len(), keys.first());
        assert_eq!(order.is_some(), !keys.is_empty());
        check_index(
            &index,
            &order.map_or_else(Vec::new, |order| reorder(keys.to_vec(), &order).into_vec()),
        );
    }

    #[test]
    fn packs_short_keys_of_any_length() {
        let keys: Vec<String> = (0..=16).map(|len| "a".repeat(len)).collect();
        check("packed", &keys, Constant);

        let count = if cfg!(miri) { 30 } else { 300 };
        let keys: Vec<String> = (0..count).map(|i| format!("{i}")).collect();
        check("packed", &keys, Constant);

        check("packed", &[], Constant);

        let keys: Vec<String> = (0..=32).map(|len| "a".repeat(len)).collect();
        check("wide", &keys, Constant);
        check("wide", &[String::new(), "a".repeat(17)], Constant);
        check("words", &["a".repeat(33)], Constant);
    }

    #[test]
    fn packing_keeps_every_byte() {
        for len in 0..=16_u8 {
            let key: Vec<u8> = (0..len).collect();
            let packed = Packed::new(&key).unwrap();
            assert_eq!(packed.len, u64::from(len));
            for i in 0..usize::from(len) {
                let mut other = key.clone();
                other[i] ^= 0x80;
                assert!(!packed.is_same(&Packed::new(&other).unwrap()), "{len} {i}");
            }
        }

        assert!(Packed::new(&[0; 17]).is_none());
        assert!(Packed::new(&[0; 1000]).is_none());
    }

    #[test]
    fn compact_packing_keeps_every_byte() {
        let stored = |key: &[u8]| Compact::pack(key).unwrap().stored();
        for len in 0..=15_u8 {
            let key: Vec<u8> = (0..len).map(|i| 0xF0 | i).collect();
            assert_eq!(stored(&key)[1] >> 56, u64::from(len));
            assert!(Compact::pack(&key).unwrap().is_same(&stored(&key)));
            for i in 0..usize::from(len) {
                for bit in 0..8 {
                    let mut other = key.clone();
                    other[i] ^= 1 << bit;
                    assert!(!Compact::pack(&other).unwrap().is_same(&stored(&key)), "{len} {i} {bit}");
                }
            }

            // strings which only differ in their length, including ones which are too long to be stored
            for byte in [0, b'a', 0xFF] {
                for other in (0..=16).filter(|other| *other != usize::from(len)) {
                    let key = vec![byte; usize::from(len)];
                    assert!(!Compact::pack(&vec![byte; other]).unwrap().is_same(&stored(&key)), "{len} {other}");
                }
            }
        }

        assert!(Compact::pack(&[0; 17]).is_none());
    }

    #[test]
    fn keeps_values_next_to_keys() {
        let entries = |len: usize| (0..=len).map(|len| ("a".repeat(len), len)).collect::<Vec<_>>();
        let index = |entries: Vec<(String, usize)>| PackedIndex::<Compact, _>::with_keys(entries, |key| key.as_bytes());

        let (mut index_of_15, keys) = index(entries(15)).ok().unwrap();
        for (i, key) in keys.iter().enumerate() {
            assert_eq!(index_of_15.find::<false>(key.as_bytes()), Some(i));
            assert_eq!(index_of_15.slots()[i].1, key.len());
        }
        assert_eq!(index_of_15.find::<false>("a".repeat(16).as_bytes()), None);
        index_of_15.slots_mut()[0].1 = 100;
        assert_eq!(index_of_15.into_slots()[0].1, 100);

        // too long, or nothing at all
        assert_eq!(index(entries(16)).err(), Some(entries(16)));
        assert_eq!(index(Vec::new()).err(), Some(Vec::new()));

        // the same key twice never works
        let twice = vec![(String::from("a"), 1), (String::from("a"), 2)];
        assert_eq!(index(twice.clone()).err(), Some(twice));
    }

    #[test]
    fn wide_packing_keeps_every_byte() {
        for len in 0..=32_u8 {
            let key: Vec<u8> = (0..len).collect();
            let packed = WidePacked::pack(&key).unwrap();
            let hash_code = packed.hash_code(WIDE_MULTIPLIERS);
            assert!(packed.is_same(&packed.stored()));
            for i in 0..usize::from(len) {
                let mut other = key.clone();
                other[i] ^= 0x80;
                assert!(!packed.is_same(&WidePacked::pack(&other).unwrap().stored()), "{len} {i}");

                // hash codes may ignore the uppermost bit
                other[i] ^= 0xC0;
                let other = WidePacked::pack(&other).unwrap();
                assert_ne!(hash_code, other.hash_code(WIDE_MULTIPLIERS), "{len} {i}");
            }

            let longer = WidePacked {
                len: packed.len + 1,
                ..packed
            };
            assert_eq!(packed.tag(0xAB << 32), u16::from(len) << 8 | 0xAB);
            assert_ne!(packed.tag(1), longer.tag(1));
            assert_ne!(packed.tag(1), packed.tag(1 << 32));
        }

        assert!(WidePacked::pack(&[0; 33]).is_none());
        assert!(WidePacked::pack(&[0; 1000]).is_none());
    }

    #[test]
    fn length_matters_when_words_are_the_same() {
        let key = "a".repeat(20);
        let (index, _) = PackedIndex::<WidePacked>::new(&[key.as_bytes()]).unwrap();
        for len in 0..=40 {
            assert_eq!(index.find::<false>("a".repeat(len).as_bytes()), (len == 20).then_some(0), "{len}");
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and other tests cover the same lookups")]
    fn avoids_large_copies() {
        let keys: Vec<String> = (0..=MAX_WIDE_PACKED_KEYS).map(|i| format!("customer-{i:08}")).collect();
        let bytes: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        assert!(matches!(StringIndex::<_>::new(&bytes[1..], Constant).0, StringIndex::WidePacked(_)));
        assert!(matches!(StringIndex::<_>::new(&bytes, Constant).0, StringIndex::Words(..)));
    }

    #[test]
    fn packs_bytes_in_a_specific_way() {
        let word = |bytes: &[u8; 4]| u64::from(u32::from_le_bytes(*bytes));
        let pack = |key: &str| Packed::new(key.as_bytes()).map(|x| (x.first, x.last, x.len));
        assert_eq!(pack(""), Some((0, 0, 0)));
        assert_eq!(pack("a"), Some((0x61_6161, 0, 1)));
        assert_eq!(pack("ab"), Some((0x62_6261, 0, 2)));
        assert_eq!(pack("abc"), Some((0x63_6261, 0, 3)));
        assert_eq!(
            pack("abcd"),
            Some((word(b"abcd") << 32 | word(b"abcd"), word(b"abcd") << 32 | word(b"abcd"), 4))
        );
        assert_eq!(
            pack("abcdefghi"),
            Some((word(b"efgh") << 32 | word(b"abcd"), word(b"bcde") << 32 | word(b"fghi"), 9))
        );
        assert_eq!(
            pack("abcdefghijklmnop"),
            Some((word(b"ijkl") << 32 | word(b"abcd"), word(b"efgh") << 32 | word(b"mnop"), 16))
        );
    }

    #[test]
    fn copes_with_hostile_short_keys() {
        const INVERSE: u64 = 0xF1DE_83E1_9937_733D;

        // the first half of the hash code ends up being the number of the key
        let keys: Vec<Vec<u8>> = (0..600_u64)
            .map(|i| {
                let first = i.wrapping_mul(INVERSE).to_le_bytes();
                [&first[..4], b"abcd", &first[4..], b"efgh"].concat()
            })
            .collect();
        let bytes: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
        assert!(PackedIndex::<Packed>::new(&bytes).is_none());

        let (index, order) = StringIndex::<_>::new(&bytes, Constant);
        let bytes = reorder(bytes, &order.unwrap());
        for (i, key) in bytes.iter().enumerate() {
            assert_eq!(index.find::<false, _>(key, |index| bytes[index] == *key, |index| index), Some(i));
        }
    }

    #[test]
    fn picks_words_which_tell_keys_apart() {
        let words = |make: &dyn Fn(usize) -> String| {
            let keys: Vec<String> = (0..100).map(make).collect();
            let bytes: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
            WordsHasher::with_index::<CaseSensitive>(&bytes).map(|(_, x, _)| (x.skip_first, x.last, x.min_len))
        };

        // skips what all keys have in common
        assert_eq!(words(&|i| format!("abc{i:02}------------------xy")), Some((3, 25, 25)));
        assert_eq!(
            words(&|i| format!("{}--------------------------------{}", i / 10, i % 10)),
            Some((0, 8, 8))
        );

        // the words closest to the ends win
        assert_eq!(words(&|i| format!("{i:02}------{i:02}--------------------")), Some((0, 28, 28)));

        // the first word isn't enough, but the next one is
        assert_eq!(
            words(&|i| format!("{}---------{i:02}---------------------{}", i % 2, i % 3)),
            Some((8, 8, 16))
        );

        // the same, but from the other end
        assert_eq!(
            words(&|i| format!("{}---------------------{i:02}---------{}", i % 2, i % 3)),
            Some((0, 16, 16))
        );

        // the difference is out of reach
        assert_eq!(
            words(&|i| format!("{}--------------------{i:02}--------------------{}", i % 2, i % 3)),
            None
        );

        // there's nothing left to skip
        assert_eq!(words(&|i| format!("{:02}a{:01$}", i, i + 1)), Some((0, 8, 8)));
        assert!(WordsHasher::with_index::<CaseSensitive>(&[]).is_none());

        // the shortest key limits how much can be skipped
        assert_eq!(words(&|i| format!("--------------------{i}")), Some((13, 8, 21)));
    }

    #[test]
    fn empty_index() {
        let index = StringIndex::<Constant>::default();
        for len in 0..40 {
            assert_eq!(
                index.find::<false, _>(&vec![0; len], |_| unreachable!("there are no keys"), |index| index),
                None
            );
        }
    }

    #[test]
    fn hashes_two_words_of_longer_keys() {
        // the differences are at the start, at the end, at both ends, behind a common prefix, and before a common suffix
        let count = if cfg!(miri) { 20 } else { 700 };
        let dashes = "-".repeat(30);
        for make in [
            |i: usize, dashes: &str| format!("{i:06}{dashes}"),
            |i: usize, dashes: &str| format!("{dashes}{i:06}"),
            |i: usize, dashes: &str| format!("{:03}{dashes}{:03}", i / 30, i % 30),
            |i: usize, dashes: &str| format!("https://example.com/{i:06}/{dashes}{}/index.html", i % 3),
            |i: usize, dashes: &str| format!("{dashes}{}", "-".repeat(i % 3)) + &format!("{i:06}.txt"),
        ] {
            let keys: Vec<String> = (0..count).map(|i| make(i, &dashes)).collect();
            check("words", &keys, Constant);
        }

        // short keys along with a long one
        let mut keys: Vec<String> = (0..40).map(|i| "x".repeat(i)).collect();
        keys.push(String::from("something else entirely"));
        check("words", &keys, Constant);
    }

    #[test]
    fn hashes_whole_keys_if_needed() {
        // the differences are too far from either end
        let count = if cfg!(miri) { 20 } else { 700 };
        let dashes = "-".repeat(30);
        let keys: Vec<String> = (0..count).map(|i| format!("{}{dashes}{i:06}{dashes}{}", i % 2, i % 3)).collect();
        check("whole", &keys, FixedState::with_seed(1));
        check("rehashed", &keys, Constant);
    }

    #[test]
    fn sorted_hash_codes_are_the_last_resort() {
        let keys: Vec<String> = (0..100).map(|i| format!("key {i}")).collect();
        let bytes: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        check_index(&StringIndex::<Constant>::sorted(&bytes, BytesHasher::default()), &keys);

        // even with the same hash code
        let keys = [String::from("a"), String::from("b"), String::from("c")];
        let hasher = <BytesHasher>::default();
        let hash_code = hasher.hash_one("b");
        let index = StringIndex::<Constant>::Sorted(Box::new([(hash_code, 0), (hash_code, 1), (hash_code, 2)]), hasher);
        assert_eq!(index.find::<false, _>(b"b", |i| keys[i] == "b", |index| index), Some(1));
        assert_eq!(index.find::<false, _>(b"b", |_| false, |index| index), None);
    }

    #[test]
    fn copes_with_equal_keys() {
        // this isn't supposed to happen, but there's no other way to make every hasher fail
        for len in [5, 25, 50] {
            let key = vec![b'a'; len];
            let (index, order) = StringIndex::<_>::new(&[&key, &key], Constant);
            assert_eq!(kind(&index), "sorted");
            assert_eq!(order, None);
            assert_eq!(index.find::<false, _>(&key, |_| true, |index| index), Some(0));
            assert_eq!(index.find::<false, _>(&key[1..], |_| true, |index| index), None);
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and smaller indices use the same code")]
    fn large_indices_have_tags() {
        fn check<P: PackedKey>(len: usize, prefix: &str) {
            let keys: Vec<String> = (0..len * 2).map(|i| format!("{prefix}{i:07}")).collect();
            let bytes: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
            let (present, missing) = bytes.split_at(len);
            let (index, order) = PackedIndex::<P>::new(present).unwrap();
            let has_tags = len >= MIN_TAGGED_LEN;
            assert_eq!(index.tags.len(), if has_tags { len } else { 0 });

            for (i, &original) in order.iter().enumerate() {
                let key = present[original as usize];
                assert_eq!(index.find::<true>(key), Some(i));
                assert_eq!(index.find::<false>(key), Some(i));
                assert!(index.contains::<true>(key) && index.contains::<false>(key));
            }
            for key in missing {
                assert_eq!(index.find::<true>(key), None);
                assert_eq!(index.find::<false>(key), None);
                assert!(!index.contains::<true>(key) && !index.contains::<false>(key));
            }

            // only about one in 256 of the missing keys has the same tag as the key at its index
            let candidates = missing.iter().filter(|key| index.candidate::<true>(key).is_some()).count();
            assert!(if has_tags { candidates < len / 128 } else { candidates == len }, "{candidates}");
            assert!(missing.iter().all(|key| index.candidate::<false>(key).is_some()));
        }

        for len in [MIN_TAGGED_LEN - 1, MIN_TAGGED_LEN] {
            check::<Compact>(len, "");
            check::<Packed>(len, "123456789");
        }
    }

    #[test]
    fn only_wide_keys_have_their_length_in_the_tag() {
        assert_eq!(Packed::pack(b"abc").unwrap().tag(u64::MAX), 0xFF);
        assert_eq!(Compact::pack(b"abc").unwrap().tag(u64::MAX), 0xFF);
        assert_eq!(WidePacked::pack(b"abc").unwrap().tag(u64::MAX), 0x3FF);
    }

    #[test]
    fn long_lookups_ignore_packed_keys() {
        let index = StringIndex::<Constant>::default();
        assert_eq!(index.find_long(b"abc", |_| true, |index| index), None);
    }

    #[test]
    fn common_lengths() {
        let common = |keys: &[&str]| common_len(keys.iter().map(|key| key.bytes()));
        assert_eq!(common(&[]), 0);
        assert_eq!(common(&["abc", "abd", "ab"]), 2);
        assert_eq!(common(&["abc", "xbc"]), 0);
        assert_eq!(common(&["abcd", "abxd", "abcd"]), 2);
    }
}
