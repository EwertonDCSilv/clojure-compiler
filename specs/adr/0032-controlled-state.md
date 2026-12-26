# ADR-0032 — Ownership of controlled state

- Status: **Proposed**
- Date: 2026-12-26
- Tracking: [#40](https://github.com/EwertonDCSilv/clojure-compiler/issues/40)
  under [#39](https://github.com/EwertonDCSilv/clojure-compiler/issues/39).
- Contract: [Controlled state](../CONTROLLED_STATE_SPEC.md).

## Context

Both the native executable and the bootstrap interpreter expose persistent
values alongside references that can be mutated. Their storage and lifetime
mechanisms differ. The language contract defines when updates are observable,
and each execution engine owns the representation needed to enforce it.

## Decision

Use the C runtime for tagged storage, object identity, mutable slots,
transient edit tokens, external handles and GC tracing. Keep policy that can
operate on those primitives in compiled Clojure. Examples include Var root
redefinition, dynamic scope setup and restoration, and reference callbacks.
The analyzer and codegen enforce lexical rules, emit roots, and select
internal transient mutation only at an ownership boundary they can prove.

The Rust bootstrap interpreter retains its own value ownership and
evaluation context. It implements the same public observations where
supported. Representation convergence follows
[ADR-0031](0031-bootstrap-on-the-c-runtime-values.md). The
[bootstrap/AOT parity contract](0030-bootstrap-aot-semantic-parity.md) governs
documented differences.

## Alternatives

- Implement all state operations in C. This gives one runtime boundary for
  compiled programs and duplicates high-level semantics that Clojure can
  express over rooted primitives.
- Put all storage and mutation in Clojure. This requires exposing GC and
  native handle mechanisms to ordinary library code and moves ownership
  checks away from the structures they protect.
- Move native mutable storage into Rust. This introduces another lifetime
  boundary at the C ABI and still requires every Rust-held C value to be
  rooted. A representation migration needs its own evidence and scope.

## Consequences

Persistent values may be shared safely. A mutable reference exposes only the
updates defined by its interface. Changes to representation must preserve the
compatibility cases and pass the rooting, lifecycle and performance gates
linked from the controlled-state contract.
