# Changelog

## 0.10.0 - Unreleased

### Added

- Added raw byte-slice lookup methods (`get_bytes`, `get_bytes_mut`, `get_key_value_bytes`, `contains_key_bytes` on maps; `get_bytes`, `contains_bytes` on sets) on `FzStringMap`, `FzStringSet`, and inline string collections to look up wire `&[u8]` data without UTF-8 validation.
- Added optional `compact_str` feature (opt-in, disabled by default) with `CompactString`-backed `FzStringMap`, `FzStringSet`, and macro/emitter support for owned string keys.
- Added `metabench`-based benchmarks (including `map_lookups` and internal `construction` suites) and `scripts/perf_report.rs` to generate Callgrind instruction-count baselines in `BENCHMARKS.md`.

### Changed

- Added fixed-width word hashing (`1`/`2`/`4`/`8`-byte integer loads) and `3→4` / `5..7→8` range extension for string range hashers (`LeftRangeHasher`, `RightRangeHasher`, `InlineLeftRangeHasher`, `InlineRightRangeHasher`), plus `BytesHasher` for consistent byte/string fallback hashing.
- Added 1-bit-per-key bitset backing for sparse scalar sets (`SparseScalarLookupSet` in `FzScalarSet` and `InlineSparseScalarLookupSet` in `fz_scalar_set!`), shrinking sparse lookup tables by 8×–64×.
- Added compile-time magic-multiplier perfect hashing (`InlineScalarMagicHasher`) for structured/aligned sparse scalar sets and non-contiguous byte-position hashing (`InlineBytePositionsHasher`) for mixed-length and scattered-difference compile-time string collections.
- Devirtualized `FzStringMap` hashers and narrowed collection magnitudes for string maps.
- Removed the runtime `mask` field from `InlineHashTable` and `InlineHashTableNoCollisions`, deriving it from the `NHS` const generic at compile time.
- Made `fz_string_map!` and `fz_string_set!` search for a hash seed that avoids all collisions for collections of up to 256 keys, instead of settling for the first seed, which makes most lookups in these collections substantially faster.
- Made `CollectionEmitter::emit_hash_collection` search for a hash seed that avoids all collisions for collections of up to 256 keys.
- Made the string, scalar, and hash macros and emitters use an inline perfect hash table (`InlinePerfectHashTable`, `InlinePerfectHashMap`, and `InlinePerfectHashSet`) for collections of up to 10,000 keys that would otherwise have hash collisions. This makes most lookups substantially faster and tables smaller, in exchange for slightly slower lookups when each one depends on the result of the previous one. The iteration order of these collections changes as a result.
- Made `FzStringMap` and `FzStringSet` look for a way to avoid all hash collisions for collections of 20 to 255 keys, which makes most lookups in these collections faster in exchange for slightly slower construction.
- Added inline word-sized key comparisons to `fz_string_map!` and `fz_string_set!` collections whose key lengths all fit within `2..=4`, `4..=8`, `8..=16`, or `16..=32` bytes, or are all the same up to 32 bytes, which avoids a `memcmp` call on most successful lookups.
- Shrunk the hash table slots of runtime collections to an index and a one-byte filter, which makes most unsuccessful lookups in `FzHashMap`, `FzScalarMap`, `FzStringMap`, and the matching sets substantially faster and reduces memory use, in exchange for slightly slower successful lookups in smaller collections.
- Made `FzHashMap` and `FzHashSet` use perfect hashing, where every lookup considers a single entry, which makes most lookups substantially faster and reduces memory use, in exchange for slower construction. Hashers which produce hash codes of poor quality keep using a regular hash table. The iteration order of these collections changes as a result.
- Shrunk `LargeCollection` indices from 8 to 4 bytes, halving the slot tables of `FzHashMap`, `FzHashSet`, and other large hash and sparse scalar collections, which speeds up lookups in collections with roughly 100,000 entries or more.
- Parameterized `SparseScalarLookupMap` by `CollectionMagnitude` (defaulting to `LargeCollection`).
- Stored keys and values in separate arrays in `FzOrderedMap` and `InlineEytzingerSearchMap`, so that searches no longer load values into the cache. `InlineEytzingerSearchMap::new_raw` now takes a key array and a value array.
- Made `FzOrderedMap` and `FzOrderedSet` use a B-tree layout for collections of 32 entries or more whose keys own memory, such as structs containing strings, which makes lookups in these collections faster in exchange for slightly slower construction.
- Renamed `EytzingerSearchMap` to `OrderedSearchMap`, since it no longer always uses Eytzinger search.
- Removed `emit` (and target-side `frozen-collections-core/macros`) from default features, gated `const-random` behind `emit`/`macros`, and moved benchmarks and `build.rs` into an internal `benchmarks` workspace crate.
- Reorganized all workspace crates under `crates/`.
- Bumped MSRV to 1.95.0 and updated all tool and crate dependencies.
- Replaced `cargo-mutants` with `cargo-gamma`, `cargo-spellcheck` with `cargo-spellotron`, and `cargo-udeps` with `cargo-unused-deps`.

### Fixed

- Rejected non-default visibility in `CollectionEmitter` when `static_instance(false)` is set instead of silently ignoring it.
- Fixed wrong lookup results and panics in scalar collections holding custom `Scalar` types whose `Ord` order differs from their index order.
- Fixed lookups in generated collections that failed to find most keys when compiling on a 64-bit machine for most 32-bit targets, such as `wasm32-unknown-unknown`. This affected string keys in all macros and emitters, as well as `CollectionEmitter::emit_hash_collection`.
- Fixed very slow lookups in `FzScalarMap` and `FzScalarSet` for integers whose low bits hardly vary, such as page addresses, timestamps at regular intervals, or identifiers stored in the upper bits.
- Fixed soundness, serialization, macro deduplication, `no_std`, and benchmark probe-generation bugs.

## 0.9.3 - 2026-09-08

### Changed

- Re-tagged release with updated dependencies.

## 0.9.2 - 2026-09-08

### Changed

- Updated dependencies
- Add a .gitattributes file

## 0.9.1 - 2026-02-25

### Added

- Added FzStringMap::new_for_str and FzStringMap::with_hasher_for_str and their set counterparts which
  makes it possible to create FzStringMap/Set instances with string literals without needing to have them
  copied into Box<str>, thus saving on RAM.

- Added a bunch of examples

- The various iterator types implement the DoubleEndedIterator trait where appropriate

### Changed

- Changed the layout in the core hash table types to improve cache
  locality.

- Implement contains_key as a first-class method on the low-level map types
  to help out the compiler by avoiding format a reference to the value when
  we don't care about it.

- FzStringMap/Set now go into turbo mode if all the keys are of
  different lengths by using their lengths as hash code, eliminating
  the need to actually hash anything.

- Removed a needless temp allocation when building FzStringMap and FzStringSet.

### Fixed

- Fix a bug in the hash code analysis which lead to some maps not applying the right
  optimization strategy.

- Added a missing compiler hint in one of the hashing paths.

- Added the missing ability to deserialize a FzStringMap using a custom hash builder.

- Added missing `FusedIterator` implementation for `maps::Iter`. All other map
  iterators (`IterMut`, `Keys`, `Values`, `ValuesMut`, `IntoIter`, `IntoKeys`,
  `IntoValues`) already implemented it.

- Fixed incorrect `Eq` bound on `InlineEytzingerSearchMap`: changed `V: PartialEq`
  to `V: Eq`, matching every other map type in the codebase.

- Fixed a bug in the implementation of various internal new_raw functions that are called by
  macro-generated code. These functions now validate that the input data is properly formed
  to prevent potential UBs that could theoretically happen.

## 0.8.0 - 2025-07-04

### Changed

- Save a few cycles in the hashing collections.

- Renamed the DefaultHashBuilder type to DefaultBuildHasher which makes more sense.

- Fixed a couple bugs where undedupped vectors were being used when they should have been dedupped.

- Fixed a bug where fz_ordered_map/set would sometimes produce non-working maps due to the
  data vector not being sorted correctly.

## 0.7.0 - 2025-06-22

### Added

- Introduce hash collections optimized for the common no-collision case.

## 0.6.0 - 2025-06-21

### Added

- Added the get_disjoint_unchecked_mut function to the Map trait to match what HashMap has.

### Changed

- The get_many_mut function on the Map trait has been renamed to get_disjoint_mut to match the stable name
used in HashMap.

- Improved usability by implementing all the methods that
were previously just on the traits as normal methods on the
collections themselves. This avoids the need to import
the traits to use the collections, making them more user-friendly.

- Revamped the FzStringMap/Set types. Their implementation
is now simpler, yet the API is more flexible.

- Tidied up a lot of generic bounds. Many of the
bounds are removed, making the types easier to use

- SetQuery and MapQuery now have one fewer generics,
making them considerably easier and natural to use.

- Enabled more lints and fixed the resulting warnings.

## 0.5.0 - 2025-04-17

### Added

- Added support for keys of types String to the FzStringMap and FzStringSet types.

### Changed

- Update to latest Rust version and dependencies.

## 0.4.0 - 2025-03-15

### Changed

- Various small perf improvements.

- Completed conversion from ahash to foldhash which gave some good performance gains in specific scenarios.

- Added missing ?Sized to the definition of the Q generic in a few
collection types. This missing annotation would lead to compilation
errors depending on the collection used and the type of the key

- Update to latest Rust version and dependencies.

## 0.3.0 - 2024-12-29

### Added

- The `emit` cargo feature controls the availability of the `emit` module, which provides
a way to emit frozen collections from a cargo build script.

- Added the `DefaultHashBuilder` alias for the hash builder used by default in the
crate.

### Removed

- You can no longer use the frozen collection macros with a vector of input values, now
you can only use inline literal values. To use a vector of values, you are expected to
use the concrete FzXXX types instead.

- A few of the FxXXX::new functions that used to take a BuildHasher instance no longer do,
and instead with_hasher functions were added. This was done to better align with the
way the standard HashMap/HashSet APIs work.

### Changed

- Changed the default hash builder from `ahash` to `foldhash` which is generally
faster. Unfortunately, since `foldhash` doesn't currently provide a mechanism to
use explicitly initialized seeds, we need to use `ahash` in a few
situations.

## 0.2.0 - 2024-12-25

### Added

- All frozen collection types can now be serialized using `serde`.

- The `serde` cargo feature controls the availability of serialization/deserialization support.

- The `macros` cargo feature controls the availability of the frozen collection macros.

- The frozen collection facade types are now exposed as first-class types and are the
recommended way to use frozen collections with data discovered at runtime, whereas the
macros are for data known at compile time.

## 0.1.0 - 2024-12-19

### Added

- Initial release
