//! Tests for traits.

#[expect(clippy::assert_is_empty, clippy::const_is_empty, reason = "explicitly testing is_empty")]
mod len {
    use frozen_collections_core::traits::Len;
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::sync::Arc;

    fn get_len<T: Len + ?Sized>(value: &T) -> usize {
        value.len()
    }

    #[test]
    #[cfg(feature = "std")]
    fn hashset_len_and_is_empty() {
        let mut set = std::collections::HashSet::new();
        assert_eq!(get_len(&set), 0);
        assert!(set.is_empty());

        _ = set.insert(1);
        assert_eq!(get_len(&set), 1);
        assert!(!set.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn hashmap_len_and_is_empty() {
        let mut map = std::collections::HashMap::new();
        assert_eq!(get_len(&map), 0);
        assert!(map.is_empty());

        _ = map.insert("key", "value");
        assert_eq!(get_len(&map), 1);
        assert!(!map.is_empty());
    }

    #[test]
    fn hashbrown_hashset_len_and_is_empty() {
        let mut set = hashbrown::HashSet::new();
        assert_eq!(get_len(&set), 0);
        assert!(set.is_empty());

        _ = set.insert(1);
        assert_eq!(get_len(&set), 1);
        assert!(!set.is_empty());
    }

    #[test]
    fn hashbrown_hashmap_len_and_is_empty() {
        let mut map = hashbrown::HashMap::new();
        assert_eq!(get_len(&map), 0);
        assert!(map.is_empty());

        _ = map.insert("key", "value");
        assert_eq!(get_len(&map), 1);
        assert!(!map.is_empty());
    }

    #[test]
    fn string_len_and_is_empty() {
        let s = String::new();
        assert_eq!(get_len(&s), 0);
        assert!(s.is_empty());

        let s = String::from("hello");
        assert_eq!(get_len(&s), 5);
        assert!(!s.is_empty());
    }

    #[test]
    fn str_len_and_is_empty() {
        let s = "";
        assert_eq!(get_len(&s), 0);
        assert!(s.is_empty());

        let s = "hello";
        assert_eq!(get_len(&s), 5);
        assert!(!s.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn cstring_len_and_is_empty() {
        use std::ffi::CString;
        let s = CString::new("").unwrap();
        assert_eq!(get_len(&s), 0);
        assert!(s.is_empty());

        let s = CString::new("hello").unwrap();
        assert_eq!(get_len(&s), 5);
        assert!(!s.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn cstr_len_and_is_empty() {
        let s = c"";
        assert_eq!(get_len(s), 0);
        assert!(s.is_empty());

        let s = c"hello";
        assert_eq!(get_len(s), 5);
        assert!(!s.is_empty());
    }

    #[test]
    fn vec_len_and_is_empty() {
        let v: Vec<i32> = Vec::new();
        assert_eq!(get_len(&v), 0);
        assert!(v.is_empty());

        let v = vec![1, 2, 3];
        assert_eq!(get_len(&v), 3);
        assert!(!v.is_empty());
    }

    #[test]
    fn vecdeque_len_and_is_empty() {
        let v: VecDeque<i32> = VecDeque::new();
        assert_eq!(get_len(&v), 0);
        assert!(v.is_empty());

        let v: VecDeque<i32> = vec![1, 2, 3].into();
        assert_eq!(get_len(&v), 3);
        assert!(!v.is_empty());
    }

    #[test]
    fn box_len_and_is_empty() {
        let b: Box<str> = Box::from("");
        assert_eq!(get_len(&b), 0);
        assert!(b.is_empty());

        let b: Box<str> = Box::from("hello");
        assert_eq!(get_len(&b), 5);
        assert!(!b.is_empty());
    }

    #[test]
    fn rc_len_and_is_empty() {
        let r: Rc<str> = Rc::from("");
        assert_eq!(get_len(&r), 0);
        assert!(r.is_empty());

        let r: Rc<str> = Rc::from("hello");
        assert_eq!(get_len(&r), 5);
        assert!(!r.is_empty());
    }

    #[test]
    fn arc_len_and_is_empty() {
        let a: Arc<str> = Arc::from("");
        assert_eq!(get_len(&a), 0);
        assert!(a.is_empty());

        let a: Arc<str> = Arc::from("hello");
        assert_eq!(get_len(&a), 5);
        assert!(!a.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn btreemap_len_and_is_empty() {
        use std::collections::BTreeMap;
        let mut map = BTreeMap::new();
        assert_eq!(get_len(&map), 0);
        assert!(map.is_empty());

        _ = map.insert("key", "value");
        assert_eq!(get_len(&map), 1);
        assert!(!map.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn btreeset_len_and_is_empty() {
        use std::collections::BTreeSet;
        let mut set = BTreeSet::new();
        assert_eq!(get_len(&set), 0);
        assert!(set.is_empty());

        _ = set.insert(1);
        assert_eq!(get_len(&set), 1);
        assert!(!set.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn binaryheap_len_and_is_empty() {
        use std::collections::BinaryHeap;
        let mut heap = BinaryHeap::new();
        assert_eq!(get_len(&heap), 0);
        assert!(heap.is_empty());

        heap.push(1);
        assert_eq!(get_len(&heap), 1);
        assert!(!heap.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn linkedlist_len_and_is_empty() {
        use std::collections::LinkedList;
        let mut list = LinkedList::new();
        assert_eq!(get_len(&list), 0);
        assert!(list.is_empty());

        list.push_back(1);
        assert_eq!(get_len(&list), 1);
        assert!(!list.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn osstr_len_and_is_empty() {
        use std::ffi::OsStr;
        let s = OsStr::new("");
        assert_eq!(get_len(s), 0);
        assert!(s.is_empty());

        let s = OsStr::new("hello");
        assert_eq!(get_len(s), 5);
        assert!(!s.is_empty());
    }

    #[test]
    #[cfg(feature = "std")]
    fn osstring_len_and_is_empty() {
        use std::ffi::OsString;
        let s = OsString::new();
        assert_eq!(get_len(&s), 0);
        assert!(s.is_empty());

        let s = OsString::from("hello");
        assert_eq!(get_len(&s), 5);
        assert!(!s.is_empty());
    }

    #[test]
    fn slice_len_and_is_empty() {
        let s: &[u8] = [].as_slice();
        assert_eq!(get_len(s), 0);
        assert!(s.is_empty());

        let s = [0, 1, 2, 3, 4].as_slice();
        assert_eq!(get_len(s), 5);
        assert!(!s.is_empty());
    }

    #[test]
    #[cfg(feature = "compact_str")]
    fn compact_string_len_and_is_empty() {
        use compact_str::CompactString;
        let s = CompactString::from("");
        assert_eq!(get_len(&s), 0);
        assert!(s.is_empty());

        let s = CompactString::from("hello");
        assert_eq!(get_len(&s), 5);
        assert!(!s.is_empty());
    }
}

#[cfg(feature = "std")]
mod map_extras {
    use frozen_collections_core::traits::MapExtras;
    use std::collections::BTreeMap;

    #[test]
    fn btreemap_get_disjoint_mut_empty_and_single() {
        let mut map = BTreeMap::from([(1, 10), (2, 20), (3, 30)]);
        let empty: [Option<&mut i32>; 0] = MapExtras::get_disjoint_mut(&mut map, []);
        assert_eq!(empty.len(), 0);

        let [v] = MapExtras::get_disjoint_mut(&mut map, [&1]);
        assert_eq!(v.copied(), Some(10));

        let [missing] = MapExtras::get_disjoint_mut(&mut map, [&99]);
        assert_eq!(missing.copied(), None);
    }
}

mod map_query {
    use frozen_collections_core::traits::MapQuery;
    use hashbrown::HashMap;

    #[test]
    fn test_object_safe() {
        let m: &dyn MapQuery<_, _> = &HashMap::from([(1, 1), (2, 2), (3, 3)]);

        assert!(m.contains_key(&1));
    }
}

mod scalar {
    use core::num::{
        NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroIsize, NonZeroU8, NonZeroU16, NonZeroU32, NonZeroU64, NonZeroUsize,
    };
    use frozen_collections_core::traits::Scalar;

    #[test]
    fn test_unsigned_scalar() {
        assert_eq!(5_u8.index(), 5);
        assert_eq!(10_u16.index(), 10);
        assert_eq!(20_u32.index(), 20);
        assert_eq!(30_usize.index(), 30);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn test_unsigned_scalar_64() {
        assert_eq!(40_u64.index(), 40);
    }

    #[test]
    fn test_signed_scalar() {
        assert_eq!((-5_i8).index(), 0x80 - 5);
        assert_eq!((-10_i16).index(), 0x8000 - 10);
        assert_eq!((-20_i32).index(), 0x8000_0000 - 20);

        assert_eq!(5_i8.index(), 0x80 + 5);
        assert_eq!(10_i16.index(), 0x8000 + 10);
        assert_eq!(20_i32.index(), 0x8000_0000 + 20);
    }

    #[test]
    #[cfg(target_pointer_width = "32")]
    fn test_signed_scalar_32() {
        assert_eq!((-30_isize).index(), 0x8000_0000 - 30);
        assert_eq!(30_isize.index(), 0x8000_0000 + 30);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn test_signed_scalar_64() {
        assert_eq!((-30_isize).index(), 0x8000_0000_0000_0000 - 30);
        assert_eq!((-40_i64).index(), 0x8000_0000_0000_0000 - 40);

        assert_eq!(30_isize.index(), 0x8000_0000_0000_0000 + 30);
        assert_eq!(40_i64.index(), 0x8000_0000_0000_0000 + 40);
    }

    #[test]
    fn test_unsigned_nz_scalar() {
        assert_eq!(NonZeroU8::new(5).unwrap().index(), 5);
        assert_eq!(NonZeroU16::new(10).unwrap().index(), 10);
        assert_eq!(NonZeroU32::new(20).unwrap().index(), 20);
        assert_eq!(NonZeroUsize::new(30).unwrap().index(), 30);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn test_unsigned_nz_scalar_64() {
        assert_eq!(NonZeroU64::new(40).unwrap().index(), 40);
    }

    #[test]
    fn test_signed_nz_scalar() {
        assert_eq!(NonZeroI8::new(-5).unwrap().index(), 0x80 - 5);
        assert_eq!(NonZeroI16::new(-10).unwrap().index(), 0x8000 - 10);
        assert_eq!(NonZeroI32::new(-20).unwrap().index(), 0x8000_0000 - 20);

        assert_eq!(NonZeroI8::new(5).unwrap().index(), 0x80 + 5);
        assert_eq!(NonZeroI16::new(10).unwrap().index(), 0x8000 + 10);
        assert_eq!(NonZeroI32::new(20).unwrap().index(), 0x8000_0000 + 20);
    }

    #[test]
    #[cfg(target_pointer_width = "32")]
    fn test_signed_nz_scalar_32() {
        assert_eq!(NonZeroIsize::new(-30).unwrap().index(), 0x8000_0000 - 30);
        assert_eq!(NonZeroIsize::new(30).unwrap().index(), 0x8000_0000 + 30);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn test_signed_nz_scalar_64() {
        assert_eq!(NonZeroIsize::new(-30).unwrap().index(), 0x8000_0000_0000_0000 - 30);
        assert_eq!(NonZeroI64::new(-40).unwrap().index(), 0x8000_0000_0000_0000 - 40);

        assert_eq!(NonZeroIsize::new(30).unwrap().index(), 0x8000_0000_0000_0000 + 30);
        assert_eq!(NonZeroI64::new(40).unwrap().index(), 0x8000_0000_0000_0000 + 40);
    }
}

mod set_ops {
    use core::cell::Cell;
    use frozen_collections_core::fz_sets::FzOrderedSet;
    use frozen_collections_core::sets::{IntoIter, Iter};
    use frozen_collections_core::traits::{Len, Set, SetExtras, SetIteration, SetOps, SetQuery};

    struct CountingSet {
        inner: FzOrderedSet<i32>,
        contains_calls: Cell<usize>,
    }

    impl CountingSet {
        fn new(items: Vec<i32>) -> Self {
            Self {
                inner: FzOrderedSet::new(items),
                contains_calls: Cell::new(0),
            }
        }

        const fn contains_calls(&self) -> usize {
            self.contains_calls.get()
        }
    }

    impl Len for CountingSet {
        fn len(&self) -> usize {
            self.inner.len()
        }
    }

    impl SetQuery<i32> for CountingSet {
        fn contains(&self, value: &i32) -> bool {
            self.contains_calls.set(self.contains_calls.get() + 1);
            self.inner.contains(value)
        }
    }

    impl SetExtras<i32> for CountingSet {
        fn get(&self, value: &i32) -> Option<&i32> {
            self.inner.get(value)
        }
    }

    impl IntoIterator for CountingSet {
        type Item = i32;
        type IntoIter = IntoIter<i32>;

        fn into_iter(self) -> Self::IntoIter {
            self.inner.into_iter()
        }
    }

    impl SetIteration<i32> for CountingSet {
        type Iterator<'a> = Iter<'a, i32>;

        fn iter(&self) -> Self::Iterator<'_> {
            self.inner.iter()
        }
    }

    impl Set<i32> for CountingSet {}

    #[test]
    fn is_disjoint_iterates_smaller_or_equal_set() {
        let s1 = CountingSet::new(vec![1]);
        let s2 = CountingSet::new(vec![2, 3]);
        assert_eq!(s1.get(&1), Some(&1));
        assert!(s1.is_disjoint(&s2));
        assert_eq!(s1.contains_calls(), 0);
        assert_eq!(s2.contains_calls(), 1);
        assert_eq!(s1.into_iter().count(), 1);

        let s1 = CountingSet::new(vec![1, 2]);
        let s2 = CountingSet::new(vec![3, 4]);
        assert!(s1.is_disjoint(&s2));
        assert_eq!(s1.contains_calls(), 0);
        assert_eq!(s2.contains_calls(), 2);

        let s1 = CountingSet::new(vec![1, 2, 3]);
        let s2 = CountingSet::new(vec![4]);
        assert!(s1.is_disjoint(&s2));
        assert_eq!(s1.contains_calls(), 1);
        assert_eq!(s2.contains_calls(), 0);
    }

    #[test]
    fn is_subset_and_is_superset_short_circuit_on_len() {
        let larger = CountingSet::new(vec![1, 2, 3]);
        let smaller = CountingSet::new(vec![1]);
        assert!(!larger.is_subset(&smaller));
        assert_eq!(smaller.contains_calls(), 0);

        let smaller = CountingSet::new(vec![1]);
        let larger = CountingSet::new(vec![1, 2, 3]);
        assert!(!smaller.is_superset(&larger));
        assert_eq!(smaller.contains_calls(), 0);
    }
}

mod set_query {
    use frozen_collections_core::traits::SetQuery;
    use hashbrown::HashSet;

    #[test]
    fn test_object_safe() {
        let s: &dyn SetQuery<_> = &HashSet::from([1, 2, 3]);

        assert!(s.contains(&1));
    }
}
