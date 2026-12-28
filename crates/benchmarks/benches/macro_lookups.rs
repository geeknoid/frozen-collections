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
    FzHashMap, FzOrderedMap, FzScalarMap, FzStringMap, MapQuery, fz_hash_map, fz_ordered_map, fz_scalar_map, fz_string_map,
};
use std::collections::{BTreeMap, HashMap};
use std::hash::RandomState;

include!("common/workload.rs");

fn record(name: &str, age: i32) -> Record {
    Record {
        name: name.to_string(),
        age,
    }
}

fn fold_map<K: Eq + core::hash::Hash, const N: usize>(entries: [(K, u64); N]) -> HashMap<K, u64, FixedState> {
    let mut map = HashMap::with_capacity_and_hasher(N, HASHER);
    map.extend(entries);
    map
}

include!(concat!(env!("OUT_DIR"), "/macro_lookups.rs"));
