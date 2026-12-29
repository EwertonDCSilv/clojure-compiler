<p align="center">
  <img src="docs/assets/logo.svg" alt="clojure-native" width="112">
</p>

<h1 align="center">clojure-compiler</h1>

<p align="center"><strong>Native Clojure compilation. No JVM.</strong></p>

<p align="center">
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/ci.yml/badge.svg?branch=master"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/container.yml"><img alt="Compiler image" src="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/container.yml/badge.svg?branch=master"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/releases"><img alt="Release" src="https://img.shields.io/github/v/release/EwertonDCSilv/clojure-compiler?include_prereleases&sort=semver&label=release&color=b8f34b&labelColor=0b1612"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/pkgs/container/clojure-compiler"><img alt="GHCR" src="https://img.shields.io/badge/ghcr.io-clojure--compiler-2496ED?logo=docker&logoColor=white&labelColor=0b1612"></a>
  <a href="tests/conformance"><img alt="Conformance" src="https://img.shields.io/badge/conformance-913%20active-b8f34b?labelColor=0b1612"></a>
  <a href="Cargo.toml"><img alt="Rust" src="https://img.shields.io/badge/rust-1.74%2B-orange?logo=rust&labelColor=0b1612"></a>
  <a href="https://clojure.org/releases/downloads"><img alt="Clojure" src="https://img.shields.io/badge/Clojure-1.12.5-5881D8?logo=clojure&logoColor=white&labelColor=0b1612"></a>
  <a href="Cargo.toml"><img alt="License" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?labelColor=0b1612"></a>
  <a href="https://ewertondcsilv.github.io/clojure-compiler/"><img alt="Website" src="https://img.shields.io/badge/website-github.io-0b1612?logo=github&labelColor=0b1612"></a>
</p>

[English](README.md) · [Português (Brasil)](README.pt-BR.md)

[Project website](https://ewertondcsilv.github.io/clojure-compiler/) ·
[Source code](https://github.com/EwertonDCSilv/clojure-compiler)

Native Clojure compilation without a JVM, built with Rust, Cranelift, and a compact C
runtime. The repository is named `clojure-compiler`; its command-line binary is
`clojure-native`.

> Experimental project under active development. It implements a documented subset of
> Clojure and is not production-ready.

> Audited implementation snapshot:
> [Reader #10](https://github.com/EwertonDCSilv/clojure-compiler/issues/10), based on `086767e`
> (2026-11-28).
> See the [snapshot policy and current measurements](docs/SNAPSHOT.md).

## Overview

`clojure-native` reads, interprets, and AOT-compiles Clojure source code into standalone
native executables. The generated program does not require a JVM at runtime: Cranelift
emits a native object, which is linked with the embedded C runtime.

The repository is both an implementation and an architecture notebook. Specifications,
compatibility boundaries, implementation plans, and architectural decisions live under
[`specs/`](specs/README.md).

## Documentation

| Guide | Purpose |
| --- | --- |
| [`docs/README.md`](docs/README.md) | Documentation map and source-of-truth policy |
| [`docs/overview.md`](docs/overview.md) | Current capabilities and limitations |
| [`docs/usage.md`](docs/usage.md) | CLI, Makefile, installation, tests, and benchmarks |
| [`docs/architecture.md`](docs/architecture.md) | Crates, AOT pipeline, runtime, and GC |
| [`docs/SNAPSHOT.md`](docs/SNAPSHOT.md) | Audited HEAD, measured compiler commit, and current results |
| [`CHANGELOG.md`](CHANGELOG.md) | Unreleased work and published release history |
| [Reader context API](specs/READER_CONTEXT_SPEC.md) | Immutable resolution snapshot, structural mode and planned syntax consumers |
| [`specs/conformance/README.md`](specs/conformance/README.md) | Executable A–E compatibility contract |
| [`specs/PEDESTAL_NATIVE_CONNECTOR_SPEC.md`](specs/PEDESTAL_NATIVE_CONNECTOR_SPEC.md) | Planned native HTTP connector and Pedestal-compatible subset |
| [`specs/ROADMAP_PEDESTAL.md`](specs/ROADMAP_PEDESTAL.md) | Original Pedestal namespaces → native connector; delivered slice and planned work |
| [Pinned upstream corpus](tests/upstream/pedestal/0.8.2-beta-10/README.md) | Dependency lock, original sources and reproducible native blockers |
| [`benchmarks/README.md`](benchmarks/README.md) | Catalog and methodology for 98 Native × JVM performance workloads |

## Current capabilities

- Reader with source spans, reader macros, Unicode handling, and deterministic
  diagnostics.
- Source auto-keywords (`::k`, `::alias/k`) resolve through explicit namespace/alias
  snapshots. Static source mode follows `ns` declarations; fixed-context and
  structural Rust APIs remain separate.
- [Syntax quote](specs/SYNTAX_QUOTE_SPEC.md) expands templates, unquote/splicing,
  metadata and scoped gensyms with symbolic namespace/Var/class resolution (#11).
  Templates run at build time inside user macros (#212/#213); quoted data, symbols
  and runtime templates compile natively (#214).
- [Regex literals](specs/REGEX_READER_SPEC.md) retain typed opaque patterns and raw
  escapes (#13). Bootstrap data preserves their identity; native matching and closed-
  pattern validation remain planned.
- Bootstrap interpreter used by `eval`, scripts, and macro infrastructure.
- Cranelift AOT code generation for standalone native executables.
- Static multi-file source loading with namespace-qualified top-level globals;
  `ns` forms support `:require` aliases, `:refer`, `:refer :all` and `:use`.
- User macros (`defmacro`) in the same namespace and in required namespaces, expanded
  at build time by the bootstrap interpreter, which also reads build configuration
  (`System/getenv`).
- Functions, closures, higher-order functions, fixed/variadic/multiple arities, and
  `apply`.
- `if`, `do`, `let`, `loop/recur`, direct recursion, `case`, `cond`, `condp`, `for`,
  `doseq`, threading and conditional macros (`->`, `cond->`, `some->`, `when-let`,
  `if-some`, ...), sequential and associative destructuring (including
  `& {:keys ...}`), and self-referring named `fn`.
- Tagged fixnums with checked native fast paths for `+`, `-`, `*`, `quot`, `mod`,
  `inc`, `dec`, and integer comparisons.
- Strings, lists, keywords, persistent vectors, and hybrid persistent maps and sets.
  Vectors use a 32-way bitmapped trie; small maps/sets promote to a 32-way HAMT.
- Strings index in UTF-16 code units over WTF-8 storage, as on the JVM (`count`,
  `nth`, `subs`, `clojure.string/index-of`, astral characters included); strings,
  maps and records are seqs; keywords, symbols, maps, sets and vectors are callable
  as function values.
- Ordered maps and sets backed by a persistent left-leaning red-black tree.
- Transient vectors with mutable bulk construction, plus transient map/set wrappers
  supporting `transient`, `persistent!`, `conj!`, `assoc!`, and `dissoc!`.
- `mapv` and `into` construct through structural transients. A conservative analyzer
  pass also promotes fresh vector loop accumulators, including the first supported
  interprocedural linear-parameter pattern.
- Immediate-only constant vector literals are built once per compiled site, cached, and
  kept as permanent GC roots instead of being reconstructed on every evaluation.
- Records and protocol dispatch through `defrecord` (inline methods, `->Name`,
  `map->Name`), `defprotocol`, `extend-type`, top-level `extend-protocol` (including
  literal `nil` targets), `satisfies?`, `record?` and `type`. Protocol
  implementations currently require single-arity methods with simple parameters.
- Native `throw` and `try`/`catch`/`finally`, including nested unwind and GC-safe
  lexical captures.
- Value-based multimethod dispatch through `defmulti` and `defmethod`, with `:default`
  fallback and keyword dispatch functions.
- A compiled `clojure.core` of about 105 functions over ~160 runtime primitives:
  sequence functions (`map`, `filter`, `reduce` with `reduced`, `partition-by`,
  `group-by`, ...), map and string functions (`subs`, a `format` subset), references
  (`atom`, `swap!`, `volatile!`, `delay`, `memoize`), user `^:dynamic` Vars with
  `binding`, and namespace reflection (`resolve`, `ns-resolve`, `find-ns`).
- Compiler-owned `clojure.string` (regex-free), `clojure.set`, `clojure.walk`,
  `clojure.zip`, `clojure.data`, `clojure.core.reducers` (sequential `fold`),
  `clojure.java.browse`, the error-reporting parts of `clojure.repl`,
  `clojure.main` and `clojure.stacktrace`, a
  `clojure.pprint` subset, `clojure.edn/read-string`, and `clojure.java.io` over the
  native `cljn.io` (files, directories, text and byte streams, random access,
  symlinks) and `cljn.process` (`getenv`, `cwd`).
- Precise, non-moving, single-threaded mark-sweep GC with generated shadow-stack roots.
- Direct root-stack loads/stores in generated code, removing root helper calls from hot
  paths.
- The C runtime is split into subsystem files for maintenance while remaining one
  translation unit with the same ABI.
- Native `cljn.pedestal.*` HTTP server with deterministic routing, synchronous
  interceptors, strict HTTP/1.x parsing, response serialization and lifecycle tests.
- The unchanged upstream Pedestal `io.pedestal.service.protocols` namespace compiles
  and executes its nil extension normally and under GC stress. The full upstream
  application and native connector integration remain planned in
  [`specs/ROADMAP_PEDESTAL.md`](specs/ROADMAP_PEDESTAL.md).

Not yet available natively: Java interop (the [ADR-0021](specs/adr/0021-native-host-class-registry.md)
registry is being delivered slice by slice), regex matching, lazy or infinite
sequences, bignums and ratios, threads (`future` and the `core.async` subset run
on the calling thread), runtime `eval` and `require`, metadata, and class-based
`catch`. Of the 44 pinned upstream Pedestal
sources, 4 compile today.

For detailed implementation status, see [`specs/README.md`](specs/README.md). The
optimization roadmap and its decision record are in
[`specs/optime.md`](specs/optime.md) and
[`ADR-0006`](specs/adr/0006-codegen-optimization.md). The allocation study and the
partially implemented interprocedural decision are in
[`ADR-0009`](specs/adr/0009-benchmark-performance-study.md) and
[`ADR-0010`](specs/adr/0010-interprocedural-ephemeral-vectors.md).
The proposed native I/O gate is specified separately in
[`IO_SPEC`](specs/IO_SPEC.md) and [`ADR-0007`](specs/adr/0007-native-io-and-runtime-reader.md);
only the conformance cases marked `active` are implemented today.

## Requirements

- Rust and Cargo compatible with Cargo.lock (Cranelift requires Rust 1.94;
  this snapshot was validated with Rust 1.97.1).
- GNU Make.
- Python 3.9+ (standard library only) for the offline corpus checks in `make test`.
- A C compiler available as `cc`, or through the `CC` environment variable.
- GNU `time` at `/usr/bin/time` for benchmarks.
- `cargo-llvm-cov` and the `llvm-tools-preview` Rust component for `make coverage`,
  `make all`, and `make ci`.
- Java for the optional `make benchmarks-compare` Clojure/JVM comparison. The reference
  reports use Java 21; `curl` and network access are needed only to populate the
  first-run artifact cache.
- A host platform supported by the current Cranelift and native linker setup.
- On x86-64, native executables require a CPU with POPCNT (any x86-64-v2 CPU) and
  refuse to start without it ([ADR-0032](specs/adr/0032-runtime-minimum-isa-popcnt.md)).

## Build the compiler

```bash
make release
./target/release/clojure-native --help
```

Run `make help` to list the build, quality, test, compatibility, benchmark, and
installation targets.

The Linux amd64 [compiler image](docs/container.md) can be built and tested with
`make container-build container-test`. It includes the native C toolchain;
GHCR publication is planned after the image workflow is merged into `master`.

## Install on Linux

```bash
make install
~/.local/bin/clojure-native --help
```

The default destination is `~/.local/bin`. Make sure it is on `PATH`, or override the
destination with `PREFIX=/usr/local`, `BINDIR=/another/bin`, and optionally `DESTDIR`
for staged packaging. A system-wide installation can use
`sudo make install PREFIX=/usr/local`.

## Compile and run a native program

```bash
./target/release/clojure-native build examples/hello.clj -o hello-native
./hello-native
```

Expected output:

```text
Hello from native Clojure
```

Cranelift optimization can be selected with `--opt-level none`, `speed`, or
`speed-and-size`. The current default is `none`; optimized modes remain explicit while
their benchmark regressions are investigated.

`--no-emulated-jdk-classes` disables the JDK classes the compiler emulates for
libraries rather than for its own core, such as the date classes, which then
fail at build time or, with `--jvm-interop`, go to the JVM; the default is
`--emulated-jdk-classes` (#893), except under `--jvm-interop`, where the JVM's
classes are used unless `--emulated-jdk-classes` is given.

`--jvm-interop` lets a program use Java classes outside the native host-class
registry through an on-demand JVM ([ADR-0024](specs/adr/0024-transitive-native-compilation-and-jvm-boundary.md)).
The build needs a JDK (`JAVA_HOME` or `javac` on `PATH`). The binary loads `libjvm`
from `JAVA_HOME` only on its first Java call. `--jvm-classpath CP` records the
classpath for third-party classes. Without the flag, builds never contain the bridge.

The compiler-owned IR can be enabled explicitly with `--ir-opt safe`. The current
partial implementation optimizes verified scalar islands and propagates conservative
fixnum facts through loops and non-escaping direct calls. Its seven-pair, scale-25
Cormen gate passed with median wall and CPU improvements of 4.32% and 4.35%;
`--ir-opt none` remains the default.

ADR-0015 has an additional diagnostic candidate:
`--ir-opt safe --ir-experiment adr15`. It adds raw fixnum regions, compact root frames,
and specialized direct-call entries. The candidate remains outside `safe` because its
first complete gate recorded aggregate candidate/control ratios of 1.0066 wall and
1.0054 CPU instead of the required 3% gain, and exceeded the per-case point-estimate
ceiling. `--ir-stats report.json` writes deterministic aggregate lowering metrics.

## Other CLI commands

```bash
# Print the forms produced by the reader
./target/release/clojure-native read examples/hello.clj

# Evaluate an expression with the bootstrap interpreter
./target/release/clojure-native eval '(reduce + 0 (range 10))'

# Run a source file through the interpreter
./target/release/clojure-native run examples/demo.clj
```

## Test and validate

```bash
make quality
make coverage
make compatibility
make benchmarks

# Run every local gate above
make all

# Reproduce the commands used by GitHub Actions
make ci
```

The Clojure lint gate uses a checksum-pinned `clj-kondo` release. On Linux x86_64 the
script installs it under the ignored `target/tools/` directory when needed; elsewhere,
install `clj-kondo` and expose it on `PATH` or through `CLJ_KONDO_BIN`. Deliberately
invalid conformance fixtures are excluded, while both bootstrap cores, examples,
algorithm benchmarks, and the JVM oracle are checked with warnings treated as errors.

The executable compatibility matrix currently contains 959 cases across levels A–E:
913 active, 23 expected failures, and 23 pending. Counts are verified by
`make compatibility`. Levels D
and E now
include executable pure-library and standalone-application slices in addition to
concrete expected gaps and project inventory, including a Pedestal Hello World HTTP API
target and 13 official Exercism concept exemplars. The matrix covers the complete
proposed I/O surface: implemented slices are active and the remaining executable gaps
stay as expected failures. Verification runs
offline without a JVM, checks fixture integrity, and writes reports to
`target/conformance/`.

Reader syntax progress uses a separate frozen Clojure 1.12.5 denominator, so missing
syntax cannot disappear merely because no fixture exists. The initial catalog has 46
capabilities and 129 applicable normal/boundary/error scenarios: 96.12% have active
native evidence and 87.60% have strict equal-JVM evidence.

```bash
make reader-syntax-coverage
make compatibility-list CONFORMANCE_ARGS="--level A"
make compatibility-list CONFORMANCE_ARGS="--namespace clojure.core"
make compatibility
```

See
[`specs/conformance/READER_SYNTAX_COVERAGE.md`](specs/conformance/READER_SYNTAX_COVERAGE.md)
for the formulas and [`specs/conformance/README.md`](specs/conformance/README.md) for
filters, checksums, reports, and the optional manual Clojure/JVM 1.12.5 oracle.

## Benchmarks

All three benchmark suites have a native runner and a comparison runner. Their CSV output
records wall time, CPU time, and peak memory:

Start with the [central benchmark catalog](benchmarks/README.md) for the methodology,
metrics, result reports, and direct links to all 98 performance cases.

```bash
make benchmarks
make benchmarks-compare
make benchmarks-charts

# Filter one suite while keeping the same entry point
make benchmarks-cracking CRACKING_ARGS="--chapter 08 --scale 10"
```

- [`benchmarks/cracking`](benchmarks/cracking/README.md): 60 chapter-organized cases
  inspired by *Cracking the Coding Interview*.
- [`benchmarks/cormen`](benchmarks/cormen/README.md): 30 CLRS-style algorithm cases
  with checksum validation.
- [`benchmarks/exercism`](benchmarks/exercism/README.md): eight public solutions with
  deterministic Native × JVM workloads. The broader 114-solution support inventory is
  tracked separately by the conformance suite.

The published Native × JVM reference uses compiler `12dc182`, measured on
2026-12-25 at scale 25× with per-case medians from ten complete rounds. Exercism
pins upstream revision `4a4c4fd`.

| Suite | Native/JVM wall | Native/JVM CPU | Native/JVM median RSS |
| --- | ---: | ---: | ---: |
| Cracking | 2.74 / 22.39 s | 2.61 / 47.79 s | 2.0 / 120.1 MiB |
| Cormen/CLRS | 6.75 / 16.20 s | 6.67 / 30.45 s | 5.0 / 273.0 MiB |
| Exercism | 7.24 / 8.16 s | 7.22 / 11.88 s | 5.0 / 428.9 MiB |

All 98 Native/JVM checksums match. These results were freshly measured with
`make pre-release-check`: ten complete
rounds, 980 validated Native/JVM comparisons, regenerated data and all 18 SVGs.
[Measurement provenance](benchmarks/results/native-jvm-metadata.json) records input,
compiler and raw-sample hashes.

The [2026-11-28 paired native comparison](benchmarks/cormen/results/issue-196/README.md)
compares master `6568db6` with integrated branch `da33eff`: 30 Cormen cases,
seven alternating pairs, scale 25, 420 valid samples. Paired wall/CPU ratios are
0.9794/0.9793, with 95% intervals including equality; no global improvement or
confirmed case/chapter regression is established. The optimization promotion gate
reports **NOT PROMOTED**. This comparison does not replace the Native × JVM reference.

## Project layout

The repository is a Cargo workspace. Rust crates live in `src/compiler/`, compiled
Clojure namespaces in `src/stdlib/`, and every other top-level directory supports
verification, measurement, or documentation.

```text
clojure-compiler/
├── src/
│   ├── compiler/        Rust workspace crates: reader → analyzer → IR → codegen → CLI
│   └── stdlib/          Native Clojure namespaces (cljn.*, clojure.edn/string/java.io)
├── tests/
│   ├── conformance/     Executable A–E compatibility matrix and JVM oracle
│   ├── differential/    Native × JVM differential comparisons
│   ├── upstream/        Pinned, unchanged upstream sources (Pedestal)
│   └── scripts/         Tests and fixtures for the repository scripts
├── benchmarks/          Cracking, Cormen, Exercism, and HTTP suites, plus result reports
├── examples/            Small Clojure programs used in guides and smoke tests
├── specs/               Specifications, plans, risk register, and ADRs
├── docs/                User guides, audited snapshot, and project website
├── scripts/             Quality, coverage, conformance, and benchmark automation
├── config/              Coverage and Rust file-size baselines used by the gates
├── .github/             CI workflow, Dependabot, and pull request template
├── .githooks/           pre-commit and pre-push hooks
├── Makefile             Single entry point for build, quality, tests, and benchmarks
└── Cargo.toml           Workspace members and shared dependencies
```

### Compiler crates (`src/compiler/`)

Listed in pipeline order. Component contracts are indexed by
[`docs/architecture.md`](docs/architecture.md) and
[`specs/COMPILER_PIPELINE.md`](specs/COMPILER_PIPELINE.md).

| Crate | Responsibility |
| --- | --- |
| `clojure-span` | UTF-8 source storage, byte spans, and display locations |
| `clojure-diagnostics` | Stable diagnostic codes and deterministic rendering |
| `clojure-syntax` | Spanned reader forms and metadata representation |
| `clojure-expand` | Form vocabulary shared by the compiler and the bootstrap interpreter: how a symbol spells a `clojure.core` form or macro, the core-macro expanders and destructuring |
| `clojure-reader` | Tokenization, reader macros, syntax quote, and form parsing |
| `clojure-value` | Bootstrap-interpreter values |
| `clojure-interp` | Bootstrap interpreter used by `eval`, `run`, and macro infrastructure |
| `clojure-analyzer` | Macro expansion, lexical resolution, closures, `recur`, records, protocols, and transient analysis |
| `clojure-ir` | Optional verified scalar optimization IR (`--ir-opt safe`) |
| `clojure-ir-lower` | Whole-program AST → IR lowering of every analyzer construct (values, control flow, calls, closures, primitive calls and type tests, `try`, globals, records, and dispatch), plus the primitive catalog; not used by builds yet |
| `clojure-codegen` | Cranelift lowering, GC frames, and object emission, plus the IR backend for scalar code, calls, and closures, not used by builds yet; the embedded C runtime lives in `runtime/` |
| `clojure-native-cli` | `read`, `eval`, `run`, and `build` commands; embeds the compiled `clojure.core` subset (`src/core_compiled.clj`) |
| `clojure-test-support` | Conformance runner, fixture schema, oracle, checksums, and reports |

### Native Clojure namespaces (`src/stdlib/`)

| Path | Contents |
| --- | --- |
| `cljn/io.clj`, `cljn/process.clj` | Native I/O and process context |
| `cljn/http/` | HTTP request and response model |
| `cljn/pedestal/` | Pedestal-compatible routing, interceptor chain, service, and connector |
| `clojure/edn.clj` | Supported `clojure.edn` subset |
| `clojure/java/io.clj` | Native path-string `as-file` and UTF-8 `writer`; options explicitly unsupported (#232); `resource` over embedded `--resource-path` roots (#409) |

### Tests, benchmarks, and examples

| Path | Purpose |
| --- | --- |
| [`tests/conformance`](specs/conformance/README.md) | Fixtures for levels A (syntax) through E (ecosystem), checksums, and the optional Clojure/JVM oracle |
| `tests/differential/pedestal` | Native × JVM comparison of the Pedestal interceptor chain |
| [`tests/upstream/pedestal`](tests/upstream/pedestal/0.8.2-beta-10/README.md) | Pinned upstream Pedestal corpus and reproducible native blockers |
| `tests/scripts` | Tests and fixtures for the scripts in `scripts/` |
| [`benchmarks`](benchmarks/README.md) | Performance catalog, methodology, chart renderers, and published results |
| `examples` | Clojure examples and performance workloads |

Rust unit and integration tests stay next to their crate, under
`src/compiler/<crate>/tests/`.

### Documentation and specifications

| Path | Purpose |
| --- | --- |
| [`docs/`](docs/README.md) | Overview, usage, architecture, audited snapshot, and website (`index.html`) |
| [`specs/`](specs/README.md) | Language and library scope, runtime and memory model, plans, and risk register |
| [`specs/adr/`](specs/adr) | Architecture decision records |
| [`specs/conformance/`](specs/conformance/README.md) | Compatibility contract and reader-syntax coverage catalog |
| [`CHANGELOG.md`](CHANGELOG.md) | Unreleased work and release history |
| [`specs/ROADMAP_PEDESTAL.md`](specs/ROADMAP_PEDESTAL.md) | Pedestal native connector roadmap |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Contribution workflow |

### Tooling and contributor automation

| Path | Purpose |
| --- | --- |
| [`Makefile`](Makefile) | Build, quality, tests, compatibility, benchmarks, and Linux installation (`make help`) |
| `scripts/` | Lint, coverage, documentation, file-hygiene, conformance, and benchmark-page scripts called by `make` |
| `config/` | Coverage and Rust file-size baselines enforced by the quality gates |
| `.github/`, `.githooks/` | CI workflow, Dependabot, pull request template, and local Git hooks |
| [`AGENTS.md`](AGENTS.md), `.claude/`, `.agents/`, `.cursor/` | Instructions, rules, and skills for AI contributors |

`target/`, `books/`, and `osaca-analysis/` are local, Git-ignored directories and are not
part of the published tree.

## Known limitations

- This is a Clojure subset, not a drop-in replacement for Clojure/JVM.
- Native compiled execution supports boxed IEEE-754 doubles and mixed
  fixnum/float arithmetic. Bignums, ratios, and BigDecimal are not implemented.
- User-defined macros, lazy/infinite sequences, dynamic namespace loading, and general
  dependency resolution are not available on the native path. Static local multi-file
  source loading is supported.
- `catch` selects by the registered Throwable hierarchy (ADR-0021); a class
  outside the registry is the build error E0140, and `cljn.io/IOException`
  catches the native I/O error maps (#357). Conversion of general fatal runtime
  faults into catchable values remains incomplete.
- Multimethod dispatch requires an explicit function and supports equality plus
  `:default`; hierarchy dispatch through `derive`/`isa?` is not implemented.
- The native runtime includes standard and memory streams, text and binary files,
  paths, bytes, filesystem primitives, process context, and runtime data reading.
  The complete I/O gate remains open because derived APIs, full EDN options, and
  several lifecycle/error contracts are still incomplete.
- Native compilation targets the host and invokes a system C linker.
- The GC is single-threaded and non-moving. Rooting is still eager; a planned phase
  will place roots from liveness information at allocation safepoints.
- CHAMP maps/sets, transient edit tokens, `disj!`, `pop!`, and invalidation after
  `persistent!` remain future work.
- Java interop outside the host-class registry needs `--jvm-interop` and a JVM at
  run time; collections are not converted across the bridge yet (#444).
