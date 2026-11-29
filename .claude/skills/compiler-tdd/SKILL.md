---
name: compiler-tdd
description: Implement or fix compiler, interpreter, runtime, CLI, or compiled Clojure behavior with a failing-first test and the appropriate integration or conformance contract.
---

# Compiler TDD

Read [AGENTS.md](../../../AGENTS.md), the
[TDD and conformance rule](../../rules/tdd-and-conformance.md), and the language
code-quality rule for the files you will touch. The complete policy, including test
placement, fixture-status semantics, and review boundaries, is in
[references/TDD_WORKFLOW.md](references/TDD_WORKFLOW.md); read it the first time you
use this skill in a session.

For algorithm choices, consult the relevant compiler book sections listed in
[Book references](../../../AGENTS.md#book-references), and cite what was actually read.

## Workflow

1. **Classify.** Confirm the change is behavioral. A behavior-preserving refactor
   follows the [tidy-first skill](../tidy-first/SKILL.md) instead; a mixed change is
   split first.
2. **Locate the owning layer.** Reader, analyzer, IR, codegen, C runtime, compiled
   core, or CLI. Pick the matching test layer:
   - parser/analyzer: module unit test on the form, AST, span, or diagnostic;
   - lowering/optimization: a positive case, a similar case that must not transform,
     and an observable semantic assertion;
   - runtime tags, collections, ABI, rooting, ownership, or errors: C harness;
   - user-visible language behavior: CLI E2E or conformance fixture.
3. **Red.** Write the smallest test that expresses the missing behavior or reproduces
   the bug. Run it and confirm it fails for the intended reason, not because of the
   harness, fixture, or environment. Assert the specific error code, span, exit status,
   or value; a bare `is_err()` is not a contract.
4. **Green.** Implement only what the test needs, in the owning layer. Rerun the
   focused test, then the crate's or subsystem's neighboring tests.
5. **Refactor.** Improve names and structure within scope, update docstrings and
   contract markers (see the [compiler-documentation skill](../compiler-documentation/SKILL.md)),
   and rerun the tests after each meaningful step. Never weaken the original
   assertion or replace it with a broad snapshot.
6. **Integrate.** Add or update the end-to-end or conformance contract for any change
   that crosses a boundary (Rust/C ABI, GC, filesystem, process, stage-to-stage).
   Promote unexpected passes that are stable; never bless output to hide a failure.
7. **Widen validation.** Choose from `cargo test -p <crate>`, `make test-runtime`,
   `make test-runtime-sanitize`, `make compatibility`, and `make docs-check` according
   to the subsystem, then run `make pre-commit` and `make pre-push`.
8. **Report.** State the Red command and its failure, the Green command, and every
   broader gate that actually ran.

## Exceptions

Documentation-only, lint/CI configuration, characterization-protected refactors, and
test-only additions for existing behavior do not need a manufactured failure. Run the
closest structural or executable baseline before and after, and explain the exception
in the handoff.

Use the [runtime-gc-safety skill](../runtime-gc-safety/SKILL.md) for allocation, ABI,
and rooting, and the [compiler-performance skill](../compiler-performance/SKILL.md)
for optimizations.
