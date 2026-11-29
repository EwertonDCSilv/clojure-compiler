---
name: compiler-documentation
description: Write or review compiler specifications, Rust API documentation, native C ABI contracts, or compiled Clojure docstrings against executable behavior and the repository documentation style.
---

# Compiler documentation

Read [AGENTS.md](../../../AGENTS.md), the
[documentation rule](../../rules/documentation.md), and the language code-quality
rule for the files you will touch. The full style guide, with the Rust, C, and
Clojure templates and the review checklist, is in
[references/DOCUMENTATION_STYLE.md](references/DOCUMENTATION_STYLE.md); open the
template for the language you are documenting before writing.

## Workflow

1. **Verify before writing.** Compare each claim with the owning implementation and
   active fixtures. Describe current behavior only; mark the rest **Planned** and link
   its spec or ADR. Accepted designs and closed issues are not implementation evidence.
2. **Choose the template.**
   - Rust crate or module: `//!` stating responsibility, inputs and outputs,
     boundary invariants, and pipeline position.
   - Rust public item, field, or variant: `///` plus `# Errors`, `# Panics`,
     `# Safety`, and an executable `# Examples` only where they apply.
   - C fragment: subsystem header block. Exported `cljn_*`: an immediately preceding
     contract stating allocation, input rooting, returned-buffer ownership, failure
     behavior, and meaningful complexity.
   - Clojure `defn`: docstring with result, eagerness or laziness, supported arities,
     failures, and observable JVM differences.
3. **Mark critical contracts** with the exact prefixes `INVARIANT:`, `SAFETY:`,
   `ABI:`, and `GC:`. Place cross-language markers on both the Rust and C sides and
   name the counterpart symbol or file.
4. **Keep language boundaries.** Technical text is concise English; diagnostics, CLI
   messages, and user-visible snapshots stay in Portuguese and are never translated.
5. **Stay in scope.** Document the contract the change touched; leave unrelated
   cleanup for a separate commit. Never edit `target/doc` or byte-exact fixtures.
6. **Validate.** Update the relevant `CHANGELOG.md` Unreleased entry and run
   `make docs-check`. For documentation-only work, compare that gate before and
   after the edit.

## Review checklist

Apply the checklist at the end of the reference guide: every claim is verifiable in
current code, public parameters, errors, and side effects are unambiguous, layouts
and root lifetimes carry `ABI:`/`GC:` markers, source offsets name their unit, Rust
examples compile as doctests, and no behavior or expected result changed.
