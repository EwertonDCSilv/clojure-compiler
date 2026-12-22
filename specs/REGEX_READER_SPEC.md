# Opaque regex reader literals

Tracking: [#13](https://github.com/EwertonDCSilv/clojure-compiler/issues/13),
[#371](https://github.com/EwertonDCSilv/clojure-compiler/issues/371),
[Pedestal roadmap](ROADMAP_PEDESTAL.md).
Implementation: [regex.rs](../src/compiler/clojure-reader/src/regex.rs) (reader),
[regex_dialect.rs](../src/compiler/clojure-analyzer/src/regex_dialect.rs) (build-time
validation and lowering), `runtime/99_regex_{syntax,parse,program,match}.c` (engine).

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
strings nor callable functions.

## Native compilation (#371)

[ADR-0022](adr/0022-native-regex-engine.md) defines the engine: a closed
`java.util.regex.Pattern` dialect compiled by the C runtime to a priority NFA
(Pike VM), with no regex dependency or foreign resource.

- **Validation.** The analyzer's recognizer walks the runtime parser's grammar
  over each evaluated literal and reports, at the literal's span, **E0150** for a
  construct outside the dialect and **E0151** for an invalid pattern or one above
  the ADR-0022 §8 limits. Both sides run the shared table
  `tests/regex/dialect_table.inc` and produce the same Portuguese message, whose
  index counts UTF-16 units.
- **Lowering.** A valid literal becomes
  `(clojure.core/__cljn-regex-literal "<source-id>:<offset>:pattern" "pattern")`.
  The core compiles it on first evaluation and returns the same Pattern
  afterwards, so each literal site is `identical?` to itself, while two literals
  are different objects, as on the JVM. Macro expansion gives the expanded forms
  the macro call's offset, so the pattern text keeps the literals of one
  expansion apart (#981); two literals with the same text in one expansion share
  a Pattern, where the JVM compiles one per occurrence.
- **Values.** A Pattern is an ADR-0021 host object of class
  `java.util.regex.Pattern` whose slots hold the source string and the compiled
  program (a byte buffer). `str` returns the source; `pr` and `print` write
  `#"source"`; equality is identity; `instance?` works.
- **Matching.** `re-matches`, `re-find` and `re-seq` (pattern and string) return
  nil, the match, or the vector of the match and each group (nil when unset),
  with Java's leftmost-first, code-point, line-terminator and
  zero-length-iteration results; `re-seq` is eager and advances one code point
  past an empty match.
- **API (#372).** `re-pattern` and `Pattern/compile` compile at run time and
  throw `java.util.regex.PatternSyntaxException` (an IllegalArgumentException)
  whose Portuguese message names the problem, the UTF-16 index and the pattern;
  constructs the JVM accepts but the dialect excludes throw too. `Pattern/quote`
  and `.pattern` follow the JVM. `clojure.string/split`, `replace` and
  `replace-first` take a Pattern with Java's split and replacement rules; a
  reference to a missing group throws `ex-info` `{:kind :index-out-of-bounds}`
  where the JVM throws IndexOutOfBoundsException, and a replacement function
  returning a non-string throws `:unsupported-host-call`.
- Quoted regex literals (`'#"x"`, also inside quoted collections and syntax-quote
  templates) evaluate to the same site-cached Pattern as an unquoted literal, as the
  JVM reader already yields a Pattern (#404); E0150/E0151 still apply.

The JVM reader calls `Pattern.compile` while reading. This native structural reader
retains closed patterns without semantic validation, including invalid patterns such
as `#"["`, `#"("` and `#"\q"`; native analysis rejects them when they are evaluated.
This is an explicit phase difference: a malformed pattern in a form that is never
analyzed (for example inside a discarded or unevaluated macro argument) is accepted.

The `regex-validation-deferred` conformance case records the E0151 build rejection
as `expected-diff`; `regex-native-execution` pins E0150 for a lookbehind, which is
valid on the JVM but outside the dialect. The general JVM oracle supports successful reader/build-run targets,
so the dedicated manual oracle checks the three JVM read-time rejections and the
phase difference. The frozen boundary scenario therefore does not claim strict parity.
The separate native runtime `read-string` and data-reader contracts are unchanged.

## Evidence and reproduction

```bash
cargo test -p clojure-reader --test regex
cargo test -p clojure-interp --test regex
cargo test -p clojure-native-cli --test regex
cargo test -p clojure-analyzer regex_dialect
cargo test -p clojure-codegen --test runtime_c runtime_regex_engine_suite
make compatibility
make pedestal-upstream-audit
```

Four reader tests, two bootstrap tests and the CLI boundary test failed with E0012
before implementation. Five reader integration tests now cover the pinned patterns,
raw escapes/newlines, full EOF spans, syntax quote/placeholders and deferred validation.
Bootstrap tests cover category, identity and explicit string conversion. For #371,
the CLI checks read/eval/build success and the E0150/E0151 diagnostics; the analyzer
and the C harness `runtime_regex.c` run the shared dialect table; the C harness also
checks 57 match results recorded from Clojure 1.12.5 and runs every prefix of every
table pattern under the sanitizers; and the `regex-literals` conformance case
compares 20 lines of `re-matches`/`re-find`, identity and printing output with the
JVM.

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
for lexical escaping, framing and readable output. Pattern-engine semantics are in
[ADR-0022](adr/0022-native-regex-engine.md).
