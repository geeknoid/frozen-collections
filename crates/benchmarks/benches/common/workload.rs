// Included by the benchmarks which `scripts/perf_report.rs` turns into `BENCHMARKS.md`.

use core::hint::black_box;
use core::time::Duration;
use criterion::measurement::WallTime;
use criterion::{BenchmarkGroup, Criterion};
use foldhash::fast::FixedState;

/// Hashes are the same in every run, so that instruction counts only change along with the code.
const HASHER: FixedState = FixedState::with_seed(0x1234_5678);

/// The number of lookups per iteration, which the report script relies on.
///
/// This is large because CPUs memorize the outcomes of shorter sequences when they are repeated, which hides the cost of
/// wrongly predicted branches. Even 65,536 lookups are too few.
const PROBES: usize = 262_144;

struct Random(u64);

impl Random {
    /// This is `SplitMix64`.
    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    }

    #[expect(clippy::cast_possible_truncation, reason = "The result is less than the limit")]
    const fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Record {
    name: String,
    age: i32,
}

/// Returns keys to look up, `hit_percent` of which are present, in random order.
fn make_probes<K: Clone>(present: &[K], missing: &[K], hit_percent: usize) -> Vec<K> {
    let mut random = Random(3);
    (0..PROBES)
        .map(|_| {
            let keys = if random.below(100) < hit_percent { present } else { missing };
            keys[random.below(keys.len())].clone()
        })
        .collect()
}

/// Looks up every key, and uses the values of those which are present, as most callers do.
fn look_up<M, K>(map: &M, probes: &[K], get: impl for<'a> Fn(&'a M, &'a K) -> Option<&'a u64>) {
    for key in probes {
        if let Some(value) = get(black_box(map), black_box(key)) {
            let _ = black_box(*value);
        }
    }
}

fn configure<'a>(c: &'a mut Criterion, name: &str) -> BenchmarkGroup<'a, WallTime> {
    let mut group = c.benchmark_group(name);
    let _ = group
        .sample_size(10)
        .warm_up_time(Duration::from_millis(100))
        .measurement_time(Duration::from_millis(300));
    group
}
