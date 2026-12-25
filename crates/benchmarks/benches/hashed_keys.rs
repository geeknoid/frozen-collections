#![expect(missing_docs, reason = "Benchmark")]
#![allow(unused_qualifications, reason = "metabench macro expansion")]

use core::hash::Hash;
use core::hint::black_box;
use criterion::{BenchmarkId, Criterion};
use frozen_collections::{FzHashSet, SetQuery, fz_hash_set};

include!(concat!(env!("OUT_DIR"), "/hashed.rs"));

fn criterion_benchmarks(c: &mut Criterion) {
    hashed::register_criterion(c);
}

metabench::main!(
    criterion = criterion_benchmarks,
    benchmarks = [HASHED_CLASSIC, HASHED_FOLDHASH, HASHED_FZ_SET, HASHED_FZ_MACRO,],
);
