---
name: compiler-performance
description: Investigate or validate native compiler optimizations, generated code, IR profiles, or runtime performance with correctness checks and controlled paired benchmarks.
---

# Compiler performance

Read [AGENTS.md](../../../AGENTS.md), the
[performance rule](../../../.claude/rules/performance.md), and the affected ADR.

Use the relevant optimization and assembly books in
[Book references](../../../AGENTS.md#book-references) to form hypotheses; verify
them against generated code and target-specific measurements.

Define the exact control and candidate and establish equal results before measuring.
Use the existing Cormen paired runner with explicit compilers/profiles, repetitions,
and scale. Inspect aggregate and individual-case regressions, CPU, memory, and noise.
Do not modify workloads, checksums, or defaults to obtain a passing result.

Report observed measurements separately from projected instruction-level savings.
Keep experimental work outside admitted profiles until its gate passes, and do not
publish investigation artifacts into the dashboard without task authorization.
