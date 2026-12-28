//! Lookups in maps whose keys are known at compile time.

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
use frozen_collections::{
    FzCaseInsensitiveAsciiStringMap, FzHashMap, FzOrderedMap, FzScalarMap, FzStringMap, MapQuery, fz_case_insensitive_ascii_string_map,
    fz_hash_map, fz_ordered_map, fz_scalar_map, fz_string_map,
};
use std::collections::{BTreeMap, HashMap};
use std::hash::RandomState;
use uncased::{Uncased, UncasedStr};

include!("common/workload.rs");

fn record(name: &str, age: i32) -> Record {
    Record {
        name: name.to_string(),
        age,
    }
}

/// Converts half of the keys to lowercase and a quarter to uppercase.
fn mix_case(mut keys: Vec<String>) -> Vec<String> {
    let mut random = Random(5);
    for key in &mut keys {
        match random.below(4) {
            0 => {}
            1 => key.make_ascii_uppercase(),
            _ => key.make_ascii_lowercase(),
        }
    }
    keys
}

fn uncased<const N: usize>(entries: [(&'static str, u64); N]) -> [(Uncased<'static>, u64); N] {
    entries.map(|(key, value)| (Uncased::new(key), value))
}

fn fold_map<K: Eq + core::hash::Hash, const N: usize>(entries: [(K, u64); N]) -> HashMap<K, u64, FixedState> {
    let mut map = HashMap::with_capacity_and_hasher(N, HASHER);
    map.extend(entries);
    map
}

include!(concat!(env!("OUT_DIR"), "/macro_lookups.rs"));
