# Explicit reader resolution context

Tracking: [#70](https://github.com/EwertonDCSilv/clojure-compiler/issues/70),
[#10](https://github.com/EwertonDCSilv/clojure-compiler/issues/10),
[#11](https://github.com/EwertonDCSilv/clojure-compiler/issues/11).
Implementation: [`context.rs`](../src/compiler/clojure-reader/src/context.rs).

## Delivered contract

`Resolver` is an owned snapshot of a current namespace and explicit alias, Var and
symbolic class bindings. Its fields are private; builders consume a snapshot and
lookups borrow it immutably. Clone before deriving an independently modified copy.
Ordered maps make snapshot formatting stable, and lookup results are independent of
insertion order. The API has no global state, callbacks, class loader or analyzer
dependency and performs no I/O or source evaluation.

Callers validate namespace spelling and supply canonical `Name` values, using their
namespace/name split. `Resolver::new` does not create namespaces, infer core bindings,
discover Vars or verify that a class exists. Class identities remain source symbols,
not JVM objects. Caller-provided bindings are the complete resolution environment unless the caller
selects `with_clojure_core()`. This opt-in adds pinned core/default class identities;
existing explicit bindings win. It does not add runtime functions.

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

`read_all` remains structural: ordinary keywords work, while auto-keywords require
context (E0023). `read_all_with_context` clones one explicit snapshot for the read;
`ns` forms remain data and do not modify that snapshot.

`read_source` starts from an explicit resolver and applies only literal top-level
`ns` declarations after each complete form. It tracks literal aliases, named refers,
imports, core exclusions/renames and top-level Var declarations in source order.
See [syntax-quote policy and limits](SYNTAX_QUOTE_SPEC.md). Revisited namespaces
reuse bindings declared earlier in that source. Quoted, discarded and nested `ns`
forms do not change the context; nothing is evaluated or loaded. This is not general
namespace/macro execution or validation of every namespace clause.

## Incremental reading

`FormReader` reads the same forms one top-level form at a time. `FormReader::new`,
`with_context` and `for_source` select the structural, fixed-snapshot and source
modes above, and `read_all`, `read_all_with_context` and `read_source` are loops over
`read_one`, so sequential reads return exactly the forms, spans and first error of a
whole read. The contract of `read_one` is:

- `Ok(Some(form))` for a form, including `nil`;
- `Ok(None)` at end of input after trivia only, repeated on every later call;
- the form's error when input ends inside it (E0004 for an open collection, E0033
  for a prefix without its form, E0007 for an open string), never end of input.

The cursor (`offset`) stops right after the last character of the form returned,
so no trailing trivia or following character is consumed; the next call skips that
trivia. Spans stay byte ranges of the whole buffer, so line and column remain
continuous across reads, with CR, LF and CRLF each ending one line. After an error
the reader returns the same diagnostic again rather than resuming mid-form. The
reader works on one complete buffer: a caller that receives input in fragments
reads the concatenated text, and a fragment that ends inside a form reports that
form's end-of-input error.

CLI `read`/`build` and each loaded dependency file use source mode with an explicit
`user` default with the opt-in identity profile. `:as-alias` does not request a
dependency file. Prefix libspec reader qualification does not extend the separate dependency loader's supported grammar.
The bootstrap interpreter and native runtime `read-string` retain their own contracts.

Auto-keywords resolve `::name` through the current namespace and `::alias/name`
through an existing alias. Empty tokens report E0018, malformed auto-keyword grammar
E0025, missing context E0023 and unknown aliases E0024, with full-token byte spans.
Ordinary keyword/symbol grammar outside this branch remains tracked separately.

| Feature | Context operation | Status / tracking |
| --- | --- | --- |
| Auto-resolved keywords | Strict current namespace / alias lookup | Delivered in #10 |
| Syntax quote | Ordinary symbol/class/Var resolution, then expansion | Delivered in #11 |
| Namespaced maps | Strict current namespace (`#::{}`) or alias (`#::a{}`) lookup before key qualification | Delivered in #20 |
| Metadata class identities | Symbolic class lookup; no class loading | **Planned**, #24 |

The context-resolver normal, syntax-quote boundary and unknown-alias A–E cases
are active. The context capability is complete in the frozen reader catalog.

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

## Auto-keyword differential evidence

`tests/auto_keywords.rs` exercises the fixed/structural/source modes, namespaces,
aliases, token grammar, UTF-8 spans and source isolation. A second pinned JVM oracle
compares 12 valid and 13 invalid tokens using an explicit resolver:

```bash
java -cp '/path/to/local-clojure-1.12.5-jars/*' clojure.main \
  src/compiler/clojure-reader/tests/fixtures/auto_keywords/oracle.clj
```

`::1` is a valid value whose qualified printed keyword is not reader-round-trippable
on the JVM. Its expected fixture records printed text; native assertions compare the
actual keyword identities. Grammar and resolution follow the pinned
[LispReader implementation](https://github.com/clojure/clojure/blob/clojure-1.12.5/src/jvm/clojure/lang/LispReader.java)
and [reader reference](https://clojure.org/reference/reader#_literals).
