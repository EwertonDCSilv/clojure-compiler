---
paths:
  - "src/compiler/clojure-codegen/**"
  - "src/compiler/clojure-native-cli/**"
  - "src/stdlib/**"
---

# Runtime, ABI, and GC safety

Read [RUNTIME_SPEC](../../specs/RUNTIME_SPEC.md),
[MEMORY_MODEL](../../specs/MEMORY_MODEL.md), and the affected subsystem contract.
For rooting changes, also read [CODEGEN_GC_SAFETY_GATES](../../specs/CODEGEN_GC_SAFETY_GATES.md).
For native I/O, read [IO_SPEC](../../specs/IO_SPEC.md).

- Keep Rust declarations, runtime symbols, calling conventions, tags, and layouts
  synchronized. Document changed contracts on both sides with `ABI:`/`GC:` markers.
- Every heap `Value` live across allocation or a safepoint must remain rooted.
  Check temporary-root accounting and frame balance across branches, loops, calls,
  returns, and exception unwinding.
- Cached runtime state must be initialized on every path before use. In particular,
  the initial definition of `gc_sp_var` must dominate later flushes and reads.
- Preserve rooting and resource cleanup across `longjmp`, `finally`, `binding`, and
  `with-open`. State whether failures return, throw a catchable value, or terminate.
- Run focused C unit/public-ABI integration tests and `make test-runtime-sanitize`
  for runtime memory, ABI, exception, or I/O changes.
- Rooting/codegen changes also require `cargo test -p clojure-native-cli`, including
  the compiled E2E GC-stress cases. C-only sanitizer harnesses do not exercise the
  interaction between generated code and the collector.
- Bound manual GC-stress reproductions with `timeout` and a memory limit. The
  proposed stress wrapper and dominance checker in the safety spec are **Planned**;
  do not claim those tools exist or that a sanitizer run replaces compiled E2E.
