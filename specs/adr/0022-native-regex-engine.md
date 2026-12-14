# ADR-0022 — Native regular expressions: a Java Pattern subset over a priority NFA

- Status: **Accepted** (2026-12-06, by the maintainer). Contracts change only as
  each delivery slice (#371/#372) lands.
- Date: 2026-12-06; accepted 2026-12-06
- Tracking: [#370](https://github.com/EwertonDCSilv/clojure-compiler/issues/370),
  slice 1 of epic [#264](https://github.com/EwertonDCSilv/clojure-compiler/issues/264);
  delivery slices [#371](https://github.com/EwertonDCSilv/clojure-compiler/issues/371)
  and [#372](https://github.com/EwertonDCSilv/clojure-compiler/issues/372).
- Supersedes, as its slices land, the **Planned** engine paragraph of
  [REGEX_READER_SPEC](../REGEX_READER_SPEC.md) and the `split needs regex` limit
  of [STANDARD_LIBRARY_SCOPE](../STANDARD_LIBRARY_SCOPE.md).
- Related: ADR-0019 (upstream Pedestal source), ADR-0021 (host-class registry and
  the UTF-16 string unit).

## Context and evidence

Regex literals are read since #13 (`Form::Regex`), but native analysis rejects
every evaluated literal with E0100. Unchanged library source needs regex before
step 5 of the Pedestal roadmap can close: `clj-commons.format.exceptions` and
`clj-commons.ansi`, required by `io.pedestal.internal`, `io.pedestal.log` and
therefore `io.pedestal.interceptor.chain`, use literals, `re-matches` and
`clojure.string/split`. The pinned native audit stops `io.pedestal.log` at
`str/split` with a regex in `clj_commons/ansi.clj`.

The pinned corpus (`tests/upstream/pedestal/0.8.2-beta-10`) contains 28 distinct
regex literals in 12 sources, plus dynamic patterns: `re-matches` (13 calls),
`str/split`/`string/split` (10), `string/replace`/`str/replace` (5, some with
string arguments), `re-pattern` (4), `Pattern/quote` (2), `re-find` (1) and
`(instance? Pattern x)` (2). There are no lookarounds, backreferences, possessive
quantifiers, named groups or Unicode property classes. The inventory is in the
appendix.

Semantics checked against Clojure/JVM 1.12.5 for this decision:

- matching works on code points: `.` matches one surrogate pair, and `..` does
  not match it;
- leftmost-first priority, not leftmost-longest: `(re-find #"a|ab" "ab")` is
  `"a"`, and `(re-find #"(a|ab)(c|bcd)" "abcd")` is `["abcd" "a" "bcd"]`;
- `$` without MULTILINE also matches before one final line terminator;
- `.` excludes line terminators (including `\r`) unless DOTALL (`(?s)`);
- `(?i)` folds ASCII only (no UNICODE_CASE): `(?i)é` does not match `É`;
- in `(?x)` mode, whitespace is ignored inside character classes too, while
  `\Q…\E` keeps it;
- `clojure.string/split` drops trailing empty strings unless the limit is
  negative, and splitting `""` gives `[""]`;
- empty matches advance one position in `re-seq`: `(re-seq #"a*" "baa")` is
  `("" "aa" "")`;
- an invalid pattern throws `java.util.regex.PatternSyntaxException`, a subclass
  of IllegalArgumentException;
- patterns compare by identity and print as `#"…"`; `str` returns the source.

*Engineering a Compiler* (2nd ed., §2.4.1–2.4.3, pp. 45–48) frames the choice:
Thompson's construction builds an NFA whose states have at most two ε-moves, and
simulating that NFA as a set of states runs in time proportional to the input,
while the subset construction can produce exponentially many DFA states. The
book treats recognizers without capture groups; the priority and capture
bookkeeping below adapts that simulation to Java's submatch semantics.

## Decision

1. **Dialect.** A closed subset of `java.util.regex.Pattern` syntax:
   - literals and escapes `\\ \. \$ \^ \* \+ \? \( \) \[ \] \{ \} \| \/ \-`,
     `\t \n \r \f \e \0ooo \xhh \uhhhh`, and `\Q…\E` quoting;
   - `.`, `^`, `$` (Java's end rule), `\A`, `\z`, `\Z`, `\b`, `\B`;
   - classes `[…]`, `[^…]`, ranges, and `\d \D \w \W \s \S` inside and outside
     classes, with Java's ASCII definitions; nested class unions and
     intersections (`[a-z&&[^e]]`) are outside the dialect;
   - groups `(…)` (numbered captures), `(?:…)`, alternation `|`;
   - quantifiers `* + ? {n} {n,} {n,m}`, greedy or lazy (`?` suffix), with
     `m ≤ 1000`;
   - inline flags `(?imsx)` and `(?imsx-imsx)` at any position, and scoped
     `(?imsx:…)`; `i` is ASCII-only, `x` follows Java's comments mode.

   Everything else is outside the dialect: lookahead/lookbehind, backreferences,
   possessive quantifiers, atomic and named groups, `\p{…}`, `\G`, `\R`, `\X`,
   class set operations, and the `u`, `d`, `U` flags.

2. **Algorithm.** Thompson construction to a small instruction program (char,
   class, any, split with ordered branches, save, assert, match), executed by a
   priority NFA simulation (one thread per program counter, threads ordered by
   preference, capture slots copied per thread). Ordered `split` branches give
   greedy/lazy and alternation the leftmost-first results of Java's backtracker
   for every pattern in the dialect, which has no backreferences or lookarounds.
   Time is O(input × program) and memory O(program) per match, so there is no
   catastrophic backtracking. No DFA is built.

   *Amendment (#371).* Java lets a loop over a sub-pattern that can match the
   empty string run one empty iteration, whose captures survive (`(a*)*b` on
   "aaab" captures ""). The program brackets such iterations with MARK/CHECK
   registers, and the simulation keys its per-step visited set by program
   counter and by the number of enclosing iterations begun at the current
   position, so a re-entry in an empty iteration is not cut by an earlier
   arrival. Time and memory gain a factor of that nesting depth, which item 8
   bounds.

3. **Representation.** A Pattern is a `T_HOST` object of class
   `java.util.regex.Pattern` (ADR-0021) holding its source string and its
   compiled program as a byte buffer. Programs are immutable; the GC traces the
   source and buffer like other host-object slots, with no foreign resource.
   `instance? Pattern`, `str`, `.pattern` and `#"…"` printing follow the JVM;
   equality is identity.

4. **Compilation phases.** The runtime owns the one compiler (C, in a new
   `runtime/` fragment): `re-pattern` compiles at run time, and each literal
   compiles once, on first evaluation, into a rooted constant, so identity holds
   per literal. At build time the analyzer validates each literal against the
   same grammar (a Rust recognizer in the analyzer) and reports a Portuguese
   diagnostic at the literal's span: **E0150** for a construct outside the
   dialect and **E0151** for an invalid pattern, replacing today's E0100. A
   shared table of patterns runs through both recognizer and compiler in the
   tests, so the two cannot drift silently.

5. **Units.** Matching decodes WTF-8 into code points, as Java does. Groups are
   returned as substrings, so no index leaves the engine. Any future
   index-returning API (`Matcher.start`) converts to UTF-16 units (ADR-0021).

6. **API** (slice #372): `re-pattern`, `re-matches`, `re-find` (pattern and
   string), `re-seq`, `clojure.string/split` (2 and 3 arities),
   `clojure.string/replace` and `replace-first` with a pattern and a string
   replacement (Java's `$n` and `\` rules) or a function, `Pattern/quote`,
   `Pattern/compile` (1 arity) and `.pattern`. `re-matcher`, `re-groups` and
   The native Matcher from `Pattern.matcher` supports string input,
   `matches()`, and numbered `group()` / `group(int)` (#834). Match state is
   independent for each Matcher and is cleared after an unsuccessful match.

7. **Errors.** An invalid or out-of-dialect pattern at run time throws a
   catchable `java.util.regex.PatternSyntaxException` (registered under
   IllegalArgumentException); its message is a Portuguese description with the
   pattern and index, not the JVM's multi-line text. Wrong argument types throw
   `:unsupported-host-call`, as for other host members.

8. **Limits.** Pattern source up to 64 KiB, programs up to 65,535 instructions,
   1,000 for a counted repetition bound, and (amendment, #371) 16 nested
   unbounded loops over sub-patterns that can match the empty string; exceeding
   them is E0151 at build time or PatternSyntaxException at run time. Input
   length is unbounded.

## Corpus inventory (appendix)

All 28 literals are inside the proposed dialect. Dynamic patterns
(`re-pattern` of route path constraints) are checked at run time.

| Pattern (abridged) | Sources | Constructs | In dialect |
| --- | --- | --- | --- |
| `\.` `\$` `:` `-` `/` `,` `/+` | ansi, format.exceptions, interceptor, service.impl, cors, route, route.path, prefix_tree, http_kit, definition.verbose, sawtooth.impl | escapes, `+` | yes |
| `__\d+`, `form-init\d+\.clj` | format.exceptions, interceptor | `\d`, `+` | yes |
| `\Qclojure.lang.AFn.applyTo\E(Helper)?.*` and six `\Q…\E.*`/`…\..*` frame filters | format.exceptions | `\Q…\E`, groups, alternation, `?`, `.*` | yes |
| three `(?ix)` multi-line stack-trace parsers | format.exceptions | flags `i`/`x`, comments, `\s`, `\w`, `[a-z_.$\d<>]`, `(?:…)`, `\Q...\E` | yes |
| `(?:([^:]+)://)?([^/]+)?(?:/([^\?]*)(?:\?(.*))?)?` | service.impl | negated classes, nested optional groups | yes |
| `^application/edn` and four content-type prefixes | http.body_params | `^`, `\+` | yes |
| `^:(.+)$`, `^\*(.+)$`, `/(.*)` | route.path | anchors, groups | yes |

## Delivery after acceptance

Each slice keeps Red differential fixtures against Clojure/JVM 1.12.5, GC stress
and sanitizers:

1. #371: the C compiler and matcher, Pattern host objects, literal compilation
   and build-time E0150/E0151, with `re-matches` and `re-find` as the first
   consumers.
2. #372: the remaining API of item 6, `Pattern` in the registry and the
   inventory literals as an executable fixture.

## Alternatives

- **Backtracking matcher (Java's design).** Exact for the whole Java syntax, but
  exponential on patterns such as `(a*)*b`; it would need step limits that make
  results depend on input size. Rejected for the dialect, which needs no
  backreferences.
- **DFA via the subset construction.** Fast recognition, but captures need
  extra machinery, and the state count can grow exponentially (EaC §2.4.3).
  Possible later as an optimization for capture-free patterns.
- **A third-party engine (PCRE2, RE2, TRE).** PCRE2 backtracks and differs from
  Java in details; RE2 is C++ and leftmost-first but adds a toolchain
  dependency; none matches Java's flag and `$` rules exactly. Each would add a
  foreign dependency to the single-translation-unit runtime.
- **Compile literals in Rust and embed programs.** Saves first-use compilation
  but duplicates the compiler in two languages; only the recognizer is
  duplicated here, under a shared test table.

## Consequences

- `clj-commons.format.exceptions`, `clj-commons.ansi` and the routing sources can
  compile and run their regex paths; the step-5 regex blocker closes after #372.
- Out-of-dialect patterns are explicit E0150/PatternSyntaxException failures,
  never silent mismatches.
- Matching cost is predictable, at the price of no lookarounds or
  backreferences, which the corpus does not use.
- The analyzer gains a Rust recognizer that must stay aligned with the C
  compiler; the shared table enforces it.
