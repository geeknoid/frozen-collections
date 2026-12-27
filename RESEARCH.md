# Research

Open performance research and optimization ideas for `frozen-collections`. Every entry below is a technique not currently implemented in the repository.

## Contents

- [Hash Maps & Sets](#hash-maps--sets)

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
