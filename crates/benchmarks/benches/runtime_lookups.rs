//! Lookups in maps whose keys are only known at runtime.

#![allow(unused_qualifications, reason = "metabench macro expansion")]
#![allow(
    clippy::allow_attributes,
    clippy::cloned_instead_of_copied,
    clippy::needless_collect,
    clippy::redundant_closure_for_method_calls,
    clippy::single_element_loop,
    clippy::significant_drop_tightening,
    clippy::type_complexity,
    clippy::unreadable_literal,
    reason = "Generated code"
)]
#![allow(clippy::unwrap_used, reason = "Benchmark")]

use criterion::BenchmarkId;
use frozen_collections::{FzHashMap, FzOrderedMap, FzScalarMap, FzStringMap};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::RandomState;

include!("common/workload.rs");

/// Keys to put into a map, and as many similar ones to leave out.
type Keys<K> = (Vec<K>, Vec<K>);

fn random_keys<K: Clone + Ord>(size: usize, mut make: impl FnMut(&mut Random) -> K) -> Keys<K> {
    let mut random = Random(1);
    let mut seen = BTreeSet::new();
    let mut present = Vec::with_capacity(size * 2);
    while present.len() < size * 2 {
        let key = make(&mut random);
        if seen.insert(key.clone()) {
            present.push(key);
        }
    }
    let missing = present.split_off(size);
    (present, missing)
}

fn shuffled(keys: impl Iterator<Item = i32>) -> Vec<i32> {
    let mut keys: Vec<_> = keys.collect();
    let mut random = Random(2);
    for i in (1..keys.len()).rev() {
        keys.swap(i, random.below(i + 1));
    }
    keys
}

/// The missing keys are right below and above the others.
fn consecutive_integers(size: usize) -> Keys<i32> {
    let size = i32::try_from(size).unwrap();
    let half = size / 2;
    (shuffled(0..size), shuffled((-half..0).chain(size..size + half)))
}

/// The missing keys are between the others.
fn even_integers(size: usize) -> Keys<i32> {
    let size = i32::try_from(size).unwrap();
    (shuffled((0..size).map(|i| i * 2)), shuffled((0..size).map(|i| i * 2 + 1)))
}

#[expect(clippy::cast_possible_truncation, reason = "Any bits will do")]
fn random_integers(size: usize) -> Keys<i32> {
    random_keys(size, |random| random.next() as i32)
}

fn word(random: &mut Random) -> String {
    let len = 5 + random.below(10);
    (0..len)
        .map(|_| char::from(b"abcdefghijklmnopqrstuvwxyz"[random.below(26)]))
        .collect()
}

fn words(size: usize) -> Keys<String> {
    random_keys(size, word)
}

fn identifiers(size: usize) -> Keys<String> {
    random_keys(size, |random| format!("customer-{:08}", random.below(100_000_000)))
}

fn records(size: usize) -> Keys<Record> {
    random_keys(size, |random| Record {
        name: word(random),
        age: i32::try_from(random.below(100)).unwrap(),
    })
}

fn boxed(entries: Vec<(String, u64)>) -> impl Iterator<Item = (Box<str>, u64)> {
    entries.into_iter().map(|(key, value)| (key.into_boxed_str(), value))
}

fn fold_map<K: Eq + core::hash::Hash>(entries: impl IntoIterator<Item = (K, u64)>) -> HashMap<K, u64, FixedState> {
    let entries: Vec<_> = entries.into_iter().collect();
    let mut map = HashMap::with_capacity_and_hasher(entries.len(), HASHER);
    map.extend(entries);
    map
}

/// Returns numbers which, combined with the value found by each lookup, result in the index of the next key.
///
/// The value of every key is its own index.
fn make_steps(key_count: usize) -> Vec<u64> {
    let mut random = Random(4);
    let mut index = 0;
    (0..PROBES)
        .map(|_| {
            let next = random.below(key_count) as u64;
            let step = index ^ next;
            index = next;
            step
        })
        .collect()
}

/// Looks up keys in random order, where every lookup depends on the result of the previous one.
#[expect(clippy::cast_possible_truncation, reason = "The results are indices")]
fn follow<M, K>(map: &M, (keys, steps): &(Vec<K>, Vec<u64>), get: impl for<'a> Fn(&'a M, &'a K) -> Option<&'a u64>) {
    let mut index = 0;
    for step in steps {
        index = (*get(black_box(map), black_box(&keys[index])).unwrap() ^ step) as usize;
    }
    let _ = black_box(index);
}

include!(concat!(env!("OUT_DIR"), "/runtime_lookups.rs"));
