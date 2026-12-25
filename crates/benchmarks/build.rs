//! Generates benchmark code.

#![expect(clippy::unwrap_used, reason = "panicking on failure is standard in build scripts")]

use rand::RngExt;
use rand_chacha::ChaChaRng;
use rand_chacha::rand_core::SeedableRng;
use std::env;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

const SIZES: [usize; 4] = [3, 16, 256, 1000];

fn create_bench_file(name: &str) -> BufWriter<File> {
    let out_dir = env::var_os("OUT_DIR").unwrap();
    let dest_path = Path::new(&out_dir).join(format!("{name}.rs"));
    BufWriter::new(File::create(dest_path).unwrap())
}

fn emit_scalar_suite(name: &str, upper: &str, literal_producer: impl Fn(&mut BufWriter<File>, usize)) {
    let mut file = create_bench_file(name);

    writeln!(file, "mod {name} {{").unwrap();
    writeln!(file, "    #![allow(clippy::allow_attributes, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::unreadable_literal, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::items_after_statements, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::explicit_auto_deref, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(unused_results, reason = \"Generated code\")]").unwrap();
    writeln!(
        file,
        "    use super::{{BenchmarkId, Criterion, FzScalarSet, SetQuery, black_box, fz_scalar_set}};"
    )
    .unwrap();
    writeln!(file).unwrap();
    writeln!(file, "    pub(super) const GROUP: &str = \"{name}\";").unwrap();
    writeln!(file).unwrap();
    emit_shuffle_helper(&mut file);

    for size in SIZES {
        writeln!(file, "    pub(super) fn setup_frozen_{size}() -> (impl SetQuery<i32>, Vec<i32>) {{").unwrap();
        writeln!(file, "        let frozen = fz_scalar_set!({{").unwrap();
        literal_producer(&mut file, size);
        writeln!(file, "        }});").unwrap();
        writeln!(file, "        let mut probe = Vec::with_capacity({size} * 2);").unwrap();
        writeln!(file, "        for i in &frozen {{").unwrap();
        writeln!(file, "            probe.push(*i);").unwrap();
        writeln!(file, "            probe.push((*i).wrapping_neg().wrapping_sub(1));").unwrap();
        writeln!(file, "        }}").unwrap();
        writeln!(file, "        shuffle_probe(&mut probe);").unwrap();
        writeln!(file, "        (frozen, probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(file, "    fn input_{size}() -> (Vec<i32>, Vec<i32>) {{").unwrap();
        writeln!(file, "        let frozen = fz_scalar_set!({{").unwrap();
        literal_producer(&mut file, size);
        writeln!(file, "        }});").unwrap();
        writeln!(file, "        let input: Vec<i32> = frozen.into_iter().collect();").unwrap();
        writeln!(file, "        let mut probe = Vec::with_capacity(input.len() * 2);").unwrap();
        writeln!(file, "        for i in &input {{").unwrap();
        writeln!(file, "            probe.push(*i);").unwrap();
        writeln!(file, "            probe.push((*i).wrapping_neg().wrapping_sub(1));").unwrap();
        writeln!(file, "        }}").unwrap();
        writeln!(file, "        shuffle_probe(&mut probe);").unwrap();
        writeln!(file, "        (input, probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_classic_{size}() -> (std::collections::HashSet<i32, std::hash::RandomState>, Vec<i32>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(
            file,
            "        (std::collections::HashSet::<_, std::hash::RandomState>::from_iter(input), probe)"
        )
        .unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_foldhash_{size}() -> (std::collections::HashSet<i32, foldhash::fast::RandomState>, Vec<i32>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(
            file,
            "        (std::collections::HashSet::<_, foldhash::fast::RandomState>::from_iter(input), probe)"
        )
        .unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(file, "    pub(super) fn setup_fz_set_{size}() -> (FzScalarSet<i32>, Vec<i32>) {{").unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(file, "        (FzScalarSet::new(input), probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();
    }

    writeln!(file, "    pub(super) fn register_criterion(c: &mut Criterion) {{").unwrap();
    writeln!(file, "        let mut group = c.benchmark_group(GROUP);").unwrap();
    for size in SIZES {
        for (setup, label) in [
            ("setup_classic", "HashSet(classic)"),
            ("setup_foldhash", "HashSet(foldhash)"),
            ("setup_fz_set", "FzScalarSet"),
            ("setup_frozen", "fz_scalar_set"),
        ] {
            writeln!(file, "        {{").unwrap();
            writeln!(file, "            let (s, probe) = {setup}_{size}();").unwrap();
            writeln!(
                file,
                "            group.bench_function(BenchmarkId::new(\"{label}\", \"s{size}\"), |b| {{"
            )
            .unwrap();
            writeln!(file, "                b.iter(|| {{").unwrap();
            writeln!(file, "                    for key in &probe {{").unwrap();
            writeln!(
                file,
                "                        _ = black_box(black_box(&s).contains(black_box(key)));"
            )
            .unwrap();
            writeln!(file, "                    }}").unwrap();
            writeln!(file, "                }});").unwrap();
            writeln!(file, "            }});").unwrap();
            writeln!(file, "        }}").unwrap();
        }
    }
    writeln!(file, "        group.finish();").unwrap();
    writeln!(file, "    }}").unwrap();
    writeln!(file, "}}").unwrap();
    writeln!(file).unwrap();

    emit_metabench_fn(
        &mut file,
        &format!("{upper}_CLASSIC"),
        &format!("{name}::GROUP"),
        "HashSet(classic)",
        &format!("{name}_classic"),
        &format!("{name}::setup_classic"),
        "(std::collections::HashSet<i32, std::hash::RandomState>, Vec<i32>)",
        "",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FOLDHASH"),
        &format!("{name}::GROUP"),
        "HashSet(foldhash)",
        &format!("{name}_foldhash"),
        &format!("{name}::setup_foldhash"),
        "(std::collections::HashSet<i32, foldhash::fast::RandomState>, Vec<i32>)",
        "",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FZ_SET"),
        &format!("{name}::GROUP"),
        "FzScalarSet",
        &format!("{name}_fz_set"),
        &format!("{name}::setup_fz_set"),
        "(FzScalarSet<i32>, Vec<i32>)",
        "",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FZ_MACRO"),
        &format!("{name}::GROUP"),
        "fz_scalar_set",
        &format!("{name}_fz_macro"),
        &format!("{name}::setup_frozen"),
        "(S, Vec<i32>)",
        "<S: SetQuery<i32>>",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    file.flush().unwrap();
}

fn emit_string_suite(name: &str, upper: &str, literal_producer: impl Fn(&mut BufWriter<File>, usize)) {
    let mut file = create_bench_file(name);

    writeln!(file, "mod {name} {{").unwrap();
    writeln!(file, "    #![allow(clippy::allow_attributes, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::unreadable_literal, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::items_after_statements, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::explicit_auto_deref, reason = \"Generated code\")]").unwrap();
    writeln!(
        file,
        "    #![allow(clippy::redundant_closure_for_method_calls, reason = \"Generated code\")]"
    )
    .unwrap();
    writeln!(file, "    #![allow(unused_results, reason = \"Generated code\")]").unwrap();
    writeln!(
        file,
        "    use super::{{Add, BenchmarkId, Criterion, FzStringSet, SetQuery, black_box, fz_string_set}};"
    )
    .unwrap();
    writeln!(file).unwrap();
    writeln!(file, "    pub(super) const GROUP: &str = \"{name}\";").unwrap();
    writeln!(file).unwrap();
    emit_shuffle_helper(&mut file);

    for size in SIZES {
        writeln!(
            file,
            "    pub(super) fn setup_frozen_{size}() -> (impl SetQuery<str>, Vec<String>) {{"
        )
        .unwrap();
        writeln!(file, "        let frozen = fz_string_set!({{").unwrap();
        literal_producer(&mut file, size);
        writeln!(file, "        }});").unwrap();
        writeln!(file, "        let mut probe = Vec::with_capacity({size} * 2);").unwrap();
        writeln!(file, "        for s in &frozen {{").unwrap();
        writeln!(file, "            probe.push((*s).to_string());").unwrap();
        writeln!(file, "            probe.push((*s).to_string().add(\"Hello\"));").unwrap();
        writeln!(file, "        }}").unwrap();
        writeln!(file, "        shuffle_probe(&mut probe);").unwrap();
        writeln!(file, "        (frozen, probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(file, "    fn input_{size}() -> (Vec<&'static str>, Vec<String>) {{").unwrap();
        writeln!(file, "        let frozen = fz_string_set!({{").unwrap();
        literal_producer(&mut file, size);
        writeln!(file, "        }});").unwrap();
        writeln!(file, "        let input: Vec<&'static str> = frozen.into_iter().collect();").unwrap();
        writeln!(file, "        let mut probe = Vec::with_capacity(input.len() * 2);").unwrap();
        writeln!(file, "        for s in &input {{").unwrap();
        writeln!(file, "            probe.push((*s).to_string());").unwrap();
        writeln!(file, "            probe.push((*s).to_string().add(\"Hello\"));").unwrap();
        writeln!(file, "        }}").unwrap();
        writeln!(file, "        shuffle_probe(&mut probe);").unwrap();
        writeln!(file, "        (input, probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_classic_{size}() -> (std::collections::HashSet<&'static str, std::hash::RandomState>, Vec<String>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(
            file,
            "        (std::collections::HashSet::<_, std::hash::RandomState>::from_iter(input), probe)"
        )
        .unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_foldhash_{size}() -> (std::collections::HashSet<&'static str, foldhash::fast::RandomState>, Vec<String>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(
            file,
            "        (std::collections::HashSet::<_, foldhash::fast::RandomState>::from_iter(input), probe)"
        )
        .unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_fz_set_{size}() -> (FzStringSet<Box<str>>, Vec<String>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(file, "        (FzStringSet::new(input), probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();
    }

    writeln!(file, "    pub(super) fn register_criterion(c: &mut Criterion) {{").unwrap();
    writeln!(file, "        let mut group = c.benchmark_group(GROUP);").unwrap();
    for size in SIZES {
        for (setup, label) in [
            ("setup_classic", "HashSet(classic)"),
            ("setup_foldhash", "HashSet(foldhash)"),
            ("setup_fz_set", "FzStringSet"),
            ("setup_frozen", "fz_string_set"),
        ] {
            writeln!(file, "        {{").unwrap();
            writeln!(file, "            let (s, probe) = {setup}_{size}();").unwrap();
            writeln!(
                file,
                "            group.bench_function(BenchmarkId::new(\"{label}\", \"s{size}\"), |b| {{"
            )
            .unwrap();
            writeln!(file, "                b.iter(|| {{").unwrap();
            writeln!(file, "                    for key in &probe {{").unwrap();
            writeln!(
                file,
                "                        _ = black_box(black_box(&s).contains(black_box(key.as_str())));"
            )
            .unwrap();
            writeln!(file, "                    }}").unwrap();
            writeln!(file, "                }});").unwrap();
            writeln!(file, "            }});").unwrap();
            writeln!(file, "        }}").unwrap();
        }
    }
    writeln!(file, "        group.finish();").unwrap();
    writeln!(file, "    }}").unwrap();
    writeln!(file, "}}").unwrap();
    writeln!(file).unwrap();

    emit_metabench_fn(
        &mut file,
        &format!("{upper}_CLASSIC"),
        &format!("{name}::GROUP"),
        "HashSet(classic)",
        &format!("{name}_classic"),
        &format!("{name}::setup_classic"),
        "(std::collections::HashSet<&'static str, std::hash::RandomState>, Vec<String>)",
        "",
        "black_box(black_box(&s).contains(black_box(key.as_str())))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FOLDHASH"),
        &format!("{name}::GROUP"),
        "HashSet(foldhash)",
        &format!("{name}_foldhash"),
        &format!("{name}::setup_foldhash"),
        "(std::collections::HashSet<&'static str, foldhash::fast::RandomState>, Vec<String>)",
        "",
        "black_box(black_box(&s).contains(black_box(key.as_str())))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FZ_SET"),
        &format!("{name}::GROUP"),
        "FzStringSet",
        &format!("{name}_fz_set"),
        &format!("{name}::setup_fz_set"),
        "(FzStringSet<Box<str>>, Vec<String>)",
        "",
        "black_box(black_box(&s).contains(black_box(key.as_str())))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FZ_MACRO"),
        &format!("{name}::GROUP"),
        "fz_string_set",
        &format!("{name}_fz_macro"),
        &format!("{name}::setup_frozen"),
        "(S, Vec<String>)",
        "<S: SetQuery<str>>",
        "black_box(black_box(&s).contains(black_box(key.as_str())))",
    );
    file.flush().unwrap();
}

fn emit_hashed_suite(name: &str, upper: &str, literal_producer: impl Fn(&mut BufWriter<File>, usize)) {
    let mut file = create_bench_file(name);

    writeln!(file, "mod {name} {{").unwrap();
    writeln!(file, "    #![allow(clippy::allow_attributes, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::unreadable_literal, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::items_after_statements, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::explicit_auto_deref, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(unused_results, reason = \"Generated code\")]").unwrap();
    writeln!(
        file,
        "    use super::{{BenchmarkId, Criterion, FzHashSet, Hash, SetQuery, black_box, fz_hash_set}};"
    )
    .unwrap();
    writeln!(file).unwrap();
    writeln!(file, "    pub(super) const GROUP: &str = \"{name}\";").unwrap();
    writeln!(file).unwrap();
    writeln!(file, "    #[derive(Clone, Debug, Eq, Hash, PartialEq)]").unwrap();
    writeln!(file, "    pub(super) struct Record {{").unwrap();
    writeln!(file, "        name: String,").unwrap();
    writeln!(file, "        age: i32,").unwrap();
    writeln!(file, "    }}").unwrap();
    writeln!(file).unwrap();
    emit_shuffle_helper(&mut file);

    for size in SIZES {
        writeln!(
            file,
            "    pub(super) fn setup_frozen_{size}() -> (impl SetQuery<Record>, Vec<Record>) {{"
        )
        .unwrap();
        writeln!(file, "        let frozen = fz_hash_set!({{").unwrap();
        literal_producer(&mut file, size);
        writeln!(file, "        }});").unwrap();
        writeln!(file, "        let mut probe = Vec::with_capacity({size} * 2);").unwrap();
        writeln!(file, "        for i in &frozen {{").unwrap();
        writeln!(file, "            probe.push(Record {{ name: i.name.clone(), age: i.age }});").unwrap();
        writeln!(
            file,
            "            probe.push(Record {{ name: i.name.clone(), age: i.age.wrapping_neg().wrapping_sub(1) }});"
        )
        .unwrap();
        writeln!(file, "        }}").unwrap();
        writeln!(file, "        shuffle_probe(&mut probe);").unwrap();
        writeln!(file, "        (frozen, probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(file, "    fn input_{size}() -> (Vec<Record>, Vec<Record>) {{").unwrap();
        writeln!(file, "        let frozen = fz_hash_set!({{").unwrap();
        literal_producer(&mut file, size);
        writeln!(file, "        }});").unwrap();
        writeln!(file, "        let input: Vec<Record> = frozen.into_iter().collect();").unwrap();
        writeln!(file, "        let mut probe = Vec::with_capacity(input.len() * 2);").unwrap();
        writeln!(file, "        for i in &input {{").unwrap();
        writeln!(file, "            probe.push(Record {{ name: i.name.clone(), age: i.age }});").unwrap();
        writeln!(
            file,
            "            probe.push(Record {{ name: i.name.clone(), age: i.age.wrapping_neg().wrapping_sub(1) }});"
        )
        .unwrap();
        writeln!(file, "        }}").unwrap();
        writeln!(file, "        shuffle_probe(&mut probe);").unwrap();
        writeln!(file, "        (input, probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_classic_{size}() -> (std::collections::HashSet<Record, std::hash::RandomState>, Vec<Record>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(
            file,
            "        (std::collections::HashSet::<_, std::hash::RandomState>::from_iter(input), probe)"
        )
        .unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_foldhash_{size}() -> (std::collections::HashSet<Record, foldhash::fast::RandomState>, Vec<Record>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(
            file,
            "        (std::collections::HashSet::<_, foldhash::fast::RandomState>::from_iter(input), probe)"
        )
        .unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_fz_set_{size}() -> (FzHashSet<Record>, Vec<Record>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(file, "        (FzHashSet::new(input), probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();
    }

    writeln!(file, "    pub(super) fn register_criterion(c: &mut Criterion) {{").unwrap();
    writeln!(file, "        let mut group = c.benchmark_group(GROUP);").unwrap();
    for size in SIZES {
        for (setup, label) in [
            ("setup_classic", "HashSet(classic)"),
            ("setup_foldhash", "HashSet(foldhash)"),
            ("setup_fz_set", "FzHashSet"),
            ("setup_frozen", "fz_hash_set"),
        ] {
            writeln!(file, "        {{").unwrap();
            writeln!(file, "            let (s, probe) = {setup}_{size}();").unwrap();
            writeln!(
                file,
                "            group.bench_function(BenchmarkId::new(\"{label}\", \"s{size}\"), |b| {{"
            )
            .unwrap();
            writeln!(file, "                b.iter(|| {{").unwrap();
            writeln!(file, "                    for key in &probe {{").unwrap();
            writeln!(
                file,
                "                        _ = black_box(black_box(&s).contains(black_box(key)));"
            )
            .unwrap();
            writeln!(file, "                    }}").unwrap();
            writeln!(file, "                }});").unwrap();
            writeln!(file, "            }});").unwrap();
            writeln!(file, "        }}").unwrap();
        }
    }
    writeln!(file, "        group.finish();").unwrap();
    writeln!(file, "    }}").unwrap();
    writeln!(file, "}}").unwrap();
    writeln!(file).unwrap();

    emit_metabench_fn(
        &mut file,
        &format!("{upper}_CLASSIC"),
        &format!("{name}::GROUP"),
        "HashSet(classic)",
        &format!("{name}_classic"),
        &format!("{name}::setup_classic"),
        &format!("(std::collections::HashSet<{name}::Record, std::hash::RandomState>, Vec<{name}::Record>)"),
        "",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FOLDHASH"),
        &format!("{name}::GROUP"),
        "HashSet(foldhash)",
        &format!("{name}_foldhash"),
        &format!("{name}::setup_foldhash"),
        &format!("(std::collections::HashSet<{name}::Record, foldhash::fast::RandomState>, Vec<{name}::Record>)"),
        "",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FZ_SET"),
        &format!("{name}::GROUP"),
        "FzHashSet",
        &format!("{name}_fz_set"),
        &format!("{name}::setup_fz_set"),
        &format!("(FzHashSet<{name}::Record>, Vec<{name}::Record>)"),
        "",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FZ_MACRO"),
        &format!("{name}::GROUP"),
        "fz_hash_set",
        &format!("{name}_fz_macro"),
        &format!("{name}::setup_frozen"),
        &format!("(S, Vec<{name}::Record>)"),
        &format!("<S: SetQuery<{name}::Record>>"),
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    file.flush().unwrap();
}

fn emit_ordered_suite(name: &str, upper: &str, literal_producer: impl Fn(&mut BufWriter<File>, usize)) {
    let mut file = create_bench_file(name);

    writeln!(file, "mod {name} {{").unwrap();
    writeln!(file, "    #![allow(clippy::allow_attributes, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::unreadable_literal, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::items_after_statements, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(clippy::explicit_auto_deref, reason = \"Generated code\")]").unwrap();
    writeln!(file, "    #![allow(unused_results, reason = \"Generated code\")]").unwrap();
    writeln!(
        file,
        "    use super::{{BenchmarkId, Criterion, FzOrderedSet, SetQuery, black_box, fz_ordered_set}};"
    )
    .unwrap();
    writeln!(file).unwrap();
    writeln!(file, "    pub(super) const GROUP: &str = \"{name}\";").unwrap();
    writeln!(file).unwrap();
    writeln!(file, "    #[derive(Clone, Debug, Eq, Ord, PartialOrd, PartialEq)]").unwrap();
    writeln!(file, "    pub(super) struct Record {{").unwrap();
    writeln!(file, "        name: String,").unwrap();
    writeln!(file, "        age: i32,").unwrap();
    writeln!(file, "    }}").unwrap();
    writeln!(file).unwrap();
    emit_shuffle_helper(&mut file);

    for size in SIZES {
        writeln!(
            file,
            "    pub(super) fn setup_frozen_{size}() -> (impl SetQuery<Record>, Vec<Record>) {{"
        )
        .unwrap();
        writeln!(file, "        let frozen = fz_ordered_set!({{").unwrap();
        literal_producer(&mut file, size);
        writeln!(file, "        }});").unwrap();
        writeln!(file, "        let mut probe = Vec::with_capacity({size} * 2);").unwrap();
        writeln!(file, "        for i in &frozen {{").unwrap();
        writeln!(file, "            probe.push(Record {{ name: i.name.clone(), age: i.age }});").unwrap();
        writeln!(
            file,
            "            probe.push(Record {{ name: i.name.clone(), age: i.age.wrapping_neg().wrapping_sub(1) }});"
        )
        .unwrap();
        writeln!(file, "        }}").unwrap();
        writeln!(file, "        shuffle_probe(&mut probe);").unwrap();
        writeln!(file, "        (frozen, probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(file, "    fn input_{size}() -> (Vec<Record>, Vec<Record>) {{").unwrap();
        writeln!(file, "        let frozen = fz_ordered_set!({{").unwrap();
        literal_producer(&mut file, size);
        writeln!(file, "        }});").unwrap();
        writeln!(file, "        let input: Vec<Record> = frozen.into_iter().collect();").unwrap();
        writeln!(file, "        let mut probe = Vec::with_capacity(input.len() * 2);").unwrap();
        writeln!(file, "        for i in &input {{").unwrap();
        writeln!(file, "            probe.push(Record {{ name: i.name.clone(), age: i.age }});").unwrap();
        writeln!(
            file,
            "            probe.push(Record {{ name: i.name.clone(), age: i.age.wrapping_neg().wrapping_sub(1) }});"
        )
        .unwrap();
        writeln!(file, "        }}").unwrap();
        writeln!(file, "        shuffle_probe(&mut probe);").unwrap();
        writeln!(file, "        (input, probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_btree_{size}() -> (std::collections::BTreeSet<Record>, Vec<Record>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(file, "        (std::collections::BTreeSet::<_>::from_iter(input), probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();

        writeln!(
            file,
            "    pub(super) fn setup_fz_set_{size}() -> (FzOrderedSet<Record>, Vec<Record>) {{"
        )
        .unwrap();
        writeln!(file, "        let (input, probe) = input_{size}();").unwrap();
        writeln!(file, "        (FzOrderedSet::new(input), probe)").unwrap();
        writeln!(file, "    }}").unwrap();
        writeln!(file).unwrap();
    }

    writeln!(file, "    pub(super) fn register_criterion(c: &mut Criterion) {{").unwrap();
    writeln!(file, "        let mut group = c.benchmark_group(GROUP);").unwrap();
    for size in SIZES {
        for (setup, label) in [
            ("setup_btree", "BTreeSet"),
            ("setup_fz_set", "FzOrderedSet"),
            ("setup_frozen", "fz_ordered_set"),
        ] {
            writeln!(file, "        {{").unwrap();
            writeln!(file, "            let (s, probe) = {setup}_{size}();").unwrap();
            writeln!(
                file,
                "            group.bench_function(BenchmarkId::new(\"{label}\", \"s{size}\"), |b| {{"
            )
            .unwrap();
            writeln!(file, "                b.iter(|| {{").unwrap();
            writeln!(file, "                    for key in &probe {{").unwrap();
            writeln!(
                file,
                "                        _ = black_box(black_box(&s).contains(black_box(key)));"
            )
            .unwrap();
            writeln!(file, "                    }}").unwrap();
            writeln!(file, "                }});").unwrap();
            writeln!(file, "            }});").unwrap();
            writeln!(file, "        }}").unwrap();
        }
    }
    writeln!(file, "        group.finish();").unwrap();
    writeln!(file, "    }}").unwrap();
    writeln!(file, "}}").unwrap();
    writeln!(file).unwrap();

    emit_metabench_fn(
        &mut file,
        &format!("{upper}_BTREE"),
        &format!("{name}::GROUP"),
        "BTreeSet",
        &format!("{name}_btree"),
        &format!("{name}::setup_btree"),
        &format!("(std::collections::BTreeSet<{name}::Record>, Vec<{name}::Record>)"),
        "",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FZ_SET"),
        &format!("{name}::GROUP"),
        "FzOrderedSet",
        &format!("{name}_fz_set"),
        &format!("{name}::setup_fz_set"),
        &format!("(FzOrderedSet<{name}::Record>, Vec<{name}::Record>)"),
        "",
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    emit_metabench_fn(
        &mut file,
        &format!("{upper}_FZ_MACRO"),
        &format!("{name}::GROUP"),
        "fz_ordered_set",
        &format!("{name}_fz_macro"),
        &format!("{name}::setup_frozen"),
        &format!("(S, Vec<{name}::Record>)"),
        &format!("<S: SetQuery<{name}::Record>>"),
        "black_box(black_box(&s).contains(black_box(key)))",
    );
    file.flush().unwrap();
}

fn emit_shuffle_helper(file: &mut BufWriter<File>) {
    writeln!(file, "    fn shuffle_probe<T>(slice: &mut [T]) {{").unwrap();
    writeln!(file, "        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;").unwrap();
    writeln!(file, "        for i in (1..slice.len()).rev() {{").unwrap();
    writeln!(file, "            state ^= state << 13;").unwrap();
    writeln!(file, "            state ^= state >> 7;").unwrap();
    writeln!(file, "            state ^= state << 17;").unwrap();
    writeln!(
        file,
        "            #[expect(clippy::cast_possible_truncation, reason = \"Benchmark shuffle index\")]"
    )
    .unwrap();
    writeln!(file, "            let j = (state as usize) % (i + 1);").unwrap();
    writeln!(file, "            slice.swap(i, j);").unwrap();
    writeln!(file, "        }}").unwrap();
    writeln!(file, "    }}").unwrap();
    writeln!(file).unwrap();
}

#[expect(clippy::too_many_arguments, reason = "build script code generator helper")]
fn emit_metabench_fn(
    file: &mut BufWriter<File>,
    identity: &str,
    group: &str,
    label: &str,
    fn_name: &str,
    setup_prefix: &str,
    state_ty: &str,
    generics: &str,
    contains_expr: &str,
) {
    writeln!(file, "#[metabench::benchmark({identity}, {group}, \"{label}\")]").unwrap();
    for size in SIZES {
        writeln!(file, "#[bench::s{size}(setup = {setup_prefix}_{size})]").unwrap();
    }
    writeln!(file, "fn {fn_name}{generics}(state: {state_ty}) -> {state_ty} {{").unwrap();
    writeln!(file, "    let (s, probe) = state;").unwrap();
    writeln!(file, "    for key in &probe {{").unwrap();
    writeln!(file, "        _ = {contains_expr};").unwrap();
    writeln!(file, "    }}").unwrap();
    writeln!(file, "    (s, probe)").unwrap();
    writeln!(file, "}}").unwrap();
    writeln!(file).unwrap();
}

fn emit_dense_scalar_benchmark() {
    fn dense_producer(file: &mut BufWriter<File>, size: usize) {
        for i in 0..size {
            writeln!(file, "            {i},").unwrap();
        }
    }

    emit_scalar_suite("dense_scalar", "DENSE_SCALAR", dense_producer);
}

fn emit_sparse_scalar_benchmark() {
    fn sparse_producer(file: &mut BufWriter<File>, size: usize) {
        for i in 0..size {
            let x = i * 2;
            writeln!(file, "            {x},").unwrap();
        }
    }

    emit_scalar_suite("sparse_scalar", "SPARSE_SCALAR", sparse_producer);
}

fn emit_random_scalar_benchmark() {
    fn random_producer(file: &mut BufWriter<File>, size: usize) {
        let mut rng = ChaChaRng::seed_from_u64(0x1234_5678);

        for _ in 0..size {
            let x: i32 = rng.random();
            writeln!(file, "            {x},").unwrap();
        }
    }

    emit_scalar_suite("random_scalar", "RANDOM_SCALAR", random_producer);
}

fn emit_prefixed_string_benchmark() {
    fn prefixed_producer(file: &mut BufWriter<File>, size: usize) {
        let mut rng = ChaChaRng::seed_from_u64(0x1234_5678);

        for _ in 0..size {
            let len: u32 = rng.random();
            let len = (len % 10) + 5;
            let mut s = String::new();
            for _ in 0..len {
                let x: u8 = rng.random();
                let x = (x % 26) + 97;
                s.push(x as char);
            }

            writeln!(file, "            \"Color-{s}\",").unwrap();
        }
    }

    emit_string_suite("prefixed_string", "PREFIXED_STRING", prefixed_producer);
}

fn emit_random_string_benchmark() {
    fn random_producer(file: &mut BufWriter<File>, size: usize) {
        let mut rng = ChaChaRng::seed_from_u64(0x1234_5678);

        for _ in 0..size {
            let len: u32 = rng.random();
            let len = (len % 10) + 5;
            let mut s = String::new();
            for _ in 0..len {
                let x: u8 = rng.random();
                let x = (x % 26) + 97;
                s.push(x as char);
            }

            writeln!(file, "            \"{s}\",").unwrap();
        }
    }

    emit_string_suite("random_string", "RANDOM_STRING", random_producer);
}

fn emit_hashed_benchmark() {
    fn hashed_producer(file: &mut BufWriter<File>, size: usize) {
        let mut rng = ChaChaRng::seed_from_u64(0x1234_5678);

        for _ in 0..size {
            let len: u32 = rng.random();
            let len = (len % 10) + 5;
            let mut s = String::new();
            for _ in 0..len {
                let x: u8 = rng.random();
                let x = (x % 26) + 97;
                s.push(x as char);
            }

            let age: i32 = rng.random();
            writeln!(file, "            Record {{ name: \"{s}\".to_string(), age: {age} }},").unwrap();
        }
    }

    emit_hashed_suite("hashed", "HASHED", hashed_producer);
}

fn emit_ordered_benchmark() {
    fn ordered_producer(file: &mut BufWriter<File>, size: usize) {
        let mut rng = ChaChaRng::seed_from_u64(0x1234_5678);

        for _ in 0..size {
            let len: u32 = rng.random();
            let len = (len % 10) + 5;
            let mut s = String::new();
            for _ in 0..len {
                let x: u8 = rng.random();
                let x = (x % 26) + 97;
                s.push(x as char);
            }

            let age: i32 = rng.random();
            writeln!(file, "            Record {{ name: \"{s}\".to_string(), age: {age} }},").unwrap();
        }
    }

    emit_ordered_suite("ordered", "ORDERED", ordered_producer);
}

fn main() {
    emit_dense_scalar_benchmark();
    emit_sparse_scalar_benchmark();
    emit_random_scalar_benchmark();
    emit_prefixed_string_benchmark();
    emit_random_string_benchmark();
    emit_ordered_benchmark();
    emit_hashed_benchmark();

    println!("cargo::rerun-if-changed=build.rs");
}
