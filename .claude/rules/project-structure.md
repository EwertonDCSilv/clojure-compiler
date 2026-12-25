---
paths:
  - "src/**"
  - "tests/**"
  - "Cargo.toml"
---

# Compiler structure

Read [AGENTS.md](../../AGENTS.md), [ARCHITECTURE](../../specs/ARCHITECTURE.md),
[COMPILER_PIPELINE](../../specs/COMPILER_PIPELINE.md), and
[ADR-0012](../../specs/adr/0012-rust-crate-modularization.md) for the affected boundary.

For compiler algorithms and stage design, consult *Engineering a Compiler* and
*Writing a C Compiler* through the [book references](../../AGENTS.md#book-references).
Use their principles within the existing Clojure/Cranelift architecture.

- Rust crates live in `src/compiler/`; compiled namespaces live in `src/stdlib/`.
  The embedded bootstrap core is `src/compiler/clojure-native-cli/src/core_compiled.clj`.
- Keep source forms/spans in the reader, resolution and semantic checks in the
  analyzer, backend-neutral transformations in `clojure-ir`, and Cranelift lowering
  in `clojure-codegen`. The CLI composes these stages and loads source dependencies.
- Runtime C fragments under `src/compiler/clojure-codegen/runtime/` form one
  translation unit in the amalgamation and one per runtime module in the default
  build (#1210). A file split does not create a new ABI or standalone library.
- Use domain-specific modules and the least visibility needed. Do not create broad
  `utils`, `common`, or `misc` modules, or expose internals just to simplify tests.
- Follow ADR-0012's file-kind limits and `config/rust-file-size-baseline.json`.
  Split by responsibility; do not compress code or grow grandfathered files to
  evade the size gate.
- Reuse existing facilities before adding dependencies or abstractions. Keep
  unrelated restructuring separate under [Tidy First](../skills/tidy-first/references/TIDY_FIRST.md).
