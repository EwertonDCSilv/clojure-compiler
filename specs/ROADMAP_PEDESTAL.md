# Pedestal upstream → native HTTP

Target: compile selected original Pedestal **0.8.2-beta-10** namespaces and run
them through a native connector, without a JVM in the application executable.
Tracking: [epic #8](https://github.com/EwertonDCSilv/clojure-compiler/issues/8).

The plan comes first: the status of each step, the execution rules and the work
still to register. Each step then has its own section with its gate, tracking and
status, followed by the evidence of every delivered slice in delivery order.

Contents:

- [Status by step](#status-by-step)
- [Execution rules](#execution-rules)
- [Tasks to register before their implementation](#tasks-to-register-before-their-implementation)
- [Step 1: upstream protocols (#196)](#step-1-upstream-protocols-196)
- [Step 2: pinned corpus and audit (#198)](#step-2-pinned-corpus-and-audit-198)
- [Step 3: reader syntax](#step-3-reader-syntax)
- [Step 4: macros, destructuring and core functions](#step-4-macros-destructuring-and-core-functions)
- [Step 5: interceptor namespaces and JDK classes](#step-5-interceptor-namespaces-and-jdk-classes)
- [Step 6: routing, connector and third-party providers](#step-6-routing-connector-and-third-party-providers)
- [Steps 7 and 8: HTTP hardening and concurrency](#steps-7-and-8-http-hardening-and-concurrency)
- [Related evidence](#related-evidence)

## Status by step

| Step | Delivery and exit gate | Status |
| --- | --- | --- |
| 1 | Compile unchanged `io.pedestal.service.protocols`; execute its nil extension offline, normally and under GC stress | [Merged in PR #197](#step-1-upstream-protocols-196) |
| 2 | Pin the selected upstream dependency graph, hashes and first-blocker report; accept a superseding ADR before changing P2/P3 compatibility contracts | [Delivered; ADR-0019 accepted (2026-12-06)](#step-2-pinned-corpus-and-audit-198) |
| 3 | Read required syntax with source spans and JVM differential evidence | [Delivered; all six selected entries read](#step-3-reader-syntax) |
| 4 | Compile user macros, destructuring and the core functions exercised by the corpus | [Registered tasks implemented and tested; remaining language gaps registered](#step-4-macros-destructuring-and-core-functions) |
| 5 | Execute original interceptor namespaces with explicit native dependency contracts and differential chain tests; includes the basic JDK classes the sources call directly | [In progress](#step-5-interceptor-namespaces-and-jdk-classes) |
| 6 | Compile original routing/connector namespaces; connect their protocol to native HTTP using Ring maps and native streams; serve third-party Java APIs (slf4j, OpenTelemetry, transit) through native providers | [In progress](#step-6-routing-connector-and-third-party-providers) |
| 7 | Pass real HTTP 200/404/405/500, timeout/disconnect, restart, shutdown and resource-leak contracts | [Planned](#steps-7-and-8-http-hardening-and-concurrency) |
| 8 | Add bounded concurrent HTTP without losing GC, cancellation or backpressure guarantees; includes `core.async` | [Planned](#steps-7-and-8-http-hardening-and-concurrency) |

Regular expressions are a platform capability outside this sequence, tracked by epic
[#264](https://github.com/EwertonDCSilv/clojure-compiler/issues/264); the sources that
need them stay blocked until it delivers.

## Execution rules

- Implement one registered task of at most 8 SP per feature branch and draft PR.
- Run the feature guard, Red → Green → Refactor, focused tests and conformance.
- Require docs, pre-commit and pre-push gates; apply sanitizer/GC/performance gates
  at affected boundaries. Record exact results rather than projected support.
- Keep pinned upstream files byte-exact. Do not replace `io.pedestal.*` with local
  lookalikes or silently remove imports to claim upstream compilation.
- Preserve the HTTP-Kit fixture as pending until its actual dependencies work.
  The native-adapter application receives its own acceptance fixture.
- Strategy adopted on 2026-12-07, pending acceptance of
  [ADR-0024](adr/0024-transitive-native-compilation-and-jvm-boundary.md): compile
  every Clojure dependency natively and cross into an on-demand JVM only at Java
  code. #436 and #438 compile transit-clj and Ring multipart natively, with a JVM
  boundary at their Java libraries; #437 is the acceptance spike; the bridge slices
  are #440–#446.

## Tasks to register before their implementation

- Protocol identity across namespaces and any required inline record methods.
- Required core/string/regex/queue operations, split by function family.
- Native contracts for platform operations used by the pinned dependency graph.
- Executable `core.async` subset; #64 currently plans compatibility rather than
  implementing every required API. Upstream imports `go`, `<!`, and `take!` even
  when the first application's requests are synchronous.
- Native implementation of the upstream connector protocol and Ring/stream adapters.
- An upstream-plus-native application fixture and focused provider hardening cases.

## Step 1: upstream protocols (#196)

**Gate:** Compile unchanged `io.pedestal.service.protocols`; execute its nil extension
offline, normally and under GC stress

**Tracking:** [#196](https://github.com/EwertonDCSilv/clojure-compiler/issues/196), 8 SP

**Status:** Merged in [PR
#197](https://github.com/EwertonDCSilv/clojure-compiler/pull/197)

### Starting point before #196 — 2026-11-28

- Native `cljn.pedestal.*` already serves HTTP; it does not compile upstream Pedestal.
- Native verification: 385 active passed, 44 expected failures, 99 pending.
- `GET /greet`, 404, and SIGTERM shutdown pass normally and under GC stress.
- Upstream `service.protocols` reads successfully but fails on `extend-protocol`.
- Other first blockers: syntax-quote (`connector`), regex (`interceptor`/`route`),
  and apostrophes inside symbols (`interceptor.chain`).

### First-slice evidence

- Red: analyzer tests and all four new conformance cases failed before implementation.
- Green: the unchanged upstream source executes in normal and GC-stress cases.
- Full conformance: 389 passed, 44 expected failures, 99 pending; no unexpected result.
- Three eligible extension cases match Clojure/JVM 1.12.5; native `Vector` spelling
  is explicitly excluded from that oracle.
- All 98 existing benchmark objects and embedded runtime sources are byte-identical
  to the control compiler. This is artifact evidence, not a new timing measurement.
- The coverage ratchet fails on both refreshed `master` and this branch. Measured
  analyzer line coverage increases from 82.62% to 83.48%; other crates are unchanged.
  The registered thresholds remain intact.

- Native Cormen comparison: 30 cases, seven alternating pairs, scale 25; 420 valid
  samples with matching checksums. Paired wall/CPU ratios 0.9794/0.9793 have intervals
  including equality; no global gain is established and the gate is **NOT PROMOTED**.
  See the [versioned report](../benchmarks/cormen/results/issue-196/README.md).

## Step 2: pinned corpus and audit (#198)

**Gate:** Pin the selected upstream dependency graph, hashes and first-blocker report;
accept a superseding ADR before changing P2/P3 compatibility contracts

**Tracking:** [#198](https://github.com/EwertonDCSilv/clojure-compiler/issues/198), 8 SP

**Status:** Delivered: corpus/audit implemented; ADR-0019 accepted (2026-12-06)

### Corpus and audit delivery (#198)

41 reference artifacts and 90 declared-source namespaces are locked; six original
entries are pinned. The bounded native audit builds the protocol source and records
five standalone dependency gaps. Issues #74/#10/#11/#13 allow all six entry
sources to read. Only the protocol source builds; regex patterns remain opaque data.
[Inventory](PEDESTAL_UPSTREAM_INVENTORY.md) and
[corpus reproduction](../tests/upstream/pedestal/0.8.2-beta-10/README.md) carry the evidence.
[ADR-0019](adr/0019-upstream-pedestal-source-and-native-provider.md) was
**accepted** on 2026-12-06; later steps raised the audit to 31 of 44 sources (step 6).
Next language work remains separately tracked under step 3.

## Step 3: reader syntax

**Gate:** Read required syntax with source spans and JVM differential evidence

**Tracking:** #74 → #70 → #10/#11; #13

**Status:** #74/#70/#10/#11/#13 delivered on master; all six selected entries read

### Reader macro boundaries (#74)

- Four failing-first regressions now pass, including a 64-row macro/state matrix,
  signed numeric starts, UTF-8 spans and EOF diagnostics.
- Four active conformance cases cover normal, boundary, error and native execution;
  the three eligible reader/build-run cases match Clojure/JVM 1.12.5.
- The full inventory is 534 cases: 393 active, 44 expected failures, 97 pending.
- Followed by #70 explicit reader context, before #10 auto-keywords and #11 syntax quote.

### Explicit reader context (#70)

- Immutable namespace/alias/Var/class snapshots, structural/resolved modes and
  deterministic resolution are available through the reader's public Rust API.
- Five integration tests cover three fixtures, strict errors/spans, resolution
  precedence and concurrent snapshot isolation; the manual JVM resolver oracle passes.
- Parser consumers remain **Planned** under #10/#11/#20/#24. The A–E inventory,
  frozen reader metrics and upstream first blockers are unchanged by the API alone.
- [Contract and commands](READER_CONTEXT_SPEC.md). The next consumer is #10 auto-keywords,
  followed by #11 syntax quote; each task must pass its guard before implementation.

### Auto-resolved keywords (#10)

- Fixed-context/source reader APIs resolve `::name` and `::alias/name`; source mode
  follows top-level static `ns` declarations with per-file snapshots.
- CLI `read`/`build` and dependency files use an explicit `user` default. Alias-only
  declarations qualify keywords without loading a library. Structural reading stays
  explicit and reports missing context.
- Five CLI regressions failed with E0017 before implementation; all now pass.
  The manual JVM oracle verifies 12 valid and 13 invalid grammar cases.
- Full conformance: 399 active pass, 43 expected failures, 94 pending (536 total).
  Level-A JVM oracle: 28 pass and two declared expected differences.
- The pinned chain advances from `::error` at 54:18 to syntax quote at 351:3;
  HTTP-Kit advances from 45:13 to regex at 191:84. No extra full namespace builds.
- Followed by #11 syntax quote/unquote/splicing/gensym (delivered below).

### Syntax quote (#11)

- Templates expand list/vector/map/set constructors, unquote/splicing, metadata and
  scoped gensyms with source namespace, Var and symbolic class resolution.
- Three initial reader tests and the CLI identity test failed first; static-binding
  tests also failed before implementation. The oracle verifies 48 expanded forms
  using bijective gensym renaming and 12 rejected templates on Clojure 1.12.5.
- Full conformance: 407 active pass, 42 expected failures, 93 pending (542 total).
  Reader evidence: 60/129 native (46.51%), 37/129 strict JVM (28.68%). Gensym spelling
  and native map/set source traversal are explicit differences.
- Original chain and connector pass the reader; standalone builds reach missing
  `clojure.core.async` and `io.pedestal.http.route`, respectively. Regex still blocks
  the other three entries. No additional full namespace builds are claimed.
- General native quote/core function support and user macro execution remain planned
  under step 4. [Contract and commands](SYNTAX_QUOTE_SPEC.md).
- Followed by #13 regex literals (delivered below).

### Regex literals (#13)

- Regex literals preserve raw escapes and exact source spans in a distinct opaque
  form. Bootstrap data preserves literal identity; native analysis rejects execution.
  Pattern compilation, validation and matching remain planned for the engine task.
- Four reader tests, two bootstrap tests and one CLI test failed first with E0012.
  The manual JVM oracle verifies 17 valid patterns, four malformed literals, three
  deferred-validation differences, line endings and identity/printing behavior.
- Full conformance: 413 active pass, 41 expected failures, 92 pending (546 total).
  Reader evidence: 63/129 native (48.84%), 38/129 strict JVM (29.46%).
- All six original entries read. Five standalone builds reach missing source
  namespaces; only the protocol source builds. [Contract](REGEX_READER_SPEC.md).
- Next: step 4. Refine/register independently estimated tasks for native quoted data,
  required core functions and local user-macro expansion, coordinated with offline
  source-dependency loading. Reading the entry files does not close the language epic.

## Step 4: macros, destructuring and core functions

**Gate:** Compile user macros, destructuring and the core functions exercised by the
corpus

**Tracking:** [#210](https://github.com/EwertonDCSilv/clojure-compiler/issues/210) →
[#211](https://github.com/EwertonDCSilv/clojure-compiler/issues/211);
[#212](https://github.com/EwertonDCSilv/clojure-compiler/issues/212) →
[#213](https://github.com/EwertonDCSilv/clojure-compiler/issues/213);
[#214](https://github.com/EwertonDCSilv/clojure-compiler/issues/214);
[#215](https://github.com/EwertonDCSilv/clojure-compiler/issues/215)

**Status:**

- On master: #210, #211, #218, #212, #213, #214, #215, #224, #225, #226 and #230.
- #232 in draft PR #241.
- #242: clj-commons/pretty sources pinned and measured.
- #231 native `clojure.set` and #243 native `clojure.pprint` subset implemented/tested.
- Implemented/tested: #245 macro-parameter destructuring, #246 interpreter
  `with-meta`/`array-map`, #247 build-wide `gensym`, #257 compiled `not=`, #256
  interpreter `*ns*`/`dissoc`, #261 `some?`/`subvec`/`map-indexed`, #262
  `clojure.walk`, #244 compiled `:refer`/`:use`, #270 `assert`, #263 gap inventory,
  #273 `defn` attribute maps, #276 `comment`, #274 variadic `dissoc`/`concat`, #277
  sequence functions, #278 `boolean`/`boolean?`/`simple-keyword?` and #228 `case`.
- Implemented/tested batches and blocks: #229/#279/#282 (`subs`, `keyword`,
  `pr-str`, `split-lines`, `last-index-of`, `capitalize`); #295 (identifier
  predicates, `array-map`, `tap>`); #287/#265/#258 (`cons` tails, `reduced`,
  multi-collection `map`); #227/#275 (`for`/`doseq`, keyword arguments); #300
  `range` arities; #290 runtime type queries (`fn?`, `sorted?`, `satisfies?`,
  compiled `gensym`); #233 variadic primitives as values; #266/#281 reflection;
  #280/#43/#44 references; #308 (self-referring named `fn`, `empty`, `set?`,
  `list?`, `ns-resolve`); #283/#303 (user dynamic Vars, inline record methods);
  and #293 `format`.
- The remaining language gaps are registered (see the
  [exit criterion](#step-4-exit-criterion-263)).

### Step 4 exit criterion (#263)

Step 4 closes when the audit's gap inventory (`python3
scripts/pedestal-upstream-audit.py summary`) lists **no `language` gap**: no pinned
source fails on a core function, macro, special form, namespace resolution or
compiler-owned stdlib function. Remaining gaps must be `host` (step 5, #248),
`regex` (#264), `async` (step 8) or `external` (step 6). The inventory classifies
every error of every source from the full, untruncated diagnostic. Its limit: a
source stopped by a missing external namespace is not analyzed further, so its
hidden gaps appear only once that namespace exists.

Current slice: #380 (`with-bindings`) on `feature/380-with-bindings`, stacked
on #381/#379, 2026-12-06; 693 cases: 584 active, 30 expected failures, 79
pending. Remaining
language gaps are fixed only when a step-5 slice needs them.

Next slices, in order:

1. [#257](https://github.com/EwertonDCSilv/clojure-compiler/issues/257) — `not=` in
   the compiled core (delivered).
2. [#256](https://github.com/EwertonDCSilv/clojure-compiler/issues/256) — `dissoc`,
   `*ns*` and `ns-name` in the build-time interpreter, for `io.pedestal.log` macros
   (delivered).
2a. Language gaps found behind the first gaps, simplest first:
   [#261](https://github.com/EwertonDCSilv/clojure-compiler/issues/261) `some?`/`subvec`/`map-indexed`
   (delivered), [#262](https://github.com/EwertonDCSilv/clojure-compiler/issues/262)
   `clojure.walk` (delivered), [#244](https://github.com/EwertonDCSilv/clojure-compiler/issues/244)
   `:refer` (36 diagnostics; delivered), [#263](https://github.com/EwertonDCSilv/clojure-compiler/issues/263)
   full language-gap inventory and the step-4 exit criterion, then
   [#265](https://github.com/EwertonDCSilv/clojure-compiler/issues/265) `reduced`,
   [#266](https://github.com/EwertonDCSilv/clojure-compiler/issues/266) `find-ns`,
   [#270](https://github.com/EwertonDCSilv/clojure-compiler/issues/270) `assert` (delivered),
   #229 `keyword` and #233 (`vector` as a value).
3. Epic [#248](https://github.com/EwertonDCSilv/clojure-compiler/issues/248) — basic
   JDK classes implemented natively, starting with its host-class ADR and then
   `String`/`StringBuilder`, the first gap of 19 audited sources; `subvec` and
   `Math/floorDiv` follow in `clj-commons.pretty-impl`.
4. Remaining registered language tasks as the audit reaches them: #244 (`:refer`),
   #258 (multi-collection `map`), #227–#229, #216, #233.

Executing third-party Java code (slf4j, OpenTelemetry, HTTP-Kit) is not on this
path: Pedestal reaches it through protocols with native providers (ADR-0019); the
opt-in bridge is proposed separately in ADR-0020 (#249, epic #206).

### Step 4 tasks (registered 2026-11-28)

Registered 2026-11-28 as sub-issues of #8 with Roadmap estimates:

| Issue | Capability | SP | Depends on |
| --- | --- | --- | --- |
| [#210](https://github.com/EwertonDCSilv/clojure-compiler/issues/210) | Sequential destructuring in `let`/`loop`/`fn`/`defn` | 5 | — |
| [#211](https://github.com/EwertonDCSilv/clojure-compiler/issues/211) | Associative destructuring (`:keys`/`:strs`/`:as`/`:or`) | 5 | #210 |
| [#212](https://github.com/EwertonDCSilv/clojure-compiler/issues/212) | Local `defmacro` expansion through the build-time interpreter | 8 | — |
| [#213](https://github.com/EwertonDCSilv/clojure-compiler/issues/213) | User macros across namespaces | 5 | #212 |
| [#214](https://github.com/EwertonDCSilv/clojure-compiler/issues/214) | Native symbols and quoted constant data | 8 | — |
| [#215](https://github.com/EwertonDCSilv/clojure-compiler/issues/215) | Offline source-dependency loading for the pinned corpus | 5 | — |
| [#218](https://github.com/EwertonDCSilv/clojure-compiler/issues/218) | `clojure.core/`-qualified names in the compiled pipeline | 5 | blocks #212 |

The five native-source entries destructure maps pervasively (for example
`{:keys [request] :as context}`), define five `defmacro` forms, and map quoted
symbols to protocol names in `io.pedestal.interceptor`.

### Core and library tasks after #215

Registered 2026-11-29 from the measured blockers and the core functions the 39
pinned native-source namespaces call (34 of them are absent natively):

| Issue | Capability | SP |
| --- | --- | --- |
| [#224](https://github.com/EwertonDCSilv/clojure-compiler/issues/224) | Map functions (`update`, `merge`, `assoc-in`, `reduce-kv`, `select-keys`, `group-by`) | 5 |
| [#225](https://github.com/EwertonDCSilv/clojure-compiler/issues/225) | Sequence functions (`vec`, `sort-by`, `list*`, `flatten`, `interpose`, `partition`, `juxt`, `fnil`) | 5 |
| [#226](https://github.com/EwertonDCSilv/clojure-compiler/issues/226) | Conditional/threading macros (`when-let`, `if-let`, `cond->`, `some->`, `condp`, `declare`) | 5 |
| [#227](https://github.com/EwertonDCSilv/clojure-compiler/issues/227) | `doseq` and `for` | 5 |
| [#228](https://github.com/EwertonDCSilv/clojure-compiler/issues/228) | `case` | 3 |
| [#229](https://github.com/EwertonDCSilv/clojure-compiler/issues/229) | `subs`, `keyword`, `format` subset | 5 |
| [#230](https://github.com/EwertonDCSilv/clojure-compiler/issues/230) | Native `clojure.string` without regex | 5 |
| [#231](https://github.com/EwertonDCSilv/clojure-compiler/issues/231) | Native `clojure.set` | 2 |
| [#243](https://github.com/EwertonDCSilv/clojure-compiler/issues/243) | Native `clojure.pprint` subset (`pprint`, `simple-dispatch`, `write`) | 3 |
| [#244](https://github.com/EwertonDCSilv/clojure-compiler/issues/244) | `:refer` of functions and vars in compiled code | 3 |
| [#245](https://github.com/EwertonDCSilv/clojure-compiler/issues/245) | Parameter destructuring in the build-time macro interpreter | 5 |
| [#246](https://github.com/EwertonDCSilv/clojure-compiler/issues/246) | `with-meta`, `meta` and `array-map` in the build-time macro interpreter | 2 |
| [#247](https://github.com/EwertonDCSilv/clojure-compiler/issues/247) | `gensym` unique across the build-time interpreters of one build | 2 |
| [#256](https://github.com/EwertonDCSilv/clojure-compiler/issues/256) | `dissoc`, `*ns*` and `ns-name` in the build-time macro interpreter | 2 |
| [#257](https://github.com/EwertonDCSilv/clojure-compiler/issues/257) | `not=` in the compiled core | 1 |
| [#258](https://github.com/EwertonDCSilv/clojure-compiler/issues/258) | `map`/`mapv` over several collections in the compiled core | 3 |
| [#261](https://github.com/EwertonDCSilv/clojure-compiler/issues/261) | `some?`, `subvec`, `map-indexed` in the compiled core | 2 |
| [#262](https://github.com/EwertonDCSilv/clojure-compiler/issues/262) | Native `clojure.walk` | 3 |
| [#263](https://github.com/EwertonDCSilv/clojure-compiler/issues/263) | Full language-gap inventory of the corpus; step-4 exit criterion | 5 |
| [#265](https://github.com/EwertonDCSilv/clojure-compiler/issues/265) | `reduced` and early termination of `reduce` | 3 |
| [#266](https://github.com/EwertonDCSilv/clojure-compiler/issues/266) | `find-ns` for program namespaces | 2 |
| [#268](https://github.com/EwertonDCSilv/clojure-compiler/issues/268) | Build-time configuration in the macro interpreter (`System/getProperty`, `System/getenv`, resources) | 3 |
| [#270](https://github.com/EwertonDCSilv/clojure-compiler/issues/270) | `assert` macro in compiled code | 2 |
| [#313](https://github.com/EwertonDCSilv/clojure-compiler/issues/313) | `butlast`, `partition-by`, `map->Record`, `type` and record names as values | 5 |
| [#316](https://github.com/EwertonDCSilv/clojure-compiler/issues/316) | Maps and records as seqs of `[k v]` entries (`seq`, `first`, `rest`) | 5 |
| [#317](https://github.com/EwertonDCSilv/clojure-compiler/issues/317) | Keywords, maps, sets and records callable as function values | 5 |
| [#232](https://github.com/EwertonDCSilv/clojure-compiler/issues/232) | `clojure.java.io` on `cljn.io` | 5 |
| [#223](https://github.com/EwertonDCSilv/clojure-compiler/issues/223) | Bug: keyword text never released — fixed: `gc_sweep` frees `T_KW` text (found again by the HTTP benchmark, #333) | 2 |
| [#233](https://github.com/EwertonDCSilv/clojure-compiler/issues/233) | Bug: variadic primitives as values have arity 2 | 3 |

`atom`/`swap!`/`volatile!` remain #43/#44. A native regex engine (`split`,
`re-matches`, `re-find`, `re-pattern`) still needs refinement into tasks.

### Sequential destructuring (#210)

- Vector patterns (positional, nested, `& rest`, `:as`) expand before analysis in
  `let`, `loop`, `fn`, `defn` and `defn-` through primitives only, so user locals
  cannot capture the generated calls. Destructured `loop` keeps its `recur` arity.
- A CLI regression and four expansion unit tests failed first (the CLI with E0100
  "def/defn só é permitido no nível de topo"); all pass, and the shared fixture
  matches Clojure/JVM 1.12.5 with and without `CLJN_GC_STRESS=1`.
- Malformed patterns report E0110 at the offending element (16 CLI cases); map
  patterns report E0100 and remain tracked by an xfail case for #211.
- Full conformance: 416 active pass, 42 expected failures, 92 pending (550 total),
  no unexpected result. All 98 benchmark objects are byte-identical to the control.
- A parameter after the rest binding (`[a & b c]`) was silently ignored; it now
  reports E0110, as the JVM rejects it.
- Native strings are not character sequences (`nth`/`first` fail, `count` returns
  bytes), tracked by [#216](https://github.com/EwertonDCSilv/clojure-compiler/issues/216).
  The bootstrap interpreter did not destructure (delivered later by #245). Both
  were explicit limits.

### Associative destructuring (#211)

- Map patterns (`:keys`, `:strs`, `:x/keys`, explicit `binding key` entries, `:as`,
  `:or`) expand through `get`, nested with vector patterns in every #210 position.
  The Pedestal shape `{:keys [request] :as context}` compiles and runs.
- `:or` defaults are the third `get` argument, so they are evaluated even when the
  key is present, as on the JVM; present `nil`/`false` values win. An outer `:or`
  does not reach a nested map pattern, also as on the JVM.
- New runtime entry `cljn_get_or` gives `(get coll key not-found)`, covered by the
  C ABI harness and sanitizers.
- The CLI test, the four expansion tests, the ABI harness (undefined `cljn_get_or`)
  and the E0105 `get` arity failed first; all pass, and the fixture matches
  Clojure/JVM 1.12.5 with and without `CLJN_GC_STRESS=1`.
- `:syms` (needs #214) and keyword arguments `& {...}` report E0100; the JVM
  seq-to-map coercion is not reproduced. Malformed map patterns report E0110.
- Full conformance: 420 active pass, 42 expected failures, 92 pending (554 total),
  no unexpected result. All 98 benchmark objects keep identical `.text` and
  relocations; the only delta is the unused `cljn_get_or` import.

### Qualified core names (#218)

- Syntax quote qualifies every core reference, so macro output needs
  `clojure.core/+`, `clojure.core/let`, `clojure.core/when` and
  `clojure.core/defn` to compile. Registered as a prerequisite split from #212.
- `clojure.core/x` now resolves like `x` for primitives (call and value position),
  dynamic Vars, built-in forms, core macros, destructuring forms and top-level
  definitions; it never resolves to a same-named local or user definition.
- The CLI program failed first (E0101 `defn`/`let`); it now matches Clojure/JVM
  1.12.5 with and without `CLJN_GC_STRESS=1`, including a shadowing local.
- Full conformance: 421 active pass, 42 expected failures, 92 pending (555 total).
  All 98 benchmark objects and the embedded runtime are byte-identical to `e115c66`.

### Local user macros (#212)

- Each source file/`ns` group that defines `defmacro` gets its own bootstrap
  interpreter; macros receive `&form`, `&env` (`nil`) and their parameters, and may
  call earlier `def`/`defn` helpers. Calls expand to a fixed point with the call's
  span; `defmacro` forms are removed from the compiled program.
- The definition shape of upstream `bind`/`unbind` (docstring, attribute map,
  syntax-quote template) is covered by the fixture; their expansions also need
  `update` and `var`. `definterceptor` and `routes-from` additionally need `*ns*`,
  `assert` and cross-namespace helpers.
- The CLI program and seven diagnostics failed first (E0101 `defmacro`); the
  interpreter tests failed on the missing `value_to_form`. The interpreter's
  `concat` was wrong (`(concat [1 2] [3 4])` gave `[3 4 2 1]`) and is fixed.
- Full conformance: 425 active pass, 40 expected failures, 92 pending (557 total);
  `b.macros.user_defmacro` and `d.macros.user_macro_api` are promoted. All 98
  benchmark objects and the embedded runtime are byte-identical to `345f4b6`.
- Later work delivered `macroexpand` in macro bodies (#1114, #1153) and an
  `&env` of the visible locals (#1152).

### Cross-namespace macros (#213)

- Macro tables persist across the build; dependencies are expanded first, so a
  namespace calls the public macros of what it requires through an alias, the full
  name (syntax-quote output), `:refer` or `:refer :all`/`:use`. Each macro runs in
  its defining namespace's interpreter, so that namespace's helpers stay available.
- Calls before a `defmacro` report E0134; another namespace's private macro
  reports E0135 (the JVM: "is not public"). Namespace cycles stay rejected by the
  dependency loader.
- The refactor and the feature were written together; the Red evidence is the
  parent `f4df3cc` binary, which rejects the new programs with E0101. The program
  matches Clojure/JVM 1.12.5 with and without GC stress, and the conformance oracle
  now puts the case directory on the classpath to compare multi-file cases.
- Full conformance: 427 active pass, 40 expected failures, 92 pending (559 total).
  All 98 benchmark objects and the embedded runtime are byte-identical to `f4df3cc`.
- Macro bodies still cannot call helper functions of another namespace.

### Native symbols and quote (#214)

- Runtime symbols (`T_SYM`) share the keyword representation with equality, hashing,
  ordering, printing, GC release and protocol dispatch (`extend-type Symbol`, key
  1012); `symbol?`, `symbol`, `name` and `namespace` are primitives.
- `(quote form)` lowers constant data and symbols, including the corpus shape
  `{'handle `Handler}`; it takes exactly one operand (E0105) and rejects regex.
- The CLI program, the ABI harness (undefined `cljn_sym`...) and quote errors failed
  first; the program matches Clojure/JVM 1.12.5 with and without GC stress, and
  `tracks-on-tracks-on-tracks` is promoted.
- Full conformance: 430 active pass, 39 expected failures, 92 pending (561 total).
  All 98 benchmark objects keep identical `.text` and relocations; only six unused
  imports are added. Cormen (7 pairs, scale 25): aggregate wall 1.0059 (CI
  0.9827–1.1482). A chapter-03 signal of 1.0779 was not reproduced with 15 pairs
  (1.0086, CI 0.9797–1.0392); an A/A run of the same binary varies by 1.0587.
- Native `pr`/`prn` then still printed strings unquoted (ADR-0016), until #350.
  The sweep never releases keyword text, a pre-existing leak measured and tracked in
  [#223](https://github.com/EwertonDCSilv/clojure-compiler/issues/223).

### Offline corpus dependencies (#215)

- 34 Pedestal namespaces reachable from the native entries are pinned byte-exact
  from the verified local cache; the audit now builds all 40 pinned sources with the
  corpus as `--source-path` and compares first blockers and boundaries.
- Measured blockers: `clojure.string` (14), `clojure.java.io` (13),
  `clj-commons.format.table` (5), `clojure.set`, `clojure.core.async` (and
  `impl.protocols`), `clj-commons.ansi`; `sort-by` and `vec` in routing. Two
  namespaces build: `service.protocols` and `json.protocols`.
- Boundaries: 1 native-stdlib, 7 platform, 34 external. The next language work is
  therefore a native `clojure.string`/`clojure.set`/`clojure.java.io` subset and the
  missing core functions, then decisions on Ring, core.async and clj-commons.
- Red: four new script tests failed (missing `pin_sources`/`boundaries`, no source
  root, six entries); all 18 pass, `--check` passes on the new baseline.

### Map functions (#224)

- `get-in`, `assoc-in`, `update`, `update-in`, `merge`, `select-keys`, `zipmap`,
  `reduce-kv` and `group-by` are compiled-core functions with JVM arities and nil
  handling; the CLI program matches Clojure/JVM 1.12.5 with and without GC stress.
- Fix: `(keys nil)`, `(vals nil)` and `(dissoc nil k)` segfaulted because the runtime
  cast any receiver to a map; they now return `nil`, other receivers fail cleanly,
  and empty maps give `nil` keys/vals as on the JVM.
- `(apply + 1 [2 3])` fails because variadic primitives used as values have arity 2;
  tracked in [#233](https://github.com/EwertonDCSilv/clojure-compiler/issues/233).
- Corpus audit: `io.pedestal.http.route.definition` no longer reports `group-by`; its
  remaining core gaps are `sort-by` (#225), `partial` and `seq`. The baseline is
  updated with that measurement; the other 39 outcomes are unchanged.
- Full conformance: 447 active pass, 39 expected failures, 92 pending (578 total),
  with 17 new level-C cases. Cormen (7 pairs, scale 25): aggregate wall 1.0129 (CI
  0.9915–1.0488). A chapter-02 signal (1.0755) was not reproduced with 15 pairs
  (0.9919, CI 0.8760–1.0274); an A/A run of the same binary reached 1.0702 on one case.

### Sequence functions (#225)

- `seq`, `vec`, `sequential?`, `sort`/`sort-by` (stable merge sort; boolean
  comparators as `AFunction.compare`), `list*`, `flatten`, `interpose`, `partition`,
  `juxt`, `fnil` and `partial` are compiled-core functions; `seq?` is a primitive.
- Fix: `compare` ordered unequal vectors by address, so sorting vectors kept the input
  order; vectors now compare shorter-first and element-wise as on the JVM.
- Native maps and strings are still not sequences (`seq` of them fails, #216);
  applying variadic primitives stays in #233.
- Corpus audit: `io.pedestal.http.route.types` now builds (three pinned sources
  build); `io.pedestal.http.route.definition` gets past `sort-by`/`partial`/`seq`
  and reaches `comp` with three functions (E0103).
- Full conformance: 472 active pass, 39 expected failures, 92 pending (603 total),
  with 25 new level-C cases. Cormen (7 pairs, scale 25): aggregate wall 1.0006 (CI
  0.9856–1.0006); every chapter interval includes 1.

### Conditional and threading macros (#226)

- `when-let`, `if-let`, `when-some`, `if-some`, `cond->`, `cond->>`, `some->`,
  `some->>`, `condp` (with `:>>`) and `declare` expand in the analyzer's core-macro
  stage (`conditional.rs`), binding tested values once; binding forms destructure.
- `comp` is variadic and `reduce` gains the two-argument arity. The old
  `comp.invalid_arity` case asserted that `(comp)` fails, which contradicts the JVM,
  and is retired.
- Corpus audit: `io.pedestal.http.route.definition` now builds, so four pinned
  sources build (`service.protocols`, `json.protocols`, `route.types`,
  `route.definition`); the other 36 stop at platform or external namespaces.
- Full conformance: 483 active pass, 39 expected failures, 92 pending (614 total),
  with 12 new level-C cases. Cormen (7 pairs, scale 25): aggregate wall 1.0050 (CI
  0.9890–1.0211); every chapter interval includes 1.

### Native clojure.string (#230)

- A compiler-owned `clojure.string` provides the regex-free subset the corpus calls
  (`join`, `starts-with?`, `ends-with?`, `includes?`, `index-of`, `blank?`, string
  `replace`, case and trim functions) over the new runtime fragment `95_strings.c`.
- Indices are UTF-8 byte offsets and case/whitespace are ASCII-only, documented as
  JVM differences; `split` and regex `replace` wait for a native regex engine.
- The suite generator had drifted from the hand-maintained fixtures (running it
  rewrites 200+ files); only the `clojure.string` cases it now defines were kept, and
  its obsolete `comp` invalid-arity entry was removed.
- Corpus audit: no pinned namespace stops at `clojure.string` any more (it was the
  first blocker of 14); `clojure.java.io` is now the first blocker of 23 (#232),
  `clj-commons.format.table` of 5, `clojure.walk` and `clj-commons.ansi` of 2 each,
  and `re-matches` of one. Boundaries: 2 native-stdlib, 6 platform, 34 external.
- Full conformance: 495 active pass, 39 expected failures, 86 pending (620 total).
  Cormen (7 pairs, scale 25): aggregate wall 1.0110 (CI 1.0062–1.0624) with a
  chapter-02 signal of 1.0586; 15 chapter-02 pairs gave 1.0041 (CI 0.9524–1.0255),
  matching an A/A run (1.0041), so no reproducible regression is established. The new
  code is reachable only through `clojure.string`.

### Native clojure.java.io (#232)

- Embed the native namespace over `cljn.io`; load explicit requires and implicit
  qualified references offline. No runtime ABI or pinned source changes.
- `as-file` returns path strings (nil preserved, native tagged paths unwrapped);
  `writer` opens UTF-8/truncating files or preserves existing output-handle identity.
  Caller/`with-open` owns close, including exception unwind.
- Reject NUL paths before opening; reject all writer options before opening or
  truncating. Both `resource` arities throw `:unsupported`: declared resource
  roots and JVM classloader/URL/File objects are not implemented.
- Six level-C cases cover portable normal/boundary/error behavior and intentional
  JVM differences, including GC stress and exact filesystem snapshots.
- All 98 unmodified benchmark programs keep identical emitted `.text`, relocation
  records and amalgamated runtime C bytes against the saved master control. This
  establishes generated-code identity for programs that do not use the namespace;
  no timing improvement is claimed.
- Review of every changed diagnostic confirms that 23 former missing-I/O blockers
  now reach `clj-commons.ansi`. Four of 40 sources still build; no upstream server
  execution is claimed. Current gaps: ansi 25, format.table 5, walk 2, set 1,
  core.async 1, its impl.protocols 1, re-matches 1.
- Next: register a bounded task for the external `clj-commons.ansi` boundary before
  implementing it; keep #227–#229 and #231 independently tracked. Source availability
  does not authorize silent JVM substitution or import removal.
- Namespace design reference consulted: Cooper and Torczon, *Engineering a
  Compiler*, 2nd ed., §6.3, Name Spaces; reuse the existing loader and keep native
  provider identity explicit. This is not a claim of JVM interop support.

### clj-commons/pretty sources (#242)

- After #232, 30 of 36 gaps were the external `org.clj-commons/pretty` 3.8.0
  (Apache-2.0), used by Pedestal only for diagnostics (`ansi/*color-enabled*`,
  `format-exception`, `demangle`, `table-routes`). By decision on 2026-12-04, its
  four reachable namespaces are pinned byte-exact with the Apache-2.0 text and a
  provenance note; `pin-sources` refuses third-party sources without a license file.
- Measured: no build stops at a missing `clj-commons.*` namespace. New first gaps:
  `clojure.pprint` 27 (through `format.exceptions`), Java interop
  `(StringBuilder.)` 5, `with-split-path` (the build-time interpreter does not
  destructure macro parameters) 2, `clojure.walk` 2, `clojure.set` 1,
  core.async 2, `re-matches` 1. Boundaries: 3 native-stdlib, 5 platform, 30 external.
- Next decisions: a `clojure.pprint` subset (platform), a policy for the Java
  `StringBuilder` interop that clj-commons and Pedestal use (#206), and destructuring
  in the bootstrap interpreter for macros.

### Native clojure.set (#231)

- A compiler-owned `clojure.set` provides `union`, `intersection`, `difference`,
  `subset?`, `superset?` and `map-invert` (used by `clj-commons.format.exceptions`)
  with JVM nil handling; without native `disj`, intersection/difference results are
  rebuilt and unsorted.
- A scratch probe showed the chain behind the 27 `clojure.pprint` gaps: after a
  `clojure.pprint` subset and `clojure.set`, `clj-commons.format.exceptions` reaches
  Java interop (`.length`, `.charAt`, `.append`, `.getStackTrace`, `.getCause`).
- Corpus audit: `io.pedestal.interceptor.chain.debug` now gets past `clojure.set` and
  reaches `clojure.pprint`; boundaries are 4 native-stdlib, 4 platform, 30 external.
- Full conformance: 507 active pass, 39 expected failures, 82 pending (628 total);
  four pending set cases are promoted and two added. All 98 benchmark objects and
  the embedded runtime are byte-identical to the `164b1e6` control.

### Native clojure.pprint (#243)

- A compiler-owned `clojure.pprint` provides `pprint` (optional writer),
  `simple-dispatch` and `write`; `:stream nil` returns the printed text and
  `:dispatch` selects the printing function, as `clj-commons.format.exceptions` uses
  it. Output is the single-line `pr` form, a dispatch function applies to the
  top-level object only, and `:length`/`:level` are ignored.
- Found while testing: `:refer [...]` reaches only the build-time macro expander,
  so compiled code cannot call a referred function (#244; 24 uses in the corpus).
- Corpus audit: the 28 sources that stopped at `clojure.pprint` now reach later
  gaps. First gaps: external `clojure.core.async.impl.protocols` 13, the
  `deprecated` macro's `& {:keys [...]}` parameter that the build-time interpreter
  cannot destructure 10 (#245), Java interop `(StringBuilder.)` 7, external
  `cognitect.transit` 4, `clojure.walk` 2, `with-split-path` 2 (#245),
  `clojure.core.async` 1, `re-matches` 1. Boundaries: 5 native-stdlib, 3 platform,
  30 external.
- Full conformance: 513 active pass, 39 expected failures, 82 pending (634 total);
  six `clojure.pprint` cases are added. All 98 benchmark objects and the embedded
  runtime are byte-identical to the `b9fd05f` control.
- Next: #245 unblocks the 12 macro gaps without new runtime contracts; the
  `StringBuilder` interop and core.async/transit remain architecture decisions
  (#206, #64).

### Macro-parameter destructuring (#245)

- The bootstrap interpreter destructures `fn` parameters and `let` bindings at
  evaluation time: vector patterns, map patterns (`:keys`, `:strs`, `:syms`, `:as`,
  `:or`, explicit keys) and keyword arguments after `&`. Pattern parameters become
  generated names destructured by a `let*` around the body, so `recur` still
  rebinds the original parameters. The analyzer's compiled-pipeline expansion is
  unchanged and still rejects keyword arguments.
- Red: interpreter integration tests and a CLI E2E macro fixture failed with
  `fn: rest deve ser símbolo simples` / `destructuring ainda não suportado`; one
  level-B conformance case is added.
- Corpus audit: the 12 sources behind `deprecated` and `with-split-path` reach later
  gaps. First gaps: Java interop `(StringBuilder.)` 16, external
  `clojure.core.async.impl.protocols` 13, external `cognitect.transit` 4,
  `clojure.walk` 2, interpreter `with-meta` 2 and `array-map` 1 (#246),
  `clojure.core.async` 1, `re-matches` 1.
- Full conformance: 514 active pass, 39 expected failures, 82 pending (635 total).
  All 98 benchmark objects and the embedded runtime are byte-identical to the
  `a57f95e` control.
- Next: #246 is small; `StringBuilder` interop is now the largest gap and needs the
  Java interop policy decision (#206).

### Interpreter with-meta and array-map (#246)

- A type hint inside syntax-quote (`^String text#`) reads as a `clojure.core/with-meta`
  call; the bootstrap interpreter now provides `with-meta` (returning its value,
  since interpreter values carry no metadata), `meta` (always nil) and `array-map`.
- Red: interpreter tests and a CLI E2E macro fixture failed with
  `símbolo não resolvido: clojure.core/with-meta` / `array-map`; one level-B
  conformance case is added.
- Corpus audit: `with-split-path` now expands, and both `sawtooth` sources reach
  `(StringBuilder.)` through their requires (18 interop gaps).
  `io.pedestal.interceptor.chain.debug` reaches `gensym` in `io.pedestal.log/debug`
  (#247; generated names must be unique across the per-namespace interpreters).
- Full conformance: 515 active pass, 39 expected failures, 82 pending (636 total).
  All 98 benchmark objects and the embedded runtime are byte-identical to the
  `67d53e7` control.

### Build-wide gensym (#247)

- The bootstrap interpreter provides `(gensym)` and `(gensym prefix)` (`G__N`,
  `prefixN`). A `GensymCounter` is shared by every namespace interpreter of one
  build (and by the internal `and`/`or` expansion names), so generated names never
  repeat across interpreters; numbering restarts per build, keeping expansion
  deterministic.
- Red: the CLI fixture failed with `símbolo não resolvido: gensym`; with
  per-interpreter counters it then printed 4 instead of the JVM's 20, because
  `lib.scale/scale` captured the local `lib.outer/bind-scaled` passed to it. One
  multi-file level-B conformance case is added.
- Found while testing: compiled code lacks `not=` (#257, 16 uses in the corpus).
- Corpus audit: `io.pedestal.log/debug` expands past `gensym` and stops at `dissoc`;
  a probe shows `*ns*`/`ns-name` are also missing (#256).
- Full conformance: 516 active pass, 39 expected failures, 82 pending (637 total).
  All 98 benchmark objects and the embedded runtime are byte-identical to the
  `49e21db` control.

### Compiled not= (#257)

- `not=` is a compiled-core function with the JVM arities; a three-argument call
  compares adjacent pairs and stops at the first unequal one.
- Red: the new level-C case failed with `função não resolvida: not=`.
- Found while testing: `map` over several collections is rejected with E0103
  (#258).
- Full conformance: 517 active pass, 39 expected failures, 82 pending (638 total).
  A new compiled-core function enters every program, so all 98 benchmark objects
  differ from the `7d39b25` control. Cormen A/B (7 pairs, scale 25): aggregate wall
  1.0133 (95% CI 0.9815–1.0599). Chapter 04 (1.0301, CI 1.0078–1.0818) did not
  reproduce with 15 pairs (0.9865, CI 0.9771–1.0136) against an A/A of 1.0076: noise.

### Interpreter *ns*, ns-name and dissoc (#256)

- While a build-time macro expands, the CLI sets the interpreter's namespace to the
  namespace being compiled, so `*ns*` names the caller as on the JVM; it is the
  namespace's symbol, and `ns-name` returns it. `dissoc` joins the interpreter
  primitives, and interpreter user code starts in `user` after the core loads.
- Red: interpreter tests and a multi-file CLI fixture failed with
  `símbolo não resolvido: ns-name`; one multi-file level-B case is added.
- Corpus audit: `io.pedestal.interceptor.chain.debug` now expands `log/debug` and
  reaches `(StringBuilder.)`; no pinned source stops in the macro interpreter. First
  gaps: `(StringBuilder.)` 19, external `clojure.core.async.impl.protocols` 13,
  external `cognitect.transit` 4, `clojure.walk` 2, `clojure.core.async` 1,
  `re-matches` 1. Behind `StringBuilder`, `clj-commons.pretty-impl` also needs
  `subvec` and `Math/floorDiv`.
- Full conformance: 518 active pass, 39 expected failures, 82 pending (639 total).
  All 98 benchmark objects and the embedded runtime are byte-identical to the
  `57310c2` control.

### Compiled some?, subvec and map-indexed (#261)

- `some?`, `subvec` (copying, `ex-info` `:index-out-of-bounds` on invalid bounds)
  and eager `map-indexed` join the compiled core.
- Red: three new level-C cases failed with `função não resolvida`; the
  `map-indexed` case uses an explicit `fn` because `vector` as a value is #233,
  which `clj-commons.format.exceptions` also needs (`(map-indexed vector frames)`).
- Counting every diagnostic of the corpus (not only the first): `subvec`, `some?`
  and `map-indexed` disappear; `reduced` (19, #265), `find-ns` (18, #266) and
  `keyword` (18, #229) become visible behind them. First gaps are unchanged.
- A new compiled-core function enters every program, so benchmark objects change;
  the Cormen A/B is skipped by maintainer decision.

### Native clojure.walk (#262)

- A compiler-owned `clojure.walk` provides `walk`, `postwalk`, `prewalk`,
  `postwalk-replace`, `prewalk-replace` and `stringify-keys` over maps, vectors,
  lists and seqs; sets and records are leaves until native `set?`/`record?` exist,
  and `keywordize-keys` waits for `keyword` (#229).
- Red: the CLI fixture failed with `namespace não encontrado no source-path:
  clojure.walk`; three pending cases are promoted and one is added through the
  suite generator (only the owned area was regenerated).
- Corpus audit: `prefix-tree` and `map-tree` reach `io.pedestal.internal/deprecated`,
  whose `*suppress?*` is defined by build-time configuration (`System/getProperty`,
  `System/getenv`, classpath resources) that the macro interpreter cannot read
  (#268, a platform gap). Boundaries: 6 native-stdlib, 2 platform, 30 external.
  The corpus use walks records and calls `type`, so its runtime result still needs
  record walking.

### Compiled :refer and :use (#244)

- `ns` forms' `:refer [...]`, `:refer :all` and `:use` (with or without `:only`)
  make functions and vars resolvable unqualified in compiled code, after the
  namespace's own definitions and project-global names and before `clojure.core`;
  `:use` also loads its targets. `:rename`/`:exclude` are not interpreted.
- Red: a multi-file CLI fixture failed with `função não resolvida: shout`, and a
  referred name missing from its target now reports E0101 naming the target; one
  multi-file level-B case is added.
- Corpus (every diagnostic): the 36 `csi` diagnostics disappear; `assert` (18,
  #270) becomes visible behind them. First gaps are unchanged.

### Compiled assert (#270)

- `assert` expands in the analyzer's core macros to `(if x nil (throw (ex-info ...)))`
  with the JVM message text (`Assert failed: <message>\n<form>`); the form is
  printed at build time. Assertions are always enabled; the thrown value is an
  `ex-info` with `:kind :assertion-error` rather than `java.lang.AssertionError`.
- Red: the new level-C case failed with `função não resolvida: assert`; expansion
  unit tests cover both arities and malformed calls.

### Language-gap inventory (#263)

- `scripts/pedestal-upstream-audit.py` now parses every error of each source's full
  diagnostic (the stored text is still truncated to 2048 bytes), records the subject
  as written at the span (`Math/floorDiv`, `.append`, `StringBuilder.`), classifies
  it as `language`, `host`, `regex`, `async` or `external`, stores the per-source
  gaps and a per-class inventory in the baseline, and compares gaps in `--check`.
  `summary` prints the inventory as Markdown. Five script tests failed first.
- Inventory at `47892ff`: 54 language, 39 host, 4 regex, 2 async and 1 external
  subjects. Host subjects mix basic JDK classes (#248) and third-party Java APIs
  (OpenTelemetry, slf4j MDC), which providers serve (step 6).
- Language gaps and their issues, by sources affected (several are cascades of the
  first root cause):

  | Gap | Sources | Issue |
  | --- | ---: | --- |
  | `defn` with an attribute map rejected as nested (`def/defn só é permitido no nível de topo`); cascades `format-stack-frame`, `format-exception*`, `filter-stack-trace-maps`, `read-config`, `pout`, `perr`, `default-formatter` | 18 | [#273](https://github.com/EwertonDCSilv/clojure-compiler/issues/273) — delivered: 54 → 47 language gaps; `for`/`doseq` (#227) became visible |
  | `reduced` | 19 | #265 — delivered (block 3) |
  | `dissoc` with several keys (`aridade inválida para primitiva (3 args)`), `concat` with 3 arguments | 18 / 3 | [#274](https://github.com/EwertonDCSilv/clojure-compiler/issues/274) — delivered; found #287 (`cons` onto a vector) |
  | `case` | 18 | #228 — delivered |
  | `find-ns` | 18 | #266 — delivered (block 6) |
  | `keyword`, `subs` | 18 / 12 | #229 — delivered (batch); `format` moved to [#293](https://github.com/EwertonDCSilv/clojure-compiler/issues/293) |
  | `memoize`, `delay` | 18 / 12 | [#280](https://github.com/EwertonDCSilv/clojure-compiler/issues/280) — delivered (block 7) |
  | `next`, `keep`, `drop-last`, `distinct`, `constantly`, `drop-while`, `every-pred` | 18–1 | [#277](https://github.com/EwertonDCSilv/clojure-compiler/issues/277) — delivered |
  | `simple-keyword?`, `boolean`, `boolean?` | 18–10 | [#278](https://github.com/EwertonDCSilv/clojure-compiler/issues/278) — delivered |
  | `sorted?`, `fn?`, `satisfies?` (runtime type query; needs a codegen dispatch tidy) | 12–3 | [#290](https://github.com/EwertonDCSilv/clojure-compiler/issues/290) — delivered with compiled `gensym`; tidy PR #302 |
  | `deref`, `atom`, `swap!` / `volatile!`, `vswap!` | 15–2 | #43 / #44 — delivered (block 7) |
  | `instance?` with host classes | 15 | #248 (ADR-0021) |
  | `str` as a value | 12 | #233 — delivered |
  | `clojure.string/split-lines`, `last-index-of`, `capitalize` | 12 / 12 / 4 | [#279](https://github.com/EwertonDCSilv/clojure-compiler/issues/279) — delivered (batch) |
  | `comment` | 10 | [#276](https://github.com/EwertonDCSilv/clojure-compiler/issues/276) — delivered |
  | keyword-argument destructuring `& {...}` in compiled code | 10 | [#275](https://github.com/EwertonDCSilv/clojure-compiler/issues/275) — delivered (block 4) |
  | `requiring-resolve`, `resolve`, `ns-name` | 10–3 | [#281](https://github.com/EwertonDCSilv/clojure-compiler/issues/281) — delivered (block 6) |
  | `qualified-symbol?`, `array-map`, `tap>` | 10–1 | [#295](https://github.com/EwertonDCSilv/clojure-compiler/issues/295) — delivered (batch) |
  | `pr-str` | 2 | [#282](https://github.com/EwertonDCSilv/clojure-compiler/issues/282) — delivered (batch) |
  | `binding` of user `^:dynamic` vars | 1 | [#283](https://github.com/EwertonDCSilv/clojure-compiler/issues/283) — delivered (block 9, tidy PR #310) |
  | `io.pedestal.internal/*suppress?*` build-time configuration | 2 | [#268](https://github.com/EwertonDCSilv/clojure-compiler/issues/268) — delivered (block 11) |
  | `butlast`, `partition-by`, `map->Node`, `type` (prefix-tree) | 2 | [#313](https://github.com/EwertonDCSilv/clojure-compiler/issues/313) — delivered (block 12, tidy PR #315) |

### defn attribute maps (#273)

- Top-level `defn`/`defn-` recognition skips an attribute map after the name or
  docstring, and a trailing attribute map only in the multi-arity form (a
  single-arity body may end in a map literal).
- Red: a level-B case failed with `def/defn só é permitido no nível de topo`;
  unit tests cover both positions and the map-literal body.
- Inventory: 54 → 47 language subjects; the cascaded `format-stack-frame`,
  `format-exception*`, `filter-stack-trace-maps`, `pout`, `perr` and
  `default-formatter` disappear, and `for`/`doseq` (#227) become visible.

### Compiled comment (#276)

- `comment` expands to nil among the analyzer's core macros, without analyzing its
  body. Red: a level-C case failed with `função não resolvida: comment`.
- Two level-D Exercism exemplars blocked only by a trailing `comment` passed
  unexpectedly and are promoted from xfail to active (531 active, 37 xfail).
- Inventory: 47 → 46 language subjects.

### Variadic dissoc and concat (#274)

- `(dissoc m k1 k2 ...)` expands to nested one-key calls in the analyzer's core
  macros (`(dissoc m)` is `m`); `concat` is variadic in the compiled core.
- Found while testing: native `cons` onto a vector drops the vector
  (`(cons 2 [3 4])` is `(2)`), which made `(concat '(1 2) [3 4])` return `(1 2)`;
  `concat` now copies its last collection into a list, and the runtime bug is #287.
- Red: a level-C case failed with `aridade inválida para primitiva (3 args)`.
- The generated `concat-invalid-arity` case asserted that `(concat)` is an arity
  error, a native limitation the JVM does not have (`(concat)` is `()`); it failed
  as "build unexpectedly succeeded" and is removed from the generator's
  invalid-arity list, with `(concat)` covered by the new JVM-equal case.

### Compiled sequence functions (#277)

- `next`, `keep`, `drop-last`, `drop-while`, `distinct`, `constantly` and
  `every-pred` join the compiled core, eager like the native `map`, with JVM nil
  handling and no transducer arities. Red: three level-C cases failed with
  `função não resolvida` (shown with the previous compiler).

### Compiled boolean predicates (#278)

- `boolean`, `boolean?` and `simple-keyword?` join the compiled core. `fn?`,
  `sorted?` and `satisfies?` need a runtime type-query primitive; the codegen
  dispatcher is at its size baseline, so they move to #290 with a preceding tidy.
- Red: a level-C case failed with `função não resolvida: boolean`.

### Compiled case (#228)

- `case` expands among the analyzer's core macros into one local and a linear
  `if` chain of `=` tests against quoted constants (lists of alternatives become
  `or`), ending in the default or `(throw (ex-info "No matching clause: ..." {}))`.
  Results equal the JVM's constant-time dispatch.
- Red: a level-B case failed with `função não resolvida: case`; unit tests cover
  the expansion.

### Small-implementation batch: subs, keyword, pr-str, clojure.string (#229, #279, #282)

- Delivered in one commit at the maintainer's request. Compiled core: `subs`
  (UTF-8 byte offsets; offsets inside a character are fatal), `keyword` (one and two
  arguments, nil-safe), `pr-str` (strings unquoted, ADR-0016). Native
  `clojure.string`: `split-lines` (no regex; JVM trailing-empty rule),
  `last-index-of` and ASCII `capitalize`.
- Runtime: `cljn_keyword`, `cljn_keyword2`, `cljn_str_sub` and
  `cljn_str_capitalize`, covered by a new C ABI harness test with rooted inputs;
  sanitizers pass. `keyword` joins the existing symbol dispatch arm, so
  `clojure-codegen/src/lib.rs` stays at its baseline.
- Red: three level-C cases failed with `função não resolvida` (previous compiler).
  `format` moved to #293.

### Small-additions batch 2 (#295)

- One commit at the maintainer's request: the identifier predicates
  (`qualified-symbol?` and its neighbours), `array-map` and `tap>` (no tap set; it
  returns true) join the compiled core. `tap>` moved here from #281.
- Red: a level-C case failed with `função não resolvida: qualified-symbol?`.

### Block 3: cons tails, reduced and multi-collection map (#287, #265, #258)

- One commit. Runtime: `cljn_cons` turns a vector, set or sorted-collection tail into
  its seq (maps stay unseqable, #216); a C ABI harness test covers it, and
  sanitizers pass. Compiled core: `reduced`/`reduced?`/`unreduced` (marker map
  `{:cljn-reduced x}`) with early termination in `reduce` and `reduce-kv`; `map`
  and `mapv` over several collections.
- Red: with the previous compiler `(cons 2 [3 4])` printed `(2)`, `reduced` was
  unresolved and `map` rejected three arguments (E0103).

### Block 4: for, doseq and keyword arguments (#227, #275)

- New analyzer module `comprehension.rs`: `for`/`doseq` expand to nested
  `clojure.core/reduce` calls whose step functions destructure each binding;
  `:let`/`:when`/`:while` apply in order (`:while` stops its level with `reduced`);
  `for` conjs onto a list and reverses it.
- Map patterns coerce their value as the JVM does (keyword-argument seqs become
  maps, a single trailing map passes through); the `& {...}` rejection is removed.
  `reduce` folds maps over `[k v]` entries. Fixed: an empty rest parameter binds nil
  instead of `()`.
- Red: `for` unresolved and E0100 for `& {...}`; the former xfail
  `destructuring/keyword-arguments` passed and is promoted. Unit tests that
  asserted the old rejection and expansion shape now assert the new contract.
- Inventory: 27 → 23 language subjects; `range` with two arguments (18), compiled
  `gensym` (2) and `binding` of `*print-length*` become visible.

### range arities (#300)

- `range` gains start/end/step arities with negative steps; a zero step throws
  `:invalid-input`. The one-argument body is unchanged (loop optimization).
- Notes from the inventory: `extend-protocol` in `io.pedestal.log` fails because
  it extends protocols to slf4j classes (a host/provider gap for steps 5–6, not
  language); compiled `gensym` (2) needs a runtime counter and joins #290.

### Runtime type queries (#290)

- Tidy first (PR #302): the direct runtime-call dispatch moved out of
  `clojure-codegen/src/lib.rs` (98 objects byte-identical; 3061 → 3049 lines).
- `Prim::Query(QueryOp)` adds `fn?`, `sorted?` and the `gensym` counter;
  `satisfies?` lowers through a new analyzer module with the protocol's first method
  id. Runtime entries in `60_records_and_dispatch.c`, covered by the C ABI harness;
  sanitizers pass. `lib.rs` stays at 3049 lines.
- Found: `defrecord` inline protocol methods build but are never registered, so
  they fail at runtime (#303).

### Variadic primitives as values (#233)

- A variadic primitive in value position stands for a fixed multi-arity function
  (new analyzer module `prim_values.rs`, read with `clojure-reader`): the
  two-argument method calls the primitive directly; other arities fold with
  `reduce` or loop (comparisons). Covered: `+`, `*`, `-`, `str`, `vector`, `list`,
  `hash-map`, `hash-set`, `=`, `<`, `<=`, `>`, `>=`; the `print` family keeps E0100.
- Red: E0100 for `str` as a value and a wrong-arity failure for `(apply + 1 [2 3])`.

### Block 6: namespace reflection (#266, #281)

- New analyzer module `reflection.rs`: `resolve`, `requiring-resolve` and `find-ns`
  are special forms; programs using them get two synthesized `clojure.core`
  functions (a var table of every top-level `def`/`defn` and the namespace set).
  `resolve` returns values, not Vars; core primitives resolve to nil.
  `*ns*` is `user` at run time and `ns-name` returns the namespace symbol.
- Red: `função não resolvida: resolve`. Programs that do not use reflection get no
  table, so other generated code is unchanged.

### Block 7: mutable references (#280, #43, #44)

- Runtime: a `Ref` type (kind + value, marked by the collector) with `cljn_ref_new`,
  `cljn_ref_get`, `cljn_ref_put` and `cljn_ref_kind`, lowered through
  `Prim::Ref(RefOp)` in `runtime_calls.rs`; C ABI test with forced collections;
  sanitizers pass.
- Compiled core: atoms, volatiles, delays (the `delay` macro wraps a thunk),
  `force`, `realized?`, `memoize`, `meta`/`with-meta`. Single-threaded; no
  validators or watches; `compare-and-set!` compares with `=`.
- The Exercism exemplar `coordinate-transformation` (xfail: atoms unavailable)
  passes and is promoted.

### Block 8: named-fn self-reference and small core gaps (#308)

- New analyzer module `named_fn.rs`: a named `fn` whose body uses its name binds it
  through an atom cell filled after the closure exists (one deref per call).
- `set?` joins the runtime queries; the compiled core gains `empty` and `list?`;
  `ns-resolve` joins the reflection forms.
- Red: `função não resolvida: fact` (previous compiler).

### Block 9: user dynamic Vars and inline record methods (#283, #303)

- Tidy first (PR #310): `binding` analysis moved to `binding.rs` (98 objects
  byte-identical; `analysis.rs` 889 → 831 lines).
- `binding` with user globals evaluates values first, stores each with the internal
  `__cljn-set-global!` (a `DefGlobal`) and restores it in `finally`; runtime Vars
  keep their thunk path and can be mixed in.
- New analyzer module `records.rs`: `defrecord` inline implementations become an
  `extend-type` with fields bound by name (parameters shadow fields).

### format and printer Vars (#293)

- `format` (compiled core) handles `%s`, `%d`, `%,d`, `%%` and `%n`, rejecting other
  directives; `%,d` always groups with commas. `*print-length*`/`*print-level*`
  exist as bindable `^:dynamic` defs (the native printer ignores them).
- The JVM oracle for the case runs under an English locale, because the JVM's
  `%,d` follows the default locale.

### Build-time configuration in the macro interpreter (#268)

- The interpreter's new `host` module provides `System/getProperty` (always `nil`:
  there are no JVM system properties at build time), `System/getenv`,
  `Boolean/valueOf`, `io/resource` (always `nil`), `boolean?`,
  `qualified-symbol?` and `when-let`, so `io.pedestal.internal`'s `read-config`
  and the macros that consult `*suppress?*` evaluate.
- Red: interpreter tests failed with `função não resolvida: getProperty` and
  `macro desconhecida: when-let`; a CLI E2E builds the same macro with the
  environment variable unset and set, and a level-B case covers the unset build.
- Limit: a `def` that reads the environment is also compiled natively, where
  `System/getenv` is a host gap (#248).
- Corpus audit: `*suppress?*` disappears; `prefix-tree` and `map-tree` reach their
  own source, so `StringBuilder.` first gaps go from 19 to 21 and four language
  subjects appear (`butlast`, `partition-by`, `map->Node`, `type`), registered
  as #313.

### Prefix-tree core and records (#313)

- Compiled core: `butlast`, `partition-by` (eager, `f` called once per item),
  `record?` and `type` over the new internal `__cljn-type-key` query
  (`cljn_type_key`, already in the ABI; no runtime change).
- Analyzer: a record name in value position is its dispatch key, the keyword that
  `type` returns for records; `records.rs` generates `map->Name` only for factories
  the program mentions, so other programs compile unchanged.
- `clojure.walk/walk` associates transformed entries onto a record, keeping its type.
- Tidy first: the fixed-arity primitive value lambda moved to `prim_values` (PR
  #315), so `analyze_symbol_value` does not grow.
- Found and registered: maps are not seqable natively (#316); keywords, maps and
  sets are not callable as values (#317). Both are runtime gaps the compile-only
  audit cannot see.
- Corpus audit: 6 → 2 language subjects (`instance?`, `extend-protocol` on slf4j
  classes, both host-bound).

### Strings and maps as sequences (#216, #316)

- Decision: the string character unit is the Unicode scalar value, the unit of
  immediate Chars (recorded in RUNTIME_SPEC). `count`, `nth`, `get`, `contains?`,
  `first`, `rest`, `subs` and `index-of` convert indices by scanning the UTF-8
  bytes; JVM parity holds except for astral characters (1 here, 2 on the JVM).
  ADR-0021, accepted 2026-12-05, replaces this unit by UTF-16 code units over WTF-8
  strings (#322).
- Maps and records seq as `[k v]` vectors in `keys` order; `key`/`val` added;
  `cons` onto a string, map or record seqs it.
- Red: `nth: receptor não indexado nem sequencial`, `first: não é uma sequência`
  and `símbolo não resolvido: key`; two level-C cases (GC stress), C unit tests
  for the index helpers and ABI tests for both views.
- Contract change: the #229 ABI test indexed `subs` by bytes; it now uses
  character indices with the same exact assertions. `content-length` counts the
  UTF-8 bytes of a string body explicitly.
- Fixed in passing: the sorted-map entry walk did not root a fresh entry across
  its cell allocation; the new GC-stress case caught it.
- Pedestal's prefix-tree `wild?` (`(first s)` over a path segment) now runs.

### Callable keywords and collections (#317)

- `gen_call_value` and `gen_apply` replace the void `cljn_check_fn` with
  `cljn_as_fn`, which returns a function object unchanged and wraps a keyword,
  symbol, map, set or vector in a `Fn` whose C entry performs the lookup. The
  `T_FN` path keeps one runtime call per indirect call; generated code changes at
  every indirect call site (Cormen A/B skipped by maintainer decision).
- Scope correction recorded on the issue: JVM records are not `IFn`, and sets
  accept one argument only; both are matched natively.
- Red: `valor chamado não é uma função` for `(map :k ...)`; a level-B case (GC
  stress) and a C ABI test cover every callable kind and not-found arguments.
- `cljn_multi_register` stores a keyword or collection dispatch function as its
  wrapper, so `(defmulti describe :kind)` works: the xfail
  `b.multimethods.keyword_dispatch_function` is promoted (now with GC stress), and
  the unexpected pass `d.external.exercism.card_games` (`(some #{n} l)`) too.

## Step 5: interceptor namespaces and JDK classes

**Gate:** Execute original interceptor namespaces with explicit native dependency
contracts and differential chain tests; includes the basic JDK classes the sources
call directly

**Tracking:**

- #42/#44/#45/#64.
- [#248](https://github.com/EwertonDCSilv/clojure-compiler/issues/248): ADR-0021
  accepted 2026-12-05; slices #322 (UTF-16/WTF-8 strings) → #323 (registry, interop
  lowering, `String`) → #324 (`StringBuilder`) → #325 (`Throwable`, class `catch`)
  → #326 (statics, `AtomicLong`) → #321 (`instance?`/`extend-type` names) → #327
  (streams, `URLEncoder`).
- Found on the way: #349, #350, #357, #358, #360, #363–#367, #379–#381.
- Exit blockers: #368 → #369 (`core.async`, ADR-0023), #370 → #371 → #372 (regex,
  ADR-0022, epic #264), #391–#393 (`print-method`, `:pre`/`:post`,
  protocol-interface calls in `io.pedestal.interceptor`).

**Status:** in progress.

- On master: ADR-0021 slices #322–#326 and #321, plus #349, #358 and #360/#363–#366
  (PR #382).
- #327, #350 and #357 open.
- On master through PR #387: #367, #379–#381 and ADR-0022 (#370).
- ADR-0022 and ADR-0023 (#368) accepted 2026-12-06.
- #369 (`core.async` subset), #371 (regex engine, literals) and #372 (regex API)
  implemented and tested.
- The ADR-0021 §7 amendment (#367) awaits maintainer acceptance.
- #391–#393 (`print-method`, `:pre`/`:post`, protocol-interface calls) implemented
  and tested, so `io.pedestal.interceptor` and `io.pedestal.interceptor.chain` build.
- The differential chain case runs the original chain (#408) and is active with #409
  (`io/resource` returns nil for an absent resource and searches embedded
  `--resource-path` roots).
- The exit criteria are met in the tested branches pending their merge.
- #350 (readable `pr`), #357 (`catch` E0140) and #327 (`URLEncoder`/`URLDecoder`; its
  stream views moved to #413 in step 6) implemented and tested.
- Remaining: the #367 amendment and the merges.

### UTF-16 string units (#322, ADR-0021 slice 0)

- One index unit everywhere, the UTF-16 code unit, over WTF-8 strings: `95_strings.c`
  locates units (`str_unit_offset` reports the low half of a 4-byte character),
  reads surrogate halves, and `cljn_str_from`/`cljn_str_concat` join adjacent
  halves (`str_join_surrogates`); stdout, stderr and file writers print an unpaired
  half as `?`.
- Red: `(count "a😀b")` was 3 (JVM 4); a level-C case (GC stress) matches the JVM
  byte for byte, and C unit tests cover locating, seqs, joining and stray bytes.
- Known difference: `spit` and `bytes` still write an unpaired half's WTF-8 bytes.

### Host-class registry and String members (#323, ADR-0021 slice 1)

- `clojure-analyzer/src/host_classes.rs` holds the closed registry (data only);
  `interop.rs` classifies `.m`, `.`, `..`, `Class.`, `new` and `Class/m` and lowers
  registered members to compiled-core functions `__cljn-host-<method>-<arity>`,
  reached from `resolve_call` only after primitives, locals and definitions.
  Unregistered classes and members are E0140/E0141; receivers without the member
  throw `:unsupported-host-call`.
- Registered: `java.lang.String` `length`, `charAt`, `substring` (1, 2) and
  `indexOf` (1, 2) in UTF-16 units; `indexOf` with a char is rejected, as the JVM's
  reflective call is.
- Red: `função não resolvida: .length`; a level-E case (GC stress) matches the JVM,
  CLI E2E tests cover E0140/E0141 spans and the catchable receiver error, and a
  unit test checks every registry member has a core function.
- Corpus audit: E0140/E0141 are host gaps named as written; `StringBuilder.`
  remains the first gap of 21 sources (#324 next).

### Native StringBuilder (#324, ADR-0021 slice 2)

- Runtime: `T_SBUILDER` in `runtime/97_string_builder.c` owns a malloc'd WTF-8
  buffer freed by the sweep (an implementation note in ADR-0021 records the change
  from a GC-managed array); `append` allocates no GC object, joins a surrogate pair
  across the boundary and keeps the UTF-16 length; the logical capacity follows the
  JVM rule (16, n or 16 + length; max(needed, 2 * old + 2)). `str` reads the
  content, `type` is `java.lang.StringBuilder` (dispatch key 1013), and `print`
  shows `#object[java.lang.StringBuilder "…"]` without the identity hash.
- Registered: constructors with 0 and 1 argument (capacity, string or builder),
  `append`, `length`, `toString` and `capacity`; `String` gains `toString`.
  `append` of nil appends `null`; a negative capacity throws
  `:negative-array-size`.
- Red: E0140 for `(StringBuilder.)`; a level-E case after `pretty-impl/padding`,
  `table/make-bar`, `exceptions/demangle` and route query splitting (GC stress)
  matches the JVM, a C unit test covers growth, the surrogate join and the sweep
  freeing buffers, and a CLI E2E covers the catchable errors.
- Found and registered: `dotimes`, `while`, `long`, `identical?` and `repeat` are
  missing (#349); `pr-str`/`prn` do not quote strings (#350).
- Corpus audit: the 21 sources move from `StringBuilder.` to `dotimes` (#349); host
  subjects 43 → 41 (`StringBuilder.` and `.append` gone); language subjects 2 → 5
  (`dotimes` 21, `long` 14, `while` 6 became visible).

### Throwable hierarchy and class-based catch (#325, ADR-0021 slice 3)

- Runtime: `T_HOST` objects in `runtime/98_host_objects.c` hold a class name
  symbol and four slots (Throwable: message, cause, data; StackTraceElement:
  class, method, file, line). The class symbol is the type key, so `type` returns
  it; `str` follows the JVM `toString`, print a one-line `#error {...}` with an
  empty `:trace`. `cljn_try` now runs `finally` when a `catch` throws and keeps the
  in-flight exception rooted while `finally` runs.
- Registered: `Throwable` → `Exception` → `RuntimeException` →
  `IllegalArgumentException`/`IllegalStateException`/`ArithmeticException`/
  `clojure.lang.ExceptionInfo`, with one constructor family; `.getMessage`,
  `.getCause`, `.getStackTrace` (empty), `.getData`; `StackTraceElement` and its
  four readers. `ex-info` returns an `ExceptionInfo` (with an optional cause) and
  `ex-cause` is added.
- `catch`: clauses are tried in order against the class and its registered
  subclasses; the value is rethrown when none matches. Values thrown directly
  match `Exception` and `Throwable`; unregistered names stay catch-all until #357.
- Red: "múltiplos catch não suportados" and E0141 `.getMessage` on a level-E case
  in the `interceptor.chain`, `http.route` and `format.exceptions` shapes (GC
  stress, JVM-equal); C unit tests for slots, print forms and the throwing catch
  (mutation-checked), and CLI E2E for the native-only forms.
- Promoted: `b.exceptions.typed_multiple_catches`, `d.errors.typed_exception_api`.
- Corpus audit: host subjects 41 → 36 (`.getCause`, `.getClassName`,
  `.getStackTrace`, `IllegalArgumentException.`, `RuntimeException.`,
  `StackTraceElement.` gone); behind them `Thread/currentThread` (12) and
  `Class.getName` (14) became visible, registered as #358.

### Host statics and AtomicLong (#326, ADR-0021 slice 4)

- Registered statics: `Math/floorDiv`, `Integer/parseInt`, `Long/parseLong` (63-bit
  fixnum range), `Boolean/valueOf`, `System/getenv` (0 and 1 argument),
  `System/getProperty` (`user.dir`, separators, default) and `System/console`
  (nil); `NumberFormatException` joins the Throwable family.
- `AtomicLong` is a `T_HOST` object written through `__cljn-host-object-set!`
  (`cljn_host_object_set`), with `get`, `set`, `incrementAndGet`,
  `decrementAndGet`, `getAndIncrement`, `addAndGet`, `getAndSet` and
  `compareAndSet`; print shows `#object[java.util.concurrent.atomic.AtomicLong "v"]`.
- `:import` specs (`pkg.Class`, `(pkg A B)`, `[pkg A B]`) map short names per
  namespace (`refers.rs`); interop forms and `catch` resolve through them.
- Red: E0140 `AtomicLong` and E0141 `.get`/`.incrementAndGet` on a level-E case in
  the `interceptor.chain`, `internal`, `service.impl` and clj-commons shapes (GC
  stress, JVM-equal); C unit test for slot writes; CLI E2E for the native ranges
  and forms.
- Corpus audit: host subjects 36 → 32 (`Math/floorDiv`, `System/getenv`,
  `System/getProperty`, `Boolean/valueOf` gone); `long` grows from 14 to 20 sources
  (#349). Registered: #360 (`String.lastIndexOf`/`regionMatches`,
  `Compiler/CHAR_MAP`).

### instance? and clojure.lang type names (#321, ADR-0021 slice 5)

- `clojure-analyzer/src/type_names.rs` lowers `(instance? Class x)` with a literal
  class: records by short, imported or fully qualified name compare `(type x)`;
  `java.lang` `String`/`Long`/`Double`/`Boolean`/`Character`/`Object` and the
  `clojure.lang` interfaces of native values call a core predicate
  (`IPersistentMap` covers records through `__cljn-instance-map?`); registered
  host classes test `(type x)` against the class and its subclasses. A class held
  in a local reaches the core `instance?`, which compares `(type x)` exactly. An
  unknown literal class is E0140, so the audit counts it as a host gap.
- `extend-type`/`extend-protocol` accept fully qualified `clojure.lang`/`java.lang`
  names and `IPersistentMap`, `IPersistentVector`, `IPersistentSet`,
  `IPersistentList` and `ISeq`; records are found by their last name segment.
  Records keep their own key, so an `IPersistentMap` extension does not reach them.
- Red: `tipo desconhecido em extend-type: IPersistentMap` and `função não
  resolvida: instance?` on a level-E case in the `route.internal`,
  `route.definition.verbose`, `internal`, `interceptor` and `format.exceptions`
  shapes (GC stress, JVM-equal), plus analyzer unit tests.
- Corpus audit: `instance?` (17) leaves the language inventory; behind it `bean`
  (14, language) and `Pattern` (14, host, waits for #264) became visible. The two
  `extend-protocol` gaps are multi-arity protocol methods in `io.pedestal.log`.
  `filterv` is missing too (`route.definition.table`).

### dotimes, while, long, identical? and repeat (#349)

- `clojure-analyzer/src/loops.rs` expands `dotimes` (limit evaluated once through
  `long`) and `while` to `loop*`/`recur`; both return nil. `long` is the `int`
  primitive; `identical?` is `QueryOp::Identical` over the new runtime entry
  `cljn_identical` (equal immediates and keywords are identical, strings and
  symbols by reference); `(repeat n x)` is an eager core list.
- Red: five `função não resolvida` errors on a level-C case in the
  `pretty-impl`, `ansi`, `format.exceptions` and `interceptor.chain` shapes (GC
  stress, JVM-equal); unit tests for the expansions; a C unit test for identity.
- Corpus audit: language subjects 5 → 2 (`dotimes` 21, `long` 20 and `while` 6
  gone); `clj-commons.pretty-impl` builds. Remaining language gaps: `bean` (#365)
  and multi-arity protocol methods (#364).
- Step-5 exit blockers registered from the dependency graph of
  `io.pedestal.interceptor.chain`: #363 (`filterv`, `peek`/`pop`,
  `PersistentQueue`), #364, #365, #366 (`eval`, `var`, `Var`), #367 (slf4j
  provider), #368/#369 (`core.async` single-threaded subset, ADR first) and the
  regex slices #370–#372 of epic #264, besides #357, #358 and #360.

### Class names and the current thread (#358)

- `class` delegates to `type`; class literals resolve to fully qualified name
  symbols after locals and Vars, with the existing `:import` rules. Records keep
  their name keyword; native maps, sequences and functions keep interface names.
  These names do not provide JVM Class identity or reflection.
- `getClass`, `getName` and `getSimpleName` cover the corpus's class-name calls.
  `Thread/currentThread` returns one rooted host object named `main`, with an
  empty stack trace; its display text is fixed. Native `.getClass` on nil returns
  nil rather than throwing the JVM's NullPointerException.
- The level-E differential fixture covers the corpus shapes under GC stress.
  Analyzer tests cover class resolution and registry entries; the C harness checks
  Thread display and preserves AtomicLong display.
- Reviewed corpus audit: `.getName` disappears from 14 sources,
  `Thread/currentThread` from 12, and `Object` from 14. Five of 44 pinned sources
  build; the remaining language, regex, async and external gaps remain tracked.
- Prerequisite deliveries #321 (PR #362) and #349 (PR #374) were merged into
  their parent feature branches; they are not yet reachable from `master`.

### Interceptor-namespace language contracts (#360, #363–#366)

- #360: `Class/FIELD` in value position calls a registered static field
  (`Compiler/CHAR_MAP`, default-imported); String gains `lastIndexOf` and
  `regionMatches`.
- #365: `bean` of a Throwable gives the JVM's key set with empty stack traces;
  a multimethod dispatch value that is a class symbol falls back to the
  `java.lang.Object` method before `:default`.
- #364: protocol methods with several arities in `defprotocol`,
  `extend-protocol`, `extend-type` and inline record methods.
- #363: `PersistentQueue/EMPTY` is a host object over a vector; `conj`, `count`,
  `first`, `rest` and `empty?` read it in the runtime; `peek`, `pop` and `filterv`
  are compiled core. The Exercism `bird-watcher` case became an unexpected pass
  and was promoted.
- #366: `(var x)` interns one `clojure.lang.Var` per qualified top-level name,
  read by `deref`; leaf host-object classes such as `Var` are `extend-type`
  targets; `eval` throws a catchable `:unsupported` ex-info.
- Reviewed corpus audit: the language inventory is empty (`bean` and
  `extend-protocol` gone) and `.lastIndexOf`, `.regionMatches` and
  `Compiler/CHAR_MAP` left 14 sources each. Per-namespace outcomes are unchanged:
  the interceptor namespaces stop at `clojure.core.async` (#368/#369) and
  `io.pedestal.log` at regex in `clj-commons.ansi` (#264, #370–#372).
- Found on the way and registered: #379 (user macros inside `->` expand before
  threading), #380 (`with-bindings` over a map of Vars, used by
  `chain/execute`) and #381 (`conj` with 0, 1 or several items).

### Native slf4j provider (#367)

- `org.slf4j.LoggerFactory`, `Logger`, `MDC` and `spi.MDCAdapter` resolve through
  registry entries whose members are compiled-core code reproducing the pinned
  reference provider slf4j-simple 2.0.17: `[main] LEVEL name - message` on
  stderr, default level info (`CLJN_LOG_LEVEL` overrides it), one Logger per
  name and the no-op MDC adapter, which the JVM run of the same case confirmed.
  Registering third-party names is a proposed amendment to ADR-0021 §7, pending
  maintainer acceptance.
- `maybe-init-java-util-log` compiles: `(. Class static)` targets, a context
  class loader whose `loadClass` throws ClassNotFoundException, and
  `getMethod`/`invoke`/`make-array` stubs that throw `:unsupported`.
- The level-E case is JVM-equal on stdout and stderr with the pinned slf4j JARs
  on the oracle classpath; CLI E2E covers levels, throwables and the stubs.
- Reviewed corpus audit: `Logger`, `LoggerFactory/getLogger`, `MDC/getMDCAdapter`,
  `MDCAdapter` and `.currentThread` left the host inventory (29 → 24 subjects);
  per-namespace outcomes are unchanged, as `io.pedestal.log` still stops at
  regex in `clj-commons.ansi` (#264, #370–#372).

### conj arities and threading over user macros (#381, #379)

- #381: `conj` with no arguments, one collection or several items, as a call
  (rewritten to binary `conj`) and as a value (a multi-arity function).
- #379: the user-macro stage threads `->`, `->>`, `some->`, `some->>`, `cond->`
  and `cond->>` before expanding their steps, so `(-> ctx (chain/bind *x* v))`
  calls `bind` with the context, as on the JVM.
- Both are JVM-equal cases under GC stress. Corpus outcomes are unchanged; they
  remove failures that `io.pedestal.interceptor.chain` users and the existing
  fixtures had to work around.

### with-bindings (#380)

- `with-bindings` expands to the compiled-core `with-bindings*`, which checks
  every key, sets each Var through the setter that a global `def`'s Var now
  carries, runs the body and restores the values in a `finally`, as
  `chain/execute` needs for its `:bindings` map. A `defn` Var throws the JVM's
  IllegalStateException; any `def` can be bound natively, as with `binding`.
- JVM-equal case under GC stress plus a CLI E2E for the native rules. Corpus
  outcomes are unchanged; `io.pedestal.interceptor.chain` still stops at
  `clojure.core.async` (#368/#369).

### Single-threaded core.async (#369)

- Compiler-owned `clojure.core.async` and `clojure.core.async.impl.protocols`
  (ADR-0023): channels are `ManyToManyChannel` host objects, also `ReadPort` and
  `WritePort` for `instance?`; `chan`, `put!`, `take!`, `close!`, `<!!` and
  `>!!`. One FIFO dispatch queue runs at `<!!`/`>!!` and after the last
  top-level form; a yield point that cannot complete throws IllegalStateException.
- A build pass after core-macro expansion rewrites `go` into continuations of
  `__take`/`__put`/`__bounce`; a parking `loop` becomes a self-referring local
  function; parks inside `fn`, `try` and other opaque forms are E0100.
- JVM-equal case under GC stress (`wrap-handler` and `go-async` shapes), CLI
  E2E for the native-only contracts (deadlock, exit drain, uncaught reports,
  100,000 parks on a bounded stack, E0100) and unit tests of the rewrite.
  Dynamic bindings are not captured by queued work yet (#390).
- Reviewed corpus audit: the async inventory is empty and
  `io.pedestal.interceptor.impl` builds (6 of 44 sources). Fourteen namespaces
  moved past `clojure.core.async` and now stop at regex (#371/#372),
  `cognitect.transit` or `ring.middleware.cookies`; analysis reaches more source,
  so the inventory grows to 7 language and 33 host subjects. Registered:
  #391 (`print-method`), #392 (`:pre`/`:post`) and #393 (protocol-interface
  calls), which `io.pedestal.interceptor` needs for step 5, and #394 (core
  functions of `io.pedestal.http.route`, step 6).

### Native regex literals (#371)

- C runtime engine of ADR-0022 (`runtime/99_regex_{syntax,parse,program,match}.c`):
  Thompson construction to a priority Pike VM over code points, with MARK/CHECK
  loops for Java's zero-length iteration rule; programs are `T_BYTES` slots of
  `java.util.regex.Pattern` host objects. Literals compile once per site through
  `clojure.core/__cljn-regex-literal`; `re-matches` and `re-find` match them.
- The analyzer's recognizer checks every literal at build time (E0150 outside
  the dialect, E0151 invalid or above the limits) against a pattern table shared
  with the C harness, which also checks 57 JVM-recorded matches and every
  pattern prefix under the sanitizers. Porting the grammar exposed three runtime
  parser defects (a non-ASCII escape read as `\d`, a comment ended inside a
  UTF-8 sequence, a quantifier after `\Q…\E` applied to the whole quote), and
  the JVM cases a matcher one (an empty iteration cut by an earlier visit),
  fixed before delivery; the fix adds a limit of 16 nested loops over
  sub-patterns that match "" (ADR-0022 amendment).
- Reviewed corpus audit: the 24 regex-literal and 28 `re-matches` subjects and
  the `Pattern` host subject left the inventory; every interceptor namespace,
  `io.pedestal.log` and `clj-commons.*` now stop first at `clojure.string/split`
  (#372). Builds stay at 6 of 44 sources.

### Native regex API (#372)

- `re-pattern`, `re-seq`, `Pattern/compile`, `Pattern/quote` and `.pattern`, and
  `clojure.string/split`, `replace` and `replace-first` with a Pattern, written
  in the compiled core over the #371 engine. The engine reports each match's
  start; two internal cursor primitives copy the text between matches and step
  one code point past an empty match, as `Matcher.find` does.
- Three JVM-equal cases under GC stress (`regex-api`, `split`, promoted from
  pending, and `replace-regex`) and CLI tests of the native-only contracts.
- Reviewed corpus audit: the regex inventory is empty and 16 of 44 sources build
  (was 6): `clj-commons.ansi`, `clj-commons.format.*`, `io.pedestal.log`,
  `environment`, `internal`, `json`, `metrics.spi`, `interceptor.chain.debug`
  and `route.sawtooth.impl` join them. The interceptor namespaces stop at
  `print-method` (#391); the route namespaces at `interleave`, added to #394.
  Found on the way: #399 (hexadecimal, radix and octal integer literals).
  Registered after the review: #401 (`parse-long` family), #402
  (`java.lang.Character`), #403 (`re-matcher`/named groups), #404 (quoted regex
  literals) and #405 (linear `clojure.string/join`).

### Interceptor namespace blockers (#391–#393)

- #392: a condition map before more body forms of `fn`/`defn`/`defn-` becomes
  `assert`s for `:pre` and, with `%` bound to the result, for `:post`; the
  rewrite runs before named-fn self-reference and destructuring.
- #393: `(.enter ^ns.OnEnter component context)` calls the protocol method when
  the hint names a program protocol that declares it, ahead of host members of
  the same name (slf4j's `.error`).
- #391: `print-method` is a compiled-core multimethod on `class`; the native
  printer calls a hook for every record and host object (also inside
  collections), and `:default` writes the native form. `java.io.Writer` is
  registered with `.write`, `(.name i)` reads a record field, and `defmulti`
  skips a docstring and attribute map.
- JVM-equal cases under GC stress (`fn-conditions`, `protocol-interface-calls`,
  `print-method-records`), unit tests of each rewrite and CLI tests of the
  native-only error contracts.
- Reviewed corpus audit: 20 of 44 sources build (was 16): `io.pedestal.interceptor`,
  `interceptor.chain`, `http.params` and `http.secure-headers` join them; the
  language inventory drops `%` and `print-method` (6 subjects) and the host
  inventory `.enter` (31). `number?`, missing in the `fn-conditions` case, is
  already part of #394.

### Differential interceptor chain (#408)

- Conformance cases can declare `run.source_roots`; the native build gets them
  as `--source-path` and the oracle appends them to its classpath, so a case runs
  the pinned corpus without copying it.
- `level-d-pure-libraries/pedestal/interceptor-chain` drives the original
  `io.pedestal.interceptor.chain`: enter/leave order, `:error` handling, an
  unhandled error, `terminate-when`, `enqueue` during execution, `print-method`
  and `go-async`, compared with Clojure 1.12.5 on the same sources.
- Native stdout and stderr equal the JVM's byte for byte. The case first
  stopped at `clojure.java.io/resource`, which threw `:unsupported` by the #232
  contract while `io.pedestal.internal` looked up its optional config resources.
  #409 replaced that contract: an absent resource is nil, as on the JVM, and
  `build --resource-path DIR` embeds declared roots, so the case is active.

## Step 6: routing, connector and third-party providers

**Gate:** Compile original routing/connector namespaces; connect their protocol to
native HTTP using Ring maps and native streams; serve third-party Java APIs (slf4j,
OpenTelemetry, transit) through native providers

**Tracking:** register adapter and integration tasks; ADR-0019 (Accepted),
ADR-0020 (Proposed); routing: #394 → #415 → #416 → #419 → #417; stream views:
#413 → #422.

**Status:** in progress.

- #394 (`interleave`, `merge-with`, `some-fn`, ...), #415 (infinite `repeat`), #416
  (`extend-protocol` to `APersistent*` and protocol interfaces), #419
  (`String.startsWith`/`endsWith`) and #417 (class-hierarchy multimethod dispatch,
  concrete `type` of maps and sets) implemented and tested, so all 10 routing
  namespaces build and the audit reaches 30 of 44 sources.
- #413 and #422 add the `java.io` stream views and `java.nio` buffers, so
  `io.pedestal.service.impl` builds and the audit reaches 31 of 44 sources.
- Connector, transit and cookies each need an explicit native contract (ADR-0019
  item 6); OpenTelemetry waits on ADR-0020.

### Ring sources (#428)

- By decision on 2026-12-06, step 6 compiles its third-party dependencies
  natively instead of executing them through the ADR-0020 JVM bridge. Ring is pure
  Clojure over JDK classes, so the 21 reachable namespaces of `ring/ring-core`
  1.15.4 and `ring/ring-codec` 1.3.0 are pinned byte-exact with their MIT license
  texts and provenance notes. They are not edited or replaced.
- Measured: 36 of 65 pinned sources build: 31 of the 44 Pedestal and
  `clj-commons.*` sources and 5 Ring sources. Ring first gaps are the `ring.util.codec`
  macro `fix-string-replace-bug`, which calls a function of its own namespace
  during expansion (9, including `io.pedestal.http.ring-middlewares`),
  `PipedInputStream` (3), `SimpleDateFormat` (2), `Thread.`, `deftype` and
  `Long/valueOf` (1 each).
- `cognitect.transit` (over transit-java) and `org.apache.commons.fileupload2` are
  Java libraries; each needs its own native contract under ADR-0019 item 6.
- #429: the build-time interpreter evaluates `clojure.string` and regexes, so
  `ring.util.codec`'s `fix-string-replace-bug` expands. The 9 sources behind it now
  stop at `String.replace` of two strings (#434); 36 of 65 still build.
- #434: `String` `replace`, `replaceAll`, `toLowerCase`, `toUpperCase`,
  `equalsIgnoreCase` and `Long/valueOf` are registered. The `ring.util.codec` chain
  (9 sources) now stops at `Charset`, `String.getBytes` with a charset,
  `byte-array`, `String.` over bytes and `Base64`; `ring.util.request` stops at
  `java.io.File` (#431). 36 of 65 still build.
- #432: `future` runs its body on the calling thread (ADR-0023 runtime), and
  `PipedInputStream`/`PipedOutputStream` and `String.getBytes` are registered, so
  `ring.util.io/piped-input-stream` reads the whole body its writer produced. The 3
  sources behind `PipedInputStream` (`ring.util.io`, `ring.util.response`,
  `ring.middleware.file-info`) now stop at `java.io.Closeable` (#431); 36 of 65
  still build.
- #431: `java.io.File` and `instance? java.io.Closeable` are supported, so
  `ring.util.request` builds (37 of 65). `ring.util.io`, `ring.util.response`
  and `ring.middleware.file-info` now stop at `java.util.Date` (#430).
  `clojure.java.io` File values are #455.
- #430 was closed without a native emulation. Under the ADR-0024 amendment,
  `java.util.Date` and `SimpleDateFormat` are `jvm-interop` classes reached
  through generic member lowering, which spike #437 must demonstrate first.
- #461: native `java.lang.Byte` values and `format` `%x`/`%X`/`%o` with widths and
  flags, so `ring.util.codec/percent-encode`'s `(format "%%%02X" b)` over byte-array
  elements renders `C3` for the byte -61 as on the JVM. The codec chain continues with
  byte arrays, `Charset` and Base64 (#452), `StringTokenizer`/`MapEntry.` (#453) and
  `reify IReduceInit` with `extend-protocol` on `java.util.Map`/`Object` (#462).
- #452/#453: byte arrays (`byte-array`, `aget`, `aset`, `alength`, `seq` of signed
  Bytes), `Charset/forName` for UTF-8, `String.` over bytes, `Integer/valueOf` with a
  radix, `.byteValue`, `java.util.Base64`, `StringTokenizer`, `MapEntry.`,
  `String.contains` and `String.indexOf` of a code point are supported. Every host
  gap of `ring.util.codec` is closed, so the 8 sources behind it now stop at `letfn`
  (`form-encode*` on `Map`), followed by `reify` and `extend-protocol` on `Object`
  (#462). 37 of 65 still build.
- #465: `letfn` expands to `let*` with `atom` cells, as a self-referring named `fn`
  does, so local functions call each other. The 8 sources behind `ring.util.codec`
  now stop at `extend-protocol` on `Object`, followed by `reify` (#462); 37 of 65
  still build. A local named like a core function does not shadow it in call
  position (#467).
- #462: `reify` of `clojure.lang.IReduceInit` builds a host object that
  `reduce` with an initial value consumes, and `extend-protocol`/`extend-type` on
  `java.util.Map` and `Object` register Map and catch-all implementations; protocol
  lookup falls back from a record to the Map implementation and from any non-nil
  value to `Object`, as on the JVM. The original `ring.util.codec` builds and the
  differential case `d.pedestal.ring_codec` matches the JVM (38 of 65). Its
  dependents now stop at `Class/forName` in `ring.middleware.cookies` (3),
  `java.util.Date` (2), `coll?` (1) and `slurp` with `:encoding` (1).

## Steps 7 and 8: HTTP hardening and concurrency

- **Step 7:** Pass real HTTP 200/404/405/500, timeout/disconnect, restart, shutdown
  and resource-leak contracts. Tracking: #66 is delivered; register remaining
  hardening tasks. Status: Planned.
- **Step 8:** Add bounded concurrent HTTP without losing GC, cancellation or
  backpressure guarantees; includes `core.async`. Tracking: #58–#65; refine tasks
  above 8 SP. The [structured task specification](ASYNC_RUNTIME_SPEC.md)
  defines the planned lifecycle and gates. Status: Planned.

## Related evidence

- Shared agent guidance and local book references are integrated; see [AGENTS.md](../AGENTS.md).

- Fresh Native × JVM publication: `make benchmark-page-refresh`, compiler `73f6dd4`, 2026-11-28,
  ten complete rounds, 980 matching comparisons, updated CSVs/Pages data and 18 SVGs.
  [Provenance](../benchmarks/results/native-jvm-metadata.json) records the measured inputs.

References: [connector spec](PEDESTAL_NATIVE_CONNECTOR_SPEC.md),
[upstream inventory](PEDESTAL_UPSTREAM_INVENTORY.md),
[ADR-0013](adr/0013-compiled-clojure-pedestal-native-connector.md),
[TDD](../.claude/skills/compiler-tdd/references/TDD_WORKFLOW.md).
