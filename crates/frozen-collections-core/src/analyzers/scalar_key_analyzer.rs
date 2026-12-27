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

/// Look for well-known patterns we can optimize for with integer keys.
///
/// The keys must be supplied in their `Ord` order. The dense and sparse layouts depend on this being the same as the
/// order of the keys' indices, which custom scalars don't guarantee, so anything else is reported as [`General`](ScalarKeyAnalysisResult::General).
pub(crate) fn analyze_scalar_keys(keys: impl Iterator<Item: Scalar>) -> ScalarKeyAnalysisResult {
    const MAX_SPARSE_MULTIPLIER: usize = 10;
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
    } else if needed_count <= ALWAYS_SPARSE_THRESHOLD || needed_count < count.saturating_mul(MAX_SPARSE_MULTIPLIER) {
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
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_dense_range() {
        let keys = 1..=5;
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::DenseRange);
    }

    #[test]
    fn test_analyze_scalar_keys_sparse_range() {
        let keys = vec![1, 3, 5, 7, 128].into_iter();
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::SparseRange);
    }

    #[test]
    fn test_analyze_scalar_keys_general() {
        let keys = vec![1, 2, 4, 8, 129].into_iter();
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_indices_not_ascending() {
        assert_eq!(analyze_scalar_keys([0, 2, 1, 3].into_iter()), ScalarKeyAnalysisResult::General);
        assert_eq!(analyze_scalar_keys([3, 2, 1, 0].into_iter()), ScalarKeyAnalysisResult::General);
        assert_eq!(analyze_scalar_keys([0, 0, 1].into_iter()), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_full_usize_range() {
        let keys = vec![0usize, usize::MAX].into_iter();
        assert_eq!(analyze_scalar_keys(keys), ScalarKeyAnalysisResult::General);
    }

    #[test]
    fn test_analyze_scalar_keys_sparse_multiplier_boundary() {
        // count = 20, count * MAX_SPARSE_MULTIPLIER = 200 (> ALWAYS_SPARSE_THRESHOLD = 128)
        // needed_count = 199 < 200
        assert_eq!(analyze_scalar_keys((0..19).chain([198])), ScalarKeyAnalysisResult::SparseRange);

        // needed_count = 200 == 200
        assert_eq!(analyze_scalar_keys((0..19).chain([199])), ScalarKeyAnalysisResult::General);
    }
}
