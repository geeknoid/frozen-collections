use alloc::collections::VecDeque;
use alloc::rc::Rc;
use alloc::sync::Arc;
use core::ffi::CStr;

#[cfg(not(feature = "std"))]
use {alloc::boxed::Box, alloc::string::String, alloc::vec::Vec};

#[cfg(feature = "compact_str")]
use compact_str::CompactString;

#[cfg(feature = "std")]
use {
    alloc::collections::{BTreeMap, BTreeSet, BinaryHeap, LinkedList},
    alloc::ffi::CString,
    std::ffi::{OsStr, OsString},
};

/// Types that can return a length.
pub trait Len {
    #[doc = include_str!("../doc_snippets/len.md")]
    fn len(&self) -> usize;

    #[doc = include_str!("../doc_snippets/is_empty.md")]
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Len for String {
    fn len(&self) -> usize {
        self.len()
    }
}

impl Len for str {
    fn len(&self) -> usize {
        self.len()
    }
}

impl Len for &str {
    fn len(&self) -> usize {
        str::len(self)
    }
}

#[cfg(feature = "compact_str")]
impl Len for CompactString {
    fn len(&self) -> usize {
        self.len()
    }
}

impl Len for CStr {
    fn len(&self) -> usize {
        self.to_bytes().len()
    }
}

impl<T> Len for [T] {
    fn len(&self) -> usize {
        self.len()
    }
}

impl<T: ?Sized + Len> Len for Box<T> {
    fn len(&self) -> usize {
        T::len(self)
    }
}

impl<T: ?Sized + Len> Len for Rc<T> {
    fn len(&self) -> usize {
        T::len(self)
    }
}

impl<T: ?Sized + Len> Len for Arc<T> {
    fn len(&self) -> usize {
        T::len(self)
    }
}

impl<T> Len for Vec<T> {
    fn len(&self) -> usize {
        self.len()
    }
}

impl<T> Len for VecDeque<T> {
    fn len(&self) -> usize {
        self.len()
    }
}

impl<K, V, BH> Len for hashbrown::HashMap<K, V, BH> {
    fn len(&self) -> usize {
        self.len()
    }
}

impl<T, BH> Len for hashbrown::HashSet<T, BH> {
    fn len(&self) -> usize {
        self.len()
    }
}

#[cfg(feature = "std")]
impl<T, CM> Len for std::collections::HashSet<T, CM> {
    fn len(&self) -> usize {
        self.len()
    }
}

#[cfg(feature = "std")]
impl<K, V, CM> Len for std::collections::HashMap<K, V, CM> {
    fn len(&self) -> usize {
        self.len()
    }
}

#[cfg(feature = "std")]
impl Len for CString {
    fn len(&self) -> usize {
        self.as_bytes().len()
    }
}

#[cfg(feature = "std")]
impl<K, V> Len for BTreeMap<K, V> {
    fn len(&self) -> usize {
        self.len()
    }
}

#[cfg(feature = "std")]
impl<T> Len for BTreeSet<T> {
    fn len(&self) -> usize {
        self.len()
    }
}

#[cfg(feature = "std")]
impl<T> Len for BinaryHeap<T> {
    fn len(&self) -> usize {
        self.len()
    }
}

#[cfg(feature = "std")]
impl<T> Len for LinkedList<T> {
    fn len(&self) -> usize {
        self.len()
    }
}

#[cfg(feature = "std")]
impl Len for OsStr {
    fn len(&self) -> usize {
        self.len()
    }
}

#[cfg(feature = "std")]
impl Len for OsString {
    fn len(&self) -> usize {
        self.as_os_str().len()
    }
}
