# ADR-0034 — Migrate to the optimization IR, promote it, and retire the direct path

- Status: **Proposed** (2026-12-26). Merging the delivery PR of #491 accepts this
  document. Accepting it changes no default: `--ir-opt none` stays the default until
  the promotion conditions below are met and approved.
- Date: 2026-12-26
- Tracking: [#491](https://github.com/EwertonDCSilv/clojure-compiler/issues/491)
  under epic [#490](https://github.com/EwertonDCSilv/clojure-compiler/issues/490);
  execution plan of epic
  [#1157](https://github.com/EwertonDCSilv/clojure-compiler/issues/1157).
- Supersedes in part: the "default remains `none`" clauses of
  [ADR-0014](0014-optional-optimization-ir.md) (§Decision, last paragraph) and of the
  [Optional Optimization IR Specification](../OPTIMIZATION_IR_SPEC.md) (§4.2 last
  bullet, §13.4), only under the promotion rule of this document.
- Related: [ADR-0015](0015-internal-value-root-and-abi-specialization.md) (experimental
  `adr15` bundle), [ADR-0006](0006-codegen-optimization.md) (safepoint invariant),
  [ADR-0009](0009-benchmark-performance-study.md) (Cormen as the blocking study).

## Context

The native compiler has two lowering paths. The direct path lowers the Analyzer AST
to Cranelift IR and is the default (`--ir-opt none`). The `safe` path runs the
`clojure-ir` crate on pure scalar islands, re-materializes the result, and hands every
other region to the direct path. It is an adapter, not a whole-function pipeline: the
direct path still owns emission in both modes.

ADR-0014 makes the IR optional for good. A default change requires a superseding ADR,
and neither ADR-0014 nor the specification states:

- when the direct path stops receiving work;
- what the compile-time, memory, and size cost of the IR may be;
- which server measurement blocks promotion; or
- what `--ir-opt none` means once the direct path is gone, and how to roll back.

The work to make the IR the single owner of emission (#496–#510, #1384, #508) needs
those answers before it starts, so that budgets are not chosen after the candidate is
measured.

### Measured cost of the current `safe` adapter

Same compiler (commit `f8620751`), warm runtime cache, 51 programs (20 lisp-bench,
30 Cormen, the Protobuf HTTP server), three alternating repetitions per
configuration, ratio `safe`/`none` on the sum of per-program medians:

| Metric | `--opt-level none` | `--opt-level speed` | Repeatability |
| --- | ---: | ---: | --- |
| Compiler `instructions:u` | 1.0149 (worst 1.0242) | 1.0144 (worst 1.0228) | CV 0.01% |
| Compiler CPU time | 0.9965 | 1.0130 | CV 7.5%: not a gate |
| Compiler maximum RSS | 1.0012 | 1.0015 | — |
| Executable size | 0.9968 | 0.9965 | deterministic |
| `.text` size | 0.9975 | 0.9968 | deterministic |

A typical build costs 188 ms of CPU, 1.16 G instructions, and 74 MiB of RSS. A
whole-function IR does more work than the adapter, so these values are the floor,
not the expected cost.

The raw samples are
[`benchmarks/results/ir-compile-cost-2026-12-26.tsv`](../../benchmarks/results/ir-compile-cost-2026-12-26.tsv)
(one row per build: program, repetition, modes, wall ns, `perf stat` task-clock and
`instructions:u`, GNU `time` maximum RSS, file and `.text` size). A versioned gate
tool for these budgets is part of E4.1a (#519).

## Decision

### D1. Strategy: complete the IR behind `safe`, then promote

| Alternative | Advantages | Disadvantages | Decision |
| --- | --- | --- | --- |
| Keep the island adapter | no new lowering | emission stays in `lib.rs`; root, frame, and call work cannot move to the IR | rejected |
| Complete the IR but keep it opt-in forever | no default risk | two paths forever; every fix and feature twice | rejected |
| Promote the adapter now | earliest default gain | the adapter still delegates emission; no single owner | rejected |
| Complete the whole-function IR opt-in, promote on evidence, retire the direct path after an escape period | one owner of emission at the end; reversible until retirement | two paths during the migration | **chosen** |

### D2. Pipeline and pass profile are separate

- `--ir-opt` selects a pipeline and a pass manifest:
  - `none` is the direct pipeline;
  - `safe` is the IR pipeline with the admitted pass manifest.
- The IR pipeline with an empty manifest (the *IR baseline*) is a harness and
  diagnostic configuration. It gets no public spelling until the retirement (D9).
- Once the integral IR mode (#508) lands, the IR pipeline has no silent fallback: an
  AST construct without an IR lowering is a build error in IR mode (specification
  §7.2). Until then the island adapter stays the `safe` implementation.
- Semantic slow paths (overflow, type guards, bounds, arity, exceptions) are part of
  the lowering, not a fallback, and stay explicit and tested.

### D3. Admission of a pass to `safe`

A pass joins the admitted manifest only when all of these hold:

1. **Correctness.** It has:
   - unit tests for a positive case, a similar non-transforming case, idempotence,
     and verifier preservation;
   - active conformance in both pipelines;
   - the differential fuzz in both pipelines.
2. **GC safety.** When the pass touches roots, frames, allocation, or the ABI:
   `CLJN_GC_STRESS=1` E2E, `make test-runtime-sanitize`, and the C harnesses.
3. **Cormen.** It passes the ADR-0014 rules in isolation and combined with the
   current manifest, at `--opt-level none` (the primary comparison) and at `speed`
   (the profile users run).
4. **Other suites.**
   - lisp-bench: `instructions:u` per program blocks and time is reported.
   - rewrite-clj: no case may get worse in `instructions:u`.
5. **Budgets.** It stays within the compile budgets of D4.

The ADR-0015 `adr15` bundle stays outside `safe` until it passes the same rule.

### D4. Compile budgets

The IR pipeline is compared with `--ir-opt none` on the same commit, over the 51
programs of the measured matrix:

| Metric | Limit | Kind |
| --- | --- | --- |
| Compiler `instructions:u` | ≤ 1.10× on the sum, ≤ 1.15× per program | blocking |
| Compiler maximum RSS | ≤ 1.10× per program | blocking |
| Executable size and `.text` | ≤ 1.00× per program (equal or smaller) | blocking |
| Compiler wall/CPU time | reported, with median and dispersion | informative |

These are ceilings, not allowances. The no-regression rule of the epic still applies
to execution time. The limits are fixed before any whole-function candidate is
measured, and a later change to them needs a new maintainer decision recorded in
this ADR. Instruction counts are compared on per-program medians of three
repetitions; size has no statistical margin.

### D5. HTTP no-regression rule

The server gate builds `examples/protobuffer/server.clj` like the HTTP contract
(`--opt-level speed`), as control (`--ir-opt none`) and candidate (`--ir-opt safe`)
from one commit. It runs `benchmarks/http/protobuf-ui/round.sh` with the
configuration of the control:

- `/v2/screen`, keep-alive, 32 connections, 4 `wrk` threads;
- 10 s warm-up and 30 s rounds;
- server on CPUs 2,3, `wrk` on CPUs 4,5,10,11, and a 1 GiB memory limit.

It blocks when any of these holds:

1. A response differs from the reference SHA-256, or a round has an error, timeout,
   or OOM.
2. `instructions:u` per valid response, counted with `perf stat` on the server, is
   above the control by more than the A/A spread of that counter (at most 0.5%).
3. Over 5 AB/BA pairs, throughput or P99 latency is worse with a paired 95% interval
   entirely on the worse side and a magnitude above the HTTP A/A margin. The margin
   is measured before the first candidate and is capped at 1% for throughput and 2%
   for P99. If the A/A cannot stay within those caps, the gate is inconclusive and
   blocks; the margin is not widened.
4. Peak server RSS is above the control by more than 2%.

A round that overlaps a build, a gate, or another benchmark is invalid. It is kept
and reported, never averaged. This rule applies to the promotion gate (E4.1b, #520)
and to every group that changes the runtime, the GC, allocation, the ABI, or the
generic call path.

### D6. Freeze of the direct path

- **Before #508 merges:** an optimization may still land in the direct path only in
  emission-context or operation modules that the IR backend reuses. Examples are
  `symbol_refs.rs` (per-function symbol references and `colocated` calls, #482) and
  `runtime_calls/*` (core intrinsics, #1380 and #1386). Never in the `lib.rs` AST
  walk. This is the sanctioned E2.1 exception of the epic plan.
- **After #508 merges:** the direct path receives only critical fixes:
  - miscompilation;
  - GC or memory safety;
  - a crash;
  - security.

  It also receives the changes needed to keep building against the shared runtime
  ABI. New optimizations go to the IR only.
- **New language constructs:** they lower through both paths until the default
  changes (D7). After that they may be IR-only, and the direct path reports them as
  an unsupported construct.

### D7. Default change

This ADR is the superseding decision that ADR-0014 requires. The default changes to
`safe` in E4.2 (#521) only when:

1. the E4.1 report (#519, #520) is versioned and passing. It covers:
   - Cormen at `none` and `speed`, with an aggregate wall-time gain of at least 3%;
   - lisp-bench and rewrite-clj (D3);
   - the HTTP rule (D5) and the budgets (D4);
   - active conformance and the differential fuzz in both pipelines;
   - GC stress, ASan, and UBSan;
2. the maintainer approves the change, and the approval is recorded in the Status of
   this ADR with the date and the report link.

No other ADR is needed for the change. Release builds, Cargo profiles, and
environment variables still never select the IR implicitly (specification §4.2).

### D8. Escape period

After the default changes, `--ir-opt none` still selects the direct path until both
hold:

1. at least one release with the IR as default has been published; and
2. no issue remains open for an IR-only miscompilation, GC or memory-safety defect,
   or crash.

Then #522 removes the direct lowering as a separate tidy PR.

### D9. `--ir-opt none` after the retirement

- `--ir-opt none` remains accepted. It selects the IR pipeline with the empty pass
  manifest: the IR baseline of D2.
- `--ir-opt safe`, the default by then, selects the admitted manifest.
- An unknown mode remains a CLI error.

Scripts keep working. `none` stays the control for isolating a pass defect. Its
output must stay observationally equal to `safe` on active conformance.

### D10. Rollback

- **Before the retirement:** users pass `--ir-opt none` at once. The project reverts
  the default by restoring `IrOptimizationMode::None` as the `unwrap_or` value of the
  build options in `clojure-native-cli/src/main.rs`, with its CLI tests, CHANGELOG
  entry, and documentation. A patch release ships it.
- **After the retirement:** the retirement is one revertable PR. Reverting it
  restores the direct path at the next release. Until then a defective pass is
  removed from the manifest, or the user selects `--ir-opt none` (empty manifest).
- **Precondition for E4.3 (#522):** the revert of the retirement PR must build and pass
  `make pre-push`, recorded in the PR.

## Consequences

### For other documents and the CLI

- **ADR-0014.** Its optional status and Cormen rules stay in force. Its "no default
  change" clause holds until D7 is met; then this ADR replaces it.
- **ADR-0015.** Unchanged. The bundle remains experimental and is admitted only
  through D3.
- **OPTIMIZATION_IR_SPEC.** §4.2 and §13.4 point to this ADR. When E4.2 lands, they
  describe the new default; when #522 lands, §4.1 describes `none` as the IR
  baseline (D9).
- **CLI.** No change now. E4.2 changes the default with its own failing-first CLI
  test. #522 changes the meaning of `none` with its own test.

### Positive

- Budgets and the server rule exist before the whole-function candidate is measured.
- The direct path has a known end and a bounded maintenance rule meanwhile.
- `none` keeps a useful meaning after the retirement.

### Negative

- During the migration the compiler keeps two paths, and fixes before the freeze may
  be needed twice.
- The ≤ 1.00× size limit can reject a pass that is faster but larger. Such a pass
  needs a new decision rather than a silent exception.
- The HTTP gate needs an A/A qualification that does not exist yet. Without it the
  rule blocks as inconclusive.

## Verification

This is a documentation decision. Its executable checks are `make docs-check` before
and after. Each later step brings its own failing-first test: the CLI default (E4.2),
the meaning of `none` (#522), and the rollback rehearsal (D10).
