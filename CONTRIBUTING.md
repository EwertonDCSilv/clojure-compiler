# Contributing to clojure-compiler

Thank you for helping build a native Clojure compiler. Contributions to language
compatibility, compiler architecture, runtime correctness, test infrastructure,
performance, documentation, and ecosystem integration are welcome.

The repository is named `clojure-compiler`; its CLI is `clojure-native`. It is an
experimental Rust, Cranelift, C11, and Clojure project that interprets and
AOT-compiles a documented subset of Clojure. Native builds do not require a JVM.
Java interoperability is an explicit, opt-in boundary, not a prerequisite for
ordinary native compilation. The project is not yet production-ready.

Correctness precedes optimization. Executable contracts, reproducible evidence,
small reviewable changes, and explicit compatibility boundaries govern delivery.
These expectations apply to human and AI-assisted contributions alike.

## 1. Start here

| Reference | Purpose |
| --- | --- |
| [README](README.md) | Project overview, build, and usage |
| [Documentation index](docs/README.md) | Documentation map and source-of-truth policy |
| [Architecture](docs/architecture.md) | Compiler pipeline, runtime, and GC |
| [Specifications and ADRs](specs/README.md) | Language and architecture contracts |
| [Testing strategy](specs/TESTING_STRATEGY.md) | Test layers and validation policy |
| [Conformance contract](specs/conformance/README.md) | Executable compatibility levels A–E |
| [Reader syntax coverage](specs/conformance/READER_SYNTAX_COVERAGE.md) | Frozen Clojure reader inventory and JVM parity |
| [Benchmark catalog](benchmarks/README.md) | Performance workloads and measurement methodology |
| [Agent instructions](AGENTS.md) | Shared rules and workflows for AI-assisted work |
| [Changelog](CHANGELOG.md) | Unreleased and released changes |

Read the relevant specification, ADR, implementation, callers, and tests before
changing a subsystem. Specifications define intended contracts; code and
executable evidence establish what is actually implemented. Proposed ADRs and
closed issues alone do not establish support. Mark future behavior as **Planned**.
Use the current reports rather than copying compatibility counts or benchmark
figures from historical snapshots into new documentation.

## 2. Development environment

Use a supported host with Rust and Cargo compatible with `Cargo.lock`, GNU Make,
a GCC- or Clang-compatible C compiler, ripgrep (`rg`), and Python 3.9 or newer.
The quality, coverage, compatibility, benchmark and sanitizer CI jobs currently
use Rust 1.97.1, aligned with the compiler image. Check the workflow and lockfile
when updating toolchain requirements. Install `rustfmt` and Clippy. Coverage also
requires `cargo-llvm-cov` and `llvm-tools-preview`.

The default Linux x86_64 Clojure lint setup installs a checksum-pinned `clj-kondo`.
On other platforms, place it on `PATH` or set `CLJ_KONDO_BIN`. Set `CC` to choose
the C compiler. Benchmark runs require GNU `time` at `/usr/bin/time`; sanitizer
and libFuzzer targets require the corresponding supported compiler tooling.
A JDK is needed for the optional JVM oracle, Native × JVM benchmarks, and JVM
bridge development. The reference Clojure version is 1.12.5; the benchmark
reference uses Java 21. Feature delivery additionally requires an authenticated
`gh` session with Projects v2 read access.

```bash
git clone https://github.com/EwertonDCSilv/clojure-compiler.git
cd clojure-compiler
git switch pre-release
git pull --ff-only
make hooks-install
make help
make release
./target/release/clojure-native --help
./target/release/clojure-native build examples/hello.clj -o target/hello-native
./target/hello-native
```

Fork the repository if you do not have write access. Fetch the canonical
repository and base your work on its current `pre-release`, not a stale fork.
The hook installer sets the local `core.hooksPath` to `.githooks`; it refuses to
replace another hook directory unless `scripts/install-git-hooks.sh --force`
is explicitly requested. The hooks are Bash scripts, not the Python `pre-commit`
package. Do not bypass them or modify global configuration to satisfy a check.

Use `make temp` to create the ignored `temp/` directory for local worktrees,
logs, and investigation artifacts. It avoids filling a small `/tmp` tmpfs.
`make clean-temp` removes its contents and prunes worktrees that lived there;
inspect them before cleaning. Keep generated build and report output under
ignored directories, and preserve unrelated tracked and untracked work.

## 3. Architecture and contribution boundaries

The workspace keeps each compiler phase responsible for its own contracts.

| Area | Location under `src/compiler/` | Responsibility |
| --- | --- | --- |
| Source infrastructure | `clojure-span`, `clojure-diagnostics`, `clojure-syntax` | Spans, diagnostics, syntax representations |
| Reader | `clojure-reader` | Forms, literals, reader macros, source context and diagnostics |
| Bootstrap | `clojure-interp`, `clojure-value` | Interpreter, build-time evaluation and values |
| Semantic analysis | `clojure-analyzer` | Resolution, expansion/lowering and language semantics |
| Intermediate representation | `clojure-ir` | Compiler-owned IR and verified optimizations |
| Native backend | `clojure-codegen` | Cranelift, native ABI, embedded C runtime and GC |
| CLI and integration | `clojure-native-cli` | Read/eval/run/build, source loading and native linking |
| Test infrastructure | `clojure-test-support` | Executable conformance and reporting |

Additional areas include `src/stdlib/` (compiler-owned Clojure namespaces),
`tests/conformance/` (executable contracts), `tests/upstream/` (pinned upstream
sources), `benchmarks/` (deterministic workloads), `config/` (quality baselines),
`scripts/` (automation), and `specs/` (contracts and ADRs).

Keep dependency direction acyclic and aligned with reader → analyzer → IR →
codegen. Do not introduce application-specific shortcuts into compiler phases.
Separate pure decisions from effects, and use the narrowest visibility. New
language behavior should be reusable across programs, not just one fixture or
benchmark. Preserve supported source and diagnostic behavior across the pipeline.

### Active contribution areas

- Reader and language compatibility: literals, tagged literals, namespace
  resolution, macro expansion, special forms, diagnostics, and resource limits.
- Semantic compatibility: functions, collections, numeric behavior, records,
  protocols, types, exceptions, and compiled standard-library contracts.
- Ecosystem compatibility: original upstream Clojure sources, native host
  contracts, Pedestal and Ring dependencies, and native HTTP integration.
- Runtime correctness: object representation, memory ownership, rooting,
  exceptions, native I/O, parser hardening, and the Rust/C ABI.
- Performance: verified IR transformations, code generation, runtime allocation,
  and reproducible native and JVM comparisons.

Recent integrated work includes the pinned official Clojure reader tests,
negative JVM oracle support, reader nesting limits, compiled data readers,
runtime EDN tagged literals, namespace-map round trips, and the supported
subsets of `letfn*`, `case*`, `reify*`, `deftype`, and `deftype*`. These are
incremental deliveries, not claims of complete Clojure or Java compatibility.
Consult the [changelog](CHANGELOG.md) and executable fixtures for their precise
scope and remaining gaps.

### Native execution and the JVM boundary

Prefer compiling supported Clojure source natively. Keep the native host-class
registry ([ADR-0021](specs/adr/0021-native-host-class-registry.md)) distinct from
the generic, opt-in JVM bridge. The `--jvm-interop` build option requires a JDK;
the generated program loads `libjvm` on its first bridged Java call.
`--jvm-classpath CP` records the classpath for third-party classes. Builds without
the option do not embed the bridge.

Read [ADR-0024](specs/adr/0024-transitive-native-compilation-and-jvm-boundary.md)
before expanding this boundary. Its broader transitive dependency and resolution
strategy is proposed; do not treat the entire ADR as delivered. Do not silently
replace native execution with a JVM fallback. Test bridge behavior with
`make test-jvm-bridge` (JDK required), and preserve the ordinary native path.

## 4. Issues, Roadmap, and branches

Check the [issue tracker](https://github.com/EwertonDCSilv/clojure-compiler/issues)
and [public Roadmap](https://github.com/users/EwertonDCSilv/projects/2) for existing
work before starting. Follow the [issue-triage skill](.claude/skills/issue-triage/SKILL.md).
Every new issue must belong to an existing epic through a native GitHub sub-issue
relationship. A parent number mentioned in the body is not a relationship.
Verify the hierarchy; if there is no suitable epic, ask the maintainer before
creating the issue.

### Feature workflow

1. Register an open, scoped issue under its owning epic with clear acceptance criteria.
2. Add it to the public Roadmap and assign a numeric `Story points` estimate of at
   most 8.
3. Before creating a feature branch or editing files, run
   `make agent-feature-guard ISSUE=<issue-number>`.
4. Branch from current `pre-release` using `feature/<issue-number>-<semantic-description>`.
5. Implement only the agreed scope; update the issue and Roadmap before widening it.
6. Run the appropriate gates, update the changelog, and open a PR to `pre-release`.
7. Merge through that PR, never through direct pushes to integration branches.

For example, after the issue and Roadmap prerequisites are met:

```bash
git switch pre-release
git pull --ff-only
make agent-feature-guard ISSUE=8
git switch -c feature/8-pedestal-syntax-support
```

Use lowercase kebab case. The issue guard and hooks fail closed: missing estimates,
estimates above 8, epic/roll-up issues, or unsuccessful Project lookups block
feature work. Refine epics into independently deliverable sub-issues first.
Do not reclassify new compiler/runtime capability as maintenance to evade the guard.
Fixes, docs, maintenance, release, and investigation work follow their established
branch workflow; they also require a scoped PR.

### Integration and promotion

```text
feature/* ─┐
fix/*     ─┤
tidy/*    ─┼─ pull request → pre-release ─ promotion PR → master
docs/*    ─┤
other work─┘
```

Every ordinary PR targets `pre-release`, including fixes, documentation,
maintenance and dependency updates. Only a promotion PR from `pre-release`
may target `master`. GitHub closes `Closes #<issue>` references when the change
reaches the default branch, `master`, not when it first merges into `pre-release`.
Do not manually close an issue merely because its integration PR was merged.

## 5. Tidy First and test-driven development

Classify a change before editing. A tidy preserves behavior and prepares a later
change; follow the [Tidy First policy](.claude/skills/tidy-first/references/TIDY_FIRST.md).
Use a separate `tidy/<issue-number>-<semantic-description>` branch and PR. Run
identical focused characterization or structural checks before and after the
edit, and merge the tidy before branching the behavior change from refreshed
`pre-release`. Preserve generated artifacts where possible; otherwise use the
applicable performance comparison. If any observable contract, diagnostic,
fixture, snapshot, checksum, ABI, GC behavior or benchmark expectation changes,
reclassify the work as behavioral. Never combine a tidy and behavior change in
one PR or use a tidy to bypass another gate.

All behavior changes follow [Red–Green–Refactor](.claude/skills/compiler-tdd/references/TDD_WORKFLOW.md):

1. **Red:** add the smallest failing regression or feature test. Execute it and
   verify that it fails for the intended reason.
2. **Green:** make the smallest complete production change that passes the test.
3. **Refactor:** improve the structure and documentation while focused and adjacent
   tests remain green.
4. **Integrate:** add the appropriate native E2E or conformance contract and run
   broader subsystem gates.

Documentation-only changes, test infrastructure, and behavior-preserving tidies
need no artificial red test. Use the closest structural, characterization, or lint
check before and after instead. Record the exception in the PR.

Do not weaken assertions, delete regressions, bless snapshots, change fixture
checksums, or demote active cases merely to turn a failure into a pass.

## 6. Language and code-quality requirements

The language rules in [AGENTS.md](AGENTS.md) apply to every new or modified function.
The following is a summary; the scoped rules define the full requirements.

| Language | Function body target | PR justification threshold | Parameters | Nesting |
| --- | ---: | ---: | ---: | ---: |
| [Rust](.claude/rules/rust-code.md) | 40 lines | Above 60 lines | At most 5 | At most 3 levels |
| [C](.claude/rules/c-code.md) | 40 lines | Above 60 lines | At most 5 | At most 3 levels |
| [Clojure](.claude/rules/clojure-code.md) | 20 lines | Above 35 lines | At most 4 positional | At most 3 levels |

Split by responsibility rather than compressing source to meet a limit. The
threshold applies to new functions and existing functions growing past it.
Do not grow grandfathered modules beyond their recorded allowances.

### Rust

- Keep `cargo fmt` output unchanged and introduce no Clippy warnings.
- Use private helpers and domain types; preserve acyclic crate dependencies.
- Use `Result` for recoverable failures; justify production panics or unchecked
  operations with `INVARIANT:` comments. Keep `unsafe` narrow, with `SAFETY:`
  comments, and document `unsafe fn` contracts in `# Safety` sections.
- Target production modules of at most 400 lines (800 hard limit for new code),
  and `lib.rs`/`main.rs` facades of at most 250 lines (500 limit), per ADR-0012.
- Place unit tests under `src/compiler/<crate>/tests/unit/<module>/mod.rs`, using
  the existing `#[cfg(test)]` and `#[path]` pattern to preserve private access.
  Keep integration and process tests at crate test boundaries.

### C runtime

- Preserve C11 compatibility and the public `cljn_*` ABI; warnings are defects.
- Runtime fragments remain a single translation unit in a fixed order. When
  moving fragments, update `runtime_all.c`, the `embed_runtime_modules!`
  invocation, and the runtime README consistently.
- Target at most 500 lines per fragment; when materially changing fragments
  above 800 lines, split by responsibility in a preceding tidy.
- Root every heap `Value` live across allocation or a safepoint. Balance root
  pushes and pops, including normal failure paths; account for exception unwind.
- Document allocation, ownership, resource release, failure behavior, and ABI.
  Check allocation/syscall results, buffer arithmetic and pointer assumptions.
- Keep private helpers `static` and subsystem-prefixed. Test new ABI entries
  in the C harnesses, plus native E2E cases when reached from generated code.
- Run normal and GC-stress checks, sanitizers, and the relevant fuzzers for
  externally exposed parsers. Read [runtime safety](.claude/rules/runtime-safety.md).

### Clojure

- Introduce no `clj-kondo` warnings in maintained sources.
- Keep namespace responsibilities focused and isolate effects. Target 400 lines
  per namespace; justify a new file above 600 lines in the PR.
- Document public and bootstrap functions, supported arities, evaluation strategy,
  failure semantics, limits and observable JVM differences. Document private
  helpers as required by the language rule.
- Keep the interpreter and compiled bootstrap cores aligned or explicitly document
  differences. Add executable conformance evidence for new supported behavior.
- Do not lint deliberately malformed fixtures as ordinary source or rewrite pinned
  upstream files to make them compile.

## 7. Compatibility and differential evidence

The executable suite in [tests/conformance](tests/conformance/) is organized into
five levels. Its contract is maintained in [specs/conformance](specs/conformance/README.md).

| Level | Scope |
| --- | --- |
| A | Reader syntax, trivia, metadata, reader macros and diagnostics |
| B | Native semantics, errors, GC stress and process behavior |
| C | Compiled core, standard library and native I/O |
| D | Pure libraries and external concept exemplars |
| E | Standalone applications and ecosystem integration |

Each case has a versioned `case.toml`, source input and relevant expectations.
An `active` case must match its expectation. An `xfail` case must fail for its
specified reason; investigate unexpected passes and promote supported behavior.
A `pending` case is inventoried and validated but not executed. Preserve fixture
bytes, integrity checks and intentional differences.

```bash
make compatibility
make compatibility-list CONFORMANCE_ARGS="--level A --status active"
make compatibility-list CONFORMANCE_ARGS="--namespace clojure.core"
make reader-syntax-coverage
make compatibility-oracle
```

The native `make compatibility` gate is offline and does not require a JVM.
The optional manual oracle uses pinned Clojure/JVM 1.12.5. Use it for applicable
new cases, including negative cases: the JVM must reject a build-error input
in the phase corresponding to the native reader or compilation diagnostic.
Do not claim byte-identical diagnostics when the contract compares rejection phases.

Use `oracle = "equal"` only for the applicable parity contract; declare
`expected-diff` when the observable difference is intentional and document why.
Use `not-applicable` when the case has no corresponding oracle contract. Keep
normal, boundary, alternate input and error coverage; add invalid-arity coverage
for supported core functions as required by the conformance policy.

### Reader coverage is not test count

The frozen Clojure 1.12.5 catalog has 46 capabilities and 129 applicable
normal/boundary/error scenarios. It reports traceability, native support, and
strict JVM parity independently. A scenario without fixtures remains a gap;
`expected-diff`, `xfail`, and `pending` do not count as strict parity. Multiple
fixtures do not increase the weight of one scenario. Do not modify the denominator
to make a metric improve.

Read `target/conformance/report.json`, `report-summary.txt`, and
`reader-syntax-coverage.{json,txt}` under `target/conformance/` after execution.
Report actual counts and parity deltas from the tested revision. The reader
metric is not full-language or ecosystem compatibility.

### Upstream compatibility

Preserve the pinned original Clojure, Pedestal and Exercism sources, their
manifests, checksums, and licenses. Changes to a pinned revision must follow the
[dependency-update rule](.claude/rules/dependency-updates.md) and update the
relevant provenance and integrity expectations. Do not patch upstream sources to
conceal compiler limitations.

Use `make pedestal-upstream-check`, `make pedestal-upstream-audit` and
`make exercism-compatibility` as appropriate. The offline Pedestal corpus auditor
runs in `make test` using Python's standard library. Regenerating its resolved
reference inventory is a separate manual JVM operation. See the
[Pinned Pedestal corpus](tests/upstream/pedestal/0.8.2-beta-10/README.md) and
[Pedestal roadmap](specs/ROADMAP_PEDESTAL.md). Record whether each source reads,
builds, and executes; a successful read alone does not prove application support.

## 8. Fuzzing, memory safety, and runtime verification

```bash
make test-runtime
make test-runtime-sanitize
make fuzz-reader FUZZ_ITERATIONS=300000 FUZZ_SEED=0xc10e5eed89
make fuzz-runtime-reader FUZZ_SECONDS=60
make fuzz-http FUZZ_SECONDS=60
make test-jvm-bridge
```

The Rust reader fuzzer mixes grammar-generated forms with mutations of level-A
fixtures. It verifies no panics, bounded execution, valid UTF-8 span boundaries,
and consistency between `FormReader` and `read_all`. Its default iteration count
and seed are defined in the Makefile; ordinary Rust tests also run a fixed-seed
sample and replay the versioned regression corpus in `tests/fuzz-corpus/`.

On a failure, save the failing seed and input, reproduce with
`make fuzz-reader FUZZ_SEED=<reported-seed> FUZZ_ITERATIONS=1`, minimize the
counterexample, and add a regression. The C runtime reader and HTTP fuzzers use
libFuzzer with ASan/UBSan. Runtime reader fuzzing includes invalid UTF-8 bytes;
the Rust reader accepts `&str`, with invalid byte input rejected by source loading.
Record seeds, arguments, revision, toolchain, and resulting artifacts.

Run ASan and UBSan for changes involving allocation, pointers, rooting, ABI,
exceptions, I/O or native parsers. Use `CLJN_GC_STRESS=1` for relevant executions
to exercise collection at each allocation. JVM bridge changes must also pass
`make test-jvm-bridge`, which runs the strict C bridge harness and its native CLI
E2E tests. Do not treat reader fuzzing as full-pipeline semantic differential
fuzzing. Any extension to end-to-end grammar generation and differential execution
must have its own tracked contract and reproducible evidence.

## 9. Local gates and CI

Start with the narrowest relevant test, for example `cargo test -p clojure-reader`.
Then run the full gates required by the affected subsystem. The Makefile and
[CI workflow](.github/workflows/ci.yml) are the executable sources of truth.

| Command | Purpose |
| --- | --- |
| `make pre-commit` | All local pre-commit checks |
| `make pre-push` | Quality and runtime sanitizers |
| `make quality` | Formatting, docs, lint and tests |
| `make docs-check` | Structural Rust/C documentation requirements and Rust docs |
| `make coverage` | Coverage reports, baselines and changed-line gate |
| `make compatibility` | Offline A–E conformance and reader catalog validation |
| `make benchmarks` | Native benchmark checksums and measurements |
| `make benchmarks-ci` | CI algorithm benchmark checksums |
| `make all` | Quality, coverage, compatibility and benchmarks |
| `make ci` | Quality, coverage, CI benchmarks and compatibility |

The staged pre-commit hook checks conflict markers, trailing whitespace, final
newlines and shell executable modes; changed language paths select Rustfmt and
Clippy, strict C11 syntax checks, `clj-kondo`, or `bash -n`. Individual entry points
are `make lint-files`, `make lint-rust`, `make lint-c`, and `make lint-clojure`.
Exact fixtures, binary expectations and pinned upstream sources are excluded from
whitespace normalization where their bytes form part of the contract. Conflict
markers and manifest integrity remain blocking.

Language tools inspect the working tree. Review partially staged files to ensure
that the code tested is the code committed. CI independently runs quality,
coverage, conformance, benchmark checksum, and sanitizer/hardening jobs, including
HTTP lifecycle tests and the reader, runtime-reader and HTTP fuzzers.
`make ci` is not a substitute for every separate CI security job.

### Coverage and documentation gates

`make coverage` writes reports under `target/coverage/`. The versioned
[coverage baseline](config/coverage-baseline.json) ratchets recorded metrics;
new or changed executable Rust lines require at least 90% coverage. Non-executable
lines are excluded. Module-group coverage uses summed covered/total counts, not
averages of percentages. The gate needs complete Git history to determine the
merge base with `origin/master`. Review and explain intentional baseline changes;
never lower a baseline just to obtain a pass.

`make lint-files` enforces gradual Rust file-size limits with the
[versioned baseline](config/rust-file-size-baseline.json) and ADR-0012.
Grandfathered files cannot grow beyond their recorded limit silently.
`make docs-check` fails closed if ripgrep or Rust/C source discovery fails.
`make test-ci-docs-prerequisites` verifies this contract without building the
workspace. `make test-container-publish` checks isolation from hook-exported Git
environment variables; `make test-pre-release-check` covers release-check tooling.

The conformance CLI integration test is available independently:

```bash
cargo test -p clojure-test-support --test cli
```

Report skipped checks, environment limitations and pre-existing failures separately
from failures introduced by a contribution. Never claim an unexecuted gate passed.

## 10. Performance, benchmarks, and release promotion

Read the [performance rule](.claude/rules/performance.md), the affected ADR,
[IR specification](specs/OPTIMIZATION_IR_SPEC.md), and the
[benchmark catalog](benchmarks/README.md) before optimizing.

Correctness is a prerequisite for timing. Keep workloads, expected checksums,
compiler profiles, hardware conditions, and measurement methods comparable.
The algorithm catalog contains 98 workloads across Cracking, Cormen, and
Exercism; these are distinct from the broader compatibility corpora.

```bash
make benchmarks
make benchmarks-compare
make benchmarks-cormen-ir
```

For native A/B work, use `benchmarks/cormen/compare-ir.sh` with separately built
control and candidate compilers or explicit IR profiles. Follow the owning ADR's
admission thresholds, scale and repetitions; the usual Cormen gate uses at least
seven alternating pairs at scale 25. Report wall time, CPU time, peak RSS,
dispersion, and aggregate, chapter, and per-case results. A checksum pass alone
or a single fast measurement is not evidence of a performance improvement.
Preserve the distinction between default, opt-in `safe`, and experimental IR
profiles. Promote an optimization only after its admission gate passes.

The native HTTP workloads are separate from algorithm benchmarks. Validate
response semantics, payload size, errors, concurrency, latency distribution,
throughput, duration, and resource usage under comparable conditions; record
compiler and server revisions. Use the applicable HTTP benchmark methodology
linked from the project benchmark catalog. Do not generalize a local workload
into a universal server ranking or production-readiness claim.

### Release evidence

```bash
make pre-release-check
```

The release-check driver runs quality, runtime sanitizers, compatibility and
native benchmark checks, evaluates Exercism compatibility, and measures Native
× JVM and HTTP workloads against the reference. Its publication contract uses
ten rounds; it supports `--check-jobs` and `--benchmark-cpus` for parallel
validation and CPU-pinned diagnostic workloads. See
[`scripts/pre-release-check.py`](scripts/pre-release-check.py) for the current
options and acceptance logic.

Inspect the resulting evidence and verdict before opening the promotion PR.
Run separately required coverage and CI gates; do not treat the release-check
script as a substitute for them. Skipped workloads, forced publication,
relaxed tolerances, or mismatched environments must not be presented as a
normal passing release gate. Investigations should retain their own output;
publish only when authorized. Use `make benchmark-page-refresh`,
`make http-benchmark-page-refresh`, and the chart targets according to their
publication contracts. Preserve measurement provenance and the compiler commit
used to generate each report.

For image changes, validate `make container-build container-test`. Keep the
Dockerfile, toolchain, CI workflow and dependency pins aligned. Describe actual
publication status, not planned distribution channels.

## 11. AI-assisted contributions

[AGENTS.md](AGENTS.md) is the common authority for repository-local agent
configuration. Scoped rules live in `.claude/rules/`; reusable skills live in
`.claude/skills/`. Tool-specific adapters must not maintain divergent policies.

| Assistant | Entry point |
| --- | --- |
| Codex | `AGENTS.md` and `.agents/skills/` |
| Claude | `CLAUDE.md` imports `AGENTS.md`; `.claude/skills/` |
| Cursor | `.cursor/rules/compiler-documentation-and-tdd.mdc` |
| GitHub Copilot | `.github/copilot-instructions.md` |

Maintain skills once under `.claude/skills/`; `.agents/skills/` contains relative
symlinks to the same sources. Keep symlinks enabled and read the applicable
`SKILL.md` and scoped rules even if automatic discovery does not work.

| Skill | When to use |
| --- | --- |
| [compiler-tdd](.claude/skills/compiler-tdd/SKILL.md) | Compiler, runtime, CLI and stdlib behavior |
| [runtime-gc-safety](.claude/skills/runtime-gc-safety/SKILL.md) | Roots, allocation, ABI, unwind and ownership |
| [compiler-documentation](.claude/skills/compiler-documentation/SKILL.md) | Technical contracts, docs and comments |
| [compiler-performance](.claude/skills/compiler-performance/SKILL.md) | Optimization and generated-code performance |
| [dependency-updates](.claude/skills/dependency-updates/SKILL.md) | Dependencies, toolchain and external corpus pins |
| [issue-triage](.claude/skills/issue-triage/SKILL.md) | Native sub-issue hierarchy and project organization |
| [tidy-first](.claude/skills/tidy-first/SKILL.md) | Structural classification and preparatory refactors |

Repository instructions and skills do not install global settings, models,
credentials, or permission overrides. After a configuration change, start a new
agent session and inspect skill discovery in the intended client. Repository
checks validate files and links, not every assistant's behavior.

AI-assisted work must preserve unrelated changes, inspect source contracts before
editing, stay within the authorized issue scope, and report actual validation
results. Generated code must satisfy the same correctness, review and licensing
requirements as handwritten code. Do not expose credentials or unrelated private
material in code, fixtures, logs, documentation or PR descriptions.

## 12. Documentation and changelog

Follow the [documentation style](.claude/skills/compiler-documentation/references/DOCUMENTATION_STYLE.md).
Write technical docs, code comments, docstrings and wiki content in concise
English. Preserve Portuguese user-facing diagnostics, CLI messages and snapshot
output verbatim. Issues and PRs may be written in Portuguese.

- Rust crates and modules start with `//!`; public items, fields, and variants
  use `///`. Document errors, panics, safety and examples when applicable.
- C fragments have subsystem headers and immediate contract comments for
  exported `cljn_*` functions, plus non-trivial private helpers as required.
- Clojure namespaces and definitions document their actual supported contracts.
- Use `INVARIANT:`, `SAFETY:`, `ABI:`, and `GC:` markers where appropriate;
  identify both sides of cross-language contracts.
- Update the documentation, specification and fixtures affected by a contract
  change in the same delivery. Never edit generated `target/doc` output or
  reformat byte-exact sources and fixtures.

Every change intended for commit updates the appropriate category in
[CHANGELOG.md](CHANGELOG.md) under `Unreleased`: Added, Changed, Deprecated,
Removed, Fixed, Security, or Performance. Keep entries relevant to users and
contributors. Release preparation moves entries to a dated version section
without rewriting historical releases. Changelog-only and release-bookkeeping
changes do not require self-referential entries. The staged hook enforces the
policy.

## 13. Pull requests and review

Use the [pull request template](.github/PULL_REQUEST_TEMPLATE.md), retain its
issue, scope, classification, validation, and TDD sections, and link the owning
issue. AI agents open feature PRs as drafts unless the maintainer explicitly
requests ready-for-review status.

For scoped AI-assisted delivery, follow the established title convention:
`#<issue>: <behavior> (<measurable result>)`. Omit the parenthesized metric if
no truthful concise result exists. Begin the body with the delivery slice and
parent issue where applicable, include runtime/functions and result sections,
report exact fixtures and validation evidence, and use `Closes #<issue>`.
Do not add, remove, or invent labels unless explicitly requested.

Before requesting review, verify that:

- [ ] The PR targets `pre-release`, or is the authorized promotion to `master`.
- [ ] The issue, epic hierarchy, estimate, and feature guard are satisfied where applicable.
- [ ] The diff contains one coherent delivery; tidy and behavioral work are separate.
- [ ] The failing-first test and passing implementation are documented, or the TDD exception is justified.
- [ ] Relevant conformance cases, diagnostic contracts and upstream integrity are preserved.
- [ ] Runtime/ABI/GC changes have safety comments, harnesses and appropriate sanitizer evidence.
- [ ] Performance claims are backed by the correct comparison and provenance.
- [ ] `make pre-commit` and `make pre-push` ran; additional relevant gates are recorded.
- [ ] Documentation and `Unreleased` changelog entries are synchronized.
- [ ] Skipped checks, environment limitations and existing failures are explicitly disclosed.
- [ ] Unrelated files, generated artifacts, secrets and private data are absent from the patch.

Reviewers should flag weakened tests, hidden conformance regressions, undocumented
ABI changes, unrooted live values, unjustified function-size exceptions, stale
contracts, and unsupported performance or compatibility claims. Prefer small,
independently verifiable patches and specific commit messages. Contributions are
subject to the repository's MIT OR Apache-2.0 licensing terms; preserve upstream
licenses and attribution in imported material.

The objective is a compiler whose supported behavior can be demonstrated by
executable evidence, whose architecture remains maintainable, and whose
performance claims are reproducible at the exact revision being delivered.
