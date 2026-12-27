//! Limits on the memory reserved for untrusted input.

/// Caps a `serde` `size_hint` to prevent excessive pre-allocation from untrusted input.
#[must_use]
pub(crate) const fn cautious_capacity<T>(hint: Option<usize>) -> usize {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cautious_capacity_handles_zst_and_none() {
        assert_eq!(cautious_capacity::<i32>(None), 0);
        assert_eq!(cautious_capacity::<()>(Some(usize::MAX)), 1024 * 1024);
        assert_eq!(cautious_capacity::<()>(Some(8)), 8);
    }
}
