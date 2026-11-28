---
name: compiler-tdd
description: Implement or fix compiler, interpreter, runtime, CLI, or compiled Clojure behavior with a failing-first test and the appropriate integration or conformance contract.
---

# Compiler TDD

Read [AGENTS.md](../../../AGENTS.md) and the
[TDD and conformance rule](../../../.claude/rules/tdd-and-conformance.md).

For algorithm choices, consult the relevant compiler book sections listed in
[Book references](../../../AGENTS.md#book-references), and cite what was actually read.

Identify the owning pipeline layer and run its smallest missing-behavior test before
editing production code. Record the intended failure, implement the minimum, and
rerun focused and neighboring tests. Add the cross-boundary E2E/conformance contract
when needed, preserving diagnostics, spans, and fixture integrity.

Use the runtime-safety rule for allocation/ABI/rooting and the performance rule for
optimizations. Report the Red and Green commands and integration gates that actually
ran. For a documented failing-first exception, record the same structural baseline
before and after instead of manufacturing a failure.
