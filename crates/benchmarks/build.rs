//! Generates the lookup benchmarks which `scripts/perf_report.rs` turns into `BENCHMARKS.md`.

#![expect(clippy::unwrap_used, reason = "panicking on failure is standard in build scripts")]

use core::fmt::Write;
use std::path::Path;
use std::{env, fs};

/// The standard hash map's table is about half full with 1,000 entries, and nearly full with 1,750.
const SIZES: [usize; 6] = [10, 100, 1_000, 1_750, 10_000, 100_000];

/// Percentages of lookups which find their key.
const HITS: [usize; 3] = [100, 50, 0];

const HTTP_METHODS: &[&str] = &["GET", "HEAD", "POST", "PUT", "DELETE", "CONNECT", "OPTIONS", "TRACE", "PATCH"];

const OTHER_METHODS: &[&str] = &[
    "COPY",
    "LOCK",
    "MKCOL",
    "MOVE",
    "PROPFIND",
    "PROPPATCH",
    "SEARCH",
    "UNLOCK",
    "PURGE",
];

const HTTP_HEADERS: &[&str] = &[
    "accept",
    "accept-charset",
    "accept-encoding",
    "accept-language",
    "accept-ranges",
    "access-control-allow-credentials",
    "access-control-allow-headers",
    "access-control-allow-methods",
    "access-control-allow-origin",
    "access-control-expose-headers",
    "access-control-max-age",
    "access-control-request-headers",
    "access-control-request-method",
    "age",
    "allow",
    "authorization",
    "cache-control",
    "connection",
    "content-disposition",
    "content-encoding",
    "content-language",
    "content-length",
    "content-location",
    "content-range",
    "content-security-policy",
    "content-type",
    "cookie",
    "date",
    "etag",
    "expect",
    "expires",
    "forwarded",
    "from",
    "host",
    "if-match",
    "if-modified-since",
    "if-none-match",
    "if-range",
    "if-unmodified-since",
    "last-modified",
    "link",
    "location",
    "max-forwards",
    "origin",
    "pragma",
    "proxy-authenticate",
    "proxy-authorization",
    "range",
    "referer",
    "retry-after",
    "server",
    "set-cookie",
    "strict-transport-security",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "user-agent",
    "vary",
    "via",
    "www-authenticate",
];

const OTHER_HEADERS: &[&str] = &[
    "alt-svc",
    "cdn-cache-control",
    "clear-site-data",
    "content-md5",
    "cross-origin-opener-policy",
    "cross-origin-resource-policy",
    "dnt",
    "downlink",
    "early-data",
    "expect-ct",
    "keep-alive",
    "nel",
    "permissions-policy",
    "priority",
    "referrer-policy",
    "save-data",
    "sec-fetch-dest",
    "sec-fetch-mode",
    "sec-fetch-site",
    "server-timing",
    "traceparent",
    "tracestate",
    "x-content-type-options",
    "x-correlation-id",
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-proto",
    "x-frame-options",
    "x-real-ip",
    "x-request-id",
];

const RUST_KEYWORDS: &[&str] = &[
    "Self", "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate", "do", "dyn", "else", "enum",
    "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override",
    "priv", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof", "unsafe", "unsized",
    "use", "virtual", "where", "while", "yield",
];

const IDENTIFIERS: &[&str] = &[
    "a", "args", "buf", "build", "cache", "config", "count", "data", "entries", "error", "file", "find", "from", "i", "id", "index",
    "input", "into", "items", "iter", "key", "keys", "len", "line", "map", "message", "name", "new", "next", "node", "offset", "output",
    "parse", "path", "push", "request", "result", "s", "size", "start", "state", "status", "string", "text", "total", "unwrap", "user",
    "value", "vec", "write",
];

/// The ISO 3166-1 alpha-2 codes.
const COUNTRY_CODES: &str = "AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW \
    BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF \
    GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ \
    LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU \
    NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD \
    TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW";

const STATUS_CODES: &[i32] = &[
    100, 101, 102, 103, 200, 201, 202, 203, 204, 205, 206, 207, 208, 226, 300, 301, 302, 303, 304, 305, 307, 308, 400, 401, 402, 403, 404,
    405, 406, 407, 408, 409, 410, 411, 412, 413, 414, 415, 416, 417, 421, 422, 423, 424, 425, 426, 428, 429, 431, 451, 500, 501, 502, 503,
    504, 505, 506, 507, 508, 510, 511,
];

/// One column of a table.
struct Column {
    group: String,
    label: &'static str,

    /// Rust code which defines `fn setup_<id>(size: usize, hit_percent: usize)`.
    setup: String,

    /// The type which that function returns.
    state: String,

    /// Generic parameters needed by that type.
    generics: &'static str,

    /// Rust code which performs the lookups, given `state`.
    run: String,

    sizes: Vec<usize>,
    hits: &'static [usize],
}

/// Writes a benchmark for every column, which Criterion and Callgrind run in the same way.
fn emit(file: &str, columns: &[Column]) {
    let mut out = String::new();
    let mut ids = Vec::new();
    let mut registrations = String::new();

    for (i, column) in columns.iter().enumerate() {
        let Column {
            group,
            label,
            setup,
            state,
            generics,
            run,
            sizes,
            hits,
        } = column;
        let id = format!("{group}_{i}");
        let name = id.to_uppercase();
        writeln!(out, "{}", setup.replace("SETUP", &format!("setup_{id}"))).unwrap();
        writeln!(out, "#[metabench::benchmark({name}, \"{group}\", \"{label}\")]").unwrap();
        for size in sizes {
            for hit in *hits {
                writeln!(out, "#[bench::n{size}_hit{hit}(args = ({size}, {hit}), setup = setup_{id})]").unwrap();
            }
        }
        writeln!(out, "fn {id}{generics}(state: {state}) -> {state} {{\n    {run};\n    state\n}}\n").unwrap();
        writeln!(
            registrations,
            "    let mut group = configure(c, \"{group}\");
    for size in {sizes:?} {{
        for hits in {hits:?} {{
            let _ = group.bench_function(BenchmarkId::new(\"{label}\", format!(\"n{{size}}_hit{{hits}}\")), |b| {{
                let state = setup_{id}(size, hits);
                b.iter(|| {run});
            }});
        }}
    }}
    group.finish();"
        )
        .unwrap();
        ids.push(name);
    }

    writeln!(out, "fn criterion_benchmarks(c: &mut Criterion) {{\n{registrations}}}\n").unwrap();
    writeln!(
        out,
        "metabench::main!(criterion = criterion_benchmarks, benchmarks = [{}]);",
        ids.join(", ")
    )
    .unwrap();

    fs::write(Path::new(&env::var_os("OUT_DIR").unwrap()).join(file), out).unwrap();
}

/// A kind of keys, along with the maps which support them.
struct Keys {
    /// The type of the keys that are looked up.
    ty: &'static str,

    /// Rust code which looks up `k` in `m`.
    get: &'static str,

    /// Name, type, and construction of every map, given `entries`. The first one is left out of the table for dependent lookups.
    maps: &'static [(&'static str, &'static str, &'static str)],
}

const INTEGERS: Keys = Keys {
    ty: "i32",
    get: "|m, k| m.get(k)",
    maps: &[
        ("HashMap", "HashMap<i32, u64, RandomState>", "entries.into_iter().collect()"),
        ("HashMap + foldhash", "HashMap<i32, u64, FixedState>", "fold_map(entries)"),
        ("FzScalarMap", "FzScalarMap<i32, u64>", "FzScalarMap::new(entries)"),
    ],
};

const STRINGS: Keys = Keys {
    ty: "String",
    get: "|m, k| m.get(k.as_str())",
    maps: &[
        ("HashMap", "HashMap<Box<str>, u64, RandomState>", "boxed(entries).collect()"),
        (
            "HashMap + foldhash",
            "HashMap<Box<str>, u64, FixedState>",
            "fold_map(boxed(entries))",
        ),
        (
            "FzStringMap",
            "FzStringMap<Box<str>, u64, FixedState>",
            "FzStringMap::with_hasher(entries, HASHER)",
        ),
    ],
};

/// The keys are written like `Content-Type`, and looked up in lowercase, uppercase, or as they are.
const CASE_INSENSITIVE: Keys = Keys {
    ty: "String",
    get: "CASE_INSENSITIVE_GET",
    maps: &[
        (
            "HashMap<Uncased>",
            "HashMap<Uncased<'static>, u64, RandomState>",
            "uncased(entries).into_iter().collect()",
        ),
        (
            "HashMap<Uncased> + foldhash",
            "HashMap<Uncased<'static>, u64, FixedState>",
            "fold_map(uncased(entries))",
        ),
        (
            "FzCaseInsensitiveAsciiStringMap",
            "FzCaseInsensitiveAsciiStringMap<Box<str>, u64, FixedState>",
            "FzCaseInsensitiveAsciiStringMap::with_hasher(entries, HASHER)",
        ),
    ],
};

/// Returns Rust code which looks up `k` in a map with the given label.
fn getter<'a>(get: &'a str, label: &str) -> &'a str {
    match (get, label.contains("Uncased")) {
        ("CASE_INSENSITIVE_GET", true) => "|m, k| m.get(UncasedStr::new(k))",
        ("CASE_INSENSITIVE_GET", false) => "|m, k| m.get(k.as_str())",
        _ => get,
    }
}

/// Returns Rust code which makes the probes.
fn probes(get: &str, code: String) -> String {
    if get == "CASE_INSENSITIVE_GET" {
        format!("mix_case({code})")
    } else {
        code
    }
}

const RECORDS: Keys = Keys {
    ty: "Record",
    get: "|m, k| m.get(k)",
    maps: &[
        ("HashMap", "HashMap<Record, u64, RandomState>", "entries.into_iter().collect()"),
        ("HashMap + foldhash", "HashMap<Record, u64, FixedState>", "fold_map(entries)"),
        (
            "FzHashMap",
            "FzHashMap<Record, u64, FixedState>",
            "FzHashMap::with_hasher(entries, HASHER)",
        ),
    ],
};

const ORDERED_RECORDS: Keys = Keys {
    ty: "Record",
    get: "|m, k| m.get(k)",
    maps: &[
        ("BTreeMap", "BTreeMap<Record, u64>", "entries.into_iter().collect()"),
        ("FzOrderedMap", "FzOrderedMap<Record, u64>", "FzOrderedMap::new(entries)"),
    ],
};

fn runtime_columns() -> Vec<Column> {
    let mut columns = Vec::new();

    // the second name is that of a function which makes the keys
    for (group, make, keys) in [
        ("consecutive_integers", "consecutive_integers", INTEGERS),
        ("even_integers", "even_integers", INTEGERS),
        ("random_integers", "random_integers", INTEGERS),
        ("words", "words", STRINGS),
        ("identifiers", "identifiers", STRINGS),
        ("records", "records", RECORDS),
        ("ordered_records", "records", ORDERED_RECORDS),
    ] {
        let Keys { ty, get, maps } = keys;
        for (label, map, build) in maps {
            columns.push(Column {
                group: group.to_string(),
                label,
                setup: format!(
                    "fn SETUP(size: usize, hit_percent: usize) -> ({map}, Vec<{ty}>) {{
    let (present, missing) = {make}(size);
    let probes = make_probes(&present, &missing, hit_percent);
    let entries: Vec<_> = present.into_iter().zip(0..).collect();
    ({build}, probes)
}}
"
                ),
                state: format!("({map}, Vec<{ty}>)"),
                generics: "",
                run: format!("look_up(&state.0, &state.1, {get})"),
                sizes: SIZES.to_vec(),
                hits: &HITS,
            });
        }
    }

    for (group, make, keys) in [
        ("dependent_integers", "random_integers", INTEGERS),
        ("dependent_words", "words", STRINGS),
        ("dependent_records", "records", RECORDS),
    ] {
        let Keys { ty, get, maps } = keys;
        for (label, map, build) in &maps[1..] {
            columns.push(Column {
                group: group.to_string(),
                label,
                setup: format!(
                    "fn SETUP(size: usize, _: usize) -> ({map}, (Vec<{ty}>, Vec<u64>)) {{
    let (keys, _) = {make}(size);
    let entries: Vec<_> = keys.iter().cloned().zip(0..).collect();
    ({build}, (keys, make_steps(size)))
}}
"
                ),
                state: format!("({map}, (Vec<{ty}>, Vec<u64>))"),
                generics: "",
                run: format!("follow(&state.0, &state.1, {get})"),
                sizes: SIZES.to_vec(),
                hits: &HITS[..1],
            });
        }
    }

    columns
}

/// Keys which are known at compile time, as Rust code.
struct Literals {
    group: &'static str,
    keys: Keys,

    /// The type of the keys in the maps.
    stored: &'static str,

    /// The type of the keys as the generated map's `get` accepts them.
    query: &'static str,

    present: Vec<String>,
    missing: Vec<String>,

    /// The macro which creates the frozen map.
    name: &'static str,
}

fn macro_columns() -> Vec<Column> {
    let quoted = |keys: &[&str]| keys.iter().map(|key| format!("{key:?}")).collect::<Vec<_>>();
    let strings = |group, present: &[&str], missing: &[&str]| Literals {
        group,
        keys: STRINGS,
        stored: "&'static str",
        query: "str",
        present: quoted(present),
        missing: quoted(missing),
        name: "fz_string_map",
    };
    let titlecase = |keys: &[&str]| {
        let titlecase = |word: &str| {
            let (first, others) = word.split_at(1);
            first.to_uppercase() + others
        };
        keys.iter()
            .map(|key| format!("{:?}", key.split('-').map(titlecase).collect::<Vec<_>>().join("-")))
            .collect()
    };
    let records = |group, keys, name| Literals {
        group,
        keys,
        stored: "Record",
        query: "Record",
        present: ["alice\", 31", "bob\", 45", "charlotte\", 27"]
            .map(|x| format!("record(\"{x})"))
            .to_vec(),
        missing: ["dave\", 31", "eve\", 45", "alice\", 32"]
            .map(|x| format!("record(\"{x})"))
            .to_vec(),
        name,
    };

    let countries: Vec<_> = COUNTRY_CODES.split_whitespace().collect();
    let other_codes: Vec<_> = (b'A'..=b'Z')
        .flat_map(|a| (b'A'..=b'Z').map(move |b| format!("{}{}", char::from(a), char::from(b))))
        .filter(|code| !countries.contains(&code.as_str()))
        .collect();
    let other_codes: Vec<_> = other_codes.iter().map(String::as_str).collect();

    let tables = [
        strings("http_methods", HTTP_METHODS, OTHER_METHODS),
        strings("rust_keywords", RUST_KEYWORDS, IDENTIFIERS),
        strings("http_headers", HTTP_HEADERS, OTHER_HEADERS),
        Literals {
            keys: CASE_INSENSITIVE,
            present: titlecase(HTTP_HEADERS),
            missing: titlecase(OTHER_HEADERS),
            name: "fz_case_insensitive_ascii_string_map",
            ..strings("case_insensitive_http_headers", &[], &[])
        },
        strings("country_codes", &countries, &other_codes),
        Literals {
            group: "http_status_codes",
            keys: INTEGERS,
            stored: "i32",
            query: "i32",
            present: STATUS_CODES.iter().map(ToString::to_string).collect(),
            missing: (100..600).filter(|x| !STATUS_CODES.contains(x)).map(|x| x.to_string()).collect(),
            name: "fz_scalar_map",
        },
        records("three_records", RECORDS, "fz_hash_map"),
        records("three_ordered_records", ORDERED_RECORDS, "fz_ordered_map"),
    ];

    let mut columns = Vec::new();
    for table in tables {
        let Literals {
            group,
            keys: Keys { ty, get, maps },
            stored,
            query,
            present,
            missing,
            name,
        } = table;

        // the probes own their keys
        let owned = |keys: &[String]| {
            let suffix = if ty == "String" { ".to_string()" } else { "" };
            keys.iter().map(|key| format!("{key}{suffix}")).collect::<Vec<_>>().join(", ")
        };
        let probes = probes(
            get,
            format!("make_probes(&[{}], &[{}], hit_percent)", owned(&present), owned(&missing)),
        );
        let entries = |separator, end| {
            let entries = present.iter().zip(0..).map(|(key, value)| format!("{key}{separator} {value}{end}"));
            entries.collect::<Vec<_>>()
        };
        let pairs = entries(",", "_u64)").join(", (");
        let sizes = vec![present.len()];

        for (label, map, build) in maps {
            let get = getter(get, label);
            let map = if label.starts_with("Fz") {
                (*map).to_string()
            } else {
                map.replace("Box<str>", stored)
            };
            let build = build
                .replace("boxed(entries)", "entries.into_iter()")
                .replace("fold_map(entries.into_iter())", "fold_map(entries)");
            let build = if label.starts_with("Fz") {
                build.replace("entries", "Vec::from(entries)")
            } else {
                build
            };
            columns.push(Column {
                group: group.to_string(),
                label,
                setup: format!(
                    "fn SETUP(_: usize, hit_percent: usize) -> ({map}, Vec<{ty}>) {{
    let entries = [({pairs}];
    ({build}, {probes})
}}
"
                ),
                state: format!("({map}, Vec<{ty}>)"),
                generics: "",
                run: format!("look_up(&state.0, &state.1, {get})"),
                sizes: sizes.clone(),
                hits: &HITS,
            });
        }

        let label = match name {
            "fz_string_map" => "fz_string_map!",
            "fz_case_insensitive_ascii_string_map" => "fz_case_insensitive_ascii_string_map!",
            "fz_scalar_map" => "fz_scalar_map!",
            "fz_hash_map" => "fz_hash_map!",
            _ => "fz_ordered_map!",
        };
        let get = getter(get, label);
        columns.push(Column {
            group: group.to_string(),
            label,
            setup: format!(
                "fn SETUP(_: usize, hit_percent: usize) -> (impl MapQuery<{query}, u64>, Vec<{ty}>) {{
    let map = {name}!({{ {} }});
    (map, {probes})
}}
",
                entries(":", "_u64").join(", ")
            ),
            state: format!("(M, Vec<{ty}>)"),
            generics: match query {
                "str" => "<M: MapQuery<str, u64>>",
                "i32" => "<M: MapQuery<i32, u64>>",
                _ => "<M: MapQuery<Record, u64>>",
            },
            run: format!("look_up(&state.0, &state.1, {get})"),
            sizes,
            hits: &HITS,
        });
    }

    columns
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    emit("runtime_lookups.rs", &runtime_columns());
    emit("macro_lookups.rs", &macro_columns());
}
