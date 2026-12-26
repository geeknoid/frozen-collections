//! Implementation of hints.

/// Indicate that a code path should be treated as cold code
#[inline]
#[cold]
pub(crate) const fn cold() {}
