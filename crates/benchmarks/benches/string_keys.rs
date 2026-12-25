#![expect(missing_docs, reason = "Benchmark")]
#![allow(unused_qualifications, reason = "metabench macro expansion")]

use core::hint::black_box;
use core::ops::Add;
use criterion::{BenchmarkId, Criterion};
use frozen_collections::{FzStringSet, SetQuery, fz_string_set};

include!(concat!(env!("OUT_DIR"), "/random_string.rs"));
include!(concat!(env!("OUT_DIR"), "/prefixed_string.rs"));

fn criterion_benchmarks(c: &mut Criterion) {
    random_string::register_criterion(c);
    prefixed_string::register_criterion(c);
}

metabench::main!(
    criterion = criterion_benchmarks,
    benchmarks = [
        RANDOM_STRING_CLASSIC,
        RANDOM_STRING_FOLDHASH,
        RANDOM_STRING_FZ_SET,
        RANDOM_STRING_FZ_MACRO,
        PREFIXED_STRING_CLASSIC,
        PREFIXED_STRING_FOLDHASH,
        PREFIXED_STRING_FZ_SET,
        PREFIXED_STRING_FZ_MACRO,
    ],
);
