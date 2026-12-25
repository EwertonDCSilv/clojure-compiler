# ADR-0031 — Bootstrap interpreter on the C runtime's values

- Status: **Proposed** (2026-12-24). Merging the delivery PR of #1204 accepts this
  document.
- Date: 2026-12-24
- Tracking: discovery [#1204](https://github.com/EwertonDCSilv/clojure-compiler/issues/1204)
  under epic [#1182](https://github.com/EwertonDCSilv/clojure-compiler/issues/1182);
  the adopted alternative is [#1279](https://github.com/EwertonDCSilv/clojure-compiler/issues/1279).
- Related: [ADR-0005](0005-bootstrap-strategy.md) (bootstrap interpreter),
  [ADR-0030](0030-bootstrap-aot-semantic-parity.md) (parity contract),
  [RUNTIME_SPEC](../RUNTIME_SPEC.md), [MEMORY_MODEL](../MEMORY_MODEL.md),
  [NUMERIC_CONTRACT](../NUMERIC_CONTRACT.md).

## Context

The bootstrap interpreter (`clojure-interp`) has its own value model,
`clojure_value::Value`: reference-counted Rust values. Before #1279, vectors
were copy-on-write `Rc<Vec<Value>>` and maps and sets insertion-ordered pair
vectors. The executable uses the C runtime's `Value`: a tagged word, persistent
vectors and HAMT maps, and a precise mark-sweep collector over a shadow stack.
ADR-0030 requires the two engines to agree on observables, and #1200 and #1201
already pin the numeric and hash contracts the two sides share.

This discovery asks whether the interpreter should compute with the C runtime's
values instead, so that one implementation of every collection and numeric
operation serves both engines.

### Proof of concept

`clojure-native-cli/tests/bootstrap_values_poc.rs` times the same workload in
three layers. The vector workload is `(conj [] 0 … n-1)`, then the sum of
`(nth v i)`. The map workload is `(assoc {} i i)` for each `i`, then the sum of
`(get m i)`. The layers are:

- `interp`: the interpreter evaluating the Clojure loop, end to end;
- `value`: only the `clojure-value` work that the interpreter's `conj`, `assoc`,
  `nth` and `get` perform;
- `c-runtime`: the same operations through the runtime ABI (`cljn_conj`,
  `cljn_assoc`, `cljn_nth`, `cljn_get`), rooting the live collection on the shadow
  stack around each call, as a foreign caller must. Every crate forbids
  `unsafe_code`, so a C driver compiled with the runtime makes these calls. The
  calls cross the same C ABI that a Rust FFI caller would use.

All three layers return the same checksums. The test is ignored by default:

```text
cargo test --release -p clojure-native-cli --test bootstrap_values_poc -- --ignored --nocapture
```

Measured on 2026-12-24 on an AMD Ryzen 5 8600G with GCC 14.2 and a release
build, one run per row:

| Workload | n | `interp` ms | `value` ms | `c-runtime` ms |
| --- | ---: | ---: | ---: | ---: |
| vector | 1 000 | 6.17 | 2.17 | 0.20 |
| vector | 4 000 | 48.43 | 31.40 | 0.67 |
| vector | 16 000 | 568.59 | 405.68 | 1.71 |
| map | 1 000 | 10.62 | 6.24 | 0.49 |
| map | 4 000 | 97.55 | 77.33 | 1.76 |
| map | 16 000 | 1 679.17 | 1 206.89 | 4.92 |

The value layer accounts for 70% of the interpreter's time at n = 16 000 and
grows quadratically. Each `conj` copies the vector, and each `assoc` copies the
pairs and then searches them linearly. The C runtime's persistent structures
are 240× faster at that size. Evaluation itself costs about 5 µs per loop
iteration, which is the difference between `interp` and `value` divided by the
2n iterations.

### Costs of adoption

The PoC also showed what the interpreter would have to take on:

- **An unsafe boundary.** Every crate forbids `unsafe_code`. The interpreter
  would need an FFI crate that loads or links the runtime and declares its
  entry points. The Rust declarations already exist for codegen
  (`runtime/abi.tsv`), but nothing in the compiler process calls them.
- **Roots that are not LIFO.** The shadow stack fits generated code, whose
  frames nest. The interpreter keeps values in environments, closures, globals,
  macro tables and lazy sequences whose lifetimes do not nest. Each of those
  values would need a handle in a root table, registered with
  `gc_register_roots` (#1208), plus an indirection on every access.
- **Non-local exits.** Runtime errors throw with `longjmp` (`100_exceptions.c`).
  A `longjmp` across Rust frames skips their destructors, which is undefined
  behavior. Every call would therefore need a C trampoline that catches the
  exception and returns it as a value. Fatal paths call `die()`, which exits the
  process. Inside the compiler, that would end the build instead of reporting a
  diagnostic.
- **A C toolchain at compiler build time.** Today `cargo build` needs no C
  compiler; one is needed only when a program is linked. Linking the runtime
  into the compiler would add a `build.rs` that compiles it.
- **One global heap.** The runtime's collector and its interning tables are
  process globals. Two interpreters, or a session that runs several builds
  (#1193), would share one heap.

The benefit the PoC measured comes from algorithmic complexity, not from sharing
C code. Persistent structures in safe Rust remove the quadratic cost without any
of these risks.

## Decision

Rejected: the bootstrap interpreter keeps its own value model and does not
compute with the C runtime's values.

The adopted alternative is #1279. It adds to `clojure-value` a persistent vector
(a 32-way trie with a tail) and a persistent hash map and set (HAMT), both in
safe Rust. They use the C runtime's hash and node layout (`42_hash_maps.c`,
`86_hasheq.c`), so iteration order also matches the AOT engine. The shared
contracts remain the specifications and the shared tables:

- `NUMERIC_CONTRACT.md` (#1200);
- the JVM hash (#1201);
- the expansion vocabulary of ADR-0029;
- the conformance baseline of ADR-0030.

## Alternatives

- **Link the runtime into the compiler and wrap each value in a handle.**
  Rejected for the costs above: an unsafe boundary, a handle table on every
  access, a C trampoline on every call, a C compiler for `cargo build`, and a
  process-wide heap. The benefit is the same as that of the adopted alternative.
- **Generate the interpreter's collections from the C runtime's sources.**
  Rejected: translating C to Rust would copy the runtime's invariants without
  its tests, and the two copies would drift.
- **Run macro bodies by compiling them to native code.** Out of scope here.
  This is an execution strategy (ADR-0004), not a value model, and it would
  still need the build-time heap that this ADR rejects.

## Consequences

- The interpreter still has two value models to keep in step. ADR-0030's
  parity baseline (`make parity-baseline`) remains the gate that detects
  divergence.
- #1279 removes the quadratic cost. Its acceptance criterion is the `value`
  layer of this PoC within 10× of the `c-runtime` layer at n = 16 000. With
  `PVec`, `PMap` and `PSet` in place, a `--release` run of the PoC at
  n = 16 000 measures the vector workload at 2.36 ms in the `value` layer
  against 2.52 ms in `c-runtime`, and the map workload at 12.11 ms against
  6.06 ms.
- The PoC stays in the CLI suite as an ignored test, so a later proposal can
  measure again with the same workload.

## Validation

- The PoC test passes: all three layers produce the same checksums for
  n = 1 000, 4 000 and 16 000.
- `make docs-check` covers this document's links.
