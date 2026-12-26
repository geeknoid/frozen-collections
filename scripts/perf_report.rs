#!/usr/bin/env -S cargo +nightly -Zscript
---
[package]
edition = "2024"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
---
//! Measure Callgrind instruction counts via `metabench` and rebuild `BENCHMARKS.md`.
//!
//! Every number in the report comes directly from a `metabench` JSON report
//! produced by running the four benchmark targets under Gungraun (Callgrind).
//! Missing measurements are hard errors so a renamed or removed benchmark
//! cannot silently leave a stale row.
//!
//! # Requirements
//!
//! - `valgrind` on `PATH`
//! - `gungraun-runner` on `PATH` matching the `gungraun` version in `Cargo.lock`
//!   (currently `0.20.0`, e.g. `cargo install --locked gungraun-runner --version 0.20.0`)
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

/// Benchmark targets to measure under Callgrind.
const BENCHES: &[&str] = &["scalar_keys", "string_keys", "hashed_keys", "ordered_keys"];

/// Collection sizes measured in every suite (probe count is `2 * size` at 50% hit rate).
const SIZES: &[usize] = &[3, 16, 256, 1000];

struct Suite {
    group: &'static str,
    description: &'static str,
    baseline: &'static str,
    variants: &'static [&'static str],
}

const SUITES: &[Suite] = &[
    Suite {
        group: "dense_scalar",
        description: "Scalar sets whose keys form a contiguous integer range.",
        baseline: "HashSet(classic)",
        variants: &[
            "HashSet(classic)",
            "HashSet(foldhash)",
            "FzScalarSet",
            "fz_scalar_set",
        ],
    },
    Suite {
        group: "sparse_scalar",
        description: "Scalar sets whose keys form a non-contiguous integer range.",
        baseline: "HashSet(classic)",
        variants: &[
            "HashSet(classic)",
            "HashSet(foldhash)",
            "FzScalarSet",
            "fz_scalar_set",
        ],
    },
    Suite {
        group: "random_scalar",
        description: "Scalar sets whose keys are randomly distributed across `i32`.",
        baseline: "HashSet(classic)",
        variants: &[
            "HashSet(classic)",
            "HashSet(foldhash)",
            "FzScalarSet",
            "fz_scalar_set",
        ],
    },
    Suite {
        group: "random_string",
        description: "String sets whose keys are random lowercase ASCII strings.",
        baseline: "HashSet(classic)",
        variants: &[
            "HashSet(classic)",
            "HashSet(foldhash)",
            "FzStringSet",
            "fz_string_set",
        ],
    },
    Suite {
        group: "prefixed_string",
        description: "String sets whose keys share a common `Color-` prefix.",
        baseline: "HashSet(classic)",
        variants: &[
            "HashSet(classic)",
            "HashSet(foldhash)",
            "FzStringSet",
            "fz_string_set",
        ],
    },
    Suite {
        group: "hashed",
        description: "Sets of composite `Record { name: String, age: i32 }` keys.",
        baseline: "HashSet(classic)",
        variants: &[
            "HashSet(classic)",
            "HashSet(foldhash)",
            "FzHashSet",
            "fz_hash_set",
        ],
    },
    Suite {
        group: "ordered",
        description: "Ordered sets of composite `Record { name: String, age: i32 }` keys.",
        baseline: "BTreeSet",
        variants: &["BTreeSet", "FzOrderedSet", "fz_ordered_set"],
    },
];

#[derive(Clone)]
struct Evidence {
    command: String,
    host: Host,
    toolchain: Toolchain,
    tools: Tools,
    source: Source,
}

#[derive(Clone)]
struct Host {
    hostname: String,
    platform: String,
    machine: String,
    cpu_model: String,
    logical_cpus: Option<usize>,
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

#[derive(Clone)]
struct Source {
    revision: String,
    tree_clean: bool,
}

struct Artifact {
    evidence: Evidence,
    /// Map of `(group, variant, size)` -> total Callgrind `Ir` for `2 * size` probes.
    instructions: BTreeMap<(String, String, usize), u64>,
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
        "wrote {} from {} instruction measurements",
        destination.display(),
        artifact.instructions.len(),
    ))
}

fn usage() -> String {
    "usage: scripts/perf_report.rs [--output PATH] [--allow-dirty]\n\
     \n\
     \x20 (no flags)     measure every suite from a clean tree, then write BENCHMARKS.md\n\
     \x20 --output PATH  write the report to a different path\n\
     \x20 --allow-dirty  measure uncommitted changes; the report notes that the tree was dirty"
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
        return Err(
            "refusing to publish a benchmark report from a dirty tree; \
             commit every change first, or pass --allow-dirty"
                .to_string(),
        );
    }
    let tree_clean = dirty.is_empty();
    let tools = check_prerequisites(workspace_root)?;

    println!("measuring Callgrind instruction counts across all 4 benchmark targets...");
    clear_previous_results(workspace_root)?;

    for bench in BENCHES {
        run_bench(workspace_root, bench)?;
    }

    let evidence = collect_evidence(workspace_root, "scripts/perf_report.rs", tools, tree_clean)?;
    let instructions = collect_instructions(workspace_root)?;

    Ok(Artifact {
        evidence,
        instructions,
    })
}

fn run_bench(workspace_root: &Path, bench: &str) -> Result<(), String> {
    let output = workspace_root.join(REPORTS).join(bench);
    let status = repository_toolchain(Command::new("cargo").current_dir(workspace_root))
        .env("CARGO_TARGET_DIR", workspace_root.join("target"))
        .args([
            "bench",
            "-p",
            "benchmarks",
            "--bench",
            bench,
            "--",
            "--gungraun",
            "--no-baseline",
            "--output",
        ])
        .arg(&output)
        .status()
        .map_err(|error| format!("cannot run cargo bench for `{bench}`: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo bench `{bench}` failed with {status}"))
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

fn collect_evidence(
    workspace_root: &Path,
    command: &str,
    tools: Tools,
    tree_clean: bool,
) -> Result<Evidence, String> {
    let rustc_verbose = command_output(workspace_root, "rustc", ["-Vv"])?;
    let mut target = String::from("unknown");
    for line in rustc_verbose.lines().skip(1) {
        if let Some(host) = line.strip_prefix("host: ") {
            target = host.to_string();
        }
    }
    Ok(Evidence {
        command: command.to_string(),
        host: Host {
            hostname: command_output(workspace_root, "uname", ["-n"])?,
            platform: command_output(workspace_root, "uname", ["-sr"])?,
            machine: command_output(workspace_root, "uname", ["-m"])?,
            cpu_model: cpu_model(),
            logical_cpus: std::thread::available_parallelism().ok().map(usize::from),
        },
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
        source: Source {
            revision: command_output(workspace_root, "git", ["rev-parse", "HEAD"])?,
            tree_clean,
        },
    })
}

fn cpu_model() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.to_ascii_lowercase().starts_with("model name"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, model)| model.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|error| format!("cannot parse {}: {error}", path.display()))
}

fn parse_identity(identity: &str) -> Result<(String, String, usize), String> {
    let mut parts = identity.splitn(3, '/');
    let (Some(group), Some(variant), Some(case)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(format!("unexpected benchmark identity `{identity}`"));
    };
    let size_str = case
        .strip_prefix('s')
        .ok_or_else(|| format!("unexpected case name `{case}` in `{identity}`"))?;
    let size: usize = size_str
        .parse()
        .map_err(|error| format!("invalid size `{size_str}` in `{identity}`: {error}"))?;
    Ok((group.to_string(), variant.to_string(), size))
}

fn collect_instructions(
    workspace_root: &Path,
) -> Result<BTreeMap<(String, String, usize), u64>, String> {
    let mut counts = BTreeMap::new();
    for bench in BENCHES {
        let path = workspace_root.join(REPORTS).join(format!("{bench}.json"));
        let report: Report = read_json(&path)?;
        for entry in report.entries {
            let callgrind = entry
                .results
                .get("gungraun.callgrind")
                .ok_or_else(|| {
                    format!(
                        "`{}` in {} has no `gungraun.callgrind` measurement",
                        entry.identity,
                        path.display()
                    )
                })?;
            let ir = callgrind
                .metrics
                .get("Ir")
                .and_then(|metric| metric.value.as_u64())
                .ok_or_else(|| {
                    format!("`{}` in {} has no `Ir` count", entry.identity, path.display())
                })?;
            let key = parse_identity(&entry.identity)?;
            if counts.insert(key, ir).is_some() {
                return Err(format!("duplicate instruction measurement `{}`", entry.identity));
            }
        }
    }
    Ok(counts)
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

fn format_cell(total_ir: u64, baseline_ir: u64, probes: u64, is_baseline: bool) -> String {
    let per_lookup = total_ir as f64 / probes as f64;
    if is_baseline {
        format!("{per_lookup:.1} Ir (1.00x)")
    } else if total_ir == 0 {
        format!("{per_lookup:.1} Ir")
    } else {
        let ratio = baseline_ir as f64 / total_ir as f64;
        if ratio >= 1.0 {
            format!("{per_lookup:.1} Ir ({ratio:.2}x fewer)")
        } else {
            let slower = total_ir as f64 / baseline_ir as f64;
            format!("{per_lookup:.1} Ir ({slower:.2}x more)")
        }
    }
}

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
    writeln!(out, "- [Benchmark Results](#benchmark-results)").unwrap();
    for suite in SUITES {
        writeln!(out, "  - [{}](#{})", suite.group, suite.group).unwrap();
    }
    writeln!(out).unwrap();

    writeln!(out, "## Overview\n").unwrap();
    writeln!(
        out,
        "These benchmarks compare the lookup cost of `frozen-collections` against the canonical Rust standard library collections (`std::collections::HashSet` with its default SipHash hasher, `HashSet` with `foldhash`, and `std::collections::BTreeSet`).\n"
    )
    .unwrap();
    writeln!(
        out,
        "Numbers are **Callgrind instruction counts (`Ir`) per lookup** (total instructions divided by the `2 * N` probes in each case; lower is better), alongside the ratio relative to the canonical standard collection in the first column. Instruction counts are deterministic for a given build and isolate algorithmic and dispatch overhead cleanly, though hash-based collections use randomized seeds across builds (so collision layouts can vary slightly) and Callgrind does not model cache misses, branch misprediction, or memory bandwidth.\n"
    )
    .unwrap();
    writeln!(
        out,
        "Every case probes `N` present keys and `N` absent keys (50% hit rate). Collection construction and probe setup run outside the measured region.\n"
    )
    .unwrap();

    writeln!(out, "## Environment\n").unwrap();
    writeln!(out, "- **Command:** `{}`", ev.command).unwrap();
    writeln!(
        out,
        "- **Host:** `{}` ({}, {} logical CPUs, `{}`, `{}`)",
        ev.host.hostname,
        ev.host.cpu_model,
        ev.host
            .logical_cpus
            .map_or_else(|| "unknown".to_string(), |n| n.to_string()),
        ev.host.platform,
        ev.host.machine
    )
    .unwrap();
    writeln!(
        out,
        "- **Rust toolchain:** `{}` (`{}`); target `{}`",
        ev.toolchain.version, ev.toolchain.cargo, ev.toolchain.target
    )
    .unwrap();
    writeln!(
        out,
        "- **Measurement tools:** `{}`, `{}`",
        ev.tools.valgrind, ev.tools.gungraun_runner
    )
    .unwrap();
    let cleanliness = if ev.source.tree_clean {
        "clean working tree"
    } else {
        "uncommitted changes present"
    };
    writeln!(
        out,
        "- **Source:** revision `{}` ({cleanliness})\n",
        ev.source.revision
    )
    .unwrap();

    writeln!(out, "## Benchmark Results\n").unwrap();

    for suite in SUITES {
        writeln!(out, "### {}\n", suite.group).unwrap();
        writeln!(out, "{}\n", suite.description).unwrap();

        // Header
        write!(out, "| Size | Probes").unwrap();
        for variant in suite.variants {
            write!(out, " | `{variant}`").unwrap();
        }
        writeln!(out, " |").unwrap();

        write!(out, "|---:|---:").unwrap();
        for _ in suite.variants {
            write!(out, "|---:").unwrap();
        }
        writeln!(out, "|").unwrap();

        for &size in SIZES {
            let probes = (size as u64) * 2;
            let baseline_key = (suite.group.to_string(), suite.baseline.to_string(), size);
            let baseline_ir = *artifact.instructions.get(&baseline_key).ok_or_else(|| {
                format!(
                    "missing baseline instruction count for `{}/{}/s{size}`",
                    suite.group, suite.baseline
                )
            })?;

            write!(out, "| `{size}` | {}", format_u64(probes)).unwrap();
            for &variant in suite.variants {
                let key = (suite.group.to_string(), variant.to_string(), size);
                let total_ir = *artifact.instructions.get(&key).ok_or_else(|| {
                    format!(
                        "missing instruction count for `{}/{variant}/s{size}`",
                        suite.group
                    )
                })?;
                let cell = format_cell(total_ir, baseline_ir, probes, variant == suite.baseline);
                write!(out, " | {cell}").unwrap();
            }
            writeln!(out, " |").unwrap();
        }
        writeln!(out).unwrap();
    }

    Ok(out)
}
