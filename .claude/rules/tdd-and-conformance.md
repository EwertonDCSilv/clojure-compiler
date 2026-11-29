---
paths:
  - "src/**"
  - "tests/**"
---

# TDD and executable compatibility

Follow [TDD_WORKFLOW](../skills/compiler-tdd/references/TDD_WORKFLOW.md),
[TESTING_STRATEGY](../../specs/TESTING_STRATEGY.md), and the
[conformance contract](../../specs/conformance/README.md).

- Run the smallest regression or feature test before changing production behavior;
  confirm that it fails for the intended reason. Implement the minimum, rerun it,
  then refactor and exercise neighboring and integration contracts.
- Place Rust unit tests in `src/compiler/<crate>/tests/unit/<module>/mod.rs`.
  Preserve private access through the existing `#[cfg(test)]`/`#[path]` pattern.
  Keep crate integration tests, CLI E2E, and runtime C harnesses at their own layers.
- Assert observable values, diagnostics, spans, errors, and side effects. Cover
  normal, boundary, and error cases; optimization tests also need a rejection case.
- `active` is blocking supported behavior; `xfail` must fail for its declared
  reason; `pending` is inventory, not implementation. Investigate unexpected passes
  and promote only complete, stable support.
- Preserve exact fixtures and pinned sources. Review intentional expectation and
  checksum changes; never bless output or weaken assertions to conceal a failure.
- Tests must be isolated and bounded. Native verification stays offline and does
  not require Java; the pinned Clojure/JVM oracle is an explicit, separate operation.
- Documentation, configuration, and protected tidies use the relevant structural
  baseline before and after. Explain the applicable failing-first exception.
