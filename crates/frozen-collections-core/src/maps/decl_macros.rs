//! Implementation of declarative macros.

macro_rules! common_primary_funcs {
    ($const_len:ident, $($entries:ident)+) => {
        #[doc = include_str!("../doc_snippets/iter.md")]
        #[must_use]
        pub fn iter(&self) -> Iter<'_, K, V> {
            Iter::new(&self$(. $entries)+)
        }

        #[doc = include_str!("../doc_snippets/iter_mut.md")]
        #[must_use]
        pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
            IterMut::new(self$(. $entries)+.as_mut())
        }

        #[must_use]
        fn into_iter(self) -> IntoIter<K, V> {
            IntoIter::new(self$(. $entries)+.into())
        }

        #[doc = include_str!("../doc_snippets/keys.md")]
        #[must_use]
        pub fn keys(&self) -> Keys<'_, K, V> {
            Keys::new(&self$(. $entries)+)
        }

        #[doc = include_str!("../doc_snippets/into_keys.md")]
        #[must_use]
        pub fn into_keys(self) -> IntoKeys<K, V> {
            IntoKeys::new(alloc::vec::Vec::from(self$(. $entries)+).into_boxed_slice())
        }

        #[doc = include_str!("../doc_snippets/values.md")]
        #[must_use]
        pub fn values(&self) -> Values<'_, K, V> {
            Values::new(&self$(. $entries)+)
        }

        #[doc = include_str!("../doc_snippets/values_mut.md")]
        #[must_use]
        pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
            ValuesMut::new(self$(. $entries)+.as_mut())
        }

        #[doc = include_str!("../doc_snippets/into_values.md")]
        #[must_use]
        pub fn into_values(self) -> IntoValues<K, V> {
            IntoValues::new(alloc::vec::Vec::from(self$(. $entries)+).into_boxed_slice())
        }

        common_primary_funcs!(@len $const_len);
    };

    (@len const_len) => {
        #[doc = include_str!("../doc_snippets/len.md")]
        #[inline]
        #[must_use]
        pub const fn len(&self) -> usize {
            self.entries.len()
        }

        #[doc = include_str!("../doc_snippets/is_empty.md")]
        #[inline]
        #[must_use]
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }
    };

    (@len non_const_len) => {
        #[doc = include_str!("../doc_snippets/len.md")]
        #[inline]
        #[must_use]
        pub fn len(&self) -> usize {
            self.entries.len()
        }

        #[doc = include_str!("../doc_snippets/is_empty.md")]
        #[inline]
        #[must_use]
        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }
    };
}

macro_rules! debug_trait_funcs {
    () => {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            let pairs = self.iter().map(|x| (x.0, x.1));
            f.debug_map().entries(pairs).finish()
        }
    };
}

macro_rules! dense_scalar_lookup_primary_funcs {
    () => {
        #[doc = include_str!("../doc_snippets/get.md")]
        #[inline]
        pub fn get<Q>(&self, key: &Q) -> Option<&V>
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            (index >= self.min && index <= self.max).then(|| {
                // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                #[expect(unsafe_code, reason = "Index validated against min..=max and entries length")]
                let entry = unsafe { self.entries.get_unchecked(index - self.min) };
                &entry.1
            })
        }

        #[doc = include_str!("../doc_snippets/get_mut.md")]
        #[inline]
        pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            (index >= self.min && index <= self.max).then(|| {
                // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                #[expect(unsafe_code, reason = "Index validated against min..=max and entries length")]
                let entry = unsafe { self.entries.get_unchecked_mut(index - self.min) };
                &mut entry.1
            })
        }

        #[doc = include_str!("../doc_snippets/get_key_value.md")]
        #[inline]
        pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            (index >= self.min && index <= self.max).then(|| {
                // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                #[expect(unsafe_code, reason = "Index validated against min..=max and entries length")]
                let entry = unsafe { self.entries.get_unchecked(index - self.min) };
                (&entry.0, &entry.1)
            })
        }

        #[doc = include_str!("../doc_snippets/contains_key.md")]
        #[inline]
        #[must_use]
        pub fn contains_key<Q>(&self, key: &Q) -> bool
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            index >= self.min && index <= self.max
        }

        #[inline]
        fn find_index<Q>(&self, key: &Q) -> Option<usize>
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            (index >= self.min && index <= self.max).then(|| index - self.min)
        }

        get_disjoint_mut_funcs!("Scalar");
    };
}

/// Search functions for maps with parallel `keys` and `values` fields of equal length, where `keys` uses the Eytzinger layout.
macro_rules! eytzinger_search_primary_funcs {
    () => {
        #[doc = include_str!("../doc_snippets/get.md")]
        #[inline]
        pub fn get<Q>(&self, key: &Q) -> Option<&V>
        where
            Q: ?Sized + Comparable<K>,
        {
            let index = self.find_index(key)?;
            // SAFETY: find_index returns an in-bounds index into keys, and values has the same length
            #[expect(unsafe_code, reason = "find_index returns an in-bounds index")]
            let value = unsafe { self.values.get_unchecked(index) };
            Some(value)
        }

        #[doc = include_str!("../doc_snippets/get_mut.md")]
        #[inline]
        pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
        where
            Q: ?Sized + Comparable<K>,
        {
            let index = self.find_index(key)?;
            // SAFETY: find_index returns an in-bounds index into keys, and values has the same length
            #[expect(unsafe_code, reason = "find_index returns an in-bounds index")]
            let value = unsafe { self.values.get_unchecked_mut(index) };
            Some(value)
        }

        #[doc = include_str!("../doc_snippets/get_key_value.md")]
        #[inline]
        pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
        where
            Q: ?Sized + Comparable<K>,
        {
            let index = self.find_index(key)?;
            // SAFETY: find_index returns an in-bounds index into keys
            #[expect(unsafe_code, reason = "find_index returns an in-bounds index")]
            let key = unsafe { self.keys.get_unchecked(index) };
            // SAFETY: values has the same length as keys
            #[expect(unsafe_code, reason = "find_index returns an in-bounds index")]
            let value = unsafe { self.values.get_unchecked(index) };
            Some((key, value))
        }

        #[doc = include_str!("../doc_snippets/contains_key.md")]
        #[inline]
        #[must_use]
        pub fn contains_key<Q>(&self, key: &Q) -> bool
        where
            Q: ?Sized + Comparable<K>,
        {
            self.find_index(key).is_some()
        }

        #[inline]
        fn find_index<Q>(&self, key: &Q) -> Option<usize>
        where
            Q: ?Sized + Comparable<K>,
        {
            eytzinger_search_by(&self.keys, |k| key.compare(k).reverse())
        }

        get_disjoint_mut_funcs!("Split");
    };
}

/// Like `common_primary_funcs`, for maps with parallel `keys` and `values` fields of equal length.
macro_rules! split_primary_funcs {
    ($const_len:ident) => {
        #[doc = include_str!("../doc_snippets/iter.md")]
        #[must_use]
        pub fn iter(&self) -> Iter<'_, K, V> {
            Iter::split(&self.keys, &self.values)
        }

        #[doc = include_str!("../doc_snippets/iter_mut.md")]
        #[must_use]
        pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
            IterMut::split(&self.keys, &mut self.values)
        }

        #[must_use]
        fn into_iter(self) -> IntoIter<K, V> {
            IntoIter::split(alloc::vec::Vec::from(self.keys).into_boxed_slice(), alloc::vec::Vec::from(self.values).into_boxed_slice())
        }

        #[doc = include_str!("../doc_snippets/keys.md")]
        #[must_use]
        pub fn keys(&self) -> Keys<'_, K, V> {
            Keys::split(&self.keys)
        }

        #[doc = include_str!("../doc_snippets/into_keys.md")]
        #[must_use]
        pub fn into_keys(self) -> IntoKeys<K, V> {
            IntoKeys::split(alloc::vec::Vec::from(self.keys).into_boxed_slice())
        }

        #[doc = include_str!("../doc_snippets/values.md")]
        #[must_use]
        pub fn values(&self) -> Values<'_, K, V> {
            Values::split(&self.values)
        }

        #[doc = include_str!("../doc_snippets/values_mut.md")]
        #[must_use]
        pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
            ValuesMut::split(&mut self.values)
        }

        #[doc = include_str!("../doc_snippets/into_values.md")]
        #[must_use]
        pub fn into_values(self) -> IntoValues<K, V> {
            IntoValues::split(alloc::vec::Vec::from(self.values).into_boxed_slice())
        }

        split_primary_funcs!(@len $const_len);
    };

    (@len const_len) => {
        #[doc = include_str!("../doc_snippets/len.md")]
        #[inline]
        #[must_use]
        pub const fn len(&self) -> usize {
            self.keys.len()
        }

        #[doc = include_str!("../doc_snippets/is_empty.md")]
        #[inline]
        #[must_use]
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }
    };

    (@len non_const_len) => {
        #[doc = include_str!("../doc_snippets/len.md")]
        #[inline]
        #[must_use]
        pub fn len(&self) -> usize {
            self.keys.len()
        }

        #[doc = include_str!("../doc_snippets/is_empty.md")]
        #[inline]
        #[must_use]
        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }
    };
}

macro_rules! get_disjoint_mut_funcs {
    ("Split") => {
        #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
        pub fn get_disjoint_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: ?Sized + Eq + Comparable<K>,
        {
            get_disjoint_mut_funcs!(@safe_body, self, keys, &mut self.values,);
        }

        #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
        #[expect(unsafe_code, reason = "Unsafe API for caller-guaranteed disjoint keys")]
        pub unsafe fn get_disjoint_unchecked_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: ?Sized + Comparable<K>,
        {
            get_disjoint_mut_funcs!(@unsafe_body, self, keys, &mut self.values,);
        }
    };

    ("Scalar") => {
        #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
        pub fn get_disjoint_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: Eq + Comparable<K> + Scalar,
        {
            get_disjoint_mut_funcs!(@safe_body, self, keys, &mut self.entries, .1);
        }

        #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
        #[expect(unsafe_code, reason = "Unsafe API for caller-guaranteed disjoint keys")]
        pub unsafe fn get_disjoint_unchecked_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: Comparable<K> + Scalar,
        {
            get_disjoint_mut_funcs!(@unsafe_body, self, keys, &mut self.entries, .1);
        }
    };

    (@safe_body, $self:ident, $keys:ident, $entries:expr, $($field:tt)*) => {
        if crate::utils::has_duplicates(&$keys) {
            crate::utils::cold();
            panic!("duplicate keys found");
        }

        let indices: [Option<usize>; N] = ::core::array::from_fn(|i| $self.find_index($keys[i]));
        for i in 0..N {
            if let Some(a) = indices[i] {
                for j in (i + 1)..N {
                    if indices[j] == Some(a) {
                        crate::utils::cold();
                        panic!("duplicate keys found");
                    }
                }
            }
        }

        let entries: &mut [_] = $entries;
        let base_ptr = entries.as_mut_ptr();
        return indices.map(|opt| {
            opt.map(|idx| {
                // SAFETY: `idx` was produced by `find_index` (so `idx < entries.len()`),
                // all `Some(idx)` values were verified distinct above, and `base_ptr`
                // comes from a single mutable slice borrow with no intervening re-borrows.
                #[expect(unsafe_code, reason = "Distinct in-bounds indices from a single mutable slice borrow")]
                unsafe { &mut (*base_ptr.add(idx))$($field)* }
            })
        });
    };

    (@unsafe_body, $self:ident, $keys:ident, $entries:expr, $($field:tt)*) => {
        let indices: [Option<usize>; N] = ::core::array::from_fn(|i| $self.find_index($keys[i]));
        let entries: &mut [_] = $entries;
        let base_ptr = entries.as_mut_ptr();
        return indices.map(|opt| {
            opt.map(|idx| {
                // SAFETY: `idx` was produced by `find_index` (so `idx < entries.len()`),
                // the caller guarantees all keys refer to distinct entries, and `base_ptr`
                // comes from a single mutable slice borrow with no intervening re-borrows.
                #[expect(unsafe_code, reason = "Caller-guaranteed distinct in-bounds indices from a single mutable slice borrow")]
                unsafe { &mut (*base_ptr.add(idx))$($field)* }
            })
        });
    };
}

macro_rules! hash_primary_funcs {
    () => {
        #[doc = include_str!("../doc_snippets/get.md")]
        #[inline]
        pub fn get<Q>(&self, key: &Q) -> Option<&V>
        where
            Q: ?Sized + Equivalent<K>,
            H: KeyEq<Q, K>,
        {
            self.entries
                .find(self.hasher.hash_one(key), |entry| self.hasher.key_eq(key, &entry.0))
                .map(|(_, v)| v)
        }

        #[doc = include_str!("../doc_snippets/get_mut.md")]
        #[inline]
        pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
        where
            Q: ?Sized + Equivalent<K>,
            H: KeyEq<Q, K>,
        {
            self.entries
                .find_mut(self.hasher.hash_one(key), |entry| self.hasher.key_eq(key, &entry.0))
                .map(|(_, v)| v)
        }

        #[doc = include_str!("../doc_snippets/get_key_value.md")]
        #[inline]
        pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
        where
            Q: ?Sized + Equivalent<K>,
            H: KeyEq<Q, K>,
        {
            self.entries
                .find(self.hasher.hash_one(key), |entry| self.hasher.key_eq(key, &entry.0))
                .map(|(k, v)| (k, v))
        }

        #[doc = include_str!("../doc_snippets/contains_key.md")]
        #[inline]
        #[must_use]
        pub fn contains_key<Q>(&self, key: &Q) -> bool
        where
            Q: ?Sized + Equivalent<K>,
            H: KeyEq<Q, K>,
        {
            self.entries
                .contains(self.hasher.hash_one(key), |entry| self.hasher.key_eq(key, &entry.0))
        }

        /// Returns a reference to the value corresponding to the raw UTF-8 byte slice key,
        /// without requiring UTF-8 validation of the query slice.
        #[inline]
        #[must_use]
        pub fn get_bytes(&self, key: impl AsRef<[u8]>) -> Option<&V>
        where
            K: AsRef<str>,
            H: StrBytesHasher,
        {
            let key = key.as_ref();
            self.entries
                .find(self.hasher.hash_one(key), |entry| self.hasher.bytes_eq(key, entry.0.as_ref().as_bytes()))
                .map(|(_, v)| v)
        }

        /// Returns a mutable reference to the value corresponding to the raw UTF-8 byte slice key,
        /// without requiring UTF-8 validation of the query slice.
        #[inline]
        #[must_use]
        pub fn get_bytes_mut(&mut self, key: impl AsRef<[u8]>) -> Option<&mut V>
        where
            K: AsRef<str>,
            H: StrBytesHasher,
        {
            let key = key.as_ref();
            self.entries
                .find_mut(self.hasher.hash_one(key), |entry| self.hasher.bytes_eq(key, entry.0.as_ref().as_bytes()))
                .map(|(_, v)| v)
        }

        /// Returns the key-value pair corresponding to the raw UTF-8 byte slice key,
        /// without requiring UTF-8 validation of the query slice.
        #[inline]
        #[must_use]
        pub fn get_key_value_bytes(&self, key: impl AsRef<[u8]>) -> Option<(&K, &V)>
        where
            K: AsRef<str>,
            H: StrBytesHasher,
        {
            let key = key.as_ref();
            self.entries
                .find(self.hasher.hash_one(key), |entry| self.hasher.bytes_eq(key, entry.0.as_ref().as_bytes()))
                .map(|(k, v)| (k, v))
        }

        /// Returns `true` if the map contains a value for the raw UTF-8 byte slice key,
        /// without requiring UTF-8 validation of the query slice.
        #[inline]
        #[must_use]
        pub fn contains_key_bytes(&self, key: impl AsRef<[u8]>) -> bool
        where
            K: AsRef<str>,
            H: StrBytesHasher,
        {
            let key = key.as_ref();
            self.entries
                .contains(self.hasher.hash_one(key), |entry| self.hasher.bytes_eq(key, entry.0.as_ref().as_bytes()))
        }

        #[inline]
        fn find_index<Q>(&self, key: &Q) -> Option<usize>
        where
            Q: ?Sized + Equivalent<K>,
            H: KeyEq<Q, K>,
        {
            self.entries
                .find_index(self.hasher.hash_one(key), |entry| self.hasher.key_eq(key, &entry.0))
        }

        #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
        pub fn get_disjoint_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: ?Sized + Eq + Equivalent<K>,
            H: KeyEq<Q, K>,
        {
            get_disjoint_mut_funcs!(@safe_body, self, keys, self.entries.entries_mut(), .1);
        }

        #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
        #[expect(unsafe_code, reason = "Unsafe API for caller-guaranteed disjoint keys")]
        pub unsafe fn get_disjoint_unchecked_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: ?Sized + Equivalent<K>,
            H: KeyEq<Q, K>,
        {
            get_disjoint_mut_funcs!(@unsafe_body, self, keys, self.entries.entries_mut(), .1);
        }
    };
}

macro_rules! index_trait_funcs {
    () => {
        type Output = V;

        #[inline]
        fn index(&self, index: &Q) -> &Self::Output {
            self.get(index).expect("index should be valid")
        }
    };
}

macro_rules! into_iterator_trait_funcs {
    () => {
        type Item = (K, V);
        type IntoIter = IntoIter<K, V>;

        fn into_iter(self) -> Self::IntoIter {
            self.into_iter()
        }
    };
}

macro_rules! into_iterator_trait_mut_ref_funcs {
    () => {
        type Item = (&'a K, &'a mut V);
        type IntoIter = IterMut<'a, K, V>;

        fn into_iter(self) -> Self::IntoIter {
            self.iter_mut()
        }
    };
}

macro_rules! into_iterator_trait_ref_funcs {
    () => {
        type Item = (&'a K, &'a V);
        type IntoIter = Iter<'a, K, V>;

        fn into_iter(self) -> Self::IntoIter {
            self.iter()
        }
    };
}

macro_rules! len_trait_funcs {
    () => {
        #[inline]
        fn len(&self) -> usize {
            self.len()
        }

        #[inline]
        fn is_empty(&self) -> bool {
            self.is_empty()
        }
    };
}

macro_rules! map_extras_trait_funcs {
    () => {
        fn get_key_value(&self, key: &Q) -> Option<(&K, &V)> {
            self.get_key_value(key)
        }

        fn get_disjoint_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: Eq,
        {
            self.get_disjoint_mut(keys)
        }

        #[expect(unsafe_code, reason = "Implements unsafe MapExtras trait method")]
        unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N] {
            // SAFETY: The caller is responsible for ensuring that the keys are valid and unique
            unsafe { self.get_disjoint_unchecked_mut(keys) }
        }
    };
}

macro_rules! map_iteration_trait_funcs {
    () => {
        type IntoKeyIterator = IntoKeys<K, V>;
        type IntoValueIterator = IntoValues<K, V>;

        fn iter(&self) -> Self::Iterator<'_> {
            self.iter()
        }

        fn iter_mut(&mut self) -> Self::MutIterator<'_> {
            self.iter_mut()
        }

        fn keys(&self) -> Self::KeyIterator<'_> {
            self.keys()
        }

        fn into_keys(self) -> Self::IntoKeyIterator {
            self.into_keys()
        }

        fn values(&self) -> Self::ValueIterator<'_> {
            self.values()
        }

        fn values_mut(&mut self) -> Self::ValueMutIterator<'_> {
            self.values_mut()
        }

        fn into_values(self) -> Self::IntoValueIterator {
            self.into_values()
        }
    };
}

macro_rules! map_query_trait_funcs {
    () => {
        #[inline]
        fn get(&self, key: &Q) -> Option<&V> {
            self.get(key)
        }

        #[inline]
        fn get_mut(&mut self, key: &Q) -> Option<&mut V> {
            self.get_mut(key)
        }

        #[inline]
        fn contains_key(&self, key: &Q) -> bool {
            self.contains_key(key)
        }
    };
}

macro_rules! partial_eq_trait_funcs {
    () => {
        fn eq(&self, other: &MT) -> bool {
            if self.len() != other.len() {
                return false;
            }

            self.iter().all(|(key, value)| other.get(key).map_or(false, |v| *value == *v))
        }
    };
}

macro_rules! scan_primary_funcs {
    // These scan functions iterate all entries without early return.
    // This is intentional: for small collections (≤4 entries), branchless
    // linear scanning avoids branch misprediction penalties and is faster
    // than an early-return approach.
    () => {
        #[doc = include_str!("../doc_snippets/get.md")]
        #[inline]
        pub fn get<Q>(&self, key: &Q) -> Option<&V>
        where
            Q: ?Sized + Equivalent<K>,
        {
            let mut result = None;
            for entry in &self.entries {
                if key.equivalent(&entry.0) {
                    result = Some(&entry.1);
                }
            }

            result
        }

        #[doc = include_str!("../doc_snippets/get_mut.md")]
        #[inline]
        pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
        where
            Q: ?Sized + Equivalent<K>,
        {
            let mut result = None;
            for entry in &mut self.entries {
                if key.equivalent(&entry.0) {
                    result = Some(&mut entry.1);
                }
            }

            result
        }

        #[doc = include_str!("../doc_snippets/get_key_value.md")]
        #[inline]
        pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
        where
            Q: ?Sized + Equivalent<K>,
        {
            let mut result = None;
            for entry in &self.entries {
                if key.equivalent(&entry.0) {
                    result = Some((&entry.0, &entry.1));
                }
            }

            result
        }

        #[doc = include_str!("../doc_snippets/contains_key.md")]
        #[inline]
        #[must_use]
        pub fn contains_key<Q>(&self, key: &Q) -> bool
        where
            Q: ?Sized + Equivalent<K>,
        {
            let mut result = false;
            for entry in &self.entries {
                if key.equivalent(&entry.0) {
                    result = true;
                }
            }

            result
        }

        /// Returns a reference to the value corresponding to the raw UTF-8 byte slice key,
        /// without requiring UTF-8 validation of the query slice.
        #[inline]
        #[must_use]
        pub fn get_bytes(&self, key: impl AsRef<[u8]>) -> Option<&V>
        where
            K: AsRef<str>,
        {
            let key = key.as_ref();
            let mut result = None;
            for entry in &self.entries {
                if entry.0.as_ref().as_bytes() == key {
                    result = Some(&entry.1);
                }
            }

            result
        }

        /// Returns a mutable reference to the value corresponding to the raw UTF-8 byte slice key,
        /// without requiring UTF-8 validation of the query slice.
        #[inline]
        #[must_use]
        pub fn get_bytes_mut(&mut self, key: impl AsRef<[u8]>) -> Option<&mut V>
        where
            K: AsRef<str>,
        {
            let key = key.as_ref();
            let mut result = None;
            for entry in &mut self.entries {
                if entry.0.as_ref().as_bytes() == key {
                    result = Some(&mut entry.1);
                }
            }

            result
        }

        /// Returns the key-value pair corresponding to the raw UTF-8 byte slice key,
        /// without requiring UTF-8 validation of the query slice.
        #[inline]
        #[must_use]
        pub fn get_key_value_bytes(&self, key: impl AsRef<[u8]>) -> Option<(&K, &V)>
        where
            K: AsRef<str>,
        {
            let key = key.as_ref();
            let mut result = None;
            for entry in &self.entries {
                if entry.0.as_ref().as_bytes() == key {
                    result = Some((&entry.0, &entry.1));
                }
            }

            result
        }

        /// Returns `true` if the map contains a value for the raw UTF-8 byte slice key,
        /// without requiring UTF-8 validation of the query slice.
        #[inline]
        #[must_use]
        pub fn contains_key_bytes(&self, key: impl AsRef<[u8]>) -> bool
        where
            K: AsRef<str>,
        {
            let key = key.as_ref();
            let mut result = false;
            for entry in &self.entries {
                if entry.0.as_ref().as_bytes() == key {
                    result = true;
                }
            }

            result
        }

        #[inline]
        fn find_index<Q>(&self, key: &Q) -> Option<usize>
        where
            Q: ?Sized + Equivalent<K>,
        {
            let mut result = None;
            for (idx, entry) in self.entries.iter().enumerate() {
                if key.equivalent(&entry.0) {
                    result = Some(idx);
                }
            }

            result
        }

        #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
        pub fn get_disjoint_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: ?Sized + Eq + Equivalent<K>,
        {
            get_disjoint_mut_funcs!(@safe_body, self, keys, &mut self.entries, .1);
        }

        #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
        #[expect(unsafe_code, reason = "Unsafe API for caller-guaranteed disjoint keys")]
        pub unsafe fn get_disjoint_unchecked_mut<Q, const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
        where
            Q: ?Sized + Equivalent<K>,
        {
            get_disjoint_mut_funcs!(@unsafe_body, self, keys, &mut self.entries, .1);
        }
    };
}

#[cfg(feature = "serde")]
macro_rules! serialize_trait_funcs {
    () => {
        fn serialize<S>(&self, serializer: S) -> core::result::Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            let mut map = serializer.serialize_map(Some(self.len()))?;
            for (k, v) in self {
                map.serialize_entry(k, v)?;
            }
            map.end()
        }
    };
}

macro_rules! sparse_scalar_lookup_primary_funcs {
    () => {
        #[doc = include_str!("../doc_snippets/get.md")]
        #[inline]
        pub fn get<Q>(&self, key: &Q) -> Option<&V>
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            if index >= self.min && index <= self.max {
                let index_in_lookup = index - self.min;

                // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                #[expect(unsafe_code, reason = "Index validated against min..=max and lookup table length")]
                let index_in_entries = crate::traits::cm_to_usize(unsafe { *self.lookup.get_unchecked(index_in_lookup) });
                (index_in_entries > 0).then(|| {
                    // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                    #[expect(unsafe_code, reason = "Lookup entry validated in bounds at construction")]
                    let entry = unsafe { self.entries.get_unchecked(index_in_entries - 1) };
                    &entry.1
                })
            } else {
                None
            }
        }

        #[doc = include_str!("../doc_snippets/get_mut.md")]
        #[inline]
        pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            if index >= self.min && index <= self.max {
                let index_in_lookup = index - self.min;

                // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                #[expect(unsafe_code, reason = "Index validated against min..=max and lookup table length")]
                let index_in_entries = crate::traits::cm_to_usize(unsafe { *self.lookup.get_unchecked(index_in_lookup) });
                (index_in_entries > 0).then(|| {
                    // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                    #[expect(unsafe_code, reason = "Lookup entry validated in bounds at construction")]
                    let entry = unsafe { self.entries.get_unchecked_mut(index_in_entries - 1) };
                    &mut entry.1
                })
            } else {
                None
            }
        }

        #[doc = include_str!("../doc_snippets/get_key_value.md")]
        #[inline]
        pub fn get_key_value<Q>(&self, key: &Q) -> Option<(&K, &V)>
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            if index >= self.min && index <= self.max {
                let index_in_lookup = index - self.min;

                // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                #[expect(unsafe_code, reason = "Index validated against min..=max and lookup table length")]
                let index_in_entries = crate::traits::cm_to_usize(unsafe { *self.lookup.get_unchecked(index_in_lookup) });
                (index_in_entries > 0).then(|| {
                    // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                    #[expect(unsafe_code, reason = "Lookup entry validated in bounds at construction")]
                    let entry = unsafe { self.entries.get_unchecked(index_in_entries - 1) };
                    (&entry.0, &entry.1)
                })
            } else {
                None
            }
        }

        #[doc = include_str!("../doc_snippets/contains_key.md")]
        #[inline]
        #[must_use]
        pub fn contains_key<Q>(&self, key: &Q) -> bool
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            if index >= self.min && index <= self.max {
                let index_in_lookup = index - self.min;

                // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                #[expect(unsafe_code, reason = "Index validated against min..=max and lookup table length")]
                let index_in_entries = crate::traits::cm_to_usize(unsafe { *self.lookup.get_unchecked(index_in_lookup) });
                index_in_entries > 0
            } else {
                false
            }
        }

        #[inline]
        fn find_index<Q>(&self, key: &Q) -> Option<usize>
        where
            Q: Comparable<K> + Scalar,
        {
            let index = key.index();
            if index >= self.min && index <= self.max {
                let index_in_lookup = index - self.min;
                // SAFETY: We are guaranteed that the index is valid because we checked it against min and max
                #[expect(unsafe_code, reason = "Index validated against min..=max and lookup table length")]
                let index_in_entries = crate::traits::cm_to_usize(unsafe { *self.lookup.get_unchecked(index_in_lookup) });
                (index_in_entries > 0).then(|| index_in_entries - 1)
            } else {
                None
            }
        }

        get_disjoint_mut_funcs!("Scalar");
    };
}

pub(crate) use common_primary_funcs;
pub(crate) use debug_trait_funcs;
pub(crate) use dense_scalar_lookup_primary_funcs;
pub(crate) use eytzinger_search_primary_funcs;
pub(crate) use get_disjoint_mut_funcs;
pub(crate) use hash_primary_funcs;
pub(crate) use index_trait_funcs;
pub(crate) use into_iterator_trait_funcs;
pub(crate) use into_iterator_trait_mut_ref_funcs;
pub(crate) use into_iterator_trait_ref_funcs;
pub(crate) use len_trait_funcs;
pub(crate) use map_extras_trait_funcs;
pub(crate) use map_iteration_trait_funcs;
pub(crate) use map_query_trait_funcs;
pub(crate) use partial_eq_trait_funcs;
pub(crate) use scan_primary_funcs;
pub(crate) use sparse_scalar_lookup_primary_funcs;

#[cfg(feature = "serde")]
pub(crate) use serialize_trait_funcs;
pub(crate) use split_primary_funcs;

#[cfg(all(test, feature = "std"))]
mod tests {
    use crate::hashers::BridgeHasher;
    use crate::maps::{EytzingerSearchMap, HashMap, ScanMap};
    use alloc::vec;
    use core::cmp::Ordering;
    use core::hash::{Hash, Hasher};
    use core::panic::AssertUnwindSafe;
    use equivalent::{Comparable, Equivalent};
    use std::panic::catch_unwind;

    #[derive(Eq, PartialEq)]
    struct AliasQuery {
        id: u8,
        key: i32,
    }

    impl Hash for AliasQuery {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.key.hash(state);
        }
    }

    impl Equivalent<i32> for AliasQuery {
        fn equivalent(&self, key: &i32) -> bool {
            self.key == *key
        }
    }

    impl Comparable<i32> for AliasQuery {
        fn compare(&self, key: &i32) -> Ordering {
            self.key.cmp(key)
        }
    }

    #[test]
    fn get_disjoint_mut_panics_on_distinct_aliasing_queries() {
        let q1 = AliasQuery { id: 1, key: 1 };
        let q2 = AliasQuery { id: 2, key: 1 };
        assert!(q1 != q2);

        let mut hash_map = HashMap::<i32, i32>::with_hasher(vec![(1, 10), (2, 20)], BridgeHasher::default()).unwrap();
        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _ = hash_map.get_disjoint_mut([&q1, &q2]);
            }))
            .is_err()
        );

        let mut eytzinger_map = EytzingerSearchMap::<i32, i32>::new(vec![(1, 10), (2, 20)]);
        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _ = eytzinger_map.get_disjoint_mut([&q1, &q2]);
            }))
            .is_err()
        );

        let mut scan_map = ScanMap::<i32, i32>::new(vec![(1, 10), (2, 20)]);
        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _ = scan_map.get_disjoint_mut([&q1, &q2]);
            }))
            .is_err()
        );
    }
}
