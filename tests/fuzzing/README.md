# Deterministic reader generation

This first slice (#765) implements a versioned syntax grammar and a generator
independent of both Clojure runtimes. Grammar v1 emits one readable form from a
fixed set of literals and symbols, plus lists, vectors, maps, and sets. Map keys
and set members use distinct keywords within each collection. A map entry has
exactly one key and one recursively generated value.

Generate a small corpus or replay an individual case from the repository root.

```bash
python3 tests/fuzzing/generate.py --seed 42 --cases 8
python3 tests/fuzzing/generate.py --seed 42 --case 3
python3 -m unittest discover -s tests/fuzzing
```

The generator emits JSON Lines. The seed initializes PCG32 and the case index
selects its stream, so replay uses the same bytes independent of generation
order. Each record carries the versions, limits, and source. A grammar or
generator change that affects replay needs a version change. The default bounds
are four levels of collection nesting, 64 AST nodes, and eight entries per
collection. Use `--max-depth`, `--max-nodes`, or `--max-collection-size`
to override them. Keys and values count toward the node budget separately.

The default remains grammar v1. Select v2 explicitly with
`--grammar-version 2`. Version 2 adds reader forms for quote, deref, var quote,
regex literals, and metadata-bearing vectors, plus numeric and escape variants.
Generated quote, deref, and var quote prefixes consume one AST node and one level of depth,
with one required child regardless of the collection-width limit.

```bash
python3 tests/fuzzing/generate.py --grammar-version 2 --seed 42 --cases 256
python3 tests/fuzzing/generate.py --grammar-version 2 --seed 42 --case 3
```

## Run both readers

Supply the Native executable, a HotSpot Java executable, and the local classpath for Clojure/JVM 1.12.5,
including its spec jars. The runner checks the version before reading inputs.

```bash
python3 tests/fuzzing/run_readers.py --native target/debug/clojure-native \
  --clojure-classpath "$CLOJURE_CLASSPATH" --grammar-version 2 --seed 42 \
  --cases 32 --jobs 4 > target/fuzz-reader.jsonl
```

Omit `--clojure-classpath` to use the environment variable directly. Replace
`--cases 32` with `--case 17` to replay that index. Use the grammar version,
seed, and bounds from the report when replaying another run. Each process
starts in an isolated temporary directory with UTF-8, UTC and no stdin. The
timeout applies per subprocess and defaults to 5,000 milliseconds. Parallelism
is limited to four workers, and records are emitted in index order.

Each JSON Lines record retains each reader's stdout, stderr, and exit code,
plus the source and all replay parameters. The runner exits 1 for an
acceptance mismatch or any process failure, even when both readers fail. It
distinguishes timeouts, signals and launch errors. Printed forms are kept as
evidence for later structural normalization. The JVM reader uses the existing
conformance oracle, which disables reader eval.

## Isolate differential runs on Linux

The Bubblewrap launcher gives the runner and its descendants private network,
process and IPC namespaces. The working directory and explicit input paths
are read-only. Both engines and the linker use fresh writable scratch under
`/tmp`. The launcher sets UTC, UTF-8 and an inheritable per-process CPU limit.
It validates the same 4 GB aggregate cgroup budget as the semantic runner.

```bash
systemd-run --user --scope --expand-environment=no \
  -p MemoryMax=4000000000 -p MemorySwapMax=0 -- \
  python3 tests/fuzzing/fuzz_sandbox.py --cpu-seconds 30 \
  --read-only "$NATIVE" --read-only "$CLOJURE_JAR_ROOT" -- \
  python3 tests/fuzzing/run_semantic.py --native "$NATIVE" \
  --native-mode build --seed 42 --cases 4 --timeout-ms 20000
```

Set `CLOJURE_CLASSPATH` with absolute jar paths before launch. Use absolute
paths for explicit mounts and place output redirections outside the sandbox.
This profile requires working Linux namespaces, Bubblewrap and read-only system
inputs under `/usr` and `/etc`. The engines retain their per-step wall timeouts.
A failure to set up the sandbox fails the launch.

## Compare reader forms

The test-support comparator consumes the runner's JSON Lines report and keeps
the replay object in each verdict.

```bash
cargo run --offline -p clojure-test-support --bin clojure-fuzz-reader-report \
  < target/fuzz-reader.jsonl > target/fuzz-comparison.jsonl
```

The comparator uses the existing conformance normalizer. Map and set order are
ignored. List and vector categories, sequence order, and metadata remain
significant. It returns 0 when every case is structurally equivalent, 1 for
a mismatch or case failure, and 2 for an invalid report. A reader failure
keeps its runner status; unreadable or empty reader output is a normalization
error. Keep the original report for the reader streams and diagnostics.

## Reduce reader divergences

Build the structural comparator and supply its binary along with the reader
engines. The reducer retains structural mismatches or matching rejection
diagnostics. It removes smaller AST subtrees and whole map pairs while
preserving fixed-arity reader prefixes.

```bash
cargo build --offline -p clojure-test-support --bin clojure-fuzz-reader-report
systemd-run --user --scope -p MemoryMax=4000000000 -p MemorySwapMax=0 -- \
  python3 tests/fuzzing/shrink_reader.py --native target/debug/clojure-native \
  --comparator target/debug/clojure-fuzz-reader-report --grammar-version 2 \
  --seed 42 --case 11 > target/fuzz-reader-reduction.jsonl
```

Save a confirmed divergence's JSON Lines record with its issue reference.
The record contains the complete generator origin and deterministic AST
reduction steps. Pass the saved file with `--replay PATH` instead of
`--case` to reconstruct the reduced form and compare the original signature.
A changed signature or an initial equivalent case returns exit 1. Crashes,
timeouts and normalization errors retain their reports for investigation.
The sandbox launcher can run either command with read-only mounts for the
comparator binary and saved replay inputs.

## Generate integer expressions

Semantic grammar v1 generates closed integer expressions with small literals,
lexical `let` bindings, Boolean `zero?` predicates in `if`, and binary `+`
and `-`. An initializer sees the enclosing scope. The body sees the new
binding, including when it shadows a local. Each conditional branch returns
an integer. The bounds and operators keep values within both runtimes' integer
ranges.

```bash
python3 tests/fuzzing/generate_semantic.py --seed 42 --cases 8
python3 tests/fuzzing/generate_semantic.py --seed 42 --case 3
```

Each JSON Lines record includes the semantic grammar version, seed, index,
limits, source, and expected integer value. Cases are emitted in index order.
Replay uses the same version, seed, index, and bounds. The depth bound counts
edges from the root; the node bound includes the root, call heads, and binding
vectors and names. Both default to the reader generator's depth and node
limits. The semantic grammar is versioned independently of the reader grammars.

Select `--semantic-version 2` to add `(reduce + 0 [...])` and
`(transduce (map inc) + 0 [...])`. The input vector contains zero to eight
integer expressions from the same lexical scope. Heads, initializer, and
vectors count against the node budget. Empty vectors are valid and return zero.
The generator, differential runner, and shrinker share the version option.
The default remains v1. Regression replay uses the semantic version recorded in
the case's origin, independently of the manifest schema version.

## Compare evaluated integer expressions

Run the same generated case through the Native interpreter (`clojure-native run`) and a JVM script.
See the [transducer refinement](../../specs/TRANSDUCER_REFINEMENT.md) for a
comparison with Native `build` and execution of the emitted binary.
The runner checks the pinned Clojure/JVM version and uses a 512 MiB JVM heap.
Each case runs serially in separate temporary directories, with a timeout per
engine and process-group cleanup on timeout.

The runner requires a Linux cgroup v2 whose effective memory and swap limits
sum to at most 4,000,000,000 bytes. The scope applies to the runner and its
descendants, including any subprocesses. This example uses a local systemd user
manager, a pinned Clojure classpath, and a built Native binary.

```bash
systemd-run --user --scope -p MemoryMax=4000000000 -p MemorySwapMax=0 -- \
  python3 tests/fuzzing/run_semantic.py --native target/debug/clojure-native \
  --clojure-classpath "$CLOJURE_CLASSPATH" --seed 42 --cases 8 --timeout-ms 15000
```

Reports are emitted as JSON Lines in case-index order. They retain replay
parameters, both raw process results, and the parsed integers. The runner
returns 0 when both engines produce the expected integer for every case,
1 for a value mismatch, invalid output, or process failure, and 2 for invalid
configuration. Replay a case by replacing `--cases 8` with `--case INDEX`
and using the recorded semantic version, seed, depth and node limits.

Select `--native-mode build` to compile a case and execute the emitted binary
in the same isolated directory. The report retains the build observation and
identifies whether the Native result came from `build` or `execute`.
The timeout applies individually to each step. Replay a compiled report with
the same mode.

## Reduce a semantic divergence

Replay an indexed case under the same memory limit and pass the generation
bounds and semantic version recorded in its report. The shrinker first confirms the divergence,
then tries AST replacements in a fixed order. Each candidate must be a valid
closed integer expression. A candidate is kept only when it preserves the
divergence category and which engines disagree with the expected value.
For a rejection, the other engine must return the expected value. The
rejecting engine and first diagnostic line must match after stripping the
interpreter's trailing source span.

```bash
systemd-run --user --scope -p MemoryMax=4000000000 -p MemorySwapMax=0 -- \
  python3 tests/fuzzing/shrink_semantic.py --native target/debug/clojure-native \
  --clojure-classpath "$CLOJURE_CLASSPATH" --seed 42 --case 17 \
  --max-attempts 32 --timeout-ms 15000
```

The command emits one JSON Lines record containing the original observation,
the smallest expression found, and the number of candidate executions. The
attempt bound excludes the initial replay and invalid or duplicate terms.
A supported divergence returns 0, even when no replacement preserves it.
An equivalent initial result or an unsupported failure returns 1, and
invalid configuration returns 2. Candidate reports contain source and expected
value; the original report carries the generator replay parameters.

## Replay the regression corpus

After confirming a real divergence and linking its issue, add one entry to
`regressions/semantic-v1.json`. Use a unique lowercase hyphenated `id`,
the corresponding GitHub `issue` number, and these fields from the shrink report.

| Manifest field | Shrink report field |
| --- | --- |
| `origin` | `original.case` |
| `form` | `reduced_form` |
| `expected_value` | `reduced.case.expected_value` |

The version 1 manifest stores integers and grammar symbols directly, lists as
arrays, and binding vectors as objects with a `vector` array. The validator
checks that the original case is reproducible, the reduced expression is closed,
and the frozen expected value agrees with the integer grammar's oracle.

```bash
python3 tests/fuzzing/replay_regressions.py --check
systemd-run --user --scope -p MemoryMax=4000000000 -p MemorySwapMax=0 -- \
  python3 tests/fuzzing/replay_regressions.py --native target/debug/clojure-native \
  --clojure-classpath "$CLOJURE_CLASSPATH" --timeout-ms 15000
```

Use `--case ID` for a single regression or `--corpus PATH` to check a candidate
manifest. The runner emits reports in manifest order. It exits 1 if either
engine disagrees with the expected value or fails, and 2 for invalid input.
An empty manifest succeeds without launching either engine. An entry can
copy `known_rejection` from the shrink report. Replay reports a matching
signature as `known-rejection` with exit 0. Equivalence or a changed signature
reports `known-rejection-resolved` or `known-rejection-changed` with exit 1,
respectively, so the regression can be reviewed. The checked-in entries
track Native interpretation and compilation of `transduce` (#553).
A compiled entry sets `native_mode` to `build` and records the rejecting
Native stage in the signature.


## Measure semantic grammar coverage

The offline coverage command regenerates the selected ASTs without launching
Native or JVM. It emits one JSON Lines record with the seed, grammar version,
limits, first index and case count.

```bash
python3 tests/fuzzing/semantic_coverage.py --semantic-version 2 --seed 42 \
  --max-depth 8 --max-nodes 256 --cases 512 > target/fuzz-coverage.jsonl
```

A production count measures expression occurrences. A pair count measures
direct parent-child edges between expressions, including binding initializers,
conditional predicates and branches, and fold input elements. The counts omit
syntax wrappers such as binding vectors, `zero?`, and the fixed `map inc`
transducer. Empty vectors contribute the fold production and no element edges.

The denominator is the versioned inventory, independent of depth and node
limits: six productions and 24 pairs in v1, eight productions and 48 pairs in v2.
Reports include zero-count entries and the first observed case index for each
hit. Replace `--cases` with `--case INDEX` to verify an individual example
under the original settings. The counts describe generated ASTs, including
branches that may never execute, and do not measure compiler or runtime coverage.

## Prioritize cases by grammar coverage

Use a fixed candidate pool and a separate execution budget. At each selection,
the scheduler chooses the case that adds the most unseen parent-child pairs.
New productions break ties, followed by the lowest index. Once the pool has
no more new coverage, the remaining budget is filled in index order. The pool
contains up to 4,096 cases and starts at index zero.

```bash
python3 tests/fuzzing/coverage_selection.py --semantic-version 2 --seed 42 \
  --guided-pool 128 --cases 8
```

The schedule includes the selected indexes in execution order and compares
distinct coverage with the equally sized prefix of the same pool. Pass
`--guided-pool` with the same seed, version and bounds to `run_semantic.py`
to execute that schedule. Replay an individual result with its recorded
`--case` and omit `--guided-pool`. The budget limits engine executions;
the schedule counts generated grammar coverage.


## Compare compiled core profiles

The core profiles wrap each generated integer expression in a capturing
closure, a `cond` macro, a reified `IReduceInit` reducible, a protocol dispatch,
or a transducer composition. The dispatch profile defines and extends a
protocol for a record. The composition profile maps `inc` and stops after
the first element with `take`. Each wrapper
has an independent integer expectation and runs through compilation and
execution before comparison with the JVM.

```bash
systemd-run --user --scope -p MemoryMax=4000000000 -p MemorySwapMax=0 -- \
  python3 tests/fuzzing/run_core_profiles.py --native target/debug/clojure-native \
  --clojure-classpath "$CLOJURE_CLASSPATH" --seed 42 --cases 8 --timeout-ms 20000
```

All profiles run in order for each case. Select one with `--family closure`,
`--family macro`, `--family protocol`, `--family dispatch`, or
`--family composition`. Reproduce a
record with its family, semantic version, seed, index and generation limits.
The generation bounds govern the integer expression within the wrapper.
Use `run_semantic.py --semantic-version 2 --native-mode build` for the
reduce and transduce grammar.


Reduce a profiled divergence with `shrink_semantic.py --native-mode build
--family FAMILY` and the original replay settings. The shrinker reduces the
inner expression and keeps the profile's fixed program context and divergence
signature. The shrink report supplies `origin`, `core_profile`, and
`profile_version` for the manifest. Copy these along with the reduced AST,
expected profiled value and `native_mode: "build"`. Replay reconstructs the
profile from the inner AST before validating its expected value. The
composition fixture records the known `transduce` rejection tracked in #553.
