# Controlled state

Tracking: [#40](https://github.com/EwertonDCSilv/clojure-compiler/issues/40).
Representation ownership follows [ADR-0032](adr/0032-controlled-state.md).
The [runtime specification](RUNTIME_SPEC.md) and [memory model](MEMORY_MODEL.md)
define layouts and GC boundaries.

| Category | Identity and observation | Ownership and updates |
| --- | --- | --- |
| Lexical bindings | Names resolve to values in their lexical scope. Closures capture those values. | A binding does not confer ownership of a mutable referent. `recur` supplies new values at the recursion target. Assignment to ordinary lexical bindings is rejected. |
| Persistent collections | Equality is structural where collection contracts allow it. Metadata is separate from equality and hashing. | An update returns a new value and preserves the original. Unchanged nodes may be shared. |
| Vars | A Var represents a named slot. Dereference observes its current value. Metadata belongs to the Var. | In compiled code, `alter-var-root` supports global `def` and anonymous local Vars. During an active binding it changes the bound value. A compiled `defn` or macro root rejects mutation. |
| Atoms and volatiles | Each cell has its own identity. Dereference observes its latest value. | Mutators operate on the cell. Atoms support watch callbacks. The single-threaded native runtime offers no cross-thread synchronization guarantee. |
| Dynamic bindings | Lookup observes the innermost active binding. Nested scopes and exception unwinding restore prior values. | The current compiled runtime uses one thread. Per-thread isolation is **Planned** in [#45](https://github.com/EwertonDCSilv/clojure-compiler/issues/45). |
| Transients | A vector transient freezes into a persistent value and invalidates its edit token. Boxed map and set transients return the stored persistent value and remain usable. | A vector transient owns the nodes editable by its token and copies shared nodes before editing. Each map or set transient owns its box. Uniform freeze errors are **Planned** in [#46](https://github.com/EwertonDCSilv/clojure-compiler/issues/46). |
| External resources | Their handles represent resource identity. Printing follows the supported host or resource contract. | File paths name resources. Readers and writers own or borrow handles according to the [I/O contract](IO_SPEC.md). Closing a resource and reclaiming its handle are distinct actions. |

Readable persistent collections print their elements, with record and metadata
behavior documented in the [language scope](LANGUAGE_SCOPE.md). Vars have
Var syntax, while an atom, volatile or resource may have an opaque rendering.
An opaque rendering does not carry a serialization or round-trip guarantee.
`with-meta` on a persistent value preserves its equality. Mutating metadata
on an atom or Var preserves that reference's identity.

A repeated top-level `def` retains the Var and replaces its value. A repeated
`defn` replaces the callable definition. A namespace alias can repeat with
the same target. A conflicting declaration is rejected before reflection.

GC traces the values held by live mutable cells and collections. A mutable
slot must retain a valid tagged value at every allocation point. The
non-moving mark-sweep collector needs no generational write barrier. Code
that allocates must root each live heap operand, including callbacks and
values passed to mutators. See the [GC safety gates](CODEGEN_GC_SAFETY_GATES.md).

Wrong-type operations follow their API's exception contract. Vector use
after `persistent!` currently terminates the compiled process with a
diagnostic. Its fixture records the difference from the JVM exception.
Explicit `close` satisfies resource lifecycle requirements. GC cleanup remains
a fallback where the I/O contract defines it.

## Validation

| Observable contract | Evidence |
| --- | --- |
| Atom and volatile mutation | [References fixture](../tests/conformance/level-b-semantics/references/atoms-volatiles-delays/case.toml) and [watch fixture](../tests/conformance/level-c-stdlib/clojure-core/atom-watches/case.toml) |
| Var identity, reads and metadata | [Var fixture](../tests/conformance/level-b-semantics/references/var-objects/case.toml) and [metadata fixture](../tests/conformance/level-c-stdlib/clojure-core/var-metadata/case.toml) |
| Nested dynamic scopes | [Restoration fixture](../tests/conformance/level-b-semantics/io/reentrant-dynamic-bindings/case.toml) |
| Transient freeze and allocation | [Invalidation fixture](../tests/conformance/level-b-semantics/collections/transients/use-after-persistent/case.toml) and [GC stress fixture](../tests/conformance/level-b-semantics/collections/transients/bulk-build-gc-stress/case.toml) |
| Historical versions and independent transient branches | [Seeded history fixture](../tests/conformance/level-b-semantics/collections/controlled-state-histories/case.toml) |

`make compatibility CONFORMANCE_ARGS='--level B --area semantics/collections'`
includes the seeded property case. Its CI budget is three fixed seeds,
64 updates per collection per seed, and a 15-second case timeout with GC stress.

`make compatibility` runs the executable contracts. Run
`make test-runtime-sanitize` for changes to rooting, allocation or mutable
storage. The [testing strategy](TESTING_STRATEGY.md) defines the benchmark
and checksum gates for changes to generated code and collection hot paths.
