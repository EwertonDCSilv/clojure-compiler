---
paths:
  - "src/compiler/**/*.rs"
  - "benchmarks/**/*.rs"
---

# Rust code quality

These rules are mandatory for every new or modified Rust function, type, and module.
They complement [Project structure](project-structure.md),
[Documentation](documentation.md), [ADR-0011](../../specs/adr/0011-rust-crate-unit-testing-strategy.md),
and [ADR-0012](../../specs/adr/0012-rust-crate-modularization.md); they do not replace
the file-size gate in `config/rust-file-size-baseline.json`.

## Function size and shape

- Keep a function focused on one responsibility that its name states completely. If
  the name needs "and", or a comment separates phases inside the body, extract the
  phases into named functions.
- Target at most **40 lines** per function body. A new function above **60 lines**, or
  an existing function that grows past that limit, requires an explicit justification
  in the PR description (for example, a single exhaustive `match` that would lose
  clarity when split). Lines are a review signal, not a target to game.
- Keep nesting at most **3 levels** (block, loop, `match`, closure). Prefer guard
  clauses, early `return`, `?`, `let ... else`, and extracted helpers to deep
  `if`/`match` pyramids.
- A `match` with large arms delegates each non-trivial arm to a dedicated function
  (`Prim::Add => self.gen_add(args)`), so the dispatcher stays readable and each case
  can be tested separately.
- Accept at most **5 parameters**. Group related inputs into a named struct, and
  replace `bool` flags with an `enum` or separate functions that state the intent.
- Do not compress code (long chained one-liners, removed line breaks, packed
  closures) to satisfy a size limit. Split by responsibility instead.

## Modularization

- Respect the ADR-0012 file targets: production modules up to 400 lines (800 hard
  limit for new code), `lib.rs`/`main.rs` facades up to 250 lines (500 limit).
  A facade re-exports and composes; it does not accumulate algorithms.
- Split a growing module by domain responsibility (`roots.rs`, `primitives.rs`,
  `escape.rs`), never into `utils`, `common`, `helpers`, or `misc`.
- Use the narrowest visibility: private by default, then `pub(super)`,
  `pub(crate)`, and finally `pub` only for the crate's documented API. Do not widen
  visibility merely to reach an item from a test.
- Keep dependency direction acyclic and aligned with the reader → analyzer → IR →
  codegen pipeline. A lower layer never imports a higher one.

## Testability

- Separate decisions from effects. Compute plans, layouts, and transformations in
  pure functions that take inputs and return values; keep I/O, process state,
  Cranelift builder mutation, and logging in thin outer functions.
- Pass collaborators explicitly (parameters, small traits, or context structs).
  Do not introduce global mutable state, `static mut`, or hidden singletons.
- Every extracted function with a non-trivial branch receives unit tests in
  `src/compiler/<crate>/tests/unit/<module>/mod.rs`, preserving the existing
  `#[cfg(test)]`/`#[path]` pattern. Cover normal, boundary, and error cases.
- Prefer small domain types (newtypes, enums) over raw integers, strings, and
  tuples so invalid states are unrepresentable and test inputs stay readable.

## Errors, panics, and `unsafe`

- Return `Result` with a domain error or existing diagnostic type for recoverable
  failures. Propagate with `?`; do not erase context with `.ok()` or `_ =>` arms.
- Do not use `unwrap`, `expect`, `panic!`, `unreachable!`, or unchecked indexing in
  production paths unless the condition is a proven internal invariant. State that
  invariant immediately above the call with `// INVARIANT:`.
- Every `unsafe` block has a `// SAFETY:` comment proving its preconditions, and every
  `unsafe fn` has a `# Safety` doc section. Keep `unsafe` blocks minimal.
- Rust/C boundary types and constants carry `ABI:` or `GC:` markers that name their
  counterpart in `src/compiler/clojure-codegen/runtime/`.

## Mandatory documentation

- Every module and crate starts with `//!` explaining its responsibility, inputs,
  outputs, invariants, and pipeline position (enforced by `make docs-check`).
- Every `pub`/`pub(crate)` function, type, field, variant, and trait has `///`
  documentation stating **what** it does, its meaningful parameters and result, and
  side effects. Add `# Errors`, `# Panics`, `# Safety`, and executable `# Examples`
  whenever they apply.
- Every private function longer than **15 lines**, or whose correctness depends on a
  non-obvious algorithm, invariant, ownership rule, span calculation, termination
  argument, or complexity, has a `///` doc comment. Do not restate the signature.
- Use intra-doc links (`[`Form`]`) for types and functions; keep them valid under
  `cargo doc --no-deps --document-private-items`.

## Idioms and lints

- Code must be clean under `cargo fmt` and `cargo clippy` as configured by the
  repository gates. Do not add `#[allow(...)]` without a comment explaining why the
  lint does not apply; never suppress a lint crate-wide to make a change pass.
- Prefer iterators, `Option`/`Result` combinators, and borrowing over manual index
  loops and unnecessary `clone()`. Clone only when ownership is actually required.
- Name items for their domain meaning (`root_slot_count`, not `n2` or `tmp`). Keep
  constants named and documented instead of repeating magic numbers.

## Existing debt

Functions already above these limits (for example in
`clojure-codegen/src/lib.rs`) are grandfathered debt. A behavioral change must not
grow them in net lines; extract the touched responsibility in a preceding tidy under
[Tidy First](../skills/tidy-first/references/TIDY_FIRST.md) when that reduces the risk of the change.
No automated function-length gate exists yet; reviewers enforce these limits.

## Review checklist

- Each new or modified function has one responsibility, ≤ 60 lines, ≤ 3 nesting
  levels, and ≤ 5 parameters, or a recorded justification.
- New logic is reachable from a focused unit test without widening visibility.
- Public and non-trivial private items have accurate `///`/`//!` documentation.
- No unjustified `unwrap`, `expect`, `unsafe`, `#[allow]`, or global state was added.
