---
paths:
  - "**/*.md"
  - "**/*.mdc"
  - "src/**/*.rs"
  - "src/**/*.c"
  - "src/**/*.clj"
---

# Documentation and contracts

Follow [DOCUMENTATION_STYLE](../skills/compiler-documentation/references/DOCUMENTATION_STYLE.md) rather than
introducing another documentation convention.

When using a book to justify a design or explanation, follow the
[book-reference policy](../../AGENTS.md#book-references) and cite the consulted
title and chapter/section. Distinguish the source principle from local implementation.

- Write technical documentation, comments, and docstrings in concise English.
  Preserve Portuguese diagnostics, CLI messages, and user-visible snapshots.
- Write GitHub wiki pages in English too, quoting Portuguese diagnostics and CLI
  output verbatim.
- Verify claims against current code and active fixtures. Mark future behavior as
  **Planned** and link its specification; accepted designs and issue closure are not
  implementation evidence.
- Use `//!` for Rust modules and `///` for public items, fields, and variants.
  Add executable examples and Errors/Panics/Safety sections only when applicable.
- Document C subsystem boundaries and each exported `cljn_*` contract immediately
  before the function: allocation, roots, ownership, ABI, errors, and useful complexity.
- Give compiled-core and stdlib functions accurate docstrings, including eagerness,
  supported arities, limits, and relevant differences from Clojure/JVM.
- Use `INVARIANT:`, `SAFETY:`, `ABI:`, and `GC:` for non-obvious contracts.
  Keep contract documentation with its implementation; avoid unrelated cleanup.
- Update the relevant `CHANGELOG.md` Unreleased category and run `make docs-check`.
  Never edit generated `target/doc` output.
- Limit project-page changes to performance information. Preserve the existing
  layout, feature copy, release/snapshot badges and conformance counters in
  `docs/index.html` and `docs/i18n.js`; do not synchronize compiler tasks into them.
  Publish benchmark data and charts through the documented Make targets. Keep
  implementation progress in Markdown documentation and the roadmap.
