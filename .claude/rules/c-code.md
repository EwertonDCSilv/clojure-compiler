---
paths:
  - "src/compiler/clojure-codegen/runtime/**"
  - "src/compiler/clojure-codegen/runtime.c"
  - "src/compiler/clojure-codegen/tests/c/**"
  - "src/compiler/clojure-codegen/tests/fuzz/**"
---

# C runtime code quality

These rules are mandatory for every new or modified C function and runtime
fragment. They complement [Runtime safety](runtime-safety.md),
[Documentation](documentation.md), [RUNTIME_SPEC](../../specs/RUNTIME_SPEC.md),
[MEMORY_MODEL](../../specs/MEMORY_MODEL.md), and the
[runtime module guide](../../src/compiler/clojure-codegen/runtime/README.md).

Fragments are concatenated in a fixed order. The amalgamation (`runtime_all.c`,
`CC` builds, the JVM bridge) is one translation unit; the default build compiles
each module of `runtime_modules::MODULES` as its own unit under
`CLJN_SPLIT_RUNTIME` (#1210). Splitting a file creates neither a new ABI nor a
standalone library. A helper one module uses from another is declared
`CLJN_INTERNAL` in `02_internal.c`, never added to the ABI; keep `core` free of
references to optional modules (`make runtime-modules-check`).

## Function size and shape

- One function, one responsibility. Separate argument validation, computation,
  allocation, and the effect (syscall, throw, output) into distinct steps; extract a
  `static` helper when a step exceeds a few lines.
- Target at most **40 lines** per function body. A new function above **60 lines**,
  or an existing one that grows past that limit, requires an explicit justification
  in the PR description.
- Keep nesting at most **3 levels**. Use guard clauses and early returns for invalid
  input; avoid `else` after a branch that returns, throws, or calls a fatal path.
- Accept at most **5 parameters**; pass related data through a documented struct.
- One statement per line and braces on every `if`/`for`/`while` body. Do not pack
  multiple statements on one line to satisfy size limits; the existing
  `-Wno-misleading-indentation` exception must not grow.
- Name constants with `enum` or `#define` and a comment; do not repeat magic
  numbers for sizes, tags, or limits.

## Modularization

- Each fragment owns one subsystem listed in the runtime README. Target at most
  **500 lines** per fragment; a fragment above **800 lines** (for example
  `130_io.c`) is split by responsibility (files, paths, streams, rebinding) when it is
  next changed materially, in a preceding tidy.
- When adding or moving a fragment, update `runtime_all.c`, the
  `embed_runtime_modules!` invocation in `src/lib.rs`, and the README table in the
  same order.
- Give every helper not part of the ABI `static` linkage and a subsystem prefix
  (`io_`, `vec_`, `hamt_`). Only documented ABI entry points use the `cljn_` prefix.
- Do not create catch-all fragments. Shared low-level helpers belong to the
  earliest fragment that owns their concept (`00_types.c`, `10_gc.c`).

## Memory, ownership, and GC

- Document ownership for every pointer that crosses a function boundary: who
  allocates, who frees, and whether ownership transfers.
- Free every temporary allocation on every path, including error paths. For
  functions with several resources, use a single `cleanup:` label rather than
  duplicated release code, except where a throwing path (`cljn_throw`, `longjmp`)
  makes the release impossible; then release before throwing.
- Every heap `Value` live across an allocation or safepoint is rooted; every
  `cljn_gc_push` is balanced by `cljn_gc_popn` on all non-throwing paths. Mark the reasoning
  with `GC:` comments.
- Check the return value of every syscall and libc allocation or I/O call; map
  `errno` through the subsystem's error helper instead of ignoring it.
- Use `size_t` for sizes and indices into buffers, and check arithmetic for
  overflow before allocating or indexing. Justify every pointer cast with `SAFETY:`.

## Testability

- Keep parsing, encoding, hashing, and other pure algorithms in `static` functions
  that do not perform I/O or throw, so `tests/c/runtime_unit.c` can call them
  through its same-translation-unit include without widening the ABI.
- Isolate effects (filesystem, sockets, environment, process exit) in thin wrapper
  functions around those pure helpers.
- Every new `cljn_*` entry point is covered by the C harnesses (`runtime_unit.c`,
  `runtime_abi.c`, or `runtime_errors.c`) and, when reachable from generated code, by
  a compiled E2E case. Parsers exposed to external input also receive fuzz seeds.
- Do not add global mutable state outside the documented runtime state. Any new
  global is `static`, initialized deterministically, and documented with
  `INVARIANT:`.

## Mandatory documentation

- Every fragment starts with a subsystem header block (enforced by
  `make docs-check`) stating responsibility, ownership policy, and `ABI:`/`GC:`
  constraints.
- Every exported `cljn_*` function has an immediately preceding contract comment
  (enforced by `make docs-check`) stating: purpose, accepted `Value` types,
  allocation behavior, rooting requirements for inputs, ownership of returned
  buffers, failure behavior (return value, throw, fatal path, or `longjmp`), and
  complexity when meaningful.
- Every `static` function longer than **15 lines**, or that allocates, roots,
  frees, throws, or implements a non-trivial algorithm, has a contract comment with
  the same structure.
- Keep `ABI:` comments synchronized with their Rust counterpart in
  `clojure-codegen/src/runtime_abi.rs` and name the counterpart symbol.
- An entry point or data object that generated code imports is a row of
  `runtime/abi.tsv`, in declaration order. Change its C signature there and run
  `make runtime-abi`, which regenerates the prototypes of `runtime/01_abi.c`;
  the Rust declarations read the same table. After a change that can alter what
  a function allocates, throws, writes, or reads, run `make runtime-abi-gc` to
  rewrite its `gc` and `effects` columns.
- Runtime diagnostics passed to `die()` or thrown to users stay in Portuguese;
  comments are in English.

## Lints and sanitizers

- Code must pass `scripts/lint-c.sh` (`-std=c11 -Wall -Wextra -Werror` and the
  listed warnings). Do not add `#pragma` warning suppressions or new `-Wno-*` flags.
- Run `make test-runtime` during development and `make test-runtime-sanitize` before
  delivering any change to allocation, pointers, exceptions, ABI, or I/O.

## Existing debt

Existing functions and fragments above these limits are grandfathered. A
behavioral change must not grow them in net lines; extract the touched
responsibility in a preceding tidy under [Tidy First](../skills/tidy-first/references/TIDY_FIRST.md)
when it reduces risk. No automated function-length gate exists yet; reviewers
enforce these limits.

## Review checklist

- Each new or modified function has one responsibility, ≤ 60 lines, ≤ 3 nesting
  levels, and ≤ 5 parameters, or a recorded justification.
- Every allocation is released or transferred on every path; GC push/pop is
  balanced; syscall failures are handled.
- Pure logic is reachable from the C unit harness without widening the ABI.
- Fragment headers and `cljn_*`/non-trivial `static` contracts are accurate.
- `lint-c.sh` and the sanitizer gate pass without new suppressions.
