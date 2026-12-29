#!/usr/bin/env -S cargo +nightly -Zscript
---
[package]
edition = "2024"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
---
//! Measure lookup times and instruction counts via `metabench` and rebuild `BENCHMARKS.md`.
//!
//! Every number in the report comes directly from a `metabench` JSON report
//! produced by running the benchmark targets under Criterion, which measures time,
//! and under Gungraun (Callgrind), which counts instructions.
//! Missing measurements are hard errors so a renamed or removed benchmark
//! cannot silently leave a stale row.
//!
//! # Requirements
//!
//! - `valgrind` on `PATH`
//! - `gungraun-runner` on `PATH` matching the `gungraun` version in `Cargo.lock`
//!   (currently `0.20.0`, e.g. `cargo install --locked gungraun-runner --version 0.20.0`)
//!
//! Times are only meaningful when the computer is otherwise idle. If `taskset` is
//! available, they are measured on one of the fastest cores.
//!
//! The script itself runs on nightly via `-Zscript`, while the benchmarks build
//! and run with the repository's pinned toolchain (`rust-toolchain.toml`).
//!
//! # Usage
//!
//! From anywhere in the repository:
//!
//! ```text
//! scripts/perf_report.rs
//! scripts/perf_report.rs --output PATH
//! scripts/perf_report.rs --allow-dirty
//! ```

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

use serde::Deserialize;

/// Where [`run_bench`] writes each target's `metabench` JSON/Markdown reports.
const REPORTS: &str = "target/perf-report/reports";

/// Benchmark targets to measure.
const BENCHES: &[&str] = &["runtime_lookups", "macro_lookups"];

/// Lookups in every benchmark. This is `PROBES` in `crates/benchmarks/benches/common/workload.rs`.
const LOOKUPS: f64 = 262_144.0;

/// Collection sizes measured for keys known at runtime.
const SIZES: &[usize] = &[10, 100, 1_000, 1_750, 10_000, 100_000];

/// Percentages of lookups which find their key.
const HITS: &[usize] = &[100, 50, 0];

/// A table with a row for every size and percentage of lookups which find their key.
struct Suite {
    group: &'static str,
    title: &'static str,
    description: &'static str,
    sizes: &'static [usize],
    hits: &'static [usize],
    baseline: &'static str,
    variants: &'static [&'static str],
}

const FOLDHASH: &str = "HashMap + foldhash";

const SCALAR: &[&str] = &["HashMap", FOLDHASH, "FzScalarMap"];
const STRING: &[&str] = &["HashMap", FOLDHASH, "FzStringMap"];
const HASH: &[&str] = &["HashMap", FOLDHASH, "FzHashMap"];
const ORDERED: &[&str] = &["BTreeMap", "FzOrderedMap"];

const STRING_MACRO: &[&str] = &["HashMap", FOLDHASH, "FzStringMap", "fz_string_map!"];

const UNCASED: &str = "HashMap<Uncased> + foldhash";

const fn runtime(
    group: &'static str,
    title: &'static str,
    description: &'static str,
    variants: &'static [&'static str],
) -> Suite {
    Suite {
        group,
        title,
        description,
        sizes: SIZES,
        hits: HITS,
        baseline: FOLDHASH,
        variants,
    }
}

const fn literal(
    group: &'static str,
    title: &'static str,
    description: &'static str,
    sizes: &'static [usize],
    variants: &'static [&'static str],
) -> Suite {
    Suite {
        group,
        title,
        description,
        sizes,
        hits: HITS,
        baseline: FOLDHASH,
        variants,
    }
}

const fn dependent(
    group: &'static str,
    title: &'static str,
    variants: &'static [&'static str],
) -> Suite {
    Suite {
        group,
        title,
        description: "",
        sizes: SIZES,
        hits: &[100],
        baseline: FOLDHASH,
        variants,
    }
}

struct Section {
    title: &'static str,
    description: &'static str,
    suites: &'static [Suite],
}

const SECTIONS: &[Section] = &[
    Section {
        title: "Keys Known at Compile Time",
        description: "These maps are created by macros, from keys that are literals unless noted otherwise. The runtime types are shown for comparison.",
        suites: &[
            literal(
                "http_methods",
                "HTTP Methods",
                "The 9 standard HTTP methods. Missing keys are WebDAV methods.",
                &[9],
                STRING_MACRO,
            ),
            literal(
                "rust_keywords",
                "Rust Keywords",
                "Rust's keywords. Missing keys are common identifiers.",
                &[52],
                STRING_MACRO,
            ),
            literal(
                "http_headers",
                "HTTP Headers",
                "Common HTTP headers. Missing keys are less common headers.",
                &[61],
                STRING_MACRO,
            ),
            Suite {
                group: "case_insensitive_http_headers",
                title: "Case-Insensitive HTTP Headers",
                description: "The same headers, written like `Content-Type`, in maps which ignore case. Half of the lookups use lowercase, a quarter uppercase, and the others the original spelling.",
                sizes: &[61],
                hits: HITS,
                baseline: UNCASED,
                variants: &[
                    "HashMap<Uncased>",
                    UNCASED,
                    "FzCaseInsensitiveAsciiStringMap",
                    "fz_case_insensitive_ascii_string_map!",
                ],
            },
            literal(
                "country_codes",
                "Country Codes",
                "The two-letter ISO 3166-1 country codes. Missing keys are all other pairs of letters.",
                &[249],
                STRING_MACRO,
            ),
            literal(
                "http_status_codes",
                "HTTP Status Codes",
                "Standard HTTP status codes, as `i32`. Missing keys are the unused codes from 100 to 599.",
                &[61],
                &["HashMap", FOLDHASH, "FzScalarMap", "fz_scalar_map!"],
            ),
            literal(
                "three_records",
                "Three Structs",
                "Keys of type `Record { name: String, age: i32 }`, which aren't literals. With more than 3 such keys, `fz_hash_map!` creates an `FzHashMap`.",
                &[3],
                &["HashMap", FOLDHASH, "FzHashMap", "fz_hash_map!"],
            ),
            Suite {
                group: "three_ordered_records",
                title: "Three Ordered Structs",
                description: "The same keys in ordered maps. With more than 3 such keys, `fz_ordered_map!` creates an `FzOrderedMap`.",
                sizes: &[3],
                hits: HITS,
                baseline: "BTreeMap",
                variants: &["BTreeMap", "FzOrderedMap", "fz_ordered_map!"],
            },
        ],
    },
    Section {
        title: "Keys Known at Runtime",
        description: "The standard hash map's table is about half full with 1,000 entries, which suits it well, and nearly full with 1,750.",
        suites: &[
            runtime(
                "consecutive_integers",
                "Consecutive Integers",
                "`i32` keys starting at 0. Missing keys are right below and above them.",
                SCALAR,
            ),
            runtime(
                "even_integers",
                "Integers With Gaps",
                "Every other `i32`, starting at 0. Missing keys are in the gaps.",
                SCALAR,
            ),
            runtime(
                "random_integers",
                "Random Integers",
                "Random `i32` keys.",
                SCALAR,
            ),
            runtime(
                "words",
                "Words",
                "Strings of 5 to 14 random letters.",
                STRING,
            ),
            runtime(
                "identifiers",
                "Identifiers",
                "Strings such as `customer-01234567`, with random digits.",
                STRING,
            ),
            runtime(
                "records",
                "Structs",
                "Keys of type `Record { name: String, age: i32 }`, with random names.",
                HASH,
            ),
            Suite {
                group: "ordered_records",
                title: "Ordered Structs",
                description: "The same keys in ordered maps.",
                sizes: SIZES,
                hits: HITS,
                baseline: "BTreeMap",
                variants: ORDERED,
            },
        ],
    },
    Section {
        title: "Dependent Lookups",
        description: "In the tables above, the CPU can work on several lookups at once. Here, each key depends on the value found by the previous lookup, so that they have to happen one after the other. All keys are present.",
        suites: &[
            dependent(
                "dependent_integers",
                "Dependent: Random Integers",
                &[FOLDHASH, "FzScalarMap"],
            ),
            dependent(
                "dependent_words",
                "Dependent: Words",
                &[FOLDHASH, "FzStringMap"],
            ),
            dependent(
                "dependent_records",
                "Dependent: Structs",
                &[FOLDHASH, "FzHashMap"],
            ),
        ],
    },
];

#[derive(Clone)]
struct Evidence {
    toolchain: Toolchain,
    tools: Tools,
}

#[derive(Clone)]
struct Toolchain {
    version: String,
    cargo: String,
    target: String,
}

#[derive(Clone)]
struct Tools {
    valgrind: String,
    gungraun_runner: String,
}

struct Artifact {
    evidence: Evidence,
    results: BTreeMap<Case, Measurement>,
}

/// Group, variant, size, and percentage of lookups which find their key.
type Case = (String, String, usize, usize);

/// What a single lookup takes on average.
#[derive(Clone, Copy, Default)]
struct Measurement {
    nanoseconds: Option<f64>,
    instructions: Option<f64>,
}

#[derive(Clone, Copy)]
enum Engine {
    Time,
    Instructions,
}

impl Engine {
    const fn name(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Instructions => "instructions",
        }
    }
}

#[derive(Deserialize)]
struct Report {
    entries: Vec<ReportEntry>,
}

#[derive(Deserialize)]
struct ReportEntry {
    identity: String,
    results: BTreeMap<String, EngineResult>,
}

#[derive(Deserialize)]
struct EngineResult {
    #[serde(default)]
    metrics: BTreeMap<String, Metric>,
}

#[derive(Deserialize)]
struct Metric {
    value: serde_json::Value,
    #[serde(default)]
    unit: Option<String>,
}

fn main() -> ExitCode {
    match run() {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("perf_report: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<String, String> {
    let mut destination = None;
    let mut allow_dirty = false;
    let mut arguments = env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--output" => {
                destination = Some(PathBuf::from(
                    arguments.next().ok_or("--output needs a path")?,
                ));
            }
            "--allow-dirty" => allow_dirty = true,
            "--help" | "-h" => return Ok(usage()),
            other => return Err(format!("unrecognised argument `{other}`; try --help")),
        }
    }

    let workspace_root = workspace_root()?;
    let artifact = collect(&workspace_root, allow_dirty)?;
    let report = render(&artifact)?;

    let destination = destination
        .map(|path| {
            if path.is_absolute() {
                path
            } else {
                workspace_root.join(path)
            }
        })
        .unwrap_or_else(|| workspace_root.join("BENCHMARKS.md"));
    fs::write(&destination, &report)
        .map_err(|error| format!("cannot write {}: {error}", destination.display()))?;
    Ok(format!(
        "wrote {} from {} benchmarks",
        destination.display(),
        artifact.results.len(),
    ))
}

fn usage() -> String {
    "usage: scripts/perf_report.rs [--output PATH] [--allow-dirty]\n\
     \n\
     \x20 (no flags)     measure every suite from a clean tree, then write BENCHMARKS.md\n\
     \x20 --output PATH  write the report to a different path\n\
     \x20 --allow-dirty  measure uncommitted changes"
        .to_string()
}

fn workspace_root() -> Result<PathBuf, String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("cannot find workspace root from {}", manifest_dir.display()))
}

fn check_prerequisites(workspace_root: &Path) -> Result<Tools, String> {
    let valgrind = command_output(workspace_root, "valgrind", ["--version"]).map_err(|_| {
        "missing `valgrind` on PATH; install Valgrind (e.g. `sudo apt-get install valgrind`) \
         to collect Callgrind instruction counts"
            .to_string()
    })?;
    let gungraun_runner = command_output(workspace_root, "gungraun-runner", ["--version"])
        .map_err(|_| {
            "missing `gungraun-runner` on PATH; install it with \
             `cargo install --locked gungraun-runner --version 0.20.0`"
                .to_string()
        })?;
    Ok(Tools {
        valgrind,
        gungraun_runner,
    })
}

fn collect(workspace_root: &Path, allow_dirty: bool) -> Result<Artifact, String> {
    let dirty = command_output(
        workspace_root,
        "git",
        ["status", "--porcelain=v1", "--untracked-files=all"],
    )?;
    if !dirty.is_empty() && !allow_dirty {
        return Err("refusing to publish a benchmark report from a dirty tree; \
             commit every change first, or pass --allow-dirty"
            .to_string());
    }
    let tools = check_prerequisites(workspace_root)?;

    clear_previous_results(workspace_root)?;

    println!("building the benchmarks...");
    run_cargo_bench(workspace_root, None, BENCHES, &["--no-run"])?;

    // instruction counts don't depend on what else is running, unlike times
    let parallel = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    let parallel = format!("--gungraun-arg=--parallel={parallel}");
    println!("counting instructions...");
    for bench in BENCHES {
        run_bench(
            workspace_root,
            bench,
            Engine::Instructions,
            None,
            &["--gungraun", &parallel],
        )?;
    }

    let core = fastest_core();
    println!("measuring times...");
    for bench in BENCHES {
        run_bench(workspace_root, bench, Engine::Time, core, &["--criterion"])?;
    }

    Ok(Artifact {
        evidence: collect_evidence(workspace_root, tools)?,
        results: collect_results(workspace_root)?,
    })
}

/// Finds a core to measure times on, because some computers have cores of different speeds.
///
/// Returns nothing if the operating system doesn't tell, or if there is no way to choose a core.
fn fastest_core() -> Option<usize> {
    Command::new("taskset").arg("--version").output().ok()?;
    allowed_cores()?
        .into_iter()
        .filter_map(|core| {
            let capacity =
                fs::read_to_string(format!("/sys/devices/system/cpu/cpu{core}/cpu_capacity"))
                    .ok()?;
            Some((capacity.trim().parse::<u64>().ok()?, core))
        })
        .max()
        .map(|(_, core)| core)
}

/// Returns the cores which this process may use, or nothing if the operating system doesn't tell.
fn allowed_cores() -> Option<Vec<usize>> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let ranges = status
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))?;

    // for example 0-3,8,10-11
    let mut cores = Vec::new();
    for range in ranges.trim().split(',') {
        let (first, last) = range.split_once('-').unwrap_or((range, range));
        cores.extend(first.parse::<usize>().ok()?..=last.parse().ok()?);
    }
    Some(cores)
}

fn report_path(workspace_root: &Path, bench: &str, engine: Engine) -> PathBuf {
    workspace_root
        .join(REPORTS)
        .join(format!("{bench}-{}", engine.name()))
}

fn run_bench(
    workspace_root: &Path,
    bench: &str,
    engine: Engine,
    core: Option<usize>,
    arguments: &[&str],
) -> Result<(), String> {
    let output = report_path(workspace_root, bench, engine);
    let output = output
        .to_str()
        .ok_or("the workspace's path isn't valid UTF-8")?;
    let arguments = [&["--"], arguments, &["--no-baseline", "--output", output]].concat();
    run_cargo_bench(workspace_root, core, &[bench], &arguments)
}

fn run_cargo_bench(
    workspace_root: &Path,
    core: Option<usize>,
    benches: &[&str],
    arguments: &[&str],
) -> Result<(), String> {
    let mut command = core.map_or_else(
        || Command::new("cargo"),
        |core| {
            let mut command = Command::new("taskset");
            command.args(["--cpu-list", &core.to_string(), "cargo"]);
            command
        },
    );
    command
        .current_dir(workspace_root)
        .env("CARGO_TARGET_DIR", workspace_root.join("target"));
    command.args(["bench", "-p", "benchmarks"]);
    for bench in benches {
        command.args(["--bench", bench]);
    }
    let status = repository_toolchain(&mut command)
        .args(arguments)
        .status()
        .map_err(|error| format!("cannot run cargo bench for {benches:?}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo bench for {benches:?} failed with {status}"))
    }
}

fn clear_previous_results(workspace_root: &Path) -> Result<(), String> {
    let reports_dir = workspace_root.join(REPORTS);
    if reports_dir.is_dir() {
        fs::remove_dir_all(&reports_dir)
            .map_err(|error| format!("cannot remove {}: {error}", reports_dir.display()))?;
    }
    Ok(())
}

/// Remove `RUSTUP_TOOLCHAIN` so child `cargo`/`rustc` processes use the
/// repository's `rust-toolchain.toml` rather than the script's nightly.
fn repository_toolchain(command: &mut Command) -> &mut Command {
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().ends_with("RUSTUP_TOOLCHAIN") {
            command.env_remove(name);
        }
    }
    command
}

fn command_output<I, S>(
    root: &Path,
    program: impl AsRef<OsStr>,
    arguments: I,
) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let program = program.as_ref();
    let output = repository_toolchain(Command::new(program).current_dir(root))
        .args(arguments)
        .output()
        .map_err(|error| format!("cannot run {}: {error}", program.to_string_lossy()))?;
    if !output.status.success() {
        return Err(format!(
            "{} failed: {}",
            program.to_string_lossy(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn collect_evidence(workspace_root: &Path, tools: Tools) -> Result<Evidence, String> {
    let rustc_verbose = command_output(workspace_root, "rustc", ["-Vv"])?;
    let mut target = String::from("unknown");
    for line in rustc_verbose.lines().skip(1) {
        if let Some(host) = line.strip_prefix("host: ") {
            target = host.to_string();
        }
    }
    Ok(Evidence {
        toolchain: Toolchain {
            version: rustc_verbose
                .lines()
                .next()
                .unwrap_or("unknown")
                .to_string(),
            cargo: command_output(workspace_root, "cargo", ["-V"])?,
            target,
        },
        tools,
    })
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("cannot parse {}: {error}", path.display()))
}

fn parse_identity(identity: &str) -> Option<Case> {
    let mut parts = identity.splitn(3, '/');
    let (group, variant, case) = (parts.next()?, parts.next()?, parts.next()?);
    let (size, hits) = case.strip_prefix('n')?.split_once("_hit")?;
    Some((
        group.to_string(),
        variant.to_string(),
        size.parse().ok()?,
        hits.parse().ok()?,
    ))
}

fn collect_results(workspace_root: &Path) -> Result<BTreeMap<Case, Measurement>, String> {
    let mut results: BTreeMap<Case, Measurement> = BTreeMap::new();
    for bench in BENCHES {
        for engine in [Engine::Time, Engine::Instructions] {
            let path = report_path(workspace_root, bench, engine).with_extension("json");
            let report: Report = read_json(&path)?;
            for ReportEntry {
                identity,
                results: engines,
            } in report.entries
            {
                let context =
                    |problem: &str| format!("`{identity}` in {} {problem}", path.display());
                let (engine_name, metric, unit) = match engine {
                    Engine::Time => ("criterion", "time", Some("ns")),
                    Engine::Instructions => ("gungraun.callgrind", "Ir", None),
                };
                let metric = engines
                    .get(engine_name)
                    .and_then(|x| x.metrics.get(metric))
                    .ok_or_else(|| context("has no measurement"))?;
                if unit.is_some() && metric.unit.as_deref() != unit {
                    return Err(context("has an unexpected unit"));
                }
                let value = metric
                    .value
                    .as_f64()
                    .ok_or_else(|| context("isn't a number"))?
                    / LOOKUPS;

                let case =
                    parse_identity(&identity).ok_or_else(|| context("has an unexpected name"))?;
                let result = results.entry(case).or_default();
                let slot = match engine {
                    Engine::Time => &mut result.nanoseconds,
                    Engine::Instructions => &mut result.instructions,
                };
                if slot.replace(value).is_some() {
                    return Err(context("was measured more than once"));
                }
            }
        }
    }
    Ok(results)
}

fn format_u64(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn format_cell((nanoseconds, instructions): (f64, f64), baseline: Option<f64>) -> String {
    let delta = baseline.map_or_else(
        || "baseline".to_string(),
        |baseline| {
            let delta = ((nanoseconds / baseline - 1.0) * 100.0).round();
            // avoids negative zero
            if delta == 0.0 {
                "0%".to_string()
            } else {
                format!("{delta:+.0}%")
            }
        },
    );
    format!("{nanoseconds:.1} ns / {instructions:.0} Ir ({delta})")
}

fn anchor(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

const OVERVIEW: &str = "\
These benchmarks show what a lookup costs in the maps of `frozen-collections`, compared to the standard library's maps. \
Sets use the same algorithms, but aren't measured here.

Every cell shows **time / instructions (difference)**:

- **Time** is the average number of nanoseconds per lookup. Lower is better.
- **Instructions** (`Ir`) is the average number of CPU instructions per lookup, as counted by Callgrind. Unlike times, they \
hardly change between runs, which makes them good at showing whether the code itself got better. They don't include the cost of \
wrongly predicted branches or of waiting for memory, so a map can execute more instructions and still be faster.
- **Difference** compares the **time** to that of the baseline. For example, -25% means that a lookup takes a quarter less time, \
and +100% means that it takes twice as long. The baseline is `HashMap` with the `foldhash` hasher, or `BTreeMap` for ordered maps. \
Maps which ignore case are compared to a `HashMap` with keys from the \
[`uncased`](https://crates.io/crates/uncased) crate, which accept strings of any case. \
Times vary between runs, so differences \
of less than about 10% are noise, and even larger ones can be with 100,000 entries.

`HashMap` without further qualification uses the standard library's default hasher, which is slower but resists attacks with \
colliding keys.

**Found** is the percentage of lookups whose key is in the map. The others look for similar keys which aren't. Every benchmark \
looks up 262,144 keys in random order, which is too many for the CPU to memorize the results, and reads the values it finds. \
Creating the maps isn't included.
";

fn render(artifact: &Artifact) -> Result<String, String> {
    let mut out = String::new();
    let ev = &artifact.evidence;

    writeln!(out, "# Benchmarks\n").unwrap();
    writeln!(
        out,
        "Generated directly from the `metabench` suite by `scripts/perf_report.rs`. Do not edit this file by hand.\n"
    )
    .unwrap();

    writeln!(out, "## Table of Contents\n").unwrap();
    writeln!(out, "- [Overview](#overview)").unwrap();
    writeln!(out, "- [Environment](#environment)").unwrap();
    for section in SECTIONS {
        writeln!(out, "- [{}](#{})", section.title, anchor(section.title)).unwrap();
        for suite in section.suites {
            writeln!(out, "  - [{}](#{})", suite.title, anchor(suite.title)).unwrap();
        }
    }
    writeln!(out).unwrap();

    writeln!(out, "## Overview\n\n{OVERVIEW}").unwrap();

    writeln!(out, "## Environment\n").unwrap();
    writeln!(
        out,
        "- **Rust toolchain:** `{}` (`{}`); target `{}`",
        ev.toolchain.version, ev.toolchain.cargo, ev.toolchain.target
    )
    .unwrap();
    writeln!(
        out,
        "- **Measurement tools:** Criterion, `{}`, `{}`\n",
        ev.tools.valgrind, ev.tools.gungraun_runner
    )
    .unwrap();

    for section in SECTIONS {
        writeln!(out, "## {}\n\n{}\n", section.title, section.description).unwrap();
        for suite in section.suites {
            render_suite(&mut out, suite, &artifact.results)?;
        }
    }

    // there is a single newline at the end
    out.truncate(out.trim_end().len());
    out.push('\n');
    Ok(out)
}

fn render_suite(
    out: &mut String,
    suite: &Suite,
    results: &BTreeMap<Case, Measurement>,
) -> Result<(), String> {
    writeln!(out, "### {}\n", suite.title).unwrap();
    if !suite.description.is_empty() {
        writeln!(out, "{}\n", suite.description).unwrap();
    }

    write!(out, "| Entries | Found").unwrap();
    for variant in suite.variants {
        write!(out, " | `{variant}`").unwrap();
    }
    writeln!(
        out,
        " |\n|---:|---:|{}",
        "---:|".repeat(suite.variants.len())
    )
    .unwrap();

    for &size in suite.sizes {
        for &hits in suite.hits {
            let find = |variant: &str| {
                let case = (suite.group.to_string(), variant.to_string(), size, hits);
                results
                    .get(&case)
                    .and_then(|x| Some((x.nanoseconds?, x.instructions?)))
                    .ok_or_else(|| {
                        format!(
                            "missing measurement for `{}/{variant}/n{size}_hit{hits}`",
                            suite.group
                        )
                    })
            };
            let baseline = find(suite.baseline)?.0;

            write!(out, "| {} | {hits}%", format_u64(size as u64)).unwrap();
            for &variant in suite.variants {
                let baseline = (variant != suite.baseline).then_some(baseline);
                write!(out, " | {}", format_cell(find(variant)?, baseline)).unwrap();
            }
            writeln!(out, " |").unwrap();
        }
    }
    writeln!(out).unwrap();
    Ok(())
}
