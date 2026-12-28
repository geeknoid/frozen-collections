use alloc::vec;
use core::fmt::{self, Debug, Formatter};
use core::iter::{FusedIterator, Zip};
use core::slice;

#[cfg(not(feature = "std"))]
use alloc::boxed::Box;

type PairsIter<'a, K, V> = slice::Iter<'a, (K, V)>;

type PairsIterMut<'a, K, V> = slice::IterMut<'a, (K, V)>;

type SplitIter<'a, K, V> = Zip<slice::Iter<'a, K>, slice::Iter<'a, V>>;

// Borrows the keys mutably, even though they are never handed out like that. Otherwise, the iterator would only be `Send` for
// keys which are `Sync`.
type SplitIterMut<'a, K, V> = Zip<slice::IterMut<'a, K>, slice::IterMut<'a, V>>;

type PairsIntoIter<K, V> = vec::IntoIter<(K, V)>;

type SplitIntoIter<K, V> = Zip<vec::IntoIter<K>, vec::IntoIter<V>>;

type SlotRefs<'a, V> = SlotValues<slice::Iter<'a, Slot<V>>>;

type SlotRefsMut<'a, V> = SlotValues<slice::IterMut<'a, Slot<V>>>;

type SlotsInto<V> = SlotValues<vec::IntoIter<Slot<V>>>;

type SlotsIter<'a, K, V> = Zip<slice::Iter<'a, K>, SlotRefs<'a, V>>;

type SlotsIterMut<'a, K, V> = Zip<slice::IterMut<'a, K>, SlotRefsMut<'a, V>>;

type SlotsIntoIter<K, V> = Zip<vec::IntoIter<K>, SlotsInto<V>>;

/// Contains a copy of a key and a value.
type Slot<V> = ([u64; 2], V);

/// Something which contains a value.
trait IntoValue {
    type Value;

    fn into_value(self) -> Self::Value;
}

impl<V> IntoValue for Slot<V> {
    type Value = V;

    fn into_value(self) -> V {
        self.1
    }
}

impl<'a, V> IntoValue for &'a Slot<V> {
    type Value = &'a V;

    fn into_value(self) -> &'a V {
        &self.1
    }
}

impl<'a, V> IntoValue for &'a mut Slot<V> {
    type Value = &'a mut V;

    fn into_value(self) -> &'a mut V {
        &mut self.1
    }
}

/// Iterates over the values in slots.
#[derive(Clone, Debug)]
struct SlotValues<I>(I);

impl<I> Iterator for SlotValues<I>
where
    I: Iterator<Item: IntoValue>,
{
    type Item = <I::Item as IntoValue>::Value;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(IntoValue::into_value)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }

    #[inline]
    fn fold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.0.fold(init, |acc, slot| f(acc, slot.into_value()))
    }
}

impl<I> DoubleEndedIterator for SlotValues<I>
where
    I: DoubleEndedIterator<Item: IntoValue>,
{
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back().map(IntoValue::into_value)
    }

    #[inline]
    fn rfold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.0.rfold(init, |acc, slot| f(acc, slot.into_value()))
    }
}

impl<I> ExactSizeIterator for SlotValues<I> where I: ExactSizeIterator<Item: IntoValue> {}

/// Iterates over any of the layouts used to store a map's entries.
///
/// The `map` functions turn a pair into the kind of item that `S` and `T` produce.
#[derive(Clone)]
enum Inner<P, S, T = S> {
    /// Keys and values are stored together, as a slice of pairs.
    Pairs(P),

    /// Keys and values are stored in two parallel slices.
    Split(S),

    /// Like `Split`, but there's more than just values in the second slice.
    Slots(T),
}

impl<P, S, T> Inner<P, S, T>
where
    P: DoubleEndedIterator + ExactSizeIterator,
    S: DoubleEndedIterator + ExactSizeIterator,
    T: DoubleEndedIterator<Item = S::Item> + ExactSizeIterator,
{
    #[inline]
    fn next(&mut self, map: impl FnOnce(P::Item) -> S::Item) -> Option<S::Item> {
        match self {
            Self::Pairs(iter) => iter.next().map(map),
            Self::Split(iter) => iter.next(),
            Self::Slots(iter) => iter.next(),
        }
    }

    #[inline]
    fn next_back(&mut self, map: impl FnOnce(P::Item) -> S::Item) -> Option<S::Item> {
        match self {
            Self::Pairs(iter) => iter.next_back().map(map),
            Self::Split(iter) => iter.next_back(),
            Self::Slots(iter) => iter.next_back(),
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::Pairs(iter) => iter.size_hint(),
            Self::Split(iter) => iter.size_hint(),
            Self::Slots(iter) => iter.size_hint(),
        }
    }

    #[inline]
    fn len(&self) -> usize {
        match self {
            Self::Pairs(iter) => iter.len(),
            Self::Split(iter) => iter.len(),
            Self::Slots(iter) => iter.len(),
        }
    }

    #[inline]
    fn count(self) -> usize {
        match self {
            Self::Pairs(iter) => iter.count(),
            Self::Split(iter) => iter.count(),
            Self::Slots(iter) => iter.count(),
        }
    }

    #[inline]
    fn fold<B>(self, init: B, mut map: impl FnMut(P::Item) -> S::Item, mut f: impl FnMut(B, S::Item) -> B) -> B {
        match self {
            Self::Pairs(iter) => iter.fold(init, |acc, entry| f(acc, map(entry))),
            Self::Split(iter) => iter.fold(init, f),
            Self::Slots(iter) => iter.fold(init, f),
        }
    }

    #[inline]
    fn rfold<B>(self, init: B, mut map: impl FnMut(P::Item) -> S::Item, mut f: impl FnMut(B, S::Item) -> B) -> B {
        match self {
            Self::Pairs(iter) => iter.rfold(init, |acc, entry| f(acc, map(entry))),
            Self::Split(iter) => iter.rfold(init, f),
            Self::Slots(iter) => iter.rfold(init, f),
        }
    }
}

impl<P, S, T> Debug for Inner<P, S, T>
where
    P: Debug,
    S: Debug,
    T: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pairs(iter) => iter.fmt(f),
            Self::Split(iter) => iter.fmt(f),
            Self::Slots(iter) => iter.fmt(f),
        }
    }
}

/// An iterator over the entries of a map.
pub struct Iter<'a, K, V> {
    inner: Inner<PairsIter<'a, K, V>, SplitIter<'a, K, V>, SlotsIter<'a, K, V>>,
}

impl<'a, K, V> Iter<'a, K, V> {
    pub(crate) fn new(entries: &'a [(K, V)]) -> Self {
        Self {
            inner: Inner::Pairs(entries.iter()),
        }
    }

    pub(crate) fn split(keys: &'a [K], values: &'a [V]) -> Self {
        Self {
            inner: Inner::Split(keys.iter().zip(values)),
        }
    }

    pub(crate) fn slots(keys: &'a [K], slots: &'a [Slot<V>]) -> Self {
        Self {
            inner: Inner::Slots(keys.iter().zip(SlotValues(slots.iter()))),
        }
    }
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next(|entry| (&entry.0, &entry.1))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(init, |entry| (&entry.0, &entry.1), f)
    }
}

impl<K, V> DoubleEndedIterator for Iter<'_, K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.next_back(|entry| (&entry.0, &entry.1))
    }

    fn rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.rfold(init, |entry| (&entry.0, &entry.1), f)
    }
}

impl<K, V> ExactSizeIterator for Iter<'_, K, V> {
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<K, V> FusedIterator for Iter<'_, K, V> {}

impl<K, V> Clone for Iter<'_, K, V> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

impl<K, V> Debug for Iter<'_, K, V>
where
    K: Debug,
    V: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.clone()).finish()
    }
}

/// An iterator over the entries of a map providing mutable values.
pub struct IterMut<'a, K, V> {
    inner: Inner<PairsIterMut<'a, K, V>, SplitIterMut<'a, K, V>, SlotsIterMut<'a, K, V>>,
}

impl<'a, K, V> IterMut<'a, K, V> {
    pub(crate) fn new(entries: &'a mut [(K, V)]) -> Self {
        Self {
            inner: Inner::Pairs(entries.iter_mut()),
        }
    }

    pub(crate) fn split(keys: &'a mut [K], values: &'a mut [V]) -> Self {
        Self {
            inner: Inner::Split(keys.iter_mut().zip(values)),
        }
    }

    pub(crate) fn slots(keys: &'a mut [K], slots: &'a mut [Slot<V>]) -> Self {
        Self {
            inner: Inner::Slots(keys.iter_mut().zip(SlotValues(slots.iter_mut()))),
        }
    }
}

impl<'a, K, V> Iterator for IterMut<'a, K, V> {
    type Item = (&'a K, &'a mut V);

    fn next(&mut self) -> Option<Self::Item> {
        self.inner
            .next(|entry| (&mut entry.0, &mut entry.1))
            .map(|(key, value)| (&*key, value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn fold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(
            init,
            |entry| (&mut entry.0, &mut entry.1),
            |acc, (key, value)| f(acc, (&*key, value)),
        )
    }
}

impl<K, V> DoubleEndedIterator for IterMut<'_, K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner
            .next_back(|entry| (&mut entry.0, &mut entry.1))
            .map(|(key, value)| (&*key, value))
    }

    fn rfold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.rfold(
            init,
            |entry| (&mut entry.0, &mut entry.1),
            |acc, (key, value)| f(acc, (&*key, value)),
        )
    }
}

impl<K, V> ExactSizeIterator for IterMut<'_, K, V> {
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<K, V> FusedIterator for IterMut<'_, K, V> {}

impl<K, V> Debug for IterMut<'_, K, V>
where
    K: Debug,
    V: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

/// An iterator over the keys of a map.
pub struct Keys<'a, K, V> {
    inner: Inner<slice::Iter<'a, (K, V)>, slice::Iter<'a, K>>,
}

impl<'a, K, V> Keys<'a, K, V> {
    #[must_use]
    pub(crate) fn new(entries: &'a [(K, V)]) -> Self {
        Self {
            inner: Inner::Pairs(entries.iter()),
        }
    }

    pub(crate) fn split(keys: &'a [K]) -> Self {
        Self {
            inner: Inner::Split(keys.iter()),
        }
    }
}

impl<'a, K, V> Iterator for Keys<'a, K, V> {
    type Item = &'a K;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next(|entry| &entry.0)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(init, |entry| &entry.0, f)
    }
}

impl<K, V> DoubleEndedIterator for Keys<'_, K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.next_back(|entry| &entry.0)
    }

    fn rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.rfold(init, |entry| &entry.0, f)
    }
}

impl<K, V> ExactSizeIterator for Keys<'_, K, V> {
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<K, V> FusedIterator for Keys<'_, K, V> {}

impl<K, V> Clone for Keys<'_, K, V> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

impl<K, V> Debug for Keys<'_, K, V>
where
    K: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.clone()).finish()
    }
}

/// An iterator over the values of a map.
pub struct Values<'a, K, V> {
    inner: Inner<slice::Iter<'a, (K, V)>, slice::Iter<'a, V>, SlotRefs<'a, V>>,
}

impl<'a, K, V> Values<'a, K, V> {
    #[must_use]
    pub(crate) fn new(entries: &'a [(K, V)]) -> Self {
        Self {
            inner: Inner::Pairs(entries.iter()),
        }
    }

    pub(crate) fn split(values: &'a [V]) -> Self {
        Self {
            inner: Inner::Split(values.iter()),
        }
    }

    pub(crate) fn slots(slots: &'a [Slot<V>]) -> Self {
        Self {
            inner: Inner::Slots(SlotValues(slots.iter())),
        }
    }
}

impl<'a, K, V> Iterator for Values<'a, K, V> {
    type Item = &'a V;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next(|entry| &entry.1)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(init, |entry| &entry.1, f)
    }
}

impl<K, V> DoubleEndedIterator for Values<'_, K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.next_back(|entry| &entry.1)
    }

    fn rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.rfold(init, |entry| &entry.1, f)
    }
}

impl<K, V> ExactSizeIterator for Values<'_, K, V> {
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<K, V> FusedIterator for Values<'_, K, V> {}

impl<K, V> Clone for Values<'_, K, V> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

impl<K, V> Debug for Values<'_, K, V>
where
    V: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.clone()).finish()
    }
}

/// An iterator over the mutable values of a map.
pub struct ValuesMut<'a, K, V> {
    inner: Inner<slice::IterMut<'a, (K, V)>, slice::IterMut<'a, V>, SlotRefsMut<'a, V>>,
}

impl<'a, K, V> ValuesMut<'a, K, V> {
    pub(crate) fn new(entries: &'a mut [(K, V)]) -> Self {
        Self {
            inner: Inner::Pairs(entries.iter_mut()),
        }
    }

    pub(crate) fn split(values: &'a mut [V]) -> Self {
        Self {
            inner: Inner::Split(values.iter_mut()),
        }
    }

    pub(crate) fn slots(slots: &'a mut [Slot<V>]) -> Self {
        Self {
            inner: Inner::Slots(SlotValues(slots.iter_mut())),
        }
    }
}

impl<'a, K, V> Iterator for ValuesMut<'a, K, V> {
    type Item = &'a mut V;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next(|entry| &mut entry.1)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(init, |entry| &mut entry.1, f)
    }
}

impl<K, V> DoubleEndedIterator for ValuesMut<'_, K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.next_back(|entry| &mut entry.1)
    }

    fn rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.rfold(init, |entry| &mut entry.1, f)
    }
}

impl<K, V> ExactSizeIterator for ValuesMut<'_, K, V> {
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<K, V> FusedIterator for ValuesMut<'_, K, V> {}

impl<K, V> Debug for ValuesMut<'_, K, V>
where
    K: Debug,
    V: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

/// A consuming iterator over the entries in a map.
pub struct IntoIter<K, V> {
    inner: Inner<PairsIntoIter<K, V>, SplitIntoIter<K, V>, SlotsIntoIter<K, V>>,
}

impl<K, V> IntoIter<K, V> {
    pub(crate) fn new(entries: Box<[(K, V)]>) -> Self {
        Self {
            inner: Inner::Pairs(entries.into_vec().into_iter()),
        }
    }

    pub(crate) fn split(keys: Box<[K]>, values: Box<[V]>) -> Self {
        Self {
            inner: Inner::Split(keys.into_vec().into_iter().zip(values.into_vec())),
        }
    }

    pub(crate) fn slots(keys: Box<[K]>, slots: Box<[Slot<V>]>) -> Self {
        Self {
            inner: Inner::Slots(keys.into_vec().into_iter().zip(SlotValues(slots.into_vec().into_iter()))),
        }
    }
}

impl<K, V> Iterator for IntoIter<K, V> {
    type Item = (K, V);

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next(|entry| entry)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(init, |entry| entry, f)
    }
}

impl<K, V> DoubleEndedIterator for IntoIter<K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.next_back(|entry| entry)
    }

    fn rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.rfold(init, |entry| entry, f)
    }
}

impl<K, V> ExactSizeIterator for IntoIter<K, V> {
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<K, V> FusedIterator for IntoIter<K, V> {}

impl<K, V> Debug for IntoIter<K, V>
where
    K: Debug,
    V: Debug,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

/// A consuming iterator over the keys in a map.
#[derive(Debug)]
pub struct IntoKeys<K, V> {
    inner: Inner<vec::IntoIter<(K, V)>, vec::IntoIter<K>>,
}

impl<K, V> IntoKeys<K, V> {
    pub(crate) fn new(entries: Box<[(K, V)]>) -> Self {
        Self {
            inner: Inner::Pairs(entries.into_vec().into_iter()),
        }
    }

    pub(crate) fn split(keys: Box<[K]>) -> Self {
        Self {
            inner: Inner::Split(keys.into_vec().into_iter()),
        }
    }
}

impl<K, V> Iterator for IntoKeys<K, V> {
    type Item = K;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next(|entry| entry.0)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(init, |entry| entry.0, f)
    }
}

impl<K, V> DoubleEndedIterator for IntoKeys<K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.next_back(|entry| entry.0)
    }

    fn rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.rfold(init, |entry| entry.0, f)
    }
}

impl<K, V> ExactSizeIterator for IntoKeys<K, V> {
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<K, V> FusedIterator for IntoKeys<K, V> {}

/// A consuming iterator over the values in a map.
#[derive(Debug)]
pub struct IntoValues<K, V> {
    inner: Inner<vec::IntoIter<(K, V)>, vec::IntoIter<V>, SlotsInto<V>>,
}

impl<K, V> IntoValues<K, V> {
    pub(crate) fn new(entries: Box<[(K, V)]>) -> Self {
        Self {
            inner: Inner::Pairs(entries.into_vec().into_iter()),
        }
    }

    pub(crate) fn split(values: Box<[V]>) -> Self {
        Self {
            inner: Inner::Split(values.into_vec().into_iter()),
        }
    }

    pub(crate) fn slots(slots: Box<[Slot<V>]>) -> Self {
        Self {
            inner: Inner::Slots(SlotValues(slots.into_vec().into_iter())),
        }
    }
}

impl<K, V> Iterator for IntoValues<K, V> {
    type Item = V;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next(|entry| entry.1)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    fn count(self) -> usize {
        self.inner.count()
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(init, |entry| entry.1, f)
    }
}

impl<K, V> DoubleEndedIterator for IntoValues<K, V> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.next_back(|entry| entry.1)
    }

    fn rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.rfold(init, |entry| entry.1, f)
    }
}

impl<K, V> ExactSizeIterator for IntoValues<K, V> {
    fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<K, V> FusedIterator for IntoValues<K, V> {}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{format, vec};

    #[test]
    fn test_iter() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3), ("Tom", 4)];
        let iter = Iter::new(&entries);
        assert_eq!(entries.len(), iter.len());

        let collected: Vec<_> = iter.collect();
        assert_eq!(collected, vec![(&"Alice", &1), (&"Bob", &2), (&"Sandy", &3), (&"Tom", &4)]);
    }

    #[test]
    fn test_iter_count() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3), ("Tom", 4)];
        let iter = Iter::new(&entries);
        assert_eq!(entries.len(), iter.len());
        assert_eq!(entries.len(), iter.count());
    }

    #[test]
    fn test_iter_empty() {
        let entries: Vec<(&str, i32)> = vec![];
        let mut iter = Iter::new(&entries);
        assert_eq!(iter.len(), 0);
        assert!(iter.next().is_none());
    }

    #[test]
    fn test_iter_debug() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let iter = Iter::new(&entries);

        let debug_str = format!("{iter:?}");
        assert!(debug_str.contains("Alice"));
        assert!(debug_str.contains("Bob"));
    }

    #[test]
    fn test_iter_mut() {
        let mut entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3), ("Tom", 4)];
        let iter_mut = IterMut::new(&mut entries);

        for (_, v) in iter_mut {
            *v += 1;
        }

        let expected = vec![("Alice", 2), ("Bob", 3), ("Sandy", 4), ("Tom", 5)];
        assert_eq!(entries, expected);
    }

    #[test]
    fn test_iter_mut_count() {
        let mut entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3), ("Tom", 4)];
        let iter_mut = IterMut::new(&mut entries);
        assert_eq!(iter_mut.count(), 4);
    }

    #[test]
    fn test_iter_mut_empty() {
        let mut entries: Vec<(&str, i32)> = vec![];
        let mut iter_mut = IterMut::new(&mut entries);
        assert_eq!(iter_mut.len(), 0);
        assert!(iter_mut.next().is_none());
    }

    #[test]
    fn test_iter_size_hint() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let iter = Iter::new(&entries);

        assert_eq!(iter.size_hint(), (2, Some(2)));
    }

    #[test]
    fn test_iter_mut_size_hint() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let iter_mut = IterMut::new(&mut entries);

        assert_eq!(iter_mut.size_hint(), (2, Some(2)));
    }

    #[test]
    fn test_iter_clone() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let iter = Iter::new(&entries);
        let iter_clone = iter.clone();

        let collected: Vec<_> = iter_clone.collect();
        assert_eq!(collected, vec![(&"Alice", &1), (&"Bob", &2)]);
    }

    #[test]
    fn test_iter_mut_debug() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let iter_mut = IterMut::new(&mut entries);

        let debug_str = format!("{iter_mut:?}");
        assert!(debug_str.contains("Alice"));
        assert!(debug_str.contains("Bob"));
    }

    #[test]
    fn test_keys() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let keys = Keys::new(&entries);
        assert_eq!(entries.len(), keys.len());

        let collected: Vec<_> = keys.collect();
        assert_eq!(collected, vec![&"Alice", &"Bob"]);
    }

    #[test]
    fn test_keys_count() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let keys = Keys::new(&entries);
        assert_eq!(keys.count(), 2);
    }

    #[test]
    fn test_keys_empty() {
        let entries: Vec<(&str, i32)> = vec![];
        let mut keys = Keys::new(&entries);
        assert_eq!(keys.len(), 0);
        assert!(keys.next().is_none());
    }

    #[test]
    fn test_keys_size_hint() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let keys = Keys::new(&entries);

        assert_eq!(keys.size_hint(), (2, Some(2)));
    }

    #[test]
    fn test_keys_clone() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let keys = Keys::new(&entries);
        let keys_clone = keys.clone();

        let collected: Vec<_> = keys_clone.collect();
        assert_eq!(collected, vec![&"Alice", &"Bob"]);
    }

    #[test]
    fn test_keys_debug() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let keys = Keys::new(&entries);

        let debug_str = format!("{keys:?}");
        assert!(debug_str.contains("Alice"));
        assert!(debug_str.contains("Bob"));
    }

    #[test]
    fn test_values() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let values = Values::new(&entries);
        assert_eq!(entries.len(), values.len());

        let collected: Vec<_> = values.collect();
        assert_eq!(collected, vec![&1, &2]);
    }

    #[test]
    fn test_values_count() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let values = Values::new(&entries);
        assert_eq!(values.count(), 2);
    }

    #[test]
    fn test_values_empty() {
        let entries: Vec<(&str, i32)> = vec![];
        let mut values = Values::new(&entries);
        assert_eq!(values.len(), 0);
        assert!(values.next().is_none());
    }

    #[test]
    fn test_values_size_hint() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let values = Values::new(&entries);

        assert_eq!(values.size_hint(), (2, Some(2)));
    }

    #[test]
    fn test_values_clone() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let values = Values::new(&entries);
        let values_clone = values.clone();

        let collected: Vec<_> = values_clone.collect();
        assert_eq!(collected, vec![&1, &2]);
    }

    #[test]
    fn test_values_debug() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let values = Values::new(&entries);

        let debug_str = format!("{values:?}");
        assert!(debug_str.contains('1'));
        assert!(debug_str.contains('2'));
    }

    #[test]
    fn test_into_keys() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_keys = IntoKeys::new(entries.into_boxed_slice());
        assert_eq!(into_keys.len(), 2);

        let collected: Vec<_> = into_keys.collect();
        assert_eq!(collected, vec!["Alice", "Bob"]);
    }

    #[test]
    fn test_into_keys_count() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_keys = IntoKeys::new(entries.into_boxed_slice());
        assert_eq!(into_keys.count(), 2);
    }

    #[test]
    fn test_into_keys_empty() {
        let entries: Vec<(&str, i32)> = vec![];
        let mut into_keys = IntoKeys::new(entries.into_boxed_slice());
        assert_eq!(into_keys.len(), 0);
        assert!(into_keys.next().is_none());
    }

    #[test]
    fn test_into_keys_size_hint() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_keys = IntoKeys::new(entries.into_boxed_slice());

        assert_eq!(into_keys.size_hint(), (2, Some(2)));
    }

    #[test]
    fn test_into_values() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_values = IntoValues::new(entries.into_boxed_slice());
        assert_eq!(into_values.len(), 2);

        let collected: Vec<_> = into_values.collect();
        assert_eq!(collected, vec![1, 2]);
    }

    #[test]
    fn test_into_values_count() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_values = IntoValues::new(entries.into_boxed_slice());
        assert_eq!(into_values.count(), 2);
    }

    #[test]
    fn test_into_values_empty() {
        let entries: Vec<(&str, i32)> = vec![];
        let mut into_values = IntoValues::new(entries.into_boxed_slice());
        assert_eq!(into_values.len(), 0);
        assert!(into_values.next().is_none());
    }

    #[test]
    fn test_into_values_size_hint() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_values = IntoValues::new(entries.into_boxed_slice());
        assert_eq!(into_values.size_hint(), (2, Some(2)));
    }

    #[test]
    fn test_values_mut() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let values_mut = ValuesMut::new(&mut entries);
        assert_eq!(values_mut.len(), 2);

        for v in values_mut {
            *v += 1;
        }

        let expected = vec![("Alice", 2), ("Bob", 3)];
        assert_eq!(entries, expected);
    }

    #[test]
    fn test_values_mut_count() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let values_mut = ValuesMut::new(&mut entries);
        assert_eq!(values_mut.count(), 2);
    }

    #[test]
    fn test_values_mut_empty() {
        let mut entries: Vec<(&str, i32)> = vec![];
        let mut values_mut = ValuesMut::new(&mut entries);
        assert_eq!(values_mut.len(), 0);
        assert!(values_mut.next().is_none());
    }

    #[test]
    fn test_values_mut_size_hint() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let values_mut = ValuesMut::new(&mut entries);
        assert_eq!(values_mut.size_hint(), (2, Some(2)));
    }

    #[test]
    fn test_values_mut_debug() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let values_mut = ValuesMut::new(&mut entries);

        let debug_str = format!("{values_mut:?}");
        assert!(debug_str.contains("Alice"));
        assert!(debug_str.contains("Bob"));
    }

    #[test]
    fn test_into_iter() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3), ("Tom", 4)];
        let into_iter = IntoIter::new(entries.into_boxed_slice());
        assert_eq!(into_iter.len(), 4);

        let collected: Vec<_> = into_iter.collect();
        assert_eq!(collected, vec![("Alice", 1), ("Bob", 2), ("Sandy", 3), ("Tom", 4)]);
    }

    #[test]
    fn test_into_iter_count() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3), ("Tom", 4)];
        let into_iter = IntoIter::new(entries.into_boxed_slice());
        assert_eq!(into_iter.count(), 4);
    }

    #[test]
    fn test_into_iter_empty() {
        let entries: Vec<(&str, i32)> = vec![];
        let mut into_iter = IntoIter::new(entries.into_boxed_slice());
        assert_eq!(into_iter.len(), 0);
        assert!(into_iter.next().is_none());
    }

    #[test]
    fn test_into_iter_size_hint() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_iter = IntoIter::new(entries.into_boxed_slice());

        assert_eq!(into_iter.size_hint(), (2, Some(2)));
    }

    #[test]
    fn test_into_iter_debug() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_iter = IntoIter::new(entries.into_boxed_slice());

        let debug_str = format!("{into_iter:?}");
        assert!(debug_str.contains("Alice"));
        assert!(debug_str.contains("Bob"));
    }

    #[test]
    fn test_iter_rev() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3), ("Tom", 4)];
        let iter = Iter::new(&entries);
        let collected: Vec<_> = iter.rev().collect();
        assert_eq!(collected, vec![(&"Tom", &4), (&"Sandy", &3), (&"Bob", &2), (&"Alice", &1)]);
    }

    #[test]
    fn test_iter_next_back() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let mut iter = Iter::new(&entries);
        assert_eq!(iter.next(), Some((&"Alice", &1)));
        assert_eq!(iter.next_back(), Some((&"Sandy", &3)));
        assert_eq!(iter.next(), Some((&"Bob", &2)));
        assert_eq!(iter.next_back(), None);
    }

    #[test]
    fn test_iter_rfold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let iter = Iter::new(&entries);
        let result: Vec<_> = iter.rfold(Vec::new(), |mut acc, (k, v)| {
            acc.push((k, v));
            acc
        });
        assert_eq!(result, vec![(&"Bob", &2), (&"Alice", &1)]);
    }

    #[test]
    fn test_iter_fold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let iter = Iter::new(&entries);
        let result: Vec<_> = iter.fold(Vec::new(), |mut acc, (k, v)| {
            acc.push((k, v));
            acc
        });
        assert_eq!(result, vec![(&"Alice", &1), (&"Bob", &2)]);
    }

    #[test]
    fn test_iter_mut_rev() {
        let mut entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let iter_mut = IterMut::new(&mut entries);
        let collected: Vec<_> = iter_mut.rev().map(|(k, v)| (*k, *v)).collect();
        assert_eq!(collected, vec![("Sandy", 3), ("Bob", 2), ("Alice", 1)]);
    }

    #[test]
    fn test_iter_mut_next_back() {
        let mut entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let mut iter_mut = IterMut::new(&mut entries);
        assert_eq!(iter_mut.next().map(|(k, v)| (*k, *v)), Some(("Alice", 1)));
        assert_eq!(iter_mut.next_back().map(|(k, v)| (*k, *v)), Some(("Sandy", 3)));
        assert_eq!(iter_mut.next().map(|(k, v)| (*k, *v)), Some(("Bob", 2)));
        assert_eq!(iter_mut.next_back(), None);
    }

    #[test]
    fn test_iter_mut_rfold() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let iter_mut = IterMut::new(&mut entries);
        let result: Vec<_> = iter_mut.rfold(Vec::new(), |mut acc, (k, v)| {
            acc.push((*k, *v));
            acc
        });
        assert_eq!(result, vec![("Bob", 2), ("Alice", 1)]);
    }

    #[test]
    fn test_iter_mut_fold() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let iter_mut = IterMut::new(&mut entries);
        let result: Vec<_> = iter_mut.fold(Vec::new(), |mut acc, (k, v)| {
            acc.push((*k, *v));
            acc
        });
        assert_eq!(result, vec![("Alice", 1), ("Bob", 2)]);
    }

    #[test]
    fn test_keys_rev() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let keys = Keys::new(&entries);
        let collected: Vec<_> = keys.rev().collect();
        assert_eq!(collected, vec![&"Sandy", &"Bob", &"Alice"]);
    }

    #[test]
    fn test_keys_next_back() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let mut keys = Keys::new(&entries);
        assert_eq!(keys.next(), Some(&"Alice"));
        assert_eq!(keys.next_back(), Some(&"Sandy"));
        assert_eq!(keys.next(), Some(&"Bob"));
        assert_eq!(keys.next_back(), None);
    }

    #[test]
    fn test_keys_rfold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let keys = Keys::new(&entries);
        let result: Vec<_> = keys.rfold(Vec::new(), |mut acc, k| {
            acc.push(k);
            acc
        });
        assert_eq!(result, vec![&"Bob", &"Alice"]);
    }

    #[test]
    fn test_keys_fold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let keys = Keys::new(&entries);
        let result: Vec<_> = keys.fold(Vec::new(), |mut acc, k| {
            acc.push(k);
            acc
        });
        assert_eq!(result, vec![&"Alice", &"Bob"]);
    }

    #[test]
    fn test_values_rev() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let values = Values::new(&entries);
        let collected: Vec<_> = values.rev().collect();
        assert_eq!(collected, vec![&3, &2, &1]);
    }

    #[test]
    fn test_values_next_back() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let mut values = Values::new(&entries);
        assert_eq!(values.next(), Some(&1));
        assert_eq!(values.next_back(), Some(&3));
        assert_eq!(values.next(), Some(&2));
        assert_eq!(values.next_back(), None);
    }

    #[test]
    fn test_values_rfold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let values = Values::new(&entries);
        let result: Vec<_> = values.rfold(Vec::new(), |mut acc, v| {
            acc.push(v);
            acc
        });
        assert_eq!(result, vec![&2, &1]);
    }

    #[test]
    fn test_values_fold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let values = Values::new(&entries);
        let result: Vec<_> = values.fold(Vec::new(), |mut acc, v| {
            acc.push(v);
            acc
        });
        assert_eq!(result, vec![&1, &2]);
    }

    #[test]
    fn test_values_mut_rev() {
        let mut entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let values_mut = ValuesMut::new(&mut entries);
        let collected: Vec<_> = values_mut.rev().map(|v| *v).collect();
        assert_eq!(collected, vec![3, 2, 1]);
    }

    #[test]
    fn test_values_mut_next_back() {
        let mut entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let mut values_mut = ValuesMut::new(&mut entries);
        assert_eq!(values_mut.next().map(|v| *v), Some(1));
        assert_eq!(values_mut.next_back().map(|v| *v), Some(3));
        assert_eq!(values_mut.next().map(|v| *v), Some(2));
        assert_eq!(values_mut.next_back(), None);
    }

    #[test]
    fn test_values_mut_rfold() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let values_mut = ValuesMut::new(&mut entries);
        let result: Vec<_> = values_mut.rfold(Vec::new(), |mut acc, v| {
            acc.push(*v);
            acc
        });
        assert_eq!(result, vec![2, 1]);
    }

    #[test]
    fn test_values_mut_fold() {
        let mut entries = vec![("Alice", 1), ("Bob", 2)];
        let values_mut = ValuesMut::new(&mut entries);
        let result: Vec<_> = values_mut.fold(Vec::new(), |mut acc, v| {
            acc.push(*v);
            acc
        });
        assert_eq!(result, vec![1, 2]);
    }

    #[test]
    fn test_into_iter_rev() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let into_iter = IntoIter::new(entries.into_boxed_slice());
        let collected: Vec<_> = into_iter.rev().collect();
        assert_eq!(collected, vec![("Sandy", 3), ("Bob", 2), ("Alice", 1)]);
    }

    #[test]
    fn test_into_iter_next_back() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let mut into_iter = IntoIter::new(entries.into_boxed_slice());
        assert_eq!(into_iter.next(), Some(("Alice", 1)));
        assert_eq!(into_iter.next_back(), Some(("Sandy", 3)));
        assert_eq!(into_iter.next(), Some(("Bob", 2)));
        assert_eq!(into_iter.next_back(), None);
    }

    #[test]
    fn test_into_iter_rfold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_iter = IntoIter::new(entries.into_boxed_slice());
        let result: Vec<_> = into_iter.rfold(Vec::new(), |mut acc, (k, v)| {
            acc.push((k, v));
            acc
        });
        assert_eq!(result, vec![("Bob", 2), ("Alice", 1)]);
    }

    #[test]
    fn test_into_iter_fold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_iter = IntoIter::new(entries.into_boxed_slice());
        let result: Vec<_> = into_iter.fold(Vec::new(), |mut acc, (k, v)| {
            acc.push((k, v));
            acc
        });
        assert_eq!(result, vec![("Alice", 1), ("Bob", 2)]);
    }

    #[test]
    fn test_into_keys_rev() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let into_keys = IntoKeys::new(entries.into_boxed_slice());
        let collected: Vec<_> = into_keys.rev().collect();
        assert_eq!(collected, vec!["Sandy", "Bob", "Alice"]);
    }

    #[test]
    fn test_into_keys_next_back() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let mut into_keys = IntoKeys::new(entries.into_boxed_slice());
        assert_eq!(into_keys.next(), Some("Alice"));
        assert_eq!(into_keys.next_back(), Some("Sandy"));
        assert_eq!(into_keys.next(), Some("Bob"));
        assert_eq!(into_keys.next_back(), None);
    }

    #[test]
    fn test_into_keys_rfold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_keys = IntoKeys::new(entries.into_boxed_slice());
        let result: Vec<_> = into_keys.rfold(Vec::new(), |mut acc, k| {
            acc.push(k);
            acc
        });
        assert_eq!(result, vec!["Bob", "Alice"]);
    }

    #[test]
    fn test_into_keys_fold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_keys = IntoKeys::new(entries.into_boxed_slice());
        let result: Vec<_> = into_keys.fold(Vec::new(), |mut acc, k| {
            acc.push(k);
            acc
        });
        assert_eq!(result, vec!["Alice", "Bob"]);
    }

    #[test]
    fn test_into_values_rev() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let into_values = IntoValues::new(entries.into_boxed_slice());
        let collected: Vec<_> = into_values.rev().collect();
        assert_eq!(collected, vec![3, 2, 1]);
    }

    #[test]
    fn test_into_values_next_back() {
        let entries = vec![("Alice", 1), ("Bob", 2), ("Sandy", 3)];
        let mut into_values = IntoValues::new(entries.into_boxed_slice());
        assert_eq!(into_values.next(), Some(1));
        assert_eq!(into_values.next_back(), Some(3));
        assert_eq!(into_values.next(), Some(2));
        assert_eq!(into_values.next_back(), None);
    }

    #[test]
    fn test_into_values_rfold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_values = IntoValues::new(entries.into_boxed_slice());
        let result: Vec<_> = into_values.rfold(Vec::new(), |mut acc, v| {
            acc.push(v);
            acc
        });
        assert_eq!(result, vec![2, 1]);
    }

    #[test]
    fn test_into_values_fold() {
        let entries = vec![("Alice", 1), ("Bob", 2)];
        let into_values = IntoValues::new(entries.into_boxed_slice());
        let result: Vec<_> = into_values.fold(Vec::new(), |mut acc, v| {
            acc.push(v);
            acc
        });
        assert_eq!(result, vec![1, 2]);
    }

    /// Checks every method of an iterator over three entries, where `$make` creates a new instance.
    macro_rules! check_split {
        ($make:expr, $a:expr, $b:expr, $c:expr) => {{
            let mut iter = $make;
            assert_eq!(iter.len(), 3);
            assert_eq!(iter.size_hint(), (3, Some(3)));
            assert_eq!(iter.next(), Some($a));
            assert_eq!(iter.next_back(), Some($c));
            assert_eq!(iter.len(), 1);
            assert_eq!(iter.next(), Some($b));
            assert_eq!(iter.next(), None);
            assert_eq!(iter.next_back(), None);

            assert_eq!($make.count(), 3);

            let mut visited = vec![];
            $make.fold((), |(), item| visited.push(format!("{item:?}")));
            assert_eq!(visited, [format!("{:?}", $a), format!("{:?}", $b), format!("{:?}", $c)]);

            let mut visited = vec![];
            $make.rfold((), |(), item| visited.push(format!("{item:?}")));
            assert_eq!(visited, [format!("{:?}", $c), format!("{:?}", $b), format!("{:?}", $a)]);
        }};
    }

    #[test]
    fn split_borrowing_iterators() {
        let keys = ["Alice", "Bob", "Sandy"];
        let values = [1, 2, 3];

        check_split!(Iter::split(&keys, &values), (&"Alice", &1), (&"Bob", &2), (&"Sandy", &3));
        check_split!(Iter::split(&keys, &values).clone(), (&"Alice", &1), (&"Bob", &2), (&"Sandy", &3));
        check_split!(Keys::<_, i32>::split(&keys), &"Alice", &"Bob", &"Sandy");
        check_split!(Values::<&str, _>::split(&values), &1, &2, &3);

        assert_eq!(
            format!("{:?}", Iter::split(&keys, &values)),
            r#"[("Alice", 1), ("Bob", 2), ("Sandy", 3)]"#
        );
        assert_eq!(format!("{:?}", Keys::<_, i32>::split(&keys)), r#"["Alice", "Bob", "Sandy"]"#);
        assert_eq!(format!("{:?}", Values::<&str, _>::split(&values)), "[1, 2, 3]");
    }

    #[test]
    fn split_mutable_iterators() {
        let mut keys = ["Alice", "Bob", "Sandy"];
        let mut values = [1, 2, 3];

        check_split!(
            IterMut::split(&mut keys, &mut values),
            (&"Alice", &mut 1),
            (&"Bob", &mut 2),
            (&"Sandy", &mut 3)
        );
        check_split!(ValuesMut::<&str, _>::split(&mut values), &mut 1, &mut 2, &mut 3);

        for (_, v) in IterMut::split(&mut keys, &mut values) {
            *v += 1;
        }

        for v in ValuesMut::<&str, _>::split(&mut values) {
            *v *= 10;
        }

        assert_eq!(values, [20, 30, 40]);
        assert_eq!(format!("{:?}", ValuesMut::<&str, _>::split(&mut values)), "IterMut([20, 30, 40])");
    }

    #[test]
    fn split_consuming_iterators() {
        let keys = || Box::from(["Alice", "Bob", "Sandy"]);
        let values = || Box::from([1, 2, 3]);

        check_split!(IntoIter::split(keys(), values()), ("Alice", 1), ("Bob", 2), ("Sandy", 3));
        check_split!(IntoKeys::<_, i32>::split(keys()), "Alice", "Bob", "Sandy");
        check_split!(IntoValues::<&str, _>::split(values()), 1, 2, 3);
    }

    #[test]
    fn slot_iterators() {
        let mut keys = ["Alice", "Bob", "Sandy"];
        let mut slots = [([7; 2], 1), ([8; 2], 2), ([9; 2], 3)];

        check_split!(Iter::slots(&keys, &slots), (&"Alice", &1), (&"Bob", &2), (&"Sandy", &3));
        check_split!(Iter::slots(&keys, &slots).clone(), (&"Alice", &1), (&"Bob", &2), (&"Sandy", &3));
        check_split!(Values::<&str, _>::slots(&slots), &1, &2, &3);
        assert_eq!(
            format!("{:?}", Iter::slots(&keys, &slots)),
            r#"[("Alice", 1), ("Bob", 2), ("Sandy", 3)]"#
        );
        assert_eq!(format!("{:?}", Values::<&str, _>::slots(&slots)), "[1, 2, 3]");

        check_split!(
            IterMut::slots(&mut keys, &mut slots),
            (&"Alice", &mut 1),
            (&"Bob", &mut 2),
            (&"Sandy", &mut 3)
        );
        check_split!(ValuesMut::<&str, _>::slots(&mut slots), &mut 1, &mut 2, &mut 3);

        for (_, v) in IterMut::slots(&mut keys, &mut slots) {
            *v += 1;
        }

        for v in ValuesMut::<&str, _>::slots(&mut slots) {
            *v *= 10;
        }

        let slots = || Box::from(slots);
        assert_ne!(format!("{:?}", ValuesMut::<&str, _>::slots(&mut slots())), "");
        check_split!(IntoIter::slots(Box::from(keys), slots()), ("Alice", 20), ("Bob", 30), ("Sandy", 40));
        check_split!(IntoValues::<&str, _>::slots(slots()), 20, 30, 40);
    }
}
