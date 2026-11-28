# Pedestal upstream → native HTTP

Target: compile selected original Pedestal **0.8.2-beta-10** namespaces and run
them through a native connector, without a JVM in the application executable.
Tracking: [epic #8](https://github.com/EwertonDCSilv/clojure-compiler/issues/8).

## Starting point before #196 — 2026-11-28

- Native `cljn.pedestal.*` already serves HTTP; it does not compile upstream Pedestal.
- Native verification: 385 active passed, 44 expected failures, 99 pending.
- `GET /greet`, 404, and SIGTERM shutdown pass normally and under GC stress.
- Upstream `service.protocols` reads successfully but fails on `extend-protocol`.
- Other first blockers: syntax-quote (`connector`), regex (`interceptor`/`route`),
  and apostrophes inside symbols (`interceptor.chain`).

## Delivery sequence

| Step | Delivery and exit gate | Tracking | Status |
| --- | --- | --- | --- |
| 1 | Compile unchanged `io.pedestal.service.protocols`; execute its nil extension offline, normally and under GC stress | [#196](https://github.com/EwertonDCSilv/clojure-compiler/issues/196), 8 SP | Merged in [PR #197](https://github.com/EwertonDCSilv/clojure-compiler/pull/197) |
| 2 | Pin the selected upstream dependency graph, hashes and first-blocker report; accept a superseding ADR before changing P2/P3 compatibility contracts | [#198](https://github.com/EwertonDCSilv/clojure-compiler/issues/198), 8 SP | Corpus/audit implemented; ADR-0019 proposed for review |
| 3 | Read required syntax with source spans and JVM differential evidence | #74 → #70 → #10/#11; #13 | #74/#70/#10/#11/#13 implemented/tested; all six selected entries read |
| 4 | Compile user macros, destructuring and the core functions exercised by the corpus | Register one task per capability | Next: refine/register quote/core and local user-macro slices |
| 5 | Execute original interceptor namespaces with explicit native dependency contracts and differential chain tests | #42/#44/#45/#64; register implementation slices | Planned |
| 6 | Compile original routing/connector namespaces; connect their protocol to native HTTP using Ring maps and native streams | Register adapter and integration tasks | Planned |
| 7 | Pass real HTTP 200/404/405/500, timeout/disconnect, restart, shutdown and resource-leak contracts | #66 is delivered; register remaining hardening tasks | Planned |
| 8 | Add bounded concurrent HTTP without losing GC, cancellation or backpressure guarantees | #58–#65; refine tasks above 8 SP | Planned |

Current slice: #13 on `f7bcf0e`, 2026-11-28; 413 active cases pass. The starting
point above intentionally records the state before the first slice.

## Corpus and audit delivery (#198)

41 reference artifacts and 90 declared-source namespaces are locked; six original
entries are pinned. The bounded native audit builds the protocol source and records
five standalone dependency gaps. Issues #74/#10/#11/#13 allow all six entry
sources to read. Only the protocol source builds; regex patterns remain opaque data.
[Inventory](specs/PEDESTAL_UPSTREAM_INVENTORY.md) and
[corpus reproduction](tests/upstream/pedestal/0.8.2-beta-10/README.md) carry the evidence.
[ADR-0019](specs/adr/0019-upstream-pedestal-source-and-native-provider.md) remains
**Proposed**: accept its direction before changing P2/P3 contracts. Next language
work remains separately tracked under step 3.

## Reader macro boundaries (#74)

- Four failing-first regressions now pass, including a 64-row macro/state matrix,
  signed numeric starts, UTF-8 spans and EOF diagnostics.
- Four active conformance cases cover normal, boundary, error and native execution;
  the three eligible reader/build-run cases match Clojure/JVM 1.12.5.
- The full inventory is 534 cases: 393 active, 44 expected failures, 97 pending.
- Followed by #70 explicit reader context, before #10 auto-keywords and #11 syntax quote.

## Explicit reader context (#70)

- Immutable namespace/alias/Var/class snapshots, structural/resolved modes and
  deterministic resolution are available through the reader's public Rust API.
- Five integration tests cover three fixtures, strict errors/spans, resolution
  precedence and concurrent snapshot isolation; the manual JVM resolver oracle passes.
- Parser consumers remain **Planned** under #10/#11/#20/#24. The A–E inventory,
  frozen reader metrics and upstream first blockers are unchanged by the API alone.
- [Contract and commands](specs/READER_CONTEXT_SPEC.md). The next consumer is #10 auto-keywords,
  followed by #11 syntax quote; each task must pass its guard before implementation.

## Auto-resolved keywords (#10)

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

## Syntax quote (#11)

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
  under step 4. [Contract and commands](specs/SYNTAX_QUOTE_SPEC.md).
- Followed by #13 regex literals (delivered below).

## Regex literals (#13)

- Regex literals preserve raw escapes and exact source spans in a distinct opaque
  form. Bootstrap data preserves literal identity; native analysis rejects execution.
  Pattern compilation, validation and matching remain planned for the engine task.
- Four reader tests, two bootstrap tests and one CLI test failed first with E0012.
  The manual JVM oracle verifies 17 valid patterns, four malformed literals, three
  deferred-validation differences, line endings and identity/printing behavior.
- Full conformance: 413 active pass, 41 expected failures, 92 pending (546 total).
  Reader evidence: 63/129 native (48.84%), 38/129 strict JVM (29.46%).
- All six original entries read. Five standalone builds reach missing source
  namespaces; only the protocol source builds. [Contract](specs/REGEX_READER_SPEC.md).
- Next: step 4. Refine/register independently estimated tasks for native quoted data,
  required core functions and local user-macro expansion, coordinated with offline
  source-dependency loading. Reading the entry files does not close the language epic.

## Tasks to register before their implementation

- Deterministic offline source-dependency loading (corpus/audit tracked in #198).
- Protocol identity across namespaces and any required inline record methods.
- User macros: local expansion, then expansion across namespaces.
- Sequential destructuring, then map destructuring.
- Required core/string/regex/queue operations, split by function family.
- Native contracts for platform operations used by the pinned dependency graph.
- Executable `core.async` subset; #64 currently plans compatibility rather than
  implementing every required API. Upstream imports `go`, `<!`, and `take!` even
  when the first application's requests are synchronous.
- Native implementation of the upstream connector protocol and Ring/stream adapters.
- An upstream-plus-native application fixture and focused provider hardening cases.

## Execution rules

- Implement one registered task of at most 8 SP per feature branch and draft PR.
- Run the feature guard, Red → Green → Refactor, focused tests and conformance.
- Require docs, pre-commit and pre-push gates; apply sanitizer/GC/performance gates
  at affected boundaries. Record exact results rather than projected support.
- Keep pinned upstream files byte-exact. Do not replace `io.pedestal.*` with local
  lookalikes or silently remove imports to claim upstream compilation.
- Preserve the HTTP-Kit fixture as pending until its actual dependencies work.
  The native-adapter application receives its own acceptance fixture.

## First-slice evidence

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
  See the [versioned report](benchmarks/cormen/results/issue-196/README.md).
- Shared agent guidance and local book references are integrated; see [AGENTS.md](AGENTS.md).

- Fresh Native × JVM publication: `make benchmark-page-refresh`, compiler `73f6dd4`, 2026-11-28,
  ten complete rounds, 980 matching comparisons, updated CSVs/Pages data and 18 SVGs.
  [Provenance](benchmarks/results/native-jvm-metadata.json) records the measured inputs.

References: [connector spec](specs/PEDESTAL_NATIVE_CONNECTOR_SPEC.md),
[upstream inventory](specs/PEDESTAL_UPSTREAM_INVENTORY.md),
[ADR-0013](specs/adr/0013-compiled-clojure-pedestal-native-connector.md),
[TDD](specs/TDD_WORKFLOW.md).
