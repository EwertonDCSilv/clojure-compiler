# Syntax-quote reader expansion

Tracking: [#11](https://github.com/EwertonDCSilv/clojure-compiler/issues/11),
part of [Pedestal source compatibility](ROADMAP_PEDESTAL.md).
Implementation: [syntax_quote.rs](../src/compiler/clojure-reader/src/syntax_quote.rs).

## Delivered contract

The reader expands backtick templates into spanned constructor forms. Nonempty
lists use `clojure.core/seq` and `concat`; vectors, maps and sets additionally use
`apply` with their respective constructor. Empty lists use `clojure.core/list`.
Keywords, numbers, strings and characters are self-evaluating; nil, booleans and
resolved symbols and opaque regex literals use `quote`. Generated operators are qualified in `clojure.core`.

Unquote contributes its operand; collection splicing contributes a sequence to
`concat`. A root splice reports E0026. Standalone `~x` and `~@xs` read as qualified
unquote forms, matching the JVM reader. Native analysis rejects unsupported calls
with E0101. Reading does not execute unquoted code or user macros.

Explicit metadata is normalized and expanded through `with-meta`. Keyword, symbol,
string, vector and map descriptors are supported inside templates. Nested metadata
merges with outer keys winning. Line/column-only metadata adds no wrapper; meaningful
metadata retains the full explicit map. Invalid descriptors or targets report E0027.
Unquoted operands retain structural metadata; general metadata normalization
outside expanded template nodes remains separately tracked under #24.

## Resolution and generated identities

Fixed-context reading consumes exactly the caller's `Resolver`. Structural reading
preserves otherwise unresolved names; it does not invent a JVM namespace. Syntax
quote preserves special forms and member names, resolves constructors through class
bindings, and resolves qualified prefixes through classes before aliases. Bare names
use class, Var, then current namespace precedence.

`Resolver::new` stays empty. The opt-in `with_clojure_core()` profile supplies only
identities: 679 public core Vars and 96 default classes exported from Clojure 1.12.5.
Explicit caller bindings win. CLI source reading selects this profile; newly declared
namespaces inherit the profile independently. Literal named refers/renames, imports,
core exclusions/renames and top-level `def`/`defn`/`defn-`/`defmacro`/`defonce`/`defmulti`
names update subsequent snapshots. Quoted, discarded and nested declarations do not.
Dynamic declarations, `:refer :all`, macro-generated Vars and full namespace validation
require evaluation and remain outside this policy. Classes are symbolic identities;
no JVM, reflection or class loading is involved.

Gensyms are cached per template. Nested templates have independent scopes; repeated
names share one identity within their template. Native names use source ID and a
read-local ordinal, making repeated reads deterministic. Callers must use distinct
source IDs for distinct buffers in a compilation. JVM global numeric IDs differ;
the dedicated oracle renames identities bijectively while preserving namespaces,
sharing and distinction across templates.

Container spans refer to the source template; generated operators have point spans
in that buffer. Unquoted operands retain their original UTF-8 byte ranges.

## Compatibility limits

Native maps and sets expand in source order. JVM hash traversal can reorder entries,
constructor arguments and side effects in splices. The source-order conformance case
is explicitly `expected-diff`; it is not strict structural or evaluation-order parity.

Reader expansion does not itself execute templates. Inside user macros (#212/#213)
templates run in the build-time interpreter, and since issue #214 the compiled
pipeline lowers `quote` of constant data and symbols. A template evaluated at
runtime still needs native `seq` and a variadic `concat`, which the native core does
not provide yet. Since issue #218 the compiled pipeline resolves
`clojure.core/`-qualified primitives, built-in forms, core macros and definition
forms like their unqualified spelling; core functions absent from the native subset
still fail. General collection and symbol templates can therefore read successfully
and still fail native compilation.
Numeric/keyword templates and direct numeric unquote have native execution and
GC-stress coverage. A core identity entry is not a claim that its function executes.

## Reproduction and evidence

```bash
cargo test -p clojure-reader --test syntax_quote
cargo test -p clojure-native-cli --test syntax_quote
cargo test -p clojure-test-support --test reader_reference
make compatibility
make pedestal-upstream-audit
```

The offline reader fixture compares 48 expanded forms, including nested templates,
gensym identity, collections, metadata and resolution. Twelve invalid inputs check
native codes/spans and JVM rejection. The manual JVM check requires local pinned
JARs and downloads nothing:

```bash
java -cp '/path/to/clojure-1.12.5-jars/*' clojure.main \
  src/compiler/clojure-reader/tests/fixtures/syntax_quote/oracle.clj
```

The same command with `--export` prints canonical expansions for explicit review.
`scripts/reader-resolution-export.clj` prints the identity profile and special forms.
The data directory records version, Java reference, counts and JAR/file SHA-256
hashes; `reader_reference` verifies the checked-in profile offline. These exports
are maintainer operations, never normal build/test dependencies.

Algorithm references: *Engineering a Compiler*, second edition, §5.5 (Symbol Tables),
for explicit name-to-identity environments, and the pinned
[Clojure 1.12.5 LispReader](https://github.com/clojure/clojure/blob/clojure-1.12.5/src/jvm/clojure/lang/LispReader.java)
for language-specific expansion and resolution. JVM checks verify behavior rather
than asserting that another language's reader grammar applies here.
