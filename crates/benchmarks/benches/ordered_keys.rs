#![expect(missing_docs, reason = "Benchmark")]
#![allow(unused_qualifications, reason = "metabench macro expansion")]

use core::hint::black_box;
use criterion::{BenchmarkId, Criterion};
use frozen_collections::{FzOrderedSet, SetQuery, fz_ordered_set};

include!(concat!(env!("OUT_DIR"), "/ordered.rs"));

fn criterion_benchmarks(c: &mut Criterion) {
    ordered::register_criterion(c);
}

metabench::main!(
    criterion = criterion_benchmarks,
    benchmarks = [ORDERED_BTREE, ORDERED_FZ_SET, ORDERED_FZ_MACRO,],
);
