//! Tests for scalars whose `Ord` order differs from their index order.

use frozen_collections::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Ranked {
    rank: usize,
    index: usize,
}

impl Scalar for Ranked {
    fn index(&self) -> usize {
        self.index
    }
}

/// Checks lookups in runtime collections holding scalars with the given indices, which are listed in `Ord` order.
fn check(indices: &[usize]) {
    let keys: Vec<_> = indices.iter().enumerate().map(|(rank, &index)| Ranked { rank, index }).collect();
    let map = FzScalarMap::new(keys.iter().map(|k| (*k, k.index)).collect());
    let set = FzScalarSet::new(keys.clone());

    for key in &keys {
        assert_eq!(map.get(key), Some(&key.index));
        assert_eq!(set.get(key), Some(key));
        assert!(set.contains(key));
    }
}

#[test]
fn dense_interior_out_of_order() {
    check(&[0, 2, 1, 3]);
}

#[test]
fn dense_reversed() {
    check(&[3, 2, 1, 0]);
}

#[test]
fn sparse_interior_out_of_order() {
    check(&[0, 3, 1, 6]);
}

#[test]
fn sparse_largest_index_in_middle() {
    check(&[0, 100, 3, 6]);
}

#[test]
fn sparse_reversed() {
    check(&[100, 6, 3, 0]);
}
