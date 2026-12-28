use crate::traits::Scalar;

/// How to treat integer keys for the best performance.
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum ScalarKeyAnalysisResult {
    /// No special optimization possible.
    General,

    /// All keys are in a continuous range.
    DenseRange,

    /// All keys are in a sparse range.
    SparseRange,
}

/// How large lookup tables may get for keys with gaps.
///
/// According to benchmarks, tables which respect these limits are at least as fast as hashing in most cases.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TableLimits {
    /// The range of keys must be less than this many times the number of keys.
    max_range_per_key: usize,

    /// The largest range of keys.
    max_range: usize,
}

impl TableLimits {
    /// For maps, which need a number for every possible key.
    ///
    /// Tables that don't fit in the CPU's caches slow down lookups which find something, since they need to read both the table and an
    /// entry. The maximum range amounts to 4 MB when using 32-bit numbers.
    pub(crate) const MAP: Self = Self {
        max_range_per_key: 10,
        max_range: 1 << 20,
    };

    /// For sets, which only need a single bit for every possible value.
    ///
    /// This amounts to at most 8 bytes per value, plus 4 bytes for counting bits.
    pub(crate) const SET: Self = Self {
        max_range_per_key: 64,
        max_range: usize::MAX,
    };
}

/// Look for well-known patterns we can optimize for with integer keys.
///
/// The keys must be supplied in their `Ord` order. The dense and sparse layouts depend on this being the same as the
/// order of the keys' indices, which custom scalars don't guarantee, so anything else is reported as [`General`](ScalarKeyAnalysisResult::General).
pub(crate) fn analyze_scalar_keys(keys: impl Iterator<Item: Scalar>, limits: TableLimits) -> ScalarKeyAnalysisResult {
    const ALWAYS_SPARSE_THRESHOLD: usize = 128;

    let mut indices = keys.map(|key| key.index());
    let Some(min) = indices.next() else {
        return ScalarKeyAnalysisResult::General;
    };

    let mut max = min;
    let mut count = 1;
    for index in indices {
        if index <= max {
            return ScalarKeyAnalysisResult::General;
        }

        max = index;
        count += 1;
    }

    let Some(needed_count) = (max - min).checked_add(1) else {
        // range spans the full usize space, too large for dense/sparse
        return ScalarKeyAnalysisResult::General;
    };

    if needed_count == count {
        ScalarKeyAnalysisResult::DenseRange
    } else if needed_count <= ALWAYS_SPARSE_THRESHOLD
        || (needed_count < count.saturating_mul(limits.max_range_per_key) && needed_count <= limits.max_range)
    {
        ScalarKeyAnalysisResult::SparseRange
    } else {
        ScalarKeyAnalysisResult::General
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn test_analyze_scalar_keys_empty() {
        let keys = Vec::<i32>::new().into_iter();
        assert_eq!(analyze_scalar_keys(keys, TableLimits::MAP), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_dense_range() {
        let keys = 1..=5;
        assert_eq!(analyze_scalar_keys(keys, TableLimits::MAP), ScalarKeyAnalysisResult::DenseRange);
    }

    #[test]
    fn test_analyze_scalar_keys_sparse_range() {
        let keys = vec![1, 3, 5, 7, 128].into_iter();
        assert_eq!(analyze_scalar_keys(keys, TableLimits::MAP), ScalarKeyAnalysisResult::SparseRange);
    }

    #[test]
    fn test_analyze_scalar_keys_general() {
        let keys = vec![1, 2, 4, 8, 129].into_iter();
        assert_eq!(analyze_scalar_keys(keys, TableLimits::MAP), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_indices_not_ascending() {
        assert_eq!(
            analyze_scalar_keys([0, 2, 1, 3].into_iter(), TableLimits::MAP),
            ScalarKeyAnalysisResult::General
        );
        assert_eq!(
            analyze_scalar_keys([3, 2, 1, 0].into_iter(), TableLimits::MAP),
            ScalarKeyAnalysisResult::General
        );
        assert_eq!(
            analyze_scalar_keys([0, 0, 1].into_iter(), TableLimits::MAP),
            ScalarKeyAnalysisResult::General
        );
    }

    #[test]
    fn test_analyze_scalar_keys_full_usize_range() {
        let keys = vec![0usize, usize::MAX].into_iter();
        assert_eq!(analyze_scalar_keys(keys, TableLimits::MAP), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_sparse_multiplier_boundary() {
        // 20 keys whose range is 199, and then 200
        assert_eq!(
            analyze_scalar_keys((0..19).chain([198]), TableLimits::MAP),
            ScalarKeyAnalysisResult::SparseRange
        );

        assert_eq!(
            analyze_scalar_keys((0..19).chain([199]), TableLimits::MAP),
            ScalarKeyAnalysisResult::General
        );
    }

    #[test]
    fn sets_have_larger_tables() {
        // 20 keys whose range is 1279, and then 1280
        let keys = |last| (0..19).chain([last]);
        assert_eq!(
            analyze_scalar_keys(keys(1278), TableLimits::SET),
            ScalarKeyAnalysisResult::SparseRange
        );
        assert_eq!(analyze_scalar_keys(keys(1278), TableLimits::MAP), ScalarKeyAnalysisResult::General);
        assert_eq!(analyze_scalar_keys(keys(1279), TableLimits::SET), ScalarKeyAnalysisResult::General);
    }

    #[test]
    #[cfg_attr(miri, ignore = "slow, and there is no unsafe code to check")]
    fn maps_have_no_huge_tables() {
        // 200,000 keys whose range is 2^20, and then one more
        let keys = |last| (0..199_999).chain([last]);
        assert_eq!(
            analyze_scalar_keys(keys((1 << 20) - 1), TableLimits::MAP),
            ScalarKeyAnalysisResult::SparseRange
        );
        assert_eq!(
            analyze_scalar_keys(keys(1 << 20), TableLimits::MAP),
            ScalarKeyAnalysisResult::General
        );
        assert_eq!(
            analyze_scalar_keys(keys(1 << 20), TableLimits::SET),
            ScalarKeyAnalysisResult::SparseRange
        );

        // it doesn't matter without gaps
        assert_eq!(
            analyze_scalar_keys(0..=1 << 20, TableLimits::MAP),
            ScalarKeyAnalysisResult::DenseRange
        );
    }
}
