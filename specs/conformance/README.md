# Executable Clojure conformance suite

[Project README](../../README.md) ·
[Documentation](../../docs/README.md) ·
[Specification index](../README.md) ·
[Reader syntax coverage](READER_SYNTAX_COVERAGE.md)

The executable fixtures live in [`tests/conformance/`](../../tests/conformance), while
this document records their contract and maintenance policy. The suite classifies the
compiler's current behavior by compatibility levels A–E from
[`COMPATIBILITY_SPEC.md`](../COMPATIBILITY_SPEC.md). Classification follows the code
that is executable today, rather than aspirational scope documents.

Current inventory: **1706 cases** — 1660 active, 28 expected failures, and 18 pending.
The full native gate passed on candidate commit `68ba56e6` on 2026-12-31 (UTC),
with no failed cases or unexpected passes.
Issue #13 promotes regex recognition and EOF contracts, with typed opaque patterns
and four focused boundary/engine cases. The dedicated JVM oracle records deferred
pattern validation explicitly. Issue #11 delivers syntax quote and resolver consumers;
general native template execution remains separate.
Issue #10 adds two auto-keyword cases and promotes four existing cases, including
context/alias evidence. Its eligible cases match the pinned JVM oracle. Reader-mode
oracle execution binds an explicit `user` namespace with source evaluation disabled,
and reads with `{:read-cond :allow :features #{:cljn}}`, so a reader conditional
selects among the native features `:cljn` and `:clj` as the native reader does (#12).
Issue #74 adds two lexical cases and promotes two pending scenarios; its three
eligible reader/build-run cases match the JVM. Issue #196 adds native protocol-extension contracts and normal/GC-stress execution
of the unchanged upstream Pedestal `service.protocols` source.
The I/O inventory remains intentionally incremental. Output, flushing, dynamic
redirection, `slurp`/`spit`, `read-string`, string-backed streams, and the first
compiled `cljn.io` path/filesystem wrappers have active coverage; the remaining
`xfail` cases keep the full proposed I/O gate from being reported as delivered.

The official Clojure 1.12.5 reader tests are pinned under
[`tests/upstream/clojure/1.12.5/`](../../tests/upstream/clojure/1.12.5/README.md) and
ported assertion by assertion (#88). Each case reads its assertion from a source file
instead of calling `read-string`, so the native reader is what is exercised:

- `level-a-syntax/official-reader/` holds 69 cases. 51 negative cases (`<deftest>-<line>`)
  come from `Strings`, `t-Characters`, `reading-keywords`, `t-Anonymous-function-literal`,
  `unknown-tag`, `namespaced-map-errors` and `invalid-symbol-value`. All 51 are active, and
  the JVM rejects each input in the phase the native diagnostic names. 18 positive cases
  cover `Symbols`, `Literals`, `Strings`, `Numbers`, `t-Characters`, `t-Keywords`,
  `t-Metadata`, `t-Syntax-quote`, `Instants`, `UUID`, `namespaced-maps` and
  `t-Explicit-line-column-numbers`.
  - All 18 positive cases are active, including numeric literals, metadata and
    the syntax-quoted empty list.
  - `strings-surrogates` is a declared `expected-diff`: the JVM keeps a lone UTF-16
    surrogate escape in a string, while native UTF-8 strings reject it (#73).
- `level-b-semantics/official-reader/` holds the 5 assertions whose subject is not the
  reader. They cover empty-sequence equality (#736), division by a core function value
  (#737), the symbolic `##Inf`/`##NaN` values and the `Date`/`UUID` classes (#738).
  `instants-class`, `strings-empty` and `numbers-symbolic` (#1294) are active;
  `division` and `uuid-class` remain `xfail`.
- Not ported:
  - `t-nil`, `t-Booleans`, `t-Lists`, `t-Vectors`, `t-Maps`, `t-Sets`, `t-Quote`,
    `t-Character`, `t-Comment`, `t-Deref`, `t-Regex`, `t-Var-quote` and `t-read` have
    no assertions.
  - `t-line-column-numbers`, `set-line-number`, `eof-option`, `test-read+string`,
    `preserve-read-cond-test` and `reader-conditionals` test the runtime `read`
    API: `LineNumberingPushbackReader`, reader options and `read+string`.
  - `namespaced-map-edn` tests `clojure.edn`.
  - The two `defspec` round trips need `clojure.test.generative`.
  - The `Numbers` assertions that call `.equals`, `class` or `Double/isNaN` belong to
    the level-B class cases.

The 13 official Exercism concept exemplars are included at Level D as an external
language/stdlib corpus: 2 are active and 11 are `xfail`. They verify observable support
and promotion state; they do not measure execution performance. Native × JVM timing,
CPU and memory comparisons remain in the separate
[benchmark catalog](../../benchmarks/README.md).

The latest native-language catalog adds executable groups for exceptions,
multimethods, and transients:

- exceptions: explicit thrown values, normal/caught `finally`, nested unwind, lexical
  capture, and GC stress are active; typed multiple catches and catchable runtime
  faults remain `xfail`;
- multimethods: keyword, numeric, multi-argument, structural, and `:default` dispatch
  are active; invokable-keyword dispatch and `derive`/`isa?` hierarchies remain
  `xfail`;
- transients: vector, map, and set construction plus bulk GC stress are active;
  `disj!`/`pop!`, edit tokens, and invalidation after `persistent!` remain `xfail`;
- the level-D exception library case is active and exercises recovery at an API
  boundary.

## Run it

```bash
# Offline native verification; no JVM and no downloads
make compatibility

# Frozen Clojure 1.12.5 reader denominator and remaining syntax gaps
make reader-syntax-coverage

# Inventory and filters
make compatibility-list
make compatibility-list CONFORMANCE_ARGS="--level A --status active"
make compatibility-list CONFORMANCE_ARGS="--area arithmetic"
make compatibility-list CONFORMANCE_ARGS="--namespace clojure.string"
```

`verify` builds the release CLI once and reuses it for every case. One
`clojure-conformance` process runs at most four cases concurrently, and
`scripts/conformance.sh` runs several processes ([Parallel processes](#parallel-processes)).
A process writes the machine-readable report `report.json` and the human summary
`report-summary.txt` in its report directory: `target/conformance/` for a single
process, `target/conformance/shards/<k>/` for shard `k`. Standard output lists each blocking case
as `FAIL <id>: <first line of the reason>` or `UNEXPECTED PASS <id>`, then the
one-line summary.

`reader-syntax-coverage` validates the frozen reader catalog independently of the
number of fixtures that currently exist. It reports traceability, native executable
support, and strict JVM parity, then writes
`target/conformance/reader-syntax-coverage.{json,txt}`. `make compatibility` runs this
validation before executing the fixture suite.

The [`Makefile`](../../Makefile) is the recommended public entry point. The underlying
`scripts/conformance.sh` interface remains available for fixture maintenance and
low-level debugging.

### Parallel processes

`scripts/conformance.sh verify` and `parity-baseline` split the suite into
shards and run one `clojure-conformance` process per shard, with one worker
each: `--shard K/N` keeps the cases whose identifier hashes (64-bit FNV-1a)
to `K` modulo `N`. A shard depends only on the case identifier, so a baseline
row of a deleted case still falls in one shard, which reports it as
`REMOVED`. The script prints each shard's lines, then one summary line with
the added counters and the elapsed wall time. A sharded `parity-baseline
--write` writes only its measured rows; the script joins the rows of every
shard into `parity/baseline.tsv`, sorted by case id as the runner sorts them.
The reports of shard `K` are in `target/conformance/shards/K/`.

| Variable | Default | Meaning |
| --- | --- | --- |
| `CONFORMANCE_PROCS` | the logical cores, at most one per `CONFORMANCE_PROCESS_MB` of the memory limit | number of processes; `1` runs one process with up to four workers, as before |
| `CONFORMANCE_PROCESS_MB` | `1280` | memory budget of one process |
| `CONFORMANCE_MEMORY_MAX` | `16G` | when the current cgroup has no memory limit, the script runs again inside a systemd user scope with this `MemoryMax` and no swap; `none` disables it |

The memory limit is the cgroup's, or the available memory when the cgroup has
none and no systemd user session exists, as in CI containers. Each build is
single-threaded, so the processes use the cores: on a 6-core, 12-thread Ryzen 5
8600G the full `verify` took 119.4 s with 12 processes, 128.7 s with 8, and
166.8 s with the earlier 4 workers. Passing `--shard` runs only that shard.

## Levels and current policy

| Level | Directory | Policy |
| --- | --- | --- |
| A | `level-a-syntax` | Reader syntax, trivia, metadata, macros, and diagnostics |
| B | `level-b-semantics` | Native execution, errors, records/protocols, GC stress, and process I/O |
| C | `level-c-stdlib` | Current compiled `clojure.core` plus the planned core/EDN/`cljn.*` I/O inventory |
| D | `level-d-pure-libraries` | Executable single-file pure libraries, concrete gaps, and pending multi-file projects |
| E | `level-e-ecosystem` | Standalone native applications, executable ecosystem gaps, and pending integrated projects, including a Pedestal Hello World API |

Every active function in the embedded `clojure.core` subset has normal, boundary, and
alternate-input calls plus a separate invalid-arity diagnostic case.

Cases have one of three states:

- `active`: must match the committed expectation.
- `xfail`: must fail for the declared reason. A passing `xfail` is an error and must be
  promoted to `active`.
- `pending`: its schema and checksum are validated, but it is not executed.

## Case format

Every case is self-contained:

```text
case-name/
├── case.toml
├── input.clj
├── expected.stdout      # or expected.stdout.bin
├── expected.stderr      # or expected.stderr.bin
├── expected.edn
├── stdin.bin
├── work.before/
└── work.after/
```

Only the expectation appropriate to the target is required. `case.toml` has the
mandatory fields:

```toml
id = "b.arithmetic.addition"
level = "B"
area = "semantics/arithmetic"
status = "active"
class = "spec"
target = "build-run"
oracle = "equal"
timeout_ms = 10000
gc_stress = false
reason = "Implemented by the current native path."
tracking = "specs/COMPATIBILITY_SPEC.md#nível-b"
namespace = "clojure.core" # optional filter metadata

[run] # optional; build-run only
args = ["first", "ação"]
env = { APP_MODE = "test" }
stdin = "stdin.bin"
expected_exit = 0
platforms = ["linux"]
setup_symlinks = [{ path = "link", target = "target.txt" }]
expected_symlinks = [{ path = "copy/link", target = "target.txt" }]
source_roots = ["upstream/pedestal/0.8.2-beta-10"]
```

Allowed values are:

- `status`: `active`, `xfail`, `pending`;
- `class`: `spec`, `official`, `expected-diff`, `unsupported`;
- `target`: `reader`, `build-run`, `build-error`, `project`;
- `oracle`: `equal`, `expected-diff`, `not-applicable`.

Reader results use structural comparison: map and set order does not affect equality.
Build-error expectations are stable diagnostic fragments/categories, so temporary
paths do not make fixtures platform-specific. Text line endings are normalized.
Binary streams are compared byte for byte.

Every `build-run` executes in a fresh temporary working directory. `work.before/` is
copied into it before launch; when `work.after/` exists, its entries, file bytes,
directories, and declared symlink targets must match exactly. Fixture paths must be
relative normal components: absolute paths and `..` are rejected before execution.
A platform mismatch is reported as skipped rather than passed.

`gc_stress = true` runs the program with `CLJN_GC_STRESS=1`, a collection at
every safepoint. Without it, the program inherits the runner's environment, so
a matrix that exports `CLJN_GC_STRESS=1` stresses every case. Optional
`gc_stress_exempt = true` drops that inherited variable (#1479). Only a
`build-run` case without `gc_stress` may set it: one whose input makes a
collection at every safepoint outlast its timeout. A `<name>-stress` sibling
runs the same code on a smaller input with `gc_stress = true`. Each exempted
run is printed as `GC-STRESS EXEMPT <id> [<engine>/<context>]` and has
`gc_stress_exempted` set in `report.json`.

`run.source_roots` adds source roots for namespaces that live outside the case
directory, such as the pinned Pedestal corpus, so a case can run the original
sources without copying them. Each path is relative to the directory that contains
the conformance root (`tests/`), uses only normal components and must be an existing
directory. The native build receives each root as `--source-path`, and the oracle
appends them to its classpath after the case directory; the case's `reason` names
any extra JVM jars the oracle classpath needs.

## Engines and contexts

ADR-0030 defines two native engines and the contexts they run a program in.
A `build-run` case may list them (#1187):

```toml
engines = ["aot", "bootstrap"]
contexts = ["direct", "macro-body"]

[expectations.bootstrap] # optional; overrides `status` for one engine
status = "xfail"
reason = "the interpreter has no lazy sequences"
tracking = "https://github.com/EwertonDCSilv/clojure-compiler/issues/1198"
difference = "AD7" # optional ADR-0030 allowed difference
```

A manifest without these fields runs on `aot` in the `direct` context, as
before. Each engine and context is one run with its own report entry (#1188):

- `aot`, `direct`: `clojure-native build`, then the executable. `aot` runs
  only in the direct context.
- `bootstrap`, `direct`: `clojure-native run input.clj`, the interpreter
  running the program as a script, in the same prepared work directory. It
  receives the case's roots as `--source-path` too, and loads a required
  namespace from them or from the case directory (#1193).
- `bootstrap`, `macro-body`: the program becomes the body of a macro,
  wrapped in `with-out-str`; a one-line program prints the text that the
  body printed while the build expanded it. The build runs in its own
  prepared work directory, so a relative `slurp` at build time reads the
  case's files.

A bootstrap run compares the exit status, standard output and the final work
directory. Standard error is not compared, because native messages differ by
engine (ADR-0030 AD3). An expectation that declares an allowed difference
compares with `expected.<engine>.stdout`. The `build-time` context is
rejected until the runner executes it.

`report.json` (schema version 4) has one entry per run, with `engine`,
`context`, `gc_stress_exempted` and, for a run that does not match, the `phase`
where it stopped: `setup`, `build`, `run` or `compare`. Oracle reports use the
engine `jvm`. A failing run is printed as
`FAIL <id> [<engine>/<context>, <phase>]: ...`.
`examples/generate_suite.rs` keeps the `engines` and `contexts` lines of a
case it regenerates.

A `build-run` case that prints macro expansions can declare
`normalize = ["generated-names"]` (#1192). Before standard output is compared,
on every engine and in the oracle, each generated name such as `or__5602__auto__`,
`p__17` or `G__150` is renamed to `G__<n>`, numbered in order of first
appearance. Equal names stay equal and distinct names stay distinct, so the
comparison is a consistent renaming (ADR-0030 §3). Strings, keywords and
characters are not renamed. Other case kinds reject the field.

`level-b-semantics/macro-body/` (#1191) holds 40 programs written for the
macro-body context: destructuring, sequences, collections, strings,
exceptions, metadata and vars. Each one runs on AOT and on the bootstrap
engine in both contexts.

## Divergence baseline

`parity/baseline.tsv` classifies every `build-run` case on the three
engines of ADR-0030 (#1186). `make parity-baseline` runs each active and
xfail case on AOT (direct) and on the bootstrap engine (direct and
macro-body), whatever its manifest lists, and rewrites the file. Pending
cases are not run, but they have a row, so they stay in every denominator.
The JVM side is the committed expectation. Each
row has the case's class, the outcome of each run (`pass`, `skipped` or
`fail:<phase>`), and, for a divergence, its tracking and cause:

| Class | Meaning |
| --- | --- |
| `agree` | JVM, AOT and bootstrap agree in every context |
| `bootstrap-gap` | JVM and AOT agree; the bootstrap differs |
| `allowed-difference` | a bootstrap gap caused by an ADR-0030 allowed difference |
| `aot-gap` | the bootstrap agrees with the JVM; AOT does not |
| `both-gap` | neither native engine agrees with the JVM |
| `skipped` | the case does not target this platform |
| `pending` | the case is inventory and is not run |

The cause is the first rule of `parity/causes.tsv` whose text occurs in the
message of the first failing bootstrap run (else the AOT run); a rule whose
text is `case=<id>` names one case, for an output mismatch that no message
identifies. Each rule names the issue or allowed difference that owns the
cause. An xfail case that fails on AOT takes its own `tracking` as cause. A divergence that
no rule matches makes the command fail, so every divergence is linked. The
rule names the first blocker only: fixing it can reveal the next one, and
the baseline then moves the case to the next rule. The command limits every
process it starts to a 4 GiB address space, because the interpreter has no
lazy sequences (#1198). It writes the survey's runs to
`target/conformance/parity-survey.json` and the measured baseline to
`target/conformance/parity-baseline.tsv`.

`make parity-baseline-check` is the CI gate against new divergences (#1190).
It measures the baseline again and prints one line per case that differs
from the committed file, then fails:

- `NEW DIVERGENCE`: the case agreed and no longer does (ADR-0030 §5);
- `CONVERGED`: the case now agrees; regenerate the baseline to promote it;
- `CHANGED`: the case still diverges, with another outcome or first cause;
- `ADDED` or `REMOVED`: the case entered or left the suite.

`make parity-report` writes `target/conformance/parity-report.json`, `.txt`
and `.csv` from the committed baseline (#1189), or from another one with
`CONFORMANCE_ARGS="--baseline PATH"`. It reports strict parity (cases that
agree), the declared-difference rate, the cases each run passes, and the
divergent cases per tracking issue. Every case is in each denominator, and
an xfail never counts as agreement. The report is a function of the
baseline, so two measurements that give the same baseline give the same
numbers.

## Checksums

`tests/conformance/checksums.sha256` covers every manifest, input, expectation, and
nested project contract file. Verification fails on missing, stale, or changed entries.
After an intentional fixture edit, regenerate the matrix and checksums with:

```bash
cargo run -p clojure-test-support --example generate_suite
```

Review the resulting diff before committing.

## Manual Clojure/JVM oracle

The oracle is deliberately excluded from CI and never downloads artifacts. Supply a
local classpath containing Clojure **1.12.5** and its dependencies:

```bash
CLOJURE_CLASSPATH=/path/to/clojure-1.12.5.jar:/path/to/spec.alpha.jar:/path/to/core.specs.alpha.jar \
  make compatibility-oracle
```

The runner checks the reported Clojure version before executing cases. Reader cases
compare the forms the JVM reads, build-run cases the program output, and build-error
cases the rejection itself: the JVM must fail to load `input.clj` in the phase the
native diagnostic names, a read failure for an `E00xx` reader code and a compile
failure for any other code ([ADR-0016](../adr/0016-conformance-oracle-classification.md),
#88). Updating expectations is a separate, explicit operation:

```bash
CLOJURE_CLASSPATH=... scripts/conformance.sh oracle --bless
```

`--bless` updates only `oracle = "equal"` reader and build-run cases and refreshes
checksums; it only checks build-error cases. Declared differences are never
overwritten from the JVM.

## Acceptance gate

CI runs `make compatibility` without a JVM. The general gate requires the reader
coverage catalog to remain structurally complete, all active cases to pass, every
xfail to remain an expected failure, no unexpected pass, and an exact checksum
inventory. Unit tests in `clojure-test-support` cover discovery, strict TOML
parsing, path/newline normalization, process timeouts, structural collection
comparison, binary streams, stdin/argv/env/exit status, filesystem snapshots,
declarative symlinks, error categories, checksums, filters, and state accounting.

The stronger I/O acceptance criteria—zero leaked handles, buffering, GC stress,
sanitizers, recursive safety, and differential runtime reading—are defined in
[`IO_SPEC.md`](../IO_SPEC.md).
