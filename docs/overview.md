# Compiler overview

[Documentation index](README.md) · [Usage](usage.md) ·
[Architecture](architecture.md) · [Specifications](../specs/README.md)

Current slice: **Reader #10**, based on `086767e`, 2026-11-28. [Snapshot and evidence](SNAPSHOT.md).

`clojure-compiler` builds `clojure-native`, an experimental Rust/Cranelift compiler
for a documented Clojure subset. Generated executables link an embedded C runtime
and require no JVM or Java bytecode at runtime.

## Execution paths

- `read`: parse UTF-8 forms with source spans and deterministic diagnostics.
- `eval` / `run`: evaluate through the bootstrap interpreter.
- `build`: load supported local source namespaces, expand known forms, analyze,
  emit a native object and link it with the runtime.

## Delivered subset

- Reader macro boundaries preserve apostrophes in symbols and separate numeric
  tokens; normal, boundary and native execution cases match Clojure/JVM 1.12.5.
- Source auto-keywords resolve through explicit namespace/alias snapshots. CLI
  reading/building follows static declarations; [Rust APIs](../specs/READER_CONTEXT_SPEC.md)
  also provide fixed-context and structural modes.
- [Syntax quote](../specs/SYNTAX_QUOTE_SPEC.md) expands collections, metadata,
  unquote/splicing and scoped gensyms with source resolution. User macros run these
  templates at build time and `quote` compiles natively; runtime template evaluation
  still needs native `seq` and a variadic `concat`.
- [Regex literals](../specs/REGEX_READER_SPEC.md) preserve raw pattern text in typed
  source/bootstrap values. Native matching and closed-pattern validation remain planned.
- Functions, closures, higher-order calls, fixed/multiple/variadic arities, `apply`,
  `if`, `do`, `let`, `loop/recur`, and the supported core macro expansions.
- Tagged fixnums, boxed doubles and supported mixed arithmetic; persistent lists,
  vectors, hybrid HAMT maps/sets, sorted collections and initial transients.
- `defrecord`, `defprotocol`, `extend-type`, and top-level `extend-protocol`, including
  literal nil. Protocol implementations support single-arity, simple-parameter methods;
  dynamic extension and qualified protocol identity remain planned.
- Native `throw`/`try`/`catch`/`finally`, value-based multimethod dispatch and a
  compiled 30-function `clojure.core` subset.
- Native I/O slices for text, bytes, streams, random-access files, symlinks,
  path algebra and recursive/attribute filesystem operations. The active manifests
  define exact options, error and ownership boundaries; complete JVM API parity is
  not implied. See [IO_SPEC](../specs/IO_SPEC.md).
- Static source namespaces and native `cljn.pedestal.*` HTTP service with routing,
  synchronous interceptors, parser/serializer, lifecycle and GC-stress tests.
- Unchanged upstream Pedestal `io.pedestal.service.protocols` compiles and executes
  its nil extension normally and under GC stress. The full original application and
  native connector integration are **Planned** in [the roadmap](../specs/ROADMAP_PEDESTAL.md).

## Runtime and optimization boundaries

The collector is precise, non-moving, single-threaded mark-sweep. Heap values live
across allocating calls remain rooted. Generated code uses direct shadow-stack
accesses; only proven balanced zero-slot functions omit their frames.

Delivered optimizations include integer fast paths, structural vector transients,
conservative local/interprocedural accumulator uniqueness and constant vector-site
caches. The optional `safe` scalar IR remains separate from default `none` and
experimental `adr15` profiles. General escape analysis, broader lowering and root
plans require their own correctness and paired Cormen admission evidence.

## Verification

The A–E inventory contains **651 cases: 535 active, 37 expected failures and 79
pending**. Full verification passed with no unexpected result. Reader syntax has
46 capabilities and 129 applicable scenarios: native evidence 48.84%, strict JVM
parity 29.46%, traceability 100%. Counts describe different denominators.

```bash
make quality
make compatibility
make reader-syntax-coverage
make benchmarks
```

Coverage remains a known failing baseline gate on both master and candidate; it is
not silently waived. See [SNAPSHOT.md](SNAPSHOT.md) for measured coverage and checks.

## Performance

The [paired native report](../benchmarks/cormen/results/issue-196/README.md) compares
master `6568db6` with `da33eff`: 30 Cormen cases, seven pairs, scale 25, 420 matching
samples. Wall/CPU ratios are 0.9794/0.9793; both confidence intervals include equality.
There is no demonstrated global improvement or confirmed per-case/chapter regression;
the optimization-promotion gate reports **NOT PROMOTED**.

The 98-workload Native × JVM reference was freshly measured on 2026-11-28 using
compiler `73f6dd4` and `make benchmark-page-refresh` (ten rounds and 980 comparisons). [Benchmark catalog](../benchmarks/README.md) and
[snapshot](SNAPSHOT.md) provide its actual totals and limitations.

## Planned compatibility

Bignums, ratios, BigDecimal, user macros, lazy/infinite sequences, dynamic dependency
loading, Java interop, full Pedestal, typed exception hierarchies and complete I/O
parity remain outside the delivered subset. Static local namespaces already work.
Shared agent rules and local compiler-book references are indexed in
[AGENTS.md](../AGENTS.md).
