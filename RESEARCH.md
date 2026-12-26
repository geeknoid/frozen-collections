# Research

Open performance research and optimization ideas for `frozen-collections`. Every entry below is a technique not currently implemented in the repository.

## Contents

- [Hash Maps & Sets](#hash-maps--sets)
- [String Maps & Sets](#string-maps--sets)
- [Ordered Maps & Sets](#ordered-maps--sets)
- [Cross-Cutting Memory Layout & Execution](#cross-cutting-memory-layout--execution)

---

## Hash Maps & Sets

### 1. Fingerprint / `h2`-Tag Miss Rejection
- **Targets:** `HashTable`, `InlineHashTable`, `InlineHashTableNoCollisions` (`FzHashMap`, `FzStringMap`, `fz_*_map!`)
- **Idea:** On a lookup miss that lands on an occupied slot (up to ~50% of misses), we currently load `entries[idx]` and run `eq(entry)` (often chasing a string pointer to another cache line). Packing a 7–8 bit secondary hash fingerprint (`h2`) into the slot metadata (or a parallel byte array) rejects ~99.2%–99.6% of non-matching keys before touching `entries`.
- **Trade-offs:** Adds 1 byte of metadata per slot (or steals high bits of `HashTableSlot` indices) and ~2 instructions on hits; biggest win on miss-heavy workloads and string/composite keys.
- **References:**
  - Abseil SwissTable `h2` control bytes: https://abseil.io/about/design/swisstables
  - Meta F14 1-byte tags: https://engineering.fb.com/2019/04/25/developer-tools/f14/

### 2. Cache-Line-Aligned Bucketized Static Cuckoo Hashing
- **Targets:** Large `FzHashMap`, `FzStringMap`, `FzHashSet` (10k+ entries)
- **Idea:** Pack 4–8 `(fingerprint, index)` or `(K, V)` entries into 64-byte cache-line-aligned buckets and run static 2-choice cuckoo placement at build time. Lookups inspect at most 2 cache lines (bounded worst-case probes, zero collision chains) while achieving ~90–95% load factor (dramatically higher density than power-of-two single-choice tables).
- **Trade-offs:** Higher construction time (cuckoo kick-out / BFS placement); best suited to large runtime maps or compile-time tables where L2/L3 cache footprint dominates.
- **References:**
  - Rasmus Pagh & Flemming Friche Rodler, *"Cuckoo Hashing"* (Journal of Algorithms, 2004)
  - Bin Fan, Dave G. Andersen, Michael Kaminsky, Michael D. Mitzenmacher, *"Cuckoo Filter: Practically Better Than Bloom"* (CoNEXT 2014): https://arxiv.org/abs/1407.1859

### 3. High-Throughput Static MPHF (`PtrHash` / `PTHash`) for Very Large Tables
- **Targets:** Large `FzHashMap` / `FzStringMap` (100k–10M+ entries)
- **Idea:** Traditional MPHFs optimize space at the expense of multi-level bitvector indirection, but `PtrHash` optimizes for raw RAM lookup throughput using uncompressed 8-bit pilots and minimal-indirection remapping (~12–15 ns/lookup single, ~8 ns/lookup streamed, ~2.4–3.0 bits/key). For very large frozen maps where a `HashTable` spills L3 cache, a `PtrHash`-style pilot table stays cache-resident and avoids collision chains altogether.
- **Trade-offs:** Still requires a key equality check on `entries[idx]` for arbitrary queries (since MPHFs map unknown keys to arbitrary valid indices); only pays off at large `N` where `slots` exceeds L2/L3 cache.
- **References:**
  - Ragnar Groot Koerkamp, *"PtrHash: Minimal Perfect Hashing at RAM Throughput"* (2025): https://arxiv.org/abs/2502.15539 / https://github.com/RagnarGrootKoerkamp/ptrhash
  - Giulio Ermanno Pibiri & Roberto Trani, *"PTHash: Revisiting FCH Minimal Perfect Hashing for Fairly Large Sets"* (WSDM 2021): https://github.com/jermp/pthash

---

## String Maps & Sets

### 4. Compile-Time Decision-Tree / Trie-of-Switches Codegen
- **Targets:** `fz_string_map!`, `fz_string_set!` (small-to-medium compile-time string sets, ~5–128 keys)
- **Idea:** Instead of emitting a hash table + hasher, emit a specialized Rust `match` tree: switch on `key.len()`, then switch on the first/last/discriminating byte (or 4/8-byte prefix word) until a single candidate remains, then verify `key == CANDIDATE`. Compilers (`rustc`, `clang`, `oxc`, GNU `gperf`) use this to achieve zero data-table memory, zero hashing, and LLVM jump-table / binary-decision-tree lowering.
- **Trade-offs:** Increases code size (I-cache pressure) for large key sets; best bounded to small/medium compile-time collections and benchmarked against `InlineHashTableNoCollisions` for both `Ir` and I-cache misses.
- **References:**
  - GNU `gperf`: https://www.gnu.org/software/gperf/
  - Serge Guelton's C++ `frozen` library (`frozen::unordered_map`, `frozen::string`): https://github.com/serge-sans-paille/frozen
  - C++23 `consteval` static maps research (`static_maps`): https://arxiv.org/abs/2308.05936

---

## Ordered Maps & Sets

### 5. Implicit Static B-Tree (S-Tree / S+ Tree) with Optional SIMD Intra-Node Search
- **Targets:** `FzOrderedMap`, `FzOrderedSet`, `InlineEytzingerSearchMap`
- **Idea:** Generalize Eytzinger's 1-key-per-node layout to an implicit (pointerless) **B-tree / S-tree** where each node holds `B` keys filling a 64-byte cache line (e.g., 16 `i32`s or 8 `i64`s). Tree height drops by a factor of $\log_2(B + 1)$ (~4× fewer cache misses than Eytzinger on large maps), and for primitive scalar keys, intra-node search can be branchless or SIMD-vectorized (1–2 instructions per level).
- **Trade-offs:** Most impactful for primitive/small `Ord` keys and medium-to-large ordered collections (256+ entries) where Eytzinger spills L1/L2 cache; arbitrary `Ord` types (like `Record { String, i32 }`) still benefit from reduced tree height if keys are stored compactly.
- **References:**
  - Sergey Slotin, *Algorithmica — Static B-Trees (S-Tree and S+ Tree)*: https://en.algorithmica.org/hpc/data-structures/static-b-trees/
  - Paul-Virak Khuong & Pat Morin, *"Array Layouts for Comparison-Based Searching"* (ACM JEA 2017): https://arxiv.org/abs/1509.05053

### 6. Learned Index (PGM-Index / RadixSpline) for Large Static Ordered Scalar Maps
- **Targets:** Large `FzOrderedMap<K, V>` / `FzScalarMap<K, V>` where `K: Scalar` and `N >= 10_000`
- **Idea:** Fit a tiny piecewise-linear approximation (PGM-index or RadixSpline) over the sorted scalar keys at build time with bounded error `±ε` (e.g. `ε = 16`). A lookup evaluates 1–2 linear models (1 multiply-add) to jump directly to `[pred - ε, pred + ε]` and finishes with a tiny branchless search inside 1–2 cache lines — replacing `O(log N)` pointer/cache hops with `O(1)` arithmetic + 1 cache line.
- **Trade-offs:** Only pays off on large ordered numeric datasets (10k–10M+ keys) and requires `Scalar` (numeric) keys rather than arbitrary `Ord`.
- **References:**
  - Paolo Ferragina & Giorgio Vinciguerra, *"The PGM-index: a fully-dynamic compressed learned index with provable worst-case bounds"* (PVLDB 2020): https://arxiv.org/abs/1910.06169
  - Andreas Kipf et al., *"RadixSpline: A Single-Pass Learned Index"* (aiDM@SIGMOD 2020): https://arxiv.org/abs/2004.14541
  - Ryan Marcus et al., *"Benchmarking Learned Indexes (SOSD)"* (PVLDB 2020): https://arxiv.org/abs/2006.12804

---

## Cross-Cutting Memory Layout & Execution

### 7. Struct-of-Arrays (SoA) Key/Value Split
- **Targets:** `EytzingerSearchMap`, `ScanMap`, `HashMap`, `InlineHashMap` (especially when `size_of::<V>()` is large)
- **Idea:** Store `keys: Box<[K]>` and `values: Box<[V]>` in separate parallel arrays instead of AoS `Box<[(K, V)]>`. During Eytzinger traversal, linear scan, or hash collision probing, cache lines stay packed strictly with keys (never polluted by cold `V` payloads), and lookup misses never load `V` at all.
- **Trade-offs:** On a hit, fetching `values[idx]` touches one extra cache line (so for tiny `V` like `u32`/`u64` on 1-probe hash hits, AoS can win; for `EytzingerSearchMap`, `ScanMap`, miss-heavy workloads, or large `V` like `[u64; 4]`, SoA wins). Also changes `Iter` from `&[(K, V)]` slice iteration to zipped `(&K, &V)` iteration.
- **References:**
  - Standard cache-conscious data layout (SoA vs AoS); directly testable against `map_lookups.rs`'s existing `large_value` (`[u64; 4]`) benchmark.

### 8. Batch / Streaming Lookup API with Software Prefetching (AMAC)
- **Targets:** New batch query API (e.g. `get_many_batch` / `contains_batch`) across `FzHashMap`, `FzStringMap`, `FzScalarMap`, `FzOrderedMap`
- **Idea:** Single-key lookups on large tables (> L3 cache) are latency-bound by serial DRAM stalls (~150–200 cycles each). A batch/streaming lookup API pipelines `K` (e.g., 16–32) independent lookups concurrently using software prefetching (Group Prefetching or Asynchronous Memory Access Chaining / AMAC), overlapping DRAM fetches to exploit hardware Memory-Level Parallelism (MLP) for 2×–4× higher throughput.
- **Trade-offs:** New API surface (only helps callers that have a batch/stream of keys to look up, such as joins, log enrichment, or packet/token classification); no impact on single-key `.get()`.
- **References:**
  - Onur Kocberber, Babak Falsafi, Boris Grot, *"Asynchronous Memory Access Chaining"* (PVLDB 2015): https://www.vldb.org/pvldb/vol9/p252-kocberber.pdf
  - Ragnar Groot Koerkamp, *"PtrHash"* (`index_stream` software-prefetched batch queries): https://arxiv.org/abs/2502.15539
