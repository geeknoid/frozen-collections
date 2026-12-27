#![expect(missing_docs, reason = "Benchmark")]
#![allow(unused_qualifications, reason = "metabench macro expansion")]

use core::hint::black_box;
use criterion::{BatchSize, BenchmarkId, Criterion};
use foldhash::fast::FixedState;
use frozen_collections::{FzHashMap, FzOrderedMap, FzScalarMap, FzStringMap, FzStringSet};
use std::sync::LazyLock;

include!("common/string_keys.rs");

const HASH_SEED: u64 = 0x1234_5678;

fn int_entries(size: usize, with_duplicates: bool) -> Vec<(i32, u64)> {
    let unique_count = if with_duplicates { (size * 4 / 5).max(1) } else { size };
    let mut entries = Vec::with_capacity(size);
    for i in 0..size {
        #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "Benchmark key")]
        let key = ((i % unique_count) as i32) * 2;
        entries.push((key, i as u64));
    }
    entries
}

fn string_entries(size: usize, with_duplicates: bool) -> Vec<(String, u64)> {
    let unique_count = if with_duplicates { (size * 4 / 5).max(1) } else { size };
    let mut entries = Vec::with_capacity(size);
    for i in 0..size {
        entries.push((format!("key-{:08}", i % unique_count), i as u64));
    }
    entries
}

fn int_u16() -> Vec<(i32, u64)> {
    int_entries(16, false)
}
fn int_u256() -> Vec<(i32, u64)> {
    int_entries(256, false)
}
fn int_u1000() -> Vec<(i32, u64)> {
    int_entries(1_000, false)
}
fn int_u10000() -> Vec<(i32, u64)> {
    int_entries(10_000, false)
}
fn int_d16() -> Vec<(i32, u64)> {
    int_entries(16, true)
}
fn int_d256() -> Vec<(i32, u64)> {
    int_entries(256, true)
}
fn int_d1000() -> Vec<(i32, u64)> {
    int_entries(1_000, true)
}
fn int_d10000() -> Vec<(i32, u64)> {
    int_entries(10_000, true)
}

fn str_u16() -> Vec<(String, u64)> {
    string_entries(16, false)
}
fn str_u256() -> Vec<(String, u64)> {
    string_entries(256, false)
}
fn str_u1000() -> Vec<(String, u64)> {
    string_entries(1_000, false)
}
fn str_u10000() -> Vec<(String, u64)> {
    string_entries(10_000, false)
}
fn str_d16() -> Vec<(String, u64)> {
    string_entries(16, true)
}
fn str_d256() -> Vec<(String, u64)> {
    string_entries(256, true)
}
fn str_d1000() -> Vec<(String, u64)> {
    string_entries(1_000, true)
}
fn str_d10000() -> Vec<(String, u64)> {
    string_entries(10_000, true)
}

const GROUP_CONSTRUCT_HASH: &str = "construct_fz_hash_map";

#[metabench::benchmark(CONSTRUCT_FZ_HASH_MAP, GROUP_CONSTRUCT_HASH, "FzHashMap::with_hasher")]
#[bench::u16(setup = int_u16)]
#[bench::u256(setup = int_u256)]
#[bench::u1000(setup = int_u1000)]
#[bench::u10000(setup = int_u10000)]
#[bench::d16(setup = int_d16)]
#[bench::d256(setup = int_d256)]
#[bench::d1000(setup = int_d1000)]
#[bench::d10000(setup = int_d10000)]
fn construct_fz_hash_map(entries: Vec<(i32, u64)>) -> FzHashMap<i32, u64, FixedState> {
    black_box(FzHashMap::with_hasher(black_box(entries), FixedState::with_seed(HASH_SEED)))
}

const GROUP_CONSTRUCT_STRING: &str = "construct_fz_string_map";

#[metabench::benchmark(CONSTRUCT_FZ_STRING_MAP, GROUP_CONSTRUCT_STRING, "FzStringMap::with_hasher")]
#[bench::u16(setup = str_u16)]
#[bench::u256(setup = str_u256)]
#[bench::u1000(setup = str_u1000)]
#[bench::u10000(setup = str_u10000)]
#[bench::d16(setup = str_d16)]
#[bench::d256(setup = str_d256)]
#[bench::d1000(setup = str_d1000)]
#[bench::d10000(setup = str_d10000)]
fn construct_fz_string_map(entries: Vec<(String, u64)>) -> FzStringMap<Box<str>, u64, FixedState> {
    black_box(FzStringMap::with_hasher(black_box(entries), FixedState::with_seed(HASH_SEED)))
}

const GROUP_CONSTRUCT_ORDERED: &str = "construct_fz_ordered_map";

#[metabench::benchmark(CONSTRUCT_FZ_ORDERED_MAP, GROUP_CONSTRUCT_ORDERED, "FzOrderedMap::new")]
#[bench::u16(setup = int_u16)]
#[bench::u256(setup = int_u256)]
#[bench::u1000(setup = int_u1000)]
#[bench::u10000(setup = int_u10000)]
#[bench::d16(setup = int_d16)]
#[bench::d256(setup = int_d256)]
#[bench::d1000(setup = int_d1000)]
#[bench::d10000(setup = int_d10000)]
fn construct_fz_ordered_map(entries: Vec<(i32, u64)>) -> FzOrderedMap<i32, u64> {
    black_box(FzOrderedMap::new(black_box(entries)))
}

const GROUP_CONSTRUCT_SCALAR: &str = "construct_fz_scalar_map";

#[metabench::benchmark(CONSTRUCT_FZ_SCALAR_MAP, GROUP_CONSTRUCT_SCALAR, "FzScalarMap::new")]
#[bench::u16(setup = int_u16)]
#[bench::u256(setup = int_u256)]
#[bench::u1000(setup = int_u1000)]
#[bench::u10000(setup = int_u10000)]
#[bench::d16(setup = int_d16)]
#[bench::d256(setup = int_d256)]
#[bench::d1000(setup = int_d1000)]
#[bench::d10000(setup = int_d10000)]
fn construct_fz_scalar_map(entries: Vec<(i32, u64)>) -> FzScalarMap<i32, u64> {
    black_box(FzScalarMap::new(black_box(entries)))
}

const GROUP_CONSTRUCT_TEXT: &str = "construct_from_text";

fn shuffled(size: usize) -> Vec<(String, u64)> {
    make_keys(Shape::VariedLengths, size, 1).into_iter().zip(0..).collect()
}

fn sorted(size: usize) -> Vec<(String, u64)> {
    let mut entries = shuffled(size);
    entries.sort_unstable();
    entries
}

/// Keys which are borrowed from strings that are never freed, so that only the construction of the map gets measured.
fn borrowed(size: usize) -> Vec<(&'static str, u64)> {
    static KEYS: LazyLock<Vec<String>> = LazyLock::new(|| shuffled_keys(100_000));
    KEYS[..size].iter().map(String::as_str).zip(0..).collect()
}

fn shuffled_keys(size: usize) -> Vec<String> {
    make_keys(Shape::VariedLengths, size, 1)
}

const fn hasher() -> FixedState {
    FixedState::with_seed(HASH_SEED)
}

#[metabench::benchmark(TEXT_STRING_MAP, GROUP_CONSTRUCT_TEXT, "FzStringMap (shuffled)")]
#[bench::n1000(args = (1_000), setup = shuffled)]
#[bench::n10000(args = (10_000), setup = shuffled)]
#[bench::n100000(args = (100_000), setup = shuffled)]
fn text_string_map(entries: Vec<(String, u64)>) -> FzStringMap<Box<str>, u64, FixedState> {
    FzStringMap::with_hasher(black_box(entries), hasher())
}

#[metabench::benchmark(TEXT_STRING_MAP_SORTED, GROUP_CONSTRUCT_TEXT, "FzStringMap (sorted)")]
#[bench::n1000(args = (1_000), setup = sorted)]
#[bench::n10000(args = (10_000), setup = sorted)]
#[bench::n100000(args = (100_000), setup = sorted)]
fn text_string_map_sorted(entries: Vec<(String, u64)>) -> FzStringMap<Box<str>, u64, FixedState> {
    FzStringMap::with_hasher(black_box(entries), hasher())
}

#[metabench::benchmark(TEXT_STRING_MAP_BORROWED, GROUP_CONSTRUCT_TEXT, "FzStringMap (borrowed)")]
#[bench::n1000(args = (1_000), setup = borrowed)]
#[bench::n10000(args = (10_000), setup = borrowed)]
#[bench::n100000(args = (100_000), setup = borrowed)]
fn text_string_map_borrowed(entries: Vec<(&'static str, u64)>) -> FzStringMap<&'static str, u64, FixedState> {
    FzStringMap::with_hasher_for_str(black_box(entries), hasher())
}

#[metabench::benchmark(TEXT_STRING_SET, GROUP_CONSTRUCT_TEXT, "FzStringSet (shuffled)")]
#[bench::n1000(args = (1_000), setup = shuffled_keys)]
#[bench::n10000(args = (10_000), setup = shuffled_keys)]
#[bench::n100000(args = (100_000), setup = shuffled_keys)]
fn text_string_set(entries: Vec<String>) -> FzStringSet<Box<str>, FixedState> {
    FzStringSet::with_hasher(black_box(entries), hasher())
}

#[metabench::benchmark(TEXT_HASH_MAP, GROUP_CONSTRUCT_TEXT, "FzHashMap (shuffled)")]
#[bench::n1000(args = (1_000), setup = shuffled)]
#[bench::n10000(args = (10_000), setup = shuffled)]
#[bench::n100000(args = (100_000), setup = shuffled)]
fn text_hash_map(entries: Vec<(String, u64)>) -> FzHashMap<String, u64, FixedState> {
    FzHashMap::with_hasher(black_box(entries), hasher())
}

fn criterion_benchmarks(c: &mut Criterion) {
    text_benchmarks(c);

    let mut group = c.benchmark_group("construction");
    for size in [16, 256, 1_000, 10_000] {
        let base_int = int_entries(size, false);
        let _ = group.bench_function(BenchmarkId::new("FzHashMap", format!("u{size}")), |b| {
            b.iter(|| {
                black_box(FzHashMap::with_hasher(
                    black_box(base_int.clone()),
                    FixedState::with_seed(HASH_SEED),
                ))
            });
        });
        let _ = group.bench_function(BenchmarkId::new("FzOrderedMap", format!("u{size}")), |b| {
            b.iter(|| black_box(FzOrderedMap::new(black_box(base_int.clone()))));
        });
        let _ = group.bench_function(BenchmarkId::new("FzScalarMap", format!("u{size}")), |b| {
            b.iter(|| black_box(FzScalarMap::new(black_box(base_int.clone()))));
        });

        let base_str = string_entries(size, false);
        let _ = group.bench_function(BenchmarkId::new("FzStringMap", format!("u{size}")), |b| {
            b.iter(|| {
                black_box(FzStringMap::with_hasher(
                    black_box(base_str.clone()),
                    FixedState::with_seed(HASH_SEED),
                ))
            });
        });
    }
    group.finish();
}

fn text_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group(GROUP_CONSTRUCT_TEXT);
    let _ = group.sample_size(20);
    for size in [1_000, 10_000, 100_000] {
        let case = format!("n{size}");
        let _ = group.bench_function(BenchmarkId::new(TEXT_STRING_MAP.benchmark_name(), &case), |b| {
            b.iter_batched(|| shuffled(size), text_string_map, BatchSize::LargeInput);
        });
        let _ = group.bench_function(BenchmarkId::new(TEXT_STRING_MAP_SORTED.benchmark_name(), &case), |b| {
            b.iter_batched(|| sorted(size), text_string_map_sorted, BatchSize::LargeInput);
        });
        let _ = group.bench_function(BenchmarkId::new(TEXT_STRING_MAP_BORROWED.benchmark_name(), &case), |b| {
            b.iter_batched(|| borrowed(size), text_string_map_borrowed, BatchSize::LargeInput);
        });
        let _ = group.bench_function(BenchmarkId::new(TEXT_STRING_SET.benchmark_name(), &case), |b| {
            b.iter_batched(|| shuffled_keys(size), text_string_set, BatchSize::LargeInput);
        });
        let _ = group.bench_function(BenchmarkId::new(TEXT_HASH_MAP.benchmark_name(), &case), |b| {
            b.iter_batched(|| shuffled(size), text_hash_map, BatchSize::LargeInput);
        });
    }
    group.finish();
}

metabench::main!(
    criterion = criterion_benchmarks,
    benchmarks = [
        CONSTRUCT_FZ_HASH_MAP,
        CONSTRUCT_FZ_STRING_MAP,
        CONSTRUCT_FZ_ORDERED_MAP,
        CONSTRUCT_FZ_SCALAR_MAP,
        TEXT_STRING_MAP,
        TEXT_STRING_MAP_SORTED,
        TEXT_STRING_MAP_BORROWED,
        TEXT_STRING_SET,
        TEXT_HASH_MAP,
    ],
);
