# Opaque regex reader literals

Tracking: [#13](https://github.com/EwertonDCSilv/clojure-compiler/issues/13),
[Pedestal roadmap](../ROADMAP_PEDESTAL.md).
Implementation: [regex.rs](../src/compiler/clojure-reader/src/regex.rs).

## Delivered contract

`#"pattern"` produces a distinct `Form::Regex(Arc<str>)`, never a string form. The
payload is raw lexical pattern text between the quotes. Backslash protects exactly
the following scalar from delimiter recognition; both remain in the payload.
String escapes are not decoded. Empty patterns, Unicode, embedded line endings,
quoted characters, Java-only escapes, lookarounds and backreferences remain data.

An unescaped quote terminates the token. EOF, including a backslash without a next
scalar, reports Portuguese E0028 over the complete token's UTF-8 byte range,
including `#`. Following forms and delimiters are not consumed. Pattern characters
such as `%2` are atomic to anonymous-function placeholder rewriting. Syntax quote
wraps a regex in `quote`, matching the JVM expansion.

Reader-produced forms print with their regex delimiters and round-trip with identical
raw text and category. Structural form equality compares pattern text. Callers that
construct `Form::Regex` directly must supply a lexically framed token interior;
this public data constructor does not validate arbitrary pattern strings.

The bootstrap interpreter preserves `Value::Regex(Arc<str>)` through direct evaluation,
quote and collections. Shared source-literal identity survives clones and repeated
evaluation; separately read patterns are distinct. This matches JVM pattern identity
without introducing a compiled engine. `pr-str`, `print-str` and printing retain
regex delimiters; explicit `str` returns the raw pattern text. Regex values are neither
strings nor callable functions. Native analysis rejects evaluated regex literals with
E0100; no pattern may silently compile as a string.

## Engine decision and JVM difference

No regex dependency, matcher, native ABI, GC tag or foreign resource is introduced.
**Planned:** select and integrate the native matching engine, validate its supported
pattern grammar and implement the required core/string regex APIs in a separately
estimated runtime task. Engine selection must cover the actual Pedestal dependency
corpus and explicitly reject unsupported syntax; another engine's grammar must not
be substituted for Java Pattern without a compatibility decision.

The JVM reader calls `Pattern.compile` while reading. This native structural reader
retains closed patterns without semantic validation, including invalid patterns such
as `#"["`, `#"("` and `#"\q"`. This is an explicit phase difference, not a claim that
these patterns match or execute. Malformed literal framing fails now; native build
rejects even well-framed valid patterns until execution support exists.

The `regex-validation-deferred` conformance case records the build rejection as
`expected-diff`. The general JVM oracle supports successful reader/build-run targets,
so the dedicated manual oracle checks the three JVM read-time rejections and the
phase difference. The frozen boundary scenario therefore does not claim strict parity.
The separate native runtime `read-string` and data-reader contracts are unchanged.

## Evidence and reproduction

```bash
cargo test -p clojure-reader --test regex
cargo test -p clojure-interp --test regex
cargo test -p clojure-native-cli --test regex
make compatibility
make pedestal-upstream-audit
```

Four reader tests, two bootstrap tests and the CLI boundary test failed with E0012
before implementation. Five reader integration tests now cover the pinned patterns,
raw escapes/newlines, full EOF spans, syntax quote/placeholders and deferred validation.
Bootstrap tests cover category, identity and explicit string conversion; CLI checks
read/eval success and E0100 native rejection.

The manual oracle uses cached Clojure 1.12.5 JARs and downloads nothing:

```bash
java -cp '/path/to/clojure-1.12.5-jars/*' clojure.main \
  src/compiler/clojure-reader/tests/fixtures/regex/oracle.clj
```

It verifies 17 valid patterns and read-back, four malformed literals, three declared
validation differences, literal line endings and bootstrap identity/printing behavior.
Its `--export` mode prints expectations for explicit review. Normal tests are offline
and require no JVM. The six pinned original Pedestal entries now pass reading; only
the protocol entry builds. The other standalone builds reach missing dependencies;
source bytes and hashes remain unchanged.

Algorithm references: *Engineering a Compiler*, second edition, §2.2 (Recognizing
Words), for the character/state scanner, and the pinned
[LispReader RegexReader](https://github.com/clojure/clojure/blob/clojure-1.12.5/src/jvm/clojure/lang/LispReader.java)
and [Pattern printer](https://github.com/clojure/clojure/blob/clojure-1.12.5/src/clj/clojure/core_print.clj)
for lexical escaping, framing and readable output. Pattern-engine semantics remain a
separate contract.
