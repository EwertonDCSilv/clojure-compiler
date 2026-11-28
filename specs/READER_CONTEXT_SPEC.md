# Explicit reader resolution context

Tracking: [#70](https://github.com/EwertonDCSilv/clojure-compiler/issues/70).
Implementation: [`context.rs`](../src/compiler/clojure-reader/src/context.rs).

## Delivered contract

`Resolver` is an owned snapshot of a current namespace and explicit alias, Var and
symbolic class bindings. Its fields are private; builders consume a snapshot and
lookups borrow it immutably. Clone before deriving an independently modified copy.
Ordered maps make snapshot formatting stable, and lookup results are independent of
insertion order. The API has no global state, callbacks, class loader or analyzer
dependency and performs no I/O or source evaluation.

Callers validate namespace spelling and supply canonical `Name` values, using their
namespace/name split. The API does not create namespaces, infer core bindings,
discover Vars or verify that a class exists. Class identities remain source symbols,
not JVM objects. Caller-provided bindings are the complete resolution environment.

| Operation | Result |
| --- | --- |
| `current_namespace()` | Supplied namespace |
| `resolve_alias(alias)` | Exact alias mapping or `None` |
| `resolve_var(symbol)` | Exact supplied Var identity or `None` |
| `resolve_class(symbol)` | Exact supplied symbolic class identity or `None` |

These responsibilities match the four operations of the local Clojure 1.12.5
`LispReader.Resolver` interface. A concrete snapshot keeps the native contract
immutable instead of accepting arbitrary stateful resolver callbacks.

## Modes and resolution

`ReaderContext::Structural` is the default mode and preserves ordinary symbols
verbatim. `ReaderContext::Resolved(&resolver)` borrows one explicit snapshot.

`resolve_symbol` handles ordinary symbol identities in this order:

1. Preserve the input in structural mode.
2. Use an exact class mapping when present.
3. For a qualified symbol, expand a known alias or preserve the literal namespace.
4. For an unqualified symbol, use an exact Var mapping or the current namespace.

Thus `s/join` can resolve to `clojure.string/join`, while an unmapped `other/x`
retains `other/x`. An ordinary qualified symbol does not imply that its qualifier
must be an alias. Special forms, generated symbols, constructors, member syntax
and collection expansion belong to their consuming syntax features.

`resolve_namespace(alias, span)` is the strict operation for syntax that requires
resolution. `None` requests the current namespace; `Some(alias)` requires a known
alias. Failure returns a Portuguese diagnostic with the exact supplied source-byte
span: E0023 for structural/missing context, E0024 for an unknown alias. It never
silently substitutes the current namespace for a missing alias.

This separation applies the explicit name-to-identity environment described in
*Engineering a Compiler*, second edition, §6.3 (Name Spaces). Clojure-specific
precedence and alias behavior are verified with the pinned JVM reader.

## Integration boundary

`read_all` and the CLI remain structural. This delivery adds the resolution API;
it does not add a context parameter that current syntax would ignore. The following
parser consumers are **Planned**, with context passed explicitly when implemented:

| Feature | Context operation | Tracking |
| --- | --- | --- |
| Syntax quote | Ordinary symbol/class/Var resolution, then syntax-specific expansion | #10 |
| Auto-resolved keywords | Strict current namespace / alias lookup | #11 |
| Namespaced maps | Strict namespace lookup before key qualification | #20 |
| Metadata class identities | Symbolic class lookup; no class loading | #24 |

The existing context-resolver A–E fixtures contain auto-keywords or syntax quote.
They remain `pending` until those consumers work. Completing the API alone does not
increase the frozen reader-support percentages or advance an upstream first blocker.

## Executable evidence

`tests/context.rs` exercises three input/expected fixtures (namespace, alias and
absent context), strict errors/spans, class-versus-Var precedence and independent
snapshots used concurrently. Run from the repository root:

```bash
cargo test -p clojure-reader
make reader-syntax-coverage
make compatibility
make pedestal-upstream-audit
```

The optional JVM oracle uses actual syntax quote and keyword reading under an
explicit `LispReader.Resolver`, with source evaluation disabled. It compares the
same three fixtures and verifies namespace/alias lookup and unknown-alias rejection:

```bash
java -cp '/path/to/local-clojure-1.12.5-jars/*' clojure.main \
  src/compiler/clojure-reader/tests/fixtures/context/oracle.clj
```

The script rejects versions other than 1.12.5 and resolves/downloads no dependency.
JVM availability is not required by the native tests. Structural missing-context
diagnostics are a native API contract, not an assertion of JVM error-text parity.
