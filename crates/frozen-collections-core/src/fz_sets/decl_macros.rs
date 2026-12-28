/// Implements everything about a set with string values, except for the comparison of sets.
///
/// Expects a struct with a map of the given type, whose lookups need the given bounds.
macro_rules! string_set_impls {
    ($set:ident, $map:ident, where $($bounds:tt)+) => {
        impl $set<Box<str>, DefaultBuildHasher> {
            /// Creates a new frozen set.
            #[doc = include_str!("../doc_snippets/duplicate_values.md")]
            #[must_use]
            pub fn new(entries: Vec<impl AsRef<str>>) -> Self {
                Self::with_hasher(entries, DefaultBuildHasher::default())
            }
        }

        impl<BH> $set<Box<str>, BH> {
            /// Creates a new frozen set which uses the given hash builder to hash values.
            #[doc = include_str!("../doc_snippets/duplicate_values.md")]
            #[must_use]
            pub fn with_hasher(entries: Vec<impl AsRef<str>>, bh: BH) -> Self
            where
                BH: BuildHasher + Clone + Send + Sync + 'static,
            {
                Self {
                    map: $map::with_hasher(entries.into_iter().map(|x| (x, ())).collect(), bh),
                }
            }
        }

        impl<'a> $set<&'a str, DefaultBuildHasher> {
            /// Creates a new frozen set.
            #[doc = include_str!("../doc_snippets/duplicate_values.md")]
            #[must_use]
            pub fn new_for_str(entries: Vec<&'a str>) -> Self {
                Self::with_hasher_for_str(entries, DefaultBuildHasher::default())
            }
        }

        impl<'a, BH> $set<&'a str, BH> {
            /// Creates a new frozen set which uses the given hash builder to hash values.
            #[doc = include_str!("../doc_snippets/duplicate_values.md")]
            #[must_use]
            pub fn with_hasher_for_str(entries: Vec<&'a str>, bh: BH) -> Self
            where
                BH: BuildHasher + Clone + Send + Sync + 'static,
            {
                Self {
                    map: $map::with_hasher_for_str(entries.into_iter().map(|x| (x, ())).collect(), bh),
                }
            }
        }

        #[cfg(feature = "compact_str")]
        impl $set<CompactString, DefaultBuildHasher> {
            /// Creates a new frozen set with `CompactString` values.
            #[doc = include_str!("../doc_snippets/duplicate_values.md")]
            #[must_use]
            pub fn new_compact(entries: Vec<impl AsRef<str>>) -> Self {
                Self::with_hasher_compact(entries, DefaultBuildHasher::default())
            }
        }

        #[cfg(feature = "compact_str")]
        impl<BH> $set<CompactString, BH> {
            /// Creates a new frozen set with `CompactString` values which uses the given hash builder to hash values.
            #[doc = include_str!("../doc_snippets/duplicate_values.md")]
            #[must_use]
            pub fn with_hasher_compact(entries: Vec<impl AsRef<str>>, bh: BH) -> Self
            where
                BH: BuildHasher + Clone + Send + Sync + 'static,
            {
                Self {
                    map: $map::with_hasher_compact(entries.into_iter().map(|x| (x, ())).collect(), bh),
                }
            }
        }

        impl<T, BH> $set<T, BH> {
            #[doc = include_str!("../doc_snippets/get_from_set.md")]
            #[inline]
            pub fn get(&self, value: impl AsRef<str>) -> Option<&T>
            where
                BH: BuildHasher,
                $($bounds)+
            {
                Some(self.map.get_key_value(value)?.0)
            }

            #[doc = include_str!("../doc_snippets/contains.md")]
            #[inline]
            #[must_use]
            pub fn contains(&self, value: impl AsRef<str>) -> bool
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.map.contains_key(value)
            }

            #[doc = include_str!("../doc_snippets/contains_unlikely.md")]
            #[inline]
            #[must_use]
            pub fn contains_unlikely(&self, value: impl AsRef<str>) -> bool
            where
                BH: BuildHasher,
                $($bounds)+
            {
                self.map.contains_key_unlikely(value)
            }

            /// Returns a reference to the value in the set matching the raw UTF-8 byte slice,
            /// without requiring UTF-8 validation of the query slice.
            #[inline]
            #[must_use]
            pub fn get_bytes(&self, value: impl AsRef<[u8]>) -> Option<&T>
            where
                T: AsRef<str>,
                BH: BuildHasher,
            {
                Some(self.map.get_key_value_bytes(value)?.0)
            }

            /// Returns `true` if the set contains a value matching the raw UTF-8 byte slice,
            /// without requiring UTF-8 validation of the query slice.
            #[inline]
            #[must_use]
            pub fn contains_bytes(&self, value: impl AsRef<[u8]>) -> bool
            where
                T: AsRef<str>,
                BH: BuildHasher,
            {
                self.map.contains_key_bytes(value)
            }

            #[doc = include_str!("../doc_snippets/len.md")]
            #[inline]
            #[must_use]
            pub fn len(&self) -> usize {
                self.map.len()
            }

            #[doc = include_str!("../doc_snippets/is_empty.md")]
            #[inline]
            #[must_use]
            pub fn is_empty(&self) -> bool {
                self.map.is_empty()
            }

            #[doc = include_str!("../doc_snippets/iter.md")]
            #[must_use]
            pub fn iter(&self) -> Iter<'_, T> {
                Iter::new(self.map.iter())
            }

            fn into_iter(self) -> IntoIter<T> {
                IntoIter::new(self.map.into_iter())
            }
        }

        impl<BH> Default for $set<Box<str>, BH>
        where
            BH: Default,
        {
            fn default() -> Self {
                Self {
                    map: $map::default(),
                }
            }
        }

        impl<BH> Default for $set<&str, BH>
        where
            BH: Default,
        {
            fn default() -> Self {
                Self {
                    map: $map::default(),
                }
            }
        }

        #[cfg(feature = "compact_str")]
        impl<BH> Default for $set<CompactString, BH>
        where
            BH: Default,
        {
            fn default() -> Self {
                Self {
                    map: $map::default(),
                }
            }
        }

        impl<T, BH> From<$map<T, (), BH>> for $set<T, BH> {
            fn from(map: $map<T, (), BH>) -> Self {
                Self { map }
            }
        }

        impl<T, const N: usize, BH> From<[T; N]> for $set<Box<str>, BH>
        where
            T: AsRef<str>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from(entries: [T; N]) -> Self {
                Self::from($map::from_iter(entries.into_iter().map(|x| (x, ()))))
            }
        }

        impl<'a, const N: usize, BH> From<[&'a str; N]> for $set<&'a str, BH>
        where
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from(entries: [&'a str; N]) -> Self {
                Self::from($map::from_iter(entries.into_iter().map(|x| (x, ()))))
            }
        }

        #[cfg(feature = "compact_str")]
        impl<T, const N: usize, BH> From<[T; N]> for $set<CompactString, BH>
        where
            T: Into<CompactString>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from(entries: [T; N]) -> Self {
                Self::from_iter(entries)
            }
        }

        impl<T, BH> FromIterator<T> for $set<Box<str>, BH>
        where
            T: AsRef<str>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from_iter<IT: IntoIterator<Item = T>>(iter: IT) -> Self {
                Self::from($map::from_iter(iter.into_iter().map(|x| (x, ()))))
            }
        }

        impl<'a, BH> FromIterator<&'a str> for $set<&'a str, BH>
        where
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from_iter<IT: IntoIterator<Item = &'a str>>(iter: IT) -> Self {
                Self::from($map::from_iter(iter.into_iter().map(|x| (x, ()))))
            }
        }

        #[cfg(feature = "compact_str")]
        impl<T, BH> FromIterator<T> for $set<CompactString, BH>
        where
            T: Into<CompactString>,
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn from_iter<IT: IntoIterator<Item = T>>(iter: IT) -> Self {
                Self::from($map::<CompactString, (), BH>::from_iter(iter.into_iter().map(|x| (x, ()))))
            }
        }

        impl<T, Q, BH> Set<T, Q> for $set<T, BH>
        where
            Q: AsRef<str>,
            BH: BuildHasher,
            $($bounds)+
        {
        }

        impl<T, Q, BH> SetExtras<T, Q> for $set<T, BH>
        where
            Q: AsRef<str>,
            BH: BuildHasher,
            $($bounds)+
        {
            #[inline]
            fn get(&self, value: &Q) -> Option<&T> {
                self.get(value)
            }
        }

        impl<T, Q, BH> SetQuery<Q> for $set<T, BH>
        where
            Q: AsRef<str>,
            BH: BuildHasher,
            $($bounds)+
        {
            set_query_trait_funcs!();

            #[inline]
            fn contains_unlikely(&self, value: &Q) -> bool {
                self.contains_unlikely(value)
            }
        }

        impl<T, BH> SetIteration<T> for $set<T, BH> {
            type Iterator<'a>
                = Iter<'a, T>
            where
                T: 'a,
                BH: 'a;

            fn iter(&self) -> Iter<'_, T> {
                self.iter()
            }
        }

        impl<T, BH> Len for $set<T, BH> {
            len_trait_funcs!();
        }

        impl<T, ST, BH> BitOr<&ST> for &$set<T, BH>
        where
            T: Hash + Eq + Clone + AsRef<str>,
            ST: Set<T>,
            BH: BuildHasher + Default,
            $($bounds)+
        {
            type Output = hashbrown::HashSet<T>;

            fn bitor(self, rhs: &ST) -> Self::Output {
                Self::Output::from_iter(self.union(rhs).cloned())
            }
        }

        impl<T, ST, BH> BitAnd<&ST> for &$set<T, BH>
        where
            T: Hash + Eq + Clone + AsRef<str>,
            ST: Set<T>,
            BH: BuildHasher + Default,
            $($bounds)+
        {
            type Output = hashbrown::HashSet<T>;

            fn bitand(self, rhs: &ST) -> Self::Output {
                Self::Output::from_iter(self.intersection(rhs).cloned())
            }
        }

        impl<T, ST, BH> BitXor<&ST> for &$set<T, BH>
        where
            T: Hash + Eq + Clone + AsRef<str>,
            ST: Set<T>,
            BH: BuildHasher + Default,
            $($bounds)+
        {
            type Output = hashbrown::HashSet<T>;

            fn bitxor(self, rhs: &ST) -> Self::Output {
                self.symmetric_difference(rhs).cloned().collect()
            }
        }

        impl<T, ST, BH> Sub<&ST> for &$set<T, BH>
        where
            T: Hash + Eq + Clone + AsRef<str>,
            ST: Set<T>,
            BH: BuildHasher + Default,
            $($bounds)+
        {
            type Output = hashbrown::HashSet<T>;

            fn sub(self, rhs: &ST) -> Self::Output {
                self.difference(rhs).cloned().collect()
            }
        }

        impl<T, BH> IntoIterator for $set<T, BH> {
            type Item = T;
            type IntoIter = IntoIter<T>;

            fn into_iter(self) -> Self::IntoIter {
                self.into_iter()
            }
        }

        impl<'a, T, BH> IntoIterator for &'a $set<T, BH> {
            type Item = &'a T;
            type IntoIter = Iter<'a, T>;

            fn into_iter(self) -> Self::IntoIter {
                self.iter()
            }
        }

        impl<T, BH> Debug for $set<T, BH>
        where
            T: Debug,
        {
            debug_trait_funcs!();
        }

        #[cfg(feature = "serde")]
        impl<T, BH> Serialize for $set<T, BH>
        where
            T: Serialize,
        {
            serialize_trait_funcs!();
        }

        #[cfg(feature = "serde")]
        impl<'de, BH> Deserialize<'de> for $set<Box<str>, BH>
        where
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                deserializer.deserialize_seq(StrSetVisitor { marker: PhantomData })
            }
        }

        #[cfg(feature = "serde")]
        struct StrSetVisitor<BH> {
            marker: PhantomData<BH>,
        }

        #[cfg(feature = "serde")]
        impl<'de, BH> Visitor<'de> for StrSetVisitor<BH>
        where
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            type Value = $set<Box<str>, BH>;

            fn expecting(&self, formatter: &mut Formatter) -> fmt::Result {
                formatter.write_str("a set with string values")
            }

            fn visit_seq<M>(self, mut seq: M) -> Result<Self::Value, M::Error>
            where
                M: SeqAccess<'de>,
            {
                let mut v: Vec<(Box<str>, ())> = Vec::with_capacity(cautious_capacity::<(Box<str>, ())>(seq.size_hint()));
                while let Some(x) = seq.next_element()? {
                    v.push((x, ()));
                }

                Ok($set::from($map::with_hasher_owned(v, BH::default())))
            }
        }

        #[cfg(all(feature = "serde", feature = "compact_str"))]
        impl<'de, BH> Deserialize<'de> for $set<CompactString, BH>
        where
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                deserializer.deserialize_seq(CompactStrSetVisitor { marker: PhantomData })
            }
        }

        #[cfg(all(feature = "serde", feature = "compact_str"))]
        struct CompactStrSetVisitor<BH> {
            marker: PhantomData<BH>,
        }

        #[cfg(all(feature = "serde", feature = "compact_str"))]
        impl<'de, BH> Visitor<'de> for CompactStrSetVisitor<BH>
        where
            BH: BuildHasher + Default + Clone + Send + Sync + 'static,
        {
            type Value = $set<CompactString, BH>;

            fn expecting(&self, formatter: &mut Formatter) -> fmt::Result {
                formatter.write_str("a set with string values")
            }

            fn visit_seq<M>(self, mut seq: M) -> Result<Self::Value, M::Error>
            where
                M: SeqAccess<'de>,
            {
                let mut v: Vec<(CompactString, ())> = Vec::with_capacity(cautious_capacity::<(CompactString, ())>(seq.size_hint()));
                while let Some(x) = seq.next_element()? {
                    v.push((x, ()));
                }

                Ok($set::from($map::with_hasher_compact_owned(v, BH::default())))
            }
        }
    };
}

pub(crate) use string_set_impls;
