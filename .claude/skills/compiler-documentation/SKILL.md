---
name: compiler-documentation
description: Write or review compiler specifications, Rust API documentation, native C ABI contracts, or compiled Clojure docstrings against executable behavior and the repository documentation style.
---

# Compiler documentation

Read [AGENTS.md](../../../AGENTS.md) and the
[documentation rule](../../../.claude/rules/documentation.md).

Compare each claim with the owning implementation and active fixtures. Document
inputs, results, errors, allocation, roots, ownership, and relevant JVM differences
where they belong. Use the repository's Rust/C/Clojure conventions and contract
markers; mark unimplemented behavior as **Planned**.

Keep the edit aligned with the task, update the relevant Unreleased entry, and run
`make docs-check`. For documentation-only work, compare the structural gate before
and after; do not alter fixture bytes or generated documentation.
