---
paths:
  - "src/compiler/clojure-analyzer/**"
  - "src/compiler/clojure-ir/**"
  - "src/compiler/clojure-codegen/**"
  - "src/compiler/clojure-native-cli/**"
  - "src/stdlib/**"
  - "benchmarks/**"
---

# Performance evidence

Read the affected optimization ADR, [OPTIMIZATION_IR_SPEC](../../specs/OPTIMIZATION_IR_SPEC.md),
and the applicable [benchmark methodology](../../benchmarks/README.md).

Consult *Engineering a Compiler* for optimization/data-flow/register-allocation
principles and *Modern X86 Assembly Language Programming* for x86 assembly analysis;
see the [book references](../../AGENTS.md#book-references). Verify instruction costs
against the actual target and measurements rather than treating the book as a timing oracle.

- Establish correctness before timing. Preserve workloads, checksums, fixture
  expectations, and the control compiler/profile throughout a comparison.
- Use `benchmarks/cormen/compare-ir.sh` for paired native comparisons. It supports
  separate `--control-compiler` and `--candidate-compiler` builds as well as explicit
  IR profiles. Follow the applicable ADR's repetitions and scale; the usual Cormen
  gate uses at least seven alternating pairs at scale 25.
- Report aggregate, chapter, and per-case results, including wall time, CPU, memory,
  and dispersion. A checksum pass, compile-time improvement, or one fast run does
  not prove an execution-time improvement.
- Tidy work preserves generated artifacts where possible; otherwise use the
  required Cormen A/B gate. Do not mix a new optimization into a structural PR.
- Keep default, opt-in `safe`, and experimental profiles distinct. Promote a pass
  or default only after its admission gate passes; never infer promotion from an ADR.
- Publish benchmark results only when requested by the task. Use
  `make benchmark-page-refresh` for the ten-round dashboard publication contract;
  keep investigation output under ignored `target/` or a temporary directory.
