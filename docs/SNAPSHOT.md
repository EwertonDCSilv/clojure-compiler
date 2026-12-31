# Audited implementation and measurements

[Documentation index](README.md) · [Overview](overview.md) ·
[Benchmark catalog](../benchmarks/README.md)

## Pre-release validation — 2026-12-31 (UTC)

Commit `68ba56e6` passes `make pre-release-check`, including `make quality`,
`make test-runtime-sanitize`, `make compatibility`, ten benchmark rounds and
the HTTP equivalence and performance checks. The verdict is APROVADO with
zero failures or regressions. The native conformance matrix contains 1706 cases:
1660 active passes, 28 expected failures and 18 pending, with no unexpected
results. Reader coverage is 124/129 (96.12%) native active scenarios and
113/129 (87.60%) with strict equal-oracle evidence. The 46 capabilities are
44 complete and two missing.

## Previous library slice — issue #232

On **2026-11-29**, `feature/232-native-clojure-java-io` starts from master
`76b24c8`. The compiler embeds native `clojure.java.io/as-file` and `writer` over
`cljn.io`; resource lookup and writer options reject explicitly. Six active
contracts cover filesystem effects, handle ownership, GC stress and JVM differences.
All 40 pinned sources read and four build. The 23 former missing-I/O blockers now
reach `clj-commons.ansi`, which blocks 25 sources in total. The current matrix is
**501 active, 39 expected failures, 86 pending** (626 total). All 98 benchmark
programs keep identical emitted `.text`, relocation records and runtime C bytes
against the saved control; no timing change is claimed. See
[the I/O contract](../specs/IO_SPEC.md#native-clojurejavaio-bridge-232).

## Previous library slice — issue #230

On **2026-11-29**, `feature/230-native-clojure-string` is stacked on #226
(`25f67bf`). A compiler-owned `clojure.string` provides the regex-free subset the
corpus calls, over the runtime fragment `95_strings.c`; no pinned Pedestal source
stops at `clojure.string` any more, and `clojure.java.io` (#232) is the next main
blocker. Full conformance passes **495 active, 39 expected failures, 86 pending**
(620 total). Cormen shows no reproducible change (15-pair chapter repeat 1.0041).

## Previous language slice — issue #226

On **2026-11-29**, `feature/226-conditional-threading-macros` is stacked on #225
(`6ec1095`). `when-let`, `if-let`, `when-some`, `if-some`, `cond->`, `cond->>`,
`some->`, `some->>`, `condp` and `declare` expand natively; `comp` is variadic and
`reduce` has its two-argument arity. Four pinned Pedestal sources now build. Full
conformance passes **483 active, 39 expected failures, 92 pending** (614 total); the
paired Cormen comparison is neutral (aggregate wall 1.0050).

## Previous language slice — issue #225

On **2026-11-29**, `feature/225-core-sequence-functions` is stacked on #224
(`94fcc63`). `seq`, `vec`, `sort`/`sort-by`, `list*`, `flatten`, `interpose`,
`partition`, `juxt`, `fnil` and `partial` compile, `seq?` is a primitive, and
`compare` orders vectors as on the JVM. The pinned `io.pedestal.http.route.types`
now builds. Full conformance passes **472 active, 39 expected failures, 92 pending**
(603 total); the paired Cormen comparison is neutral (aggregate wall 1.0006).

## Previous language slice — issue #224

On **2026-11-29**, `feature/224-core-map-functions` is stacked on #215 (`5b452c6`).
`get-in`, `assoc-in`, `update`, `update-in`, `merge`, `select-keys`, `zipmap`,
`reduce-kv` and `group-by` compile; `keys`/`vals`/`dissoc` no longer crash on `nil`.
Full conformance passes **447 active, 39 expected failures, 92 pending** (578 total).
The paired Cormen comparison shows no established change (aggregate wall 1.0129, CI
including 1; a chapter signal was not reproduced with 15 pairs).

## Previous corpus slice — issue #215

On **2026-11-29**, `feature/215-offline-corpus-dependencies` is stacked on #214
(`0f8b368`). The 34 Pedestal namespaces reachable from the native entries are pinned
byte-exact, and the audit builds all 40 pinned sources with the corpus as source root.
Two build; 34 stop at missing platform or external namespaces (`clojure.string` 14,
`clojure.java.io` 13, `clj-commons.format.table` 5) and two at missing `sort-by`/`vec`.
Conformance is unchanged at **430 active, 39 expected failures, 92 pending** (561).

## Previous language slice — issue #214

On **2026-11-29**, `feature/214-native-symbols-quote` is stacked on #213 (`2f9f141`).
Native symbols (equality, hashing, ordering, printing, dispatch) and `quote` of
constant data compile; `symbol?`, `symbol`, `name` and `namespace` are primitives.
Full conformance passes **430 active, 39 expected failures, 92 pending** (561 total).
All 98 benchmark objects keep identical `.text`; the paired Cormen comparison shows
no established change (aggregate wall 1.0059, CI including 1).

## Previous language slice — issue #213

On **2026-11-28**, `feature/213-cross-namespace-macros` is stacked on #212
(`f4df3cc`). Required namespaces' public macros expand through aliases, full names,
`:refer` and `:refer :all`/`:use`, each in its defining namespace's interpreter;
early calls report E0134 and private cross-namespace macros E0135. Full conformance
passes **427 active, 40 expected failures, 92 pending** (559 total), including a
multi-file case compared with the JVM oracle; all 98 benchmark objects and the
runtime are byte-identical.

## Previous language slice — issue #212

On **2026-11-28**, `feature/212-local-user-macros` is stacked on #218 (`345f4b6`).
Same-namespace `defmacro` forms expand at build time through a per-namespace
bootstrap interpreter (ADR-0004), with docstrings, attribute maps, multiple arities,
`&form`, build-time helpers and a 256-level expansion limit. The interpreter's
`concat` bug is fixed. Full conformance passes **425 active, 40 expected failures,
92 pending** (557 total); all 98 benchmark objects and the runtime are
byte-identical. Cross-namespace macros remain planned in #213.

## Previous language slice — issue #218

On **2026-11-28**, `feature/218-qualified-core-names` is stacked on #211
(`e115c66`). The compiled pipeline resolves `clojure.core/`-qualified primitives,
values, dynamic Vars, built-in forms, core macros and definition forms like their
unqualified spelling, as syntax quote emits them; this unblocks user macros (#212).
The CLI program failed first and now matches Clojure/JVM 1.12.5 with and without GC
stress. Full conformance passes **421 active, 42 expected failures, 92 pending**
(555 total); all 98 benchmark objects and the embedded runtime are byte-identical.

## Previous language slice — issue #211

On **2026-11-28**, `feature/211-associative-destructuring` is stacked on #210
(`b8be7f5`, [draft PR #217](https://github.com/EwertonDCSilv/clojure-compiler/pull/217)).
Map patterns (`:keys`, `:strs`, `:x/keys`, explicit entries, `:as`, `:or`) expand
through `get` in every #210 binding position, and `(get coll key not-found)` is
compiled through the new runtime entry `cljn_get_or`. `:syms` and keyword
arguments report E0100; malformed map patterns report E0110.

The CLI, expansion, ABI-harness and `get`-arity tests failed first. The shared
fixture matches Clojure/JVM 1.12.5 with and without `CLJN_GC_STRESS=1`. Full
conformance passes **420 active, 42 expected failures, 92 pending** (554 total)
with no unexpected result. All 98 benchmark objects keep identical `.text` and
relocations; only the unused `cljn_get_or` import is added.

## Previous language slice — issue #210

On **2026-11-28**, `feature/210-sequential-destructuring` is stacked on #13
(`bcb5134`, [draft PR #209](https://github.com/EwertonDCSilv/clojure-compiler/pull/209)).
Vector binding patterns in `let`, `loop`, `fn`, `defn` and `defn-` (positional,
nested, `&` rest, `:as`) expand into primitive `nth`/`rest`/`empty?` bindings before
analysis. Malformed patterns report E0110 at the offending element; associative
patterns report E0100 until issue #211. A parameter after the rest binding
(`[a & b c]`), previously ignored silently, now reports E0110 as on the JVM.
Strings are not native character sequences yet (issue #216).

The CLI regression and four expansion unit tests failed first. The shared fixture
matches Clojure/JVM 1.12.5 with and without `CLJN_GC_STRESS=1`. Full conformance
passes **416 active, 42 expected failures, 92 pending** (550 total) with no
unexpected result; reader metrics are unchanged. Pedestal entries still stop at
missing source namespaces before reaching destructuring.

## Previous reader slice — issue #13

On **2026-11-28**, `feature/13-regex-literals` starts from `f7bcf0e` in the same
worktree. [Opaque regex forms](../specs/REGEX_READER_SPEC.md) retain raw escapes and
UTF-8 spans. Bootstrap data preserves identity; native compilation rejects execution.
Closed-pattern validation and matching remain explicitly planned for a native engine.

The first four reader tests, two bootstrap tests and CLI test failed with E0012.
The manual JVM oracle verifies 17 valid patterns/read-back, four malformed literals,
three deferred-validation differences, line endings and identity/printing behavior.
Full conformance passes **413 active, 41 expected failures, 92 pending** (546 total).
Reader evidence is 63/129 native (48.84%), 38/129 strict JVM (29.46%); the catalog
classifies 17 complete, 11 partial and 18 missing capabilities with 100% traceability.

All six unchanged original Pedestal entries pass reading. Five standalone builds
reach missing `clojure.string`, `clojure.core.async` or `io.pedestal.http.route`;
only the protocol entry builds. Next: refine/register the step-4 quote/core/macro
slices and the offline dependency boundary. HTML, translations, SVGs and published
performance data remain unchanged in this delivery.

Coverage: the regex scanner covers 20/20 lines and 2/2 functions. Global lines,
functions and regions are 83.92%/83.15%/84.51%, above their 82% minima. The complete
coverage gate still fails the existing 0% `clojure-test-support/src/main.rs` file
and historical ratchet gaps; thresholds and the versioned baseline remain intact.

## Previous reader slice — issue #11

On **2026-11-28**, `feature/11-syntax-quote` starts from `446ae3a` in the same
worktree. [Syntax quote](../specs/SYNTAX_QUOTE_SPEC.md) expands collection templates,
unquote/splicing, explicit metadata and scoped gensyms. CLI source reading uses a
pinned identity profile; empty/fixed resolver APIs retain their explicit contracts.

The focused tests failed first. Native fixtures and the manual Clojure 1.12.5
oracle verify 48 expansions and 12 invalid inputs. Full conformance passes
**407 active, 42 expected failures, 93 pending** (542 total), with no unexpected
result. The active Level-A JVM oracle passes 32 cases with four declared
differences. Reader metrics are 60/129 native (46.51%) and 37/129 strict JVM (28.68%).
Map/set source traversal and deterministic gensym spelling remain explicit differences.

The unchanged chain and connector now read completely; standalone builds reach
missing `clojure.core.async` and `io.pedestal.http.route`. The protocol remains the
only entry that builds. General native quote/core/user-macro support is still planned.
Next: #13 regex. HTML, translations, SVGs and published performance data are unchanged.

Coverage: syntax-quote expansion covers 241/252 lines (95.63%) and 26/26 functions;
the context profile covers 94/94 lines and 17/17 functions. Global lines/functions/
regions are 83.45%/82.41%/84.06%, above their 82% minimums. `make coverage` still fails
the existing per-file minimum (`clojure-test-support/src/main.rs`: 0%) and historical
ratchet gaps. No threshold or baseline is lowered.

## Previous reader slice — issue #10

On **2026-11-28**, `feature/10-auto-resolved-keywords` starts from `086767e`
(`feature/70-reader-context`) in the same worktree. Auto-keywords resolve through
explicit fixed-context or static-source APIs. CLI `read`/`build` and dependency files
use per-file snapshots; no namespace declaration is evaluated or alias-only library
loaded. Structural reading still requires explicit context for these forms.

Five CLI tests failed with E0017 before implementation and now pass. The pinned JVM
oracle verifies 12 valid and 13 invalid tokens. Full conformance passes **399 active,
43 expected failures, 94 pending** (536 cases); Level A passes 49 active and five
expected failures. Its JVM oracle passes 28 cases with two declared differences.
Reader metrics are 57/129 native (44.19%), 35/129 strict parity (27.13%).

Original source hashes remain unchanged. The Pedestal chain now reaches syntax quote
at 351:3 (E0010), HTTP-Kit regex at 191:84 (E0012). Only the protocol entry builds.
The next task is #11 syntax quote/unquote/splicing/gensym. The public HTML and its
translations retain their restored format; no performance publication is changed.

The new source-context module covers 57/58 lines (98.28%) and 7/7 functions.
`make coverage` still fails the global function minimum: 81.75% versus 82%
(lines 83.08%, regions 83.65%). Thresholds and the versioned baseline remain intact.

## Previous reader slice — issue #70

On **2026-11-28**, `feature/70-reader-context` starts from `862bb6e`
(`feature/74-reader-macro-boundaries`) in the same worktree. The public Rust API
provides immutable namespace/alias/Var/class snapshots and explicit structural or
resolved mode. Five integration tests cover three fixtures, strict diagnostics/spans,
resolution precedence and concurrent snapshot isolation. The manual Clojure 1.12.5
resolver oracle verifies those fixtures and namespace/alias behavior.

The [context contract](../specs/READER_CONTEXT_SPEC.md) is delivered independently of
its **Planned** parser consumers (#10/#11/#20/#24). The CLI remains structural; A–E
counts and reader-support percentages are unchanged. The upstream chain still stops
at `::error` (E0017, 54:18). Original Pedestal sources retain their exact bytes.

The new context module covers **65/65 lines, 12/12 functions and 100/100 regions**.
`make coverage` still fails: global function coverage is 81.38%, below 82%, and the
separate versioned ratchet reports existing crate/module gaps. No threshold or
baseline was lowered. These results do not establish that every CI gate is green.

## Previous reader slice — issue #74

On **2026-11-28**, `feature/74-reader-macro-boundaries` starts from `342197e`
(`feature/198-pedestal-upstream-corpus`) in the same worktree. Symbolic tokens
retain embedded quote, `#` and `%`; numeric tokens stop at every reader macro.
The macro matrix covers 64 state/character combinations and exact UTF-8/EOF spans.

Full conformance passes: **534 cases, 393 active passed, 44 expected failures,
97 pending**, without unexpected results. The three eligible lexical fixtures
match Clojure/JVM 1.12.5. Four new unit regressions failed before implementation;
all 17 reader tests and its doctest now pass.

The six original Pedestal entry sources retain their exact bytes. The chain now
reaches auto-resolved `::error` (E0017, 54:18), after the former `message'` blocker.
Only `service.protocols` builds; the complete upstream HTTP flow remains planned.
See [the roadmap](../specs/ROADMAP_PEDESTAL.md) and
[the reviewed native observation](../tests/upstream/pedestal/0.8.2-beta-10/native-baseline.json).

The measurements below retain their original compiler provenance. No new runtime
performance result is attributed to this reader change.

## Previous implementation snapshot — issue #196

The implementation audited on **2026-11-28** was
[`73f6dd4`](https://github.com/EwertonDCSilv/clojure-compiler/commit/73f6dd4c485f204a7d9ad18324b5f07787e4d89a),
on `feature/196-extend-protocol-native-nil`, in [PR #197](https://github.com/EwertonDCSilv/clojure-compiler/pull/197),
now merged. This historical source marker precedes its documentation commit.

### Executable state at that snapshot

- 532 conformance cases: **389 active passed, 44 expected failures, 99 pending**;
  no failures or unexpected passes in the full verification.
- Native `cljn.pedestal.*` serves HTTP, with routing, synchronous interceptors,
  response serialization, lifecycle and GC-stress contracts.
- Top-level `extend-protocol` and literal-nil `extend-type` reuse existing protocol
  dispatch. Implementations require single-arity methods with simple parameters.
- Unchanged Pedestal 0.8.2-beta-10 `io.pedestal.service.protocols` compiles and its
  nil extension executes normally and under GC stress. Full upstream namespace
  compilation, protocol identity across namespaces and connector integration remain
  **Planned** in [ROADMAP_PEDESTAL.md](../specs/ROADMAP_PEDESTAL.md).
- Shared Codex, Claude, Cursor and Copilot rules, five skills and local book references
  are integrated. See [AGENTS.md](../AGENTS.md) and [CONTRIBUTING.md](../CONTRIBUTING.md).
- Rust modules and tests have undergone incremental modularization. The optional
  scalar IR exists in `clojure-ir`; broader lowering and optimization work remain
  bounded by their specifications and admission gates.

## Paired native comparison — 2026-11-28

Control `6568db6` (master) versus integrated candidate `da33eff`; all 30 Cormen
cases, seven alternating pairs, scale 25, 420 valid samples on CPU 2.

| Metric | Master | Integrated branch |
| --- | ---: | ---: |
| Wall time, median repetition total | 23.46 s | 22.85 s |
| CPU time, median repetition total | 23.34 s | 22.70 s |
| RSS, median of per-case medians | 13,860 KiB | 13,866 KiB |

Paired candidate/control ratios: wall **0.9794**, 95% CI **0.9678–1.0304**;
CPU **0.9793**, 95% CI **0.9675–1.0310**. Every checksum matches. Aggregate
intervals include equality; no global improvement or confirmed case/chapter
regression is established. The optimization gate reports **NOT PROMOTED**, because
its aggregate-improvement and individual point-estimate requirements are not met.
No optimization was added or promoted by the agent-guide merge.

The [versioned report and raw samples](../benchmarks/cormen/results/issue-196/README.md)
record methodology, hashes, dispersion, individual cases, limitations and reproduction.

## Published Native × JVM reference

The fresh Native × JVM reference uses compiler **`68ba56e`**, measured on
**2026-12-30**. All suites use scale 25, Clojure 1.12.5/Java 21, and per-case
medians from ten complete Native × JVM rounds.

| Suite | Native/JVM wall | Native/JVM CPU | Native/JVM median RSS |
| --- | ---: | ---: | ---: |
| Cracking | 1.77 / 22.39 s | 1.72 / 47.79 s | 2.0 / 120.1 MiB |
| Cormen/CLRS | 5.40 / 16.20 s | 5.36 / 30.45 s | 5.0 / 273.0 MiB |
| Exercism | 5.77 / 8.16 s | 5.75 / 11.88 s | 5.0 / 428.9 MiB |

All 98 checksums match across ten complete rounds (980 Native/JVM comparisons).
`make pre-release-check` remeasured the native runtime, reused the production JVM
medians, and regenerated all three CSVs, the Pages dataset and 18 SVGs. The earlier native-only A/B above remains a
separate experiment. [Publication provenance](../benchmarks/results/native-jvm-metadata.json)
records source/compiler/input hashes and all 30 raw CSV hashes.
See [Cracking](../benchmarks/cracking/results/README.md),
[Cormen](../benchmarks/cormen/results/README.md), and
[Exercism](../benchmarks/exercism/results/README.md).

## Validation and limits

`make pre-commit`, `make docs-check`, `make pre-push` and runtime sanitizers passed
after integration. Local HTTP tests require socket access; the sandboxed attempt
failed with EPERM and the unrestricted rerun passed. Full conformance and the
three eligible protocol-extension JVM oracle cases passed for the feature slice.

`make coverage` fails the versioned ratchet on both measured master and candidate.
Analyzer line coverage improves **82.62% → 83.48%**; other crates are unchanged.
Changed executable Rust lines cover **44/44 (100%)**. No baseline or limit was reduced.
This is a known failing gate, so the snapshot does not claim all CI gates are green.

```bash
git show --stat 73f6dd4
git diff 73f6dd4..HEAD
```

The first command identifies the audited source; the second exposes subsequent work.
