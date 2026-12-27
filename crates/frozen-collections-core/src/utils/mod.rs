//! Utility functions and types for internal use.

pub(crate) use bitvec::*;
pub(crate) use btree::*;
pub(crate) use dedup::*;
pub(crate) use eytzinger::*;
pub(crate) use hints::*;
pub(crate) use ranged_eq::*;
pub(crate) use string_types::*;

mod bitvec;
mod btree;
mod dedup;
mod eytzinger;
mod hints;
mod ranged_eq;
mod string_types;

/// Caps a `serde` `size_hint` to prevent excessive pre-allocation from untrusted input.
#[cfg(feature = "serde")]
#[must_use]
pub(super) const fn cautious_capacity<T>(hint: Option<usize>) -> usize {
    const MAX_PREALLOC_BYTES: usize = 1024 * 1024;
    let Some(hint) = hint else {
        return 0;
    };
    let max_elems = match MAX_PREALLOC_BYTES.checked_div(size_of::<T>()) {
        Some(n) => n,
        None => MAX_PREALLOC_BYTES,
    };
    if hint < max_elems { hint } else { max_elems }
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;

    #[test]
    fn cautious_capacity_handles_zst_and_none() {
        assert_eq!(cautious_capacity::<i32>(None), 0);
        assert_eq!(cautious_capacity::<()>(Some(usize::MAX)), 1024 * 1024);
        assert_eq!(cautious_capacity::<()>(Some(8)), 8);
    }
}
