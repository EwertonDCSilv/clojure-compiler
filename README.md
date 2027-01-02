<p align="center">
  <img src="docs/assets/logo.svg" alt="clojure-native logo" width="88" height="88">
</p>

<h1 align="center">Clojure Compiler</h1>

<p align="center">
  <strong>The power of native code. The essence of Clojure.</strong>
  <br>
  Performance · Predictability · Portability · Parity
  <br>
  Clojure source code. Native machine code. No JVM required by default.
</p>

<p align="center">
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/ci.yml/badge.svg?branch=master"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/container.yml"><img alt="Compiler image" src="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/container.yml/badge.svg?branch=master"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/releases"><img alt="Release" src="https://img.shields.io/github/v/release/EwertonDCSilv/clojure-compiler?include_prereleases&sort=semver&label=release&color=b8f34b&labelColor=0b1612"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/pkgs/container/clojure-compiler"><img alt="GHCR" src="https://img.shields.io/badge/ghcr.io-clojure--compiler-2496ED?logo=docker&logoColor=white&labelColor=0b1612"></a>
  <a href="tests/conformance"><img alt="Conformance" src="https://img.shields.io/badge/conformance-1%2C660%20active-b8f34b?labelColor=0b1612"></a>
  <a href="#build-and-install-locally"><img alt="Rust" src="https://img.shields.io/badge/rust-1.97%2B-orange?logo=rust&labelColor=0b1612"></a>
  <a href="https://clojure.org/releases/downloads"><img alt="Clojure" src="https://img.shields.io/badge/Clojure-1.12.5-5881D8?logo=clojure&logoColor=white&labelColor=0b1612"></a>
  <a href="https://ewertondcsilv.github.io/clojure-compiler/"><img alt="Website" src="https://img.shields.io/badge/website-github.io-0b1612?logo=github&labelColor=0b1612"></a>
</p>

<p align="center">
  <a href="README.md">English (US)</a> · <a href="README.pt-BR.md">Português (Brasil)</a>
  <br>
  <a href="https://ewertondcsilv.github.io/clojure-compiler/">Project website</a> · <a href="https://github.com/EwertonDCSilv/clojure-compiler/releases">Releases</a> · <a href="docs/README.md">Documentation</a> · <a href="https://github.com/EwertonDCSilv/clojure-compiler/issues">Issues</a>
</p>

**clojure-compiler** is an experimental implementation of Clojure that reads,
interprets, and ahead-of-time (AOT) compiles Clojure source into native
executables. Built with **Rust, Cranelift, C11, and Clojure**, it provides
a command-line tool named `clojure-native` and an embedded runtime.

Generated programs normally run without a JVM, Java bytecode, or an installed
Clojure distribution. Java interoperability is available through an explicit,
optional JVM boundary.

> **Status:** active development. The compiler implements a substantial, tested
> subset of Clojure, but is not yet production-ready or a drop-in replacement
> for Clojure/JVM. See the [audited snapshot](docs/SNAPSHOT.md) and
> [changelog](CHANGELOG.md) for the current implementation and release history.

## Contents

- [Why native Clojure?](#why-native-clojure)
- [The four Ps](#the-four-ps)
- [Quick start with Docker](#quick-start-with-docker)
- [Build and install locally](#build-and-install-locally)
- [Using the compiler](#using-the-compiler)
- [How it works](#how-it-works)
- [Language and ecosystem compatibility](#language-and-ecosystem-compatibility)
- [Performance](#performance)
- [Development and quality](#development-and-quality)
- [Project direction](#project-direction)
- [Documentation](#documentation)
- [Contributing](#contributing)

## Why native Clojure?

Clojure combines a small, expressive language, immutable data structures,
functional composition, and an extensible macro system. Its established JVM
implementation also provides access to a broad ecosystem of Java libraries.

The question behind this project is whether those language characteristics
can be preserved in an independent native execution environment, especially
for workloads where startup time, memory footprint, and deployment simplicity
matter.

The project has grown from a reader, bootstrap interpreter, and native code
generator into a compiler with a dedicated runtime, source-level dependency
compilation, executable compatibility contracts, native I/O, and an HTTP
provider. Its evolution is documented through [architecture decisions](specs/adr/)
and [release history](CHANGELOG.md), with performance tracked alongside correctness.

The intended use cases include command-line tools, automation, short-lived
processes, and, above all, web microservices at scale. The goal is to take on
the heavy network work: many simultaneous connections, high request volume, and
predictable latency, with small instances that start fast and multiply on demand.

## The four Ps

Four commitments define the project and guide its engineering decisions:

| Pillar | Commitment | Where it stands today |
| --- | --- | --- |
| **Performance** | Fast startup, low memory use, and efficient execution. | [Published native and JVM measurements](#performance) |
| **Predictability** | Stable, consistent behavior that resists regressions. | [Conformance, sanitizer, and regression gates](#development-and-quality) |
| **Portability** | Freedom to run across platforms, architectures, and environments without depending on the JVM. | Linux x86-64 is the tested target; other platforms are **Planned** ([architecture](specs/ARCHITECTURE.md)) |
| **Parity** | Semantic fidelity to Clojure and compatibility with its ecosystem. | [A tested subset with documented limits](#language-and-ecosystem-compatibility) |

The pillars constrain one another: a gain in one should not silently cost
another. In practice, the project **preserves language semantics, measures the
result, and optimizes only when the evidence justifies it**.

> No optimization justifies losing the essence of the language. No advance
> justifies compromising the trust of those who use it.

## Quick start with Docker

If you only want to use the compiler, the container image is the simplest
starting point. You do not need a local Rust toolchain, a C compiler, Java,
or a clone of this repository.

### Get the image

The compiler is published through the
[GitHub Container Registry (GHCR)](https://github.com/EwertonDCSilv/clojure-compiler/pkgs/container/clojure-compiler).

```bash
IMAGE=ghcr.io/ewertondcsilv/clojure-compiler:edge
docker pull "$IMAGE"
docker run --rm "$IMAGE" --help
```

For a repeatable build, select a published version or verified digest instead
of a moving tag.

| Image tag | Purpose |
| --- | --- |
| `edge` | Most recent successfully published build of `master`. |
| `latest` | Highest stable release, once published; does not follow `master`. |
| Git release tag | A specific published release or pre-release. |
| `sha-<full-commit>` | A particular master revision published by the workflow. |
| `@sha256:<digest>` | Pin the exact image content for reproducible selection. |

Tag availability depends on successful publication and package visibility.
See the [container guide](docs/container.md) for the publication policy,
local builds, and authentication details.

### Compile your first program

Create a file named `hello.clj` in a writable directory:

```clojure
(ns hello.core)

(defn -main []
  (println "Hello from native Clojure"))

(-main)
```

From that directory, using a Bash-compatible shell and the `IMAGE` variable above:

```bash
docker run --rm --network none --user "$(id -u):$(id -g)" \
  --mount "type=bind,source=$PWD,target=/work" \
  "$IMAGE" build hello.clj -o hello-native

docker run --rm --network none --user "$(id -u):$(id -g)" \
  --mount "type=bind,source=$PWD,target=/work" \
  --entrypoint /work/hello-native "$IMAGE"
```

Expected output:

```text
Hello from native Clojure
```

The first command writes an executable into your local directory; the second
executes it in the compatible container environment. On a compatible Linux
host, it can also be executed directly as `./hello-native`.

**Platform:** the tested image target is Linux amd64. The image uses Debian
Bookworm and includes the compiler, C toolchain, and linking dependencies.
Executables may depend on glibc and other system libraries; they are not
necessarily statically linked or directly runnable on macOS or Windows.
The native-only image does not include the JDK needed for optional JVM interop.

For additional source directories or resources, mount them in the container
and provide the appropriate CLI paths. If you need to build the image yourself
from a checkout, use `make container-build` and `make container-test`.

## Build and install locally

Use a local build when developing the compiler, running the full verification
suite, or working without containers.

**Prerequisites:** Git, Rust and Cargo (at least Rust 1.97, required by the
vendored Cranelift code generator; 1.97.1 is the validated toolchain), GNU Make, and a
compatible system C compiler available as `cc` or configured through `CC`.
Python 3.9+ is required for repository test tooling. Java is optional for the
JVM oracle, comparative benchmarks, and JVM interop.

```bash
git clone https://github.com/EwertonDCSilv/clojure-compiler.git
cd clojure-compiler

make release
./target/release/clojure-native --help

./target/release/clojure-native build examples/hello.clj -o hello-native
./hello-native
```

On Linux, install the CLI into your local executable directory:

```bash
make install
export PATH="$HOME/.local/bin:$PATH"
clojure-native --help
```

The default destination is `~/.local/bin`. Installation supports `PREFIX`,
`BINDIR`, and `DESTDIR` overrides; it does not automatically change your shell
configuration. See the [usage guide](docs/usage.md) for the complete requirements
and installation options.

## Using the compiler

The CLI exposes distinct execution paths:

| Command | Behavior |
| --- | --- |
| `read FILE` | Parses a source file and prints a deterministic representation of its forms. |
| `eval EXPR` | Evaluates an expression with the bootstrap interpreter. |
| `run FILE` | Executes source using the interpreter, without creating a native executable. |
| `run FILE --main` | Executes the top-level forms and explicitly invokes `-main` afterward. |
| `build FILE [-o OUTPUT]` | Ahead-of-time compiles and links a native executable; without `-o`, the output is named after the source file without its extension. |

From the repository root, with the CLI installed:

```bash
clojure-native read examples/hello.clj
clojure-native eval '(reduce + 0 (range 10))'
clojure-native run examples/demo.clj

clojure-native build examples/hello.clj -o hello-native
./hello-native
```

For a multi-file project, use the entry source file and specify source and
resource roots as needed. For example, given a project with the following
directory structure:

```text
my-app/
├── src/
│   └── my_app/
│       └── main.clj
├── vendor/
└── resources/
```

```bash
clojure-native build src/my_app/main.clj \
  --source-path src \
  --source-path vendor \
  --resource-path resources \
  -o my-app-native
```

Supported local Clojure dependencies are compiled from source, including
reachable namespaces. The tool does not currently provide a general Maven
or deps.edn dependency resolver: make the required source and resource
directories available explicitly.

Advanced options include `--print-build-config` to print the effective build
configuration without building, `--link-report FILE` to inspect runtime-module
selection, `--opt-level none|speed|speed-and-size` for Cranelift optimization,
and `--ir-opt none|safe` for the compiler-owned optimization IR. Both optimization
selectors default to `none`; non-default modes are opt-in and have documented
validation boundaries. Consult [CLI usage](docs/usage.md) and the
[optimization IR specification](specs/OPTIMIZATION_IR_SPEC.md) before selecting them.

## How it works

The compiler has its own language frontend and runtime. It does not translate
Clojure through Java source or use a GraalVM Native Image build as its native
compilation path.

```mermaid
flowchart TD
    S["Clojure source (.clj / supported .cljc)"] --> R["Reader: forms and source spans"]
    R --> I["Bootstrap interpreter"]
    I --> V["eval / run"]
    R --> N["Source dependencies and macro expansion"]
    I -. "Build-time macro evaluation" .-> N
    N --> A["Semantic analysis"]
    A --> C["Cranelift code generation"]
    A -. "Optional IR" .-> O["Verified scalar optimization"]
    O --> C
    C --> B["Native object file"]
    B --> L["System C toolchain and linker"]
    T["Embedded C11 runtime"] --> L
    L --> E["Native executable"]
```

1. The **reader** recognizes Clojure syntax, creates forms, and retains source
   spans for diagnostics.
2. The **expansion and bootstrap** infrastructure resolves supported source
   namespaces and expands macros and derived forms. The bootstrap interpreter
   also supports direct source execution.
3. The **analyzer** resolves bindings, functions, captures, control flow, and
   other language semantics.
4. **Cranelift** lowers analyzed code to native machine code. An optional
   compiler-owned IR optimizes supported scalar regions before lowering.
5. The **system C toolchain** links the generated object with the embedded
   runtime and the platform libraries it needs.

### Runtime and memory model

The native runtime implements the language's values, function calls, collections,
exceptions, I/O, memory management, and host-facing operations. It uses tagged
immediate values and heap objects, persistent data structures, and a precise
non-moving mark-and-sweep collector with shadow-stack rooting.

The default linking path selects runtime modules according to the runtime
symbols the program imports and their dependencies. This lets a small command-line program avoid
linking components such as HTTP, regex, and math libraries when it does not
need them. The module report and runtime inventory make that selection auditable.

The interpreter and AOT engine share parts of core expansion and language
semantics, but they are not yet interchangeable in every case. Bootstrap/AOT
parity is an independently tested engineering objective, especially for macros
that must execute before native code generation.

For the Rust crates, value ABI, runtime boundaries, and verification design,
see [architecture](docs/architecture.md) and the
[compiler pipeline specification](specs/COMPILER_PIPELINE.md).

## Language and ecosystem compatibility

Compatibility is defined by executable behavior, not by the ability to parse
a form or close an implementation issue.

| Area | Implemented scope and boundary |
| --- | --- |
| Language | Reader macros, destructuring, functions, closures, macros, local namespaces, control flow, records, protocols, multimethods, and selected exception behavior. |
| Data and core | Persistent collections, transients, sequence functions (including supported lazy operations), numeric types, metadata, and supported parts of `clojure.core`. |
| Standard libraries | Selected native implementations of namespaces such as `clojure.string`, `clojure.set`, `clojure.walk`, `clojure.zip`, `clojure.edn`, and `clojure.java.io`. |
| System integration | Native paths, files, text and byte streams, process operations, and a growing set of supported JVM-style host classes. |
| HTTP | Native `cljn.pedestal.*` provider with routing, interceptors, request/response handling, and HTTP/1.1 keep-alive. This is not full upstream Pedestal compatibility. |
| Third-party libraries | Source compilation and targeted compatibility checks of upstream libraries; support depends on the exercised functions and dependencies. |

The [library compatibility catalog](https://ewertondcsilv.github.io/clojure-compiler/libraries.html)
records tested upstream versions, exercised namespaces, and blockers. For the
v0.0.6-alpha.1 pre-release it documents 15 libraries whose smoke programs produced
byte-identical output to Clojure/JVM 1.12.5, including rewrite-clj, tools.reader,
test.check, core.unify, data.csv, data.json, and math.combinatorics. A successful
smoke test does not establish full compatibility with the entire library.

### Optional Java interoperability

Supported host classes can be implemented natively without a JVM. When a
program needs Java classes outside that boundary, an opt-in JNI bridge is
available through `--jvm-interop` and `--jvm-classpath CP`.

This mode requires a JDK during the build and access to the JVM shared library
and relevant classpath at runtime; the JVM is loaded on the first Java call.
Without the flag, the native build does not include that bridge.

Natively emulated JDK classes are enabled by default and disabled under
`--jvm-interop`, where the JVM provides the real classes;
`--emulated-jdk-classes` and `--no-emulated-jdk-classes` override that choice.
This is a
deliberate interoperability boundary, not general support for the Java ecosystem
or a requirement for ordinary Clojure programs.

See the [Java boundary ADR](specs/adr/0024-transitive-native-compilation-and-jvm-boundary.md)
and [conformance contracts](specs/conformance/README.md) for implementation
limits.

## Performance

Performance is evaluated with deterministic Clojure workloads, equivalent
outputs, published data, and repeatable measurement procedures. The project
maintains separate algorithm and HTTP suites so that different characteristics
of native execution can be measured.

### Algorithm benchmarks

The published reference of **December 31, 2026**, for compiler
[`68ba56e`](https://github.com/EwertonDCSilv/clojure-compiler/commit/68ba56e6566937a3af68aa32eee8220288410f3e),
contains 98 workloads and 980 matching checksum comparisons. The native side
was measured in ten rounds at scale 25; the JVM measurements were reused from
the reference `12dc182` (Clojure 1.12.5, OpenJDK 21).
The environment was an AMD Ryzen 5 8600G running Linux, using default
Cranelift and compiler IR optimization selectors (`none`).

| Suite | Cases | Wall time, Native / JVM | CPU time, Native / JVM | Median peak RSS, Native / JVM |
| --- | ---: | ---: | ---: | ---: |
| Cracking the Coding Interview | 60 | 1.77 / 22.39 s | 1.72 / 47.78 s | 2.0 / 120.1 MiB |
| Cormen / CLRS | 30 | 5.40 / 16.20 s | 5.36 / 30.45 s | 5.0 / 273.0 MiB |
| Exercism | 8 | 5.77 / 8.16 s | 5.75 / 11.88 s | 5.0 / 428.9 MiB |

Wall and CPU times are suite totals based on per-case medians; memory is the
median of the per-process peak RSS values. Execution time includes process
startup and is not a measure of steady-state JVM throughput alone.

See the [benchmark catalog](benchmarks/README.md), [measurement provenance](benchmarks/results/native-jvm-metadata.json),
and [interactive benchmark dashboard](https://ewertondcsilv.github.io/clojure-compiler/)
for individual workloads, profiles, and limitations.

### Native HTTP

The [Protobuf server-driven UI benchmark](benchmarks/http/protobuf-ui/README.md)
compares a native HTTP implementation with the JVM reference running the same
application source. An equivalence gate checks response status, compared headers,
and response bytes before timing.

Published results for the same compiler revision, with 32 persistent
connections (median of five rounds, loopback, native `speed`/`safe` profile,
JVM reference reused from `12dc182`):

| Metric | Native | JVM reference |
| --- | ---: | ---: |
| Throughput | 157,660 req/s | 35,061 req/s |
| P99 latency | 0.39 ms | 2.19 ms |
| CPU per request | 6.3 µs | 40.8 µs |
| Peak anonymous memory | 3.6 MiB | 164.3 MiB |

These are workload-specific, controlled measurements, not general claims about
Clojure/JVM, production HTTP capacity, or the superiority of one runtime in all
scenarios.

## Development and quality

The project is organized around specifications, executable conformance cases,
differential testing, runtime sanitizers, and regression gates.

At the [December 31, 2026 pre-release validation](docs/SNAPSHOT.md), the candidate
`68ba56e` passed the documented gate with:

- **1,660 active conformance cases passed** out of 1,706 catalogued cases
  (28 expected failures and 18 pending).
- **124/129 reader scenarios (96.12%)** with active native evidence.
- **113/129 reader scenarios (87.60%)** with strict equality against the
  Clojure 1.12.5 JVM oracle.

These numbers measure different scopes. Reader coverage is not total language
compatibility, and a passing pre-release gate is not a production-readiness
certification.

Common commands, from the repository root:

```bash
make help                  # Discover available targets
make quality               # Formatting, linting, documentation and tests
make coverage              # Coverage gates
make compatibility         # Executable A–E compatibility matrix
make reader-syntax-coverage
make test-runtime-sanitize # Native runtime sanitizers
make parity-baseline-check # Check bootstrap versus AOT parity baseline
make benchmarks            # Native deterministic workloads
make benchmarks-compare    # Native versus Clojure/JVM comparison
```

Conformance verification runs offline by default. The JVM oracle is a separate
reference operation using pinned artifacts. See the
[testing strategy](specs/TESTING_STRATEGY.md), [conformance suite](specs/conformance/README.md),
and [reader coverage methodology](specs/conformance/READER_SYNTAX_COVERAGE.md).

The project uses `pre-release` for integration and `master` for promoted
changes. Follow the [contribution guide](CONTRIBUTING.md) for validation,
branching, and review requirements.

## Project direction

The next stages of the project focus on deepening the compiler rather than
simply increasing the number of forms it accepts:

- **Semantic parity:** align bootstrap interpretation, macro evaluation,
  native execution, and the Clojure/JVM reference.
- **Ecosystem adoption:** expand verified source-level library compatibility
  and reduce the blockers for real applications.
- **Runtime efficiency:** reduce allocations, garbage collection overhead,
  startup cost, and unnecessary linked code through measured changes.
- **Compiler optimization:** extend the verified IR and native lowering while
  preserving observable behavior and guarding against regressions.
- **Network services:** evolve the native HTTP provider, I/O, concurrency, and
  upstream Pedestal integration.
- **Distribution:** improve versioned compiler releases, container publication,
  and the operational experience of users who only need the tool.

These are development priorities, not commitments that every feature has been
delivered. Track the [specifications](specs/README.md), [Pedestal roadmap](specs/ROADMAP_PEDESTAL.md),
and [issues](https://github.com/EwertonDCSilv/clojure-compiler/issues) for precise
scope and status.

## Documentation

| Start here | What you will find |
| --- | --- |
| [Usage guide](docs/usage.md) | CLI, installation, project inputs, and Makefile targets. |
| [Container guide](docs/container.md) | Image contract, tags, publication, and local verification. |
| [Architecture](docs/architecture.md) | Compiler components, runtime, GC, and pipeline. |
| [Audited snapshot](docs/SNAPSHOT.md) | Current evidence and measured revisions. |
| [Specifications and ADRs](specs/README.md) | Language contracts, technical decisions, and planned work. |
| [Conformance](specs/conformance/README.md) | Executable compatibility inventory and methodology. |
| [Benchmarks](benchmarks/README.md) | Workloads, data, and reproduction methodology. |
| [Changelog](CHANGELOG.md) | Changes by release and unreleased work. |

The repository separates compiler implementation (`src/compiler/`), native
Clojure namespaces (`src/stdlib/`), usage examples (`examples/`), tests
(`tests/`), and engineering evidence (`benchmarks/`, `specs/`, `docs/`).

## Contributing

Contributions to correctness, compatibility, compiler architecture, runtime
performance, testing, and documentation are welcome. Start with
[CONTRIBUTING.md](CONTRIBUTING.md) and consult the relevant specification and
tests before proposing a change. Changes should include reproducible evidence
and maintain the project's compatibility and regression contracts.

To report a problem, open a [GitHub issue](https://github.com/EwertonDCSilv/clojure-compiler/issues)
with the compiler revision, operating system, architecture, command, minimal
Clojure source, and expected versus observed behavior.
