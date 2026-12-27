//! The time it takes to generate collections, which every build of a program using the macros or the emitter pays.

#![allow(unused_qualifications, reason = "metabench macro expansion")]

use core::hint::black_box;
use criterion::{BatchSize, BenchmarkId, Criterion};
use frozen_collections::emit::{CollectionEmitter, CollectionEntry};
use syn::{Type, parse_quote};

include!("common/string_keys.rs");

const GROUP: &str = "emitter";

fn emitter(key_type: &Type) -> CollectionEmitter {
    CollectionEmitter::new(key_type).const_keys(true).const_values(true)
}

fn strings(size: usize) -> Vec<CollectionEntry<String>> {
    make_keys(Shape::VariedLengths, size, 1)
        .into_iter()
        .map(|key| CollectionEntry::set_entry(key.clone(), parse_quote! { #key }))
        .collect()
}

fn scalars(size: usize) -> Vec<CollectionEntry<u32>> {
    let mut random = Random(1);
    (0..size)
        .map(|_| {
            #[expect(clippy::cast_possible_truncation, reason = "Any number will do")]
            let key = random.next() as u32;
            CollectionEntry::set_entry(key, parse_quote! { #key })
        })
        .collect()
}

#[metabench::benchmark(EMIT_STRINGS, GROUP, "emit_string_collection")]
#[bench::n256(args = (256), setup = strings)]
#[bench::n1000(args = (1_000), setup = strings)]
#[bench::n10000(args = (10_000), setup = strings)]
fn emit_strings(entries: Vec<CollectionEntry<String>>) -> Result<String, String> {
    emitter(&parse_quote! { &'static str })
        .emit_string_collection(black_box(entries))
        .map(|code| code.to_string())
}

#[metabench::benchmark(EMIT_SCALARS, GROUP, "emit_scalar_collection")]
#[bench::n256(args = (256), setup = scalars)]
#[bench::n1000(args = (1_000), setup = scalars)]
#[bench::n10000(args = (10_000), setup = scalars)]
fn emit_scalars(entries: Vec<CollectionEntry<u32>>) -> Result<String, String> {
    emitter(&parse_quote! { u32 })
        .emit_scalar_collection(black_box(entries))
        .map(|code| code.to_string())
}

fn criterion_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group(GROUP);
    let _ = group.sample_size(10);
    for size in [256, 1_000, 10_000] {
        let case = format!("n{size}");
        let _ = group.bench_function(BenchmarkId::new(EMIT_STRINGS.benchmark_name(), &case), |b| {
            b.iter_batched(|| strings(size), emit_strings, BatchSize::LargeInput);
        });
        let _ = group.bench_function(BenchmarkId::new(EMIT_SCALARS.benchmark_name(), &case), |b| {
            b.iter_batched(|| scalars(size), emit_scalars, BatchSize::LargeInput);
        });
    }
    group.finish();
}

metabench::main!(criterion = criterion_benchmarks, benchmarks = [EMIT_STRINGS, EMIT_SCALARS]);
