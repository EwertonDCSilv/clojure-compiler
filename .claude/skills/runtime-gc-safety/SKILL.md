---
name: runtime-gc-safety
description: Change or review native allocation, GC roots, shadow-stack frames, Rust/C ABI, exception unwinding, or I/O resource ownership, including generated-code safety tests.
---

# Native runtime safety

Read [AGENTS.md](../../../AGENTS.md) and the
[runtime-safety rule](../../../.claude/rules/runtime-safety.md).

Trace live heap values and owned resources through allocation, calls, branches,
returns, and unwind paths. Inspect the matching Rust declaration and C definition
for every changed ABI contract. Check that cached state is initialized before all
uses and that temporary roots and frames are balanced.

Reproduce the defect at the owning layer, then test the boundary as well. For
rooting/codegen, execute compiled CLI E2E under its existing GC-stress cases in
addition to the C sanitizer harnesses. Bound manual reproductions and distinguish
implemented checks from the proposed gates in the safety specification.
