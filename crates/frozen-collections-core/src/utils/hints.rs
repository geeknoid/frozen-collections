use core::hint::black_box;

/// Indicate that a code path should be treated as cold code
#[inline]
#[cold]
pub(crate) const fn cold() {}

/// Calls a function without inlining it, which lets the compiler do a better job with the surrounding code.
#[cold]
#[inline(never)]
pub(crate) fn out_of_line<R>(func: impl FnOnce() -> R) -> R {
    func()
}

/// Returns the value if the condition is true, using a branch.
///
/// Compilers like to turn `condition.then_some(value)` into a conditional move. This makes whatever uses the value wait for the
/// condition, which takes long if it depends on data that isn't in the cache. With a branch, the CPU guesses the outcome and
/// gets to read the entry's value in the meantime.
#[inline]
pub(crate) fn branch<T>(condition: bool, value: T) -> Option<T> {
    if condition {
        Some(value)
    } else {
        // This does nothing, except that the compiler has to keep the branch.
        // #[gamma::skip(stmt.delete_call, tag = "equivalent", reason = "This only affects performance")]
        black_box(());
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_and_out_of_line() {
        assert_eq!(branch(true, 1), Some(1));
        assert_eq!(branch(false, 1), None);
        assert_eq!(out_of_line(|| 5), 5);
    }
}
