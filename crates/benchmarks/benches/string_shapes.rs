//! Lookups in string maps whose keys have shapes that are hard on cheap hash functions.

#![allow(unused_qualifications, reason = "metabench macro expansion")]

use core::hint::black_box;
use criterion::{BenchmarkId, Criterion, Throughput};
use foldhash::fast::FixedState;
use frozen_collections::FzStringMap;
use std::collections::HashMap;

include!("common/string_keys.rs");

const HASH_SEED: u64 = 0x1234_5678;
const GROUP: &str = "string_shapes";

type StdState = (HashMap<Box<str>, usize, FixedState>, Vec<String>);
type FzState = (FzStringMap<Box<str>, usize, FixedState>, Vec<String>);

const SHAPES: [(&str, Shape); 3] = [
    ("varied_lengths", Shape::VariedLengths),
    ("shared_start", Shape::SharedStart),
    ("long", Shape::Long),
];

const SIZES: [usize; 3] = [1_000, 10_000, 100_000];

/// Returns as many present keys as missing ones, in random order.
fn make_probes(keys: &[String], shape: Shape) -> Vec<String> {
    let mut probes = keys.to_vec();
    probes.extend(make_keys(shape, keys.len(), 2));
    let mut random = Random(3);
    for i in (1..probes.len()).rev() {
        probes.swap(i, random.below(i + 1));
    }
    probes
}

fn setup_std(shape: Shape, size: usize) -> StdState {
    let keys = make_keys(shape, size, 1);
    let probes = make_probes(&keys, shape);
    let mut map = HashMap::with_capacity_and_hasher(size, FixedState::with_seed(HASH_SEED));
    map.extend(keys.into_iter().enumerate().map(|(i, k)| (k.into_boxed_str(), i)));
    (map, probes)
}

fn setup_fz(shape: Shape, size: usize) -> FzState {
    let keys = make_keys(shape, size, 1);
    let probes = make_probes(&keys, shape);
    let entries = keys.into_iter().enumerate().map(|(i, k)| (k, i)).collect();
    (FzStringMap::with_hasher(entries, FixedState::with_seed(HASH_SEED)), probes)
}

#[metabench::benchmark(SHAPES_STD, GROUP, "HashMap(foldhash)")]
#[bench::varied_lengths_1000(args = (Shape::VariedLengths, 1_000), setup = setup_std)]
#[bench::varied_lengths_10000(args = (Shape::VariedLengths, 10_000), setup = setup_std)]
#[bench::varied_lengths_100000(args = (Shape::VariedLengths, 100_000), setup = setup_std)]
#[bench::shared_start_1000(args = (Shape::SharedStart, 1_000), setup = setup_std)]
#[bench::shared_start_10000(args = (Shape::SharedStart, 10_000), setup = setup_std)]
#[bench::shared_start_100000(args = (Shape::SharedStart, 100_000), setup = setup_std)]
#[bench::long_1000(args = (Shape::Long, 1_000), setup = setup_std)]
#[bench::long_10000(args = (Shape::Long, 10_000), setup = setup_std)]
#[bench::long_100000(args = (Shape::Long, 100_000), setup = setup_std)]
fn get_std(state: StdState) -> StdState {
    for key in &state.1 {
        let _ = black_box(state.0.get(black_box(key.as_str())));
    }
    state
}

#[metabench::benchmark(SHAPES_FZ, GROUP, "FzStringMap")]
#[bench::varied_lengths_1000(args = (Shape::VariedLengths, 1_000), setup = setup_fz)]
#[bench::varied_lengths_10000(args = (Shape::VariedLengths, 10_000), setup = setup_fz)]
#[bench::varied_lengths_100000(args = (Shape::VariedLengths, 100_000), setup = setup_fz)]
#[bench::shared_start_1000(args = (Shape::SharedStart, 1_000), setup = setup_fz)]
#[bench::shared_start_10000(args = (Shape::SharedStart, 10_000), setup = setup_fz)]
#[bench::shared_start_100000(args = (Shape::SharedStart, 100_000), setup = setup_fz)]
#[bench::long_1000(args = (Shape::Long, 1_000), setup = setup_fz)]
#[bench::long_10000(args = (Shape::Long, 10_000), setup = setup_fz)]
#[bench::long_100000(args = (Shape::Long, 100_000), setup = setup_fz)]
fn get_fz(state: FzState) -> FzState {
    for key in &state.1 {
        let _ = black_box(state.0.get(black_box(key.as_str())));
    }
    state
}

fn criterion_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group(GROUP);
    let _ = group.sample_size(20);
    for (name, shape) in SHAPES {
        for size in SIZES {
            // one element per lookup
            let _ = group.throughput(Throughput::Elements(size as u64 * 2));
            let case = format!("{name}_{size}");
            let (map, probes) = setup_std(shape, size);
            let _ = group.bench_function(BenchmarkId::new(SHAPES_STD.benchmark_name(), &case), |b| {
                b.iter(|| probes.iter().filter(|key| map.contains_key(key.as_str())).count());
            });
            let (map, probes) = setup_fz(shape, size);
            let _ = group.bench_function(BenchmarkId::new(SHAPES_FZ.benchmark_name(), &case), |b| {
                b.iter(|| probes.iter().filter(|key| map.contains_key(key.as_str())).count());
            });
        }
    }
    group.finish();
}

metabench::main!(criterion = criterion_benchmarks, benchmarks = [SHAPES_STD, SHAPES_FZ]);
