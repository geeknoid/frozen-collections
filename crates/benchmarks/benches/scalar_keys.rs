#![expect(missing_docs, reason = "Benchmark")]
#![allow(unused_qualifications, reason = "metabench macro expansion")]

use core::hint::black_box;
use criterion::{BenchmarkId, Criterion};
use frozen_collections::{FzScalarSet, SetQuery, fz_scalar_set};

include!(concat!(env!("OUT_DIR"), "/dense_scalar.rs"));
include!(concat!(env!("OUT_DIR"), "/sparse_scalar.rs"));
include!(concat!(env!("OUT_DIR"), "/random_scalar.rs"));

fn criterion_benchmarks(c: &mut Criterion) {
    dense_scalar::register_criterion(c);
    sparse_scalar::register_criterion(c);
    random_scalar::register_criterion(c);
}

metabench::main!(
    criterion = criterion_benchmarks,
    benchmarks = [
        DENSE_SCALAR_CLASSIC,
        DENSE_SCALAR_FOLDHASH,
        DENSE_SCALAR_FZ_SET,
        DENSE_SCALAR_FZ_MACRO,
        SPARSE_SCALAR_CLASSIC,
        SPARSE_SCALAR_FOLDHASH,
        SPARSE_SCALAR_FZ_SET,
        SPARSE_SCALAR_FZ_MACRO,
        RANDOM_SCALAR_CLASSIC,
        RANDOM_SCALAR_FOLDHASH,
        RANDOM_SCALAR_FZ_SET,
        RANDOM_SCALAR_FZ_MACRO,
    ],
);
