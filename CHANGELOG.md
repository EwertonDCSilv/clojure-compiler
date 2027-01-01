# Changelog

All notable changes to `clojure-compiler` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html) for published
tags.

## [Unreleased]

### Added
- ADR-0037 (#1387): a compiled `deftype` keeps each field in a slot of its
  instance, which may now have more than four slots, instead of a vector of
  the fields in slot 0, and a mutable field is that slot instead of a
  reference cell. A `reify` copied by `with-meta` follows the same layout.
- `^long` and `^double` hints of `fn`, `defn` and `defn-` methods coerce the
  arguments and the result as Clojure 1.12.5 does, on the direct and
  integral pipelines and in the bootstrap interpreter (#1530): a `^double`
  value is `(double x)`, a `^long` argument is range-checked as
  `RT.longCast` (a character throws ClassCastException, a value out of range
  IllegalArgumentException), and a `^long` result narrows as
  `Number.longValue()`. A `defn` name or attribute-map tag is the result tag
  of arities without their own. A method with a primitive hint and more than
  four parameters or a rest parameter is E0118. The interpreter gains
  `unchecked-long`, and its `long` and `double` throw the JVM's exceptions.
- `benchmarks/cormen/compare-ir.sh --opt-level none|speed|speed-and-size`
  runs both sides at the same Cranelift level and names it in the metadata
  and the report labels (#495); `none` stays the default primary gate.
  Before measuring, `analyze-ir-ab --check-metadata` compares each
  compiler's effective `--print-build-config` with the request and refuses
  the run when the opt level, IR mode or experiment differs from it, or
  when the sides differ in IR pipeline, Cranelift level, JVM bridge or JDK
  emulation. Unit tests also pin the refusal of a case missing a side, a
  case with fewer pairs and a run without all 30 cases or seven pairs.
- `memory_retention.rs` checks the peak resident set of the three #1472
  programs that the earlier contracts did not cover (#1472): `reduce` over
  `(filter odd? (range n))` in a function and in top-level code, and
  closures called from a lazy `map` over that `filter`. Each runs with
  5 M items on the direct and the integral pipeline, and with 1 M items
  under `CLJN_GC_STRESS=1`, within 32 MiB. v0.0.5 peaked at 505 MB, 505 MB
  and 579 MB on them; with #1509–#1514 they peak at about 5 MB.
- `clojure-native build --print-build-config` prints the effective build
  configuration, as `key=value` lines: the IR pipeline, the IR mode, the
  experiment, the Cranelift level, the JVM bridge, the JDK emulation and the
  arguments. It builds nothing (#1474). The benchmark runners record it for
  each measured compiler. `cracking/run.sh --csv` (and so Cormen and
  Exercism), `cormen/compare-ir.sh`, `lisp/compare.sh` and
  `rewrite-clj/run.sh` write it with the compiler SHA-256 and the repository
  state, `dirty` included, to `<raw>.metadata.txt`, and the reports summarize
  it per side. A wrapper that injects `--ir-pipeline integral` therefore shows
  up in the report, which before named only the revision.
- ADR-0035 (#1169) proposes a non-moving young generation for the slab heap:
  sticky mark bits, a 512-byte card-marking write barrier (`GC_WRITE`), promotion
  at the first minor collection, and a mandatory `CLJN_GC_VERIFY` mode that checks
  every minor collection against a full mark. Its prototype measured that 81% to 96%
  of the marking in the GC-bound cases goes to objects that survived the previous
  collection. Accepting it changes no collector behavior; #1173 and #1174 implement it.
- `CLJN_GC_VERIFY=1` (#1173) checks the generational write barrier of ADR-0035: at
  every minor collection it marks the heap again from scratch and stops with
  `erro: CLJN_GC_VERIFY: barreira de escrita ausente` when the full mark reaches an
  object the minor marking missed, naming its type and the type of an object that
  holds it. The C harnesses run under `CLJN_GC_STRESS=1 CLJN_GC_VERIFY=1` too.
- `scripts/perf-compare-table.py` and `scripts/perf-compare-charts.py` (#1174) compare
  three compilers case by case from recorded benchmark data: master (a recorded A/B),
  a base candidate and a candidate. The table gives one Markdown row per case of the
  five suites, with instructions, CPU and maximum RSS of each side, the candidate's
  change against the other two, its output against the base and its gate D72 verdict.
  The charts draw one PNG per suite with both changes per case (matplotlib). Nothing
  is aggregated. `make perf-compare` (or `perf-compare-table`, `perf-compare-charts`)
  runs them with `PERF_MASTER_DIR`, `PERF_BASE_DIR`, `PERF_CANDIDATE_DIR`, the
  `PERF_CONFIG_*` texts and `PERF_COMPARE_OUT` (default `target/perf-compare`);
  `PERF_COMPARE_PYTHON` names an interpreter with matplotlib.
  `make test-perf-compare` runs their unit contracts.
- `make gc-write-inventory` and `make gc-write-inventory-check` (#1173) scan the C
  runtime for stores of a Value into a heap object. The check fails on a store that
  does not go through `GC_WRITE`, `GC_INIT` or `GC_DIRTY`, and keeps
  `config/gc-write-inventory.tsv` current: 32 barrier stores, 130 stores that need
  none and 5 dirtied aliases or nodes. `make test` runs the check and its unit contracts.
- `clojure-native build --ir-pipeline integral` (#508), a diagnostic flag that the
  help does not list, compiles the whole program, compiled core included, through
  the IR lowering and the IR backend, with no pass. No default and no public mode
  changes: `--ir-opt none` and `safe` keep the direct emitter.
  - A lowering failure fails the build with `E0120` (`modo IR integral: …`) and
    writes no object. There is no fallback to the direct emitter.
  - The flag rejects `--ir-opt safe`, `--ir-experiment`, and `--ir-dump`, which it
    would otherwise ignore.
  - The conformance runner forwards `--ir-pipeline` to every native build.
  - Conformance gives the same result in `none`, `integral`, and `safe`: 1642 of
    1642 active cases pass, 28 xfail fail as declared, and there is no unexpected
    pass. A CLI test checks that the integral executable carries the IR backend's
    `__cljn_ir_main` and prints what the direct one prints, also under GC stress.
- The IR backend compiles whole programs (#1446). `--ir-pipeline integral` selects
  the backend (#508).
  - `compile_ir_program` adds the process entry `main`, which does what the direct
    path's does.
  - The backend compiles variadic methods, private entries, and protocol and
    multimethod dispatch stubs.
  - A `.clj` program with closures, several arities, variadic functions, protocols,
    a record, a multimethod, and a global compiles without the AST emitter. It
    prints the same output as the direct path, also under GC stress. Arity,
    protocol, and multimethod errors also match the direct path's.
- The IR backend compiles runtime calls, heap constants, and `def` globals (#1445).
  No build uses the backend yet.
  - A `RuntimeCall` calls its `runtime/abi.tsv` import, with unboxed counts and flag
    words as machine words. The backend rejects a symbol, argument count, or effect
    set that the ABI does not declare, before emitting anything.
  - A heap constant uses the direct path's literal code and constant cache, and a
    global uses its `cljn_global_get` and `cljn_global_set`.
  - Every primitive of the catalog now compiles in the backend. A C harness, also
    under GC stress, runs constant and computed collection literals, lookups,
    `str`, and globals, and the bounds and type errors match the runtime
    function's.
- The IR backend compiles calls and closures (#1444). No build uses the backend yet.
  - `Call`, `CallValue`, `Apply`, `FunctionRef`, `MakeClosure`, and `Capture` emit
    the direct path's runtime calls, with every call argument on the shadow stack.
  - A C harness, also under GC stress, checks direct and recursive calls, function
    values, a keyword called on a map, `apply`, and closures over fixnum and heap
    captures, and that arity and non-callable errors are the runtime's.
  - Runtime calls, heap constants, and globals (#1445) and private entries,
    variadic methods, and dispatch stubs (#1446) remain outside the backend.
- The IR backend roots heap values live across safepoints (#507). No build uses
  the backend yet.
  - It plans roots with `plan_roots`, and the strict verifier must prove the plan.
  - It enters one shadow-stack frame in the entry, stores each value in its slot
    after its definition, and leaves the frame at every return.
  - It no longer limits a function to values its caller already roots. A C harness
    under GC stress checks a heap value live across an allocation it is not an
    operand of, and a loop-carried accumulator.
  - Constructs still outside the backend now name the slices of #506: #1444, #1445,
    and #1446.
- The optimization IR gains the pure `TypeTest` instruction (#1441). `map?`, the
  persistent-vector test, and the host-object test lower to it, so every analyzer
  construct now lowers. No build uses the lowering or the backend yet.
  - The verifier requires a tagged operand and an immediate boolean result.
  - The IR backend emits the direct path's inline test, which now shares its code
    with the backend. A C harness checks every map type, a vector, a host object,
    nil, and a fixnum against `cljn_mapp` and `cljn_vectorp`.
- `clojure-codegen` compiles a verified IR module to an object for the scalar subset
  (#505), without the AST emitter. No build uses the backend yet.
  - It covers blocks and their parameters, constants, checked fixnum arithmetic and
    comparison, `=`, `not`, branches, `return`, `throw`, and the arity dispatch of the
    generic entry.
  - Each checked operation keeps the direct path's runtime slow path, such as
    `cljn_add` on an overflow; the IR does not model that edge.
  - Any other construct is a diagnostic naming the issue that owns it, and nothing is
    emitted. Without root frames (#507), only values the caller already roots may stay
    live across a slow path.
- `clojure-ir-lower` lowers `def` globals, records, method registrations, and protocol
  and multimethod stubs (#504). No build uses the lowering yet, and every analyzer
  construct except the three inline tag tests (#1441) now lowers.
  - Globals initialize in source order. Every read is a state read, never a constant.
  - A record builds its field map and then `cljn_make_record`, as the direct path does.
  - Registrations declare every effect, so they keep their order around the calls
    whose dispatch they change.
  - A stub is a single entry block that forwards to the runtime dispatcher.
- `clojure-ir-lower` lowers `try`, `catch`, and `finally` (#503). No build uses the
  lowering yet.
  - As on the direct path, the analyzer's three thunks become closures, a missing
    clause is nil, and the operation is the runtime call `cljn_try` with every effect.
  - The runtime keeps owning the handler, the frame base, and the thrown value. The
    caller roots the closures and every heap value live across the call.
- `runtime/abi.tsv` gains a sixth column with each function's throw, I/O, and state
  effects (#502). Generated code is unchanged.
  - `make runtime-abi-gc` derives it from the runtime's call graph, together with the
    `gc` column, and `make runtime-abi` fails when it is stale.
  - The optimization IR requires every runtime call to declare at least these effects.
    The columns are lower bounds: a function's mutation of a heap object it receives
    is declared by the primitive catalog.
  - 18 catalog rows now declare the effects that the graph derives for their symbols,
    such as every effect for `cons`, `compare`, and `vector`, and I/O for `rand`.
- `clojure-ir-lower` lowers primitive calls and computed collection literals through
  the primitive catalog (#1435). No build uses the lowering yet.
  - Each operation becomes runtime calls of its row's symbols, in the direct path's
    order, without inline fast paths: variadic arithmetic folds from the left, and
    printing evaluates every argument first.
  - Vector, set, and map literals with a computed item build their collection with
    the direct path's uniqueness flags.
  - The three inline tag tests without a runtime symbol remain owned by #505.
  - The catalog rows of `print`, `println`, and `prn` now list the symbols the
    direct path calls.
- `clojure-ir-lower` lowers calls, function values, closures, and captures (#501).
  No build uses the lowering yet.
  - Lowered: direct calls through the generic entry (including a function calling
    itself), calls of function values, `apply`, references to functions, closures,
    and capture reads.
  - The callee is evaluated first, then the arguments from left to right.
  - Arity and callability stay checked at run time, and the called function builds
    any rest sequence.
  - A capture outside a closure, or a call naming no function of the program, is a
    lowering error.
- `clojure-ir-lower` catalogs all 242 concrete primitive operations (#500).
  - Each operation has one descriptor: accepted arity, result fact, minimum effects,
    error class, and the direct backend's path (runtime call, call chosen by arity,
    inline fast path that keeps its slow-path symbols, call sequence, or control).
  - An operation without a descriptor does not compile. Codegen tests check every
    descriptor against `runtime/abi.tsv`, the direct path's result facts, and the
    symbols each operation actually imports.
  - Calls of primitives and collection literals with computed items now name #1435
    as the issue that owns their lowering, and `MakeRecord` names #504.
- New crate `clojure-ir-lower` lowers whole analyzer programs into the optimization
  IR (#499). No build uses it yet.
  - Lowered: literals (fixnums, booleans and nil as immediates; other literals,
    including constant collections, through the module constant pool), locals,
    `do`, `let`, `if`, `loop`, `recur`, `throw`, method parameters with arity
    dispatch, and `main`.
  - Any other construct is an error that names the issue owning its lowering. No
    partial module is returned.
- The optimization IR proves its GC root plan (#498).
  - Root planning stores each rooted value in its slot right after its
    definition: after the instruction, at the start of the block for a block
    parameter, and after the landing's state restore for a thrown value.
  - The strict verifier rejects a value live across a safepoint whose slot may
    not hold it on some path, unwind edges included. It also rejects a store into
    another value's slot.
  - The result of a call no longer needs a root for the call itself.
  - A deterministic generator checks 300 random functions with branches and
    loops that carry heap values.
- The optimization IR models exceptions with explicit CFG edges (#497).
  - An `Invoke` terminator wraps a call that can throw and has a normal edge and
    an unwind edge.
  - Try regions save the runtime handler state on entry (`SaveState`). Their
    landing block restores it (`RestoreState`), so a nested `finally` rethrows to
    the outer landing.
  - The verifier rejects a throwing instruction or a `Throw` inside a region, an
    edge into the middle of a region, and a value that is live across an invoke
    safepoint without a root.
  - Removing a dead try also removes its region.
  - Codegen injects a runtime-effect table built from `runtime/abi.tsv` into the
    IR. An allocating runtime call that is declared pure is rejected.
- The optimization IR models whole programs (#496). A `Module` now holds the
  heap-constant pool, the number of globals, and the program entry.
  - A Clojure function is one IR function. Its entry ends in `ArityDispatch` over
    one block per method, or in `ForwardDispatch` for a protocol or multimethod
    stub.
  - New instructions: `Call`, `CallValue`, `Apply`, `MakeClosure`, `Capture`,
    `FunctionRef`, `GlobalRead`, `GlobalDefine`, and `LoadConstant`.
  - A private ADR-0015 entry is a separate function, reachable only by a direct
    call.
  - `verify_module` checks every function, constant, and global reference, the
    JVM arity rules, and that no unboxed value crosses a tagged boundary.
  - No AST lowering uses the new model yet, so the generated code is unchanged.
- ADR-0034 (#491, **Proposed**) plans the migration to the optimization IR:
  complete the whole-function IR behind `--ir-opt safe`, admit each pass by a
  fixed rule, and change the default only after a versioned gate and maintainer
  approval. It fixes compile budgets against `--ir-opt none` (compiler
  instructions ≤ 1.10× in total and ≤ 1.15× per program, RSS ≤ 1.10×, executable
  size ≤ 1.00×) and an HTTP no-regression rule. The direct path is frozen once the
  integral IR mode lands, and removed after one release with no open IR-only
  critical defect. After that, `--ir-opt none` selects the IR without optional
  passes. No default changes now.
- `clojure-native build --ir-opt safe --ir-dump ARQUIVO` writes the optimization IR
  of each scalar island folded from a primitive call (#494). Each record shows the
  source function, the input IR and the IR after each safe pass, root planning
  included. An unchanged pass shows as a header only. `--ir-dump-fn NOME` keeps one
  function, as `ns/name` or by linkage symbol. The dump is deterministic and the
  executable is byte-identical with and without it. Without `--ir-opt safe` the
  build stops with `--ir-dump requer --ir-opt safe`. `clojure_ir` gains
  `run_safe_pipeline_observed`, and `clojure_codegen` gains
  `compile_program_with_ir_dump` and `CompiledObject::ir_dump`.
- `make lisp-bench` measures 20 classic Lisp programs (#1158) against SBCL 2.2.9,
  generic and typed, and C `-O2`: the 2026-12-23 baseline, six Gabriel benchmarks
  and four Benchmarks Game programs. Every version must print the same text. The
  run counts user-space instructions, CPU time and maximum RSS on one fixed CPU, and
  writes the per-program Native/SBCL ratios and their geometric means to
  `benchmarks/lisp/results/report.md`. SBCL runs in a Docker image pinned by digest
  and package version; `make test-lisp-bench` tests the report offline.
- `make lisp-bench-ab` compares a control and a candidate build on the lisp-bench
  programs (#1159), in alternated pairs on one CPU. It fails when the outputs
  differ, when any case regresses in user-space instructions beyond its noise, or
  when the candidate misses the milestone named by `--milestone`. Milestone
  targets come from `benchmarks/lisp/milestones.tsv`, in instructions against
  SBCL generic. Time is reported without failing the run. `--cormen-report`
  appends the Cormen IR A/B to the same report. Comparing a build with itself
  under the same options requires `--aa`.
- `make lisp-structure` checks a structural baseline of the lisp-bench programs
  (#492), in `benchmarks/lisp/structure/baseline.tsv`. The baseline holds x86-64
  sentinels per program function, with lambdas and compiled core summed, plus the
  portable `--ir-stats` counters and the linked runtime modules. The check fails
  when a row grows beyond its limit in `structure/metrics.tsv`, when a function
  symbol disappears, or when the toolchain, target or build options differ. It
  never rewrites the baseline; `make lisp-structure-baseline` regenerates it
  explicitly.
- `make rewrite-clj-bench` runs 24 extreme rewrite-clj cases (#1389), as
  versioned in `benchmarks/rewrite-clj/`. The suite includes the rewrite-clj
  sources pinned at upstream `d6346fb`, the vendored `clojure.zip` and
  tools.reader, and the JVM reference output of every case. Each run first checks
  `manifest.json`, which pins every input, the reference outputs and the four JVM
  jars. It then requires every case to match its reference byte for byte, and
  measures wall time, instructions, CPU time and maximum RSS per process; `--jvm`
  and `--bb` add those engines. `make rewrite-clj-bench-ab` is the A/B of two
  native builds through the lisp-bench gate. That gate's `--suite` option names
  the suite in the report title, and the report omits the SBCL and baseline
  milestone lines when the suite has no such data. The file-hygiene check keeps the
  original whitespace of the suite's pinned sources and reference outputs.
- `scripts/asm-patterns.py` counts stores to the `gc_sp` global
  (`gc_sp_stores`) and to the shadow stack (`gc_stack_stores`). It also counts
  register calls whose target symbol is known (`icall_known`), and calls to
  `cljn_check_arity` made through a register.
- `runtime/abi.tsv` has a fifth column with the GC effect of each runtime function
  (#1263): `alloc` when the function can reach `obj_alloc` or `gc_collect`, or makes
  an indirect call, and `noalloc` otherwise (94 of the 281 functions). `make
  runtime-abi-gc` derives the column from the runtime's call graph, and `make
  runtime-abi` and `make runtime-inventory-check` fail when it is stale. Codegen
  asserts that the calls it emits while values are unrooted (`cljn_set_push`,
  `cljn_map_set`, `cljn_intp`) are `noalloc`. Generated code does not change.
- The build-time interpreter has sorted maps and sets (#1392): `sorted-map`,
  `sorted-set`, `sorted?`, and the compiled core's `sorted-map-by` and
  `sorted-set-by`, ordered by `compare` or by a comparator read as
  `clojure.lang.AFunction.compare` reads it. They print, hash, compare and
  iterate in key order; `assoc`, `dissoc`, `conj`, `disj`, `get`,
  `contains?`, `empty`, `rseq` and `.comparator` keep the order and the
  metadata, `class` names `PersistentTreeMap` and `PersistentTreeSet`, and
  `instance?` accepts `clojure.lang.Sorted`. Keys the comparator finds equal
  are one key, and a key without a value throws the JVM's
  `IllegalArgumentException`. `disj` keeps a set's metadata, and any
  function is a `java.util.Comparator`. An update copies the collection in
  linear time, where the JVM copies O(log n) tree nodes.
  The parity baseline records 600 agreeing cases (580 before): 20 cases that
  stopped at `sorted-map` or `sorted-set` agree on the three engines, and the
  other 8 stop at a later cause, now filed under #1253, #1394 or #1397.

### Changed

- The project site marks release 0.0.6-alpha.1. Its release badge compares
  versions as SemVer, so a pre-release tag such as `v0.0.6-alpha.1` is valid
  and orders before its release.
  The libraries page names the compendium run of compiler `68ba56e`: the
  same 15 libraries print output identical to Clojure 1.12.5 on the JVM, the
  other 35 projects stop at the same first diagnostic, and the native binaries
  of 7 of the 15 are smaller (rewrite-clj from 5.9 to 5.0 MiB).

- Split collection metadata and sequence operations into focused core runtime
  fragments without changing their ABI or function bodies (#1431).

- A finite `range` is a lazy seq realized 32 items at a time, as the JVM's
  chunked ranges, instead of a list built eagerly (#1509). A walk over a
  range of millions of items in the function that creates it keeps a
  constant peak resident set (320 MB before for 5 million items), and the
  items, their types and the printed form are the JVM's; `list?` of a
  non-empty range is now false, as on the JVM.
- Three changes cut the generated code of `--ir-pipeline integral` (#1463, #1464,
  #1465):
  - A checked fixnum comparison that only its block's branch uses, also through
    a one-argument `not`, which the IR now lowers to its `Unary` `not`, is fused
    into the branch (#1463). The fast path is one compare and a branch, and the
    runtime comparison stays the slow path, without materializing a boolean.
  - An argument of a direct call to a tagged function, of `CallValue` or `Apply`,
    or an item of `VectorOf`, is on the shadow stack while the call runs, so it
    no longer needs a root slot there (#1464). `Function` records these callees in
    `argv_callees`, which `verify_module` checks.
  - Root slots are colored by interference: values never live at the same point
    share a slot, and the verifier rejects two values of one slot live at the same
    safepoint (#1465). A slow-path store or clear that a later hot safepoint of the
    block repeats becomes one full store or clear, where a safepoint is hot unless
    it is a checked operation whose operands are not known to be boxed numbers.
  - On the lisp-bench, instructions against the direct path go from a 1.012× to a
    0.960× geometric mean: `tak` 1.21× to 0.90×, `fib` 1.10× to 0.96×, `float`
    1.11× to 1.01×, and no program does worse than before. `binary-trees` peaks at
    169 MB, as before.
- The IR builds a computed vector of up to 32 items, literal or `vector`, as one
  `VectorOf` instruction, whose final lowering calls `cljn_vec_of` over the items
  spilled to the shadow stack, as the direct path does (#1458). It used to build
  every vector through a transient.
  - The lisp-bench `binary-trees` program runs 18.3 G instructions under
    `--ir-pipeline integral`, down from 29.7 G (direct path: 18.2 G), in 1.77 s
    instead of 4.63 s.
- The IR lowers the primitives `unchecked-inc`, `quot`, `mod`, `max`, `min`,
  `count`, two-argument `nth`, and `zero?` as a new `InlineCall` instruction
  (#1456). A power-of-two literal divisor keeps the direct path's shift or mask.
  - The IR backend emits the direct path's fast path through the same helpers,
    with the runtime call as the slow path, and stores live heap values only there.
  - The lisp-bench `vec` program runs 1.74 G instructions under
    `--ir-pipeline integral`, down from 2.07 G (direct path: 1.72 G).
- The IR lowers direct calls to the compiled-core arities that have an inline fast
  path on the direct path as a new `CoreFast` instruction (#1455). These are the
  bit operations and shifts, `pos?`, `neg?`, `==`, `zero?`, `even?`, `odd?`,
  `integer?`, `reduced?`, `some?`, `true?`, `false?`, and `.charAt`.
  - The IR backend emits the same fast path through the direct path's helpers,
    and stores live heap values only on the slow path.
  - The lisp-bench `loop` program runs 9.6 G instructions under
    `--ir-pipeline integral`, down from 55.8 G.
- The IR lowering turns the checked fixnum arithmetic and comparison of `+`, `-`,
  `*`, `inc`, `dec`, `<`, `<=`, `>`, `>=`, and `=` into checked `Unary`/`Binary`
  instructions (#1452), instead of runtime calls. The integral pipeline therefore
  takes the inline fixnum fast path of the direct one, and stores live heap values
  only on the slow path.
- The IR root plan stores heap values as late as it can (#510). A path without a
  safepoint stores nothing.
  - An argument that the generic entry loads from `argv` gets no slot, because the
    caller roots `argv` for the whole call. The rest list of a variadic method and
    the values of a private entry keep theirs.
  - A value is stored right before each safepoint that needs it. A value that a
    loop needs but defines outside the loop is still stored once, after its
    definition.
  - At a checked `Unary` or `Binary`, the new `SlowPathRootStore` stores the value
    on the slow path only, which is the operation's only safepoint. The lowering
    does not produce these operations yet, so for now this applies only to
    hand-built IR (D62).
  - The strict verifier proves the new placement, and the integral pipeline
    survives GC stress with heap values in one branch, arguments, captures,
    results, `finally`, and loops.

- Native executables built on x86-64 require a CPU with POPCNT: on one
  without it they exit with status 1 and the diagnostic `erro: este processador
  não tem a extensão POPCNT, que este binário exige (x86-64 com POPCNT,
  ADR-0032)` instead of running (#1381, ADR-0032).
- `Ast::MakeFn`, `Ast::DefGlobal`, `Function` and `FnMethod` carry the span of
  their source form (#1405). A function takes the span of its `fn`, `defn`,
  `defrecord`, `defprotocol`, `defmulti`, `defmethod` or `extend-type` form.
  Each arity of a multi-arity `fn` takes the span of its own `([params] ...)`
  list, and a single-arity `fn` takes the span of the whole form.
  Compiler-synthesized lambdas (primitive values) have none. The IR `Function`
  gains a span (`FunctionBuilder::set_span`), which `print_module` writes in the
  header as `fn name @source:start..end {`. The generated code does not change:
  the 20 lisp-bench executables are byte for byte identical to master's.
- `Ast::Call`, `Ast::CallValue` and `Ast::Apply` carry the span of their
  source form, and the scalar IR lowering copies it to the instruction it emits,
  which used to have no span (#493). Calls that the analyzer lowers from a form
  (including `try`, `with-out-str`, `set!`, regex literals and `get-method`) get
  that form's span. A call inside a macro expansion keeps the span of its own
  form. Compiler-synthesized calls have none. Rewrites keep the span of the node
  they rebuild. The generated code does not change: the 20 lisp-bench
  executables are byte for byte identical to master's.
- The parity baseline no longer files every unresolved interpreter symbol under
  #1197, whose compiled-core tranche is delivered. `parity/causes.tsv` sends the
  73 remaining bootstrap gaps to issues of their own: sorted collections (#1392,
  28 cases), `*file*`, `*in*` and `getenv` (#1393, 15), namespace introspection
  (#1394, 4), `promise`, `agent`, `time`, `print-dup` and `re-matcher` (#1395, 6),
  `read-string`, `format`, `apply` and coercion errors (#1396, 11), and the
  remaining causes (#1397, 9), which is now the default for an unresolved symbol.
  Every case keeps its class and engine results.
- Patterns that match `Ast::Call`, `Ast::CallValue`, `Ast::Apply`,
  `Ast::MakeFn` or `Ast::DefGlobal` now end in `..`, so a new field on those
  variants only touches their constructors. The scalar IR lowering takes the
  primitive-to-operation tables and the result representation out of
  `lower_primitive` (70 to 42 lines), and `Function`, `FnMethod`, `Dispatch` and
  `Program` move from `ast.rs` to `ast/function.rs` (789 to 703 lines), keeping
  their public paths. This prepares the source spans of #493 and #1405 and
  changes no behavior: the 20 lisp-bench executables are byte for byte identical
  to master's.
- `clojure-native build` parses its arguments in `build_args.rs`, which returns
  the message of the first invalid argument instead of printing it, and writes
  its reports through `build_reports::write_requested` (`cmd_build` 255 to 149
  lines). This prepares `--ir-dump` (#494) and changes no behavior: every
  message, exit code and output of a 20-case argument and report matrix is byte
  for byte identical (#1411).

### Fixed
- In the bootstrap interpreter, a closure made in a `deftype` method keeps
  the value a mutable field had when it was made, as on the JVM, and a local
  that rebinds the receiver's name, such as `(catch Exception _ ...)` in a
  method whose receiver is `_`, no longer changes the instance the fields are
  read from (#1387).
- `scripts/gc-write-barrier.py` names a runtime function declared with
  `__attribute__((...))` after `static`, so `config/gc-write-inventory.tsv`
  lists its stores under that function instead of `__attribute__` (#1387).
- `tests/scripts/benchmark_build_config.py` passes inside a Git hook and no
  longer commits to the repository being pushed (#1525). A hook exports
  `GIT_DIR`, which `git -C` does not override, so its scratch repository's
  `git init` and `git commit` went to that repository: under `pre-push`, two
  of its tests failed and every run added empty `base` commits to the
  current branch. The test now runs Git and the build-configuration helper
  without the repository variables that `git rev-parse --local-env-vars`
  names, and a new case runs the contracts with `GIT_DIR` set.
- A conformance matrix that exports `CLJN_GC_STRESS=1` for every case no
  longer times out on the six cases too large for a collection at every
  safepoint (#1479). Before, `lazy-for-large`, `lazy-concat-family-large`,
  `lazy-sequence-functions-million-items`, `variadic-str-linear`,
  `clojure-string/join-linear` and `shell-and-process` timed out. They now
  declare `gc_stress_exempt = true`, which drops the inherited variable, and
  each run is reported as `GC-STRESS EXEMPT <id> [<engine>/<context>]` and as
  `gc_stress_exempted` in `report.json`, schema version 4. Each case has a
  `-stress` sibling with the same code on a smaller input and
  `gc_stress = true`, which runs in 0.3–3.2 s under stress on both pipelines.
- The bootstrap interpreter now agrees with the JVM and with compiled code in
  four cases (#1521):
  - `subvec` truncates fractional indices.
  - A non-empty vector literal whose items are all constants evaluates to
    one object, so `(identical? (f) (f))` holds. These vectors are cached
    apart from the macro expansions, so they never evict one, and `[]` is
    not cached; the `macro-body` build of `lazy-concat-family-large` stays
    within its 60 s limit.
  - `next` and `cons` on a value that is not seqable throw
    `IllegalArgumentException`.
  - Calling a value that is not a function throws `ClassCastException`.

  `subvec-native-copy`, `local-tuple-and-record-reads`,
  `next-inline-cons-steps` and `reduce-reduced-and-callables` are now
  `agree` in the parity baseline.
- `(- x)` now negates a double as the JVM's `Numbers.minus(x)` does (#1506).
  `(- 0.0)` gives `-0.0` and `(- -0.0)` gives `0.0` on both pipelines.
  Both lower one-argument `-` as `(* -1 x)`, where they used to compute
  `(- 0 x)`, which gave `0.0`. A fixnum still overflows at `Long/MIN_VALUE`
  with "long overflow", and a ratio, BigInt or BigDecimal keeps its type and
  scale. The new fixture `unary-minus-negation` checks this.
- On the direct pipeline, `/` now treats a `let` or `loop` local bound to a
  double as a static double, as the JVM's compiler and the integral pipeline
  do (#1508). `(let [d (* x 1.0)] (/ d 0))` gives `##Inf`; it used to throw
  ArithmeticException "Divide by zero". A loop slot counts when its
  initializer and every `recur` of the loop pass a double. A local of
  unknown type, such as `(identity 1.0)`, still throws. The new fixture
  `double-local-division` checks this.

- On the integral pipeline, `(apply f s)` no longer keeps the realized `s`
  alive while `f` runs (#1469). Root planning gave the spread sequence a root
  slot, though `cljn_spread_args` roots what it forces and pushes the items as
  the arguments. `(apply str (repeat n "s"))` with a million items peaked at
  75.6 MB against 49.4 MB on the direct pipeline, and now matches it; the
  rewrite-clj `long-string-1m` and `long-tokens` cases went from 89.1 and
  24.0 MB to 68.0 and 16.5 MB, the direct pipeline's 68.1 and 16.7 MB.
- In the direct pipeline, a function without a frame (no heap local and an
  immediate result) that makes calls restores the shadow-stack pointer when it
  returns (#1513). The caller reloaded the pointer its last callee left, two or
  more slots above its own pushes, so `[true (h)]` with `(defn h [] (reset! a 7)
  42)` printed `[7 42]`, and `future-outcome` read the pushed function as its
  success flag. The integral pipeline already published the pointer (#507).
- The direct pipeline clears the root slots of dead locals (#1511): at a call in
  tail position, after its arguments are on the shadow stack, every local slot;
  at the entry of a `loop` in tail position, the slots of the locals its body
  does not read. A parameter read only by a `loop` initializer and `reduce`'s
  `coll` no longer keep the head of the walked seq alive: 5 million items of
  `(take n (iterate inc 0))` stay under 32 MB (547 MB before at 4 million).
- On the integral pipeline, an argument that is dead before a loop or a tail call
  no longer keeps the head of the walked seq alive through the caller's `argv`
  (#1514). The IR reads arguments from `argv` without copying them, so it released
  `argv` only when no argument crossed a safepoint. It now stores nil in the word
  of each dead argument at a loop entry and before a tail call (`ArgvClear`),
  which the strict verifier proves. A parameter read only by a `loop` initializer
  and `reduce`'s `coll` walk 5 million items of `(take n (iterate inc 0))` under
  32 MB, against 691 MB before. A call that is neither in tail position nor in a
  loop gets no store. Neither does a runtime operation in tail position such as
  `cons`, nor a tail call of the function itself.
- A lazy seq passed to a function and walked by the callee is no longer kept
  alive by the caller's argument slots (#1510). A generic entry now consumes its
  `argv`: once the arguments are bound it stores nil in it, on the direct path
  when the body has a `loop`, a `recur` or a call of a function, and in the IR
  when no argument it reads from `argv` is live at a safepoint and some
  safepoint is more than an arithmetic slow path (`Function::releases_argv`).
  `cljn_multi_call` passes the dispatch function a copy of `argv`. Walking 5 million items of
  `(take n (iterate inc 0))` with `recur` in the callee peaked at 691 MB before
  and now stays under 32 MB.
- Division by zero with a double operand no longer ends the program (#1473),
  and follows the JVM's static types. With an operand that is statically a
  double (a literal or arithmetic over one, and in the integral pipeline also
  a double `let` or `loop` local), `/` gives `##Inf`, `##-Inf` or `##NaN`.
  With two operands of unknown type, such as fn parameters, `apply` or
  `reduce`, a zero divisor throws the catchable ArithmeticException "Divide by
  zero", and a NaN operand gives NaN first. On the direct pipeline a double
  local is not yet static (#1508). The runtime adds `cljn_div_double` and
  drops `cljn_double_div_bits`.
- `dissoc` of a declared field of a record returns a plain map of the other
  entries, keeping the metadata, as on the JVM, instead of throwing
  `ClassCastException` (#1177). `count` of a record with more than eight
  entries counts them all.
- A set literal of distinct constants, such as `'#{a b}`, is one object per
  site, as on the JVM: `identical?` of two evaluations of the same literal is
  true (#1477).
- `subvec` throws `IndexOutOfBoundsException` for bounds outside
  0 <= start <= end <= count, as on the JVM, instead of an `ex-info` with
  `:kind :index-out-of-bounds`. A `double` or bigint bound is
  truncated to a long, as the JVM's int cast does, instead of ending the
  program with "nth: índice deve ser inteiro" (#1478).
- Under `--ir-pipeline integral`, a function without root slots that calls a
  tagged function through `argv` no longer leaves that call's arguments on the
  shadow stack when it returns. The IR backend now stores its cached `gc_sp` at
  every return of such a function, as leaving a frame does. Before, every call
  leaked the pushed arguments, and the slots kept their objects alive: the
  Cormen `04-bellman-ford` at scale 25 peaked at 129 MB instead of 5 MB, and a
  loop of two million calls of `(defn total [v] (reduce + 0 v))` overflowed
  the shadow stack. #1464 had left more functions without slots. The bug itself
  dates from #508.
- The IR root plan no longer keeps dead heap objects reachable through its frame
  slots (#1457). After placing the stores, planning stores nil into each slot whose
  value is dead at the next safepoint, on the slow path only at a checked
  operation, and the strict verifier proves that no safepoint retains a dead value.
  On the lisp-bench under `--ir-pipeline integral`:
  - `binary-trees` peaks at 174 MB, down from 372 MB (169 MB on the direct path);
  - `hmap` runs in 0.23 s, down from 0.42 s (equal to the direct path).
- The IR backend loads the cached `gc_sp` in the entry of every function,
  including functions without planned root slots (#1446). Before, a constant
  load in only one branch read the cached value as 0 on the other path. Its slow
  path then reset the caller's shadow stack, which broke
  `(map (fn [x] (if x :a :a)) …)` in a whole-program build. This adds one load
  to each entry; the golden CLIFs of the three type tests change accordingly.
- `.charAt` of a string out of range throws `StringIndexOutOfBoundsException`
  with the JVM's message, as `nth` does, instead of an `ExceptionInfo` with
  `:index-out-of-bounds` (#1386).
- `scripts/asm-patterns.py` `tag_tests` also counts the fixnum-bit tests
  (`test $0x1`) that generated code uses. Before, it only matched the `$0x7` mask,
  and reported 0 for typical fixnum fast paths.
- In the bootstrap interpreter, native collections (`set`, `hash-set`, map keys,
  `contains?`, `distinct`, `frequencies`, `=` of collections) hash and compare a
  `reify` that defines `hasheq` or `hashCode` by its methods, as compiled code and
  the JVM do (#1367). `(count (set [(point 1 2) (point 1 2)]))` is now 1, not 2. The
  interpreter calls the methods once, when it builds the value. It gives the value
  the hash identity of an earlier live value that its `equals` accepts, so the
  results stay fixed afterwards, as the JVM's hash collections assume of their keys.
  The case `b.records_protocols.reify_hashed_items` now agrees on the three engines.

### Performance
- `(:k m)` and `(get m :k)` with a literal keyword read a declared field of a record,
  or an entry of an array map, inline on both pipelines (#1168). Each site remembers
  the index of the entry it last read and checks it against the receiver's own keys,
  so receivers of several layouts at one site stay correct; an array map without the
  key gives nil, and any other receiver still calls `cljn_get_keyword`. `--ir-stats`
  reports the sites as `inline_keyword_reads`. At the default `--opt-level none`, on
  the integral pipeline, `lisp/record` goes from 2,355,000,236 to 2,095,000,254
  instructions, `lisp/nbody` from 9,084,809,411 to 8,654,806,501 and
  `cracking/07-object-oriented-design/01-point-record` from 6,386,729 to 5,356,695;
  `lisp/ctak`, which reads `(:v (ex-data e))` of a one-entry map, goes from
  3,512,812,038 to 3,522,353,387.
- On the integral pipeline, a direct call of a small leaf, a function of one fixed-arity
  method with at most 32 instructions and no call of Clojure code, gets a copy of the
  leaf's body in its place (#515). A leaf with a loop is copied only where the call runs
  on every iteration of the caller's innermost loop. A leaf with a non-empty collection
  literal keeps its call, so the literal keeps one identity, and so does a caller whose
  copies would make a division follow IEEE 754 where the JVM's static types do not.
  `--ir-stats` reports the count as `inlined_calls`. At the default `--opt-level none`,
  cracking `arithmetic-swap` goes from 12,985,043 to 4,784,633 instructions and
  `staircase-ways` from 11,405,013 to 7,184,612. Five cases still execute up to 2.6% more instructions, such as Cormen
  `zero-one-knapsack`, from register pressure in the copied loop (#1537).
- On the integral pipeline, an entry drops its stack check when the depth of the calls
  below it is bounded (#1167). A function qualifies when its direct calls reach only
  runtime functions that cannot run generated code (those without `io` in
  `runtime/abi.tsv`) or other bounded functions, at most 8 calls deep. A private entry
  also qualifies when it calls the runtime or a function value. Recursion, direct or
  mutual, and recursion through a value still pass a checked entry, so they still throw
  a catchable `StackOverflowError`. At the default `--opt-level none`, Cormen
  `floyd-warshall` goes from 150,577,184 to 146,194,482 instructions.
- On the integral pipeline, a direct call of a function with a single fixed-arity method,
  no captures, and no `try` calls a private copy of that function (#512). The copy takes
  its arguments in registers, so the caller no longer pushes them on the shadow stack as
  `argv` and the callee no longer checks `argc`. This holds for recursive calls too. The
  function keeps its generic entry for uses as a value and for calls with another
  argument count, which still throw the arity error. `--ir-stats` counts the
  operations of both copies. The lisp `fib` benchmark goes from
  476,102,053 to 373,888,298 instructions at the default `--opt-level none`.
- On the integral pipeline, a loop parameter that `recur` passes unchanged, such as `f`
  and `v` in `(recur f next-acc v (inc i))`, is replaced by its initial value (#1535).
  Root placement then stores such a value once, before the loop, instead of at each
  safepoint in it. Only joins and loop headers qualify. At the default `--opt-level
  none`, the lisp `vec` benchmark goes from 1,391,311,258 to 1,236,313,797 instructions
  and cracking `03-level-sums` from 10,000,665 to 8,310,638.
- A `deftype` field read is one non-allocating runtime call on its slot, and
  a mutable field read or `set!` no longer goes through a reference cell
  (#1387); on the integral pipeline neither is a safepoint. rewrite-clj's
  24 extreme cases run 3.1% to 17.9% fewer instructions on the default
  pipeline, and a `read-char` loop over a `StringReader` deftype 17.2% fewer
  on the direct pipeline and 20.1% fewer on the integral one.
- A `^double` parameter is converted once at the method entry on the
  integral pipeline and is then a proven double, so the arithmetic on it
  runs unboxed; a `(double x)` whose result escapes keeps its call and
  allocates no box (#1530).
- On the integral pipeline, `(nth v i)` of a vector defined before an innermost
  loop runs in the loop's vector copy without the pointer and type tests of `v`.
  Where the index is proven a fixnum, the copy also drops its tag test (#1532).
  The read keeps its bounds check, so an index out of range still throws, and
  any other value takes the original loop.
  `(loop [i 0 acc 0] (if (< i (count v)) (recur (inc i) (+ acc (nth v i))) acc))`
  goes from 76.4 to 59.4 machine instructions per iteration at the default
  `--opt-level none`.
- On the integral pipeline, a product `(* k i)` of a loop counter by a fixnum
  constant becomes a loop parameter that grows by `k` times the counter's step,
  so the loop no longer multiplies (#1528). The SCCP keeps the relation between
  the two parameters, so the parameter's sum carries no overflow check. This
  applies only where the loop's bound proves the product a fixnum, such as a
  constant bound. `(loop [i 0 s 0] (if (< i 50000) (recur (inc i) (+ s (* 2 i))) s))`
  goes from 23 to 13 machine instructions per iteration at the default
  `--opt-level none`, and `(nth v (+ 1 (* 2 i)))` below the same bound from
  85.4 to 78.4.
- On the integral pipeline, an innermost loop that counts a vector defined
  before it, such as `(< i (count v))` on a parameter, gets a copy that the
  preheader enters when the value is a persistent vector: the copy counts it
  once instead of in every iteration (#514). Any other value takes the
  original loop, so a lazy sequence is still realized and a value `count`
  rejects still throws where it did. `05-knuth-morris-pratt` of
  `benchmarks/cormen` goes from 46.05 M to 38.71 M machine instructions at
  the default `--opt-level none` and from 47.26 M to 39.71 M at `speed`.
- The integral pipeline sends the edges into an `or` or `and` join straight to
  its branch's targets, so the tests branch directly instead of materializing a
  boolean that the join tests again, and a double comparison fuses into its
  branch (#1529). A loop that converts a value defined before it to a double,
  such as a `^double` parameter, gets a copy that the preheader enters when the
  value is a boxed double: the copy converts it once, instead of testing its
  tag and type and loading it in every iteration. Fixnum, ratio and bigint
  values take the original loop, and a non-number throws as before. The `float`
  case of `benchmarks/lisp` goes from 485 M to 208 M machine instructions at the
  default `--opt-level none` and from 430 M to 141 M at `speed`.
- The integral pipeline tests a value's fixnum tag once for all the checked
  operations its first checked use dominates, when at least two of them have
  no other unproven operand (#513). It splits the block
  before that use, and the dominated region runs in a version where the value
  is proven a fixnum, without tag guards, and in a copy where it is not. The
  region holds at most 64 instructions, and no block is versioned twice. The
  fixnum test fuses into its branch as one tag-bit test. `(fib 25)` goes from
  18.86 M to 16.67 M machine instructions at the default `--opt-level none`
  and from 17.03 M to 15.46 M at `speed`.
- The integral pipeline versions counted loops whose bound or start is not
  proven a fixnum, such as a parameter (#1164). The preheader tests those
  values' fixnum tag, and when they are fixnums a copy of the loop runs in
  which the SCCP bounds the counter, so `inc`, `dec`, `+ k` and `- k` on it
  run without overflow check or slow path; otherwise the original loop runs.
  Checked arithmetic whose result the facts keep a fixnum is exact on every
  loop, and a checked operation with one proven fixnum operand tests only the
  other one's tag. `(loop [i 0 acc 0] (if (< i n) (recur (inc i) (+ acc i))
  acc))` goes from 34 to 18 machine instructions per iteration at the default
  `--opt-level none` and from 34 to 12 at `speed`; the accumulator stays
  checked.
- On the integral pipeline, a call after a branch, at a join or at a method
  entry no longer stores `gc_sp` when the global already holds the cached
  value (#511). The elision of #483 was per block, so the first call of
  every block stored `gc_sp` again, even right after the entry's load or a
  previous call's reload. Each IR edge now records whether the global is
  synchronized at its jump, and a block whose incoming edges were all
  emitted with the same value inherits it, as do the blocks of the arity
  dispatch chain. A push, a join of two different reloads and a loop
  header, whose back edge is emitted later, keep their store.
- Publish the ten-round Native × JVM and Protobuf HTTP measurements of
  compiler `68ba56e` (2026-12-30, `make pre-release-check`, APROVADO), with 980
  matching checksums and updated provenance, charts, the individual production
  comparison and documentation. Against production (`12dc182`), 83 per-case
  native metrics improve beyond tolerance (Cormen/CLRS 45, Cracking 28,
  Exercism 10) and none regresses; native HTTP throughput at 32 connections
  rises from 150,581 to 157,660 req/s. The JVM medians are reused from
  production, and the Exercism inventory is unchanged (79 of 101 reference
  solutions compile).
- The integral pipeline tests `nil?` inline, comparing the word with nil as
  the direct path does, instead of calling `cljn_nilp` (#1471). The Cormen
  `binary-search-tree` case went from +2.0% instructions over the direct
  pipeline to −1.6% (138.7 M against 141.0 M).
- On the integral pipeline, a capture-free `fn` literal passed straight to
  a compiled-core function that only calls it, such as `reduce`, is built
  once in the constant cache, as on the direct path since #480 (#1470). It
  was a new `Fn` object at each evaluation. The cracking chapter 07 cases
  `payroll-protocol`, `card-records` and `file-tree-protocol` went from
  +3.1%, +1.1% and +3.1% instructions over the direct pipeline to −2.2%,
  −4.1% and −2.2%, and the first two from 5.1 MB to 2.0 MB of peak RSS,
  the direct pipeline's. A core function passed as a value, as in
  `(reduce + 0 v)`, is one too (#1475): a frameless function called 30
  million times with it went from 37.87 G instructions, over the direct
  pipeline's 37.11 G, to 34.65 G.
- The fallback call of a core function with an inline fixnum path, such as
  `bit-and`, is a cold block on both pipelines (#1468), as the checked
  arithmetic fallbacks became in #1516. Cranelift emits it after the hot code,
  so a loop's fixnum path no longer jumps over the call every iteration.
  Backend tests check that such a loop holds no call between its header and
  its back edge, and that its back edge is its only unconditional jump. The lisp-bench `loop` program, which #1468 measured at
  452 ms and 3.9 instructions per cycle on the integral pipeline, already ran
  in 162 ms at 6.5 after #1516, and stays there.
- The integral pipeline no longer emits a quadratic number of root clears
  when many rooted values die one by one before a run of cold slow paths
  (#1467). A slow-path clear leaves the slot as the fast path sees it, so
  every later slow path repeated it. Once a slow path would repeat four or
  more, they become one full clear there. With 600 escaping vectors summed by
  `(+ (count x0) … (count x599))`, the function went from 538,502 clears and
  12.0 s / 2.8 GB of compilation to 2,100 clears and 0.70 s / 153 MB (the
  direct pipeline takes 0.45 s); 1,200 vectors compile in 2.3 s.
- Generated loops start at a 32-byte boundary (#1516). The workspace builds
  `cranelift-codegen` 0.138.1 from `vendor/cranelift-codegen`, trimmed to
  x86-64, with a patch that pads each loop header with NOPs to 32 bytes and
  aligns its function to match; `vendor/cranelift-codegen/PATCHES.md` records
  the change, and the compiler image's build context includes the crate. The
  runtime call of each checked numeric operation (arithmetic,
  comparison, division and a comparison fused into a branch, unless a boxed
  double takes it) is a cold block emitted after the function's hot code, so
  the fixnum path of a loop falls through instead of jumping over each call.
  The speed of a hot loop no longer depends on where earlier code happens to
  place it: the same fibonacci loop took 21 to 28 ms depending on its offset,
  and 24 to 25 ms aligned; square-root went from 67–89 ms to 56–67 ms.
- A finite `range` of fixnum bounds and step is realized by the runtime 32
  items at a time, without a compiled closure per chunk (#1515). Reducing a
  range of a million items 20 times runs about 36% fewer instructions; other
  numbers keep the compiled core's chunks.
- The integral IR pipeline no longer builds a vector or a record that is only
  read in the function that builds it (#1176).
  - Destructuring a vector literal, `nth`, `get`, the vector called as a
    function at a constant index, and `count` read the items directly.
  - So does reading the fields of a record built by `->R` or `(R. …)` with
    their keywords.
  - An object that escapes, such as one stored in a collection, an atom or a
    closure, returned, thrown, or passed to another function, is still built.
    When it escapes on one path only, it is built only on that path.
- The integral IR pipeline keeps doubles unboxed inside a function (#1488).
  - The values proven doubles are double constants, `+`, `-`, `*`, `/`, `inc` and
    `dec` with a double operand, and loop parameters fed only by doubles. They
    stay in registers, and their arithmetic and ordered comparisons are emitted
    as floating-point instructions.
  - A double is boxed once, and only where it leaves the function: in a call, a
    collection, a closure, a return, or a tagged loop parameter.
  - Another operand is converted where the checked operation converted it. A
    fixnum or boxed double is converted inline; other numbers are converted, and
    non-numbers throw, through the new runtime function
    `cljn_number_double_bits`.
  - A loop over doubles, such as the escape loop of the `float` benchmark,
    allocates nothing per iteration.
  - The optimization statistics count these operations as
    `unboxed_double_operations`.
- The integral IR pipeline propagates value facts through each function before
  planning its roots (#1163): a sparse conditional analysis of type classes and
  fixnum intervals, refined on the edges of comparisons, type tests and
  conditions. A branch the facts decide becomes a jump, and a copy, checked
  operation or loop parameter proven a fixnum gets the `FixnumTagged`
  representation, so the operations that use it drop their tag guards and it
  needs no root slot. A counter bounded by a constant, such as that of
  `(dotimes [i 1000] …)`, is proven a fixnum; checked arithmetic keeps its
  overflow check. `clojure_ir::verify_facts` rejects a fixnum representation
  without a justifying fact.
- A record keeps one slot per declared field and an extension map for the
  other keys (ADR-0036, #1177). `(->P a b)` is one allocation instead of a
  record and a field map, and a keyword read of a field compares the field
  keywords by identity instead of searching a map. The runtime ABI replaces
  `cljn_make_record` with `cljn_record_alloc` and `cljn_record_set_field`.
  A vector literal of fixnums, booleans, nil and keywords, such as the
  record's field keys, is built once per site.
- Heap slabs that stay idle, with no object allocated in them, for two
  consecutive collections return to the system once the idle slabs outnumber
  those in use by more than four, so a heap that shrank by more than half
  gives the surplus back (#1170). The newest slab of a size class stays, and
  the slots of a returned slab leave the class's free list first. A slab whose
  objects all die young is in use, so short-lived garbage keeps its slabs and
  maps none at each collection; the slab sweep is out of line, so its loop
  keeps the dead-object mask in a register. The runtime module manifest names
  the collector's fragments as its own item, `GC_FRAGMENTS`, inside `core`;
  the link plan does not change.
- Objects of up to 544 bytes, instead of 512, live in the GC's slab size
  classes (#1175). A full HAMT node (536 bytes) is now a slab slot, so
  building and dropping maps and sets no longer calls `malloc` and `free` per
  node. Text inside a string object stays limited to 480 bytes, so a growing
  string does not open a slab in every size class.
- A `catch` no longer rebuilds and rehashes its class set at each throw
  (#1477).
  - A set literal of distinct constants, as the class set of a `catch`
    clause, is built on its first evaluation and kept in the constant cache.
  - A symbol without metadata caches its hasheq in its header on the first
    hash.
  - Creating a host object, such as an `ex-info`, reads its field vector
    without a `nth` call per field.
- `subvec` of a persistent vector copies its range in the runtime
  (`cljn_subvec`, #1478) instead of a Clojure loop of `nth` and `conj!`. A range
  of at most 32 items is one wrapper, root and tail. The copy keeps no
  reference to the source vector, where the JVM returns a view that retains
  it. Measured against the change below (`--ir-pipeline integral`, median of
  3): browse −25.7% instructions (174 → 129 ms), fannkuch −19.0%
  (1002 → 803 ms). No case of the lisp-bench executes more instructions.
- A call of a function value and `reduced?` decide inline (#1180), in the
  direct path and the IR backend.
  - The callee of a call of a value or `apply` is used as is when it is a
    function object, and its entry is read at `Fn.code`. `cljn_as_fn` runs
    only for a keyword, collection, var, reified `IFn` or a value that is not
    callable. `cljn_fn_code` is no longer called.
  - `reduced?` is false without a call for any value that is not a host
    object, such as the list, vector or map accumulator of a fold.
  - Measured against `next` below (`--ir-pipeline integral`, median of 5,
    interleaved): destructive −16.7% instructions (184 → 150 ms), fannkuch
    −10.1% (1061 → 982 ms), spectral-norm −8.0%, hof −6.2% (368 → 344 ms).
    No case of the lisp-bench executes more instructions.
- `next` of a cons cell steps down the list inline (#1476), in the direct path
  and the IR backend (`CoreFast` `next`).
  - A cell whose tail is a cons cell, `nil` or `()` returns the tail or `nil`
    without a call.
  - A cell with any other tail, such as the lazy rest of a realized lazy seq,
    calls `cljn_seq` on the tail. That skips the compiled-core `next` and its
    `cljn_rest`.
  - Any other receiver keeps the core call, so lazy seqs, vectors, strings,
    maps and errors are unchanged.
  - Measured against the double fast paths below (`--ir-pipeline integral`,
    median of 5, interleaved): takl 91 → 38 ms (−52.6% instructions);
    string-build −0.8% instructions.
- The collector is generational (#1173, #1174; ADR-0035). It keeps the non-moving
  slab heap and adds a young generation with sticky mark bits, a 512-byte card
  barrier (`GC_WRITE`) and promotion at the first minor collection.
  - Majors and minors: a major collection runs once the old generation has grown
    by a third of the budget its live heap scales, at once after the minor
    collection that makes it due. A minor collection's young budget is half the
    room under the heap limit, so promoted garbage does not grow the resident set.
  - Full collections: they stay in use while the live heap is below one base
    budget, and for a doubling streak after a minor collection that promoted
    more than half of what was allocated.
  - New ABI: generated map literals fill through `cljn_map_init`, which needs no
    barrier.
  - Measured against the current candidate (`--ir-pipeline integral`, median of
    3), per case:
    - lisp: binary-trees 1,728 → 1,010 ms CPU (18,116 → 9,351 M instructions),
      browse 218 → 190 ms, hmap 218 → 196 ms.
    - rewrite-clj wall time: wide-vector-100k 9,002 → 5,638 ms, huge-map-20k
      3,106 → 2,471 ms, big-walk-60k 2,257 → 1,732 ms, long-line-positions
      2,245 → 1,842 ms.
    - rewrite-clj RSS: long-string-1m 114.0 → 89.8 MB, big-walk-60k 188.5 →
      152.4 MB.
  - Every benchmark output is unchanged, and no case exceeds the gate on
    instructions or RSS. ctak, hof and spectral-norm take 5.8% to 8.2% more CPU
    with equal instructions. The cause is code layout: the difference persists
    with `CLJN_GC_OFF=1` and vanishes when both sides are rebuilt or their
    functions are aligned to 64 bytes.
- Doubles have fast paths in generated code and in the runtime (#1181).
  - Where an operand may be a boxed number (a heap constant, a result computed
    from one, or a loop parameter that receives one, in the IR; a double literal
    on the direct path), a failed fixnum guard of `+`, `-`, `*`, `/`, `<`, `<=`,
    `>` or `>=` reads the fixnum or `Float` operands as doubles, computes on the
    FPU and boxes the result inline. Other sites keep their code: an inline path
    in fixnum code cost up to 6% more instructions there, through register
    allocation alone.
  - `cljn_add`, `cljn_sub`, `cljn_mul`, `cljn_div`, `cljn_lt`, `cljn_le`,
    `cljn_gt` and `cljn_ge` compute a pair of fixnums or doubles, not two
    fixnums, before their exact dispatch.
  - Two fixnums, other numbers, non-numbers and a double divisor of zero keep
    the general path, so results, `-0.0`, NaN, infinities and errors are
    unchanged; `=` keeps its category rule.
  - The optimization stats count these sites as `inline_double_operations`.
  - Measured against the inline allocation above (`--ir-pipeline integral`,
    median of 3), per case: float 409 → 259 ms (−37.3% instructions), fibfp 139
    → 104 ms (−28.6%), nbody 485 → 422 ms (−12.8%), spectral-norm 257 → 245 ms
    (−7.8%). No case of any suite executes more than 0.02% more instructions
    than that candidate, or more than 0.5% more than the one before #1173
    (the largest is rewrite-clj extreme-long-tokens, +0.47%), and every
    output is unchanged. ctak
    takes 5.3% more CPU with equal instructions; both sides rebuilt, the gap
    is 0.0%, and with functions aligned to 64 bytes, −1.3%.
- Generated code allocates cons cells and the boxed doubles of float literals
  inline (#1172): `cons` onto nil, the empty list or a cons, and every float
  literal, check the budgets, pop the size class's free list and write the
  object without a runtime call. `cljn_cons` and `cljn_float_from_bits` stay as
  the cold slow path for a spent budget, an empty free list or a tail that must
  become a seq. The runtime exports its allocator state as the ABI data
  `cljn_alloc_state`, whose layout `runtime/00_types.c` asserts. The
  optimization stats count these sites as `inline_allocations`.
  - Measured against the generational collector above (`--ir-pipeline
    integral`, median of 3), per case, lisp CPU and instructions: cons 115 → 94
    ms (−21.4% instructions), hof 438 → 361 ms (−6.8%), spectral-norm 312 → 257
    ms (−5.5%), destructive 219 → 184 ms (−11.1%), fibfp 158 → 139 ms (−7.5%),
    browse 190 → 176 ms (−5.0%), float 429 → 409 ms (−4.4%), ctak 308 → 288 ms.
  - Against the candidate before #1173, ctak (+1.1%), hof (−8.1%) and
    spectral-norm (−6.5%) no longer exceed the CPU gate. Every benchmark output
    is unchanged; no case exceeds the gate on instructions or RSS. nbody takes
    2.4% more CPU with 1.5% fewer instructions (five interleaved pairs).
    exercism knapsack (+3.2%) and rewrite-clj extreme-long-tokens (+4.4%)
    take more CPU than that candidate with equal instructions, as they did
    before this change. Both sides rebuilt, the gap is 2.1% and 1.0%; with
    functions aligned to 64 bytes, 0.5% and −2.0%.
- A direct call to the fixed arities of `bit-and`, `bit-or`, `bit-xor`,
  `bit-and-not`, `bit-not`, `bit-shift-left`, `bit-shift-right`,
  `unsigned-bit-shift-right`, `pos?`, `neg?` and `==` computes the result inline
  when every operand is a fixnum (#1160). The compiled-core call stays only as the
  slow path, made with the evaluated operands. Boxed Longs, Bytes, BigInts,
  doubles and non-numbers keep the core's exact results and exceptions, and so
  does a shift result outside the fixnum range. The lisp-bench `loop` case drops
  from 335 to 85 instructions per iteration (0.254× instructions, 0.228× time
  against master `426e9f9e`; 16.3× to 3.7× the generic SBCL). The 9-program
  baseline mean goes from 5.38× to 4.62× SBCL in instructions; no other
  lisp-bench, Cormen or rewrite-clj case regresses. `--ir-stats` gains the
  `inline_core_calls` counter. The fixture
  `c.clojure_core.fixnum_bit_fast_paths` covers the fixnum-range edges.
- The test of an `if`, and so of `when` and `cond`, branches on the flag of its
  comparison instead of materializing `true` or `false` and testing that value
  for `nil` and `false` again (#1161). This covers `<`, `<=`, `>`, `>=` with
  their fixnum fast path and the comparisons the IR proved fixnum, `not` (which
  swaps the branches), `nil?`, `identical?`, the compiled-core `pos?`, `neg?`,
  `==`, `some?`, `true?` and `false?`, and an `if` or `let` used as a test, which
  includes the expansion of `and` and `or` over such tests. The runtime or
  compiled-core call stays the slow path for non-fixnum operands. `--ir-stats`
  gains the `flag_branches` counter. The fixture `c.clojure_core.if_flag_branches`
  covers the slow paths and the truthiness of non-boolean values.
- The fixnum fast paths of `+`, `-`, `*`, `inc`, `dec` and `unchecked-inc` check
  overflow with the flag of one Cranelift `sadd_overflow`, `ssub_overflow` or
  `smul_overflow` on the tagged operands, instead of untagging, computing and
  comparing the result with both fixnum bounds (#1162). A constant fixnum
  operand is folded into the tag guard and the operation. The promoting `+'`,
  `-'`, `*'`, `inc'` and `dec'` gain the same fixnum fast path in front of their
  runtime call. The fixture `c.clojure_core.fixnum_overflow_flags` covers the
  edges of the fixnum and Long ranges with and without promotion. With the
  #1160 fast paths, against master `426e9f9e` (7 alternating pairs): lisp-bench
  `loop` runs 63 instead of 335 instructions per iteration (0.188×, time
  0.197×), `fib` 90.5 instead of 115 per call (0.787×), `tak` 0.791×; no
  lisp-bench or rewrite-clj case regresses in instructions; the Cormen
  aggregate wall time is 0.923×. The 9-program baseline mean falls from 5.38× to
  4.14× SBCL in instructions.
- A generated function declares each runtime function and data object it uses
  once, instead of once per call or per `gc_sp` access (#509). A shadow-stack
  slot address shifts its index instead of multiplying it, so x86-64 folds it
  into a scaled addressing mode, and the constant part of the index, such as a
  frame root's slot or a push depth, becomes the offset of the store. Vector
  `nth` indexes its nodes the same way. lisp-bench `loop` drops from 63 to 54
  instructions per iteration and `fib` from 90.5 to 80.5 per call.
- Generated code calls the C runtime with a direct `call rel32`
  (`R_X86_64_PLT32`) instead of loading the function address and calling
  through a register (#482). The runtime is linked into the executable, with
  or without PIE; closure and protocol calls stay indirect. ADR-0018 records
  the decision.
- A call no longer stores `gc_sp` when the global already holds its value in
  the same block, for example after the reload of a previous call with no net
  push between them, and a root store of the value its shadow-stack slot
  already holds since the block's last call is elided (#483). A push followed
  by its pop folds back into the same value. With #509, lisp-bench `loop` runs
  52 instead of 63 instructions per iteration and `fib` 79 instead of 90.5 per
  call. With #482 and #1117 and the group 2 fast paths, against master
  `426e9f9e` (7 alternating pairs): lisp-bench instructions 0.155× (`loop`) to
  0.975× (`hmap`), `fib` 0.687×, `tak` 0.650×, `vec` 0.785×, none slower in
  time; the 9-program baseline mean falls to 3.72× SBCL; Cormen aggregate wall
  time 0.816× (95% CI 0.813–0.817), no case slower; rewrite-clj instructions
  0.869× to 0.973×. The structural baseline grows one callee-saved register in
  eight small loop functions (frame 32 to 48 bytes), a register-allocation
  shift of the scaled addressing whose programs still run fewer instructions.
- A function entry whose calls all go to the runtime's numeric operations,
  comparisons and throws no longer checks the stack limit in its prologue
  (#1117): it cannot take part in a recursion, so every unbounded recursion
  still reaches a checked entry and throws the catchable `StackOverflowError`.
- `zero?`, `even?`, `odd?`, `integer?` and `reduced?` test a fixnum operand
  inline, as a value and as the test of an `if`, and keep the compiled-core
  call for any other operand; `some?`, `true?` and `false?` as a value compare
  their operand with one word and call nothing (#1380). A local that shadows
  one of them is still called. lisp-bench instructions against group 3:
  `takl` 0.788×, `vec` 0.819×, `deriv` 0.965×, `hof` 0.981×, none higher;
  `tak` tests only `not` and `<`, already branch flags. New fixture
  `core-predicate-intrinsics`.
- On x86-64 the C runtime is compiled with `-mpopcnt`, so the HAMT, collector
  and printer bitmaps count bits with the POPCNT instruction instead of
  libgcc's `__popcountdi2` (#1381). lisp-bench `hmap` runs 0.905× the
  instructions; the minimal executable is 40 bytes smaller and the build time
  is unchanged. The flag joins the runtime object cache key.
- `set!` of a `^long` mutable deftype field stores without the
  `__cljn-deftype-long` coercion a value that is a Long by construction: an
  integer literal, another `^long` field, a core `inc`, `dec`, `+`, `-` or `*`
  of those, or a core `(long x)` (#1385). Any other value, or a local that
  shadows one of those functions, keeps the coercion and its errors. New
  fixture `deftype-long-field-stores`.
- `nth` and `.charAt` of an ASCII string with an in-range fixnum index read
  the byte inline, with no call: `nth` besides its vector path, `.charAt`
  before its compiled-core call (#1386). Text that is not ASCII, a first read
  before the unit cache is set, an index out of range and other receivers keep
  the general call. A loop summing `nth` and `.charAt` over a 1 000 000-character
  string runs 0.610× the instructions. New fixture `string-index-intrinsics`.
  With #1380, #1381 and #1385, against master `426e9f9e` (7 alternating
  pairs): lisp-bench instructions 0.155× (`loop`) to 0.969× (`float`), `takl`
  0.667×, `vec` 0.643×, `hmap` 0.883×, none slower in time; the 9-program
  baseline mean falls to 3.59× SBCL; Cormen aggregate wall time 0.813× (95%
  CI 0.810–0.821), no case slower; rewrite-clj instructions 0.773×
  (`extreme-long-string-1m`) to 0.961×, and 0.890× to 0.988× of group 3.

## [0.0.5] - 2026-12-25

### Fixed
- CI selects GCC 14 as `cc`/`gcc` on pinned `ubuntu-24.04` runners, the compiler
  that development machines use. The minimal-executable size budget (#1277) is
  therefore checked with the toolchain that measured it. The runner's GCC 13 built
  `(println (+ 20 22))` in 351 424 bytes, against the 333 656-byte budget. CI no
  longer runs twice on the same commit: `pull_request` covers only pull requests
  into `pre-release`, and a promotion pull request relies on the `push` run on
  `pre-release`. A newer push cancels the superseded pull-request run. The image
  workflow leaves `make pre-push` to CI on pull requests. Nine public rustdoc
  comments no longer link to private items, and `make docs-check` now denies
  `rustdoc::private_intra_doc_links`. The compiler image builds again: its build
  context now includes `config/runtime-inventory.tsv`, which `clojure-codegen`
  embeds since the modular runtime (#1377).

- The bootstrap interpreter's `even?` and `odd?` accept a `java.lang.Byte` or
  `java.math.BigInteger` object as the integer it boxes, as compiled code does,
  instead of failing with `esperava inteiro` (#1370).

- Host values behave in the bootstrap interpreter as in compiled code
  (#1280). Dates and Timestamps print as `#inst`, UUIDs as `#uuid`, and
  reader conditionals and tagged literals in their reader syntax; atomics,
  files, paths, URIs, Instants, charsets and namespaces print as
  `#object[class "text"]`. UUIDs, Dates, files and reader values are equal
  and hash by their text. `(:tag tl)`, `(:form rc)` and `get` read the
  fields of reader values, and `conj` merges a record into a map.
  `instance?` is a function value, and it knows `Comparable`, `Associative`,
  `IRecord`, `Cons` and `clojure.lang.IType`. A `catch` may name an imported
  short class name. `.equals` works on host values and `.indexOf` takes a
  code point. `Integer/parseInt` throws `NumberFormatException`,
  `System/getProperty` takes a default and `System/getenv` with no
  arguments gives the environment. The parity baseline goes
  from 492 to 506 agreeing cases.
- `(symbol v)` of a Var gives its qualified name symbol in compiled code, as
  in Clojure 1.10+ and the interpreter, where it threw `no conversion to
  symbol` (#1289). Fixture `c.clojure_core.symbol_of_var` runs equal in
  both engines and on the JVM.
- The bootstrap interpreter provides the runtime primitives behind the
  compiled core's host members, with the C runtime's semantics (#1281):
  - `java.lang.StringBuilder` (`__cljn-sb-*`), a CharSequence for `count`,
    `seq`, `first` and `nth`;
  - the `Pattern`/`Matcher` regex engine (`__cljn-regex-*`, with the
    interpreter's regex as the Pattern);
  - `UUID/fromString` with the JDK's messages and `UUID/randomUUID`;
  - `__cljn-hasheq`, `__cljn-bits` and `__cljn-gensym-next`.

  `.indexOf` and `.lastIndexOf` take a start index, `(get s i)` reads a
  string's char, and `Pattern/compile` gives a Pattern. The parity baseline
  goes from 506 to 519 agreeing cases. Readers and byte streams (#1358) and
  Byte/BigInteger (#1359) remain open.
- `str` of a vector, list, map, set or seq in the bootstrap interpreter
  gives its JVM `toString`, the readable `pr-str` form of its items:
  `(str ["a" \x])` is `["a" \x]`, not `[a x]` (#1291). `format`'s `%s` and
  duplicate-key messages use the same text. Fixture
  `c.clojure_core.str_of_collections` runs equal in both engines and on the JVM.
- A `catch` in the bootstrap interpreter sees the JVM's exception for the
  interpreter's own errors, built by the compiled core's runtime hooks as in
  compiled code (#1282). A call with a wrong argument count throws
  `ArityException` (`Wrong number of args (1) passed to: ns/f`), also for a
  keyword, symbol, map, set or vector called as a function. Natives given a
  wrong receiver throw the C runtime's `ClassCastException`,
  `NullPointerException`, `IllegalArgumentException` or
  `UnsupportedOperationException`. Examples are `subs`, `keys`, `dissoc`,
  `assoc`, `conj`, `count`, `name`, `symbol`, `char`, arithmetic on a char
  and bit operations on a double. `int` out of range throws
  `ArithmeticException`, an invalid `re-pattern` throws
  `PatternSyntaxException`, and a bad `str/replace` replacement throws
  `IllegalArgumentException` or `IndexOutOfBoundsException`. An uncaught
  error keeps its Portuguese diagnostic. A keyword or symbol called as a
  function takes a default, and `count` and `conj` reject scalars instead
  of returning 0 or the scalar. The parity baseline goes from 519 to 527
  agreeing cases.
- Strings in the bootstrap interpreter are sequences of UTF-16 units, as on
  the JVM and in compiled code (#1283). `count`, `nth`, `get`, `first`,
  `rest`, `seq`, `subs`, `StringBuilder` and the `String` members count a
  character outside the BMP as two units. A lone surrogate half, from `nth`,
  `subs` or `(char 55357)`, is kept rather than becoming U+FFFD. Two halves
  joined by `str` form their character again, and a lone half prints as
  `?`. `.startsWith` takes an offset, and `nth` past the end of a string or
  StringBuilder throws `StringIndexOutOfBoundsException`. The parity baseline goes from 527 to
  535 agreeing cases.
- `partition`, `partition-by` and `tree-seq` in a build session of the
  bootstrap interpreter are the compiled core's lazy functions (#1285), so
  `(take 2 (partition 2 (range)))`, `(take 3 (partition-by f (range)))` and
  an infinite `tree-seq` terminate as on the JVM; `cycle` already was. The parity
  baseline goes from 535 to 537 agreeing cases.
- A Var inside the quoted data of a macro expansion, as in
  `(list 'quote [(var x)])`, reaches the program as the Var itself, printed
  `#'ns/x` and `var?`, in compiled code and in the bootstrap interpreter, as
  the JVM embeds it (#1287). It used to arrive as the list `(var ns/x)`.
  Fixture `b.macros.quoted_var_in_expansion` runs equal in both engines and
  on the JVM.
- The bootstrap interpreter has `java.lang.Byte` and `java.math.BigInteger`
  values (#1359): `Byte/MIN_VALUE`, `Byte/MAX_VALUE` and `biginteger` give
  them, `instance?`, `number?` and `integer?` see them, and they compute,
  compare, hash and print as their integer, a BigInteger without the `N`.
  The interpreter also provides the runtime's `__cljn-class-code`,
  `__cljn-bigint-parse` and `__cljn-integer-to-string`, so the compiled
  core's `biginteger`, `ratio?`, `decimal?` and BigInteger members run there.
  `c.clojure_core.long_byte_statics` agrees in both engines;
  `c.clojure_core.test_check_host_members` now stops at the interpreter's
  128-bit BigInt, tracked in #1253.
- The bootstrap interpreter prints through the program's `print-method`
  (#1357): once a program adds a method other than `:default`, `pr`, `prn`,
  `print`, `println`, `pr-str`, `print-str` and the elements of a
  collection given to `str` call it, for records, Dates, UUIDs and any other
  class, also inside collections; `str` of the value itself keeps its
  `toString` text. A protocol is the map its Var holds, as on the JVM, and
  `(:impls P)` maps each class that `extend`, `extend-type` or
  `extend-protocol` extended to its methods by keyword, leaving out inline
  implementations. `.write` on a string writer works in the interpreter.
  `c.clojure_core.print_method_str` and `b.records_protocols.extend_map`
  agree in both engines.
- Bytes in the bootstrap interpreter are `java.lang.Byte` values, as on the
  JVM and in compiled code (#1364): `unchecked-byte`, `byte`, `aget` of a
  byte array, `.byteValue` and the items `seq`, `nth` and `get` read from a
  byte array (`.getBytes` included) give the boxed Byte of #1359,
  `__cljn-byte?` holds only for a Byte, so `aset` of a byte array requires
  one, the bit operations take a Byte as its long, and `format`'s `%x`,
  `%X` and `%o` print a negative Byte's 8 bits.
  `(reify clojure.lang.IReduceInit (reduce [this f init] ...))` takes the
  compiled program's expansion, which `reduce` folds through its method.
  `d.pedestal.ring_codec` and `e.java_interop.ring_codec_bytes` run in both
  engines. With #1363, the parity baseline goes from 558 to 576 agreeing
  cases.
- The bootstrap interpreter provides the runtime's byte streams (#1363):
  `byte-input-stream`, `byte-output-stream`, `read-bytes`, `write-bytes!`,
  `output-bytes`, `byte-input?` and `byte-output?` back
  `ByteArrayInputStream`, `ByteArrayOutputStream`, `OutputStreamWriter`,
  `PushbackInputStream`, the piped streams and the `java.nio` channel views,
  and text printed to a byte output stream is appended as UTF-8. `read` and
  `clojure.edn/read` read one form at a time from a native reader
  (`reader-eof?`, `read-from`, `__cljn-read-from-tagged`), `instance?
  java.io.Closeable` uses the compiled core's test, the channel predicates
  are no longer shadowed by natives that were always false, and a `future`
  whose body throws keeps the exception, which each `deref` throws as an
  `ExecutionException`, as on the JVM. `e.java_interop.java_io_stream_views`,
  `java_nio_byte_buffers`, `piped_streams_and_future` and `java_io_file`
  run in both engines.
- The bootstrap interpreter expands each call of a shared core macro and
  each destructuring `let`, `loop` and `fn` once per form, as the JVM
  expands a form once, and every closure of one `fn` form shares its parsed
  methods instead of copying its body (#1362). An expansion is reused only
  for operands, span and macro name equal to those it was built from, so
  reused memory never yields another form's expansion; user, protocol and
  multimethod macros are still expanded on every evaluation, so a redefined
  macro takes effect. A lazy body that returns a list is its seq without a
  copy, which makes `partition-by` linear, and a global lookup no longer
  formats its `ns/name` key. `c.clojure_core.lazy_concat_family_large`
  (over 200 s, now 40 s) and `lazy_sequence_functions_million_items`
  (over 200 s, now 35 s) agree in both engines. With #1357, #1358, #1360
  and #1361, the parity baseline goes from 539 to 558 agreeing cases.
- Strings in the bootstrap interpreter keep their ASCII mark and UTF-16
  unit count, as the runtime's `Str` does (#1361): `count`, `.length` and
  `.isEmpty` are O(1), and `nth`, `get`, `first` and `.charAt` are O(1) on
  ASCII text and walk other text without copying it. `StringBuilder`
  appends in place in amortized time proportional to the addition, so a
  loop that builds or reads a 200 000-character string is linear.
  `c.clojure_core.string_ascii_index_linear` agrees in both engines.
- Transients in the bootstrap interpreter are distinct from persistent
  collections, as on the JVM and in compiled code (#1360). `transient`
  builds a host object of the JVM's transient class
  (`PersistentVector$TransientVector`, `PersistentArrayMap$TransientArrayMap`,
  `PersistentHashMap$TransientHashMap`, `PersistentHashSet$TransientHashSet`)
  that `conj!`, `assoc!`, `dissoc!`, `pop!` and `disj!` update in place and
  `count`, `get`, `nth`, `contains?` and a call read. A persistent receiver
  throws the JVM's `ClassCastException` and nil its `NullPointerException`,
  with the runtime's messages, and a transient used after `persistent!`
  throws `IllegalAccessError`, now registered with
  `IncompatibleClassChangeError` in both engines.
  `c.clojure_core.wrong_receiver_errors` agrees in both engines.
- The bootstrap interpreter provides the runtime's character readers,
  tagged EDN reading and file primitives (#1358): `string-reader`,
  `read-char-from`, `read-line-from`, `unread-char-to`, `close` and the
  reader predicates back `StringReader`, `PushbackReader`, `with-in-str` and
  `with-open`, which takes the analyzer's lowering from the new
  `clojure_expand::with_open`; `clojure.edn/read-string` passes every tag,
  `#inst` and `#uuid` included, to its `:readers` and `:default`, through a
  `clojure-reader` data-reader mode that reads every tag; `bytes->string`,
  `valid-utf8?`, `file-exists?`, `file?`, `directory?`, `file-size`,
  `file-modified`, `list-dir`, `delete-file`, `path-absolute`,
  `path-normalize`, `real-path` and `process-cwd` follow `130_io.c`. A
  `.method` native such as `.length` that rejects a host object now calls
  the compiled core's member, and protocol dispatch ranks a registered host
  class by its superclass depth, so a `PushbackReader` extension wins over a
  `Reader` one, and `identical?` compares writers by identity, so a
  StringWriter's `.append` returns the writer itself.

- Protocol dispatch of map entries follows the JVM's superclass-first order
  in both engines (#1356): an extension to `java.util.Map$Entry` or
  `IMapEntry` now comes after one to `APersistentVector` or
  `IPersistentVector`, while `MapEntry` and `AMapEntry` still come before;
  the interpreter also recognizes `AMapEntry`. The
  `b.records_protocols.map_entry_protocols` case no longer claims the JVM's
  hash-order choice between two unrelated interfaces.
- A namespace that excludes `fn`, `defn`, `let` or `loop` no longer breaks
  destructured `clojure.core/fn` parameters, `condp` and variadic primitives
  used as values, and the bootstrap interpreter loads compiled-core
  definitions and keeps another namespace's `fn` macro from capturing the
  core's in such a program (#1349).
- A direct `(print-method x w)` call writes `x` readably, as the JVM does,
  instead of in the `print` style (#1349).
- A top-level `require` loads its namespace where it stands, between the
  forms of the requiring namespace, and a require of a namespace whose `ns`
  form already ran loads nothing, as the JVM's `*loaded-libs*` does, so an
  extension that requires its loader back (`fipp.ednize.instant`) no longer
  fails the build with a dependency cycle (#1346).
- `aset` on an `object-array` or `long-array` changes it in place in
  `clojure-native run` and macro bodies, as in compiled code, so `aclone`,
  `amap` and `areduce` work there too, and `byte-array`, `bytes?`, `byte` and
  `unchecked-byte` are available in the interpreter, whose `nth`, `get` and
  `contains?` read native arrays by index (#1312).
- Doubles print with JDK 21's `Double.toString` text in compiled programs
  and in the bootstrap interpreter (#619): `(println 1e7)` writes `1.0E7`
  instead of `1e+07`, and `(/ 1.0 3)` writes `0.3333333333333333` instead of
  `0.333333`. `str` of NaN and the infinities gives `NaN`, `Infinity` and
  `-Infinity`, as on the JVM. Checked against the JVM on 10,000 random
  doubles and every power of two. The runtime's new `89_double_text.c`
  fragment computes the text.
- A top-level `(require '[lib :as a :refer [x]])` outside the `ns` form,
  also inside a top-level `do`, `try`, `when` or `when-not`, now loads `lib`
  into the build and makes `a/...` and `x` resolve in the forms that follow,
  as on the JVM (#1311). Two conformance cases that recorded the gap are now
  active.
- A `def` whose value is the Var of a macro, followed by `.setMacro` of its
  Var, now expands as that macro in compiled programs, in its own namespace
  and from namespaces that require it, as `state-flow.api` re-exports
  `state-flow.core/flow` (#1308). `(var m)` of a program macro is now a Var
  with `:macro true` in compiled code instead of error E0100.
- `isa?` between classes, such as `(isa? Long Number)` and
  `(isa? clojure.lang.PersistentVector clojure.lang.IPersistentVector)`, and
  multimethod dispatch on a class now reach superclasses and interfaces in
  `clojure-native run` and macro bodies, as in compiled code (#1305). The
  interpreter reads the native runtime's class parent table from its C source,
  so both engines share one table.
- clojure.math.numeric-tower compiles and runs natively (#1304):
  `BigDecimal/ROUND_UP`, `ROUND_DOWN`, `ROUND_CEILING` and `ROUND_FLOOR`,
  `.setScale` to scale 0 with those modes, `.numerator` and `.denominator`
  of a Ratio, `.bitLength` of a `clojure.lang.BigInt`, and `rationalize`. A
  class-qualified call such as `Math/floor` is now a static member call even
  when a protocol of the program declares a method of that name, instead of
  calling the protocol method (which recursed forever in numeric-tower's
  `floor` of a double). `clojure.lang.MapEntry`, `SeqIterator`,
  `PersistentQueue` and the new `Ratio` entry move to their own registry
  module.
- `#'and`, `(var when)` and `(resolve 'cond)` of a `clojure.core` macro
  compile outside macro bodies (#1301): they give one interned Var per macro,
  whose metadata holds `:macro true`, so midje's `(= (resolve f) #'and)`
  works instead of failing the build with E0100. Natively a macro Var has no
  value: deref throws ex-info `:kind :unsupported`.
- Compiled code accepts the four constructs schema's `utils` and `macros`
  stopped at (#1300): `(.-field r)` and `(. r -field)` of a defrecord, with or
  without a type hint; `(resolve env sym)` and `(ns-resolve ns env sym)`,
  which give nil for a symbol the environment map holds; `*assert*`, a
  dynamic Var true at the root; and `java.util.Collections/synchronizedMap`
  over an emulated `java.util.WeakHashMap` with `.get`, `.put` and
  `.remove`, which holds its keys strongly. Under `run`,
  `ns-resolve` also takes the environment.
- `com.rpl.specter.MutableCell`, the Java class in specter's own sources, is
  a registered host class (#1299): `(MutableCell. v)`, `.get` and `.set` work
  in macro bodies and in compiled code, so specter's `path` macro no longer
  fails with `classe do host não suportada: MutableCell`. The next specter
  blocker is `Compiler/LOCAL_ENV` (#1321).
- In compiled code a name that only `declare` names interns an unbound Var,
  as on the JVM, so `#'x`, `bound?`, `.isBound`, `.hasRoot`, `binding` and
  `alter-var-root` work instead of failing the build with E0100 (#1298). A
  declared name that the namespace or `clojure.core` defines, or a primitive,
  keeps its definition. `declare` merges `:declared true` into the name's
  metadata, so `(declare ^:dynamic *x*)` declares a dynamic Var in both
  engines.
- `macroexpand-1` and `macroexpand` in compiled code expand a quoted form at
  build time, as on the JVM, instead of failing the build with E0101 (#1297):
  the program's own macros and the `clojure.core` macros with a shared
  expander, such as `when`, `->` and `when-not`, give the JVM's expansion,
  and a form whose head names no macro is returned `identical?`. A computed
  form, or a core macro without a shared expander such as `defn`, is returned
  when its head names no core macro and otherwise throws ex-info
  `:kind :unsupported`, since a compiled program has no macro expander.
- Compiled `deftype` fields accept any class tag, such as data.json's
  `^PushbackReader rdr`, and keep the boxed value (#1294). `.subSequence` of a
  String or StringBuilder and `.isNaN` of a Double are registered host
  members.
- In compiled code a `StringBuilder` is a CharSequence (#1293): `count` gives
  its UTF-16 units in O(1), and `seq`, `first`, `rest`, `nth` and `empty?`
  read its text at the moment of the call, instead of 0 and
  `Don't know how to create ISeq from: java.lang.StringBuilder`.
- `.getStackTrace` returns a native `Object[]` of `StackTraceElement`s, in both
  engines, instead of a vector (#1292): empty for a Throwable, and the two
  frames the JVM's starts with for a Thread, so `alength`, `aget` and
  `Arrays/copyOfRange` take it and slingshot's `throw+` no longer fails.
  Under `run`, `ex-info` keeps the metadata and record type of its data, a
  native array is a sequence for `count` and `seq`, and a Throwable host object
  of the compiled core is thrown as its exception.
- A `require` call in compiled code, such as `(require (symbol ns))` in the
  `dynaload` of clojure.spec.gen.alpha, returns nil for a namespace of the
  program and throws `java.io.FileNotFoundException` with the JVM's
  `Could not locate ...` message for any other, instead of failing the build
  with E0101 (#1288). Under `run`, `require` of a namespace that no source root
  holds and the interpreter does not provide throws the same exception
  instead of returning nil. `java.io.FileNotFoundException` is a registered
  host class.
- At build time and under `run`, `clojure.java.io/resource` also finds files
  in the `--source-path` roots, after the `--resource-path` ones, as the JVM
  classpath holds the source directories (#1228). cljfmt's `read-resource`
  now reads its indent files without `--resource-path`.
- `defn` and `defn-` with `^:dynamic` or `^{:dynamic true}` define dynamic
  Vars in compiled code that `binding` rebinds for calls from other
  functions, as math.combinatorics binds a memoized `defn-` (#875).
- A later top-level `def`, `defn` or `defn-` of a name in compiled code
  replaces its root, and functions defined before see the new value, instead
  of failing with E0113 or an internal E0120 duplicate definition (#1275). A
  `defn` of a name defined more than once compiles as a `def` of a function,
  so its calls go through the Var. state-flow now stops at `.setMacro` of a
  Var that holds another macro's Var (#1308).
- `extend` with method maps computed at run time (`merge`, `assoc`, a Var),
  and `extend` inside a function, register their methods when they run in
  compiled code, as the JVM does; a method the map lacks throws the JVM's
  `No implementation of method` IllegalArgumentException (#1274). loom now
  builds and runs.
- In the bootstrap interpreter, a macro that another namespace defines under
  a core macro's name, such as loom's `loom.cljs/extend`, no longer captures
  the core macro in namespaces that do not refer it (#1307).
- The bootstrap interpreter reads a `deftype` field marked
  `^:unsynchronized-mutable` or `^:volatile-mutable` from the instance at
  each use and `set!` replaces it, as compiled code and the JVM do (#1306).
- `definterface` works in compiled code and the bootstrap interpreter as a
  protocol whose method functions have hidden names, so `update` or `range`
  methods shadow nothing; `deftype`, `defrecord` and `extend-type` implement
  it and `(.m x)` calls it by hint or by its unique method name (#1273). The
  interpreter also reifies it. data.json and data.int-map now stop past
  `definterface` (#1294, #876).
- Hierarchies exist in compiled code and the bootstrap interpreter, from one
  definition in the compiled core: `make-hierarchy`, `derive`, `underive`,
  `isa?` (with vectors item by item), `parents`, `ancestors` and
  `descendants`, including the JVM's cyclic derivation error (#1272). A
  multimethod call without an exact or class method dispatches by `isa?` of
  the global hierarchy or of the `:hierarchy` option, and `prefer-method` on
  a named multimethod breaks ties, as the JVM's MultiFn chooses. The native
  runtime asks the compiled core's isa hook (`cljn_set_multi_isa_hook`) only
  on that slow path, and only once a hierarchy exists, so other dispatch does
  not change. In the interpreter, `isa?` of classes knows only the host
  registry's superclasses (#1305). `derive` asserts namespaced keywords, as
  the JVM does, so the `hierarchy-dispatch` case now derives `::dog` and runs
  active against the JVM oracle. regal now stops at a `defmethod` with
  destructured parameters (#421).
- Compiled code gains `unchecked-add-int`, `unchecked-subtract-int`,
  `unchecked-multiply-int`, `unchecked-negate-int`, `unchecked-dec-int`,
  `unchecked-divide-int` and `unchecked-remainder-int`, which coerce with
  `int` and wrap around 32 bits, `num`, `clojure.walk/keywordize-keys` and
  `Integer/numberOfLeadingZeros` (#1271); results are Longs, where the JVM
  gives Integers. The interpreter's `(num nil)` returns nil, as on the JVM.
  inflections now compiles and runs; math.numeric-tower stops at
  BigDecimal `.setScale` (#1304) and instaparse at its `deftype` with
  collection interfaces (#876).
- The static fields of `javax.xml.stream.XMLStreamConstants` read in macro
  bodies, `run` and compiled code, as Longs where the JVM gives Integers,
  and `instance?` of `clojure.lang.MapEntry`, `IMapEntry` and
  `java.util.Map$Entry` in the interpreter is true for map entries (#1270),
  as data.xml's `static-case` and core.logic's pattern compiler ask. An
  interpreter map entry is a `[key value]` vector, so any two-item vector
  passes, unlike the JVM. data.xml now stops at `definline` (#1303),
  core.logic at `definterface` (#1273).
- `clojure.lang.Compiler/specials` is the map of the 24 special form symbols
  of Clojure 1.12.5, each mapped to nil, in macro bodies, `run` and compiled
  code, and a top-level `(.setMacro #'f)` makes the function `f` of `&form`
  and `&env` a macro for the forms that follow (#1269). tools.macro now loads
  and algo.monads runs under `run` as on the JVM; compiled, both stop at
  `macroexpand-1` at run time (#1297). In compiled code `.setMacro` only
  returns nil, as Var metadata is not native (#920). A `:use` `:only` or
  `:require` `:refer` option written as a list refers its names for
  syntax-quote as a vector does, and `not-every?` exists.
- In a macro body, `(var and)`, `#'when` and `resolve` of a core macro give
  its `clojure.core` Var, with `:macro true` in its metadata (#1268), as
  midje's `chatty-checker` asks; they used to fail with `var não
  encontrada: and`. The Var is unbound, where the JVM's root is the macro
  function; compiled `#'and` stays E0100 (#1301). `clojure.core/mk-am`,
  which core.rrb-vector calls, is not offered: the library needs the JVM's
  vector internals (#1302).
- A macro body can build and use instances of the project's `deftype` and
  `defrecord` (#1267): `(T. args)`, `(new T args)`, `->T` and `map->T`,
  field reads with `.-f`, `.f` and keywords, and the inline protocol
  methods, whose bodies see the fields. A record is a map that prints as
  `#ns.T{...}`, equals only a record of its class, and keeps its class
  through `assoc`, `with-meta`, collections and `clojure.walk`; `type`,
  `class` and `instance?` know the declared classes and the interfaces of
  the protocols a type implements inline, and `(.m x args)` calls such a
  protocol method. `extend-type` and `extend-protocol` accept the short
  name of a declared type, a protocol interface, the abstract classes
  `APersistentMap`, `APersistentVector` and `APersistentSet`, and the
  native names `Vector`, `Map`, `List`… that compiled code accepts.
  Interface sections are ignored and fields are immutable. With the rest
  of this group, 26 parity baseline cases move from bootstrap-gap to
  agree (393 → 424 agree, none lost). specter now stops at its Java class
  `MutableCell` (#1299), schema at compiled-code gaps (#1300).
- `record?` and the Var methods `.isBound`, `.hasRoot` and `.getRawRoot`
  work in macro bodies, and the methods in compiled code too (#1266), as
  meander, gloss and xforms ask; a macro body also sees the unbound Vars of
  an earlier `declare`. Compiled `#'x` of a name that is only declared
  stays E0100 (#1298); during a `binding`, compiled `.getRawRoot` gives the
  bound value, where the JVM gives the root.
- `macroexpand-1` and `macroexpand` in a macro body return the form itself,
  `identical?` to it, when nothing expands (#1265), so the fixed-point loops
  of tools.macro and algo.monads terminate; they used to return a copy and
  loop until memory ran out. Run-time `macroexpand-1` in compiled code stays
  E0101 (#1297).
- A namespace that excludes `clojure.core/fn`, as `schema.core` does to
  define its own `fn` macro, can define macros, functions, protocol methods
  and multimethods (#1296): the forms the macro expander and the build-time
  interpreter generate name `clojure.core/fn`, where a `defmacro` used to
  fail with E0130 `símbolo não resolvido: fn`.
- `resolve` with an environment, `(resolve &env sym)`, works in macro bodies
  (#1264): a local of the map resolves to nil, as on the JVM, where it used
  to fail with E0130 `resolve requer 1 argumento` (schema).
- `extend-type`, `extend-protocol` and `extend` accept the JDK classes that
  clojure.data.json extends its `JSONWriter` over (#1260): `Double`,
  `clojure.lang.Ratio`, `clojure.lang.BigInt`, `java.math.BigInteger`,
  `java.math.BigDecimal`, `java.util.UUID` and `java.util.Date` dispatch on
  their native values, `clojure.lang.Named`, `java.lang.CharSequence` and
  `java.util.Collection` on every native type that implements them, and an
  extension of `Short`, `Float`, `AtomicInteger`, `java.time.Instant` or
  `java.sql.Date`, which no native value belongs to, compiles to nothing.
  They used to stop the build with E0100. Doubles have their own protocol
  dispatch key, so an `Object` extension still covers them.
- `String/valueOf`, `Double/valueOf` and `.isInfinite` of one value, and
  `java.util.Arrays/copyOfRange`, compile and run as on the JVM (#1259), with
  the JVM's NullPointerException, NumberFormatException,
  IllegalArgumentException and ArrayIndexOutOfBoundsException messages; they
  used to be E0141. slingshot's throw context copies its stack with
  `copyOfRange`. In the bootstrap interpreter, `Double/parseDouble` and
  `Double/valueOf` read decimal text without BigDecimal, `float?`, `double?`
  and `bytes?` exist, a comparison with NaN is false instead of an error,
  and `to-array` sees the JVM bridge disabled; native
  arrays there still wait for the host values of #1280.
- A top-level `(alias 'c 'clojure.core)` call names its namespace for the
  later forms in compiled code and in macro bodies (#1255), as
  clojure.spec.alpha writes `c/and` and `c/fn`: the analyzer and the build's
  macro interpreter read it, where `c/inc` used to be E0101 and `c/and` in a
  macro E0130. In the build-time interpreter, a core function no longer sees
  the `:refer-clojure :exclude` list or the same-named macros of the
  namespace that calls it, and `symbol` of a Var or keyword names it, as in
  Clojure 1.10+. The spec.alpha build now gets past `alpha.clj` and stops at
  the run-time `require` of `gen/alpha.clj` (#1288).
- An `:as` inside a `:use` libspec, `(:use [lib :as m])`, declares the alias
  for `m/name` and `::m/k`, and `:use … :only` refers its names to the reader,
  as on the JVM (#1256). core.match's `clojure.core.match.array` used to stop
  with E0024 at `::m/array`.
- `resolve` in a macro body returns the class of a record or type the
  namespace defines (`defrecord`, `deftype`), of an `:import` and of a known
  JDK class, as the qualified name symbol compiled code uses, and `class?`
  recognizes that value (#1258). It resolves in the namespace that expands
  the call, also in a helper of a third namespace that the macro calls, as
  `resolve` reads `*ns*` on the JVM (#1259). slingshot's `try+` can tell a
  class selector from a function this way; it used to treat a record as a
  function (E0101). Its `throw+` still fails at run time on the empty stack
  trace (#1292).
- A macro body that binds, `set!`s or takes the `var` of a dynamic Var of
  its own namespace works while another namespace expands it, as core.match's
  `match` binds `*line*` (#1257): the build-time interpreter resolves those
  forms in the namespace the function was defined in, as the JVM does when it
  compiles them, where it used to fail with E0130 `binding: var não
  encontrada`. `clojure-native run` behaves the same.
- `compare`, `sort` and the sorted collections of compiled programs order
  text as the JVM does (#1243). Strings compare by UTF-16 code units and
  return `String.compareTo`'s value (`(compare "a" "c")` is `-2`, and `"😀"`
  sorts before `"\uFFFF"`). Keywords and symbols compare by namespace first,
  then by name, as `Symbol.compareTo` does, and chars by the difference of
  their code points.
- `macroexpand-1` of `case` with ratio, BigInt and BigDecimal constants
  prints the JVM's `case*` table (#1251). Each constant is normalized as the
  JVM reads it (`2/4` as `1/2`, `4/2` as `2`, `1e3M` as `1E+3M`) and hashed
  with `Ratio`, `BigInt` and `BigDecimal.hashCode`. A BigInt in the int range
  joins an `:int` table. `1` and `1N`, or `1.0M` and `1.00M`, are duplicate
  constants (E0117). `areduce` and `amap` expand to the JVM's `let`, `loop`
  and `a#`/`l#` locals, `areduce` stepping with the new `unchecked-inc-int`.
  In a macro body, `macroexpand-1` returns `case*` and `letfn*` unchanged,
  and it now expands `areduce` and `amap`. A BigDecimal of another scale still
  matches a `case` constant that the JVM's hash dispatch misses (#1262).
- Macro helpers can dispatch through protocols at build time (#1224):
  `defprotocol`, `extend-protocol`, `extend-type`, `extend` with a literal
  type, `reify` and `satisfies?` work in the build-time interpreter, which
  picks the reified method, then the most specific extended type other than
  `Object` (a subclass before its superclass, else the type extended last),
  then `Object`, and throws the JVM's `No implementation of
  method` error otherwise. A reified value is a map there. The interpreter
  also gains the string methods `.length`, `.substring`, `.charAt`,
  `.indexOf` and seven more, `.getMessage`, transients (`transient`,
  `conj!`, `assoc!`, `persistent!` and the other bang operations, over
  persistent values; `transient` drops the metadata and `pop` of a vector
  keeps it), `subvec`, `pop` and `clojure.string/capitalize`. A
  helper resolved in a macro namespace and passed back to its own namespace
  runs there directly, instead of failing with `chamada reentrante` (#1193).
  camel-snake-kebab's `defconversion` now expands; its build stops at
  `String/valueOf` in compiled code (#248). `b.macros.protocol_helpers`
  covers it; a `reify` of a protocol in compiled code is still E0100 (#540).
  The macro-body conformance build now runs in the case's prepared work
  directory, and the parity baseline records 232 agreeing cases (220 before).
- The build-time interpreter has first-class Vars (#1194): `(var x)`,
  `#'x`, `def`, `resolve`, `ns-resolve` and `requiring-resolve` return one
  interned Var per `ns/name`, which prints `#'ns/name`, is `identical?` to
  itself, carries `{:ns ns :name name}` metadata with the name's metadata
  and docstring, and supports `deref`, `var-get`, `var?`, `bound?`,
  `alter-var-root` and calls. `find-ns` and `the-ns` return namespace
  objects. `resolve` follows `(:refer-clojure :exclude/:rename)`, which the
  analyzer and the interpreter now read through the shared ns grammar.
  `(var x)` returned the value and `resolve` the value or a symbol before.
  The parity baseline records 238 agreeing cases.
- The build-time interpreter has thread bindings of Vars (#1195):
  `binding`, `with-bindings`, `with-bindings*`, `with-local-vars` and
  `push-thread-bindings`/`pop-thread-bindings` bind the Var, so `deref`,
  `var-get`, a call of the Var, `set!`, `var-set` and `thread-bound?` see
  the binding, and it ends with its form, also when the body throws.
  Binding a Var that is not `^:dynamic` throws `IllegalStateException`, as
  on the JVM. A `def` without an init leaves a new Var unbound and keeps a
  bound one's root (it stored nil before). `print`, `println`, `pr`, `prn`
  and `newline` write to `*out*`, so binding it to `*err*` or to a
  `cljn.io/string-writer` redirects them, and `clojure-native run` writes
  `*err*` to standard error; `with-out-str` binds `*out*`, and `flush` and
  `*flush-on-newline*` exist. The parity baseline records 252 agreeing
  cases. `b.macros.expansion_dynamic_bindings` covers `binding`,
  `with-bindings`, `set!` and restoration after a caught exception in macro
  bodies, completing #921's `try`/`binding` support.
- Build-time values keep their metadata as on the JVM (#1196): `conj`,
  `assoc`, `dissoc`, `disj`, `empty`, `pop`, `into` and `update` keep the
  collection's metadata, a value given metadata is no longer `identical?` to
  the original, `^{...}` on a vector, map or set literal is evaluated
  (`^{:tag t} [1]` holds `t`'s value), and atoms carry metadata from
  `(atom x :meta m)`, replaced by `reset-meta!` and `alter-meta!`, which also
  work on Vars. `peek` is available, and `(pop nil)` is nil. The parity
  baseline records 255 agreeing cases.
- The build-time interpreter has the reference functions of ADR-0030 AD8
  (#1237): `compare-and-set!` (by identity), `swap-vals!`, `reset-vals!`,
  `add-watch`/`remove-watch` with notification after every change, volatiles
  (`volatile!`, `vswap!`, `vreset!`, `volatile?`), `delay`, `force`,
  `delay?`, `realized?`, `memoize`, and `future`, `future-call`, `future?`
  and `future-done?`, whose body runs in the calling thread. An atom rejects
  `:validator`. core.async channels and `go` remain a bootstrap gap (#1247).
  The parity baseline records 258 agreeing cases, and the macro-body cases
  `var_get`, `var_alter_root` and `coll_vector_stack` no longer expect a
  bootstrap failure.
- The build-time interpreter loads a first tranche of the compiled core
  (#1197): `get-in`, `assoc-in`, `update-in`, `merge-with`, `select-keys`,
  `find`, `frequencies`, `group-by`, `zipmap`, `reduce-kv`, `every-pred`,
  `some-fn`, `fnil`, `max-key`, `min-key`, `simple-symbol?`,
  `simple-keyword?`, `qualified-symbol?`, `qualified-keyword?`,
  `split-with`, `mapv` and `rseq` are evaluated from `core_compiled.clj`
  with the helpers they need, replacing the interpreter's own copies of
  `group-by`, `zipmap`, `mapv` and `qualified-symbol?`. An interpreted
  function now resolves unqualified names in the namespace that created it,
  through that namespace's referrals and `clojure.core` before the name
  another namespace defined last, so a core function keeps calling
  `clojure.core/reduce` after a namespace defines its own `reduce`. `some`
  returns the predicate's value rather than the item, `=` on functions
  compares identity (`(= f f)` was false), and `interleave` accepts any
  number of collections. The macro-body cases `coll_contains_find`,
  `coll_merge_select_keys`, `coll_nested_paths` and
  `seq_group_by_frequencies` no longer expect a bootstrap failure, and the
  parity baseline records 274 agreeing cases. A `build` takes as long as
  before (+0.3% for a one-line program, +1.2% for a macro-body program,
  medians of seven alternating runs); `run` and `eval` start about 11 ms
  later, because they read the compiled core to select the tranche.
- The build-time interpreter has lazy sequences (#1198): `lazy-seq` and
  `lazy-cat` expand through the shared engine, a lazy seq runs its body
  once, when a consumer first reads it, and keeps the result (a body that
  throws runs again on the next read), and `cons` and `conj` onto a lazy
  seq leave it pending. `first`, `rest`, `next`, `seq`, `empty?` and `nth`
  realize only the cells they reach, so `(take 5 (iterate inc 0))`,
  `(repeat x)`, `cycle` and `(nth (iterate f x) n)` work, and `next` of
  `iterate` does not compute the next item, as on the JVM. Printing, `=`
  and `hash` realize nested lazy seqs; map and set constructors realize
  their keys and items, not their values. `realized?`, `seq?`, `coll?`,
  `sequential?`, `instance?` and protocol dispatch know `clojure.lang.LazySeq`
  (an extension of it beats one of `clojure.lang.ISeq`). `map`, `remove`,
  `take`, `drop`, `take-while`, `drop-while`, `mapcat`, `interleave`,
  `keep`, `keep-indexed`, `distinct`, `take-nth`, `interpose`,
  `map-indexed`, `dedupe`, `reductions`, `cycle`, `partition-all`,
  `butlast`, `drop-last`, `nthrest`, `nthnext`, `doall`, `dorun`,
  `repeatedly`, `some` and `every?` now come from the compiled core,
  replacing the interpreter's eager copies; `filter`, `iterate` and `repeat`
  are lazy interpreter definitions, since the compiled ones use runtime
  objects. Seqs are not chunked, as in compiled code. `clojure-native eval`
  realizes the value it prints. The macro-body cases `seq_iterate`
  and `seq_lazy_fibonacci` no longer expect a bootstrap failure, and the
  parity baseline records 284 agreeing cases.
- The build-time interpreter runs the compiled core's reductions and
  transducers (#1199): `reduce`, `reduced`, `reduced?`, `ensure-reduced`,
  `unreduced`, `into`, `completing`, `transduce`, `sequence`, `eduction`,
  `cat`, `concat` and `range` come from `core_compiled.clj`, so a step that
  returns `reduced` stops a fold and `deref` unwraps it. The interpreter
  gains host objects, the values the compiled core builds with
  `__cljn-host-object`. `for` and `doseq` expand through the shared engine,
  so `for` is lazy, `(take 3 (for [x (range)] x))` ends, and a
  `(fn name ...)` sees itself under `name`, while a `defn` reaches itself
  through its Var, as on the JVM. `identical?` compares host objects, lazy
  seqs and delays by identity. `cons` and `conj` keep the metadata of the
  items they add, and a macro's expansion is realized, metadata included,
  before it becomes a form, so a symbol a macro annotates with a
  syntax-quoted `:test` keeps it. The macro-body cases `seq_transducers` and
  `seq_infinite_range` agree on the JVM, AOT and the bootstrap engine, and
  the parity baseline records 294 agreeing cases.
  The remaining transducer arities (#1248), `replace`, `halt-when` and
  `random-sample` (#1249) and the embedded namespaces `run` does not load
  (#1250) are tracked separately.
- `into` has the JVM's arities (#882): `(into)` is `[]`, `(into to)` is
  `to`, and `(into to xform from)` applies a transducer; the result keeps the
  metadata of `to`.
- The `cat` transducer and `(mapcat f)` (#883) concatenate inner
  collections and stop inside one on `reduced`, as the JVM's
  `preserving-reduced` does.
- `sequence` and `eduction` (#885): `(sequence coll)` is a seq of `coll`, or
  `()`, and `(sequence xform coll & colls)` the lazy seq of what the
  transducer produces, which reads one input at a time (the JVM reads 32)
  and completes once. `eduction` returns a `clojure.core.Eduction` that
  `reduce`, `into`, `seq` and printing traverse afresh at each use; it is
  sequential, not a seq, and `count` of it throws, as on the JVM. `reduce`
  of an eduction without an initial value throws `:unsupported-host-call`,
  where the JVM throws ClassCastException.
- The numeric contract of the two engines is written down in
  `specs/NUMERIC_CONTRACT.md` (#1200): result classes of `+ - * /` over
  Long, Double, Ratio, BigInt and BigDecimal, Long overflow, the promoting and
  unchecked operators, integer division and mixed equality, each row with
  the engines that follow the JVM and the issue that owns a divergence
  (#619, #939, #940, #958, #1252, #1253, #1254). The cases
  `b.arithmetic.numeric_promotion_matrix`,
  `b.arithmetic.numeric_overflow_exceptions` and
  `b.arithmetic.numeric_tower_matrix` measure it. The build-time interpreter
  gains `unchecked-add`, `unchecked-subtract`, `unchecked-multiply`,
  `unchecked-dec`, `unchecked-negate` and `integer?`; its `quot`, `rem` and
  `mod` take BigInts, `mod` takes the sign of the divisor (`(mod 7 -2)` was
  1, now -1), and `(quot Long/MIN_VALUE -1)` is Long/MIN_VALUE instead of a
  panic.
- An unqualified special form in operator position (`def`, `if`, `do`,
  `let*`, `fn*`, ...) stays the special form when the namespace defines a
  macro of the same name, which is reached qualified (`ns/def`), as on the
  JVM (#927). A `(def ...)` before a `(defmacro def ...)` no longer fails with
  E0134, and one after it no longer calls the macro, so clojure.spec.alpha
  and schema get past their `def` macros (spec.alpha now stops at its
  top-level `(alias 'c 'clojure.core)`, #1255). The case
  `b.special_forms.shadowed_special_forms` covers it.
- `case` rejects a test constant that two clauses test, also inside a list
  test, with E0117 at the repeated constant, as the JVM's `Duplicate case
  test constant` at expansion (#1202); it used to keep the first clause.
  The case `b.control_flow.case_duplicate_constant_error` covers it.
- A record is a map in compiled code, as `IPersistentMap` on the JVM
  (#1231): `map?` and `(instance? java.util.Map r)`, `Associative`,
  `Counted`, `IObj` and the other interfaces every JVM record implements
  are true for it, `(conj r [k v])` and `(conj r m)` return a record instead
  of throwing ClassCastException, and `clojure.walk/stringify-keys`,
  `clojure.template` and `clojure.data/diff` treat records as maps without
  a `record?` special case. `(empty r)` stays nil, where the JVM throws.
  The case `b.records_protocols.records_are_maps` covers it.
- `hash` follows the JVM's `Util/hasheq` in both engines (#1201): compiled
  BigDecimals hash as `stripTrailingZeros().hashCode()` (`(hash 1.5M)` was
  1427, now 466), and the build-time interpreter gains `hash` with the
  Murmur3 values of nil, booleans, longs, BigInts, doubles, characters,
  strings, symbols, keywords, lists, vectors, maps, sets and seqs. Its sets
  hold their items in the JVM hash order, so `#{1 2 3}` prints `#{1 3 2}`;
  map and set literals whose keys are `=` at run time throw
  `IllegalArgumentException` `Duplicate key: k`; and `(keyword "a/b")`,
  `(keyword 'a/b)` and `(keyword "a" "b")` keep the namespace. The case
  `b.collections.equality_hash_contract` checks that `=` values hash alike.
- `macroexpand-1` of `case`, `letfn`, `declare`, `dotimes` and the macros
  that bind generated locals returns the Clojure 1.12.5 form (#1232):
  `case` expands to `(let [G__N e] (case* G__N shift mask default imap
  switch-type test-type skip-check?))` with the JVM's dispatch table (the
  `hashCode` of each constant, the same shift, mask and collision `condp`),
  `letfn` to `letfn*` over named `fn`s, `(declare a b)` to `(do (def a)
  (def b))`, and `dotimes` steps with `unchecked-inc`. Generated locals are
  named as on the JVM: `G__N` (`case`, `doto`, `cond->`, `some->`),
  `pred__N`/`expr__N` (`condp`), `vec__N`, `map__N` and `p__N`
  (destructuring), and `stem__N__auto__` for auto-gensyms. `case` and `condp`
  without a matching clause throw `java.lang.IllegalArgumentException` with
  the JVM's message instead of an `ex-info`. A `case` constant whose JVM hash
  is not reproduced (a ratio, a BigInt, a regex) keeps the linear `=`
  chain. `unchecked-inc` is a primitive with the fixnum fast path of `inc`,
  so `dotimes` loops keep their speed, and the build-time interpreter
  defines it. The case `b.macros.macroexpand_core_macro_forms` covers 44
  calls.
- `(range)` is infinite in the build-time interpreter too (#1222), and
  `(mapcat f)` returns a transducer there; consumers of a prefix of
  `(range)`, `(repeat x)` and lazy `mapcat` or `sequence` over them end.
- `clojure-native run` loads the namespaces a script requires (#1193): an
  `ns` or `require` of a namespace found under a `--source-path` root or the
  script's own directory (`app/text_util.clj` or `.cljc`) evaluates that file
  once, in its namespace, and the script reads `::alias/kw` with its `ns`
  aliases. A namespace without a file is still not an error. The analyzer
  now parses `:require`/`:use` libspecs, `:rename` included, through the
  grammar the interpreter and the CLI share, which also takes over the
  CLI's prefix-list flattening, so the interpreter accepts `[clojure [set
  :as set]]` and `:rename {dec minus-one}`. The interpreter gains `alias`,
  and stores each definition under `ns/name` as well, so `t/twice` reaches
  `app.text/twice` after another namespace defines `twice`. Unqualified
  references still read the flat table, where the namespace that defines a
  name last owns it. The parity baseline records 233 agreeing cases.
- The conformance runner no longer reports a setup failure when a program
  exits without reading all of its declared stdin; the closed pipe made the
  phase of `b.io.input.stdin_invalid_utf8` in the macro-body context depend
  on timing.
- Macro bodies and the helpers they call can read project files at build
  time (#1228): `slurp` reads a path or a `file:` URL as UTF-8 text, and
  `clojure.java.io/resource` searches the `--resource-path` roots, first root
  first, returning a `file:` URL string, or nil for a missing, absolute or
  `..` name. cljfmt's `(comp read-string slurp io/resource)` failed with
  `símbolo não resolvido: slurp`. The build-time interpreter has no
  `java.net.URL` values, so the URL prints as a string.
- A build-time `resolve` or `ns-resolve` finds the `clojure.core` functions
  only the compiled core defines, such as `hash-unordered-coll`, so the
  `compile-if` of clojure.data.priority-map picks the branch it picks on the
  JVM (#874); it returned nil. The result stands for the Var as a qualified
  symbol, since the build-time interpreter has no Var objects. Every
  build-time interpreter now comes from one `BuildSession` (#1193), which
  shares the generated-name counter and the compiled core's public names.
  `b.macros.expansion_resolve_compiled_core` covers it.
- Macro bodies and the helpers they call destructure with the compiled
  pipeline's own expansion (#1150): `loop` accepts binding patterns, which
  failed with `loop: binding deve ser símbolo`; `:or` defaults are evaluated
  as on the JVM; qualified `:x/keys` work; and `(get m k default)` returns
  nil for a key present with a nil value. Compiled code gains `:syms`, which
  failed with E0100. `b.macros.macro_body_destructuring` covers it.
- A local or parameter that shadows a user macro in operator position is
  called instead of expanded, and a macro's `&env` maps the locals visible at
  its call site to `nil`, or is `nil` at the top level, as on the JVM (#1152).
  `&env` was always nil. `b.macros.local_shadows_user_macro` is active and
  `b.macros.macro_env_visible_locals` covers `&env`.
- `macroexpand-1` of a shared core macro in a macro body returns the form the
  JVM's macro returns (#1153): `and`, `or` and `doto` bind with
  `clojure.core/let`, `cond` recurs on `clojure.core/cond`, `if-not` tests
  `clojure.core/not`, `when-let` uses `when`, and `fn` of simple parameters is
  `fn*`. `macroexpand-1` and `macroexpand` are also values, for `map` or
  `comp`, and the build-time `clojure.walk` has `macroexpand-all`.
  `b.macros.macroexpand_core_macro_shape` is active and
  `b.macros.macroexpand_core_macro_forms` covers 25 forms; #1232 aligns `case`,
  `letfn`, `declare` and generated names.
- Macro bodies and helpers resolve core macro heads against their locals
  (#1151): a local or parameter named like a core macro, such as `when` or
  `->`, is called instead of expanded, as on the JVM. The interpreter expands
  `when`, `cond`, `and`, `or`, the threading macros, `if-let`, `condp`,
  `case`, `dotimes`, `while`, `letfn` and the other shared core macros with
  the compiled pipeline's own expanders; `for` and `doseq` keep their
  interpreter expansion until it has lazy sequences and `reduced`
  (#1198, #1199). `b.macros.macro_body_local_shadows_core_macro` is active.
- `(.setStackTrace e frames)` compiles on native exceptions (#1230), as
  slingshot uses it; it failed with E0141 `membro do host não suportado`.
  It returns nil and discards the frames, since `.getStackTrace` stays
  empty. `b.exceptions.stack_trace_accessors` covers it.

- Macro bodies, and the helpers they call while they expand, can call
  `disj`, `format`, `partition-by` and `tree-seq` (#1221), as core.logic,
  algo.monads, slingshot and state-flow do; each failed with E0130
  `símbolo não resolvido`. `format` covers the `java.util.Formatter` flags,
  width, precision and the `s S d x X o f e E c b B n %` conversions.
  `b.macros.macro_body_collection_helpers` covers it.
- Macro bodies read `*warn-on-reflection*`, `*unchecked-math*` and `*assert*`
  and can `set!` them, as gloss and camel-snake-kebab do (#1223); `set!`
  failed with E0130. `set!` of a user dynamic Var works inside its `binding`
  and otherwise throws the JVM's `Can't change/establish root binding`
  message. `b.macros.macro_body_compiler_vars` covers it.
- Macro bodies can call `map` and `mapv` over several collections, `set`,
  `number?`, `ns-aliases` and the `clojure.walk` functions through an alias
  (#1227), as algo.monads, core.logic, meander and state-flow do; they failed
  with E0130. `b.macros.macro_body_walk_and_seq_helpers` covers it.
- A macro body, and a helper function it calls while it expands, can use
  `case`, as meander, state-flow and camel-snake-kebab do; the expansion
  failed with E0130 `símbolo não resolvido: case` (#1220). The interpreter
  now takes `case` from the compiled pipeline's shared expander
  (`clojure_expand::macros`), so both engines expand it to the same form:
  constants, lists of constants, strings and `nil` match with `=`, and a
  value without a clause throws `No matching clause: <value>`.
  `b.macros.macro_body_case` covers it.
- A local, a parameter, a named `fn`, a destructured name, a `loop`,
  `letfn` or `for` binding, a record field or a method parameter named like a
  core macro (`when`, `->`, `and`, `cond`, ...) or a core function the
  compiler recognizes (`dissoc`, `satisfies?`, `binding`, ...) shadows it in
  operator position, as on the JVM (#1147); the call ran the macro and
  printed another value or failed to build. So do a namespace's
  `(:refer-clojure :exclude ..)` and its own definitions, from their position
  on, and `(:refer-clojure :rename ..)` of a core macro works under the new
  name, where it failed with E0101. Special forms are never shadowed.
  `b.macros.local_shadows_core_macro` and
  `b.macros.namespace_shadows_core_macro` cover it; three `xfail` cases record
  the shadowing that user macros, macro bodies and `macroexpand-1` still miss
  (#1145, #1151–#1153).
- Map entries are `clojure.lang.MapEntry` values, distinct from vectors
  (#1116). The entries that `seq`, `first`, `find`, sorted maps, records,
  `group-by`, `reverse` and `(MapEntry. k v)` produce have type key 1027, so
  `extend-type` and `extend-protocol` on `java.util.Map$Entry`,
  `clojure.lang.IMapEntry`, `AMapEntry` or `MapEntry` dispatch on them before
  the vector implementation, where the build failed with E0100; `class`
  reports `clojure.lang.MapEntry`, and `map-entry?` and `instance?` reject a
  literal two-item vector, which they accepted. Entries still equal and hash
  as `[k v]`, and `conj`, `assoc`, `pop` or `into` return plain vectors.
  `b.records_protocols.map_entry_protocols` covers it.
- Hash sets and hash maps iterate, print and seq in the JVM's order (#1112).
  The HAMT now hashes numbers, characters, strings, keywords, symbols,
  booleans and nil with Clojure's hasheq, and its seqs follow the trie, nil
  first and equal hashes in insertion order; `keys`/`vals`/`seq` ran in the
  reverse of the printed order. Every set keeps that order, sets of at most
  eight members and literals included, where small sets kept insertion order.
  Map literals past eight pairs and every `hash-map` result are hash maps,
  where they kept insertion order, and `dissoc` keeps a hash map one,
  path-copying in O(log n) where it rebuilt the map and turned it back into
  an array map at eight entries. `c.clojure_core.hash_collection_order`
  covers it; `b.collections.sets` and
  `b.collections_transients.map_and_set_operations` are no longer declared
  divergences.
- `resolve`, `requiring-resolve` and `ns-resolve` return Vars, as on the JVM,
  and look an unqualified symbol up in the namespace where the call is
  compiled: its own definitions, then its refers and `:rename` names, then
  clojure.core without the `:refer-clojure :exclude` names; a qualified symbol
  resolves through the namespace's aliases (#1115). An unqualified symbol
  resolved only in clojure.core, so a definition of the namespace gave nil,
  and the result was the value. `ns-refers` and `ns-map` now apply
  `:refer-clojure :exclude` and `:rename`.
  `b.namespaces.resolve_current_namespace` covers it.
- A `defmacro` returned by another macro's expansion, as macrovich's
  `deftime` returns, defines the macro in a namespace that writes no
  `defmacro` of its own; it failed with E0130 `interpretador de macros
  indisponível: namespace sem tabela de macros` and no source position
  (#1125). `b.macros.defmacro_from_expansion` covers it.
- A macro whose expansion recurses without bound fails the build with E0130
  and `java.lang.StackOverflowError` at the macro call, as the JVM reports
  `Unexpected error (StackOverflowError) macroexpanding`, instead of aborting
  the compiler with a native stack overflow (#1126). A macro body can catch
  the error as `StackOverflowError`, `Error` or `Throwable`.
  `b.macros.macro_stack_overflow` covers it.
- Macro bodies can call functions of required `clojure.*` libraries that the
  interpreter does not embed, such as `clojure.tools.logging` or a project's
  `clojure.parity.helpers`; they failed with `símbolo não resolvido` (#1124).
  A macro namespace whose `:use` lists a prefix list before the helper library,
  as potemkin.types does, reaches the helper's functions too, and `:refer`,
  `:refer :all`, `:use` and `:use … :only` make the names of the interpreter's
  own `clojure.string` and `clojure.set` resolve unqualified.
  `b.macros.clojure_library_helpers` covers it.
- `read-string` of a namespaced map with a bare `:_` key, as `#:a{:_ 1}`, reads
  `{:a/_ 1}` as the JVM does; it read past the keyword text, which the runtime
  reader fuzzer reported as a heap-buffer-overflow in CI. The fuzzer seeds now
  include a namespaced map (#1119).
- `class` and `type` of a character return `java.lang.Character` instead of
  `java.lang.Object` (#1094), so multimethods dispatch on `Character` and the
  ClassCastException of `(/ 2 \a)` names the right class;
  `b.interop.character_class` and `c.clojure_core.numeric_cast_errors` cover
  it. Protocol dispatch on characters is unchanged.
- `ns` forms accept prefix lists in `:require` and `:use`, as
  `[clojure [set :as set] [string :as str]]` or `(clojure walk)` (#872),
  which failed with `namespace não encontrado no source-path: clojure`; a bare
  lib name with a period inside one is E0137, as on the JVM.
  `(:refer-clojure :exclude (update))` written as a list no longer counts as a
  call of a later `defmacro update` (E0134), and `:refer-clojure :rename`
  renames core functions (#871). In the build-time interpreter, `Math/pow` no
  longer calls a namespace's own `pow`, which overflowed the compiler's stack
  (#870). Fixtures `b.namespaces.require_prefix_lists`,
  `b.namespaces.require_prefix_list_period`,
  `b.namespaces.refer_clojure_exclude_list`,
  `b.namespaces.refer_clojure_only_rename_lists` and
  `b.macros.class_members_and_user_names` cover them.
- Run more of clojure.core while user macros expand at build time
  (#1070, #1071, #1072, #1073, #874), where these calls failed with
  `símbolo não resolvido`: `into`, `list*`, `merge`, `empty`, `key`, `val`,
  `flatten`, `group-by`, `clojure.set/union`, `difference` and
  `intersection`; `sequential?`, `instance?`, `class?`, `identical?`,
  `boolean` and `namespace`; `partial`, `comp`, `complement`, `map-indexed`,
  `filterv`, `drop-while`, `take-nth` and `ffirst`; `if-let`, `if-some`,
  `when-some`, `macroexpand-1`, `macroexpand` and `ns-resolve`; and `eval`,
  so `compile-if` of clojure.data.priority-map expands. Maps are now
  sequences of entries in the interpreter. The `b.macros.expansion_*`
  cases `collection_helpers`, `predicates`, `function_helpers`,
  `conditional_bindings` and `eval_resolve` cover them.
- Bind `*ns*` to the namespace whose top-level forms are running (#1087),
  where it was always `user` at run time; each `ns` form sets it, as `in-ns`
  does while the JVM loads a file, so `(run-tests)` without arguments runs
  that namespace as on the JVM. `c.clojure_test.run_tests_current_namespace`
  covers it.
- Evaluate every argument of `print`, `println`, `pr` and `prn` before
  printing (#1086), where a later argument's output appeared in the middle of
  the line. `c.clojure_core.print_evaluates_arguments_first` covers it.
- Report the JVM class of native character readers (#1085): `*in*` is a
  `clojure.lang.LineNumberingPushbackReader`, `clojure.java.io/reader` a
  `java.io.BufferedReader` and `InputStreamReader.` an
  `java.io.InputStreamReader`, for `class`, `instance?` and protocol dispatch,
  where they were `java.lang.Object`; `extend-type java.io.BufferedReader` and
  `java.io.InputStreamReader` compile. `c.clojure_core.reader_jvm_classes`
  covers it.
- Keep one entry per key in `hash-map` and `hash-set` when keys are equal
  only at run time, the last value winning, and throw the JVM's
  IllegalArgumentException `Duplicate key: k` from such a map or set literal
  (#1082), where the map kept both pairs and the literal built it silently.
  Literals whose keys are distinct constants, such as keyword keys, skip the
  check. `c.clojure_core.runtime_duplicate_keys` covers it.
- Return a seq from `drop`, `()` when nothing remains, where it returned a
  string, vector or nil unchanged; truncate a fractional count in
  `(repeat n x)` and accept a fractional or non-positive `take-nth` step as
  the JVM does; and `conj` a later nil onto a seq or vector accumulator in
  `merge` (#1060). `list?` and `ex-data` of a map still differ (#1109, #1110).
  `c.clojure_core.drop_repeat_take_nth_merge_values` covers it.
- Throw the JVM's catchable `clojure.lang.ArityException` from a run-time call
  that no arity accepts (#1064), where the process exited with
  `erro: aridade errada`. It is an `IllegalArgumentException` whose message
  names the defn (`Wrong number of args (1) passed to: user/f`), a called
  keyword, or the class of a called map, set, vector or symbol, as on the JVM;
  `catch clojure.lang.ArityException` compiles instead of failing with E0140.
  `b.exceptions.arity_exception` covers it.
- Throw a catchable `java.lang.StackOverflowError` from unbounded recursion in
  compiled code (#1100), where the process died with SIGSEGV. The entry of
  every generated function checks the native stack against a limit derived
  from `RLIMIT_STACK`; `catch StackOverflowError`, `VirtualMachineError`,
  `Error` and `Throwable` select the error, `catch Exception` does not,
  `finally` runs and the program can recurse again. Recursion inside the C
  runtime, such as printing a deeply nested value, now exits 1 with
  `erro: java.lang.StackOverflowError: estouro da pilha nativa dentro do runtime`
  instead of a raw SIGSEGV; that path is not catchable. The guard reads
  `/proc/self/maps` once at startup without stdio, so a program's resident
  size does not grow. `b.exceptions.stack_overflow_catchable` covers it.
- Throw the JVM's IllegalArgumentException `No value supplied for key: k` from
  `hash-map` and `array-map` when a key has no value (#1102), where `array-map`
  paired it with nil and a direct `hash-map` call with an odd number of
  arguments failed to compile with E0105. rewrite-clj's `sexpr` of `{:a}` now
  throws as on the JVM. `c.clojure_core.odd_map_constructor_args` covers it.
- Give hash sets, sorted sets and non-empty lazy seqs metadata through
  `with-meta`, `vary-meta` and `meta` (#1101), where they used to drop it
  silently and `vary-meta` threw on a set. `conj` and `into` keep a set's
  metadata. A set of at most eight items becomes a hash set when it receives
  metadata, and a lazy seq becomes a cons cell over its unrealized rest. This
  fixes rewrite-clj's `sexpr` of `^:m #{...}`.
  `c.clojure_core.metadata_sets_and_seqs` covers it.
- A wrong receiver of `subs`, `keys`, `vals`, `dissoc`, `assoc`, `assoc-in`,
  `conj`, `conj!`, `assoc!`, `dissoc!`, `persistent!`, `symbol`, `keyword`,
  `name`, `namespace` or `char` throws the JVM's catchable ClassCastException,
  NullPointerException or IllegalArgumentException with its message instead of
  ending the process. `count` of a number, boolean, keyword or symbol throws
  UnsupportedOperationException, so `(subvec 1 0)` no longer returns `[]`;
  `find` and `select-keys` of a scalar or set throw IllegalArgumentException;
  `(keyword 1)` returns nil; `merge` onto a vector, seq or set `conj`s the map,
  as on the JVM; and a double bound of `subs` truncates (#1063).
- A `def` or `defn` whose name has `:test` metadata is a test that
  `clojure.test/run-tests` runs and counts, as on the JVM, including the ones a
  macro defines through `vary-meta`, such as test.check's `defspec`; the
  native `clojure.test` only knew `deftest` and `with-test`. In macro bodies,
  `list` and `vector` keep the metadata of their elements, so a symbol
  annotated with `vary-meta` keeps it inside a syntax-quoted form (#1093).
- Arithmetic (`+ - * /` and their `'` variants, `inc`, `dec`, `quot`, `rem`,
  `mod`), the comparisons, `min`, `max` and `==` given a non-number throw the
  JVM's catchable `ClassCastException` to `java.lang.Number`, with the JVM's
  message, or `NullPointerException` for nil; the process used to end with
  `argumento não-numérico em <op>`, and `==` threw an `ex-info`. `even?` and
  `odd?` of a non-integer, a double included, throw `IllegalArgumentException`
  `Argument must be an integer: n` instead of answering (#1062).
- `first`, `rest`, `seq`, `concat`, `reduce`, `into`, `map` and `apply` given a
  value that is not seqable throw the JVM's catchable `IllegalArgumentException`
  `Don't know how to create ISeq from: <class>`, and `nth` of a value that is
  neither indexed nor sequential its `UnsupportedOperationException`
  `nth not supported on this type: <class>`; the process used to end with
  `first: não é uma sequência`. `apply` also spreads a string, map, byte array
  or queue given as its last argument, which it used to treat as empty (#1061).
- Two namespaces may define a multimethod of the same name, as meander and
  zprint do, and a program may define its own `report` multimethod beside
  `clojure.test/report`; the build failed with E0120 `Duplicate definition of
  identifier`. A `defmethod` now reaches another namespace's multimethod only
  through `:refer`, an alias or the namespace name, as on the JVM (#1069).
- Macro bodies and their helpers can use `throw`, `try` with `catch` by class
  or superclass, and `finally` at expansion time, with exceptions built by
  `ex-info` or by the constructors of the common `java.lang` exception classes,
  read by `ex-message`, `ex-data` and `ex-cause`, as core.logic's `compile-when`
  and `clojure.test/are` do. An uncaught exception fails the expansion with
  its message (#921). Unit tests cover the exception values' printing and
  identity, which the coverage gate reported at 0%.
- At build time, `(def name "docstring" value)` in a macro's namespace binds
  `value`; it bound the docstring, so a macro helper read a string instead of
  the defined data (#1065).
- A protocol method without an implementation for the exact emulated JDK
  reader class uses the one of its nearest superclass, as on the JVM: an
  extension of `java.io.PushbackReader` reaches
  `clojure.lang.LineNumberingPushbackReader`, and `java.io.Reader`, now accepted
  by `extend-type`, `extend-protocol` and `extend`, reaches `StringReader` and
  `PushbackReader`. The exact class keeps precedence, and `isa?` knows the
  reader hierarchy (#1056).
- A macro body, and the helpers it calls, can call at expansion time the
  public functions of the namespaces its namespace requires, by alias,
  `:refer` or full name, including their own requires, as slingshot's `try+`
  and rewrite-clj's test macros do. A private function of another namespace
  fails with the JVM's `var: #'ns/name is not public` (#923). The
  `compat-analysis` rule `macro-cross-ns-call` is retired.
- Macro bodies and the helpers they call at build time can use `condp`
  (including `:>>` clauses and a default, and the JVM's `No matching clause`
  error), `(re-find re s)` with and without groups, `Integer/parseInt` with an
  optional radix, and map, set and vector literals called as functions, as
  rewrite-clj's test helpers do (#1055). The `compat-analysis` rule
  `macro-time-callable-literal` is retired.
- A top-level `do`, written or produced by a macro, compiles each of its forms
  as a top-level form, in order, as on the JVM. `def`, `defn`, `defprotocol` and
  `extend-protocol` inside it compile and are visible to the following forms,
  and a helper defined in it is available to later macros. Macros such as
  `deftest` that expand to `(do (def ...) ...)` now build (#967). The
  `compat-analysis` rule `top-level-do-def`, which reported this gap, is
  retired.
- A protocol method called on a value without an implementation, including
  nil and a type extended with only some of the methods, throws the JVM's
  catchable `IllegalArgumentException` (`No implementation of method: :m of
  protocol: #'ns/P found for class: C`), where it used to end the process (#1057).
- `compare` orders `nil` before every other value, so `sort`, `sort-by`,
  `sorted-set` and `sorted-map` put `nil` first, as on the JVM (#1059).
- An empty list equals any other empty sequential collection, so `(= () [])`
  and `(= [] (take 0 [1]))` are true and `()` and `[]` are one map or set key,
  as on the JVM (#1058).
- Exercise the generic JVM collection bridge with emulation disabled and an
  unsupported deque receiver, keeping the bridge assertions independent of
  native JDK class registrations.
- Structural form comparison length-prefixes collection children so symbol
  text cannot imitate a boundary and hide a reader mismatch (#770).
- `bit-or`, `bit-xor`, `bit-and-not`, `bit-not`, `bit-shift-left`,
  `bit-shift-right`, `unsigned-bit-shift-right`, `bit-test`, `bit-set`,
  `bit-clear` and `bit-flip` compile, and they and `bit-and` work on the full
  64-bit Long range, keeping the low six bits of a shift distance as the JVM
  does (ADR-0026, #890). `long`, `int`, `unchecked-long` and `unchecked-int`
  follow `clojure.lang.RT`: `long` gives 0 for NaN and throws `Value out of range
  for long` past 2^63, `int` throws `integer overflow` outside 32 bits, and the
  unchecked casts keep the low bits. `long` no longer claims a fixnum result, so
  a boxed Long it returns stays rooted. The runtime gains `81_long_bits.c`.
- `java.lang.Math` compiles natively: the fields `PI` and `E` and the static
  methods `pow`, `log`, `log10`, `exp`, `sqrt`, `floor`, `ceil`, `rint`,
  `round`, `signum`, `scalb`, `getExponent`, `random`, `abs`, `max` and `min`, with the JVM's long and double overloads and
  its NaN, infinity and -0.0 results (ADR-0028 G16, #996). The runtime gains
  `cljn_math` over libm, and native builds link with `-lm`. The ecosystem case
  `e.java_interop.static_method` (`Math/abs`) is now active, so the level E
  inventory test expects at least five xfail gap cases instead of six.
- `apply` can be passed as a value, as in `(map apply fs argss)` or
  `(partial apply max)`, where it used to fail with `símbolo não resolvido:
  apply`; rewrite-clj's `node/generators` does this (#956).
- An explicit `(:require [clojure.core :as c])` or `(:use [clojure.core ...])`
  no longer fails with `namespace não encontrado no source-path: clojure.core`.
  `c/inc`, `c/map` as a value and core macros such as `c/when-not` resolve to
  `clojure.core`, as meander and xforms write (#924). `:rename {orig new}` in
  `:require`/`:use` now works for functions of any namespace: `new` calls or
  passes `orig` unless a local shadows it.
- Build-time macros can call `seq?`, `partition` (2, 3 and 4 arguments),
  `zipmap`, `nnext` and `nthnext` while they expand, unqualified or as
  `clojure.core/...`, as `clojure.test/is` and `clojure.template/do-template`
  do (#968). `partition` is eager, and a nonpositive size or step is an error
  where the JVM returns an infinite lazy sequence.
- Build-time macros can compute with 64-bit constants and BigInts while they
  expand, as test.check's `longify`, `mix-64` and `mix-gamma` do (ADR-0028
  G15, #995). The interpreter evaluates BigInt literals such as
  `18446744073709551616N`, and arithmetic with a BigInt operand yields a BigInt
  within the 128-bit range. Integer comparison is exact, and `(= 5N 5)` is
  true. The interpreter also gains `Long/MAX_VALUE`, `Long/MIN_VALUE`, the
  `bit-*` operations on longs, `long`, `double`, `num`, `repeat` with a count,
  single-collection `mapcat`, and `butlast`.
- Build-time macros can use metadata, atoms and dynamic bindings while they
  expand (ADR-0028 G14, #994). Interpreter values carry metadata: `with-meta`,
  `vary-meta` and `meta` work on symbols and collections, and a macro's
  arguments keep their reader metadata, so `'^:m (4 5 6)` passed to a macro
  keeps `{:m true}`. The interpreter also gains `atom`, `deref`/`@`, `swap!`,
  `reset!`, `binding`, `assert`, `resolve` and `*clojure-version*`, and
  `System/getProperty` answers `os.name`, `os.arch` and `java.version` as
  compiled code does.
- `with-meta`, `vary-meta` and `meta` keep metadata on non-empty lists and
  cons cells, and a quoted list keeps its reader metadata, as `'^:m (4 5 6)`
  does on the JVM; equality, hashing and printing ignore it. Seqs are
  instances of `clojure.lang.IObj` and `clojure.lang.IMeta`. The official
  reader case `a.official_reader.explicit_line_column` is now active
  (ADR-0028, #978).
- Protocol dispatch treats lazy seqs, `iterate` and `repeat` as
  `clojure.lang.ISeq` instead of falling back to `Object`, and
  `extend-type`/`extend-protocol` accept `clojure.lang.LazySeq`, which takes
  precedence over `ISeq` (ADR-0028, #977).
- Core macros expand only to special forms and `clojure.core/`-qualified names.
  `cond->`, `cond->>`, `some->` and `some->>` no longer stop with E0134 in a
  namespace that excludes `let` and defines its own `let` macro, as
  test.check's `generators` does. `case`, `assert`, `when-let`, `if-let` and
  destructuring no longer call a program function named `=`, `ex-info`,
  `nth`, `get`, `first` or `rest` (ADR-0028 G3, #983).
- A program function named like a core primitive no longer changes
  `clojure.core/x`. `clojure.core/list`, `+`, `str`, `=`, `conj` and the other
  variadic primitives keep their arities when passed as values, even in a
  namespace that excludes them and defines its own. An entry file without an
  `ns` form now defines its vars in `user`, as on the JVM, instead of in
  `clojure.core`. Before, it could replace a private core helper of the same
  name. At macro expansion, `clojure.core/x` (as syntax-quote writes it) also
  keeps denoting the core function when the namespace defines its own `x`.
  This removes the E0103 at test.check `generators.cljc:652`
  (ADR-0028 G2, #982).
- Regex literals passed through a user macro keep their own pattern. Before,
  every literal of one expansion got the pattern of its first literal, because
  the cache key was the macro call's position. The key now also holds the
  pattern text. The 21 regex failures of the rewrite-clj `parser-test`
  disappear; two equal literals in one expansion share a Pattern (ADR-0028
  G1, #981).
- `(nth coll i)` past the bounds throws the JVM's catchable
  IndexOutOfBoundsException, StringIndexOutOfBoundsException with the JDK
  message for a string, or ArrayIndexOutOfBoundsException for an array, instead
  of terminating with `nth: índice fora dos limites` (#966).

- Calling a value that is not a function throws the JVM's catchable
  ClassCastException, `class java.lang.Long cannot be cast to class
  clojure.lang.IFn (...)`, or a NullPointerException for nil, instead of
  terminating with `valor chamado não é uma função` (#963).

- A `#(...)` inside a syntax-quote template, as in rewrite-clj's
  `subedit->`, expands to a function whose parameters are template
  auto-gensyms; its `%N` parameters were qualified with the current namespace
  and the macro's expansion failed with E0100 (#961).

- Invoking a Var, as `(#'f x)`, `((var f) x)`, `(apply #'f args)` or a Var
  passed to `map`, calls its current value, binding included, as the JVM's
  `Var.invoke` does; it was fatal with `valor chamado não é uma função` (#956).

- `conj` onto a hash, array or sorted map accepts another map, nil, or a
  sequence of entries such as `(seq m)`, as `APersistentMap.cons` does; it was
  fatal with `conj em mapa requer [k v]`. With #956 the rewrite-clj package
  smoke program runs (#957).

- `zero?` is true for `0.0`, `-0.0` and a BigDecimal zero at any scale, as on
  the JVM; it compared with the Long 0 through `=` and returned false (#914).

- `compare` and the sorted collections order doubles numerically, against
  each other and against integers of any size, as `Numbers.compare`: `(compare
  2.5 1.5)` was -1 and a double sorted after every integer (#911).

- `str` of a record or host object at the top level no longer calls
  `print-method`, as the JVM calls toString; a print-method that calls `str`
  on its own value, such as tools.reader's UUID method, no longer recurses
  until the stack overflows. `pr`, `print` and nested values still use
  `print-method` (#931).

- Resolve deftype dot constructors by namespace and imports so an unrelated
  type cannot shadow an imported Java constructor (#823).

- Preserve symbol namespaces in the build-time interpreter, including
  `(symbol "namespace" "name")` calls used to construct macro operators.

- Resolve unqualified calls to local and namespace bindings before core primitives.
  This lets a library refer its own `read-char` protocol and `read-line` function.
  Bundled I/O wrappers explicitly qualify the primitives they delegate to.

- Restore the reader coverage gate with tests for nesting-limit diagnostics after
  line comments, including end of input and multibyte form spans.
- An integer literal outside the 63-bit fixnum range, `[-2^62, 2^62 - 1]`, is now
  build error `E0114`, in code and in quoted data, instead of compiling to a different
  value (`4611686018427387904` used to print `-4611686018427387904`) (#733). The JVM
  reads such literals as longs, so the new conformance case is a declared
  `expected-diff`; full longs and BigInt remain planned in #14.
- The empty list literal `()` evaluates to the empty list, like `'()`, instead of
  failing with `E0100 lista vazia não é compilável` (#734). The official
  `t-Syntax-quote` reader case becomes active.
- `build-error` conformance cases can quote reader escapes such as `\o` in
  `expected.stderr`. The runner rewrites `\` to `/` in compiler stderr, and it now
  applies the same rewrite to each expected fragment before matching it.
- CI installs Rust 1.97.1 again: a Dependabot update had pinned
  `dtolnay/rust-toolchain@1.120.0`, a Rust version that does not exist, so every
  CI job failed before building. Dependabot now ignores that action, whose tags
  name Rust versions.
- Avoid intermittent `Text file busy` errors when parallel tests launch temporary
  executable fixtures.
- Adversarial nesting no longer crashes the compiler or a compiled program with a
  stack overflow (#93). A form nested more than 2048 levels deep is reader error
  `E0046 aninhamento acima do limite de 2048 níveis do reader`, and in the runtime
  `read-string` it is `{:kind :invalid-input}`. The CLI runs each command on a
  thread with a 1 GiB stack, so forms within the limit, including syntax-quote,
  build and run. Sizes and form counts stay unlimited because reading is linear;
  see [reader resource limits](specs/READER_LIMITS_SPEC.md).

- With `--jvm-interop`, a receiver or argument without a Java counterpart (a vector,
  map, set, keyword or function, for example) no longer reaches Java as `null`. The
  bridge rejects it before any Java code runs, so `(.add list [1 2])` leaves the list
  unchanged, and a constructor no longer fails with a Java `NullPointerException`.
  The `:jvm-unsupported-value` error now names the operand: `:index` (its argument
  position, or `:receiver`) and `:native-type` (such as `:vector`). An explicit `nil`
  still passes as `null` (#594).
- With `--jvm-interop`, a public interface method implemented by a non-public JDK
  class no longer fails with `IllegalAccessException`. The bridge looks for the
  public declaration from the receiver's class, as Clojure's `Reflector` does, so
  `hasNext`/`next` on the iterators of `LinkedHashMap`, `HashMap` and
  `Collections/unmodifiableList`, and Jackson's `fieldNames()`, work (#595).
- With `--jvm-interop`, doubles no longer print with the process locale after the
  first bridge call: under `LC_NUMERIC=pt_BR.UTF-8`, `12.5` printed as `12,5.0` once
  the JVM had started, because the JVM sets the C locale from the environment. The
  bridge restores the C numeric locale right after starting the JVM (#607).
- `(set coll)` returns a set of the items of `coll`, as on the JVM, instead of a
  one-item set holding the collection: `(set [1 2 2])` is `#{1 2}`, not `#{[1 2 2]}`,
  and `(set nil)` is `#{}`. A set argument comes back without its metadata, so a
  sorted set stays sorted. `hash-set` is unchanged (#609).
- With `--jvm-interop`, overload selection no longer depends on the order of
  `Class.getMethods()`. A call with one most specific overload keeps it. An
  `int`/`long` tie takes the exact `long` overload. A tie without an exact overload,
  such as `(.print writer nil)`, is the catchable `:jvm-ambiguous-member`, with
  `:class`, `:member` and the sorted `:candidates`, before any Java runs. Before,
  the same binary could call a different overload on each run (#598).
- With `--jvm-interop`, arithmetic, numeric comparison, `first`, `rest`, `count` and
  `nth` on a Java handle they do not support, such as `(+ (BigDecimal. "1.5") 1)`,
  no longer end the process with "argumento não-numérico". They throw the catchable
  `:jvm-unsupported-operation`, with `:op` and the handle's `:class`, so `catch`,
  `finally` and `with-open` run. `close`, and so `with-open`, now call `.close` on
  a Java handle, which they used to skip (#602).
- With `--jvm-interop`, `count`, `get`, `nth`, `contains?` and `empty?` on Java
  collections, maps and arrays ask the object, as Clojure's `RT` does, instead of
  returning 0, nil or false: `(count array-list)` is its size and `(get hash-map
  "k")` its value. `get` reads a `Map` (on a `List` it is nil, as on the JVM), `nth`
  a `RandomAccess` list or an array, `contains?` a `Map` or a `Set`. A handle
  without the interface throws `:jvm-unsupported-operation` (#600).
- With `--jvm-interop`, byte arrays, bytes and keywords cross the bridge, as
  ADR-0020 §3 promised. A native byte array reaches Java as a `byte[]` copy, and
  Java's writes to it are copied back after the call, so `(.nextBytes rng buf)`
  fills `buf`. A Java `byte[]` result becomes a native byte array, where it used to
  be an opaque handle with `count` 0. A keyword passes as the string of its text
  without the colon (`:a/b` → `"a/b"`). Before, all three were
  `:jvm-unsupported-value`. A Java `long` outside the fixnum range stays a handle,
  as documented in ADR-0024 (#596).
- With `--jvm-interop`, `=`, `identical?`, hashing and `compare` treat handles as
  Java values, where they used to compare native references, which differ for
  every result even of the same object. `=` uses `equals` with Clojure's numeric
  categories, so `(= (List/of "a") (List/of "a"))` is true, a `BigInteger` 5
  equals 5 and `1.0M` equals `1.00M`. `identical?` is the same Java object. A
  handle works as a hash-map key or set item, and `compare` uses `Comparable`;
  a non-comparable object throws ClassCastException. Against a fixnum literal,
  `=` still compares native integers only: `(= big-integer 5)` is false (#601).
- `nth`, `get` and `contains?` read a byte array by index, as on the JVM:
  `(nth (byte-array [1 -2]) 1)` is `-2`, where it used to end the process (#596).

### Added
- The project site has a secondary page, `docs/libraries.html`, linked from the
  navigation and the footer. It lists the 15 compendium libraries whose smoke
  program the v0.0.5 release compiles from upstream source, with output equal
  byte for byte to Clojure 1.12.5 on the JVM: core.unify, data.csv, data.json,
  data.zip, failjure, fipp, inflections, math.combinatorics,
  math.numeric-tower, regal, rewrite-clj, schema, slingshot, test.check and
  tools.reader, one card each with the namespaces exercised, binary size and
  upstream commit. It groups the other 35 projects by the cause of their first
  build diagnostic, names the projects in each group, and ends with a call to
  open an issue for another library. Its menu and footer are the home page's.
  The reference is named as Clojure 1.12.5 on the JVM, not as a JVM version.
  It notes that library functions depending on Java classes outside
  the supported interop may not compile. The page is translated into the
  site's seven languages.
- `reify` of the `clojure.lang` interfaces `Counted`, `ILookup`, `Indexed`,
  `Seqable`, `IFn`, `Fn`, `IDeref` and `IHashEq` and of the `Object` methods
  `toString`, `equals` and `hashCode` works in both engines (#1366): `count`,
  `get`, `nth`, `seq`, calls, `deref`, `hash`, `=`, `str` and `instance?` use the
  object's methods, and every reified object takes metadata with `with-meta`.
  Compiled code dispatches them through core capabilities, reserved negative
  method IDs that the runtime looks up only once a program registers one; the
  new primitive `__cljn-capability` reads them from the compiled core. In the
  interpreter, native collections still hash and compare reified items by
  their map (#1367).
- Compiled programs support `reify` of protocols the program or its libraries
  define (#1365). Each `reify` site becomes a type of its own, `ns$reify__N`,
  declared before its top-level form; its methods close over the enclosing
  locals, may have several arities written apart, and dispatch, `satisfies?`
  and `class` work as for a `deftype`. In the bootstrap interpreter, the
  arities of one method written apart now join one function instead of
  failing with `Duplicate key`. In the compendium, malli goes from 58 to 25
  build errors and spec.alpha from 13 to 3; the `reify` errors left are of
  `clojure.lang` function and lookup interfaces (#1366) and of Java interfaces.
  The parity baseline goes from 576 to 577 agreeing cases.
- `char-array`, `short-array` and `short`, with `aget`, `aset`, `alength` and
  `aclone` over char[] and short[], `String.getChars`, `(String. chars offset
  count)` and the char[] `.read`/`.unread` of `PushbackReader`, in both
  engines; `clojure.data.json` builds past them (#1313).
- `.toInstant` of `java.util.Date`, a millisecond-precision `java.time.Instant`
  (`Instant/ofEpochMilli`, `.toEpochMilli`, `inst?`, `inst-ms`, `extend`) and
  `DateTimeFormatter/ISO_INSTANT` with `.format`, with the JVM's text, in both
  engines (#1314).
- `clojure.pprint/formatter-out` with logical blocks and conditional
  newlines laid out at the right margin as the JVM's pretty writer does,
  `with-pprint-dispatch`, `*print-pprint-dispatch*`, and `(PrintWriter.
  writer)` with `.print`/`.println`, in both engines; `clojure.data.json`'s
  `pprint` matches the JVM's text (#1315).
- The host members `schema.core` uses, in both engines (#1345):
  `(.__methodImplCache f)` (always nil) and its `set!`, which stores nothing;
  `java.lang.InterruptedException` and `java.lang.LinkageError`;
  `java.util.IdentityHashMap` (keys compared by value, as `WeakHashMap`); and
  `java.util.ArrayList` with `.add` and `.iterator`, a native array for `count`,
  `seq` and `nth` that prints as `#object`. `(set! (.m target) value)` lowers to
  the one-argument member call `(.m target value)` when the registry has it.
- A minimal `java.sql.Date` (`(java.sql.Date. millis)`, `inst?`, `inst-ms`,
  `.getTime`, its own `extend` key) and `.toLocalDate`, `.atStartOfDay`,
  `ZoneId/systemDefault` (always UTC) and the `.toInstant` of the resulting
  `ZonedDateTime`, in both engines; `clojure.data.json` now builds unmodified and
  writes a `java.sql.Date` as the JVM does in UTC (#1348).
- The `fipp.util` and `fipp.ednize` members, in both engines (#1346): catching
  `java.lang.ExceptionInInitializerError`; `satisfies?` of a protocol without
  methods, which `extend-type` and `extend-protocol` mark; and
  `extend-protocol` of `clojure.lang.IDeref`, which atoms, volatiles, delays,
  Vars, `reduced` values and futures dispatch to.
- The `clojure.spec.alpha` members, in both engines (#1347): `.getMethod` and
  `.dispatchFn` of a multimethod read from its Var at run time, through a
  record of each `defmulti` function and the runtime entry points
  `cljn_multi_record`, `cljn_multi_id` and `cljn_multi_dispatch_fn`;
  `counted?` and `bounded-count`; and `BigDecimal/valueOf` in compiled code.
  A `defmulti` without callers is no longer pruned, since the record names it.
- `(java.util.Date. millis)` and `(java.util.Date.)` in both engines, beside
  `java.sql.Date`'s constructor of the same short name (#1352).
- The static field `clojure.lang.RT/checkSpecAsserts`, false by default, which
  `set!` changes as `(set! Class/F v)` or `(set! (. Class F) v)`, in both
  engines (#1353).
- The `fipp.ednize` and `fipp.ednize.instant` members, in both engines (#1351):
  `extend-protocol` of `java.sql.Timestamp`; `instance?` of
  `clojure.lang.IPending` with `.isRealized`; and `Instant` `.atZone` in a
  UTC `ZoneId/of` zone, formatted by `DateTimeFormatter/ofPattern`,
  `ISO_LOCAL_DATE_TIME` and `ISO_INSTANT`.
- The `schema.core` members, in both engines (#1349): class values dispatch
  to a protocol's `java.lang.Class` extension (runtime `cljn_protocol_key`);
  `instance?` of `Class`, `IDeref`, `Atom` and `PersistentStructMap`; the
  protocol interface `ns.Proto` as a class value; `prefer-method` and
  `get-method` on a multimethod known only at run time; and
  `clojure.pprint/simple-dispatch` as a multimethod with a public
  `write-out`; `extend-primitive` followed with #1355.
- The `schema.core` extensions of primitive coercions, in both engines
  (#1355): `extend-type`, `extend-protocol` and `extend` of a type computed
  by a call, such as `(class @(resolve 'double))`, registered at run time for
  the class value's dispatch keys (a function class extends nothing);
  namespace-qualified method names in `extend-protocol`; `(resolve 'inc)` and
  `(var inc)` of core primitives as Vars holding the function; `float`; the
  array casts `doubles`, `floats`, `longs`, `ints`, `shorts`, `chars` and
  `booleans`; `java.lang.Short` as a class value; `Class/forName` of array
  classes; `class` of a byte array (`[B`); and `bytes` in the interpreter.
  The unmodified `schema.core` now builds and validates as on the JVM.
- The `fipp.engine` and `fipp.edn` members, in both engines (#1350):
  `defmethod` with destructured, variadic or multi-arity parameters, also
  inside a function; destructured parameters in the inline methods of
  `defrecord`, `deftype`, `extend-type`, `extend-protocol` and `reify`;
  `(interpose sep)` as a transducer; `run!`; `(conj)`; the
  `*print-readably*`, `*print-dup*` and `*print-meta*` Vars with their JVM
  defaults, bindable but not consulted by the native printer; and
  `(instance? clojure.lang.Agent x)`, always false, with `agent-error`
  throwing as for a non-agent. `fipp.edn/pprint` now builds and stops at run
  time on requiring `clojure.instant` (#1354).
- An embedded `clojure.instant`, in both engines (#1354): `parse-timestamp`,
  `validated`, `read-instant-date`, `read-instant-calendar` and
  `read-instant-timestamp` from the pinned Clojure source, over the emulated
  calendar classes; and a literal `require` inside a top-level `def`, `and`,
  `or`, `if` or `let` value now loads its namespace at build time. With them
  `fipp.util/instant-supported?` is true and `fipp.edn/pprint` runs as on the
  JVM in a native build; the interpreter still lacks the writer primitives
  (#1281). The interpreter's `resolve` and `Class/forName` also find a record
  or type by its fully qualified class name, and `Class/forName` of a short
  name such as `"String"` throws ClassNotFoundException there, as on the JVM.
- `uri?` and a minimal `java.net.URI` in both engines (#1309): `URI/create`
  and `(URI. s)` keep the text, which `str` and `.toString` return and `pr`
  frames as `#object[java.net.URI "..."]`. The text is not parsed, and two
  URIs are `=` only when identical.
- `clojure.lang.Compiler/demunge` in both engines (#1310): munged names of
  `Compiler/CHAR_MAP` become their characters and `$` becomes `/`, longest
  name first, as clojure.spec.alpha reads a function's symbol.
- `definline` in both engines (#1303): a syntax-quote template is evaluated
  symbolically on the parameters into the body of a `defn`, so the function
  is called directly and used as a value, as clojure.data.xml's
  `element-nss*`, `decode-uri` and `encode-uri` are. The `:inline` metadata is
  not stored.
- An embedded `clojure.core.rrb-vector` (#1302): `catvec`, `subvec`,
  `vector`, `vec` and `vector-of` over native persistent vectors, in place of
  the library's source, which needs the JVM vector internals (`mk-am`,
  `VecNode`). fipp and puget pass this blocker; `catvec` and `subvec` take
  linear time instead of logarithmic. Their builds next stop at #1346 and at
  the destructured `defmethod` parameters of `fipp.engine` (#1323).
- `clojure-native run` reads the data readers of the `data_readers.clj` and
  `data_readers.cljc` files at its source roots, as `build` does (#1246). A
  tag calls its Var just before the top-level form holding it runs, so a
  Var that the file's `ns` form requires is found, as on the JVM, where it
  used to be E0034. A macro body that requires another namespace at build
  time now loads it from the source roots, unless the build already loaded
  it; the parity baseline gains `refer_functions`, `cross_namespace`,
  `ns_during_expansion` and seven other macro-body cases.
- The bootstrap interpreter runs `clojure.core.async` `go` blocks (#1247),
  in `clojure-native run` and in macro bodies. It macroexpands a block and
  applies the compiled program's continuation-passing rewrite, which moves
  from the analyzer to `clojure-expand` (`go_blocks`). `run` drains the
  dispatch queue after the last form, as the executable does. The
  interpreter's `conj`, `peek`, `pop`, `count`, `empty?`, `empty`, `seq`,
  `first` and `rest` accept the compiled core's `PersistentQueue`;
  `__cljn-host-object-set!` updates a host object in place; `instance?`
  resolves `:import`ed short names and follows the registered class chain, so
  a channel is a `ReadPort`. `c.clojure_core_async.channels_and_go` agrees in
  `run`.
- The bootstrap interpreter's build-time regex accepts the runtime engine's
  inline flags `i`, `s`, `m` and `x` (flag groups `(?im-s)` and scoped groups
  `(?i:…)`), the anchors `\A`, `\z` and `\Z`, multiline `^`/`$` and `\Q…\E`
  quotes, with Java's line rules (#1244). A nullable loop's empty last
  iteration keeps its captures, as on the JVM (`(a*)*b` captures `""`).
  Lookaround, named and atomic groups stay rejected, as in the runtime engine
  (ADR-0022).
- `make runtime-inventory` maps the native C runtime (#1205). It compiles
  `runtime_all.c` once and attributes every symbol to its fragment. It then
  writes `specs/RUNTIME_MODULE_INVENTORY.md` and `config/runtime-inventory.tsv`:
  each fragment's definitions, the fragments it refers to and its platform
  libraries, plus the candidate modules of the modular runtime and what
  crosses their boundaries. `make runtime-inventory-check` reports a stale
  copy, and `make test-runtime-inventory` checks the parsers offline. Only
  `82_math.c` needs libm.
- `clojure_codegen::runtime_modules` is the manifest of the native runtime's
  modules (#1206): `core`, `math`, `regex`, `io`, `reader`, `http` and
  `process`, each with its fragments, ABI version, required modules and
  platform libraries. `resolve` closes a set of modules over their
  requirements in a deterministic order and reports an unknown module, a
  cycle or an ABI mismatch in Portuguese.
- The collector reaches optional runtime modules through registered roots
  and finalizers (#1208). The first HTTP server registers the finalizer of
  `T_HTTP_SERVER`, and the first multimethod the marker of the dispatch
  table, so a program that uses neither registers nothing, and `core` no
  longer refers to the HTTP fragments.
- `runtime/abi.tsv` is the single source of the runtime ABI that generated
  code imports (#1209): 275 entry points and 4 data objects with their C
  types. `make runtime-abi` generates the C prototypes of `runtime/01_abi.c`,
  and the code generator declares its imports from the same table, so a
  signature changed on one side no longer compiles. Generated executables
  are byte-identical.
- `clojure-native build --link-report FILE` writes which runtime modules
  the executable links and why (#1211): `core` always, another module for
  an imported symbol or for a linked module that requires it, and each
  platform library with its module. The report is deterministic.
- The native runtime builds per module (#1210). The default link compiles
  and caches one object per module of the program's link plan and links
  only those, so a change to one module recompiles that module only, and
  `(println 1)` links `core` and `io` instead of the whole runtime. Each module is its own translation unit; `runtime/02_internal.c`
  declares the internal entry points modules share, which stay `static` in
  the single translation unit. Concurrent builds that miss the same object
  wait on its lock, so each object is compiled once. Cached runtime objects
  are compiled with `--param=inline-unit-growth=100`: GCC bounds inlining by
  the size of the translation unit, and without it the smaller module units
  left hot sequence helpers out of line (Cormen quickselect +25%).
- ADR-0031 records the discovery of #1204: the bootstrap interpreter keeps its
  own value model and does not compute with the C runtime's values. The
  ignored test `bootstrap_values_poc` measures one vector and one map
  workload in three layers. At n = 16 000, the interpreter's copy-on-write
  `conj` and linear `assoc` take 406 ms and 1 207 ms, against 1.7 ms and
  4.9 ms in the runtime. Persistent collections in `clojure-value` (#1279)
  are the adopted follow-up.
- The bootstrap interpreter evaluates `defmacro` (#1234): a macro defined in
  interpreted code expands its later calls, with `&form`, `&env` (the
  visible locals), several arities and qualified calls, and `macroexpand`
  sees it. A local of the same name or a special form wins, as on the JVM,
  and `(:refer-clojure :exclude ...)` is honoured. The `defmacro` grammar now
  lives in `clojure_expand::defmacro`, shared with the CLI's macro expander.
- The bootstrap interpreter evaluates Java interop (#1235): `(.m x)`,
  `(. x m)`, `(.. x m n)`, `(C. args)`, `(new C args)`, `(C/m args)` and
  `C/FIELD` lower with the analyzer's rules, now in
  `clojure_expand::interop_call`, to the same compiled-core
  `__cljn-host-*` functions the executable runs, and `:import` names
  classes by short name. Any `clojure.core` function the interpreter does
  not define loads from `core_compiled.clj` the first time code names it,
  with the definitions it reaches (`Throwable->map`, `bean`, the host
  members). The interpreter provides the runtime's `__cljn-str-*` and
  `__cljn-math` primitives, and `catch` uses the host registry's Throwable
  hierarchy, so `(catch ExceptionInfo e)` without an import fails as on the
  JVM. `__cljn-sb-*`, UUID and the other runtime primitives (#1281) and
  host-object printing and collections (#1280) remain.
- `require`, `ns` and a qualified reference in the bootstrap interpreter
  load the compiler's embedded `clojure.*` namespaces from `src/stdlib/`
  (`clojure.set`, `clojure.test`, `clojure.pprint`, `clojure.edn`,
  `clojure.zip`, `clojure.data`, ...) once, ahead of the source roots
  (#1236). The embedded source adds only the names the interpreter does not
  define natively; `clojure.set` now comes only from its source, which
  matches the JVM for nil and seq arguments. The `cljn.*` native I/O
  namespaces are not interpreted (ADR-0030 AD1). With #1234–#1236 the
  parity baseline goes from 341 to 370 agreeing cases with none lost;
  interpreter strings indexed by UTF-16 unit remain (#1283).
- `make runtime-modules-check` is the promotion gate of the modular runtime
  (#1215), and `make pre-release-check` runs it after `make compatibility`: the
  runtime inventory is current, every module compiles and links on its own,
  and the link-report, symbol and executable-size contracts hold.
  `specs/ARCHITECTURE.md` documents the module model and the gate.
- A program that uses no regex, network or core.async links none of their
  code (#1212, #1213, #1214). The regex engine is linked only for `re-*`,
  `Pattern` or a function that uses them: the arity-error hook installed at
  startup no longer reaches it through `.getName`. The HTTP and socket code
  comes only with the `http` module, and futures and core.async are compiled
  Clojure that a program pays for only when it calls them; the runtime has
  no native threads. Measured against master `82c07e0c` in release builds,
  regex adds 34.7 KB to an executable, HTTP 5.3 KB, and run-time RSS is
  unchanged.
- `clojure-native build` checks that `(println (+ 20 22))` stays within
  333 656 bytes (#1277), the current size plus 5%. The print-methods of
  GregorianCalendar and java.sql.Timestamp are now installed by the first
  instance's constructor, so a program that makes neither no longer links the
  date formatter: the executable drops from 426 KB on master to 318 KB.
  Until such an instance exists, `methods` of `print-method` does not list
  them.
- `clojure_codegen::compile_program` returns the object, its metrics and the
  sorted runtime symbols it imports (#1207). `runtime_modules::link_plan`
  maps those symbols to the modules and platform libraries the executable
  needs.

- `make fuzz-macroexpand` (#1202), a differential fuzzing profile for core
  macros beside `fuzz-reader`. A seeded grammar generates programs that
  nest `let` destructuring, `if-let`, `cond`, `condp`, `case`, the
  threading macros, `loop`, `letfn`, `dotimes`, `for` and `doseq`. Each
  program runs on the pinned JVM Clojure, as a compiled program and on the
  bootstrap interpreter. A divergent expression is shrunk and written under
  `target/fuzz-macroexpand/` as a draft fixture, and `--replay <seed>`
  reproduces a case. `make test-macro-fuzz` checks the generator and the
  shrinker offline. Its first finding is the duplicate `case` constant
  fixed above; 40 further cases (480 expressions) agree on the three
  engines.
- `compat-analysis` takes `"engine": "bootstrap"` (#1203). It then runs a
  target unmasked on the build-time interpreter (`clojure-native run`) and
  compares it with the JVM, so one configuration measures both engines.
  `specs/UPSTREAM_PARITY_REPORT.md` records camel-snake-kebab, data.json,
  slingshot and core.match at pinned commits on both engines, with each
  remaining blocker mapped to an issue.

- ADR-0030 (#1184) defines Bootstrap/AOT semantic parity: the `jvm`, `aot`
  and `bootstrap` engines, the `direct`, `macro-body` and `build-time`
  contexts, the observables two runs must agree on, and the eight allowed
  differences (AD1–AD8). Every other difference is a gap with an issue.
- `specs/BOOTSTRAP_INVENTORY.md` (#1185) lists, for each of the 702
  `clojure.core` names, how the bootstrap interpreter and the AOT pipeline
  support it. `make bootstrap-inventory` regenerates it, and
  `clojure-native-cli/tests/bootstrap_inventory.rs` fails when it is stale.
- Conformance manifests can list `engines`, `contexts` and per-engine
  `[expectations.<engine>]` (#1187). A manifest without them still runs on
  AOT in the direct context; an allowed difference compares with
  `expected.<engine>.stdout`.
- The conformance runner runs the bootstrap engine (#1188): `clojure-native
  run` in the `direct` context and a macro body in the `macro-body` context.
  `report.json` (schema version 3) has one entry per engine and context, with
  the failure phase, and failing runs are printed as
  `FAIL <id> [<engine>/<context>, <phase>]`. 188 active cases now run on both
  engines; `verify` took 164.0 s instead of 133.2 s.
- `make parity-report` (#1189) writes the parity report of the committed
  baseline as `target/conformance/parity-report.{json,txt,csv}`: strict
  parity (188 of 769 `build-run` cases, 24.45%), the declared-difference
  rate, the cases each engine and context passes, and the divergent cases
  per issue. The baseline now includes xfail and pending cases, so they stay
  in every denominator.
- `make parity-baseline-check` (#1190) runs in the CI conformance job and
  fails on a new Bootstrap/AOT divergence (`NEW DIVERGENCE`), on a case that
  converged and must be promoted (`CONVERGED`), and on any other change of
  the baseline.
- The bootstrap interpreter has `compare`, `sort`, `sort-by`, `re-matches`,
  `re-seq`, `re-pattern` and a top-level `require` with `:as` and `:refer`
  (#1233), with the results of Clojure/JVM 1.12.5: `compare` returns the
  `compareTo` value of strings, keywords, symbols and chars, and `sort` is
  stable and accepts number and boolean comparators. Strict Bootstrap/AOT
  parity rose from 188 of 769 cases (24.45%) to 220 of 813 (27.06%); the
  bootstrap engine passes 226 cases instead of 191.
- 40 conformance cases in `level-b-semantics/macro-body/` (#1191) run on
  AOT and on the bootstrap engine, directly and as a macro body: they cover
  destructuring, sequences, collections, strings, exceptions, metadata and
  vars. 27 of them pass on both engines; 13 are bootstrap xfails, each linked
  to the issue of its blocker.
- A conformance manifest can declare `normalize = ["generated-names"]`
  (#1192). Generated names (`or__5602__auto__`, `p__17`, `G__150`) are then
  compared up to a consistent renaming, so a macroexpansion matches the JVM
  output. `b.macros.macroexpand_generated_names` uses it.
- `tests/conformance/parity/baseline.tsv` (#1186) classifies each of the 744
  active `build-run` cases on JVM, AOT and the bootstrap engine: 188 agree,
  199 differ only by ADR-0030 AD1 (no I/O in the bootstrap engine) and 357
  are bootstrap gaps. `tests/conformance/parity/causes.tsv` links each
  divergence to the issue of its first blocker. `make parity-baseline`
  regenerates the file and `make parity-baseline-check` lists the rows that
  changed.
- The bootstrap interpreter evaluates `with-out-str` (#1188): the body's
  output is returned as a string and kept out of the program's output, and
  it is discarded when the body throws.
- `clojure.zip` is embedded (#1216): `(:require [clojure.zip :as z])` failed
  with `namespace não encontrado no source-path`. All 28 functions of
  Clojure 1.12.5 are available, with the JVM's location layout, so
  rewrite-clj, core.unify and data.zip build and run.
  `c.clojure_zip.navigation_and_editing` covers it.
- `clojure.data` is embedded (#1218): `diff` returns the JVM's
  `[only-a only-b both]` results for atoms, sets, maps, records, sequentials
  and nested values, as zprint, expound, kaocha and expectations require.
  `c.clojure_data.diff_structures` covers it.
- `clojure.core.reducers` is embedded (#1217): the `map`, `mapcat`,
  `filter`, `remove`, `flatten`, `take-while`, `take` and `drop` views,
  `reduce`, `fold`, `foldcat`, `cat`, `append!` and `monoid`. `fold` runs
  sequentially and `foldcat` builds a vector, with the JVM's results.
  `c.clojure_core_reducers.views_and_fold` covers it.
- `clojure.java.browse` is embedded (#1229), as midje requires:
  `browse-url` runs the opener held in `*open-url-script*` through
  `clojure.java.shell`. `clojure.string/trim-newline` is added for it.
  `c.clojure_java_browse.open_url_script` covers it.
- `clojure.stacktrace`, `clojure.main` and `clojure.repl` are embedded with
  their error-reporting functions (#1219): `root-cause`, `print-throwable`,
  `print-cause-trace`, `demunge`, `ex-triage`, `ex-str`, `err->msg`,
  `repl-caught`, `pst`, `dir` and `doc`. The compiled core gains
  `Throwable->map`, `printf` and `prn-str`. Native exceptions carry no stack
  frames, and `doc` prints only what Var metadata holds (#920).
  `c.clojure_stacktrace.throwable_printing`, `c.clojure_main.error_triage`,
  `c.clojure_repl.dir_and_pst` and
  `c.clojure_core.throwable_map_and_printing` cover them.

- ADR-0029 unifies form resolution and macro expansion in the `clojure-expand`
  crate (#1144, epic #1143). The crate now classifies list heads
  (`classify_head`, `SpecialForm`, `NsEnv`) and tracks the locals that binding
  forms and destructuring patterns introduce (`LexicalScope`,
  `rewrite_operands`) for the analyzer's core-macro expansion (#1147).
- The embedded `clojure.core.protocols` namespace (#1133): `CollReduce`,
  `InternalReduce`, `IKVReduce`, `Datafiable` and `Navigable`, extended to
  nil and every native value, so `coll-reduce`, `kv-reduce`, `datafy` and
  `nav` work on them; it failed with `namespace não encontrado no
  source-path`. Once it is loaded, `reduce`, `reduce-kv`, `transduce` and
  `into` fold a host object, such as a deftype extending `CollReduce` or
  `IKVReduce`, through the protocol; native collections never consult it.
  `c.clojure_core_protocols.reduce_protocols` covers it.
- `add-watch` and `remove-watch` on atoms (#1129): a watch runs as
  `(f key ref old new)` after every successful `reset!`, `swap!`,
  `compare-and-set!` and the new `swap-vals!` and `reset-vals!`, also when the
  value is unchanged, and its exception propagates after the store. The runtime
  `Ref` holds the watch map as a GC edge (`cljn_ref_watches`,
  `cljn_ref_set_watches`). Watches run in the native map's order, where the JVM
  uses hash order; a Var, ref, agent or volatile throws `ex-info`
  `{:kind :unsupported}`. `c.clojure_core.atom_watches` covers it.
- Host members of pure libraries (#1130): `Float/parseFloat` (a double, as
  native floats are), `Integer/parseInt` and `Long/parseLong` with a radix and
  the JVM's NumberFormatException messages, `java.util.Arrays/copyOf` of native
  long, byte and Object arrays, `Class.isArray`, and
  `(instance? clojure.lang.IType x)`, true for deftype values only.
  `NegativeArraySizeException` is registered. `b.interop.host_parse_arrays_itype`
  covers them; the class of a native byte array is still `java.lang.Object`, so
  `.isArray` of it is false.
- `extend-protocol`, `extend-type` and `instance?` accept the registered
  Throwable classes, such as `Exception`, `ExceptionInfo` or `IOException`,
  and dispatch through their superclasses (#1131); `extend-type` failed with
  E0100 `tipo desconhecido em extend-type`.
  `b.records_protocols.extend_exception_classes` covers it.
- `.comparator` of sorted maps and sets, `.compare` of a comparator and
  `.entryKey` of a sorted map, with `clojure.lang.Sorted` and
  `java.util.Comparator` as `instance?` classes (#1132), as data.priority-map
  needs. `c.clojure_core.sorted_comparator_members` covers them.
- Macro bodies read the data definitions of required namespaces, such as a
  map or a `defonce` atom that macros update as a build-time registry, and
  `defonce` and `update` run at build time (#1113); a data `def` arrived as
  `#<native ns/name>`. `macroexpand-1` and `macroexpand` in a macro body expand
  user macros of the namespace, of required namespaces and referred ones
  (#1114). `b.macros.build_time_data_definitions` and
  `b.macros.macroexpand_user_macros` cover them.
- A top-level `(alias 'a 'ns.name)` call, also inside a top-level `do`, `try`,
  `when` or `when-not`, names the namespace of later `::a/k` keywords and
  appears in `ns-aliases`; `alias` returns nil (#1127).
  `b.namespaces.top_level_alias_keywords` covers it.
- `nnext`, `clojure.string/escape`, `*clojure-version*` and `clojure-version`
  in compiled code (#1128). `c.clojure_core.nnext_escape_clojure_version`
  covers them.
- Macro bodies run more of clojure.core at build time (#1122, #1123, #873):
  `for` and `doseq` with `:let`, `:when` and `:while`, `letfn` with mutually
  recursive functions, `juxt`, `not-empty`, `int`, `read-string`, the
  promoting `+'`, `-'`, `*'`, `inc'` and `dec'`, `Compiler/CHAR_MAP` and
  `catch` of the index, array-store, stack-overflow, class-not-found and
  execution exception classes. `b.macros.interpreter_core_parity` covers them.
- The compiler image workflow publishes `ghcr.io/ewertondcsilv/clojure-compiler:latest`
  for the newest stable release tag (`vMAJOR.MINOR.PATCH`), after the pulled
  image passes the smoke test; pre-releases, other tag names, older releases and
  master builds leave `latest` unchanged (#1121).
- `scripts/conformance.sh verify` and `oracle` print one `FAIL <id>: <reason>`
  or `UNEXPECTED PASS <id>` line per blocking case before the summary, so a CI
  log names the failing cases without the JSON report (#1120).
- `.append` on `java.io.Writer` (#1080), chainable, of a character, a
  CharSequence or a CharSequence range, as clojure.data.json writes, and
  top-level `ns-unmap` of the current namespace (#1077), as tools.reader hides
  its record factories; `b.interop.string_writer_append` and
  `b.namespaces.top_level_ns_unmap` cover them.
- `disj`, `hash` with the JVM's values (Murmur3 hasheq of numbers, strings,
  keywords, symbols and collections), `hash-ordered-coll`,
  `hash-unordered-coll`, `mix-collection-hash` and `ifn?` (#1074);
  `c.clojure_core.hashes_and_disj` covers them.
- `any?`, `seqable?`, `indexed?`, `associative?`, `double?` and `not-any?`
  (#1075); `c.clojure_core.type_predicates` covers them.
- `Integer/toHexString`, `toBinaryString` and `toOctalString`,
  `System/identityHashCode` and `System/arraycopy` over native arrays with the
  JVM's exceptions (#1078); `b.interop.integer_text_and_system` covers them.
- `java.util.concurrent.atomic.AtomicReference`, `clojure.lang.SeqIterator`
  and `instance?` of `java.util.Map$Entry` for native map entries (#1079);
  `b.interop.atomic_reference_entry_iterator` covers them.
- `doall`, `dorun` and `partition-all` in build-time macros (#922);
  `b.macros.expansion_realizing_helpers` covers them.

- Compile `sorted-map-by` and `sorted-set-by`, and `sorted-map` and
  `sorted-set` as values for `apply`, `map` and `comp` (#1103). A comparator is
  any function of two arguments, read as `clojure.lang.AFunction` does, so
  `compare`, `>` and `fn`s work. Sorted collections order, find, update and
  remove keys through it, and `conj`, `assoc`, `dissoc`, `into`, `empty` and
  `with-meta` keep it. A direct `sorted-map` call with an odd number of
  arguments compiles and throws the JVM's IllegalArgumentException.
  `c.clojure_core.sorted_constructors_as_values` covers it.
- `meta` of a named Var returns `:name`, its unqualified symbol, and `:ns`,
  the Namespace object `the-ns` returns, so test.check's default reporter can
  name the running `defspec`; the JVM's other Var keys stay absent (#1096).

- A truthy top-level `(set! *unchecked-math* v)`, such as test.check's
  `:warn-on-boxed`, makes the `+ - * inc dec` calls of the following forms of
  the file wrap around 64 bits as on the JVM, including the calls the
  threading macros build; `+` passed as a value stays checked, and a later
  `false` or `nil` assignment restores checked arithmetic (#1095).

- `max-key` and `min-key`, with the JVM 1.12 rule that the last tied argument
  wins; `print-str` and `println-str`; and `unchecked-add`,
  `unchecked-subtract`, `unchecked-multiply`, `unchecked-inc`, `unchecked-dec`
  and `unchecked-negate`, which wrap Longs around 64 bits and otherwise compute
  as `+ - *` do (#1076).

- `long-array` with a size, a collection, or a size and an initial value or
  collection, as test.check's `shrink-long` uses it. `aget`, `aset`,
  `alength`, `aclone`, `areduce`, `amap` and the sequence functions read the
  native long[]; `aset` of a value other than a Long or Byte throws the JVM's
  IllegalArgumentException (#1092).

- `(set! *unchecked-math* value)` anywhere, and `(set! *warn-on-reflection*
  value)` inside expressions such as `when` and function bodies, return `value`
  as on the JVM, without changing the generated code; both failed with E0101
  `função não resolvida: set!` (#1001). The CLI reflection-control test now
  expects the nested form to build, where it still pinned the old rejection.

- `java.lang.Error` and `java.lang.ThreadDeath` for `throw` and `catch`,
  BigInteger's `.shiftLeft`, `(java.util.UUID. msb lsb)`, `get-method` and
  `(instance? clojure.lang.MultiFn x)`, as test.check uses them. `get-method`
  returns the method a call would run, `:default` included, or nil; both
  multimethod queries need the multimethod named directly, referred or
  through an alias, and the UUID constructor and `.shiftLeft` are emulated JDK
  members (#1002).

- `System/currentTimeMillis`, `System/exit`, `Thread/sleep` with one or two
  arguments, and `Integer/MIN_VALUE` and `Integer/MAX_VALUE`. `System/exit`
  ends the process with its status without running `finally`, as on the JVM,
  but flushes pending standard output, which the JVM drops; `Thread/sleep`
  rejects negative or out-of-range durations with the JVM's messages and
  rounds nanoseconds up to a millisecond. The Integer constants are Longs
  (#606).

- `Long/bitCount`, `Long/numberOfLeadingZeros`, `Long/numberOfTrailingZeros`,
  `Long/reverse` and `(Long. x)` of an integer or decimal text, with the JVM's
  results over the whole 64-bit range, and `Byte/MIN_VALUE` and
  `Byte/MAX_VALUE` as Bytes, as test.check's random numbers use them (#997).

- The core macros `as->`, `when-first`, `lazy-cat`, `time`, `memfn`,
  `with-redefs`, `locking`, `areduce` and `amap`, with `with-redefs-fn`,
  `aclone` and `System/nanoTime` beneath them. `lazy-cat` evaluates each
  collection only when the items before it run out, `with-redefs` restores the
  previous values after a throw, and `locking` evaluates its lock once without
  taking a monitor, since the runtime is single-threaded. `with-redefs` of a
  `defn` throws `{:kind :unsupported}`, as `alter-var-root` does, and
  `System/nanoTime` reads the calendar clock rather than a monotonic one
  (#999).

- `ffirst`, `find`, `distinct?`, `not-empty`, `cycle`, `reductions`,
  `keep-indexed`, `partition-all`, `nthrest`, `nthnext`, `split-at`,
  `tree-seq`, `dedupe` and `trampoline` in the compiled core, with the JVM's
  results on nil, empty and infinite sources; the ones the JVM makes lazy build
  unchunked lazy seqs (#998).

- A `deftype` or `defrecord` that implements `clojure.lang.Indexed` inline, as
  test.check's `RoseTree` does, serves `nth` with and without a not-found value
  and sequential destructuring; it failed with E0100 `método de protocolo
  desconhecido: nth` (#1000).

- `clojure.test/assert-expr` is a multimethod that `is` calls at expansion
  time, as on the JVM, with the built-in methods for `thrown?`,
  `thrown-with-msg?`, nil and the default. A `defmethod` of `t/assert-expr` in
  the test namespace or in a namespace it requires, such as test.check's
  `check?` assertion, serves the `is` forms expanded after it. Generally, a
  top-level `defmethod` of another macro namespace's multimethod is registered
  in that namespace's build-time interpreter, and runs with its own
  namespace's helpers (#1091).

- Macro bodies and their helpers can dispatch through a `defmulti` and its
  `defmethod`s defined earlier in the namespace, at expansion time, with
  `:default`, `methods`, `get-method`, `remove-method` and the JVM's
  missing-method IllegalArgumentException; dispatch uses `=`, without
  hierarchies (#1090).

- `clojure.test/report` is a multimethod on `:type`, with the JVM's methods.
  `is`, `test-var`, `test-ns` and `run-tests` report through `do-report`, so a
  user `defmethod` of `report` replaces a built-in report or adds a type.
  `inc-report-counter`, `testing-vars-str`, `testing-contexts-str`,
  `with-test-out`, `*test-out*` and `*initial-report-counters*` are public, as
  on the JVM. A `defmethod` may name its multimethod through a namespace or an
  alias, such as `(defmethod t/report ...)` (#1068).
- `clojure.test/use-fixtures` with `:once` and `:each`, `compose-fixtures` and
  `join-fixtures`, in the JVM's order. `test-ns` and `test-vars` run tests inside
  their namespace's fixtures, and an exception thrown by a fixture propagates
  out of `run-tests`, as on the JVM. `use-fixtures` is a macro that records the
  fixtures of the namespace it expands in (#1067).
- `clojure.test/are` and a compiler-owned `clojure.template` namespace with
  `apply-template` and `do-template`. `are` expands like the JVM's: one `is` per
  row, failures at the line of the `are` form, and the JVM's
  `The number of args doesn't match are's argv.` error at expansion (#1066).
- A compiler-owned `clojure.test` namespace, embedded like `clojure.walk`:
  `deftest`, `deftest-`, `with-test`, `testing`, `is` (with `thrown?`,
  `thrown-with-msg?` and an optional message), `test-var`, `test-vars`,
  `test-ns`, `run-tests`, `run-all-tests` and `successful?`. Its `Testing`,
  `FAIL in`, `expected:`/`actual:` and summary output and its summary map match
  the JVM. Differences: tests run in definition order, an `ERROR` prints no
  stack frames, and `(run-tests)` runs the namespaces that registered tests,
  since the runtime `*ns*` is `user` (#1087). The `report` extension API is
  still missing (#1068). `compat-analysis` now runs
  test namespaces through it, and its `clojure.test` shim and `use_shim`
  option are removed (#1065).
- A build-time macro sees its call's position in `(meta &form)`, as
  `{:line l :column c}`, and the source file name in `*file*`. A form that a
  macro returns unchanged from its arguments keeps its source position, so a
  macro call nested in another macro's body reports its own line, and errors
  inside it point at its source (#1065).
- `scripts/compat-analysis.py` and the `compat-analysis` agent skill. The tool
  is a stdlib-only static and differential compatibility analyser for external
  Clojure code. It scans with a position-preserving reader and lexical
  resolution, and probes capabilities in batches. It masks failing forms and
  continues, so one run reports every blocker. It compares tests or program
  output with the JVM and runs a core-function value differential. Its unit
  contracts run in `make test-compat-analysis`, which is part of `make test`.

- Reduce reader divergences with the structural comparator and replay saved
  reduction steps from their original grammar case (#794).

- Exercise compiled protocol dispatch and transducer composition, and shrink
  and replay divergences inside fixed core profiles (#793).

- Add a Linux isolation profile for differential fuzzing with private
  networking, read-only inputs, temporary scratch, and CPU limits (#792).

- Run semantic fuzz cases through Native compilation and execution, with
  replayable closure, macro, and protocol profiles (#789).

- Shrink semantic acceptance divergences and replay known rejection
  signatures, including the unresolved transduce case (#788).

- Document Native and JVM transducer compatibility probes and the planned
  implementation slices (#553).

- Prioritize semantic fuzz cases that add grammar coverage within a fixed
  execution budget, with deterministic scheduling and replay (#785).

- Report deterministic semantic grammar coverage by production and
  parent-child pair, with replay indexes for observed examples (#783).

- Add opt-in semantic fuzz grammar v2 for integer `reduce` and `transduce`,
  with versioned replay and reduction of input vectors (#781).

- Validate and replay a versioned corpus of reduced semantic fuzz cases, with
  issue provenance and replay by regression ID (#779).

- Reduce indexed semantic fuzz cases while preserving their value divergence
  category and the affected engines (#777).

- Run semantic fuzz cases through Native interpretation and pinned Clojure/JVM
  evaluation under an aggregate 4 GB limit, retaining integer verdicts and
  replay parameters (#775).

- Add replayable semantic fuzz cases for integer expressions with lexical
  bindings, conditionals, and binary arithmetic, each with an expected value
  (#773).

- The fuzz reader report can be compared structurally with the existing
  conformance normalizer while preserving case replay parameters and
  distinguishing reader failures from differences in forms (#770).

- The deterministic fuzzing corpus can run through Native and the pinned JVM
  reader with isolated inputs, bounded parallelism, and replayable JSON reports
  of reader acceptance and process failures. JVM diagnostics avoid shared
  HotSpot performance-data files (#769).

- The optional version 2 of the deterministic reader grammar generates quote,
  deref, var quote, regex literals, metadata-bearing vectors, and more literal
  spellings while preserving version 1 replay (#766).

- Add a versioned grammar and deterministic generator for bounded reader cases.
  Each JSON Lines record carries the seed, index, limits, and versions for replay.
  A fixture checksum verifies the emitted bytes (#765).
- `enumeration-seq` walks a `java.util.StringTokenizer`, which gains
  `.hasMoreElements`, `.nextElement`, `instance? java.util.Enumeration` and the
  one-argument constructor; these new members are emulated JDK members
  (ADR-0028, #976).
- Record class constructors `(Name. args)` and `(new Name args)` build the
  record `->Name` builds, and `(new Type args)` builds a deftype as
  `(Type. args)` does (ADR-0028, #975).
- `clojure.java.shell/sh` runs a child process with `:in`, `:dir` and `:env`
  and returns `{:exit :out :err}`, `(ProcessHandle/current)` has a `.pid`, and
  `System/getProperty` defines `os.name`, `os.arch` and `java.version`
  (ADR-0028 G13, #993). The new runtime module `170_process.c` forks, execs and
  pipes the child's standard streams.
- `Double/isNaN`, `Double/isInfinite`, `Double/MAX_VALUE` and `Double/MIN_VALUE`
  are always available, as on the JVM (ADR-0028 G12, #992).
- `java.io.StringReader` is an emulated JDK class (ADR-0028 G11, #991): `.read`
  returns UTF-16 units, `.ready` and `.close` behave as on the JVM, and it can
  be wrapped in `LineNumberingPushbackReader` and `PushbackReader`.
  `--no-emulated-jdk-classes` leaves it unresolved (E0140).
- `*read-eval*` is a dynamic runtime Var with root value true, so code can
  bind it around `read-string` (ADR-0028 G10, #990). The runtime reader still
  rejects `#=` whatever the binding.
- `frequencies` counts the equal items of a collection, as on the JVM
  (ADR-0028 G9, #989).
- Runtime `read-string` and `read` read Clojure forms (ADR-0028 G8, #988):
  symbols, lists of symbols, the reader macros `'x`, `@x`, `~x`, `~@x` and
  `#'x`, and regex literals, as the JVM reader does. `clojure.edn` now reads
  symbols too and still rejects the reader macros and regex literals.
- Symbols carry metadata (ADR-0028 G7, #987): `with-meta`, `vary-meta` and `meta`
  work on symbols, and a quoted symbol keeps its reader metadata, so
  `(meta '^:private foo)` is `{:private true}`. `=`, `hash`, map lookup and
  printing ignore the metadata, and interned symbol constants stay plain.
- `doall` and `dorun`, with and without a count, force a lazy seq; with `n` they
  realize at most `n` + 1 items, as on the JVM (#984).
- BigDecimal literals: `3.14M`, `1e3M` and `7M` read as exact
  `java.math.BigDecimal` values with their scale instead of E0021, also inside
  `quote` and syntax-quote; `1.0.0M` is E0022, and the reader no longer emits
  E0021. The Exercism `interest-is-interesting` exemplar is now an active
  conformance case, so the level D inventory guard expects four xfail gap
  cases (#15).
- Ratio literals: `22/7` reads as an exact `clojure.lang.Ratio`, normalized
  as on the JVM (`4/2` is `2`), instead of E0020, also inside `quote` and
  syntax-quote; a zero denominator is E0020 and `1/2N` is E0022 (#16).
- BigInt literals: `42N`, `0x1FN`, octal with `N` and integers beyond
  `i64` read as exact `clojure.lang.BigInt` values instead of E0021, also
  inside `quote` and syntax-quote; `clojure-native read` prints them back as
  `42N`, and `10NN` is E0022 (#14).
- `java.io.StringWriter`, `File/createTempFile`, `.toPath`, `.toFile` and
  `java.nio.file.Files/delete` follow the JVM, so rewrite-clj's test files and
  `(z/print loc writer)` work. Files and Paths compare by path, `slurp` and
  `spit` accept a File, `Files/delete` throws NoSuchFileException for a
  missing path, and the new classes sit behind `--emulated-jdk-classes`
  (#970).
- Quoted regex literals (`'#"a+"`, regexes inside quoted collections and
  syntax-quote templates) evaluate to the same Pattern as an unquoted literal
  instead of failing with E0100; E0150/E0151 still reject patterns outside
  the dialect, so `'#"(?=a)"` is E0150 (#404).
- `meta`, `with-meta` and `vary-meta` work on array, hash and sorted maps and
  on records. Updates keep the metadata, map literals evaluate it, and it never
  affects equality. Records hold it in their backing map. With it the
  rewrite-clj zipper `{:track-position? true}` and its nodes' `:row`/`:col`
  work, and the rewrite-clj paredit, insert and zip test suites match the JVM
  (#962).

- Arithmetic past the fixnum range continues in boxed 64-bit Longs and throws
  the catchable ArithmeticException "long overflow" only past 2^63, as on the
  JVM; comparisons, `==`, numeric predicates, `max`, `min` and `format` accept
  boxed Longs, `Long/parseLong` and `Long/valueOf` parse the whole 64-bit range,
  and `rem`, `abs` and `parse-long` are available (ADR-0026, #889).
- Integer literals in the whole 64-bit Long range compile, quoted or not, as do
  `Long/MIN_VALUE` and `Long/MAX_VALUE`; `read-string` and `clojure.edn` read the
  same range. Values outside the fixnum range are boxed Longs, so E0114 no longer
  occurs (ADR-0026, #888).
- The runtime represents integers outside the fixnum range as boxed 64-bit
  Longs that compare, hash, order and print as the Long of the same value, with
  class `java.lang.Long`; a value in the fixnum range is always a fixnum
  (ADR-0026, #887).
- The emulated numeric-tower interop of tools.reader and rewrite-clj
  (ADR-0027 §8, #917), under `--emulated-jdk-classes`: `(BigInteger. s)` and
  `(BigInteger. s radix)` with the JDK's NumberFormatException messages,
  `.negate`, `.bitLength`, `.longValue`, `.toString` with a radix,
  `BigInt/fromBigInteger`, `Numbers/reduceBigInt` and `(BigDecimal. s)`;
  `BigInteger` and `BigDecimal` resolve by their short names. `Double/parseDouble`
  reads decimal text as the JVM does. tools.reader's `impl/commons.clj`, and
  with it the rewrite-clj package smoke program, now compile.
- `java.math.BigDecimal` and `bigdec` (ADR-0027, #914):
  - `bigdec` converts strings as `new BigDecimal(String)`, with the JDK 21
    NumberFormatException messages, doubles through `Double.toString`,
    integers at scale 0 and Ratios through their exact expansion;
  - `+ - * inc dec` follow the JVM scale rules, and `/` returns the exact
    quotient at the preferred scale or throws "Non-terminating decimal
    expansion; no exact representable decimal result."; integer and Ratio
    operands become BigDecimals and a double operand gives a double;
  - comparisons, `==`, `compare` and sorted collections order BigDecimals by
    value; `=` and hashing ignore the scale (`1.0M` equals `1.00M`) but never
    equal a Long or Ratio;
  - BigDecimals print as `BigDecimal.toString`, with `M` under `pr`;
    `decimal?` is new, `rational?` and `number?` accept them, `bigint` and
    `biginteger` truncate them, and `java.math.BigDecimal` is a class value.
- `clojure.lang.Ratio` and exact `/` (ADR-0027, #912):
  - `/` between rationals returns a reduced Ratio, or the integer quotient
    when exact; `(/ 1 2)` is `1/2` instead of `0.5`, as on the JVM;
  - `+ - * inc dec`, comparisons, `==`, `compare`, `max` and `min` accept
    Ratios, with double contagion through `Ratio.doubleValue`'s 16 digits;
  - Ratios print as `num/den`, are `=` and hash by value, and work as
    collection keys;
  - `numerator`, `denominator` and `ratio?` are new, `rational?` and
    `number?` accept Ratios, and `bigint`/`biginteger` truncate them;
  - `/` by zero throws the catchable ArithmeticException "Divide by zero"
    instead of terminating, and `(/ Long/MIN_VALUE -1)` is
    9223372036854775808N.
- BigInt coercions, promoting arithmetic and contagion (ADR-0027, #911):
  - `bigint` and `biginteger` convert integers, strings and doubles (from
    their shortest decimal digits, as `BigDecimal/valueOf`), with the JVM's
    NumberFormatException, NullPointerException and IllegalArgumentException;
  - `+' -' *' inc' dec'` return a BigInt where a Long result would overflow;
  - comparisons, `==`, `max`, `min`, `double` and the double contagion of
    `+ - *` accept BigInts, rounding them to the nearest double;
  - `/` of integers returns the exact BigInt quotient when either operand is
    a BigInt;
  - `long` of a BigInt checks the Long range and throws
    IllegalArgumentException "Value out of range for long";
  - `integer?`, `number?` and the new `rational?` are true for BigInts, and
    `int?` and the new `nat-int?`, `pos-int?` and `neg-int?` are not;
  - `(instance? clojure.lang.BigInt x)` and `(instance? Number x)` recognize
    BigInts, and `java.lang.NullPointerException` joins the Throwable family.
- `quot`, `rem` and `mod` accept BigInts (ADR-0027, #910):
  - division uses Knuth's algorithm D;
  - a zero divisor with a BigInt operand throws the catchable
    ArithmeticException "Divide by zero";
  - `(rem x -1)` keeps the class of its operands.

  The internal `__cljn-integer-to-string` writes any integer in radix 2 to 36.
  Under `--ir-opt safe`, `mod` is a proven fixnum only when both operands are,
  because the `mod` of a BigInt is a BigInt.
- The runtime has arbitrary-precision integers (`T_BIGINT`, ADR-0027, #909):
  - one representation serves `clojure.lang.BigInt` and `java.math.BigInteger`:
    a sign, a flavor byte and inline 32-bit limbs, with no new dependency;
  - `=`, `hash` and `compare` treat a BigInt as the Long of the same value, so
    it works as a collection key;
  - `pr` appends `N`, and `class` names the class;
  - `+ - * inc dec` with a BigInt operand return a BigInt.

  The internal `__cljn-bigint-parse` builds them for the later literal, reader
  and interop slices. `=` with a fixnum literal now calls the runtime for heap
  operands, because a BigInt of the same value is equal to it.
- ADR-0028 records the gaps that keep the rewrite-clj test suite from matching
  the JVM, measured past every build stage, and the decisions that guide them:
  - literal identity survives macro expansion;
  - qualified `clojure.core/` references are fixed;
  - core macro expansions are hygienic;
  - sequence functions are lazy and iterative;
  - symbols and lists carry metadata;
  - run-time `read-string` reads every form;
  - host members are registered by kind.

  Its register lists 25 new gaps, four of them returning wrong values silently
  (regex literals inside user macros, core-name clashes, `cond->` hygiene and
  eager `map`/`filter`), each with its own issue (#979, #980, #981–#1005).
- ADR-0027 proposes the full numeric tower:
  - `T_BIGINT`, with inline 32-bit limbs shared by `clojure.lang.BigInt` and
    `java.math.BigInteger`;
  - `T_RATIO` and `T_BIGDEC`;
  - the JVM contagion, `=`/`==`/`hash` and printing rules;
  - `BigInteger`/`BigDecimal` interop as emulated JDK classes behind
    `--emulated-jdk-classes`.

  It also corrects the language scope: `/` between integers currently returns a
  double for an inexact division (#908).
- ADR-0026 proposes boxed 64-bit Longs for integers outside the 63-bit fixnum
  range, with the normalization invariant, runtime contract and delivery slices
  (#886).
- Read public immutable deftype fields when the receiver has an explicit
  class hint (#836).
- Native StringBuilder supports `.deleteCharAt` and `.setLength` with UTF-16
  indices and lengths (#838).
- Native LinkedList supports indexed insertion and removal and a sequence view
  for tools.reader pending forms (#840).
- Public deftype field access resolves type hints on function parameters and
  local bindings within their lexical scope (#842).
- Native String.trim removes leading and trailing units through U+0020 (#844).
- Compiled global Var bindings support `thread-bound?` and assign their active
  values with `set!` (#846).
- A top-level `def` without an initializer creates an unbound Var. A later
  initializer can install the root, and `bound?` distinguishes it from nil (#847).
- Added `rseq` for native vectors, sorted maps and sorted sets (#849).
- Added native `reader-conditional` values with field lookup, equality,
  hashing for collection keys, and reader-syntax printing (#851).
- Added the Clojure 1.12.5 `special-symbol?` predicate (#852).
- `instance?` recognizes compiled deftypes by local, imported or qualified class name (#854).
- Lexical `defmethod` evaluates dispatch keys and installs closures at runtime (#855).
- `completing` builds a reducing function with init, completion and step arities
  (#878).
- `transduce` with and without an initial value; the completion arity runs once,
  also after an early `reduced` stop (#879).
- `map` and `filter` called without a collection return transducers (#880).
- `take`, `drop`, `remove` and `keep` called without a collection return
  transducers (#881).
- Added the `print-dup` multimethod: maps and sorted sets print as
  `#=(Class/create ...)`, Bytes as a constructor call and other values as `pr`
  (#894).
- Atoms carry metadata: `(atom x :meta m)`, `meta`, `reset-meta!` and
  `alter-meta!` (#903). The runtime reference gains a GC-traced metadata slot,
  and `java.lang.ClassCastException` joins the registered exception classes.
- Added `with-local-vars`, `var-get`, `var-set` and `alter-var-root` for
  global `def` Vars and anonymous Vars (#904).
- `build --no-emulated-jdk-classes` disables the JDK classes emulated for
  libraries, such as the date classes; `--emulated-jdk-classes` is the default
  (#893), except under `--jvm-interop`, which keeps the JVM's classes unless
  `--emulated-jdk-classes` is given.
- Emulated JDK date classes: `java.util.Date` (the class of `#inst` values, with
  `.getTime`), `java.util.Calendar`, `java.util.GregorianCalendar`,
  `java.util.TimeZone` and `java.sql.Timestamp` resolve as class values for
  `:import`, `instance?` and multimethod dispatch (#895). Only `Date` has
  instances; the others gain them with later slices. The official reader case
  `instants-class` is promoted from `xfail` to `active`.
- `java.util.UUID/fromString` reads UUID text with the lenient JDK 21 grammar of
  `#uuid` literals and throws the JVM's IllegalArgumentException or
  NumberFormatException with its message (#896). The runtime gains
  `cljn_uuid_parse` in `98_host_objects.c`. `java.util.UUID`, including
  `randomUUID` (#747), is now an emulated JDK class, disabled by
  `--no-emulated-jdk-classes`.
- The emulated date classes build instants as tools.reader's
  `default_data_readers.clj` does (#897): `(GregorianCalendar. y m d [h mi [s]])`
  with lenient fields in the hybrid Julian/Gregorian calendar, `.set` of the
  `Calendar` field constants, `.setTimeZone`, `.getTimeInMillis` and `.getTime`;
  `TimeZone/getTimeZone` for `GMT`, `UTC` and custom `GMT±hh:mm` ids, with
  `.getID` and `.getRawOffset`; and `(Timestamp. millis)` with `.getNanos` and
  `.setNanos`. Timestamps are `inst?`. Region zone ids throw, and the default
  zone is UTC.
- Emulated `java.text.SimpleDateFormat` for tools.reader's patterns (#898):
  `(SimpleDateFormat. pattern)`, `.setTimeZone` and `.format` of a Date,
  Timestamp or epoch milliseconds, with the letters `y M d H m s S`, quoted
  literals and `''`. Illegal letters and unterminated quotes throw the JVM's
  IllegalArgumentException; other pattern letters and textual months throw
  IllegalArgumentException instead of formatting. The JVM-bridge test of
  unregistered classes builds with `--no-emulated-jdk-classes`, since its
  `SimpleDateFormat` is now emulated by default.
- Emulated `java.lang.ThreadLocal` (#899): `(ThreadLocal.)`,
  `ThreadLocal/withInitial`, `.get`, `.set` and `.remove` over a
  single-threaded cell whose initial value is computed once, at the first
  `.get`. `(proxy [ThreadLocal] [] (initialValue [] ...))` expands to
  `withInitial`; other `proxy` forms remain unresolved (E0101).
- `format` takes explicit argument indexes (`%2$s`) and the date conversions
  `%t`/`%T` with the suffixes `F T L z Y m d H M S` over an emulated Calendar in
  its zone, or a Date, Timestamp or epoch milliseconds in UTC (#900). Calendars
  and Timestamps print as `#inst` literals, as clojure.instant prints them.
  With #897–#899, tools.reader's `default_data_readers.clj` compiles without
  diagnostics.
- Namespaces are `clojure.lang.Namespace` objects (#901): `*ns*`, `find-ns`
  and the new `the-ns` return interned objects that `ns-name`, `str`, `class`
  and `instance?` accept, and `ns-aliases` maps each `require :as` alias
  recorded at build time to its Namespace. An unknown namespace throws
  `No namespace: x found`, as on the JVM.
- Namespace mappings from build-time tables (#902): `ns-interns`,
  `ns-publics`, `ns-refers` and `ns-map` map names to Var objects, `java.lang`
  and imported classes and records; Vars answer `.ns` and `.sym`. New `class?`,
  `coll?`, `(instance? clojure.lang.IRecord x)` and
  `java.lang.UnsupportedOperationException`, as tools.reader's syntax-quote
  uses them. Record factories and core primitives are not Vars natively.
- `Class/forName` with one or three arguments looks a class name up in the
  build's classes: registered and value-hierarchy classes, the emulated JDK
  classes the build admits, deftypes and records (#907). An unknown name throws
  `ClassNotFoundException`, and `clojure.lang.RT/baseLoader` returns an opaque
  loader object.
- Constructor reflection over program records and deftypes (#933):
  `.getConstructors` and `.getParameterTypes` describe the positional
  constructor, `Reflector/invokeConstructor` calls it and
  `Reflector/invokeStaticMethod` builds a record with `create`, as
  tools.reader's `read-ctor` does. With #901–#907, tools.reader's `reader.clj`
  compiles without diagnostics.
- The `extend` function with literal method maps for program protocols, a
  protocol interface in `instance?` (true for inline record and deftype
  implementors) and a protocol's `:impls` map of external extensions (#905).
- `clojure.lang.LineNumberingPushbackReader` over native readers, with
  `.read`/`.unread` (CR, LF and CRLF read as one LF), `.getLineNumber`,
  `.getColumnNumber` and `.readLine` as on JDK 21, and `java.io.BufferedReader`
  as a class value (#906). `*in*` stays the native standard input (#934).
- The concrete JVM seq classes `clojure.lang.Cons`, `LazySeq`,
  `PersistentVector$ChunkedSeq`, `PersistentArrayMap$Seq` and
  `PersistentHashMap$NodeSeq` are class values, as tools.reader's `inspect*`
  dispatches on them; native seqs never have these classes (#866).
- `bit-and` for two or more native integers, including Bytes; a non-integer
  operand throws IllegalArgumentException, as on the JVM (#859).
- Native persistent vectors support `meta`, `with-meta` and `vary-meta` (#857);
  the `d.metadata.metadata_api` conformance case is now active.

- Compile Pattern.matcher, Matcher.matches and numbered captures for
  tools.reader using the existing native regex engine (#834).

- Add native `clojure.java.io/file` and UTF-8 `reader` for rewrite-clj
  file input (#832).

- Support Java-style InputStream reads into byte arrays and Writer string
  slices used by tools.reader (#830).

- Compile sized Java PushbackReader views with UTF-16 units and nominal
  protocol dispatch (#827).

- Compile zero-argument `range` and both `repeatedly` arities as incremental
  sequence generators (#826).

- Register the persistent collection factories and RT IDs used by
  tools.reader (#822).

- Accept InputStream, byte array and Object array field hints in `deftype`
  and `deftype*` for the tools.reader reader types (#820).

- Support native Object[] buffers with `object-array`, `to-array`, and
  indexed reads and writes (#818).

- Register integer radix formatting and Double non-finite constants used by
  tools.reader (#816).

- Compile infinite `iterate` sequences and preserve delayed traversal in
  `take`, `take-while`, and `drop-while` over incremental sequences (#814).

- Compile `lazy-seq` with deferred, memoized realization and incremental
  traversal from native sequence operations (#812).

- Compile the zero-argument `java.lang.Object` constructor for fresh identity
  sentinels such as those in tools.reader (#810).

- Compile direct `defn` and `defn-` forms in top-level `let` bodies so
  namespace functions can share lexical state (#808).

- Add `ensure-reduced` to preserve existing reduced values and wrap other
  values once for early reduction termination (#807).

- Compile inline `Object.toString` overrides on records and dispatch them
  through `.toString` and `str`, including nullable results (#806).

- Register `Character/digit`, `isDigit`, `isWhitespace`, and `valueOf` for
  tools.reader and rewrite-clj, using JDK 21 digit and whitespace tables
  and returning native characters from `valueOf` (#803).

- Add `clojure.core/==` for exact integer equality and mixed numeric
  comparison in native compiled programs (#801).

- Dispatch inline `deftype` Closeable methods through `.close` and
  `with-open`, and recognize their instances (#800).

- Compile String- and long-hinted `deftype` fields, including mutable reader
  positions used by tools.reader (#798).

- `deftype` and `deftype*` support unhinted `^:unsynchronized-mutable`
  fields and lexical `set!` inside protocol methods (#761).

- Native builds accept top-level boolean `(set! *warn-on-reflection* ...)`
  directives without emitting code or JVM compiler reflection warnings (#754).

- Compiled `mapcat` accepts multiple input collections and stops at the shortest
  one (#750).

- Top-level `defonce` initializes a namespace binding once, in source order.
  A preceding `def`, `defn`, or `defonce` suppresses the initializer (#749).

- Compiled core provides variadic predicate negation with `complement` and
  eager sampling of finite collections with `take-nth` (#748).

- The build-time interpreter supports eager `(repeatedly n f)` and binary
  `interleave` for sequence construction in macros (#745).

- The offline build loader resolves local `.cljc` dependencies (#744). Each
  source root is searched in order and prefers `.clj` over `.cljc`.
- `java.util.UUID/randomUUID` (#747) returns a version-4, IETF-variant UUID whose
  random bits come from the operating system (`getentropy`), so
  `ring.middleware.session.memory` builds natively. The UUID compares, hashes and
  prints like a `#uuid` literal. If the system supplies no entropy, the process
  stops with a fatal error instead of throwing.

- The `deftype*` special form (#731):
  `(deftype* ns/Name class [fields] :implements [interfaces] methods...)`, the shape
  the JVM `deftype` macro emits, shares the `deftype` lowering. It keeps the class it
  names and, as on the JVM, defines no `->Name` factory. Options other than
  `:implements` and unsupported field metadata are `E0100 deftype* não suportado` instead of
  `E0101 função não resolvida: deftype*`.
- `deftype` with inline protocol implementations (#433), in the shape of Ring's
  `MemoryStore`: instances are host objects of class `munged.ns.Name`, equal only to
  themselves and not maps; methods read the fields as locals; `(Name. args)`,
  `(ns.Name. args)` and `->Name` construct them; and a top-level
  `(ns-unmap *ns* '->Name)` drops the factory at build time. Unsupported field
  metadata, options and Java interfaces are reported as `E0100`.
- The `reify*` special form (#730) for the subset `reify` supports:
  `(reify* [clojure.lang.IReduceInit] (reduce [this f init] ...))`, the shape the JVM
  `reify` macro emits, shares the `reify` lowering. Another interface vector or method
  is `E0100 reify* não suportado para [...]` instead of
  `E0101 função não resolvida: reify*`.
- Data readers for compiled code (#753): `build` reads `data_readers.clj` and
  `data_readers.cljc` at the root of every source path, and a custom tagged
  literal calls its Var while the file is read, so `quote`, syntax quote and
  collections see the returned form, as on the JVM. The Var's namespace must be
  required first; a failing or nil data reader is `E0047`, and a malformed or
  conflicting `data_readers` file is `E0136`. The three
  `a.reader_macros.tagged_custom_*` cases become active (reader catalog: 39 of
  46 capabilities complete, strict JVM parity 79.07%).
- Runtime tagged literals (#752): `clojure.edn/read-string` and `clojure.edn/read`
  call the `:readers` function of a tag, or the `:default` function of the tag and
  value, while they read, and throw RuntimeException `No reader function for tag
  ...` for an unknown tag. `tagged-literal` and `tagged-literal?` build and
  recognize a `clojure.lang.TaggedLiteral` value that compares by tag and form and
  prints as `#tag form`. `#inst` and `#uuid` still need a `:readers` entry at run
  time (#756). The `c.clojure_edn.read_string.boundary` case becomes active.
- `*print-namespace-maps*` (#642): a built-in dynamic Var, true by default as
  `clojure.main` binds it. `print`, `pr` and `str` now write a map whose keys are all
  keywords or symbols of one namespace as `#:ns{...}`, as Clojure 1.12.5 does
  (`{:a.b/x 1}` prints `#:a.b{:x 1}`), nested maps included and record bodies
  excluded; `(binding [*print-namespace-maps* false] ...)` keeps `{:a.b/x 1}`. The
  runtime `read-string` and `clojure.edn/read-string` read `#:ns{...}` back, so
  `pr-str` output stays readable. New conformance case
  `c.clojure_core.print_namespace_maps`, equal to the JVM oracle.
- The `case*` special form (#729), in the exact shape the JVM `case` macro emits:
  `:int`, `:hash-equiv` and `:hash-identity` tests, both switch types, and hash
  collision buckets listed in `skip-check`. It lowers to an equality chain over the
  local, so the JVM hash keys are not needed. A malformed `case*` is `E0116` at the
  offending operand instead of `E0101 função não resolvida: case*`.
- The `letfn*` special form (#728): `(letfn* [name (fn name? ...) ...] body...)`, the
  shape the JVM `letfn` macro emits, shares the `letfn` lowering, including mutual
  recursion, multiple arities, closures, `fn*` values and a function name that
  differs from its binding. A malformed `letfn*` is `E0115` at the offending binding
  instead of `E0101 função não resolvida: letfn*`.
- Negative JVM oracle for build errors (#88): `clojure-conformance oracle` now runs
  `build-error` cases through the new `reject` mode of `tests/conformance/oracle/runner.clj`.
  The JVM must reject the input in the phase the native diagnostic names: a read
  failure for an `E00xx` reader code and a compile failure otherwise (ADR-0016
  amendment). After the JVM agreed, 74 active level-A build-error cases moved from
  `oracle = "not-applicable"` to `equal`. `regex-native-execution` and
  `record-constructor-arity-error` became declared `expected-diff` cases, because the
  JVM accepts the first and rejects the second while reading. Strict JVM parity
  evidence of the reader catalog rises from 48.84% to 78.29% of the scenarios.
- The official Clojure 1.12.5 reader tests (`test/clojure/test_clojure/reader.cljc`,
  tag `clojure-1.12.5`, commit `3bc2b3e9`) are pinned byte for byte under
  `tests/upstream/clojure/1.12.5/`, with the EPL 1.0 text and a manifest whose hashes
  a unit test checks (#88).
- The pinned reader tests are ported to 74 conformance cases (#88):
  - 69 level-A `official-reader` cases: 51 rejection cases, 11 active positive cases
    (one of them the declared `expected-diff` for lone surrogate escapes) and 7 `xfail`;
  - 5 level-B `xfail` cases for assertions whose subject is not the reader.

  The JVM oracle agrees on all of them. The port exposed gaps that are now tracked:
  #733 to #738. Its cases are cataloged honestly, so three scenarios that the reader
  catalog reported as complete became `xfail`: the integer-decimal boundary (64-bit
  longs, #14), the syntax-quote boundary (restored by the `()` fix, #734) and the
  metadata normal scenario (#735, which needs runtime value metadata from #529).
  Complete capabilities went from 40 to 37 with the port and back to 38 with #734;
  strict JVM parity went from 78.29% to 76.74%. The conformance README lists the
  deftests that are not ported and why.

- Record Docker Hub distribution discovery (#610), including verified host build
  probes, native toolchain requirements, proposed container/release gates and six
  delivery slices. Keep the GHCR epic (#95) separate; no image is published yet.

- `pre-release-check` accepts `--check-jobs` for concurrent validation and
  `--benchmark-cpus` for CPU-pinned diagnostic benchmark suites (#723).

- `format` supports the floating-point conversions `%f` and `%e` with a precision
  (`%.2f`, `%10.3f`, `%.0e`), the `-` and `0` flags and a width. They round half up
  over the double's shortest decimal digits, as `java.util.Formatter` does, so
  `(format "%.2f" 2.675)` is `"2.68"`. The text does not depend on the process
  locale. NaN and infinities print as `NaN` and `Infinity`. A non-double argument,
  and a precision on another conversion, throw `:invalid-input`; `%g`, `%a` and
  `%,f` stay unsupported (#649).
- With `--jvm-interop`, `seq`, `first`, `rest`, `next` and the functions built on
  them (`reduce`, `into`, `doseq`, `vec`, `map`) walk a Java `Iterable`, such as an
  `ArrayList`, a `keySet` or a `java.nio.file.Path`, and a Java `Map`, whose entries
  become `[k v]` vectors, as `RT.seq` does. Before, they ended the process with
  "first: não é uma sequência". The items are read eagerly, so an infinite
  `Iterable` does not terminate (#599).
- With `--jvm-interop`, public fields of Java objects can be read and written:
  `(.-x point)` and `(. point -x)` read a field, `(.x point)` falls back to the
  field when there is no method `x`, as on the JVM, and `set!` writes an instance
  field or a non-final static field and returns the value. A missing field throws
  "No matching field found: f for class C". `bean` of a Java object returns a map
  of its JavaBean properties; it is eager, where the JVM's is lazy (#603).
- With `--jvm-interop`, an imported or package-qualified class name can be used as
  a value, such as `(EnumSet/noneOf RoundingMode)` or `(println java.util.Date)`,
  where it was E0101. It evaluates to its class name symbol, as registered
  classes do; the bridge passes it to Java as its `Class`, and a `Class` result,
  like `(class handle)`, comes back as that symbol, so
  `(= (class (ArrayList.)) ArrayList)` holds (#604).
- With `--jvm-interop`, `into-array`, `to-array` and `make-array` build Java
  arrays, so an explicit varargs call such as
  `(Paths/get "a" (into-array String ["b" "c"]))` works. `alength`, `aget`, `aset`
  and the sequence functions read and write a Java array handle in place, of any
  component type: `(alength (.toCharArray "abc"))` is 3. Without the bridge the
  three builders throw the catchable `:unsupported`, as `make-array` already
  did (#597).

- Both READMEs open with the project logo (`docs/assets/logo.svg`, the site's favicon
  mark) and a badge row: CI and compiler-image workflow status, latest release, the
  GHCR image, active conformance cases, minimum Rust version, Clojure 1.12.5, license
  and the project website.

### Changed

- The project site marks release 0.0.5. Its release badge and stats note read
  the newest release tag from the GitHub API (pre-releases included, cached
  for one hour) and keep the built-in version when GitHub is unreachable or
  behind the page. The site stylesheet moved, unchanged, from `index.html` to
  `docs/assets/site.css`, shared by both pages.
- A native Linux build links the platform libraries of its link plan (#1207)
  instead of linking without libm and retrying with `-lm` when that failed:
  the driver now runs once. `System/nanoTime` and `System/currentTimeMillis`
  moved from `cljn_math` to `cljn_process_control`, so a program that only
  reads the clocks no longer maps libm.

- `scripts/conformance.sh verify` and `parity-baseline` run the suite in
  parallel processes: one `clojure-conformance` process per shard
  (`--shard K/N`, by a hash of the case id), as many as the logical cores
  and the memory limit allow, and the script joins their summaries and
  baseline rows. Without a memory limit the script runs inside a systemd user
  scope with `MemoryMax=16G` and no swap (`CONFORMANCE_MEMORY_MAX`). The full
  `verify` takes 119.4 s with 12 processes instead of 166.8 s with 4 jobs, on
  a 6-core Ryzen 5 8600G. Shard reports are in
  `target/conformance/shards/<k>/`.
- The analyzer and the macro interpreter expand core macros through one
  dispatcher, `clojure_expand::macros::expand`, and the interpreter's
  `assert` is its shared expansion (#1154). A gate test fails when the
  analyzer, the interpreter or the CLI matches a name of
  `clojure_expand::macros::CORE_MACROS` itself. Compiled code now calls
  `not` for `(if-not t a b)` and tests `:else` at run time for `cond`, as the
  JVM's forms do.
- The vector and map destructuring of `let`, `loop`, `fn` and `defn` moved
  from `clojure-analyzer` into `clojure-expand` (`destructure`), with the
  shared E0100 diagnostic (`subset`), so the bootstrap interpreter can use
  the same expansion (#1150). The generated code and diagnostics are
  unchanged.

- The new `clojure-expand` crate holds the form vocabulary that the analyzer,
  the bootstrap interpreter and build-time macro expansion share (#1146,
  epic #1143). `core_names` moved there from the analyzer, unchanged, and
  the interpreter's special-form and macro dispatch, its reflection macros,
  the CLI's threading macros and its definition heads use its
  `builtin_name` instead of comparing the `clojure.core` qualifier
  themselves.
- The core-macro expanders for conditionals (`when`, `cond`, `and`, `or`,
  `if-let`, `condp`, `case`, ...), threading (`->`, `->>`, `cond->`,
  `some->`, `doto`, ...) and loops (`dotimes`, `while`, `areduce`, `amap`)
  moved from the analyzer to `clojure_expand::macros`, unchanged (#1148,
  epic #1143). The CLI's user-macro stage threads through
  `clojure_expand::expand_threading`; the generated binaries are identical.
- The `for`/`doseq`, `letfn`, named `fn`, `fn` condition-map, `case*`,
  `reify`, `proxy` and host-macro (`time`, `memfn`, `locking`,
  `with-redefs`) expanders moved to `clojure_expand::macros` too, unchanged
  (#1149). `with-bindings`/`with-local-vars` and literal `extend` maps stay
  in the analyzer, which they need; the generated binaries are identical.
- The runtime fragment `40_hash_collections.c` split by responsibility,
  unchanged, into hashing and the HAMT shared by both collections
  (`40_hash_collections.c`), flat and hash sets (`41_hash_sets.c`) and array
  and hash maps (`42_hash_maps.c`), so the JVM-order work of #1112 keeps each
  fragment under the 800-line limit; the runtime C tests are unchanged (tidy
  for #1112).
- The bootstrap interpreter's closure-method parsing and argument binding
  (`parse_method`, `bind_params`) moved unchanged from `clojure-interp`'s
  `lib.rs` (896 of its 897 allowed lines) to `fn_method.rs`, leaving room for
  the interpreter parity work of #1118; the interpreter tests are unchanged
  (tidy for #1126).
- The agent book references in `AGENTS.md` add *Computer Architecture: A
  Quantitative Approach* (Hennessy and Patterson, 5th edition) for processor
  design, memory hierarchy, parallelism and performance modeling.
- `make pre-release-check` no longer runs the Clojure/JVM side again: each Native ×
  JVM round reuses the JVM columns published in production through the new
  `compare-clojure.sh --jvm-reference CSV` option, which still checks the native
  checksum against the recorded JVM checksum and runs on the JVM only the cases
  production lacks or whose source changed. The HTTP benchmark keeps the
  equivalence gate but measures only the native server and takes production's
  `jvm-512` rows (`HTTP_BENCH_SKIP_JVM`). The report and provenance record where the
  JVM data came from; `--measure-jvm` restores the full measurement.
- Refresh conformance and reader-coverage documentation from the passing
  pre-release gate on `9fb3240b` (913 active, 23 expected failures, 23 pending;
  124/129 reader scenarios active).

- The `java.lang` Throwable family of the analyzer's host-class registry moved
  from `host_classes.rs` (797 lines, near the 800-line limit) to
  `host_classes/throwables.rs`, unchanged; all 30 Cormen binaries stay
  byte-identical (tidy for #1002).
- `host_classes/throwables.rs` has its own unit tests, which build a class of
  the family at run time and check that every superclass it names is
  registered there, so the module meets the per-file coverage floor (#1002).
- The build-time interpreter's unit test for `repeat`, `mapcat` and `butlast`
  lives in `tests/unit/tests/mod.rs`, the module the crate compiles, so it runs
  (#995).
- The build-time interpreter's arithmetic and numeric comparison natives moved
  from `primitives.rs` (788 lines, near the 800-line limit) to
  `primitives/numbers.rs`, unchanged (tidy for #995).
- The build-time interpreter's `form_to_value` moved from `clojure-interp`'s
  `lib.rs` to `to_form.rs`, next to its inverse `value_to_form`; the public
  `clojure_interp::form_to_value` path and behavior are unchanged (tidy for #994).
- `map`, `filter`, `remove`, `keep`, `map-indexed`, `mapcat` and `take-nth`
  return lazy seqs built on `lazy-seq` (ADR-0028 G4, #984). They work on
  infinite sources such as `(range)` and `iterate`, realize a million items
  without exhausting the native stack, and call their functions only as cells
  are realized, one item at a time: there is no chunking, so side effects on a
  vector or range source happen later than on the JVM. Transducer arities are
  unchanged.
- `clojure.walk/walk`, and so `prewalk` and `postwalk`, apply their function to
  every element of a list or seq before returning, as on the JVM: a list is
  rebuilt with `apply list` and another seq realized with `doall`, so the lazy
  `map` no longer defers the walk to printing (#984).
- `concat`, `interleave`, `interpose`, `partition`, `partition-by`, `distinct`,
  `flatten` and `drop-last` return lazy seqs (ADR-0028 G5, #985). They work on
  infinite sources and realize millions of items without exhausting the native
  stack; `concat` keeps a constant nesting depth however many collections it
  joins. `partition-by` returns lazy runs and calls `f` again on the item that
  ends a run, as on the JVM.
- `for` returns a lazy seq at every binding level, with `:let`, `:when` and
  `:while` (ADR-0028 G6, #986): each level is a generator over `lazy-seq`, so
  `(for [i (range)] ...)` terminates when only a prefix is used and the body
  runs only as items are realized. `doseq` stays eager. Two-collection `concat`
  continues as its second collection once the first is exhausted, as on the
  JVM, so the chain `for` builds across outer items never deepens.
- `reduced` returns a `clojure.lang.Reduced` value instead of the marker map
  `{:cljn-reduced x}`: it is not a map, `deref`/`@` unwrap it, `instance?` and
  `class` recognize it, and a map with that key is an ordinary value (#877).
- The analyzer's runtime query operations (`QueryOp`) live in `ast/query_op.rs`,
  keeping `ast.rs` within its size limit; behavior is unchanged (#859).
- Agent instructions require new GitHub issues to belong to an existing epic via
  the native sub-issue hierarchy.

- Republish the Native × JVM and Protobuf HTTP benchmarks with `pre-release`
  compiler `74b43d6`, measured on 2026-12-11 by `make pre-release-check` (verdict
  APROVADO: no failure or regression against `f1f9100`, 980 matching
  comparisons). Native wall-time totals move within tolerance: Cracking 3.25 →
  3.30 s, Cormen 9.26 → 9.36 s, Exercism 8.96 → 9.08 s; native compilation is
  about 5% slower in each suite. HTTP native throughput at 32 connections is
  136,445 req/s (was 136,988) against 35,061 on the JVM (was 34,303), with the
  native P99 at 0.51 ms (JVM 2.19 ms). The Exercism inventory, rerun on the same
  compiler, is unchanged at 42/101 practice references, 10/13 concept exemplars
  and 179/493 checkout files. README, snapshot, suite reports, provenance,
  charts, page data and the project-page HTTP note are updated.

### Removed

- The Portuguese `DECISOES_ARQUITETURAIS_DE_ALTO_RISCO.md` high-risk decision
  survey is removed from the repository root.

### Performance
- Publish the ten-round Native × JVM and Protobuf HTTP measurements of
  compiler `12dc182` (2026-12-25, `make pre-release-check`, APROVADO), with 980
  matching checksums and updated provenance, inventories, charts, the
  individual production comparison and documentation. Against production
  (`1200b86`), Cormen/CLRS wall time falls 23.8% and CPU 24.4%, Cracking wall
  time 6.8% and CPU 9.2%, Exercism wall time 3.6%, and native compilation 63%;
  median RSS rises 3.6–6.0% with the slab heap, and native HTTP throughput at
  32 connections stays within noise (151,364 to 150,581 req/s). Exercism
  reference solutions that compile rise from 68 to 79 of 101.
- An `if` whose test is a literal of fixed truthiness compiles to the branch it
  takes (#1369). `cond` expands as on the JVM, `(if :else expr (cond))`, and its
  `:else` test no longer materializes the keyword and calls the runtime
  truthiness test on every evaluation; both branches are still analyzed, and
  `macroexpand` is unchanged. `cracking/05-integer-square-root` drops from 3.65
  to 3.30 billion user instructions, the level of master.
- `(if (int? x) ...)` tests the fixnum tag bit in line and calls the runtime
  only for other values, and `even?`/`odd?` answer a Long or Byte without
  calling `integer?`, and `odd?` without calling `even?` (#1370). The
  `cracking/05-power-of-two` and `06-modular-power` benchmarks drop from 5.88
  and 3.16 to 2.71 and 1.90 billion user instructions, 25% and 18% below master.
- The native heap pops a size class's free list in line on allocation and no
  longer reads the slab's sweep state per object (#1371). A collection frees
  each dead object by the slab bitmaps in one pass, finalizing it and putting
  its slot on its class's free list in address order, instead of freeing it
  and sweeping its slab again on the next allocation (#1372); a dead string,
  symbol or keyword with its text in line skips `gc_finalize`. Each page of a
  slab header holds the allocation and the mark words of the same 256 KiB, so
  a lightly used class touches one bitmap page instead of two (#1374). Against
  the slab heap of #1316, `exercism/03-hello-world` drops from 8.78 to 7.46
  billion user instructions and `cormen/04-merge-sort` from 6.97 to 5.93; the
  rewrite-clj extreme cases keep their time and memory. The runtime module
  inventory records the heap's new internal symbols.
- `first` and `rest` of a cons cell return its head or tail without the
  register saves and the stack guard of their general path, which runs
  out of line (#1375). `exercism/04-knapsack` drops from 11.94 to 10.56 billion
  user instructions and from 2.41 to 2.07 billion cycles, 4% below master.
- The native heap keeps objects of up to 512 bytes in 1 MiB slabs segregated by
  size class, with an allocation and a mark bitmap per slab, mapped with `mmap`
  (#1316). A collection marks, then frees every unmarked object by the bitmaps,
  finalizing those that own a native resource, and empties the free lists; an
  allocation whose list is empty sweeps the next slab of its class. The global
  list of all objects is gone, so no phase but the mark walks the live heap.
  The protocol lookup cache (#1106) is now two-way set-associative, so two type
  keys of one set no longer evict each other: the new slab addresses had put two
  of the reader's keys on one slot, which made `long-string-1m` take 3.0 s.
  On the rewrite-clj extreme cases, with output unchanged:
  `wide-vector-100k` 25.7 s → 10.9 s, `huge-map-20k` 8.8 s → 3.7 s,
  `big-walk-60k` 6.5 s → 2.9 s, `long-line-positions` 6.1 s → 2.7 s,
  `deep-vector-10000` 2.3 s → 0.95 s, `many-edits` 0.7 s → 0.44 s and
  `deep-list-5000` 0.63 s → 0.33 s; `long-string-1m` stays at 1.3 s. Peak RSS
  stays within 2%, except `huge-map-20k` (166 MB → 178 MB, +7%).

- Give the bootstrap interpreter persistent vectors, maps and sets (#1279).
  `clojure-value` now holds a 32-way vector trie with a tail (`PVec`), an
  array map of up to eight pairs that becomes a hash trie past them (`PMap`),
  and a hash trie set (`PSet`), keyed by the JVM `hasheq` that moved there
  from the interpreter. `conj`, `assoc`, `dissoc`, `get` and `nth` drop from
  O(n) copies and scans to O(log₃₂ n), so a build-time loop that grows a
  collection is no longer quadratic: at 16 000 items the ADR-0031 PoC runs
  the vector workload in 2.36 ms, as fast as the C runtime's 2.52 ms, and the
  map workload in 12.11 ms against 6.06 ms. Hash maps and sets iterate in the
  trie order of the JVM and the compiled program without sorting; `hash-map`
  always builds a hash map and `array-map` an array map of any size, as on
  the JVM. `seq` and `rest` of a list share its cells instead of copying
  them, so walking a list with `seq` and `next`, as `dorun`, `count` of a
  lazy seq and `reduce` do, is linear: `(doall (range 10000))` drops from
  6.2 s to 0.1 s, and the `frequencies` and `lazy_for_large` conformance
  cases now agree in the bootstrap (parity baseline 370 → 372 agreeing
  cases). Four lazy-seq cases that still time out move to #1285.
- Build faster with a warm runtime cache, and without the IR verifier in the
  release compiler (#1245). The runtime cache records which headers produced
  each object, so a warm build no longer preprocesses the whole runtime with
  `cc -E` (27 ms) or hashes the 34 MB `cc1` (14 ms); tools are identified by
  their file stamps. Cranelift's verifier still runs in debug builds and tests.
  A `(println 1)` build drops from 0.26 s to 0.17 s and `nm.clj`, which keeps
  the whole core, from 1.89 s to 1.62 s, and the parallel conformance verify
  from 60.7 s to 43.8 s. The 881 characterization binaries
  are byte-identical. The gold linker saved only 10 ms and changed the binary
  layout, so linking is unchanged.
- Remove the functions a program cannot reach before code generation
  (#662). Each build used to lower the whole compiled core: `(println 1)`
  lowered 1138 functions and now lowers 207, and its build drops from 0.59 s
  to 0.27 s. The parallel conformance verify drops from 119.4 s to 60.7 s.
  Generated machine code is unchanged, because the linker already discarded
  the unreferenced sections; the Cormen A/B is neutral (aggregate wall 1.0056,
  95% CI 0.9934–1.0132). Programs that call `resolve` keep every mapped
  function.
- Cache protocol dispatch results by method and type (#1106). Every protocol
  call used to walk the linked method table, and again for each fallback
  (`java.util.Map`, `clojure.lang.ISeq`, host ancestors, `Object`); a hit now
  costs one slot comparison. Extending a protocol empties the cache. The
  rewrite-clj harness case `huge-map-20k` drops from 9.7 s to about 7.4 s.
- Scale the collector's byte budget by the bytes that survived the last
  collection, instead of by the number of surviving objects (#1105). Objects
  averaging more than 31 bytes made the byte budget fire first, so a large
  live heap was collected after allocating only about 0.65 times its size.
  The rewrite-clj harness cases `long-line-positions` and `huge-map-20k` take
  116 and 119 collections instead of 194 and 196; heaps under 3 MiB, such as
  every Cormen benchmark, are unchanged. The marker counts the live bytes, so
  the sweep loop is the same as before.
- Join with `clojure.string/join` in one StringBuilder (#405), where every item
  used to copy the whole accumulated string. Joining 200 000 numbers and
  300 000 strings drops from over 30 s to 0.1 s.
  `c.clojure_string.join_linear` covers it.
- Build the result of `str` with three or more arguments, including
  `(apply str coll)`, in one StringBuilder (#1104), where each argument used to
  copy the whole accumulated string. `(apply str (repeat 1000000 "a"))` drops
  from over 30 s to 0.1 s. `c.clojure_core.variadic_str_linear` covers it.
- Make `count`, `nth`, `get`, `.charAt` and `subs` constant-time on ASCII
  strings (#1099). The first query records a string's UTF-16 unit count and an
  ASCII flag in its unused header hash, so ASCII unit `i` maps straight to byte
  `i` and `count` stays O(1) for any cached string. Reading every unit of a
  200 000-character string drops from over 60 s to 0.17 s, which unblocks the
  tools.reader string reader that rewrite-clj uses on long input.
  `c.clojure_core.string_ascii_index_linear` covers it.
- Publish the ten-round Native × JVM and Protobuf HTTP measurements of
  compiler `1200b86` (2026-12-22, `make pre-release-check`, APROVADO), with 980
  matching checksums and updated provenance, inventories, charts, the
  individual production comparison and documentation. Against production
  (`74b43d6`), Cormen/CLRS CPU falls 4.8% and its median RSS 18.0%, Cracking
  CPU falls 10.7%, and native HTTP throughput at 32 connections rises from
  136,445 to 151,364 req/s with CPU per request from 7.3 to 6.6 µs.

- `cljn.pedestal.chain/execute` tracks the entered interceptors as a prefix
  index of the interceptor vector and runs the leave phase from it, so a
  successful chain no longer builds a wrapper map per `:enter`, a list of
  entered interceptors or a result map. Stage order, response termination,
  error exclusion, recovery and rethrow are unchanged (#673).

- The HTTP server serializes each response into one output buffer it owns
  and reuses, instead of a malloc, realloc and free per response. A buffer
  grown past 64 KiB by a large response is freed after its send, and the
  buffer is released with the server on close or GC finalization (#672).

- The HTTP response writer formats the status code and `Content-Length` with
  a pure digit writer instead of two `snprintf` calls per response (#676).

- A persistent HTTP connection joins the server's epoll set once,
  level-triggered, and is no longer rearmed with `epoll_ctl` after each
  response, as ADR-0025 prescribes. A keep-alive request now costs one `recv`
  and one `send`; the rearm accounted for 4.2% of the Protobuf server's time
  under 128 connections (#1053).
- A vector literal of more than 32 dynamic items fills one transient with
  `conj!` and freezes it with `persistent!`, instead of one persistent `conj`
  per item that copied the tail and left a vector behind for every item. The
  compiled core's 67-entry `character-digit-blocks` table was built that way
  at startup in every program; a 64-item literal now allocates about 1.5 KiB
  instead of 23 KiB, and small Cracking programs return to the production
  peak RSS.
- The default Linux link adds libm (`-lm`) only when the program reaches a
  `java.lang.Math` operation. Since #996 every executable mapped libm at
  startup, adding about 350 KiB of RSS to each small program; Cracking's
  `02-bit-parity` rose from 1754 to 2272 KiB and failed the pre-release memory
  gate. A first link without libm succeeds whenever `--gc-sections` drops
  `cljn_math`; an undefined libm reference retries with `-lm` and reports that
  attempt's diagnostics. Custom `CC`, JVM and non-Linux builds still always
  link libm.
- Publish the ten-round Native × JVM and Protobuf HTTP measurements of
  compiler `83651dc` (2026-12-18, `make pre-release-check`, APROVADO), with 980
  matching checksums and updated provenance, inventories, charts and documentation.
  The Exercism compiler inventory is 68/101 practice references, 11/13
  concept exemplars and 213/493 checkout files. Native HTTP throughput at
  32 connections is 136,374 req/s and P99 is 0.42 ms.
- Branch on fixnum-literal equality without materializing a tagged boolean,
  preserving equality with boxed numeric values.
- Specialize literal-key `get` and keyword invocation for flat maps using
  interned-key pointer comparisons, with the usual fallback for other receivers.
- Lower `quot` and `mod` by positive power-of-two literals to guarded shifts
  and masks, preserving truncation, floored modulus and boxed-number fallback.
- Short-circuit unequal fixnums and concrete cons operations in the runtime,
  simplify array-map dispatch and use a single unsigned vector bounds check.
- Concatenate three converted strings with a literal final argument in one
  allocation, retaining surrogate normalization and conversion order.
- Lower compiled-core `zero?` and `seq` through native runtime predicates and
  sequence conversion, avoiding repeated numeric class dispatch and lazy
  sequence class lookups while retaining numeric and realization semantics.
- Construct compiled lazy sequences directly from their original thunk, avoiding
  the wrapper closure and temporary fields vector, share the rooted class-name
  symbol, and return cached concrete sequences without rebuilding root frames.
- Keep deferred filter cursors in native lazy objects, eliminating per-cell
  predicate wrappers while preserving lazy realization and callable dispatch.
- Reuse compiled native runtime objects for default builds, keyed by effective C
  source and toolchain identity, with atomic cache publication and a direct
  compilation fallback.
- Place native functions and data in separate Linux object sections and remove
  unreferenced sections at the default native link, reducing the executable
  footprint while keeping reachable code and constants.
- Inline count and indexed reads on both persistent and transient vector
  layouts, and compare tagged fixnums directly using their signed order.
- Precompute live-heap-scaled GC limits at collection boundaries and reduce the
  base byte budget from 4 MiB to 3 MiB. Five paired scale-25 hotspot runs
  preserve checksums and reduce peak RSS without a material execution-time
  regression in the measured workloads.

- The garbage collector's object and byte budgets scale with the objects that
  survived the previous collection (#1010). A program whose live heap keeps
  growing, such as one holding a long realized sequence, now pays amortized
  linear rather than quadratic collection time; small heaps keep the 100 000
  object and 4 MiB budgets. The heap can peak near twice its live objects.

## [0.0.4] - 2026-12-11

### Changed

- `clojure-test-support`, the conformance suite generator, the maintenance scripts,
  the script tests and the benchmark tools now document every item (#715): the case
  runner, manifest validation, workspace snapshots, reader coverage, the pre-release
  check, coverage and hygiene scripts, and the A/B analysis and chart renderers.
  The wiki reference now classifies Python test cases and C `test_` functions as
  tests. Behavior is unchanged.
- Every item in the analyzer, reader, optimization IR, CLI, syntax and diagnostics
  crates now has API documentation (#714). Covered: expression analysis and its
  form builders, the IR passes, printer and verifier, reader internals and syntax
  quote, and the CLI subcommands. The private `def`s of the compiled core gain
  docstrings. Behavior is unchanged.
- Every item in `clojure-interp` and `clojure-value` now has API documentation
  (#713): the evaluator's special forms, invocation and bootstrap macros, the
  destructuring helpers, the build-time regex parser and matcher, the primitives
  and the `clojure.string` natives. The bootstrap `core.clj` functions gain
  docstrings that state their eager, non-JVM behavior (for example, `some`
  returns the item rather than the predicate's value). Behavior is unchanged.
- Every C runtime item now has a contract comment (#712): value-encoding macros,
  object layouts, the allocator and collector phases, vector and HAMT trie helpers,
  the red-black tree, the runtime reader, writers, the printer, HTTP connection
  state and regex parser state. The stale `HttpServer` and sorted-collection
  ordering comments now describe the current layout and order, and the
  `cljn_spread_args` contract sits on its function. No code changes.
- Every item in `clojure-codegen` now carries API documentation (#711): the value
  encoding constants, `FnGen` and its lowering methods, the representation and
  escape-analysis passes in `ir_adapter`, and the runtime ABI declaration. The crate
  overview gains a lowering-flow walkthrough and a module map. The documentation
  describes current behavior and does not change code generation.
- The wiki code reference reads C runtime comments more accurately. A type declared
  as `typedef struct { … } Name;` takes its name from the closing line. An anonymous
  `enum` is named after its first enumerator. A comment that trails a declaration is
  attached to that declaration, and the trailing comment of the line above is no
  longer misattributed to the next item.
- Contributor instructions (`AGENTS.md`, the documentation rule and the documentation
  style guide) state that the project's GitHub wiki is written in English, like all
  technical documentation, with Portuguese diagnostics and CLI output quoted verbatim.
  The detailed internals wiki is planned in epic #685.
- The project page presents release 0.0.4: the version badge, structured-data version and
  stats note read 0.0.4, the snapshot link points to `f1f9100` (2026-12-11), and the
  conformance counters show 776 cases with 711 active. A new feature card, translated
  into the page's seven languages, presents the GHCR compiler image
  `ghcr.io/ewertondcsilv/clojure-compiler` (`edge` on master, one image per release tag)
  with a Docker icon. It shares a row with "Modules and in-memory HTTP" at equal width,
  both with an icon and centered content; at tablet width it spans the row.
- Forms built by reader macros follow the new span contract in
  `specs/READER_SPAN_SPEC.md`: a metadata map spans its descriptors without the
  trivia before the target, the body of `#(...)` spans its parenthesized list without
  `#`, and the head operator of a syntax-quote expansion and the `quote` around record
  constructor arguments have empty spans at the start of their list. A unit test pins
  the spans of every reader macro and checks that every level-A fixture keeps spans
  inside the file and inside their parent forms (#85).
- The HTTP benchmark round takes `CONNECTION_MODE=keep-alive|close` (#679). In
  `close` mode, wrk sends `Connection: close` on every request to both runtimes, so
  the per-request connection cycle stays measurable after ADR-0025. Each round
  records its mode, and `collect-rounds.py` adds a `connection_mode` column, with
  `keep-alive` for rounds recorded before the field. A collector test now runs in
  `make test-http-benchmark-page-refresh`.
- Propose ADR-0025: persistent HTTP/1.1 connections in the native provider through a
  private epoll set per server, without waiting for the general reactor of #59 (#485).
  It amends ADR-0013 §5 and §19.2 of the Pedestal connector spec; the slices are
  #678 (provider) and #679 (benchmark mode).
- `make pre-release-check` keeps the native executables each round measured (#657).
  `benchmarks/cracking/run.sh`, shared by the three suites, retains them when
  `CLJN_BENCHMARK_ARTIFACT_DIR` is set: each executable is hashed after its build and
  before it runs, stored once by SHA-256 under `elf/`, and described in
  `manifest.tsv` with its round, case, scale, profiles, toolchain and input hashes.
  `CLJN_BENCHMARK_ARTIFACT_MAX_MB` (default 2048) bounds the store, and a copy over
  the budget is recorded as `omitted-budget`. The check fails with stage `artifacts`
  when a measured case lacks a row or its copy is missing or corrupt, and reports the
  store in `report.md` and the published provenance (`measured_executables`).
- `make pre-release-check` also compiles the Exercism `references`, `concepts` and
  `all` scopes after `make release`: a case that compiles in production and fails
  in the candidate is a regression, `report.md` and the console summary show the
  PASS/FAIL table and blockers, and a published run refreshes the three Exercism
  compilation reports (`--skip-exercism` omits the stage). Console and stage-log
  lines start with a local timestamp, and statuses and the verdict are colored
  (`--color auto|always|never`, honoring `NO_COLOR` and `FORCE_COLOR`).
- Anonymous function literals follow Clojure 1.12.5 `ArgReader` and `FnReader`.
  Inside `#()`, a `%`-token that is not `%`, `%&` or `%N` (`%0`, `%01`, `%1.5`, `%foo`,
  `%&x`) is the new diagnostic E0038 instead of an ordinary symbol, and `N` is limited
  to 20, the parameter limit the JVM compiler enforces. A nested `#(` is the new
  diagnostic E0037, also inside `#_`. A syntax-quoted placeholder now counts toward the
  arity and becomes an auto-gensym, as on the JVM.
  `a.reader_macros.anonymous_function_{validation,error,nested_error,placeholder_error}`
  are active (#28).
- Symbol and keyword tokens follow Clojure 1.12.5 `symbolPat` and `arraySymbolPat`.
  Tokens that Clojure reports as `Invalid token`, such as `a/`, `/a`, `a:`, `a::b`,
  `:a/` and `:a/1`, are the new diagnostic E0036 over the whole token instead of
  being read as symbols. The array-class symbols `Class/1` to `Class/9` split at their
  last slash. `a.literals.{token_grammar,symbol_error,keyword_token_error}` are
  active (#26).
- Reader metadata is normalized like Clojure 1.12.5 `MetaReader`: `^:k`, `^Sym`,
  `^"str"` and `^[...]` read as `{:k true}`, `{:tag ...}` and `{:param-tags ...}`, and
  chained metadata merges into one map with the outer keys winning, so
  `^:a ^String x` is `^{:tag String, :a true} x`. Printed forms follow `print-meta`
  (`^String x`, `^{:private true} x`, nothing for `^{}`). A descriptor that is not a
  symbol, keyword, string, map or vector, or metadata on a value that cannot carry it
  (`^:m 1`), is now E0027 everywhere instead of only inside syntax-quote.
  `a.metadata.keyword` no longer needs an expected difference, and
  `a.metadata.{metadata_boundary,metadata_error,metadata_descriptor_error,
  metadata_target_error}` are active (#24).
- Unclosed and mismatched set and anonymous-function diagnostics (E0004, E0005)
  name the complete `#{` or `#(` opener instead of only `{` or `(`. Eight new
  `a.collections.*` fixtures cover empty collections with trivia, reading that
  stops at the closing delimiter, and unclosed, mismatched and odd collections;
  `a.diagnostics.delimiter_boundary` is active (#78).
- An unknown `#` dispatch reads a reader tag and its value as Clojure 1.12.5
  `CtorReader` does, instead of failing on its second character. A symbolic tag is
  now E0034 over the complete `#tag` (`#inst` and `#uuid` included), a tag with a
  dot in its name is the record constructor E0035, a non-symbol tag is E0014, and a
  missing value is E0033 over `#tag`; errors inside the value come first. `#:` keeps
  E0014 for namespaced maps. `a.reader_macros.{dispatch_boundaries,
  unknown_dispatch_normal,unknown_dispatch_boundary}` are active (#84).
- A character literal reads its whole token, as in Clojure 1.12.5: the token
  after `\` runs to whitespace or a terminating macro, so `\00`, `\12`, `\(x`,
  `\a#` and `\a'` are E0016 over the token instead of a character followed by
  another form. A character outside the Basic Multilingual Plane, such as an emoji,
  is E0016 like on the JVM, because a Clojure char is one UTF-16 unit.
  `a.literals.character_{tokens,token_error,supplementary_error}` are active (#72).
- String literals accept the complete Clojure 1.12.5 escape grammar: `\b`,
  `\f`, and octal escapes of one to three digits up to `\377`, which stop at
  whitespace, a comma or a macro character like the JVM. A `\uXXXX` surrogate pair
  becomes its supplementary code point; an isolated surrogate is E0008 because
  native strings are UTF-8 (#73). Escape diagnostics now span the escape from its
  backslash, and printed forms escape backspace and formfeed as `\b` and `\f`.
  `\07` used to read as NUL followed by `7`, and `\101` was E0009.
  `a.literals.string_{escapes_complete,octal_range_error,lone_surrogate_error}` are
  active (#25).
- Printed reader forms (`clojure-native read`) render doubles with the
  `Double.toString` text of Clojure 1.12.5: the shortest round-trip digits, with
  scientific notation outside `[1e-3, 1e7)` (`6.02E23`, `4.9E-324`, `1.0E7`)
  instead of every digit of the plain expansion. Float tokens are matched against
  `floatPat` before conversion, and an `N` suffix after a float (`1.5N`, `1E1N`)
  or an `M` after a non-number is E0022 instead of the unsupported-type E0021.
  `a.literals.{double_grammar,double_boundary,double_suffix_error}` are active (#71).
- Every prefix that requires a following form reports E0033 over the prefix when
  the source ends first: metadata `^` and `#^` (the span includes metadata already
  read), syntax-quote, `~`, `~@`, `##` and a bare `#`, joining quote, deref,
  var-quote and discard. These used to be the generic E0002 at the end of the file,
  or E0014 for `#`. `a.diagnostics.incomplete_prefix_*` are active (#86).
- A discard `#_` with no form before the end of the source is E0033 over the
  `#_`, instead of the generic E0002 at the end of the file, matching quote, deref
  and var-quote. `a.reader_macros.discard_error` is active (#76).
- Source whitespace follows `Character.isWhitespace`, as in Clojure 1.12.5: the
  information separators U+001C..U+001F now separate forms, and NEL (U+0085) and
  the non-breaking spaces U+00A0, U+2007 and U+202F are symbol constituents
  instead of separators. A `;` or `#!` comment also ends at a lone CR, so a
  CR-terminated comment no longer swallows the rest of the source. The byte order
  mark stays a symbol constituent. `a.trivia.whitespace_comments` and
  `a.trivia.unicode_whitespace` are active and match the JVM oracle (#75).
- Deref `@x` reads as `(clojure.core/deref x)`, as in Clojure 1.12.5, instead of the
  unqualified `(deref x)`, so a local or referred `deref` can no longer capture it, and
  `a.reader_macros.deref` now matches the JVM oracle. A quote, deref or var-quote with
  no form before the end of the source is the new E0033 over the prefix instead of the
  generic E0002; `a.reader_macros.{quote,deref,var_quote}` scenarios are all active (#77).
- An integer literal with a leading zero is octal, as in Clojure 1.12.5: `052` now reads
  as 42 instead of 52, and `08` or `09` is E0022 instead of 8 or 9 (#17).
- Map and set literals with duplicate entries are rejected while reading, with the
  new diagnostic E0031 at the second occurrence and a note locating the first, as in
  Clojure 1.12.5. Equality follows Clojure. Metadata is ignored. `[1 2]` equals `(1 2)`,
  `0.0` equals `-0.0` and `##NaN` equals `##NaN`; regex literals never match. Before, a
  duplicate set literal was silently deduplicated, and a destructuring map that
  repeated `:as` or `:or` was the analyzer error E0110. `b.collections.sets` now
  builds its set with `hash-set` and is classified `expected-diff` for set print order
  (ADR-0016). `a.collections.duplicate_rejection_*` are active (#27).
- Every pull request now targets the `pre-release` branch, and work branches start
  from an up-to-date `pre-release`; `master` receives work only through a promotion
  pull request. CI also runs on pushes to `pre-release`, Dependabot opens its pull
  requests against `pre-release`, and the changed-line coverage gate diffs against
  `origin/pre-release` by default.

- Republish the Native × JVM and Protobuf HTTP benchmarks with `pre-release`
  compiler `f1f9100`, measured on 2026-12-11 by `make pre-release-check` (verdict
  APROVADO after rejudging the same run with the fixed HTTP schema check: no
  failure or regression against `39c981e`, 70 improvements, 980 matching
  comparisons). Native wall-time totals: Cracking 3.80 → 3.25 s, Cormen 11.25 →
  9.26 s, Exercism 14.57 → 8.96 s; native compilation is about 3% slower in each
  suite. With persistent connections (ADR-0025), HTTP native throughput at 32
  connections rose from 54,357 to 136,988 req/s with the JVM steady (34,302 →
  34,303), CPU per request fell from 17.9 to 7.3 µs and the native P99 is 0.51 ms
  (JVM 2.21 ms). The Exercism inventory, rerun on the same compiler, builds 42/101
  practice references, 10/13 concept exemplars and 179/493 checkout files, with no
  PASS → FAIL transition. README, snapshot, suite reports, provenance, charts, page
  data and the project-page HTTP note are updated.
- Republish the Native × JVM and Protobuf HTTP benchmarks with `pre-release`
  compiler `39c981e`, measured on 2026-12-10 by `make pre-release-check` (verdict
  APROVADO: no failure or regression against `e8f104c`, 980 matching comparisons).
  Native wall-time totals: Cracking 3.92 → 3.80 s, Cormen 11.42 → 11.25 s,
  Exercism 14.95 → 14.57 s; two Cracking protocol cases drop from about 5.9 to
  1.9 MiB RSS, which moves that suite's median RSS from 4.9 to 1.9 MiB. HTTP
  native throughput at 32 connections rose from 47,105 to 54,357 req/s with the
  JVM steady (34,090 → 34,302), CPU per request fell from 20.7 to 17.9 µs and the
  native P99 is 1.84 ms (JVM 2.40 ms). The Exercism inventory, rerun on the same
  compiler, now builds 40/101 practice references, 10/13 concept exemplars and
  177/493 checkout files, with no PASS → FAIL transition. README, snapshot, suite
  reports, provenance, charts, page data and the project-page HTTP note are
  updated.
- Republish the Protobuf HTTP benchmark with compiler `96e3845` (#484, #577 and
  #480 on top of `3f6cc34`), measured on 2026-12-09 in five paired rounds at 32
  connections plus the 1/8/128 sweep. Native throughput rose from 41,243 to
  47,105 req/s (JVM 34,090 in this run), CPU per request fell from 22.8 to
  20.7 µs (JVM 48.7 µs) and peak anonymous memory fell from 4.9 to 4.4 MiB. The
  JVM also measured faster than in the previous run, so most of the native
  timing gain is the quieter machine; the paired throughput ratio rose from 1.35
  to 1.38. The native P99, 2.05 ms, is below the JVM's 2.49 ms in every round.
  The HTTP README, charts, page data and the project-page HTTP note are updated.
- Republish the Protobuf HTTP benchmark with compiler `3f6cc34` (#475–#477,
  #481), measured on 2026-12-09 in five paired rounds at 32 connections plus the
  1/8/128 sweep. Native throughput rose from 35,551 to 41,243 req/s (JVM
  31,486 in this run) and CPU per request fell from 27.6 to 22.8 µs (JVM
  53.7 µs); the P99 values, 2.83 ms native and 3.05 ms JVM, are within the
  round-to-round spread. The HTTP README, charts, page data and the
  project-page HTTP note are updated.
- Republish the Native × JVM benchmarks with compiler `e8f104c` (PR #469: #462,
  #470–#474), measured on 2026-12-08 in ten complete rounds (980 matching
  comparisons). Native wall-time totals: Cormen 23.41 → 11.42 s (JVM 16.64 s),
  Cracking 5.10 → 3.92 s, Exercism 18.71 → 14.94 s; median Cormen RSS
  13.4 → 5.7 MiB. The Protobuf HTTP run now shows native throughput 35,551 req/s
  (JVM 34,461) and a P99 of 2.57 ms (was 5.14 ms; JVM 2.73 ms). README, snapshot,
  suite reports, provenance hashes and the project-page HTTP note are updated.
- Reorganize `specs/ROADMAP_PEDESTAL.md` by delivery step: a short status table,
  the execution rules and the tasks still to register come first, and each step
  has its own section with its gate, tracking and status followed by its delivery
  evidence. Delivery sections move verbatim; no status or measurement changes.

- Accept ADR-0019 (original Pedestal source over an explicit native provider). It
  supersedes the P2/P3 sequencing of ADR-0013 §1/Gate 7; P1 contracts are unchanged
  and each platform dependency (transit, cookies) still needs its own native contract.

- Propose ADR-0024: transitive native compilation of every reachable Clojure
  dependency from a pinned lock, with an on-demand JVM interop boundary only at Java
  code, callbacks and a dependency report (#439); its spike is #437 and its
  slices are #440–#446.

- Amend the proposed ADR-0024 with generic member lowering. Every constructor,
  method, field, `instance?` and `catch` on a non-registry Java class lowers to
  one of five bridge operations. Overloads are resolved by a JDK-only bridge
  class with the `clojure.lang.Reflector` rules, which avoids booting
  `clojure.core` in the JVM (measured at about +300 ms and +50 MB). A build-time
  class index keeps E0140 and E0141. The ADR-0021 registry now grows only for
  hot or natively represented classes, so #430 is closed in favor of the bridge
  (#439, #437). The first part of the #437 spike report is recorded: output
  byte-identical to the JVM under GC stress and sanitizers, no JVM loaded without
  a bridge call, and startup, memory, size and per-call measurements.

- `type` and `class` of maps and sets return their concrete JVM classes
  (`clojure.lang.PersistentArrayMap`, `PersistentHashMap`, `PersistentTreeMap`,
  `PersistentHashSet`, `PersistentTreeSet`) instead of `IPersistentMap` and
  `IPersistentSet` (#417).
- A `catch` class outside the host-class registry is now the build error E0140
  at the class symbol, as on the JVM, instead of a silent catch-all (#357).
  `cljn.io/IOException` is an explicit mapping that selects exactly the values
  thrown directly (the native I/O error maps); `java.lang.IndexOutOfBoundsException`
  is registered and is what a `$n` replacement naming a missing group throws.
  The stdlib and tests replace the `E`/`T`/`IOException` placeholders with
  `Throwable`, and the `with_open`/`with_out_str` error cases catch their user
  `ex-info` with `Exception`.

- `pr`, `prn` and `pr-str` print readably, as on the JVM (#350): strings are
  quoted with the `\"`, `\\`, `\n`, `\t`, `\r`, `\f` and `\b` escapes and
  characters print as `\a` or by name (`\newline`, `\space`, ...) at every level.
  `print`/`println` stay raw, and `str` stays raw at the top level while
  collection elements, nil included, print readably (`(str ["a" nil])` is
  `["a" nil]`). The new runtime entry `cljn_pr` backs `pr`/`prn`. The
  `c.clojure_core.prn.normal` case is now an official JVM-equal case, and the
  new `readable-printing` case covers the three modes.

- `clojure.java.io/resource` no longer throws `:unsupported` (#409, replacing
  the #232 rule): it returns nil for an absent resource, as the JVM does outside
  its classpath, and finds the UTF-8 files embedded from the new repeatable
  `clojure-native build --resource-path DIR` roots (first root wins) as
  `java.net.URL` host objects that `slurp` reads. A missing root or a non-UTF-8
  file is a build error. The `c.clojure_java_io.resource` case is now an
  official JVM-equal case, and the Pedestal differential chain case is active.

- Exercism `log-levels` is an active conformance case after #372 (regex
  `split`); the `date-parser` and `squeaky-clean` xfail reasons name their
  current first blockers (`re-matcher`/named groups, `Character` interop), and
  the Exercism docs state the current 9 active and 4 xfail cases.

- A native regex literal no longer fails with E0100: a literal in the ADR-0022
  dialect compiles (#371). The `regex-validation-deferred` case now expects
  E0151 for `#"["`, and `regex-native-execution` now pins E0150 for a
  lookbehind instead of rejecting every literal.

- Accept ADR-0023 (#368, maintainer, 2026-12-06): a single-threaded
  `core.async` subset for step 5 of the Pedestal roadmap: compiler-owned
  `clojure.core.async` namespaces, channels as host objects with a `ReadPort`
  marker, a FIFO dispatch queue run at `<!!`/`>!!` and program exit (deadlock
  raises instead of hanging), `go` rewritten to continuations at build time, and
  JVM-checked semantics for `take!`, `put!`, `close!` and pending-put limits.

- Update the step-5 Status and Tracking cells of the Pedestal roadmap delivery
  sequence: delivered slices on `master`, the accepted ADRs, the pending ADR-0021
  §7 amendment and the remaining exit blockers (#369, #371, #372, differential
  chain tests).

- Accept ADR-0022 (#370, maintainer, 2026-12-06; REGEX_READER_SPEC now points to
  it): native regular expressions as a closed Java `Pattern` subset compiled to a
  priority NFA
  (linear-time, leftmost-first captures), Pattern host objects, build-time
  E0150/E0151 for literals, the API of slices #371/#372 and the classification
  of the 28 regex literals of the pinned Pedestal corpus (all in the dialect).

- Update the pinned Pedestal native audit baseline and roadmap after #360 and
  #363–#366: the language gap inventory is empty and the interceptor namespaces
  now stop only at `clojure.core.async` and regex; register #379–#381.

- Update the pinned Pedestal native audit baseline and roadmap after #367: the
  slf4j names and `.currentThread` left the host inventory (29 → 24 subjects).

- Record the #381/#379 and #380 slices in the Pedestal roadmap.

- Analyzer unit tests expect the #367 registry entries: `catch Exception` also
  selects ReflectiveOperationException and ClassNotFoundException, and Thread
  registers `getContextClassLoader`.

- Refresh the documented current capabilities (issue #331): the README in English
  and Portuguese, `docs/overview.md` and the project page in its six languages now
  describe user macros, destructuring, `:refer`/`:use` namespaces, multimethods with
  keyword dispatch, dynamic Vars, references, the ~105-function compiled core, the
  compiler-owned `clojure.*` namespaces, `cljn.io`, UTF-16 strings and callable
  collections, and list the current limits (Java interop, regex, lazy sequences,
  bignums, concurrency, runtime `eval`/`require`, metadata, class-based `catch`).
  Page counters: 677 cases in the A–E matrix and 565 active behaviors (previously
  670 and 556). The page copy update was requested by the maintainer.

- Accept ADR-0021 (native host-class registry) and reconcile its string unit: one
  UTF-16 code-unit index everywhere over WTF-8 strings, replacing the scalar-value
  unit of #216 when #322 lands. Register its delivery slices #322–#327 (with #321
  as slice 5) under epic #248 and start roadmap step 5 with them.

- Move the lambda that wraps a fixed-arity primitive used as a value from
  `analyze_symbol_value` in `clojure-analyzer/src/analysis.rs` to
  `prim_values::prim_value_lambda` (tidy for #313). Generated code is unchanged:
  all 98 benchmark objects and the embedded runtime are byte-identical;
  `analysis.rs` drops from 832 to 808 lines.

- Move `binding` analysis from `clojure-analyzer/src/analysis.rs` to a new `binding`
  module (tidy for #283). Generated code is unchanged: all 98 benchmark objects and
  the embedded runtime are byte-identical; `analysis.rs` drops from 889 to 831 lines.

- Update the project page conformance counters to the verified matrix: 670 cases in
  the A–E matrix and 556 active implemented behaviors (previously 528 and 385).

- Move the codegen dispatch of the HTTP, transient and `str-split` primitives,
  each a single direct runtime call, from `clojure-codegen/src/lib.rs` to a new
  `runtime_calls` module (tidy for #290). Generated code is unchanged: all 98
  benchmark objects and the embedded runtime are byte-identical; `lib.rs` drops
  from 3061 to 3049 lines, making room for the runtime type queries of #290.

- Update the project page conformance counters to the verified matrix: 655 cases in
  the A–E matrix and 539 active implemented behaviors (previously 528 and 385).
  Layout, feature copy, translations and the version note are unchanged.

- Add mandatory Rust, Clojure, and C code-quality rules for every AI agent under
  `.claude/rules/`, routed from `AGENTS.md`. They limit function size, nesting, and
  parameters, require modular and unit-testable structure, and require docstrings
  or contract comments on public and non-trivial items. `make docs-check` now
  requires the three rule files.

- Move the OSACA loop analyzers to `scripts/analyze-osaca.sh` and
  `scripts/analyze-osaca-v2.sh`. Their default OSACA binary and output directory
  now resolve from the repository root, so they work from any working directory.

- Move `ROADMAP_PEDESTAL.md` and the founding `start_spec.md` from the repository
  root to `specs/`, update every link to them, and index `start_spec.md` in
  `specs/README.md`.

- Move the agent workflow policies out of `specs/` into the skills that apply them:
  `TDD_WORKFLOW.md` to `.claude/skills/compiler-tdd/references/`,
  `DOCUMENTATION_STYLE.md` to `.claude/skills/compiler-documentation/references/`,
  and `TIDY_FIRST.md` to a new `tidy-first` skill. Rewrite the `compiler-tdd` and
  `compiler-documentation` skills as step-by-step workflows, list `tidy-first` in
  `AGENTS.md`, and point every link and the `make docs-check` policy checks at the
  new paths. Compiler specifications remain in `specs/`.

### Fixed

- The keep-alive descriptor test no longer fails on a loaded CI runner (#710). Closes
  of dropped clients can lag behind new requests, and CI recorded bursts of +15
  descriptors that returned to the baseline. The test now requires the count to
  settle back to the baseline within five seconds after 300 connections, which a
  real leak never does.

- `make pre-release-check` judges HTTP rounds that carry the `connection_mode` column
  of #679 again. The schema check rejected them, which aborted the whole judgment
  with `FALHA` and no findings; only `keep-alive` rows, the production protocol, are
  judged.
- The runtime EDN reader behind `read-string` rejects an integer outside the fixnum
  range as catchable `:invalid-input` instead of overflowing into a wrong value, and
  no longer leaks a list buffer when a nested form fails. Comparing empty names no
  longer passes NULL to `memcmp`, and the allocator no longer adds an offset to a
  NULL slab pointer. The reader fuzzer found all four (#89).
- `read-string` and `read` in compiled programs separate forms with the same
  whitespace as the compiler reader (#75): the runtime EDN reader now decodes UTF-8
  and accepts the Unicode separators of `Character.isWhitespace`, keeps NEL and the
  non-breaking spaces inside tokens, and ends a `;` comment at a lone CR, so the same
  text no longer reads differently at build time and at run time.
  `c.clojure_core.read_string.unicode_trivia` is active and matches the JVM (#621).
- `=`, `<`, `<=`, `>` and `>=` called directly with one argument, or with three or
  more, compile instead of failing with E0105. They call the comparison's variadic
  function, so each argument is evaluated once, left to right, and `(< x)` is `true`,
  as on the JVM; two arguments keep the inline primitive, and no argument keeps
  E0105. `c.clojure_core.variadic_comparison_calls` is active (#644).
- The runtime C HTTP fuzz harness roots the response maps it builds; under
  `CLJN_GC_STRESS=1` an unrooted map could be collected and its memory reused by the
  next keyword, which storing short text inside the object (#479) exposed.
- The coverage ratchet passes again on `pre-release`: unit tests now cover
  `line_col_of` for offsets inside a UTF-8 character and the metadata errors of
  syntax-quote expansion for wrappers built after reading.
- Diagnostics count a lone CR as a line break, like LF and CRLF, as Clojure's
  `LineNumberingPushbackReader` does: in a CR-only source every error used to
  point at line 1 with a growing column and print the whole file as its context
  line. The duplicate-literal note (E0031) uses the same rule through the new
  `clojure_span::line_col_of` (#620).
- Placeholders of a form discarded inside `#()` count toward the function's
  parameters, as in Clojure 1.12.5: `#(+ 1 #_ %)` takes one argument instead of
  none, so calling it with one argument no longer fails with an arity error.
  `a.reader_macros.discard_{complete,placeholders,malformed_error}` are active (#76).
- Printed reader forms (`clojure-native read`) name `\backspace` and `\formfeed`
  for U+0008 and U+000C. NUL used to print as `\backspace` and now prints as
  itself, so the output reads back to the same character (#19).
- Align the five general CI jobs with the image's Rust 1.97.1 toolchain and fetch
  complete history for the coverage diff gate. Exercise the conformance executable
  through offline process tests so its entry point participates in the existing
  per-file coverage gate (#626).
- Cover protocol-query lowering errors and the native stream/codec descriptor
  contracts that the per-file coverage gate also reported as untested (#626).
- Restore historical coverage ratchets with reader/interpreter command, value
  formatting/equality and isolated oracle/filesystem regression tests. Native CLI
  tests reuse the existing locked `tempfile` package as a test-only dependency (#626).
- Accept correctly mirrored Rust unit tests from nested source modules while
  retaining the layout guard's inline-module and missing-file checks (#626).
- Preserve the conformance engine's historical coverage limits across its prior
  module split: check the weighted aggregate of all seven extracted modules and
  reject missing members instead of requiring executable lines in its facade (#626).

- Propagate Rust/C source-discovery failures from `docs-check` instead of skipping
  structural documentation checks and potentially reporting success when ripgrep
  is missing or fails. Add isolated failure/normal-path regression tests to the
  regular test gate (#623).
- Isolate publication-test Git subprocesses from hook-local repository variables,
  preventing temporary fixtures from committing or updating refs in the caller's
  worktree. Cover fixture creation and publisher ancestry checks with a disposable
  foreign-repository regression (#623).

- The agent story-point guard asks GitHub for the one issue and its project
  items instead of listing up to 10,000 Roadmap items. The listing cost more
  GraphQL points than the hourly budget had left, so the guard failed and
  blocked `git push` through the pre-push hook. One query now costs one point.
  An issue without labels no longer shifts the title into the labels field.
  That shift let an unlabeled `Epic:` issue past the epic block and printed an
  empty URL.
- NaN and the infinities print as `##NaN`, `##Inf` and `##-Inf`, as on the
  JVM, instead of the C library's `-nan`/`inf` (#471).

- `defmulti` with a docstring or attribute map (#391): `(defmulti name "doc"
  {:attr 1} dispatch-fn)` used the docstring as the dispatch function; both
  are now skipped as on the JVM.

- User macros used as steps of `->`, `->>`, `some->`, `some->>`, `cond->` and
  `cond->>` receive the threaded argument (#379): the user-macro stage threads
  these core forms first, as the JVM expands the outer form first, so
  `(-> ctx (chain/bind *x* v))` no longer fails with E0130. Fixture
  `level-b-semantics/macros/threading-user-macros`.

- `finally` now runs when a `catch` clause throws, and the in-flight exception
  stays rooted while `finally` runs (#325).

- The native HTTP listener uses a `SOMAXCONN` backlog instead of 16 (issue #344).
  The server accepts one connection at a time, so with more than 16 concurrent
  clients the accept queue filled up and Linux dropped the final handshake ACK,
  stalling those requests for a TCP retransmission (200 ms or more) or a 1 s SYN
  retry. A runtime test now queues 64 handshakes without accepting.

- The agent story-point guard reads the whole Roadmap instead of its first 200
  items, so newly added issues are no longer reported as untracked (issue #346).

- The garbage collector frees the text of collected keywords (issue #223). Every
  evaluation of a keyword literal allocates a keyword whose text buffer the sweep
  never released, so memory grew with every evaluation: the native Protobuf HTTP
  server of the #333 benchmark retained about 1.6 KiB per request and was killed by
  its 1 GiB cgroup limit within a minute of load. A loop over 20.2 million keyword
  evaluations now peaks at 7.8 MB instead of 636 MB.

- `rest`, `seq` and `vals`-style walks of a sorted map could lose an entry under
  garbage-collection pressure: the fresh `[k v]` vector was not rooted while its
  list cell was allocated (found by the #316 GC-stress case).

- `defrecord` inline protocol methods were silently ignored, so calling them
  failed at run time with `protocolo não implementado` (issue #303). They now
  become an `extend-type` with the record's fields bound by name in each method.

- Variadic primitives used as values had a fixed arity of 2 or were rejected:
  `(apply + 1 [2 3])` failed and `str`, `vector`, `list`, `hash-map` and `hash-set`
  could not be passed as functions (issue #233). As values they now stand for
  multi-arity functions whose two-argument method calls the primitive directly;
  comparisons accept any arity too. The `print` family keeps its diagnostic. The
  analyzer now depends on `clojure-reader` to read these fixed sources.

- A function with a rest parameter called without rest arguments bound `()`
  instead of nil (`((fn [& r] r))` printed `()`); the runtime now binds nil, as on
  the JVM (issue #275).

- `cons` onto a vector, set or sorted collection kept the collection as a raw tail,
  so traversal stopped there: `(cons 2 [3 4])` printed `(2)` and counted 1 (issue
  #287). The runtime now turns such a tail into its seq, as on the JVM; maps stay
  unseqable natively (#216). Covered by a new C ABI harness test.

- Accept `defn`/`defn-` with an attribute map after the name or docstring, and a
  trailing attribute map after multi-arity bodies, as top-level definitions (issue
  #273). They were rejected with `def/defn só é permitido no nível de topo`, which
  left the names unresolved; in the pinned Pedestal corpus this removes the 18-source
  root cause and its cascades (54 → 47 language gaps).

- `compare` ordered unequal vectors by memory address (issue #225); vectors now
  compare as on the JVM, shorter first and then element by element, which also fixes
  sorting and sorted collections with vector keys.

- `keys`, `vals` and `dissoc` no longer read invalid memory on `nil` or non-map
  receivers (issue #224): `(keys nil)`, `(vals nil)` and `(dissoc nil k)` crashed with
  a segmentation fault and now return `nil`, other non-map receivers report a
  runtime error, and `keys`/`vals` of an empty map return `nil` as on the JVM.

- Fix the bootstrap interpreter's `concat`, which accepted exactly two arguments and
  returned the second collection followed by the first reversed
  (`(concat [1 2] [3 4])` gave `[3 4 2 1]`); it is now variadic and returns
  `(1 2 3 4)` as in Clojure.

- Reject a parameter after the rest binding in `fn`/`defn` vectors (`[a & b c]`) and
  `&` used as the rest name with E0110 at the offending element. The compiler
  previously ignored the extra parameter silently; Clojure/JVM rejects both.

- Restore the project HTML and translations to their pre-2026-11-28 format while
  preserving the published performance data and SVGs. Limit future page updates
  to performance information; compiler task progress stays in Markdown guides.

- Preserve apostrophes inside symbols and keywords, and separate numeric token
  boundaries from symbolic tokens for every reader macro (issue #74). Add UTF-8,
  EOF, macro-matrix and native/JVM conformance evidence. The unchanged Pedestal
  interceptor chain now reaches its next reader gap, auto-resolved keywords.

### Added

- Instant literals (#90): `#inst "2026-01-02T03:04:05.678Z"` reads a native
  `java.util.Date` host object. The reader matches the `clojure.instant` grammar
  `yyyy[-MM[-dd[Thh[:mm[:ss[.fraction]]]]]][Z|±hh:mm]`, applies its field checks in
  order (a second of 60 only at minute 59), and computes the epoch milliseconds with the
  hybrid Julian/Gregorian calendar of `GregorianCalendar`, so dates before 1582-10-15
  and in the cutover gap give the JVM values. The literal lowers to
  `(clojure.core/__cljn-inst-literal <millis>)`. An instant prints as
  `#inst "...-00:00"` in UTC, `str` gives `Date.toString` in UTC, it compares and hashes
  by its milliseconds, and the new `inst?` and `inst-ms` recognize it. A non-string
  value or an invalid timestamp is the new reader error E0045 over the value. Unlike
  Clojure/JVM, a quoted `#inst` stays the call form and the default time zone is always
  UTC. Fixtures `a.reader_macros.tagged_inst_{normal,boundary}` are active with the JVM
  oracle `equal`; `a.reader_macros.tagged_inst_error` is active.
- UUID literals (#91): `#uuid "550e8400-e29b-41d4-a716-446655440000"` reads a native
  `java.util.UUID` host object. The reader applies the lenient JDK 21 `UUID.fromString`
  grammar (five hexadecimal groups with an optional `+`, at most 36 characters, wide
  groups truncated to their low bits) and lowers the literal to
  `(clojure.core/__cljn-uuid-literal "<canonical text>")`. A UUID prints as
  `#uuid "..."` in canonical lower case, `str` gives its text, it compares and hashes by
  value, so it works as a map key and set member, and the new `uuid?` recognizes it.
  A non-string value or an invalid text is the new reader error E0044 over the value.
  Unlike Clojure/JVM, a quoted `#uuid` stays the call form and only ASCII hexadecimal
  digits are accepted. Fixtures `a.reader_macros.tagged_uuid_{normal,boundary}` are
  active with the JVM oracle `equal`; `a.reader_macros.tagged_uuid_error` is active.
- Wiki code reference (#686): `make wiki-reference WIKI_DIR=<wiki clone>` runs
  `scripts/wiki_reference/generate.py`, which writes one GitHub wiki page per folder
  and per code file. Every function, method, type, macro and test is listed with its
  signature, visibility, a permalink to its lines and its source doc comment. Rust items
  come from rustdoc JSON (enabled on stable with `RUSTC_BOOTSTRAP=1`, built in
  `target/wiki-reference`), and C, Clojure, Python and shell definitions from lexical
  scanners. Missing doc comments are marked *undocumented* rather than filled in by the
  wiki. Each file page also shows an "At a glance" summary (definitions, public entry
  points, the files that use it, its dependencies, and its test files). Each item lists
  its callers, callees and the tests that exercise it. References are lexical but
  scoped: only uniquely named items, call syntax for functions, item visibility,
  `Cargo.toml` crate dependencies and Clojure `ns` requires. `make test-wiki-reference`,
  part of `make test`, covers the extractors and these reference rules.
- Reader fuzzing (#89): `make fuzz-reader` checks generated and mutated inputs for
  panics, hangs, invalid spans and incremental-read mismatches, with reproducible
  seeds and a versioned regression corpus, and `make fuzz-runtime-reader` runs
  libFuzzer with ASan and UBSan on the runtime EDN reader. CI runs both with a fixed
  budget.
- `clojure_reader::FormReader` reads one top-level form at a time with `read_one`,
  which returns `Ok(None)` at end of input, distinct from a `nil` form, keeps the
  cursor right after the form it returned, and repeats its first error. `read_all`,
  `read_all_with_context` and `read_source` now drive it, so incremental and whole
  reads return the same forms, spans and errors (#92).
- Record constructor literals `#pkg.Rec[...]` and `#pkg.Rec{...}` read as a call of the
  record's `->Rec` or `map->Rec` factory, with the body quoted as data, instead of the
  E0035 rejection; the namespace is the class package with `_` read as `-`. A body that
  is neither a vector nor a map, or a map key that is not a keyword, is the new
  diagnostic E0043, and a namespaced or package-less class stays E0035.
  `a.reader_macros.record_constructor_{normal,boundary}` match the JVM, and the
  constructor, key and arity error cases are active (#23).
- Reader conditionals `#?(...)` and `#?@(...)`: the native features are `:cljn` and
  `:clj`, plus `:default`, and the first matching branch in source order is
  selected; a conditional that selects nothing reads as nothing, and `#?@` splices
  a list or vector into the enclosing collection. Unselected branches are read
  under suppression, so `.cljc` code with `#js` or other unknown tags reads.
  Malformed conditionals are the new diagnostic E0041 and invalid splicing E0042,
  replacing E0013. The JVM oracle reads with `{:read-cond :allow :features #{:cljn}}`
  (#12).
- Namespaced map literals: `#:ns{...}`, `#::{...}` in the current namespace and
  `#::alias{...}` through a static alias qualify simple keyword and symbol keys,
  strip `_/`, and keep other keys, values and nested maps, as Clojure 1.12.5 does.
  A missing or non-simple namespace is the new diagnostic E0039 and a namespace
  without a following `{` is E0040 (#20).
- Array class symbols (`String/1`, `java.lang.String/1`, `long/2`, `a/b/1`) have
  active conformance cases equal to Clojure 1.12.5, including metadata tags, map
  keys and parameter hints, and `String/0` is E0036 like the JVM's invalid token
  (#81).
- The native HTTP listener can bind an address other than 127.0.0.1:
  `(http-server-open port host)` takes an IPv4 literal, and
  `cljn.pedestal.service/start!` reads `:host` (an IPv4 literal or `localhost`), so
  `"0.0.0.0"` serves from inside a container without a proxy. An invalid host, or a
  name or IPv6 address, throws `{:kind :invalid-host}` before any socket is created;
  without a host the listener keeps binding 127.0.0.1 (#645).

- A response header may carry several values: a vector of strings, such as
  `{:set-cookie ["sid=1" "theme=dark"]}`, emits one `name: value` line per element,
  in vector order, from `serialize-http-response` and the native HTTP server. An
  empty vector, or an element that is not a string or holds CR, LF or NUL, throws
  `{:kind :invalid-header}` (#646).

- Programs without an HTTP server can stop cleanly on `SIGTERM` or `SIGINT`.
  `(cljn.process/stop-handler!)` installs the handler the server already used, and
  `(cljn.process/stop-requested?)` reports the request, so a worker loop such as a
  Kafka consumer leaves through its normal path, runs its `finally` and exits
  with status 0 instead of 143. Without the handler the signals keep terminating the
  process, as before (#647).

- Hexadecimal (`0x2a`), octal (`052`) and explicit radix (`2r101010` through `36rZ`)
  integer literals, with either sign and prefix case, as in Clojure 1.12.5. In an
  explicit radix `N` is a digit (`36rZN` is 1283); after hexadecimal or octal digits it
  is the BigInt suffix (E0021). A radix outside 2–36 or a digit outside the radix is
  E0022, and a value outside `i64` is E0021 instead of an approximation.
  `a.literals.radix_integer_{normal,boundary,error,leading_zero_error}` are active (#17).
- The reader rejects reader-eval `#=form` in every mode with the dedicated diagnostic
  E0032, spanning only the `#=` prefix: the following form is never read, resolved or
  evaluated, also inside collections, syntax-quote and `#_`. Clojure/JVM evaluates it
  when `*read-eval*` is true; this security policy is a documented divergence.
  `a.reader_macros.reader_eval_{boundary,error}` are active (#83).
- The symbolic float values `##Inf`, `##-Inf` and `##NaN`. As in Clojure 1.12.5, `##`
  reads one complete form, so whitespace or metadata may come before the name. Any other
  name or form is the new diagnostic E0030. Printed reader forms
  (`clojure-native read`) now write non-finite floats the same way instead of
  `inf`/`NaN`. `a.literals.symbolic_value_{normal,boundary,error}` are active (#18).
- The deprecated legacy metadata dispatch `#^meta form`, which Clojure 1.12.5 still
  reads, produces the same form as `^meta form`, including shorthands, chaining and
  errors. `a.metadata.legacy_metadata_{normal,boundary,error}` are active (#79).
- Octal character literals `\oNNN`: one to three octal digits up to `\o377`, as in
  Clojure 1.12.5. More than three digits, a non-octal digit, or a larger value is
  E0016 over the whole token; a lone `\o` is still the character `o`.
  `a.literals.octal_character_{normal,boundary,error}` are active (#19).
- The reader rejects the unreadable printed-object form `#<` with the dedicated
  diagnostic E0029, spanning only the `#<` prefix and never reading the object text,
  also inside collections and `#_`; `a.reader_macros.unreadable_{boundary,error}` are
  active (#82).
- `scripts/asm-patterns.py` counts generated-code patterns in the compiled Clojure
  functions of a native binary: `gc_sp`/`gc_stack` address materializations and
  their spills, direct and indirect calls, `%rsp` traffic, frame sizes and tag
  tests. It also ranks functions and prints one function's disassembly;
  `make test-asm-patterns` runs its offline tests.
- `make pre-release-check` (`scripts/pre-release-check.py`) runs every test stage,
  ten Native × JVM rounds and the Protobuf HTTP benchmark. It then judges the
  results against the production data published on `origin/master` and returns
  `APROVADO`, `REGRESSAO`, `FALHA` or `INCONCLUSIVO`. When approved, it publishes
  the CSVs, page data, provenance, charts and README totals tables. `--reference`
  also accepts another Git ref or a directory with the published layout.

- Add an amd64 compiler Docker image with pinned Rust/base images, an installed C
  toolchain and offline non-root build/stdlib/GC/ownership smoke tests (#612).
  Add a separate GHCR workflow that prepares fresh runners and publishes the
  tested artifact from master or a pushed Git tag in master's history. It protects
  existing SHA/version image references and verifies pull/run before promoting
  the development `edge` tag for master builds. Git tags publish matching image
  names without moving `edge`; deleted tags skip builds. Publication starts after
  merge; automatic release aliases and supply-chain gates remain tracked by #95.

- `extend-protocol`/`extend-type` on `java.util.Map` and `Object`, and `reify` of
  `clojure.lang.IReduceInit` (#462).
  - `Map` covers every native map, and records without their own implementation
    fall back to it, as on the JVM.
  - `Object` is the default for every non-nil value; `nil` stays separate.
  - `satisfies?` sees both fallbacks.
  - A reified `IReduceInit` is consumed by `reduce` with an init value. The
    check costs ordinary collections one non-allocating primitive call.
  - The original `ring.util.codec` now compiles and runs with JVM-identical output
    (`d.pedestal.ring_codec`).

- `letfn` binds mutually recursive local functions with multiple arities, `recur`,
  destructuring and closures over enclosing locals (#465). The documentation
  already listed it as supported.

- Byte arrays, `Charset`, `String` over bytes and Base64 for `ring.util.codec` (#452).
  - `byte-array`, `aget`, `aset` and `alength` work on native byte arrays. `aset`
    mutates in place, and `aget`/`seq` read signed `java.lang.Byte` items.
  - `Integer/valueOf` with a radix and `.byteValue` truncation.
  - `Charset/forName` for UTF-8, accepted wherever a charset name was
    (`getBytes`, `URLEncoder`, `URLDecoder`).
  - `(String. bytes [charset])` decodes UTF-8, replacing malformed input.
  - `java.util.Base64` basic `getEncoder`/`getDecoder` with the JDK's error messages.
  - Other charsets throw `UnsupportedCharsetException`/`UnsupportedEncodingException`.
- `java.util.StringTokenizer`, `(MapEntry. k v)` as the native `[k v]` entry,
  `String.contains` and `String.indexOf` of an integer code point for
  `ring.util.codec` form decoding (#453).

- `DECISOES_ARQUITETURAIS_DE_ALTO_RISCO.md` (Portuguese) records 28 construction
  decisions that risk failures, JVM incompatibility or costly evolution, with code
  evidence, a 159-expression native/JVM differential probe, `clojure.core` coverage
  (383 of 600 functions unresolved as values) and a suggested order of attack.

- `build --jvm-interop` enables the generic JVM bridge (ADR-0024, #459; promoted from
  spike #437).
  - Constructors, methods, static methods, static fields, `instance?` and `catch` of
    any Java class outside the host-class registry call an on-demand JVM. The
    binary loads `libjvm` from `JAVA_HOME` only on its first Java call.
  - Overloads follow the `clojure.lang.Reflector` rules in a JDK-only class.
  - Scalars and strings are copied, and other Java objects are handles that the
    collector releases.
  - Java exceptions arrive as handles of the throwable, so `catch` matches by JVM
    hierarchy.
  - `--jvm-classpath` records the classpath for third-party classes.
  - A missing JVM is the catchable `:jvm-unavailable`.
  - Builds without the flag are unchanged.
  - `make test-jvm-bridge` runs the JDK-dependent tests.

- Native `java.lang.Byte` values (#461): `byte` (range-checked, throwing
  `IllegalArgumentException` "Value out of range for byte: n") and `unchecked-byte`
  return an immediate Byte that arithmetic widens to a Long, that `=`, hashed
  collections and `compare` treat as the Long of the same value, and whose `class` is
  `java.lang.Byte`. `format` gains `%x`, `%X` and `%o`, widths and the `-`, `0` and
  `,` flags, rendering a negative Byte in 8-bit and a Long in 64-bit two's
  complement, as the JVM does. `(instance? Long x)` is now false for Bytes. New
  runtime entry `cljn_unchecked_byte`.

- Protobuf example Make targets for optimized build, systemd start/stop, wrk load,
  memory monitoring and payload checks (#425). Commands share port 18091 by default;
  the example reads PORT at runtime while retaining its default port 18081.

- `java.io.File` over native paths (`getPath`, `getName`, `getParent`,
  `getAbsolutePath`, `getCanonicalPath`, `exists`, `isDirectory`, `isFile`,
  `length`, `lastModified`, `delete`, `listFiles`, `File/separator`,
  `File/separatorChar`; `str` is the path) and `instance? java.io.Closeable` over
  native closeable values. `ring.util.request` now builds: 37 of 65 pinned
  sources (#431).

- `future` and `future-call` for the single-threaded runtime: the body runs on the
  calling thread before `future` returns, and `deref` returns its value or throws
  `java.util.concurrent.ExecutionException` over what it threw; also `future?`,
  `future-done?`, `realized?` of a future and a no-op `shutdown-agents`.
  `PipedInputStream`/`PipedOutputStream` form a pipe without a buffer limit, and
  `String.getBytes` returns UTF-8 bytes, so `ring.util.io/piped-input-stream`
  works (#432). The `e.concurrency.future_api` case is promoted from xfail, and
  `e.concurrency.promise_deliver` records the remaining `promise`/`deliver` gap.

- `String` members `replace` (chars or strings), `replaceAll`, `toLowerCase`,
  `toUpperCase` and `equalsIgnoreCase` (ASCII case mapping), and `Long/valueOf`,
  as used by Ring's codec, request and response helpers (#434).

- Ignored project scratch directory `temp/` with `make temp` and `make clean-temp`,
  which empties it and prunes Git worktrees kept there.

- Macro helpers evaluated at build time can call `clojure.string` (`replace`,
  `split`, `join`, case, `trim`, `blank?`, affix tests) through `:require … :as`
  aliases, with regex matching over a documented ADR-0022 subset; a skipped
  build-time definition now reports its reason in the E0130 note (#429).

- The Pedestal corpus pins the 21 reachable Ring namespaces (`ring/ring-core` 1.15.4
  and `ring/ring-codec` 1.3.0) byte-exact with their MIT license texts, and the
  audit builds them: 36 of 65 pinned sources build (#428).

- `java.nio.ByteBuffer` (`wrap`, `allocate`, `capacity`, `position`, `limit`,
  `remaining`, `hasRemaining`) and `java.nio.channels.Channels`
  (`newChannel`, `newInputStream`, channel `.write`/`.close`) over the native byte
  streams (#422). `io.pedestal.service.impl` now builds.
- `java.io` stream views over the native byte streams (#413):
  - `ByteArrayOutputStream` (`.write`, `.toByteArray`) and `ByteArrayInputStream` (`.read`);
  - `PushbackInputStream` (`.unread`);
  - `InputStreamReader` (UTF-8, eager) and `PushbackReader`;
  - `OutputStreamWriter`, which can be bound to `*out*`;
  - `.flush`/`.close`;
  - `java.io.IOException`/`EOFException` as Throwable classes.

  `type` names `ByteArrayInputStream`/`ByteArrayOutputStream`, and `instance?`
  follows `InputStream`/`OutputStream`, as `io.pedestal.service.impl` and
  `io.pedestal.http.body-params` use them.
- Multimethods with class dispatch values select the most specific superclass or
  interface of the dispatch value, as `isa?` does on the JVM (#417), so
  `io.pedestal.http.route.definition.terse` dispatches `(type constraint)` to
  `String`, `clojure.lang.APersistentMap` and `clojure.lang.PersistentVector`.
  The JVM hierarchy of the classes `type` reports is a runtime table (new
  fragment `105_class_hierarchy.c`), its class names are values, and a run-time
  `instance?` accepts superclasses and interfaces. Unrelated matches throw
  `{:kind :ambiguous-dispatch}`. All ten routing namespaces of the Pedestal
  corpus now build.
- `String.startsWith` (with and without offset) and `String.endsWith` over UTF-16
  units (#419), as `io.pedestal.http.route/url-for` checks a path's leading `/`.
- `extend-protocol`/`extend-type` accept the `clojure.lang` abstract classes
  `APersistentVector`, `APersistentMap` and `APersistentSet` (every native vector,
  map or set, not records) and the interface of a program protocol (#416): as on
  the JVM, extending `ExpandableRoutes` to `RoutingFragment` reaches every record
  that implements `RoutingFragment` inline, unless the record implements
  `ExpandableRoutes` itself. `io.pedestal.http.route` now builds past its
  `extend-protocol`.
- The one-argument `(repeat x)` returns an infinite native seq (#415), a
  `clojure.lang.Repeat` host object that `first`, `rest`, `next`, `seq`, `take`,
  `interleave`, `map` and `zipmap` consume item by item, as
  `io.pedestal.http.route.path` joins path parts. `count`, `str` and printing
  throw the catchable `{:kind :infinite-sequence}` where the JVM never returns.
  With #394, 8 of the 10 Pedestal routing namespaces build; the audit baseline
  now records 28 of 44 sources building.

- Compiled `clojure.core`: `merge-with`, `number?`, `true?`, `false?`,
  `some-fn`, and eager `take-while`, `split-with` and `interleave` (#394), as
  `io.pedestal.http.route` and its definition namespaces call them. `some-fn`
  keeps the JVM's argument order and its falsey result for up to three
  predicates and arguments. The 11 routing namespaces now stop at the next gap,
  the one-argument infinite `repeat`.

- `java.net.URLEncoder/encode` and `java.net.URLDecoder/decode` with UTF-8
  (#327), as `io.pedestal.http.route` encodes and decodes query parts: JDK
  unreserved characters, `+` for space, `%XX` of UTF-8 bytes, U+FFFD for
  malformed input as `new String(bytes, UTF_8)` gives, and the JDK's
  IllegalArgumentException messages for illegal or incomplete escapes. Another
  charset throws `:unsupported-host-call`. The `java.io` stream views of #327
  moved to #413 (roadmap step 6).

- Differential run of the original Pedestal interceptor chain (#408):
  conformance cases may declare `run.source_roots` (relative to `tests/`),
  passed to the native build as `--source-path` and appended to the oracle
  classpath. The new `level-d-pure-libraries/pedestal/interceptor-chain` case
  runs the unmodified `io.pedestal.interceptor.chain` and is active, equal to
  the JVM byte for byte, after #409.

- `print-method` (#391): a compiled-core multimethod on `class` that `pr`,
  `prn`, `print`, `println`, `pr-str` and `str` call for every record and host
  object they print, also inside collections, so a user `defmethod` such as
  Pedestal's `#Interceptor{:name ...}` replaces the native form; `:default`
  writes the native form. Methods write with `.write` on the `java.io.Writer`
  (newly registered), and `(.field r)` reads a field declared by a program
  record. With #392 and #393, `io.pedestal.interceptor` and
  `io.pedestal.interceptor.chain` build: 20 of 44 corpus sources (was 16).

- Protocol methods through their interface (#393): `(.method ^ns.Protocol x
  args)`, whose hint names a program protocol that declares the method, calls
  that protocol method, as Pedestal's `component->interceptor` does with
  `.enter`/`.leave`/`.error`; such a hint takes precedence over a host member
  of the same name, and other hints keep the ADR-0021 registry lowering.

- `fn`, `defn` and `defn-` condition maps (#392): a map followed by more
  body forms runs each `:pre` form as an `assert` before the body and each
  `:post` form as an `assert` with `%` bound to the result, as the JVM `fn`
  macro does, including destructured and multi-arity methods.

- Native regular expression API (#372, ADR-0022 item 6): `re-pattern` and
  `Pattern/compile` compile at run time and throw PatternSyntaxException for a
  pattern that is invalid or outside the dialect; `re-seq` (eager, one code
  point past an empty match); `Pattern/quote` and `.pattern`;
  `clojure.string/split` with Java's limit and trailing-empty rules, and
  `replace`/`replace-first` with a Pattern and a Java replacement string (`$n`,
  `\`) or a function of the groups, plus a literal `replace-first`. The engine
  reports each match's start, and two internal cursor primitives
  (`cljn_regex_slice`, `cljn_regex_next`) copy the text between matches. The
  pending `split` case is now an active JVM-equal contract.

- Update the pinned Pedestal native audit baseline and roadmap after #372: the
  regex inventory is empty, 16 of 44 sources build (was 6), the interceptor
  namespaces stop at `print-method` (#391), `interleave` joins #394, and #399
  (integer literal forms) is registered.

- Native regular expressions, first slice (#371, ADR-0022): regex literals
  compile to `java.util.regex.Pattern` host objects through a C runtime engine
  (Thompson construction, priority Pike VM: leftmost-first captures in linear
  time, code-point matching, Java's line-terminator, `\b` and zero-length
  iteration rules, flags `i`/`s`/`m`/`x`); each literal is one identical
  Pattern; `str` gives its source and printing `#"…"`. `re-matches` and
  `re-find` take a pattern and a string. The analyzer checks every literal at
  build time against the same grammar, through a pattern table shared with the
  runtime's tests: E0150 outside the dialect, E0151 for an invalid pattern or
  one above the limits (now including 16 nested loops over sub-patterns that
  match "", an ADR-0022 amendment). `java.util.regex.Pattern` and
  `PatternSyntaxException` (under IllegalArgumentException, so `catch` clauses
  of its superclasses select it) join the host-class registry. `re-pattern`,
  `re-seq` and the `clojure.string` regex functions follow in #372.

- Update the pinned Pedestal native audit baseline and roadmap after #371: the
  regex-literal, `re-matches` and `Pattern` subjects left the inventory, and the
  interceptor namespaces now stop first at `clojure.string/split` (#372).

- Native single-threaded `clojure.core.async` subset (#369, ADR-0023):
  compiler-owned `clojure.core.async` and `clojure.core.async.impl.protocols`
  namespaces with `chan`, `put!`, `take!`, `close!`, `<!!`, `>!!`, `go` with
  `<!`/`>!` (rewritten to continuations at build time; unsupported park
  positions are E0100), `ReadPort`/`WritePort` for `instance?`, a dispatch queue
  run at `<!!`/`>!!` and at program exit, and a deadlock IllegalStateException
  instead of a hang. `io.pedestal.interceptor.impl` now builds unchanged.

- Update the pinned Pedestal native audit baseline and roadmap after #369 and
  register the gaps it exposed: #390 (binding capture in queued work), #391–#393
  (`io.pedestal.interceptor`) and #394 (`io.pedestal.http.route`).

- `with-bindings` and `with-bindings*` (#380): rebind the Vars of a map built at
  run time, such as the `:bindings` of `io.pedestal.interceptor.chain`, for the
  extent of a body, restoring them on return and on exceptions; every key is
  checked before any Var changes. A Var of a global `def` now carries a setter;
  as with `binding`, any `def` can be bound natively where the JVM requires
  `^:dynamic`, and a `defn` Var throws IllegalStateException with the JVM's
  message. Fixture `level-b-semantics/references/with-bindings`.

- `conj` with no arguments (`[]`), one collection (returned unchanged) or several
  items (#381), called directly and as a value through `apply`, `reduce` or a
  local, as on the JVM; the two-argument call keeps its primitive. Fixture
  `level-c-stdlib/clojure-core/conj-arities`.

- Native slf4j provider (#367): `org.slf4j.LoggerFactory/getLogger`,
  `org.slf4j.Logger` (level checks and `trace`…`error` with a message and an
  optional Throwable), `org.slf4j.MDC/getMDCAdapter` and
  `org.slf4j.spi.MDCAdapter` compile after `:import` and behave like the pinned
  reference provider slf4j-simple 2.0.17: `[main] LEVEL name - message` lines on
  stderr, default level info, one cached Logger per name and a no-op MDC. The
  `CLJN_LOG_LEVEL` environment variable (trace, debug, info, warn, error, off)
  sets the threshold; a Throwable prints its text without frames, and slf4j
  format arguments are unsupported. `Logger` and `MDCAdapter` are
  `extend-protocol` targets. Registering these third-party names is a proposed
  amendment to ADR-0021 §7, pending maintainer acceptance. For
  `io.pedestal.log/maybe-init-java-util-log`, `(. Class member)` and
  `(.. Class member ...)` call a registered static when the target names its
  class, `Thread.getContextClassLoader` returns a class loader whose `loadClass`
  throws ClassNotFoundException (registered with ReflectiveOperationException),
  and `Class.getMethod`, `Method.invoke` and `make-array` compile but throw
  catchable `:unsupported` errors. Fixture
  `level-e-ecosystem/java-interop/slf4j-logger-mdc` (JVM-equal stdout and
  stderr); CLI E2E `slf4j_provider`.

- Var objects and `eval` (#366): `(var x)`/`#'x` of a top-level definition gives
  one interned `clojure.lang.Var` per qualified name, which `deref`/`@` read
  (including a dynamic `binding`), `var?` recognizes and `str`/`pr` print as
  `#'ns/name`. `Var`, and the other leaf host-object classes (`PersistentQueue`,
  `Thread`, `StackTraceElement`, `AtomicLong`), are `extend-type`/`extend-protocol`
  targets. `eval` always throws a catchable `ex-info` with `:kind :unsupported`.
  Fixture `level-b-semantics/references/var-objects`; CLI E2E `var_objects`.

- Queues, `peek`, `pop` and `filterv` (#363): `clojure.lang.PersistentQueue/EMPTY`
  (with `:import`) is a FIFO queue that `conj` extends at the back and `peek`/`pop`
  read at the front; `seq`, `count`, `first`, `rest`, `reduce` and `into` accept it
  and it prints as an `#object`. `peek`/`pop` follow vectors at the back and lists
  at the front, throwing IllegalStateException for an empty vector or list. `pop`
  copies in linear time and queues have no `=`. Fixture
  `level-c-stdlib/clojure-core/queue-peek-pop-filterv`; the Exercism
  `bird-watcher` case, which needed `peek`, is promoted from xfail to active.

- Protocol methods with several arities (#364): `defprotocol` signatures such as
  `(-info [t body] [t body throwable])`, and implementations per arity in
  `extend-protocol`, `extend-type` (`(m ([x] ...) ([x y] ...))`) and inline record
  methods (repeated entries join into one implementation), called by argument
  count.

- `bean` and class-hierarchy multimethod fallback (#365): `bean` of a Throwable
  returns its JavaBean properties (`:cause`, `:class`, `:localizedMessage`,
  `:message`, empty `:stackTrace`/`:suppressed`, and `:data` for ExceptionInfo);
  a multimethod whose dispatch value is a class name symbol without an exact
  method uses its `java.lang.Object` method before `:default`, as every JVM class
  isa Object. `dissoc` works as a variadic value, as in `(apply dissoc m ks)`.

- Static host fields and String search (#360): `Class/FIELD` in value position
  reads a registered static field, starting with `clojure.lang.Compiler/CHAR_MAP`
  (the 24 munging entries of Clojure 1.12.5; `Compiler` resolves without
  `:import`, as Clojure imports it by default); `String` gains `lastIndexOf` (1 and
  2 arguments) and `regionMatches` (4 arguments) in UTF-16 units. A char argument
  to `lastIndexOf` is rejected, as the JVM's reflective call does.

- Add centered author attribution below a full-width divider in the project-page
  footer with Ewerton Silva Santos's name and accessible GitHub/LinkedIn icon links.
  Tighten footer spacing and set the footer grid height to `7em`, with stacked
  navigation beside the project identity on small screens to prevent overlap.

- Add a Polish (`pl`) translation of the project page (`docs/index.html`): all
  165 `docs/i18n.js` messages, including HTTP navigation, methodology and results,
  a language-menu entry and an `hreflang` alternate.

- `class`, `java.lang.Class`, `getClass` and `Thread/currentThread` (#358): `class`
  returns the fully qualified class name symbol that `type` reports (nil for nil),
  and a class name used as a value (`String`, `clojure.lang.Keyword`, a registered
  class) evaluates to the same symbol; `.getName`/`.getSimpleName` read it and
  `.getClass` works on any receiver. `Thread/currentThread` is the runtime's single
  thread, named `main`, with an empty `.getStackTrace`; str/print follow the JVM
  `toString` and `#object` forms.

- `dotimes`, `while`, `long`, `identical?` and `repeat` (#349): `dotimes` and
  `while` expand to `loop*`/`recur` and return nil; `long` shares the fixnum
  coercion of `int` (characters and truncated floats); `identical?` is reference
  identity with equal immediates and keywords identical, through the new runtime
  entry `cljn_identical`; `(repeat n x)` eagerly returns `n` copies (the infinite
  1-arity needs lazy sequences).

- `instance?` and `clojure.lang` type names (ADR-0021 slice 5, #321): `(instance?
  Class x)` with a literal class tests records (by short, imported or fully
  qualified name), `java.lang` `String`/`Long`/`Double`/`Boolean`/`Character`/
  `Object`, `clojure.lang` `IPersistentMap` (maps and records), `IPersistentVector`,
  `IPersistentSet`, `ISeq`, `Keyword`, `Symbol`, `Named` and `Fn`, and registered
  host classes with their subclasses; a class held in a local is compared with
  `(type x)` at run time, and an unknown class is E0140. `extend-type` and
  `extend-protocol` accept fully qualified `clojure.lang`/`java.lang` names and
  `IPersistentMap`, `IPersistentVector`, `IPersistentSet`, `IPersistentList` and
  `ISeq`.

- Host statics and `AtomicLong` (ADR-0021 slice 4, #326): `Math/floorDiv`
  (ArithmeticException on zero), `Integer/parseInt` and `Long/parseLong` (with the
  new `NumberFormatException`; `parseLong` accepts the 63-bit fixnum range),
  `Boolean/valueOf`, `System/getenv`, `System/getProperty` (`user.dir`, the
  separators and a default) and `System/console` (nil), plus
  `java.util.concurrent.atomic.AtomicLong` with `get`, `set`, `incrementAndGet`,
  `decrementAndGet`, `getAndIncrement`, `addAndGet`, `getAndSet` and
  `compareAndSet`. Short class names from an `ns` `:import` now resolve in interop
  forms and `catch`.

- Throwable hierarchy and class-based `catch` (ADR-0021 slice 3, #325):
  `Throwable`, `Exception`, `RuntimeException`, `IllegalArgumentException`,
  `IllegalStateException`, `ArithmeticException` and `clojure.lang.ExceptionInfo`
  are registered host classes with their constructors, `.getMessage`, `.getCause`,
  `.getStackTrace` (empty: native frames are not reported) and `.getData`, plus
  `StackTraceElement` construction and readers. `try` accepts several `catch`
  clauses, selected by this hierarchy, and rethrows when none matches. `ex-info`
  now returns a real `ExceptionInfo` (3-arity with a cause; nil data throws
  `IllegalArgumentException`), `ex-cause` is added, and `type`/`str`/print report
  the JVM class and `toString`. Values thrown directly stay catchable by
  `Exception`/`Throwable`, and unregistered `catch` names stay catch-all (#357).
  The conformance cases `b.exceptions.typed_multiple_catches` and
  `d.errors.typed_exception_api` are promoted to active.

- Add an HTTP server section to the project page (issue #353): a dark
  introduction explains the Native × JVM method (equivalence gate, isolated
  scopes, paired rounds, automation) and a results section shows the partial
  Protobuf server-driven UI measurements as summary numbers and three generated
  SVG charts (efficiency at 32 connections, throughput and P99 by concurrency)
  in all six languages. `benchmarks/http/protobuf-ui/` versions the round
  harness (`round.sh`, `collect-rounds.py`), the 2026-12-05 results and their
  report. `make http-benchmark-page-refresh` measures and republishes them,
  refusing any invalid round; `make benchmarks-http-charts` regenerates the
  charts. New targets `test-http-charts` and `test-http-benchmark-page-refresh`
  run in `make test`.

- Native `java.lang.StringBuilder` (ADR-0021 slice 2, #324): `(StringBuilder.)`,
  `(StringBuilder. capacity-or-string)`, `.append`, `.length`, `.toString` and
  `.capacity` compile to a mutable runtime buffer (`runtime/97_string_builder.c`)
  with UTF-16 lengths, surrogate pairs joined across appends and the JVM capacity
  rule; `String` gains `.toString`. `str` reads the content and `type` returns
  `java.lang.StringBuilder`. The 21 Pedestal corpus sources that stopped at
  `StringBuilder.` now reach `dotimes` (#349).

- Version the Protobuf server-driven UI example (issue #334):
  `examples/protobuffer/server.clj` runs unchanged on the native compiler and on
  Clojure/JVM through the `jvm/` stand-ins for `cljn.io` and
  `cljn.pedestal.{connector,service}`, with a Flutter web/Linux desktop client
  selecting the server via `--dart-define=API_URL=...`. The new
  `examples/protobuffer/equivalence-gate.sh` fails unless both runtimes return the
  same status, compared headers and byte-identical bodies on every route, and both
  screen payloads decode with `protoc`. The JVM stand-ins now answer 404/405 with an
  empty body, like the native router, and listen with the same 4096 backlog as the
  native listener (#344). `scripts/lint-clojure.sh` lints the stand-ins
  in isolation so they do not shadow the compiler's `cljn.*` namespaces. The
  Dart command-line client now reads the v2 `UiScreen` format from `/v2/screen`
  and `/v2/screen/details` (the v1 `screen.proto` client is removed), the Flutter
  app's default counter test is replaced by renderer tests. The local
  `external_plan/` notes and `.vscode/` editor settings stay out of version
  control.

- Java interop through the closed host-class registry of ADR-0021 (issue #323):
  `(.method x ...)`, `(. x method ...)`, `(. x (method ...))`, `(.. x ...)`,
  `(Class. ...)`, `(new Class ...)` and `(Class/member ...)` lower to native
  functions for registered members, starting with `java.lang.String` `length`,
  `charAt`, `substring` and `indexOf` in UTF-16 units. An unregistered class is the
  build error E0140 and an unregistered member E0141; a receiver without the member
  throws `ex-info` `{:kind :unsupported-host-call}`. `clojure.string/index-of` now
  clamps `from` to the length, as Java does (`last-index-of` stops when a match no
  longer advances, so an empty needle still terminates). The corpus audit classifies E0140/E0141
  as host gaps.

- String indices count UTF-16 code units everywhere, as on the JVM (issue #322,
  ADR-0021 §5): `count`, `nth`, `get`, `subs`, `clojure.string/index-of` and string
  seqs agree with Clojure/JVM 1.12.5 for characters outside the BMP too, which count
  two units and read as surrogate halves. Strings are stored as WTF-8; building a
  string joins adjacent surrogate halves, so `(apply str (seq s))` round-trips, and
  printing an unpaired surrogate writes `?`. This replaces the scalar-value unit of
  #216; `spit` and `bytes` still write an unpaired surrogate's WTF-8 bytes.


- Keywords, symbols, maps (array, hash and sorted), sets and vectors are callable
  as function values (issue #317): `(map :k xs)`, `(filter #{1 2} xs)`,
  `(map m ks)`, `(let [f :k] (f m :nf))` and `apply` behave as on the JVM,
  including not-found arguments for keywords, symbols and maps. Indirect calls use
  the new `cljn_as_fn` runtime entry, which replaces `cljn_check_fn`; records stay
  non-callable, as on the JVM. A keyword dispatch function, `(defmulti f :kind)`,
  now works, and the Exercism card-games case is promoted to active.

- Strings are sequences of characters (issue #216): `count`, `nth`, `get`,
  `contains?`, `first`, `rest`, `seq`, sequential destructuring and the sequence
  functions built on them see characters, counted as Unicode scalar values.
  `subs` and `clojure.string/index-of`/`last-index-of` use the same unit, so their
  indices are no longer UTF-8 byte offsets; this matches the JVM except that an
  astral character counts 1 instead of 2. `cljn.http.response/content-length`
  keeps counting UTF-8 bytes. Maps and records are sequences of `[k v]` entries
  (issue #316), with `key` and `val`; `cons` onto a string or map seqs it.

- Provide `butlast`, `partition-by` (eager), `record?` and `type` in compiled code,
  `map->Name` factories for records the program references (extra keys are kept),
  and record names as values (issue #313): `(= (type r) Name)` holds, as in
  Pedestal's prefix-tree. A record's type is its dispatch key and prints as
  `:Name`; other types are JVM class-name symbols (`java.lang.Long`, ...), with
  interfaces for lists, functions, maps and sets. `clojure.walk` now walks records
  and keeps their type. Found and registered: maps are not seqable natively (#316)
  and keywords, maps and sets are not callable as values (#317).

- The build-time macro interpreter reads configuration (issue #268):
  `System/getenv`, `System/getProperty` (always `nil`, as no JVM properties exist at
  build time), `Boolean/valueOf`, `clojure.java.io/resource` (always `nil`),
  `boolean?`, `qualified-symbol?` and `when-let`. Pedestal's `*suppress?*`
  configuration now evaluates; `prefix-tree`/`map-tree` reach their own source,
  whose four new language gaps are registered as #313.

- Provide `format` in compiled code (issue #293) with the directives the pinned
  corpus uses: `%s` (nil as `null`), `%d`, `%,d` (always comma-grouped; the JVM
  follows the default locale), `%%` and `%n`; other directives throw
  `:invalid-input`. Also define `*print-length*` and `*print-level*` so code can
  bind them; the native printer does not consult them.

- `binding` rebinds user-defined global `def`s in compiled code (issue #283): values
  are evaluated first, as on the JVM, each global is stored and restored in a
  `finally`, and runtime Vars such as `*out*` can be mixed in. Delivered with #303.

- A named `fn` can refer to itself in compiled code (issue #308), through a cell
  filled right after the closure exists; also provide `set?`, `empty` (sorted
  collections stay sorted), `list?` (native lists and seqs share one representation)
  and `ns-resolve` over the #266 var table. Delivered together in one commit.

- Provide mutable references in compiled code (issues #280, #43, #44): `atom`,
  `deref`/`@`, `reset!`, `swap!`, `compare-and-set!` (with `=`), `volatile!`,
  `vreset!`, `vswap!`, `volatile?`, `delay` (forced once), `delay?`, `force`,
  `realized?` and `memoize`, plus `meta`/`with-meta` (no metadata natively). A new
  runtime `Ref` type is marked by the collector and covered by the C ABI harness;
  sanitizers pass. The Exercism exemplar `coordinate-transformation` now passes.

- Provide `resolve`, `requiring-resolve`, `find-ns`, `ns-name` and a run-time
  `*ns*` (`user`) in compiled code (issues #266 and #281). Programs that use these
  forms get a synthesized table of their namespaces and top-level vars; `resolve`
  returns the value rather than a Var, core primitives such as `inc` resolve to nil,
  and nothing is loaded at run time. Delivered together in one commit.

- Provide `fn?`, `sorted?`, `satisfies?` and `gensym` in compiled code (issue #290).
  `satisfies?` resolves the protocol to its first method id at build time and asks
  the runtime whether the value's type implements it; `gensym` draws from a
  program-wide runtime counter (numbers differ from the JVM's). New runtime entries
  `cljn_fnp`, `cljn_sortedp`, `cljn_satisfies` and `cljn_gensym_next` are covered by
  the C ABI harness; their codegen goes through the `runtime_calls` module, so
  `lib.rs` does not grow. Found: inline `defrecord` protocol methods are not
  registered (#303).

- Accept `(range start end)` and `(range start end step)` in compiled code (issue
  #300), with negative steps; a zero step throws `:invalid-input` instead of looping
  forever. It was rejected in 18 pinned Pedestal sources.

- Expand `for` and `doseq` in compiled code (issue #227): several bindings,
  destructuring and the `:let`, `:when` and `:while` modifiers, as nested reductions;
  `for` is eager. Map patterns now coerce their value as on the JVM (issue #275), so
  keyword arguments `[x & {:keys [a]}]` compile, and `reduce` folds a map over its
  `[k v]` entries. Delivered together in one commit.

- Provide `reduced`, `reduced?` and `unreduced` with early termination of `reduce`
  and `reduce-kv` (issue #265), and `map`/`mapv` over several collections, stopping
  at the shortest (issue #258), in the compiled core. A reduced value is natively the
  marker map `{:cljn-reduced x}`. Delivered with #287 in one commit.

- Provide the identifier predicates `qualified-symbol?`, `simple-symbol?`,
  `qualified-keyword?`, `ident?`, `simple-ident?` and `qualified-ident?`, plus
  `array-map` and `tap>` (no tap set natively; it returns true), in the compiled core
  (issue #295, a batch of small additions).

- Provide `subs` and `keyword` (one and two arguments) in the compiled core (issue
  #229), `pr-str` (issue #282), and regex-free `split-lines`, `last-index-of` and
  ASCII `capitalize` in the native `clojure.string` (issue #279), delivered together.
  `subs` uses UTF-8 byte offsets (equal to the JVM's for ASCII) and rejects offsets
  inside a character; `pr-str` prints strings unquoted like the native `pr`
  (ADR-0016). New runtime entries `cljn_keyword`, `cljn_keyword2`, `cljn_str_sub`
  and `cljn_str_capitalize` are covered by the C ABI harness. The `format` subset
  moves to #293.

- Expand `case` in compiled code (issue #228): the expression is evaluated once and
  compared with `=` against unevaluated constants (a list matches any of its
  elements), with a default or a `No matching clause: <value>` error as on the JVM.
  It was unresolved in 18 pinned Pedestal sources.

- Provide `boolean`, `boolean?` and `simple-keyword?` in the compiled core (issue
  #278); they were missing in 10–18 pinned Pedestal sources. `fn?`, `sorted?` and
  `satisfies?` need a runtime type query and move to #290.

- Provide `next`, `keep`, `drop-last`, `drop-while`, `distinct`, `constantly` and
  `every-pred` in the compiled core (issue #277), eager like the native `map`, with
  JVM nil handling. They were missing in up to 18 pinned Pedestal sources.

- Accept `dissoc` with any number of keys and `concat` with any number of collections
  in compiled code (issue #274). `(dissoc m k1 k2 ...)` expands to nested one-key
  calls, so single-key code is unchanged; `concat` copies its last collection into a
  list first, which also fixes `(concat '(1 2) [3 4])` returning `(1 2)`: native
  `cons` onto a vector drops it (#287). The generated `concat-invalid-arity` case,
  which asserted that `(concat)` is an arity error, is removed: on the JVM `(concat)`
  returns `()`, now covered by the new variadic case.

- Expand the `comment` macro to nil in compiled code without analyzing its body
  (issue #276); it was unresolved in 10 pinned Pedestal sources. Two Exercism
  exemplars (`international-calling-connoisseur`, `elyses-destructured-enchantments`)
  that only failed on their trailing `comment` form now pass and are promoted from
  xfail to active.

- Inventory every gap of the pinned Pedestal corpus (issue #263): the audit parses
  every error of each source's full diagnostic, records the construct as written at
  its span, classifies it as `language`, `host`, `regex`, `async` or `external`,
  stores per-source gaps and a per-class inventory in the baseline, and compares
  gaps in `--check`; `summary` prints the inventory. The roadmap now defines the
  step-4 exit criterion (no `language` gap) and maps the 54 language gaps to issues.

- Expand the `assert` macro in compiled code (issue #270): a truthy test returns nil;
  otherwise it throws a catchable `ex-info` (`:kind :assertion-error`) whose message
  matches the JVM's `Assert failed: <message>\n<form>`, with the form printed at
  build time. Assertions are always enabled. The pinned corpus used it in 18 sources.

- Resolve functions and vars referred with `:refer [...]`, `:refer :all` and `:use`
  (with or without `:only`) in compiled code (issue #244), after the namespace's own
  definitions and before `clojure.core`; `:use` now also loads its targets. A referred
  name the target does not define reports E0101 naming that namespace. Previously
  only build-time macros honored `:refer`; the 36 `csi` diagnostics of the pinned
  corpus disappear.

- Provide a compiler-owned native `clojure.walk` (issue #262) with `walk`,
  `postwalk`, `prewalk`, `postwalk-replace`, `prewalk-replace` and `stringify-keys`
  over maps, vectors, lists and seqs. Sets and records are leaves and walked maps
  are rebuilt as hash maps (native code has no `set?`/`record?` yet);
  `keywordize-keys` waits for `keyword` (#229). Three pending inventory cases become
  active and one is added; the two audited sources that stopped at `clojure.walk`
  reach later gaps.

- Provide `some?`, `subvec` and `map-indexed` in the compiled core (issue #261).
  `subvec` copies its range into a new vector (the JVM shares structure) and throws
  an `ex-info` with `:kind :index-out-of-bounds` for invalid bounds; `map-indexed`
  is eager like the native `map`. Each was missing in 18–19 pinned Pedestal sources.

- Provide `*ns*`, `ns-name` and `dissoc` to build-time user macros (issue #256).
  While a macro expands, `*ns*` names the namespace being compiled, as on the JVM,
  so `io.pedestal.log` macros name their logger after the caller; it is the
  namespace's symbol rather than a namespace object. User code in the interpreter
  now starts in `user` instead of `clojure.core`. With this, no pinned Pedestal
  source stops in the build-time macro interpreter.

- Provide `not=` in the compiled core (issue #257) with the JVM arities: one
  argument is false, two negate `=`, and more compare adjacent pairs until the
  first unequal one. The pinned Pedestal corpus uses it 16 times.

- Provide `gensym` to build-time user macros (issue #247), returning `G__N` or
  `prefixN` symbols as on the JVM. Every namespace interpreter of one build draws
  numbers from one shared counter, so a macro that passes its generated local to a
  macro of another namespace no longer has that local captured: before sharing, the
  CLI fixture computed 4 instead of the JVM's 20. Numbering restarts per build, so
  expansion stays deterministic.

- Provide `with-meta`, `meta` and `array-map` to build-time user macros (issue
  #246). A type hint inside syntax-quote (`^String text#`) reads as a `with-meta`
  call, which now expands; interpreter values carry no metadata, so `with-meta`
  returns its value and `meta` returns nil, unlike the JVM. Pedestal's
  `with-split-path` and the `array-map` step of `io.pedestal.log/debug` now expand.

- Destructure parameters of build-time user macros (issue #245): the bootstrap
  interpreter now binds vector patterns (`[a [b c] & more :as all]`), map patterns
  (`:keys`, `:strs`, `:syms`, `:as`, `:or`, explicit keys) and keyword arguments
  (`[label & {:keys [in noun]}]`) in `fn` parameters and `let`, nested to any depth.
  Pedestal's `deprecated` and `with-split-path` macros now expand past their
  parameters; the 12 audited sources they blocked reach later gaps. Malformed
  patterns report a `destructuring:` error at the offending element.

- Provide a compiler-owned native `clojure.pprint` subset (issue #243): `pprint` (with
  an optional writer), `simple-dispatch` and `write`, whose `:stream nil` returns the
  printed text and whose `:dispatch` selects the printing function. Output is the
  single-line `pr` form without the JVM's pretty layout, a dispatch function applies
  to the top-level object only, and `:length`/`:level` are ignored. The 28 audited
  Pedestal sources that stopped at `clojure.pprint` now reach later gaps; six active
  cases are added.

- Provide a compiler-owned native `clojure.set` (issue #231) with `union`,
  `intersection`, `difference`, `subset?`, `superset?` and `map-invert`, with the
  JVM's arities and nil handling. Without a native `disj`, `intersection` and
  `difference` rebuild their result, so a sorted input yields an unsorted set. Four
  pending `clojure.set` inventory cases become active and two are added.

- Pin the four `org.clj-commons/pretty` 3.8.0 namespaces Pedestal reaches (issue
  #242) byte-exact with the Apache License 2.0 text and a provenance note, and audit
  them with the corpus. `pin-sources` now pins listed third-party artifacts only when
  their license file is present, and `verify` rejects licensed entries without it.
  No build stops at a missing `clj-commons.*` namespace any more; the new first gaps
  are `clojure.pprint` (27), Java `StringBuilder` interop (5) and a macro with
  destructured parameters (2).

- Embed native `clojure.java.io` (issue #232) over `cljn.io`: path-string
  `as-file`, UTF-8/truncating `writer`, and reuse of existing output handles with
  caller/`with-open` ownership. Reject NUL paths and reject every writer option
  before opening files. Both `resource` arities explicitly throw `:unsupported`;
  Java objects, classloaders and resource roots are not implemented. Six active
  conformance cases record portable behavior and intentional JVM differences.

- Propose ADR-0020 (issue #249, epic #206): third-party Java code would run through an
  opt-in host bridge, with an embedded JVM via the JNI Invocation API as the first
  backend and a GraalVM Native Image shared library as a candidate. Default builds
  stay JVM-free, and basic JDK classes remain native (epic #248). Acceptance
  requires review and a measured slf4j spike.

- Propose ADR-0021 (issue #259, epic #248): basic JDK classes used by unchanged
  library source (`String`, `StringBuilder`, exceptions, number statics, streams)
  would compile through a closed, compiler-owned registry, with build-time checks
  (E0140/E0141), runtime dispatch for untyped receivers, UTF-16 string indices and a
  GC-managed mutable `StringBuilder`. Other Java classes keep the compile-error
  policy; no JVM is involved.

- Provide a compiler-owned native `clojure.string` (issue #230) with the regex-free
  functions the pinned Pedestal sources need: `join`, `starts-with?`, `ends-with?`,
  `includes?`, `index-of`, `blank?`, `replace` with string or char arguments,
  `upper-case`, `lower-case`, `trim`, `triml` and `trimr`, backed by the new runtime
  fragment `95_strings.c`. Indices are UTF-8 byte offsets (equal to the JVM's for
  ASCII), case mapping and whitespace cover ASCII only, and `split` still needs a
  regex engine. Six pending `clojure.string` inventory cases become active.

- Expand `when-let`, `if-let`, `when-some`, `if-some`, `cond->`, `cond->>`, `some->`,
  `some->>`, `condp` (including `:>>` and the "No matching clause" exception) and
  `declare` (issue #226), binding tested values once and destructuring through an
  inner `let`. `comp` becomes variadic and `reduce` gains its two-argument arity, as
  on the JVM. The `c.clojure_core.comp.invalid_arity` case is retired: `(comp)` is
  valid on the JVM and returns `identity`, so no invalid `comp` arity exists. The
  pinned `io.pedestal.http.route.definition` now builds natively.

- Compile the sequence functions the pinned Pedestal sources call (issue #225): `seq`,
  `vec`, `sequential?`, a stable `sort`/`sort-by` (with JVM boolean-comparator
  semantics), `list*`, `flatten`, `interpose`, `partition`, `juxt`, `fnil` and
  `partial`, plus the runtime predicate `seq?` (`cljn_seqp`). `seq` covers nil,
  lists, vectors and sets; maps and strings are not native sequences yet (#216).
  The pinned `io.pedestal.http.route.types` now builds natively. `partition` with an
  explicit pad, even nil, keeps the final short chunk as on the JVM.

- Compile the map functions the pinned Pedestal sources call (issue #224): `get-in`,
  `assoc-in`, `update`, `update-in`, `merge`, `select-keys`, `zipmap`, `reduce-kv`
  (maps and vectors) and `group-by`, in the compiled core with JVM arities and nil
  handling. The pinned `io.pedestal.http.route.definition` now gets past `group-by`;
  the corpus baseline records its remaining `sort-by`, `partial` and `seq` gaps.

- Pin the 34 Pedestal namespaces reachable from the native-source entries (issue
  #215) byte-exact from the verified local cache (`make pedestal-upstream-pin-sources`),
  and build every pinned source with the corpus as `--source-path` in
  `make pedestal-upstream-audit`. The baseline records each namespace's first blocker
  and classifies the other reachable namespaces as `native-stdlib`, `platform` or
  `external`; third-party sources are not redistributed.

- Compile native symbols and `quote` (issue #214): a runtime symbol type with
  equality, hashing, ordering, printing and protocol dispatch (`extend-type Symbol`);
  `symbol?`, `symbol` (1 and 2 arities), `name` and `namespace`; and `(quote form)`
  for nil, booleans, numbers, strings, characters, keywords, symbols and nested
  lists, vectors, maps and sets. `quote` requires exactly one operand (E0105), as on
  the JVM; quoted regex literals report E0100. New runtime entries `cljn_sym`,
  `cljn_symbolp`, `cljn_symbol`, `cljn_symbol2`, `cljn_name` and `cljn_namespace`.

- Expand user macros across namespaces (issue #213): a namespace calls the public
  macros of the namespaces it requires through an alias, the full name, `:refer` or
  `:refer :all`/`:use`, and each macro runs in the interpreter of its defining
  namespace with that namespace's helpers. Calls before a `defmacro` report E0134 and
  calls to another namespace's private macro report E0135. The JVM conformance
  oracle now adds the case directory to the classpath, so multi-file cases compare.

- Expand same-namespace user macros at build time (issue #212, ADR-0004): `defmacro`
  with docstrings, attribute maps, multiple arities, `&form` and `&env` (`nil`) is
  evaluated by a per-namespace bootstrap interpreter, which also evaluates earlier
  `def`/`defn` helpers. Calls expand to a fixed point with the call's span; `quote`
  is not traversed. Failures report E0130, unbounded expansion E0131, function
  results E0132 and malformed definitions E0133. Programs without `defmacro` are
  unchanged. The interpreter gains `seq`, a variadic `concat`, `clojure.core/`
  special forms and `value_to_form`.

- Resolve `clojure.core/`-qualified names in the compiled pipeline (issue #218):
  primitives in call and value position, dynamic Vars, built-in forms, core macros,
  destructuring forms and top-level definition forms compile like their unqualified
  spelling, as syntax quote emits them. Qualified names ignore same-named locals and
  user definitions; other namespaces and unknown core names keep their errors.

- Compile associative destructuring (issue #211): `:keys`, `:strs`, namespaced
  `:x/keys`, explicit `binding key` entries, `:as` and `:or` in `let`, `loop`, `fn`,
  `defn` and `defn-`, nested with vector patterns. `:or` defaults are passed to
  `get` and therefore evaluated even when the key is present, as on the JVM.
  Malformed map patterns report E0110; `:syms` and keyword arguments (`& {...}`)
  report E0100. Add `(get coll key not-found)` through the new runtime entry
  `cljn_get_or`.

- Compile sequential destructuring in `let`, `loop`, `fn`, `defn` and `defn-`
  (issue #210): positional, nested, `&` rest and `:as` vector patterns follow the
  Clojure 1.12.5 `destructure` grammar and match the JVM under normal and GC-stress
  execution. Malformed patterns report E0110 at the offending element; associative
  patterns are rejected with E0100 until issue #211. Programs without patterns
  expand unchanged.

- Read regex literals as typed opaque patterns (issue #13), preserving raw escapes,
  Unicode, deterministic read-back and full-token EOF diagnostics. Preserve regex
  identity in bootstrap data and reject native execution explicitly. Defer closed-
  pattern validation and matching to the future engine, with JVM differences recorded.
  All six pinned Pedestal entries now pass reading; only the protocol entry builds.

- Expand syntax quote, unquote, splicing and template-local gensyms in the reader
  (issue #11), with UTF-8 spans, explicit metadata and namespace/Var/class resolution.
  Add an opt-in pinned core identity profile and static source bindings, 48 JVM
  expansion checks and 12 invalid-template contracts. Original Pedestal chain
  and connector sources now read successfully; standalone builds reach missing
  dependencies. General native quote/core execution remains separately tracked.

- Resolve source auto-keywords through explicit namespace/alias snapshots (issue
  #10), including static `:as`/`:as-alias` declarations and isolated dependency
  files. Add fixed-context/source reader APIs, full-token diagnostics and JVM
  differential evidence. The unchanged Pedestal chain reaches syntax quote at
  351:3; HTTP-Kit reaches regex at 191:84. Syntax quote is delivered separately in #11.

- Add an immutable reader resolution contract with explicit structural/resolved
  modes, namespace/alias lookup, Var and symbolic class identities, and spanned
  missing-context/unknown-alias diagnostics (issue #70). Add three public-API
  fixtures and a manual Clojure 1.12.5 resolver oracle. Parser integration remains
  planned under #10/#11/#20/#24; no syntax fixture is promoted by this contract.

- Pin the Pedestal upstream reference dependency graph (41 artifacts, 90 namespace
  declarations and six unchanged entry sources), with JAR/POM/source hashes, offline
  integrity checks and bounded native blocker auditing. Add a Proposed P2/P3 native
  provider ADR and update the focused roadmap; no language/runtime capability or
  conformance status changes are implied (issue #198).

- Publish the issue-196 paired Cormen report and all 420 samples, including confidence
  intervals, checksum evidence and the unpromoted optimization-gate result. Synchronize
  audited source, support boundaries, roadmap and conformance counts across project
  guides, specifications and the six-language HTML page. Preserve the separately
  measured Native/JVM reference and its original provenance.

- Support top-level `extend-protocol` and literal-nil `extend-type` targets through
  the existing protocol dispatch ABI. Pin and compile Pedestal 0.8.2-beta-10's
  unchanged `service.protocols` source, including its nil extension under GC stress
  (issue #196). Qualified protocol identity and full Pedestal remain future work.
- Add the focused upstream-Pedestal/native-HTTP roadmap and track the first
  `extend-protocol` delivery under issue #196.
- Add the staged OSACA assembly-analysis scripts for contributor investigations.
- Reference the three local compiler/assembly books from shared agent rules and
  skills, with task-specific consultation, checked chapter citations, and explicit
  limits for missing Git-ignored PDFs and platform-specific assumptions.
- Share repository-local rules and five skills for Codex, Claude, Cursor, and
  GitHub Copilot, adapting the `templates-clinicos` instruction pattern to compiler
  TDD, GC/ABI safety, documentation, performance, and dependency updates. Keep
  `AGENTS.md` as the common entry point and expose the same skill sources through
  relative Codex discovery symlinks.

### Fixed
- `benchmarks/cracking/run.sh` and `benchmarks/cracking/compare-clojure.sh` (shared
  by `benchmarks/cormen/` and `benchmarks/exercism/` via `exec`): pin `LC_ALL=C` so
  `/usr/bin/time` and `awk` emit `.` as the decimal separator regardless of the host
  locale. Under `pt_BR.UTF-8`, both emitted `,` instead, corrupting the
  comma-separated CSV columns they write to (`extreme.csv`) and cascading into
  `60 comparação(ões) falharam` from the aggregator's column-count check. This is
  the root-cause fix for the same class of bug already patched downstream in
  `scripts/aggregate-benchmark-runs.sh` and `scripts/render-benchmark-page-data.sh`;
  those measure/render already-corrupted input, they don't produce it.

### Changed

- Refresh all 98 Native/JVM benchmark workloads through ten complete Make publication
  rounds (980 matching comparisons), measured on 2026-11-28 with compiler `73f6dd4`.
  Publish fresh per-case median CSVs, Pages data, 18 regenerated SVGs and synchronized
  README/report tables, with raw-file and compiler/input hashes recorded for audit.
- Refresh `benchmarks/*/results/extreme.csv`, their charts, and
  `docs/assets/benchmarks/` from a clean 10-round run (native `-O3` link +
  D1 `gc_sp` fix): the published dashboard now reflects the current
  compiler on all three suites (cracking, Cormen/CLRS, exercism).

### Performance
- The native HTTP server keeps HTTP/1.1 connections open between requests
  (ADR-0025, #678). One private epoll set multiplexes the listener and every client,
  serving one request per connection per turn, so an idle or slow client never delays
  a ready one. HTTP/1.0 requests, `Connection: close`, rejected requests and the
  1,000th request of a connection are answered with `connection: close` and then
  closed. Connections idle for 30 seconds are closed. `http-server-accept` no longer
  raises `read-timeout` or socket-level `incomplete`: a stalled or vanished peer is
  closed without stopping the service loop. `tests/http_keep_alive.rs` covers
  persistence, fairness, the closing rules, the request limit and descriptor release.
- Keywords are interned (#478): every constructor, including `keyword`, the HTTP
  request parser and the EDN reader, returns the one live keyword for a text. `=`,
  `identical?` and array-map lookups compare keyword pointers instead of text, and
  the keyword hash is stored when the keyword is interned. The intern table is weak:
  collected keywords leave it, so keyword names received at run time do not grow
  memory without bound. A parsed HTTP request no longer allocates its `:method`,
  `:path`, `:headers`, `:body` and header-name keywords once they exist.
- Strings, symbols and keywords of up to 480 bytes keep their text inside the object
  instead of in a separate `malloc` buffer, and the sweep finalizes only the types
  that own an external resource, instead of testing every dead object against each
  of them (#479).
- A vector literal with dynamic items and at most 32 of them, such as `[g y x]`, is
  built by one call to the new runtime entry `cljn_vec_of`, which allocates the
  wrapper, root and tail once, instead of an empty vector plus one persistent `conj`
  copy per item (#654). A three-item literal now allocates 3 objects instead of 9.
  Evaluation order, exceptions, persistence and longer literals are unchanged.
- `(str s)` of a string returns `s` instead of copying it, as `String.toString` does
  on the JVM, so `(identical? s (str s))` is now true (#653). A multi-argument `str`
  no longer copies its string arguments before concatenating them, and concatenation
  checks only the seam between two strings for a surrogate pair to join, instead of
  scanning the whole result. Text, including isolated surrogates and embedded NUL,
  is unchanged.
- A binary `=` with a fixnum literal operand, such as `(= n 1)` and the body of
  `zero?`, is decided inline without calling `cljn_eq`: only the same fixnum, or the
  Byte of the same value, is equal to it (#652). Two other operands compare inline
  when both are fixnums and otherwise keep the complete runtime equality. Results
  for Byte, float, character, nil, string and collection operands are unchanged.
- A function reference used as a value, such as `add` in `(reduce add 0 v)`,
  and a capture-free `fn` literal passed directly to `reduce`, `reduce-kv`,
  `mapv`, `filterv`, `some` or `every?` are built once and kept in the constant
  cache (#480). Before this change, every evaluation allocated a new `Fn`
  object. A function reference now keeps one identity, so `(identical? f f)` is
  true, as on the JVM. A `fn` literal anywhere else, or one with captures, still
  builds a new object at each evaluation. One known limit: `reduce` passes its
  function to the `reduce` method of a user `IReduceInit` object, which could
  keep it. A collection now skips empty constant-cache slots without calling
  the marker. Slot ids are reserved at compile time by every site of the
  program, so most slots below the highest registered one stay empty, and the
  new function slots would otherwise have made each collection slower.
- `reduce` folds a persistent vector, and the entry vector of a map, by index
  with `nth` instead of walking `first`/`rest`, which built one cons per item
  (#484). With and without an initial value, `reduced` and the JVM results are
  unchanged; seqs, sets, queues and transient vectors keep the previous path.
  Folding a 1,000-item vector 200 times no longer grows the heap (6.3 MiB before,
  with the collector off). `reduce` dispatches in its own body on inline
  type-byte tests: `map?` and the internal `__cljn-persistent-vector?` and
  `__cljn-host-object?` compile to a header check instead of a runtime call, and
  an `if` on them branches without building a boolean. Cracking and Cormen cases
  that reduce short collections run 1.4–6% fewer instructions.
- `http-server-open` collects once before it allocates the server handle
  (#577). Before this change, the garbage left by program startup shared the
  first collection cycle with the first requests, and that cycle set the
  process's peak heap. The collection is skipped when `CLJN_GC_OFF` is set or
  inside a no-GC region.
- A character literal such as `\/` compiles to its immediate value instead of
  a call to `cljn_char` (#481). `(char n)` with a dynamic argument still calls
  the runtime. In the Protobuf server, references to `cljn_char` drop from 68
  to 4.
- The HTTP server makes 4 system calls per request under load (`accept`,
  `recv`, `send`, `close`) instead of 6 (#477). The listener is non-blocking
  and `accept` is tried before `poll`, which runs only when no connection is
  pending. Accepted connections inherit the 10 s read timeout from the
  listener, so no `setsockopt` call is made per connection. The 64 KiB request
  buffer is allocated once per server and reused. With 32 `wrk` connections on
  the Protobuf server, throughput rises from about 42,100 to 45,200 req/s and
  CPU per request falls from 23.0 to 21.5 µs. Network errors now build their
  map in a no-GC region.
- `http-server-respond` validates the response, reserves one buffer of the
  exact size and sends it directly, without copying it into a GC string
  (#476). Response lookups use a temporary stack keyword instead of
  allocating `:status`, `:body` and `:headers` per call, so
  `serialize-http-response` allocates only its result string and the server
  allocates nothing to answer. The output bytes are unchanged.
- The runtime's temporary text buffer appends whole blocks with one capacity
  check and one `memcpy`, instead of one function call per byte (#475). It
  builds HTTP responses and the text of `str`, `pr-str`, `print` and `println`.
  On the Protobuf server, one `GET /v2/screen` drops from about 53,000 to
  37,000 instructions (callgrind, 1,000 requests), and serialization from
  25,400 to 9,400.
- The collector also runs after 4 MiB of allocation, not only after 100 000
  objects (#474, part of #345). Object sizes and the text of strings, symbols
  and keywords and byte-array data count toward the byte budget. Without small
  garbage, heaps of large objects (vector nodes, strings) grew between
  collections: peak RSS of most Cormen cases drops from 13–22 MB to about
  6 MB, and the Cormen aggregate runs at 0.60x the time of #473 (3 pairs,
  scale 5). Against `master` before #462, the aggregate is 0.45x, with no
  slower case.
- Generated functions open shadow-stack frames of up to 16 slots inline and
  close every frame by storing `gc_sp` directly (#473, part of #345). Direct
  calls also compute `argv` from the cached `gc_sp`. `cljn_gc_leave` and
  `cljn_argv` are no longer called from generated code; `cljn_gc_enter` is
  still called for larger frames and, on a cold path, to report shadow-stack
  overflow with the same message.
- Keyword and symbol literals are built once and cached in `cljn_const_cache`,
  with one slot per distinct name in the program (#472, part of #345). Before,
  every evaluation of `:k` or `'s` allocated an object and copied its text,
  about 17 ns and 63 bytes each. A loop testing two literals goes from 0.10 s
  to 0.01 s, and keyword map keys in literals stop allocating too.
- `(max a b)` and `(min a b)` compile to an inline comparison when both values
  are fixnums, with no function call (#471). Other operands call
  `cljn_max2`/`cljn_min2`, which follow the JVM: a NaN operand wins and the
  chosen operand keeps its type (`(max 3 2.5)` is 3). The Cormen knapsack
  runs about 4x faster than before #470.
- `max` and `min` have fixed one- and two-argument arities, as in
  `clojure.core` (#470). `(max a b)` no longer builds a rest list, a closure
  and a `reduce` per call, so it allocates nothing. The Cormen knapsack and
  rod-cutting cases run about 3x and 2.6x faster.
- Link the generated object against the embedded C runtime with `-O3`
  (`clojure-native-cli`'s `cc` invocation previously passed no optimization
  flag at all, so `RUNTIME_C` — GC, collections, arithmetic, dispatch, I/O —
  always built at the compiler's default `-O0`). A full Cormen A/B gate (7
  repetitions, scale 25, 30 cases, otherwise identical binaries) shows a
  median wall-time ratio of 0.77x (23% faster), ranging 0.56x-0.93x per
  case, with 0 checksum mismatches.

### Fixed
- `scripts/render-benchmark-page-data.sh`: pin `LC_NUMERIC=C` so awk uses `.` as the
  decimal separator regardless of the system locale; fixes `test-benchmark-page-refresh`
  failures on `pt_BR.UTF-8` machines.
- ADR-0018 D1's `gc_sp` Cranelift-`Variable` cache: `ensure_sp_var` initialized the
  cache lazily, on the first `read_sp`/`write_sp` encountered while emitting a
  function body. When that first use fell inside one arm of a conditional (a
  common shape: `(if p base (f (dec n) (cons n acc)))`), the "load `gc_sp` from
  the global" instruction existed only on that arm's path; a `flush_sp()` reached
  from a sibling arm read an undefined/stale value and overwrote the global with
  it, desynchronizing it from the real root-stack depth. Under `CLJN_GC_STRESS=1`
  (collect on every allocation) this let the collector free roots the program
  still depended on, corrupting the heap and hanging in an infinite loop on the
  corrupted structure. Fixed by calling `ensure_sp_var` unconditionally in
  `enter_planned_frame`, which runs in every function's entry block and so
  dominates every later use. Caught by `gc_correctness_under_stress` and
  `native_connector_bodies_and_gc_stress` in `clojure-native-cli`'s E2E suite
  (both green after the fix); `adr18_d1_gc_sp_flushed_once_per_call_not_per_push`'s
  budget was raised (4→8) since flush sites that were silently no-ops before the
  fix are now correctly active.

### Added
- `specs/CODEGEN_GC_SAFETY_GATES.md`: gate proposal produced by the #181 D1
  `gc_sp` regression investigation — an explicit E2E/`CLJN_GC_STRESS=1` gate
  requirement for rooting-adjacent codegen changes, a characterization test
  covering the exact conditional-branch shape that hid the bug, a
  `ulimit -v`/`timeout` wrapper script for manual GC-stress reproduction, and a
  future structural (CLIF-dominance) test. ADR-0018 gets a matching "Lessons"
  section (§11).
- ADR-0018 D1: `gc_sp` register cache in `FnGen`. The shadow-stack pointer is now held
  in a Cranelift `Variable` (register-allocated) and flushed to the global only once per
  call site instead of once per `gc_push_val`/`gc_popn` call. `gc_leave` is also exempt
  from the flush because it unconditionally overwrites `gc_sp` itself. Tracked by the new
  `gc_sp_global_stores` counter in `OptimizationStats` (issue #181).
- ADR-0018: shadow-stack micro-optimizations identified by OSACA 0.7.1 and llvm-mca 19
  (znver4) analysis of the `mark-multiples` inner loop. Finds AGU saturation (~15 cy),
  49% RAT stalls from integer PRF exhaustion, and proposes five decisions (D1–D5)
  targeting `gc_sp` register caching as the primary lever (issue #181).

### Changed
- Split `clojure-codegen`'s cold surface out of `lib.rs` into `options`
  (`OptimizationLevel`/`IrOptimizationMode`/`IrExperiment`/`CodegenOptions`),
  `stats` (`OptimizationStats`), `value` (`Flow`/`VKind`/`prim_fixnum_result`/
  `prim_imm_result`), `runtime_abi` (`Runtime` and `declare_runtime`),
  `constants` (ABI tag constants and `collect_strings`), and `diagnostics`
  (`single`/`single_d`) (issue #113). `lib.rs` re-exports the previous public
  API unchanged; no signature, symbol, layout, or ABI changed. `FnGen` (the
  hot-path lowering, ~2.6k lines) is untouched and stays in `lib.rs`,
  tracked by issue #114. No behavior change: 25/25 codegen unit/integration
  tests, `make compatibility` (385 active, 0 failed, 0 unexpected), `make
  test-runtime-sanitize`, `make docs-check`, and a full Cormen A/B gate (7
  repetitions, scale 25, 30 cases) confirm identical checksums across all
  cases and a median wall-time ratio of 1.00x (0.89x-1.06x per case,
  noise-level for these short-running benchmarks).
- Split `clojure-codegen`'s 1113-line `ir_adapter.rs` into `escape` (functions
  taken as a value), `facts` (the interprocedural fixed point proving which
  method parameters are always fixnum), `scalar_lowering` (constant folding
  of pure scalar islands through `clojure-ir`), and `specialization`
  (fixnum-representation inference and AST specialization) (issue #118).
  `ir_adapter.rs` is now a 93-line facade documenting pass order and
  dependencies. No behavior change: 20/20 codegen unit tests, `make
  compatibility` (385 active, 0 failed, 0 unexpected), and a full Cormen A/B
  gate (7 repetitions, scale 25, 30 cases) confirm identical checksums
  across all cases and a median wall-time ratio of 1.00x (0.94x-1.10x per
  case, within measurement noise for these short-running benchmarks).

### Fixed

- Force the C locale (`LC_ALL=C`) in `scripts/aggregate-benchmark-runs.sh` and its
  test. Under a locale with a comma decimal separator (e.g. `pt_BR.UTF-8`), awk's
  `sprintf` embedded extra commas in formatted metrics, corrupting the
  comma-separated output, and the test's own `$column + 0` numeric coercion
  silently truncated fractional values at the locale-specific decimal point,
  masking the corruption.
- Update the `tests/scripts/check-rust-file-size.sh` fixture to the `src/compiler/`
  layout (previously `crates/`), which the size gate now scans after the
  standard-library reorganization.
- Add missing `//!` module documentation to the `clojure-analyzer` submodules
  (`ast`, `top_level`, `analysis`, `optimizations`, `primitives`) introduced
  by the issue #112 split, required by `scripts/check-docs.sh`.

### Changed
- Split `clojure-analyzer`'s 2789-line `lib.rs` into `ast` (backend AST and
  primitive table), `top_level` (`def`/`defn`/`defrecord`/`defprotocol`/
  `extend-type`/`defmulti`/`defmethod` recognition), `analysis` (the `Frame`/
  `Analyzer` scope, capture, and expression-analysis core, kept as one
  cohesive module), `optimizations` (the transient-accumulator rewrite), and
  `primitives` (primitive name table and arity checks) (issue #112).
  `lib.rs` is now a 37-line facade. No behavior change: 12/12 unit tests,
  `make compatibility` (385 active, 0 failed, 0 unexpected), and a full
  Cormen A/B gate (7 repetitions, scale 25, 30 cases) confirm identical
  checksums across all cases and a median wall-time ratio of 1.03x, within
  measurement noise for these short-running benchmarks.
- Add 19 characterization tests for the bootstrap interpreter's `var` and
  `apply` special forms, user-function arity errors (fixed and variadic),
  malformed `let`/`loop` binding vectors, unbound-symbol resolution, `def`
  redefinition, and `recur` outside a loop/fn (issue #116). No new special
  form or semantics; `cargo-llvm-cov` is unavailable in this sandbox, so exact
  coverage deltas are left to CI's existing ratchet.
- Extract namespace-dependency loading (`parse_requires`,
  `implicit_builtin_requires`, `load_deps`, the built-in module table) from
  `clojure-native-cli`'s `main.rs` into a `project` module (issue #115), leaving
  `main.rs` a 397-line composition root of command dispatch. The 63 E2E tests and
  2 unit tests are unaffected; CLI commands, exit codes, and diagnostics are
  byte-identical.
- Split `generate_suite.rs`'s single 2660-line `fixtures()` literal into
  `level_a_b_c_core_cases`, `level_b_stdout_baseline_cases`,
  `level_b_io_prerequisites_cases`, `level_b_io_followups_cases`,
  `level_d_cases`, and `level_e_cases` (issue #111), each independently
  reviewable. `fixtures()` now concatenates them in the original order.
  Regenerating the suite is verified byte-identical (same 1525 files, same
  checksum manifest digest).
- Split `clojure-test-support`'s 1977-line `lib.rs` into `manifest`, `execution`,
  `workspace`, `comparison`, `checksum`, `report`, and `oracle` modules (issue
  #110), leaving `lib.rs` a 76-line facade re-exporting the unchanged public API.
  Behavior-preserving; the conformance CLI, `generate_suite` example, and 26
  unit tests are unaffected.
- Add a positive/negative test matrix for every `clojure-ir` safe pass
  (simplify-cfg, checked-constant-folding, copy-propagation, local-cse,
  branch-simplification, effect-aware-dce), 11 additional verifier diagnostic
  cases (structural, dominance, ABI, and GC-root invariants), and printer
  snapshots covering every `InstructionKind`/`Terminator`, block-parameter
  joins, and loops (issue #117). No pass, output, or generated assembly changes.

- Move Rust unit-test bodies out of production modules into mirrored
  `src/compiler/<crate>/tests/unit/<module>/mod.rs` paths without changing
  assertions (issue #165).

## [0.0.3] - 2026-07-30

### Fixed

- Synchronize the native I/O end-to-end expectation with the `:open-reader`
  operation reported by the current reader contract.
- Release temporary GC roots when a function with no local root slots returns.

### Changed
- Remove the `prototypes/` folder (the `p01-cranelift-exe` disposable spike that
  validated ADR-0001's Cranelift-to-native-executable backend question) and the
  now-unused workspace `exclude` entry for it; `specs/IMPLEMENTATION_PLAN.md` keeps
  documenting the Fase 0.3 methodology as a historical record.
- Untrack four compiled build artifacts accidentally committed to the repository
  root during early native-codegen development (`factorial-native-bigger`,
  `loop-benchmark-native`, `sieve-native` ELF executables, and
  `sieve_native.asm`), and add `.gitignore` entries preventing their
  reintroduction.
- Remove `kw.clj`, a leftover ad-hoc debugging scratch file with no references
  elsewhere in the repository.
- Move the `native_http_server.clj` runnable example from the repository root to
  `examples/`, alongside the other example programs.
- Move the compiler crates to `src/compiler/` and the standard library to
  `src/stdlib/`, updating workspace members, size/coverage baselines, lint and
  coverage scripts, conformance `tracking` pointers, and documentation to the new
  layout. Behavior-preserving; `include_str!` module paths are unchanged because
  both trees moved one level deeper together.
- Refresh the documentation site conformance banner to the current matrix totals
  (528 A–E cases, 372 active), replacing the earlier 460/186 snapshot.

### Added
- Add a closed-`*out*` check to `clojure.core` `flush` (issue #163), which now
  raises `:invalid-input` like `pr`/`prn`/`newline`, and record the native error
  contracts for `spit` on a directory and `with-out-str`/`with-open` bodies that
  throw; promotes 4 fixtures.
- Add the always-available `clojure.edn` namespace (issue #160) with native `read`
  and `read-string` over the runtime EDN reader (sets, catchable `:invalid-input`
  on `#=`/incomplete input); a leading options map is accepted, with `:eof`
  honored by `read`. Promotes 5 fixtures; the custom `:default` tag-reader boundary
  stays pending.
- Add `clojure.core` `read` (issue #158): reads one form from a string reader,
  honoring an `{:eof v}` options map at end-of-input, backed by new `read-from`/
  `reader-eof?` runtime primitives. Runtime reader parse errors (including the
  `#=` eval macro and incomplete forms) now raise a catchable `:invalid-input`
  instead of aborting, so `read`/`read-string` recover with try/catch; promotes 4
  fixtures.
- Add 67 pending level-A reader fixtures (issue #156) covering every previously
  untraced Clojure 1.12.5 reader-syntax scenario (bigint/bigdecimal/ratio/radix/
  symbolic-value/array-class literals, regex/anonymous-function/discard/conditional/
  namespaced-map/tagged/record-constructor reader macros, metadata, lexical,
  diagnostics, and source-mapping), wiring each into the reader catalog and raising
  `reader-syntax-coverage` traceability from 48.06% to 100.00% (0 missing scenarios).
- Add `clojure.core` `ex-info` and `ex-message` (issue #154): `ex-info` builds a
  tagged exception value whose data and message are read back by `ex-data`/
  `ex-message`, while directly-thrown data maps keep map-identity `ex-data` (the
  `cljn.io` `:kind` contract is unchanged). The native `slurp` open failure now
  reports operation `:open-reader`, promoting 5 exception/lifecycle fixtures.
- Add the `clojure.core` printing functions `pr`, `prn`, and `newline` (issue #152):
  variadic `pr`/`prn` write their arguments to the current `*out*` (native output
  does not quote strings, a deliberate reader-syntax divergence from the JVM), and
  all three raise `:invalid-input` when `*out*` is a closed writer, promoting 9
  printing fixtures plus the `argv`/environment/cwd integration case to `active`.
- Add the `cljn.process` working-directory and environment API (issue #147): `cwd`
  (returns a `cljn.io` path value composing with the path-algebra functions) and
  `environment` (an immutable map of all environment variables), backed by
  getcwd/environ runtime primitives, promoting 6 conformance fixtures to `active`.
- Add the `cljn.io` recursive and attribute API (issue #144): `attributes`,
  `copy-tree!` (preserving symbolic links), and `delete-tree!` (with an
  ignore-missing option), both refusing the filesystem root without touching disk,
  completing the `cljn.io` conformance surface (10 fixtures promoted to `active`).
- Add the `cljn.io` path-algebra API (issue #142): `path` now yields a distinct
  path value, `parent`/`file-name`/`join` require it, and `absolute?`, `normalize`
  (lexical), and `real-path` (realpath) join the surface, promoting 10 conformance
  fixtures to `active`.
- Add the `cljn.io` symbolic-link and copy API (issue #140): `create-symlink!`,
  `read-link`, `symlink?`, and `copy!`, backed by symlink/readlink/lstat runtime
  primitives, promoting 12 conformance fixtures to `active`.
- Add the `cljn.io` random-access API (issue #138): `seek!`, `truncate!`, and
  `position` over file readers/writers, backed by fseek/ftruncate/ftell runtime
  primitives and `file-reader?`/`file-writer?` predicates, promoting 9 conformance
  fixtures to `active`.

- Add `make benchmark-page-refresh` to run tests, Native × JVM comparisons, status
  validation, and deterministic Pages data/chart generation in one Bash workflow.
- Add Tidy First rules for AI agents, including change classification, isolated
  branches and pull requests, behavior-preserving evidence, and explicit stop
  conditions.
- Add weekly Dependabot updates for Cargo dependencies and GitHub Actions.
- Add a gradual Rust module-size gate with explicit limits and grandfathered
  baselines that prevent oversized existing files from growing silently.
- Add a pull-request template and explicit AI-agent rules requiring issue linkage,
  scoped changes, TDD evidence, and truthful validation records.
- Add versioned crate and high-risk-module coverage baselines, a no-regression
  ratchet, JSON reports, and a 90% executable-Rust diff-coverage gate to `make coverage`.
- Add an AI-agent story-point guard that blocks feature implementation for
  unestimated Roadmap issues, epics, roll-ups, and issues above 8 points, with
  offline tests and fail-closed local commit/push hooks.
- Add a frozen Clojure 1.12.5 reader capability catalog and an offline
  `reader-syntax-coverage` gate that reports traceability, native executable support,
  strict JVM parity, and the exact remaining scenario counts.
- Add this release changelog and enforce `Unreleased` updates through repository
  instructions, contributor guidance, documentation checks, and the staged pre-commit
  hook.
- Add the backend-neutral `clojure-ir` crate with explicit CFG blocks and values,
  representation and effect facts, deterministic printing, structural verification,
  liveness analysis, and conservative root-slot planning.
- Add checked constant folding, CFG and branch simplification, copy propagation, local
  common-subexpression elimination, and effect-aware dead-code elimination.
- Add the opt-in `--ir-opt none|safe` compiler switch while retaining `none` as the
  stable default.
- Add dual-mode language conformance execution through `--ir-opt`.
- Add a paired, alternating Cormen native A/B gate with raw samples, environment
  metadata, medians, MAD, and deterministic bootstrap confidence intervals.
- Add ADR-0015 for internal unboxed values, virtual GC roots, specialized direct-call
  ABIs, and measured reduction of C runtime boundaries.
- Add the isolated `--ir-experiment adr15` candidate with compact root frames, raw
  fixnum locals/loops, checked raw arithmetic, specialized fixed-arity entries, and
  generic-boundary fallbacks.
- Add deterministic aggregate lowering metrics through `--ir-stats PATH` and make the
  paired Cormen runner configurable for `safe`-versus-candidate comparisons.
- Add ADR-0013 Gate 1 static module loading: initialized top-level `def` globals with
  permanent GC roots, a `--source-path` multi-file namespace graph with transitive
  `:require` resolution, dependency-cycle and missing-file diagnostics, and an embedded
  built-in source bundle resolved ahead of local roots.
- Add per-namespace symbol resolution (namespace-mangled `def`/`defn`, alias and
  `clojure.core` auto-refer), namespaced keywords, and the `string?`/`int?`/`keyword?`/
  `vector?`/`map?`/`bytes?` type predicates plus `str-split`.
- Add the ADR-0013 P0/P1 native connector namespaces `cljn.http.request`,
  `cljn.http.response`, `cljn.pedestal.chain`, `cljn.pedestal.route`, and
  `cljn.pedestal.connector`: request/response validation with categorized error maps,
  a synchronous interceptor chain (`:enter`/`:leave`/`:error`, termination, recovery),
  a deterministic linear router (`:param` capture, 404/405, ambiguity rejection), and
  `test-request` sharing the same dispatch path as the network route.
- Add the strict bounded HTTP/1.x `parse-http-request` and `serialize-http-response`
  runtime primitives (ADR-0013 Gate 4), rejecting Transfer-Encoding, divergent
  Content-Length, folded headers, NUL, bare CR/LF, invalid tokens/versions, header
  injection, and limit overflow.
- Add the loopback HTTP socket provider (`T_HTTP_SERVER`,
  `http-server-open`/`-port`/`-accept`/`-respond`/`-close`) with a Clojure-driven
  synchronous service loop, bounded timed reads, and GC-sweep descriptor cleanup,
  serving real ephemeral-port loopback requests (ADR-0013 Gate 4).
- Add a self-pipe `SIGINT`/`SIGTERM` stop mechanism, `http-server-stop`, and the
  `cljn.pedestal.service` lifecycle (`start!`/`serve!`/`serve-one!`/`server-port`/
  `stop!`) that drives the connector's shared dispatch over the provider and shuts
  down cleanly on a signal or a dispatch-path stop (ADR-0013 §3/§6, Gate 5).
- Add the root `native_http_server.clj` runnable example with loopback health checks
  and a bounded JSON body-dump endpoint for manual `curl` validation.
- Emit response headers in deterministic lowercase lexical order and cover the
  no-descriptor-leak service contract with a multi-request end-to-end test
  (ADR-0013 Gate 4 acceptance #6, Gate 5).
- Add the `runtime_http.c` HTTP parser/serializer fuzz harness to the C runtime test
  suite, exercising an adversarial corpus and every input prefix under ASan/UBSan via
  `make test-runtime-sanitize`, and an open/close-cycle descriptor-leak end-to-end
  test (ADR-0013 Gate 4 CI hardening).
- Add a subprocess start/serve/stop cycle gate (default 200, `CLJN_HTTP_CYCLES=1000`
  in CI) that verifies repeated full server lifecycles serve one request and exit
  cleanly with no crash or hang (ADR-0013 Gate 4 acceptance #5/#6).
- Add a continuous libFuzzer target for the HTTP request parser
  (`tests/fuzz/http_parse_fuzz.c`) with the `scripts/fuzz-http.sh` runner and the
  `make fuzz-http` entry point, seeded from the deterministic corpus (ADR-0013 Gate 4).
- Add a CI `security` job that runs the runtime C harnesses under ASan/UBSan, the
  1000-cycle HTTP start/serve/stop gate, and an HTTP parser fuzz smoke.
- Add the active `e.pedestal.native_connector_hello` conformance fixture that builds
  and runs a native `cljn.pedestal.*` router connector through the in-memory
  `test-request` dispatch path with no JVM or network, while the upstream
  `e.pedestal.hello_world_api` fixture stays `pending` (ADR-0013 §11, Gate 5).
- Add ADR-0016 defining the Clojure/JVM oracle classification policy (`equal` vs
  `not-applicable` vs `expected-diff`) and a mechanical decision rule based on
  whether the JVM can evaluate a case and whether it deliberately differs.
- Add the separate `benchmarks/http/` suite (ADR-0013 Gate 6) that drives the native
  `cljn.pedestal.*` connector and the pinned upstream Pedestal http-kit connector
  (0.8.2-beta-10) through one shared load client, proves byte-identical responses by
  SHA-256 before comparing timing, and records medians over repetitions with
  environment metadata. It is versioned apart from the language conformance and
  Cracking/Cormen/Exercism catalogs and runs on demand outside CI.
- Add the `tests/differential/pedestal/` interceptor-chain differential (ADR-0013
  Gate 3) that runs a scenario corpus through the compiled `cljn.pedestal.chain` and
  the pinned upstream `io.pedestal.interceptor.chain` under the same
  terminate-on-`:response` rule and diffs the observable output, proving native
  interceptor order, termination, unwind, and recovery match the manual oracle. It
  resolves Pedestal from Clojars and runs on demand outside CI.
- Add `specs/PEDESTAL_UPSTREAM_INVENTORY.md` (ADR-0013 Gate 7): the pinned upstream
  Pedestal snapshot, its namespace inventory, the first compilation blocker per P2
  candidate, and the decision that compiling upstream Pedestal (P2) is not useful
  until general Java interop, an async model, and user macros exist — no P3 work is
  proposed.
- Auto-load compiler-owned `cljn.io` and `cljn.process` modules for qualified calls
  without `:require`, exposing the path/filesystem wrappers backed by existing
  ADR-0007 primitives and stable `:invalid-input` data errors (issue #103).
- Add the `cljn.io` stream API (issue #121): file and in-memory `reader`/`writer`/
  `input-stream`/`output-stream`/`string-reader`/`string-writer`, handle `read-char`/
  `read-line`/`unread-char`/`write!`/`flush!`/`close!`/`closed?`/`writer-string`, and
  the `doto` threading macro, backed by reader/writer closed-state and pushback plus
  new stream runtime primitives, promoting 48 conformance fixtures to `active`.
- Add the `cljn.io` byte-stream API (issue #125): `byte-input-stream`/`byte-output-stream`,
  `read-bytes`, `write-bytes!`, `output-bytes`, and `read-block!`, backed by RD_BYTES/
  WR_BYTES stream kinds and new runtime primitives, promoting 19 conformance fixtures
  to `active`.
- Add the `cljn.io` byte API (issue #119): `bytes` (from a 0..255 vector), `bytes?`,
  `bytes->string` (UTF-8-validated), `bytes->vector`, `string->bytes`, and
  `byte-count`, backed by new `bytes-of-vec`/`bytes->vec`/`valid-utf8?` runtime
  primitives, promoting 18 conformance fixtures from `xfail` to `active`.

### Changed

- Publish benchmark CSVs and Pages assets from per-case medians over ten complete
  Native × JVM rounds, with cross-round validation and retained raw samples; refresh
  the versioned comparison artifacts with the first ten-round result.
- Update the Cranelift backend crates to 0.134.2, `sha2` to 0.11, and `toml` to
  1.1, including the required code-generation API migration.
- Refresh every ADR `Status` field to reflect the delivered state: ADR-0001–0008 are
  accepted and implemented, ADR-0011 and ADR-0016 are implemented, ADR-0012 is
  partially implemented (file-size gate landed, module extraction pending), and
  ADR-0013 is accepted with P0/P1 delivered (Gates 1–7) while P2/P3 remain pending.
- Classify the conformance cases the manual Clojure/JVM 1.12.5 oracle cannot treat
  as equal (ADR-0016): 33 native-only or JVM-rejected cases become
  `oracle = not-applicable` and 11 deliberate representation/ordering/`*out*`-routing
  differences become `oracle = expected-diff`, and one stale `expected-diff` that the
  JVM actually matches is demoted to `equal`. Every `status` and `expected.*` output
  is unchanged, so `make compatibility` still enforces the same native behavior;
  `make compatibility-oracle` now runs green with no failures or unexpected passes.
- Stop tracking the local `.lsp/.cache/` editor cache and ignore future cache files.
- Require every AI-assisted feature to start from an issue registered in the public
  project, use a `feature/<issue-number>-<semantic-description>` branch, and reach
  `master` through a pull request; documentation checks now preserve this policy.
- Keep ADR-0015 outside the admitted `safe` profile after its first full Cormen gate
  recorded candidate/control ratios of 1.0066 wall and 1.0054 CPU, failed the required
  3% gain, and exceeded the per-case point-estimate ceiling.
- Mark ADR-0014 and the optimization IR specification as partially implemented rather
  than describing the complete whole-function pipeline as delivered.
- Extend benchmark runners and project documentation with the experimental IR profile
  and its promotion contract.
- Propagate proven fixnum representations through sequential bindings, loop/recur
  fixed points, intrinsic integer results, and non-escaping fixed-arity direct
  functions. Proven arithmetic and comparisons now omit redundant type guards while
  preserving overflow, divide-by-zero, and runtime slow paths.

### Performance

- Elide zero-slot shadow-stack frames for rootless functions whose temporary-root
  accounting is balanced, while preserving frame cleanup for heap results (issue
  #149, ADR-0017).
- Refresh all 98 Native versus Clojure/JVM measurements at `424ba20`, regenerate the
  report and GitHub Pages charts, and preserve matching checksums. Cormen native wall
  time fell from 30.06 s to 27.23 s and CPU from 29.95 s to 27.09 s in the new
  single-run snapshot; paired measurements remain authoritative for optimization
  promotion.
- Preserve all 30 Cormen checksums in the seven-pair, scale-25 IR comparison and pass
  the blocking non-regression gate. The opt-in `safe` profile records
  candidate/control ratios of 0.9568 for wall time and 0.9565 for CPU, corresponding
  to median improvements of 4.32% and 4.35%; `none` remains the default.

## [0.0.2] - 2026-07-28

### Added

- Add static multi-file namespace loading, namespace-qualified definitions, and
  permanently rooted top-level globals.
- Add compiler-owned `cljn.http.*` and `cljn.pedestal.*` namespaces with request and
  response helpers, interceptor chains, deterministic routing, connector validation,
  an HTTP/1.x request parser, and response serialization.
- Add native dynamic streams, `binding`, input helpers, UTF-8 character values, bytes,
  paths, file streams, filesystem operations, process arguments, environment access,
  and runtime `read-string`.
- Add boxed floating-point values and polymorphic numeric operations.
- Add native C runtime unit, ABI, error, GC-stress, ASan, and UBSan test harnesses.
- Add the pinned Exercism conformance and performance corpus.
- Add the multilingual GitHub Pages project site and reproducible Rust benchmark chart
  generator.
- Add repository-wide documentation, TDD, lint, hook, and quality-gate policies.

### Changed

- Modularize the embedded C runtime by subsystem while preserving one amalgamated
  translation unit and public ABI.
- Add structural transients, transient-backed `mapv` and `into`, conservative
  interprocedural uniqueness analysis, and permanent caching of immediate vector
  literals.
- Expand and promote the executable conformance catalog for native I/O, floating-point
  code generation, Exercism, and the Pedestal target.
- Refresh Native versus Clojure/JVM benchmark results, summaries, SVG charts, and the
  project dashboard.

## [0.0.1] - 2026-07-27

### Added

- Establish the Rust workspace, spanned reader, bootstrap interpreter, semantic
  analyzer, Cranelift AOT backend, native CLI, and compact C runtime.
- Compile native control flow, recursion, closures, higher-order calls, multiple and
  variadic arities, `apply`, known core macros, records, protocols, and multimethods.
- Add tagged fixnums, checked native arithmetic fast paths, a precise non-moving
  mark-sweep collector, fixed shadow-stack frames, and direct root stores.
- Add persistent lists, bitmap-trie vectors, hybrid HAMT maps and sets, sorted
  collections, and initial transients.
- Add the executable A–E conformance suite, coverage and CI gates, Clojure linting, and
  90 chapter-organized Cracking and Cormen benchmark programs with JVM comparisons.
- Add bilingual project documentation, architecture specifications, and the initial
  architectural decision records.

[Unreleased]: https://github.com/EwertonDCSilv/clojure-compiler/compare/v0.0.5...HEAD
[0.0.5]: https://github.com/EwertonDCSilv/clojure-compiler/compare/v0.0.4...v0.0.5
[0.0.4]: https://github.com/EwertonDCSilv/clojure-compiler/compare/v0.0.3...v0.0.4
[0.0.3]: https://github.com/EwertonDCSilv/clojure-compiler/compare/v0.0.2...v0.0.3
[0.0.2]: https://github.com/EwertonDCSilv/clojure-compiler/compare/v0.0.1...v0.0.2
[0.0.1]: https://github.com/EwertonDCSilv/clojure-compiler/releases/tag/v0.0.1
