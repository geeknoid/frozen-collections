#![expect(missing_docs, reason = "Benchmark")]
#![allow(unused_qualifications, reason = "metabench macro expansion")]

use core::hint::black_box;
use criterion::{BenchmarkId, Criterion};
use foldhash::fast::FixedState;
use frozen_collections::{FzHashMap, FzOrderedMap, FzScalarMap, FzStringMap};
use std::collections::{BTreeMap, HashMap};

const HASH_SEED: u64 = 0x1234_5678;

fn shuffle_probe<T>(slice: &mut [T]) {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for i in (1..slice.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        #[expect(clippy::cast_possible_truncation, reason = "Benchmark shuffle index")]
        let j = (state as usize) % (i + 1);
        slice.swap(i, j);
    }
}

fn scalar_entries(size: usize) -> Vec<(i32, u64)> {
    let mut entries = Vec::with_capacity(size);
    for i in 0..size {
        #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "Benchmark key")]
        let key = (i as i32) * 2;
        entries.push((key, i as u64));
    }
    entries
}

fn scalar_probes(size: usize, hit_percent: usize) -> Vec<i32> {
    let total = size * 2;
    let hits = total * hit_percent / 100;
    let mut probes = Vec::with_capacity(total);
    for i in 0..hits {
        #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "Benchmark key")]
        let key = ((i % size) as i32) * 2;
        probes.push(key);
    }
    for i in hits..total {
        #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "Benchmark miss key")]
        let key = ((i % size) as i32) * 2 + 1;
        probes.push(key);
    }
    shuffle_probe(&mut probes);
    probes
}

fn string_entries(size: usize) -> Vec<(Box<str>, u64)> {
    let mut entries = Vec::with_capacity(size);
    for i in 0..size {
        entries.push((format!("key-{i:08}").into_boxed_str(), i as u64));
    }
    entries
}

fn string_probes(size: usize, hit_percent: usize) -> Vec<String> {
    let total = size * 2;
    let hits = total * hit_percent / 100;
    let mut probes = Vec::with_capacity(total);
    for i in 0..hits {
        probes.push(format!("key-{:08}", i % size));
    }
    for i in hits..total {
        probes.push(format!("miss-{:08}", i % size));
    }
    shuffle_probe(&mut probes);
    probes
}

fn large_value_entries(size: usize) -> Vec<(i32, [u64; 4])> {
    scalar_entries(size)
        .into_iter()
        .map(|(k, v)| (k, [v, v.wrapping_add(1), v.wrapping_add(2), v.wrapping_add(3)]))
        .collect()
}

// --- Scalar map get (u64 values, 50% hit, sizes 256..100_000) ---

const GROUP_SCALAR_MAP: &str = "map_get_scalar";

fn setup_scalar_fz(size: usize, hit_percent: usize) -> (FzScalarMap<i32, u64>, Vec<i32>) {
    (FzScalarMap::new(scalar_entries(size)), scalar_probes(size, hit_percent))
}

fn setup_scalar_std(size: usize) -> (HashMap<i32, u64, FixedState>, Vec<i32>) {
    let mut map = HashMap::with_hasher(FixedState::with_seed(HASH_SEED));
    map.extend(scalar_entries(size));
    (map, scalar_probes(size, 50))
}

fn setup_scalar_std_256() -> (HashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_scalar_std(256)
}
fn setup_scalar_std_1000() -> (HashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_scalar_std(1_000)
}
fn setup_scalar_std_10000() -> (HashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_scalar_std(10_000)
}
fn setup_scalar_std_100000() -> (HashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_scalar_std(100_000)
}

fn setup_scalar_fz_256() -> (FzScalarMap<i32, u64>, Vec<i32>) {
    setup_scalar_fz(256, 50)
}
fn setup_scalar_fz_1000() -> (FzScalarMap<i32, u64>, Vec<i32>) {
    setup_scalar_fz(1_000, 50)
}
fn setup_scalar_fz_10000() -> (FzScalarMap<i32, u64>, Vec<i32>) {
    setup_scalar_fz(10_000, 50)
}
fn setup_scalar_fz_100000() -> (FzScalarMap<i32, u64>, Vec<i32>) {
    setup_scalar_fz(100_000, 50)
}

#[metabench::benchmark(MAP_GET_SCALAR_STD, GROUP_SCALAR_MAP, "HashMap(foldhash)")]
#[bench::s256(setup = setup_scalar_std_256)]
#[bench::s1000(setup = setup_scalar_std_1000)]
#[bench::s10000(setup = setup_scalar_std_10000)]
#[bench::s100000(setup = setup_scalar_std_100000)]
fn map_get_scalar_std(state: (HashMap<i32, u64, FixedState>, Vec<i32>)) -> (HashMap<i32, u64, FixedState>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

#[metabench::benchmark(MAP_GET_SCALAR_FZ, GROUP_SCALAR_MAP, "FzScalarMap")]
#[bench::s256(setup = setup_scalar_fz_256)]
#[bench::s1000(setup = setup_scalar_fz_1000)]
#[bench::s10000(setup = setup_scalar_fz_10000)]
#[bench::s100000(setup = setup_scalar_fz_100000)]
fn map_get_scalar_fz(state: (FzScalarMap<i32, u64>, Vec<i32>)) -> (FzScalarMap<i32, u64>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

// --- Hash map get (u64 values, 50% hit, sizes 256..100_000) ---

const GROUP_HASH_MAP: &str = "map_get_hash";

fn setup_hash_fz(size: usize, hit_percent: usize) -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    (
        FzHashMap::with_hasher(scalar_entries(size), FixedState::with_seed(HASH_SEED)),
        scalar_probes(size, hit_percent),
    )
}

fn setup_hash_fz_256() -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_hash_fz(256, 50)
}
fn setup_hash_fz_1000() -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_hash_fz(1_000, 50)
}
fn setup_hash_fz_10000() -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_hash_fz(10_000, 50)
}
fn setup_hash_fz_100000() -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_hash_fz(100_000, 50)
}

#[metabench::benchmark(MAP_GET_HASH_STD, GROUP_HASH_MAP, "HashMap(foldhash)")]
#[bench::s256(setup = setup_scalar_std_256)]
#[bench::s1000(setup = setup_scalar_std_1000)]
#[bench::s10000(setup = setup_scalar_std_10000)]
#[bench::s100000(setup = setup_scalar_std_100000)]
fn map_get_hash_std(state: (HashMap<i32, u64, FixedState>, Vec<i32>)) -> (HashMap<i32, u64, FixedState>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

#[metabench::benchmark(MAP_GET_HASH_FZ, GROUP_HASH_MAP, "FzHashMap")]
#[bench::s256(setup = setup_hash_fz_256)]
#[bench::s1000(setup = setup_hash_fz_1000)]
#[bench::s10000(setup = setup_hash_fz_10000)]
#[bench::s100000(setup = setup_hash_fz_100000)]
fn map_get_hash_fz(state: (FzHashMap<i32, u64, FixedState>, Vec<i32>)) -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

// --- String map get (u64 values, 50% hit, sizes 256..100_000) ---

const GROUP_STRING_MAP: &str = "map_get_string";

fn setup_string_fz(size: usize, hit_percent: usize) -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    (
        FzStringMap::with_hasher(string_entries(size), FixedState::with_seed(HASH_SEED)),
        string_probes(size, hit_percent),
    )
}

fn setup_string_std(size: usize) -> (HashMap<Box<str>, u64, FixedState>, Vec<String>) {
    let mut map = HashMap::with_hasher(FixedState::with_seed(HASH_SEED));
    map.extend(string_entries(size));
    (map, string_probes(size, 50))
}

fn setup_string_std_256() -> (HashMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_std(256)
}
fn setup_string_std_1000() -> (HashMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_std(1_000)
}
fn setup_string_std_10000() -> (HashMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_std(10_000)
}
fn setup_string_std_100000() -> (HashMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_std(100_000)
}

fn setup_string_fz_256() -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_fz(256, 50)
}
fn setup_string_fz_1000() -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_fz(1_000, 50)
}
fn setup_string_fz_10000() -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_fz(10_000, 50)
}
fn setup_string_fz_100000() -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_fz(100_000, 50)
}

#[metabench::benchmark(MAP_GET_STRING_STD, GROUP_STRING_MAP, "HashMap(foldhash)")]
#[bench::s256(setup = setup_string_std_256)]
#[bench::s1000(setup = setup_string_std_1000)]
#[bench::s10000(setup = setup_string_std_10000)]
#[bench::s100000(setup = setup_string_std_100000)]
fn map_get_string_std(state: (HashMap<Box<str>, u64, FixedState>, Vec<String>)) -> (HashMap<Box<str>, u64, FixedState>, Vec<String>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key.as_str())));
    }
    (map, probes)
}

#[metabench::benchmark(MAP_GET_STRING_FZ, GROUP_STRING_MAP, "FzStringMap")]
#[bench::s256(setup = setup_string_fz_256)]
#[bench::s1000(setup = setup_string_fz_1000)]
#[bench::s10000(setup = setup_string_fz_10000)]
#[bench::s100000(setup = setup_string_fz_100000)]
fn map_get_string_fz(
    state: (FzStringMap<Box<str>, u64, FixedState>, Vec<String>),
) -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key.as_str())));
    }
    (map, probes)
}

// --- Ordered map get (u64 values, 50% hit, sizes 256..100_000) ---

const GROUP_ORDERED_MAP: &str = "map_get_ordered";

fn setup_ordered_fz(size: usize, hit_percent: usize) -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    (FzOrderedMap::new(scalar_entries(size)), scalar_probes(size, hit_percent))
}

fn setup_ordered_btree(size: usize) -> (BTreeMap<i32, u64>, Vec<i32>) {
    (BTreeMap::from_iter(scalar_entries(size)), scalar_probes(size, 50))
}

fn setup_ordered_btree_256() -> (BTreeMap<i32, u64>, Vec<i32>) {
    setup_ordered_btree(256)
}
fn setup_ordered_btree_1000() -> (BTreeMap<i32, u64>, Vec<i32>) {
    setup_ordered_btree(1_000)
}
fn setup_ordered_btree_10000() -> (BTreeMap<i32, u64>, Vec<i32>) {
    setup_ordered_btree(10_000)
}
fn setup_ordered_btree_100000() -> (BTreeMap<i32, u64>, Vec<i32>) {
    setup_ordered_btree(100_000)
}

fn setup_ordered_fz_256() -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    setup_ordered_fz(256, 50)
}
fn setup_ordered_fz_1000() -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    setup_ordered_fz(1_000, 50)
}
fn setup_ordered_fz_10000() -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    setup_ordered_fz(10_000, 50)
}
fn setup_ordered_fz_100000() -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    setup_ordered_fz(100_000, 50)
}

#[metabench::benchmark(MAP_GET_ORDERED_BTREE, GROUP_ORDERED_MAP, "BTreeMap")]
#[bench::s256(setup = setup_ordered_btree_256)]
#[bench::s1000(setup = setup_ordered_btree_1000)]
#[bench::s10000(setup = setup_ordered_btree_10000)]
#[bench::s100000(setup = setup_ordered_btree_100000)]
fn map_get_ordered_btree(state: (BTreeMap<i32, u64>, Vec<i32>)) -> (BTreeMap<i32, u64>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

#[metabench::benchmark(MAP_GET_ORDERED_FZ, GROUP_ORDERED_MAP, "FzOrderedMap")]
#[bench::s256(setup = setup_ordered_fz_256)]
#[bench::s1000(setup = setup_ordered_fz_1000)]
#[bench::s10000(setup = setup_ordered_fz_10000)]
#[bench::s100000(setup = setup_ordered_fz_100000)]
fn map_get_ordered_fz(state: (FzOrderedMap<i32, u64>, Vec<i32>)) -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

// --- Hit-rate sweep (0%, 50%, 100% at size 1_000) ---

const GROUP_HIT_RATE: &str = "map_hit_rate";

fn setup_scalar_hit0() -> (FzScalarMap<i32, u64>, Vec<i32>) {
    setup_scalar_fz(1_000, 0)
}
fn setup_scalar_hit100() -> (FzScalarMap<i32, u64>, Vec<i32>) {
    setup_scalar_fz(1_000, 100)
}
fn setup_hash_hit0() -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_hash_fz(1_000, 0)
}
fn setup_hash_hit100() -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    setup_hash_fz(1_000, 100)
}
fn setup_string_hit0() -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_fz(1_000, 0)
}
fn setup_string_hit100() -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    setup_string_fz(1_000, 100)
}
fn setup_ordered_hit0() -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    setup_ordered_fz(1_000, 0)
}
fn setup_ordered_hit100() -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    setup_ordered_fz(1_000, 100)
}

#[metabench::benchmark(HIT_RATE_SCALAR, GROUP_HIT_RATE, "FzScalarMap")]
#[bench::hit0(setup = setup_scalar_hit0)]
#[bench::hit50(setup = setup_scalar_fz_1000)]
#[bench::hit100(setup = setup_scalar_hit100)]
fn hit_rate_scalar(state: (FzScalarMap<i32, u64>, Vec<i32>)) -> (FzScalarMap<i32, u64>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

#[metabench::benchmark(HIT_RATE_HASH, GROUP_HIT_RATE, "FzHashMap")]
#[bench::hit0(setup = setup_hash_hit0)]
#[bench::hit50(setup = setup_hash_fz_1000)]
#[bench::hit100(setup = setup_hash_hit100)]
fn hit_rate_hash(state: (FzHashMap<i32, u64, FixedState>, Vec<i32>)) -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

#[metabench::benchmark(HIT_RATE_STRING, GROUP_HIT_RATE, "FzStringMap")]
#[bench::hit0(setup = setup_string_hit0)]
#[bench::hit50(setup = setup_string_fz_1000)]
#[bench::hit100(setup = setup_string_hit100)]
fn hit_rate_string(state: (FzStringMap<Box<str>, u64, FixedState>, Vec<String>)) -> (FzStringMap<Box<str>, u64, FixedState>, Vec<String>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key.as_str())));
    }
    (map, probes)
}

#[metabench::benchmark(HIT_RATE_ORDERED, GROUP_HIT_RATE, "FzOrderedMap")]
#[bench::hit0(setup = setup_ordered_hit0)]
#[bench::hit50(setup = setup_ordered_fz_1000)]
#[bench::hit100(setup = setup_ordered_hit100)]
fn hit_rate_ordered(state: (FzOrderedMap<i32, u64>, Vec<i32>)) -> (FzOrderedMap<i32, u64>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

// --- 32-byte value stride ---

const GROUP_LARGE_VALUE: &str = "map_large_value";

fn setup_large_val_scalar(size: usize) -> (FzScalarMap<i32, [u64; 4]>, Vec<i32>) {
    (FzScalarMap::new(large_value_entries(size)), scalar_probes(size, 50))
}

fn setup_large_val_hash(size: usize) -> (FzHashMap<i32, [u64; 4], FixedState>, Vec<i32>) {
    (
        FzHashMap::with_hasher(large_value_entries(size), FixedState::with_seed(HASH_SEED)),
        scalar_probes(size, 50),
    )
}

fn setup_large_val_scalar_1000() -> (FzScalarMap<i32, [u64; 4]>, Vec<i32>) {
    setup_large_val_scalar(1_000)
}
fn setup_large_val_scalar_10000() -> (FzScalarMap<i32, [u64; 4]>, Vec<i32>) {
    setup_large_val_scalar(10_000)
}
fn setup_large_val_hash_1000() -> (FzHashMap<i32, [u64; 4], FixedState>, Vec<i32>) {
    setup_large_val_hash(1_000)
}
fn setup_large_val_hash_10000() -> (FzHashMap<i32, [u64; 4], FixedState>, Vec<i32>) {
    setup_large_val_hash(10_000)
}

#[metabench::benchmark(LARGE_VAL_SCALAR, GROUP_LARGE_VALUE, "FzScalarMap([u64; 4])")]
#[bench::s1000(setup = setup_large_val_scalar_1000)]
#[bench::s10000(setup = setup_large_val_scalar_10000)]
fn large_val_scalar(state: (FzScalarMap<i32, [u64; 4]>, Vec<i32>)) -> (FzScalarMap<i32, [u64; 4]>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

#[metabench::benchmark(LARGE_VAL_HASH, GROUP_LARGE_VALUE, "FzHashMap([u64; 4])")]
#[bench::s1000(setup = setup_large_val_hash_1000)]
#[bench::s10000(setup = setup_large_val_hash_10000)]
fn large_val_hash(state: (FzHashMap<i32, [u64; 4], FixedState>, Vec<i32>)) -> (FzHashMap<i32, [u64; 4], FixedState>, Vec<i32>) {
    let (map, probes) = state;
    for key in &probes {
        _ = black_box(black_box(&map).get(black_box(key)));
    }
    (map, probes)
}

// --- get_mut and get_disjoint_mut ---

const GROUP_MAP_MUT: &str = "map_mut";

fn disjoint_pairs(size: usize) -> Vec<[i32; 2]> {
    let mut pairs = Vec::with_capacity(size / 2);
    for i in (0..size).step_by(2) {
        #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "Benchmark key")]
        let k0 = (i as i32) * 2;
        #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "Benchmark key")]
        let k1 = ((i + 1) as i32) * 2;
        pairs.push([k0, k1]);
    }
    shuffle_probe(&mut pairs);
    pairs
}

fn setup_disjoint_hash() -> (FzHashMap<i32, u64, FixedState>, Vec<[i32; 2]>) {
    (
        FzHashMap::with_hasher(scalar_entries(1_000), FixedState::with_seed(HASH_SEED)),
        disjoint_pairs(1_000),
    )
}

fn setup_disjoint_scalar() -> (FzScalarMap<i32, u64>, Vec<[i32; 2]>) {
    (FzScalarMap::new(scalar_entries(1_000)), disjoint_pairs(1_000))
}

#[metabench::benchmark(GET_MUT_SCALAR, GROUP_MAP_MUT, "FzScalarMap::get_mut")]
#[bench::s1000(setup = setup_scalar_fz_1000)]
fn get_mut_scalar(state: (FzScalarMap<i32, u64>, Vec<i32>)) -> (FzScalarMap<i32, u64>, Vec<i32>) {
    let (mut map, probes) = state;
    for key in &probes {
        if let Some(v) = map.get_mut(black_box(key)) {
            *v = v.wrapping_add(1);
        }
    }
    (map, probes)
}

#[metabench::benchmark(GET_MUT_HASH, GROUP_MAP_MUT, "FzHashMap::get_mut")]
#[bench::s1000(setup = setup_hash_fz_1000)]
fn get_mut_hash(state: (FzHashMap<i32, u64, FixedState>, Vec<i32>)) -> (FzHashMap<i32, u64, FixedState>, Vec<i32>) {
    let (mut map, probes) = state;
    for key in &probes {
        if let Some(v) = map.get_mut(black_box(key)) {
            *v = v.wrapping_add(1);
        }
    }
    (map, probes)
}

#[metabench::benchmark(GET_DISJOINT_MUT_SCALAR, GROUP_MAP_MUT, "FzScalarMap::get_disjoint_mut")]
#[bench::s1000(setup = setup_disjoint_scalar)]
fn get_disjoint_mut_scalar(state: (FzScalarMap<i32, u64>, Vec<[i32; 2]>)) -> (FzScalarMap<i32, u64>, Vec<[i32; 2]>) {
    let (mut map, pairs) = state;
    for [k0, k1] in &pairs {
        _ = black_box(map.get_disjoint_mut([black_box(k0), black_box(k1)]));
    }
    (map, pairs)
}

#[metabench::benchmark(GET_DISJOINT_MUT_HASH, GROUP_MAP_MUT, "FzHashMap::get_disjoint_mut")]
#[bench::s1000(setup = setup_disjoint_hash)]
fn get_disjoint_mut_hash(state: (FzHashMap<i32, u64, FixedState>, Vec<[i32; 2]>)) -> (FzHashMap<i32, u64, FixedState>, Vec<[i32; 2]>) {
    let (mut map, pairs) = state;
    for [k0, k1] in &pairs {
        _ = black_box(map.get_disjoint_mut([black_box(k0), black_box(k1)]));
    }
    (map, pairs)
}

fn criterion_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group(GROUP_SCALAR_MAP);
    for size in [256, 1_000, 10_000, 100_000] {
        let (std_map, std_probes) = setup_scalar_std(size);
        let _ = group.bench_function(BenchmarkId::new("HashMap(foldhash)", format!("s{size}")), |b| {
            b.iter(|| {
                for key in &std_probes {
                    _ = black_box(black_box(&std_map).get(black_box(key)));
                }
            });
        });

        let (fz_map, fz_probes) = setup_scalar_fz(size, 50);
        let _ = group.bench_function(BenchmarkId::new("FzScalarMap", format!("s{size}")), |b| {
            b.iter(|| {
                for key in &fz_probes {
                    _ = black_box(black_box(&fz_map).get(black_box(key)));
                }
            });
        });
    }
    group.finish();
}

metabench::main!(
    criterion = criterion_benchmarks,
    benchmarks = [
        MAP_GET_SCALAR_STD,
        MAP_GET_SCALAR_FZ,
        MAP_GET_HASH_STD,
        MAP_GET_HASH_FZ,
        MAP_GET_STRING_STD,
        MAP_GET_STRING_FZ,
        MAP_GET_ORDERED_BTREE,
        MAP_GET_ORDERED_FZ,
        HIT_RATE_SCALAR,
        HIT_RATE_HASH,
        HIT_RATE_STRING,
        HIT_RATE_ORDERED,
        LARGE_VAL_SCALAR,
        LARGE_VAL_HASH,
        GET_MUT_SCALAR,
        GET_MUT_HASH,
        GET_DISJOINT_MUT_SCALAR,
        GET_DISJOINT_MUT_HASH,
    ],
);
