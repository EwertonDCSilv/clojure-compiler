# ADR-0032 — Minimum ISA of the C runtime: x86-64 with POPCNT

- Status: **Proposed** (2026-12-26). Merging the delivery PR of #1381 accepts this
  document.
- Date: 2026-12-26
- Tracking: [#1381](https://github.com/EwertonDCSilv/clojure-compiler/issues/1381)
  under epic [#1157](https://github.com/EwertonDCSilv/clojure-compiler/issues/1157).
- Related: [RUNTIME_SPEC](../RUNTIME_SPEC.md),
  [ADR-0018](0018-shadow-stack-codegen-micro-optimizations.md) (codegen
  micro-optimizations).

## Context

The HAMT nodes (`40_hash_collections.c`, `42_hash_maps.c`), the slab bitmaps
of the collector (`10_gc.c`, `11_gc_heap.c`) and the printer (`90_print.c`)
count bits with `__builtin_popcount`. The runtime objects were compiled for
the x86-64 baseline (`-O3`, `runtime_cache.rs`), where the builtin is a call
to libgcc's `__popcountdi2`, a routine of 21 instructions (18 call sites in a
hash-map program). The POPCNT instruction counts the same bits in one.

The generated code does not depend on the build host: Cranelift is set up with
`isa::lookup(Triple::host())` and no detected CPU features, so it emits the
baseline ISA. Only the C runtime is in question.

## Decision

- On x86-64 every runtime object is compiled with `-mpopcnt`: the per-module
  cached objects (`ISA_FLAGS` joins the flags of the cache key, so an object of
  the previous flags is not reused), their preprocessing and the whole-runtime
  link of a custom `CC` or JVM bridge build. Other architectures add no flag.
- The minimum ISA of a native executable is therefore x86-64 with POPCNT, which
  every x86-64-v2 CPU has (Intel since Nehalem, AMD since K10).
- A binary refuses a CPU without it before running any POPCNT:
  `cljn_set_args`, the first runtime entry of the generated `main`, reads
  CPUID leaf 1 and, when ECX bit 23 is clear, writes
  `erro: este processador não tem a extensão POPCNT, que este binário exige
  (x86-64 com POPCNT, ADR-0032)` to stderr and exits with status 1, instead of
  the `SIGILL` the instruction would raise. A runtime compiled without
  `-mpopcnt` (`__POPCNT__` undefined) requires nothing and reads no CPUID.

## Alternatives

- **`-march=x86-64-v2`** (POPCNT, SSE4.2, SSSE3, CMPXCHG16B): a larger change
  of the C code generation to measure, for no further identified hot path.
  It stays open as a later step; this decision does not preclude it.
- **Function multiversioning** (`target_clones("popcnt", "default")`) on the
  HAMT and GC helpers: no refusal, but it needs an ifunc resolver in the
  static PIE and the collected-section link, and more code.
- **Keep the baseline**: no refusal, no gain.

## Consequences

- `hmap` of lisp-bench runs 0.905× the instructions and a 100 000-key `assoc`
  program 0.956×; the minimal executable is 40 bytes smaller and the runtime
  build time is unchanged (#1381).
- `tests/link_report.rs` checks that a hash-map program has `popcnt` and no
  `__popcountdi2`; `tests/c/runtime_unit.c` checks the refusal and its
  message from CPUID values; the cache-key unit test checks the flag.
- The C harnesses still compile the runtime without `-mpopcnt`, so they run
  the portable builtin and exercise the refusal only through `isa_check`.
