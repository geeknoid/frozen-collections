/// Implements everything about a map with string keys, except for the comparison of keys and maps.
///
/// Expects a struct with a [`StringStorage`](crate::fz_maps::string_storage::StringStorage) and these functions, where the second
/// one can rely on the given bounds:
///
/// ```ignore
/// fn same_keys(a: &str, b: &str) -> bool;
/// fn key_eq(key: &str, other: &K) -> bool;
/// fn bytes_eq(key: &[u8], other: &K) -> bool where K: AsRef<str>;
/// ```
macro_rules! string_map_impls {
    ($map:ident, where $($bounds:tt)+) => {
        impl<'a, V> $map<&'a str, V, DefaultBuildHasher> {
            /// Creates a frozen map.
            #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
            #[must_use]
            pub fn new_for_str(entries: Vec<(&'a str, V)>) -> Self {
                Self::with_hasher_for_str(entries, DefaultBuildHasher::default())
            }
        }

        impl<'a, V, BH> $map<&'a str, V, BH> {
            /// Creates a frozen map which uses the given hash builder to hash keys.
            #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
            #[must_use]
            pub fn with_hasher_for_str(entries: Vec<(&'a str, V)>, bh: BH) -> Self
            where
                BH: BuildHasher + Clone + Send + Sync + 'static,
            {
                Self { storage: StringStorage::new(entries, bh) }
            }
        }

        impl<V> $map<Box<str>, V, DefaultBuildHasher> {
            /// Creates a frozen map.
            #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
            #[must_use]
            pub fn new(entries: Vec<(impl AsRef<str>, V)>) -> Self {
                Self::with_hasher(entries, DefaultBuildHasher::default())
            }
        }

        impl<V, BH> $map<Box<str>, V, BH> {
            /// Creates a frozen map which uses the given hash builder to hash keys.
            #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
            #[must_use]
            pub fn with_hasher(entries: Vec<(impl AsRef<str>, V)>, bh: BH) -> Self
            where
                BH: BuildHasher + Clone + Send + Sync + 'static,
            {
                let entries: Vec<(Box<str>, V)> = entries.into_iter().map(|(k, v)| (Box::from(k.as_ref()), v)).collect();
                Self::with_hasher_owned(entries, bh)
            }

            pub(crate) fn with_hasher_owned(entries: Vec<(Box<str>, V)>, bh: BH) -> Self
            where
                BH: BuildHasher + Clone + Send + Sync + 'static,
            {
                Self { storage: StringStorage::new(entries, bh) }
            }
        }

        #[cfg(feature = "compact_str")]
        impl<V> $map<CompactString, V, DefaultBuildHasher> {
            /// Creates a frozen map with `CompactString` keys.
            #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
            #[must_use]
            pub fn new_compact(entries: Vec<(impl AsRef<str>, V)>) -> Self {
                Self::with_hasher_compact(entries, DefaultBuildHasher::default())
            }
        }

        #[cfg(feature = "compact_str")]
        impl<V, BH> $map<CompactString, V, BH> {
            /// Creates a frozen map with `CompactString` keys which uses the given hash builder to hash keys.
            #[doc = include_str!("../doc_snippets/duplicate_keys.md")]
            #[must_use]
            pub fn with_hasher_compact(entries: Vec<(impl AsRef<str>, V)>, bh: BH) -> Self
            where
                BH: BuildHasher + Clone + Send + Sync + 'static,
            {
                let entries: Vec<(CompactString, V)> = entries
                    .into_iter()
                    .map(|(k, v)| {
                        let mut cs = CompactString::from(k.as_ref());
                        cs.shrink_to_fit();
                        (cs, v)
                    })
                    .collect();

                Self::with_hasher_compact_owned(entries, bh)
            }

            pub(crate) fn with_hasher_compact_owned(entries: Vec<(CompactString, V)>, bh: BH) -> Self
            where
                BH: BuildHasher + Clone + Send + Sync + 'static,
            {
                Self { storage: StringStorage::new(entries, bh) }
            }
        }

        impl<K, V, BH> $map<K, V, BH> {
            #[doc = include_str!("../doc_snippets/get.md")]
            #[inline]
            pub fn get(&self, key: impl AsRef<str>) -> Option<&V>
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.find::<false, _>(key.as_ref(), |entry| Some(entry?.1))
            }

            #[doc = include_str!("../doc_snippets/get_unlikely.md")]
            #[inline]
            pub fn get_unlikely(&self, key: impl AsRef<str>) -> Option<&V>
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.find::<true, _>(key.as_ref(), |entry| Some(entry?.1))
            }

            #[doc = include_str!("../doc_snippets/get_mut.md")]
            #[inline]
            pub fn get_mut(&mut self, key: impl AsRef<str>) -> Option<&mut V>
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.find_index(key.as_ref()).map(|index| self.storage.value_mut(index))
            }

            #[doc = include_str!("../doc_snippets/get_key_value.md")]
            #[inline]
            pub fn get_key_value(&self, key: impl AsRef<str>) -> Option<(&K, &V)>
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.find::<false, _>(key.as_ref(), |entry| entry)
            }

            #[doc = include_str!("../doc_snippets/contains_key.md")]
            #[inline]
            #[must_use]
            pub fn contains_key(&self, key: impl AsRef<str>) -> bool
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.contains::<false>(key.as_ref())
            }

            #[doc = include_str!("../doc_snippets/contains_key_unlikely.md")]
            #[inline]
            #[must_use]
            pub fn contains_key_unlikely(&self, key: impl AsRef<str>) -> bool
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.contains::<true>(key.as_ref())
            }

            /// Returns a reference to the value corresponding to the raw UTF-8 byte slice key,
            /// without requiring UTF-8 validation of the query slice.
            #[inline]
            #[must_use]
            pub fn get_bytes(&self, key: impl AsRef<[u8]>) -> Option<&V>
            where
                K: AsRef<str>,
                BH: BuildHasher,
            {
                self.find_bytes(key.as_ref(), |entry| Some(entry?.1))
            }

            /// Returns a mutable reference to the value corresponding to the raw UTF-8 byte slice key,
            /// without requiring UTF-8 validation of the query slice.
            #[inline]
            #[must_use]
            pub fn get_bytes_mut(&mut self, key: impl AsRef<[u8]>) -> Option<&mut V>
            where
                K: AsRef<str>,
                BH: BuildHasher,
            {
                let key = key.as_ref();
                let index = self.storage.find_index_with(key, |other| Self::bytes_eq(key, other))?;
                Some(self.storage.value_mut(index))
            }

            /// Returns the key-value pair corresponding to the raw UTF-8 byte slice key,
            /// without requiring UTF-8 validation of the query slice.
            #[inline]
            #[must_use]
            pub fn get_key_value_bytes(&self, key: impl AsRef<[u8]>) -> Option<(&K, &V)>
            where
                K: AsRef<str>,
                BH: BuildHasher,
            {
                self.find_bytes(key.as_ref(), |entry| entry)
            }

            /// Returns `true` if the map contains a value for the raw UTF-8 byte slice key,
            /// without requiring UTF-8 validation of the query slice.
            #[inline]
            #[must_use]
            pub fn contains_key_bytes(&self, key: impl AsRef<[u8]>) -> bool
            where
                K: AsRef<str>,
                BH: BuildHasher,
            {
                let key = key.as_ref();
                self.storage.contains_with::<false>(key, |other| Self::bytes_eq(key, other))
            }

            #[doc = include_str!("../doc_snippets/get_disjoint_mut.md")]
            pub fn get_disjoint_mut<const N: usize>(&mut self, keys: [impl AsRef<str>; N]) -> [Option<&mut V>; N]
            where
                BH: BuildHasher,
                $($bounds)+
            {
                let keys: [&str; N] = array::from_fn(|i| keys[i].as_ref());
                if let StringStorage::Compact(..) = self.storage {
                    get_disjoint_mut_funcs!(@safe_body, self, keys, |a, b| Self::same_keys(a, b), self.storage.slots_mut(), .1);
                }

                get_disjoint_mut_funcs!(@safe_body, self, keys, |a, b| Self::same_keys(a, b), self.storage.pairs_mut(), .1);
            }

            #[doc = include_str!("../doc_snippets/get_disjoint_unchecked_mut.md")]
            #[expect(unsafe_code, reason = "Unsafe API for caller-guaranteed disjoint keys")]
            pub unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [impl AsRef<str>; N]) -> [Option<&mut V>; N]
            where
                BH: BuildHasher,
                $($bounds)+
            {
                let keys: [&str; N] = array::from_fn(|i| keys[i].as_ref());
                if let StringStorage::Compact(..) = self.storage {
                    get_disjoint_mut_funcs!(@unsafe_body, self, keys, self.storage.slots_mut(), .1);
                }

                get_disjoint_mut_funcs!(@unsafe_body, self, keys, self.storage.pairs_mut(), .1);
            }

            #[inline]
            fn find_index(&self, key: &str) -> Option<usize>
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.storage.find_index_with(key.as_bytes(), |other| Self::key_eq(key, other))
            }

            /// Passes the entry with the given key to a function.
            #[inline]
            fn find<'a, const UNLIKELY: bool, R>(&'a self, key: &str, func: impl FnOnce(Option<(&'a K, &'a V)>) -> R) -> R
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.storage
                    .find_with::<UNLIKELY, R>(key.as_bytes(), |other| Self::key_eq(key, other), func)
            }

            /// Passes the entry with the given key to a function.
            #[inline]
            fn find_bytes<'a, R>(&'a self, key: &[u8], func: impl FnOnce(Option<(&'a K, &'a V)>) -> R) -> R
            where
                K: AsRef<str>,
                BH: BuildHasher,
            {
                self.storage.find_with::<false, R>(key, |other| Self::bytes_eq(key, other), func)
            }

            #[inline]
            fn contains<const UNLIKELY: bool>(&self, key: &str) -> bool
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.storage
                    .contains_with::<UNLIKELY>(key.as_bytes(), |other| Self::key_eq(key, other))
            }

            #[doc = include_str!("../doc_snippets/iter.md")]
            #[must_use]
            pub fn iter(&self) -> Iter<'_, K, V> {
                self.storage.iter()
            }

            #[doc = include_str!("../doc_snippets/iter_mut.md")]
            #[must_use]
            pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
                self.storage.iter_mut()
            }

            #[must_use]
            fn into_iter(self) -> IntoIter<K, V> {
                self.storage.into_iter()
            }

            #[doc = include_str!("../doc_snippets/keys.md")]
            #[must_use]
            pub fn keys(&self) -> Keys<'_, K, V> {
                self.storage.keys()
            }

            #[doc = include_str!("../doc_snippets/into_keys.md")]
            #[must_use]
            pub fn into_keys(self) -> IntoKeys<K, V> {
                self.storage.into_keys()
            }

            #[doc = include_str!("../doc_snippets/values.md")]
            #[must_use]
            pub fn values(&self) -> Values<'_, K, V> {
                self.storage.values()
            }

            #[doc = include_str!("../doc_snippets/values_mut.md")]
            #[must_use]
            pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
                self.storage.values_mut()
            }

            #[doc = include_str!("../doc_snippets/into_values.md")]
            #[must_use]
            pub fn into_values(self) -> IntoValues<K, V> {
                self.storage.into_values()
            }

            #[doc = include_str!("../doc_snippets/len.md")]
            #[inline]
            #[must_use]
            pub fn len(&self) -> usize {
                self.storage.len()
            }

            #[doc = include_str!("../doc_snippets/is_empty.md")]
            #[inline]
            #[must_use]
            pub fn is_empty(&self) -> bool {
                self.len() == 0
            }
        }

        impl<V, BH> Default for $map<Box<str>, V, BH>
        where
            BH: Default,
        {
            fn default() -> Self {
                Self {
                    storage: StringStorage::default(),
                }
            }
        }

        impl<V, BH> Default for $map<&str, V, BH>
        where
            BH: Default,
        {
            fn default() -> Self {
                Self {
                    storage: StringStorage::default(),
                }
            }
        }

        #[cfg(feature = "compact_str")]
        impl<V, BH> Default for $map<CompactString, V, BH>
        where
            BH: Default,
        {
            fn default() -> Self {
                Self {
                    storage: StringStorage::default(),
                }
            }
        }

        impl<KI, V, const N: usize, BH> From<[(KI, V); N]> for $map<Box<str>, V, BH>
        where
            KI: AsRef<str>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from(entries: [(KI, V); N]) -> Self {
                Self::with_hasher(Vec::from(entries), BH::default())
            }
        }

        impl<'a, V, const N: usize, BH> From<[(&'a str, V); N]> for $map<&'a str, V, BH>
        where
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from(entries: [(&'a str, V); N]) -> Self {
                Self::with_hasher_for_str(Vec::from(entries), BH::default())
            }
        }

        #[cfg(feature = "compact_str")]
        impl<KI, V, const N: usize, BH> From<[(KI, V); N]> for $map<CompactString, V, BH>
        where
            KI: Into<CompactString>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from(entries: [(KI, V); N]) -> Self {
                Self::from_iter(entries)
            }
        }

        impl<KI, V, BH> FromIterator<(KI, V)> for $map<Box<str>, V, BH>
        where
            KI: AsRef<str>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from_iter<T: IntoIterator<Item = (KI, V)>>(iter: T) -> Self {
                Self::with_hasher(iter.into_iter().collect(), BH::default())
            }
        }

        impl<'a, V, BH> FromIterator<(&'a str, V)> for $map<&'a str, V, BH>
        where
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from_iter<T: IntoIterator<Item = (&'a str, V)>>(iter: T) -> Self {
                Self::with_hasher_for_str(iter.into_iter().collect(), BH::default())
            }
        }

        #[cfg(feature = "compact_str")]
        impl<KI, V, BH> FromIterator<(KI, V)> for $map<CompactString, V, BH>
        where
            KI: Into<CompactString>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from_iter<T: IntoIterator<Item = (KI, V)>>(iter: T) -> Self {
                let entries: Vec<(CompactString, V)> = iter
                    .into_iter()
                    .map(|(k, v)| {
                        let mut cs = k.into();
                        CompactString::shrink_to_fit(&mut cs);
                        (cs, v)
                    })
                    .collect();
                Self::with_hasher_compact_owned(entries, BH::default())
            }
        }

        impl<K, V, Q, BH> Map<K, V, Q> for $map<K, V, BH>
        where
            Q: AsRef<str>,
            BH: BuildHasher,
            $($bounds)+
        {
        }

        impl<K, V, Q, BH> MapExtras<K, V, Q> for $map<K, V, BH>
        where
            Q: AsRef<str>,
            BH: BuildHasher,
            $($bounds)+
        {
            fn get_key_value(&self, key: &Q) -> Option<(&K, &V)> {
                self.get_key_value(key)
            }

            fn get_disjoint_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N]
            where
                Q: Eq,
            {
                self.get_disjoint_mut(keys)
            }

            #[expect(unsafe_code, reason = "Delegates unsafe disjoint mutable lookup to inherent method")]
            unsafe fn get_disjoint_unchecked_mut<const N: usize>(&mut self, keys: [&Q; N]) -> [Option<&mut V>; N] {
                // SAFETY: The caller must ensure that the keys are disjoint.
                unsafe { self.get_disjoint_unchecked_mut(keys) }
            }
        }

        impl<K, V, Q, BH> MapQuery<Q, V> for $map<K, V, BH>
        where
            Q: AsRef<str>,
            BH: BuildHasher,
            $($bounds)+
        {
            map_query_trait_funcs!();

            #[inline]
            fn get_unlikely(&self, key: &Q) -> Option<&V> {
                self.get_unlikely(key)
            }

            #[inline]
            fn contains_key_unlikely(&self, key: &Q) -> bool {
                self.contains_key_unlikely(key)
            }
        }

        impl<K, V, BH> MapIteration<K, V> for $map<K, V, BH>
        where
            BH: BuildHasher,
        {
            type Iterator<'a>
                = Iter<'a, K, V>
            where
                K: 'a,
                V: 'a,
                BH: 'a;

            type KeyIterator<'a>
                = Keys<'a, K, V>
            where
                K: 'a,
                V: 'a,
                BH: 'a;

            type ValueIterator<'a>
                = Values<'a, K, V>
            where
                K: 'a,
                V: 'a,
                BH: 'a;

            type MutIterator<'a>
                = IterMut<'a, K, V>
            where
                K: 'a,
                V: 'a,
                BH: 'a;

            type ValueMutIterator<'a>
                = ValuesMut<'a, K, V>
            where
                K: 'a,
                V: 'a,
                BH: 'a;

            map_iteration_trait_funcs!();
        }

        impl<K, V, BH> Len for $map<K, V, BH> {
            len_trait_funcs!();
        }

        impl<K, V, Q, BH> Index<&Q> for $map<K, V, BH>
        where
            Q: AsRef<str>,
            BH: BuildHasher,
            $($bounds)+
        {
            index_trait_funcs!();
        }

        impl<K, V, BH> IntoIterator for $map<K, V, BH> {
            type Item = (K, V);
            type IntoIter = IntoIter<K, V>;

            fn into_iter(self) -> Self::IntoIter {
                self.into_iter()
            }
        }

        impl<'a, K, V, BH> IntoIterator for &'a $map<K, V, BH> {
            type Item = (&'a K, &'a V);
            type IntoIter = Iter<'a, K, V>;

            fn into_iter(self) -> Self::IntoIter {
                self.iter()
            }
        }

        impl<'a, K, V, BH> IntoIterator for &'a mut $map<K, V, BH> {
            type Item = (&'a K, &'a mut V);
            type IntoIter = IterMut<'a, K, V>;

            fn into_iter(self) -> Self::IntoIter {
                self.iter_mut()
            }
        }

        impl<K, V, BH> Debug for $map<K, V, BH>
        where
            K: Debug,
            V: Debug,
        {
            debug_trait_funcs!();
        }

        #[cfg(feature = "serde")]
        impl<K, V, BH> Serialize for $map<K, V, BH>
        where
            K: Serialize,
            V: Serialize,
        {
            serialize_trait_funcs!();
        }

        #[cfg(feature = "serde")]
        impl<'de, V, BH> Deserialize<'de> for $map<Box<str>, V, BH>
        where
            V: Deserialize<'de>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                deserializer.deserialize_map(StrMapVisitor { marker: PhantomData })
            }
        }

        #[cfg(feature = "serde")]
        struct StrMapVisitor<V, BH> {
            marker: PhantomData<(V, BH)>,
        }

        #[cfg(feature = "serde")]
        impl<'de, V, BH> Visitor<'de> for StrMapVisitor<V, BH>
        where
            V: Deserialize<'de>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            type Value = $map<Box<str>, V, BH>;

            fn expecting(&self, formatter: &mut Formatter) -> Result {
                formatter.write_str("a map with string keys")
            }

            fn visit_map<M>(self, mut map: M) -> core::result::Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut v: Vec<(Box<str>, V)> = Vec::with_capacity(cautious_capacity::<(Box<str>, V)>(map.size_hint()));
                while let Some(x) = map.next_entry()? {
                    v.push(x);
                }

                Ok($map::with_hasher_owned(v, BH::default()))
            }
        }

        #[cfg(all(feature = "serde", feature = "compact_str"))]
        impl<'de, V, BH> Deserialize<'de> for $map<CompactString, V, BH>
        where
            V: Deserialize<'de>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                deserializer.deserialize_map(CompactStrMapVisitor { marker: PhantomData })
            }
        }

        #[cfg(all(feature = "serde", feature = "compact_str"))]
        struct CompactStrMapVisitor<V, BH> {
            marker: PhantomData<(V, BH)>,
        }

        #[cfg(all(feature = "serde", feature = "compact_str"))]
        impl<'de, V, BH> Visitor<'de> for CompactStrMapVisitor<V, BH>
        where
            V: Deserialize<'de>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            type Value = $map<CompactString, V, BH>;

            fn expecting(&self, formatter: &mut Formatter) -> Result {
                formatter.write_str("a map with string keys")
            }

            fn visit_map<M>(self, mut map: M) -> core::result::Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut v: Vec<(CompactString, V)> = Vec::with_capacity(cautious_capacity::<(CompactString, V)>(map.size_hint()));
                while let Some(x) = map.next_entry()? {
                    v.push(x);
                }

                Ok($map::with_hasher_compact_owned(v, BH::default()))
            }
        }
    };
}

pub(crate) use string_map_impls;
