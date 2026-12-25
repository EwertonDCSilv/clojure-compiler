# ADR-0030 — Bootstrap/AOT semantic parity contract

- Status: **Proposed** (2026-12-23). Merging the delivery PR of #1184 accepts this
  document.
- Date: 2026-12-23
- Tracking: epic [#1182](https://github.com/EwertonDCSilv/clojure-compiler/issues/1182);
  this decision is #1184, and the matrix that measures it is #1185–#1190.
- Related: [ADR-0004](0004-macro-execution.md) (macro execution),
  [ADR-0005](0005-bootstrap-strategy.md) (bootstrap interpreter),
  [ADR-0014](0014-optional-optimization-ir.md) (optional IR),
  [ADR-0016](0016-conformance-oracle-classification.md) (oracle classification) and
  [ADR-0029](0029-unified-form-resolution-and-macro-expansion.md) (one form
  vocabulary).

## Context

clojure-native evaluates Clojure in two engines. The AOT pipeline (reader,
analyzer, IR, Cranelift, C runtime) compiles programs. The bootstrap
interpreter (`clojure-interp`) runs macro bodies and the helpers they call
while a program builds, and runs scripts with `clojure-native run`. Both
implement the same language, but each was written separately, and nothing
states where they must agree.

The conformance suite runs only the AOT engine. On 2026-12-23, at commit
`250265c5`, `clojure-native run` printed the committed expectation for 185 of
the 744 active `build-run` cases (24.9%). A macro body that uses a missing or
divergent function fails with E0130 while the build runs, or silently expands
to a different form. Libraries such as core.match, specter, meander and
xforms stop there (#1118). ADR-0029 removed the duplicated form vocabulary;
this ADR states the rest of the contract.

## Decision

### 1. Engines

| Engine | Command | Role |
| --- | --- | --- |
| `jvm` | `clojure.main` on the pinned Clojure 1.12.5 | external oracle; never a build dependency |
| `aot` | `clojure-native build`, then the binary | the product; IR `none` and `safe` are profiles of it, not engines (ADR-0014) |
| `bootstrap` | `clojure-native run`, or a macro body during `build` | the build-time evaluator |

An `aot` build that expands a user macro depends on `bootstrap`: it is not an
independent third evaluator. A comparison records the phase where each run
failed: `setup`, `build` (reading, expansion and analysis included), `run`
or `compare`. An expansion failure is therefore not reported as a runtime
divergence.

### 2. Contexts

| Context | Meaning |
| --- | --- |
| `direct` | the program runs as written: `aot` builds and runs it, `bootstrap` runs it with `clojure-native run` |
| `macro-body` | the same expression is evaluated inside a macro body while the program builds, and its printed result is spliced into the program |
| `build-time` | top-level effects while a namespace loads: `defonce`, data readers, `*ns*`, macro-defined definitions |

`direct` applies to both native engines. `macro-body` and `build-time` exist
only in `bootstrap`; on the JVM they are evaluated by the same compiler that
runs the program.

### 3. Observables

Two runs agree when these are equal:

- standard output, byte for byte;
- the exit status, and the phase of a failure;
- for an exception: its class (or its nearest supported superclass) and its
  `ex-data`, not its message text;
- for a macro expansion: the expanded form, with generated names compared up to
  a consistent renaming (each generated name of one run maps to one name of the
  other; a single token for all of them is not a comparison).

The runner implements the renaming as the `generated-names` normalization of
a case manifest (#1192), applied to standard output.

Unordered collections are compared as sets only when the case says that
order is not part of its contract.

### 4. Allowed differences

Only these differences are declared. Each one is permanent. A case that
shows one uses `expected-diff` (ADR-0016) for that engine and cites this
section:

| ID | Difference | Engines | Reason |
| --- | --- | --- | --- |
| AD1 | No file, network, environment, standard-input or process effects, in any context: `clojure-native run` is the build-time evaluator run as a script | `bootstrap` | ADR-0004: a build is reproducible and cannot act on the host |
| AD2 | `&env` maps each visible local to `nil`, not to a `clojure.lang.Compiler$LocalBinding` | `bootstrap` | no compiler objects exist at build time; the keys are the contract (#1152) |
| AD3 | Messages that native code produces (Rust or C) are worded differently from the JVM's, and compiler diagnostics are in Portuguese | `aot`, `bootstrap` | project language rule; compare class and `ex-data` |
| AD4 | `#=` (reader eval) is rejected | `aot`, `bootstrap` | no code runs while reading (E0032) |
| AD5 | `.getStackTrace` of a Throwable returns an empty Object[], that of a Thread only its first two frames (#1292), and `.setStackTrace` discards its frames | `aot`, `bootstrap` | no JVM frames exist (#1230) |
| AD6 | Generated names (`gensym`, `x#`, `G__N`) have other numbers | all | numbering is not observable by a correct program |
| AD7 | Iteration order of a hash map or set larger than 8 entries | all | JVM hash order is an implementation detail; ADR-0016 already declares it |
| AD8 | The build-time interpreter is single-threaded: `future` and agents run on the calling thread | `bootstrap` | no threads during a build (3.2 of the parity plan) |

Every other difference is a gap. A gap is `xfail` for the engine that shows
it, with an issue and a reason that names the failing behavior, until it is
fixed. Lazy sequences (#1198) and transducers with `reduced` (#1199) in the
interpreter, Var objects (#1194) and dynamic bindings (#1195), metadata
(#1196), the shared core (#1197) and the numeric contract (#1200) are gaps,
not allowed differences.

### 5. Policy

- A behavior change in either engine keeps every case that already agrees in
  agreement. A new divergence that no issue or allowed difference declares
  blocks the change (the gate is #1190).
- A capability is complete only when every required context agrees with the
  JVM. A function that exists but differs in arity, type, error or effect is a
  gap, not partial support.
- Parity numbers are reported separately: strict parity, per-engine support,
  and the declared-difference rate (#1189). `xfail` never counts as parity,
  and pending cases stay in the denominator.

## Alternatives

- **Treat the interpreter as an implementation detail of macros.** Rejected:
  macro bodies run arbitrary library code, so every interpreter gap is a
  library that does not build (#1118).
- **Require identical internals.** Rejected: parity is observable equivalence
  within the declared contexts. The engines keep their own representations.
- **Declare broad differences, such as "the interpreter is eager".** Rejected:
  a broad difference hides gaps that libraries hit. Each difference above is
  narrow and has a reason that does not expire.

## Consequences

- The conformance schema gains per-engine and per-context expectations, with
  old manifests valid unchanged (#1187). The runner gains the `bootstrap`
  engine and the `macro-body` context (#1188). A versioned baseline classifies
  each active case (#1186), and a report measures parity (#1189).
- Each allowed difference is an `expected-diff` with a reason, never an
  `xfail`, so the oracle check stays executable.
- The first baseline is the 24.9% measured above. The versioned baseline
  (#1186, `tests/conformance/parity/baseline.tsv`) measured, after
  `with-out-str` (#1188): 188 of 744 cases agree in every context (25.3%),
  199 differ only by AD1, and 357 are bootstrap gaps, each linked to the
  issue of its first blocker. The direct and macro-body contexts gave the
  same outcome in every case. With xfail and pending cases in the
  denominator (#1189), strict parity was 188 of 769 cases (24.45%); after
  the macro-body fixtures (#1191) and `sort`, `compare`, `re-matches` and a
  top-level `require` in the interpreter (#1233), it is 220 of 813 (27.06%).
  `make parity-report` reports it after each change. `make
  parity-baseline-check` fails CI on a new divergence (#1190). This ADR sets
  no target percentage.

## Validation

- `make docs-check` for this document and its index entry.
- The matrix issues (#1185–#1190) verify the contract against the suite.
- Their acceptance criteria include the runner's unit tests and the report's
  reproducibility.
