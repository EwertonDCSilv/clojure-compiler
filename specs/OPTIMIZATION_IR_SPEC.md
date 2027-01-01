# Optional Optimization IR Specification

- Status: **Partially implemented**
- Decision: [ADR-0014](adr/0014-optional-optimization-ir.md)
- Related:
  [compiler pipeline](COMPILER_PIPELINE.md),
  [ADR-0001](adr/0001-code-generation-backend.md),
  [ADR-0002](adr/0002-memory-management.md),
  [ADR-0006](adr/0006-codegen-optimization.md),
  [ADR-0009](adr/0009-benchmark-performance-study.md),
  [ADR-0010](adr/0010-interprocedural-ephemeral-vectors.md),
  [ADR-0015](adr/0015-internal-value-root-and-abi-specialization.md), and
  [optimization plan](optime.md)

## 1. Purpose

This specification defines a compiler-owned intermediate representation and a
conservative optimization pipeline between the analyzed Clojure program and Cranelift.
The IR exists to expose Clojure semantics, effects, control flow, safepoints, and value
facts before backend lowering so that the compiler can emit simpler Cranelift IR and,
consequently, better machine code.

The complete path is **Planned**:

```text
Reader
  -> known expansion
  -> Analyzer AST
  -> Optimization IR
  -> verified optimization passes
  -> root plan
  -> Cranelift IR
  -> machine object
  -> native executable
```

The current direct path remains the default:

```text
Reader -> known expansion -> Analyzer AST -> Cranelift IR -> native executable
```

The optimization IR is opt-in. Cargo release mode, Cranelift optimization level, or
the presence of profiling data must not enable it implicitly.

### 1.1 Executable implementation snapshot

The current opt-in slice delivers:

- the backend-neutral `clojure-ir` workspace crate;
- deterministic values, blocks, CFG terminators, effects, representations, printer,
  verifier, liveness, and conservative root-slot planning, with root stores that the
  strict verifier proves on every path (#498);
- checked folding, CFG cleanup, copy propagation, local CSE, branch simplification,
  and effect-aware DCE, with verifier checks around transformations;
- `--ir-opt none|safe`, with `none` remaining the default;
- lowering and re-materialization of pure scalar expression islands while every AST
  container is traversed conservatively;
- fixnum representation propagation through sequential `let` bindings, loop/recur
  fixed points, intrinsic integer-returning primitives, and non-escaping fixed-arity
  direct calls;
- direct fixnum arithmetic and comparison lowering without redundant type guards,
  while retaining overflow, divide-by-zero, and runtime slow paths;
- the whole-program model of #496 (functions with arity dispatch, calls, closures,
  captures, globals, the heap-constant pool) and `verify_module`, which no lowering
  produces yet;
- the exception model of #497 (`Invoke` terminators, try regions with saved
  runtime state, region pruning) and the runtime-effect table that codegen injects
  from `runtime/abi.tsv`, which no lowering produces yet;
- the `clojure-ir-lower` crate (#499), which lowers values and control flow of whole
  programs (literals and the constant pool, locals, `do`, `let`, `if`, `loop`,
  `recur`, `throw`, method arity dispatch, and `main`) into a verified `Module`; no
  build uses it yet;
- in the same crate, the lowering of calls (#501): direct calls through the generic
  entry, calls of function values, `apply`, function references, closures, and
  capture reads;
- the lowering of primitive calls through the catalog (#1435): runtime calls of each
  operation's row, without fast paths, and computed collection literals; checked
  fixnum arithmetic and comparison lower as `Unary`/`Binary` instead (#1452);
- the lowering of `try`, `catch`, and `finally` (#503) as the runtime call
  `cljn_try` over closures of the analyzer's thunks;
- the lowering of `def` globals, records, method registrations, and protocol and
  multimethod stubs (#504);
- `compile_ir_module` in `clojure-codegen` (#505), the backend from a verified
  `Module` to an object for the subset of §7.2, with the conservative root frame of
  `plan_roots` (#507), the calls and closures of #1444, the runtime calls, heap
  constants, and globals of #1445, and the entries, dispatch stubs, and process
  entry of #1446 (`compile_ir_program`), which only the integral pipeline uses;
- the diagnostic integral pipeline (#508, §4.1): `build --ir-pipeline integral`
  lowers the whole program to the IR and compiles it with that backend, with no pass
  and no fallback;
- the `TypeTest` instruction (#1441), to which the three inline type tests lower, so
  every analyzer construct now lowers;
- the primitive catalog of #500 in `clojure-ir-lower`: one descriptor for each of
  the 242 concrete primitive operations (§6.4.1);
- active conformance execution in either mode; and
- `benchmarks/cormen/compare-ir.sh`, which records paired alternating samples and
  calculates median, MAD, and deterministic bootstrap intervals.

This is not the complete pipeline drawn above. Unsupported and effectful AST regions
still use the direct lowering, and no build lowers whole functions from IR to
Cranelift: the backend of #505 runs only in its tests. The `safe` profile
remains explicit and `none` remains the default.

The current full A/B execution preserved all 30 checksums and passed the blocking
performance gate. Across seven paired alternating scale-25 repetitions, aggregate
candidate/control was 0.9568 for wall time and 0.9565 for CPU: median improvements of
4.32% and 4.35%, respectively. The versioned
[report](../benchmarks/cormen/results/ir-ab-report.md) and
[raw samples](../benchmarks/cormen/results/ir-ab-raw.csv) are the current evidence; the
whole-function work remains necessary to deliver the complete architecture.

## 2. Goals

The first complete gate must:

1. preserve the observable semantics of the direct codegen path;
2. remove redundant calls, guards, branches, loads, stores, and allocations where a
   proof is available;
3. make liveness and GC root placement explicit at safepoints;
4. retain exact slow paths for dynamic types, overflow, exceptions, and unsupported
   specialization;
5. remain backend-neutral above the final Cranelift lowering;
6. produce deterministic, source-related IR dumps for tests and diagnosis;
7. keep the feature disabled by default; and
8. pass the Cormen non-regression gate in section 13 before a pass enters the public
   optimization profile.

The implementation must improve measured native execution time. Reducing instruction
count or producing visually smaller assembly is not sufficient acceptance evidence.

## 3. Non-goals

The initial IR does not:

- replace Cranelift;
- rewrite textual assembly or depend on x86_64 instruction spelling;
- introduce a JIT, profile-guided recompilation, or deoptimization;
- change the public tagged `Value` representation or Clojure call ABI;
- change language semantics, numeric overflow behavior, exception order, or evaluation
  order;
- introduce a moving or concurrent collector;
- infer complete static Clojure types;
- make the optimizer the default; or
- accept a Cormen regression in exchange for a gain in another benchmark suite.

LLVM, a C backend, PGO, vectorization, and architecture-specific peepholes remain
separate decisions.

## 4. CLI and configuration contract

### 4.1 Public switch

**Implemented, experimental:** `clojure-native build` accepts:

```text
--ir-opt none|safe
--ir-experiment none|adr15
--ir-stats PATH
```

`none` is the default and retains the direct Analyzer-AST-to-Cranelift path. `safe`
selects the verified IR pipeline and only the passes that have satisfied the Cormen
gate.

Examples:

```bash
# Current/default pipeline
clojure-native build app.clj -o app --ir-opt none

# Optional optimization IR
clojure-native build app.clj -o app-opt --ir-opt safe

# Isolated ADR-0015 candidate plus deterministic structural metrics
clojure-native build app.clj -o app-adr15 \
  --ir-opt safe --ir-experiment adr15 --ir-stats target/app-adr15.stats.json
```

`adr15` requires `--ir-opt safe` and is not part of the admitted `safe` manifest. Its
first blocking Cormen run did not satisfy the promotion gate.

**Implemented, diagnostic (#508):** `build --ir-pipeline direct|integral` selects the
pipeline that lowers the analyzed program. It is the IR baseline of ADR-0034 D2, a
harness configuration, so the help does not list it and no default changes:

- `direct`, the default, is the analyzer-AST emitter, which every public mode uses,
  `--ir-opt safe` included;
- `integral` lowers the whole program, compiled core included, with
  `clojure-ir-lower` and compiles the module with `compile_ir_program`. The backend
  runs eight passes on each function before its root plan, in this order:
  - the scalar replacement of §9.3.2 (#1176);
  - the short-circuit threading of §9.3.5 (#1529);
  - the unboxed doubles of §9.3.1 (#1488);
  - the loop versioning on unboxed or counted invariants of §9.3.5 (#1529, #514);
  - the region versioning of §9.3.4 (#513);
  - the counted-loop versioning of §9.3.3 (#1164);
  - the strength reduction of counter products of §9.3.3 (#1528);
  - the SCCP fact propagation of §9.3 (#1163). A lowering failure is the build error `E0120`
  (`modo IR integral: …`), and no object is written; there is no fallback to the
  direct emitter. Because it runs neither the safe profile nor an experiment, it
  rejects `--ir-opt safe`, `--ir-experiment`, and `--ir-dump`.

The conformance runner forwards the same flag to every native build
(`make compatibility CONFORMANCE_ARGS='--ir-pipeline integral'`).

The existing Cranelift option remains independent:

```text
--opt-level none|speed|speed-and-size
```

The primary IR acceptance comparison uses `--opt-level none` on both sides, isolating
frontend optimization from Cranelift's own optimizer. Additional `speed` measurements
are informative and cannot replace the primary gate. `compare-ir.sh --opt-level LEVEL`
runs both sides at the same `LEVEL` (default `none`) and refuses a comparison before
measuring when a compiler's effective `--print-build-config` differs from the request
or when the two sides differ in backend pipeline, Cranelift level or host emulation
(#495). Isolating one pass at a time needs per-pass switches the compiler does not
expose yet; it remains **Planned** under #495.

### 4.2 Default invariants

- Omitting `--ir-opt` is equivalent to `--ir-opt none`.
- `cargo build --release` does not change the IR mode.
- No environment variable silently enables IR optimization.
- An unknown IR mode is a CLI error.
- This specification does not permit `safe` to become the default. That change requires
  a superseding ADR and a new benchmark decision.
  [ADR-0034](adr/0034-ir-migration-promotion-and-direct-path-retirement.md)
  (**Proposed**) defines that decision, its compile budgets, its HTTP rule, and the
  retirement of the direct path; no default has changed.

### 4.3 Diagnostic output

**Partially implemented (#494):** `clojure-native build --ir-opt safe --ir-dump FILE`
writes deterministic textual IR before and after each pass of the safe pipeline, root
planning included. It covers the code the adapter lowers today: each scalar island
lowered from a primitive call. Literal-only islands, which no pass can change, are
omitted. `--ir-dump-fn NAME` keeps only the islands of one function, named as `ns/name`
or by linkage symbol. The top-level code appears only in an unfiltered dump. Without
`--ir-opt safe`, the CLI rejects the dump option before compiling.

Format version 1:

```text
;; clojure-native ir-dump v1
;; function user__f method 0
== input
fn scalar @0:12..23 {
  ...
}
== simplify-cfg (unchanged)
== checked-constant-folding
fn scalar @0:12..23 {
  ...
}
```

A pass that changed the function is followed by the IR it left; an unchanged pass shows
its header only. The `fn` header carries the source identifier and byte span of the
island's call. Dumps contain stable block and value numbering, pass names, and no
pointer addresses or temporary paths.

IR dumping must not change optimization decisions or generated code: the executable is
byte-identical with and without `--ir-dump`.

**Planned:** dumps of whole-function CFGs, once the adapter lowers them (ADR-0014).

## 5. Ownership and crate boundary

**Partially implemented:** the workspace contains the `clojure-ir` and `clojure-ir-lower`
crates.

```text
src/compiler/clojure-ir/
├── src/
│   ├── lib.rs
│   ├── model.rs
│   ├── builder.rs
│   ├── effects.rs
│   ├── verify.rs
│   ├── print.rs
│   ├── analysis/
│   │   ├── dominators.rs
│   │   ├── liveness.rs
│   │   └── loops.rs
│   └── passes/
│       ├── simplify_cfg.rs
│       ├── sccp.rs
│       ├── cse.rs
│       ├── dce.rs
│       ├── guard_elimination.rs
│       └── licm.rs
└── tests/
```

Responsibilities:

- `clojure-analyzer` owns Clojure name resolution, arity, lexical scope, and semantic
  validation.
- `clojure-ir` owns canonical control flow, facts, effects, verification, liveness, and
  backend-neutral transformations.
- `clojure-ir-lower` (D42 of #499) owns the whole-program lowering of the analyzer AST
  into `clojure-ir`. It depends only on those two crates, so it is tested without
  Cranelift, and `clojure-codegen` and the CLI only consume its `Module`.
- `clojure-codegen` owns final lowering to Cranelift, ABI calls, object emission, and
  runtime linkage.
- `clojure-native-cli` owns option parsing and pipeline selection.

Cranelift types, blocks, instructions, and function handles must not appear in the
public `clojure-ir` model.

## 6. Core IR model

### 6.1 Program and functions

**Implemented model (#496); lowering implemented (#499, #501, #1435, #503, #504, #1441).** The IR is a
control-flow graph with block parameters rather than implicit AST nesting or mutable
local slots:

```text
Module                          (self-contained: verified and printed as a whole)
  functions: Function[]         FunctionId = index, analyzer order, unique names
  constants: HeapConstant[]     ConstId = index; a collection references earlier entries
  global_count                  GlobalId < global_count
  main: FunctionId?             tagged, no parameters, no captures

Function
  name, source span
  abi: Tagged | Private { of: FunctionId }
  captures                      values a closure of the function holds
  entry: BlockId
  blocks: Block[]
  root_slots                    value -> shadow-stack slot, from plan_roots (§10)
  argv_callees                  direct callees with a tagged entry (#1464)

Block
  parameters: ValueId[]
  instructions: Instruction[]
  terminator: Terminator
```

Block parameters represent values merged from predecessor edges. The verifier rejects
missing, extra, or representation-incompatible branch arguments. There are no implicit
fallthrough edges.

A Clojure function with any number of methods is one tagged `Function`, matching its
single native `(self, argc, argv)` entry. Its entry block takes the callable `self` and
ends in `ArityDispatch`, which enters one block per method. Those blocks receive the
positional arguments, then the rest sequence, as tagged parameters. The verifier
applies the JVM arity rules:

- fixed arities are distinct;
- at most one method is variadic;
- no fixed arity has more parameters than the variadic method's positional ones.

A protocol-method or multimethod stub ends its entry in `ForwardDispatch`.

A private entry (`abi: Private { of }`, the ADR-0015 raw-fixnum entry) is an extra
function. Its entry parameters and result may be unboxed. It is reachable only by a
direct `Call` with exactly its parameters, never as a function value. No unboxed value
crosses a tagged entry, return, or throw. The same holds for the arguments of a call to
a tagged function, `CallValue`, `Apply`, `MakeClosure`, and `GlobalDefine`.

`verify_module` checks the pool order, unique names, `main`, each function, and every
`FunctionId`, `ConstId`, `GlobalId`, and capture count a function uses, and that each
entry of `argv_callees` is a tagged function.

### 6.2 Values and representation facts

Every produced value has one `ValueId` and a conservative representation fact:

```text
UnknownTagged
FixnumTagged
FixnumUnboxed
DoubleUnboxed
BooleanImmediate
NilImmediate
HeapReference
CallableTagged
State
```

Facts are optimization evidence, not new language types. `UnknownTagged` is the
fallback whenever control-flow merge, indirect call, mutable state, or an unsupported
operation prevents a stronger proof.

The public Clojure ABI continues to receive and return tagged `Value`s. An unboxed
fixnum is legal only inside a function and must be checked and retagged before an ABI
boundary or a merge that requires `UnknownTagged`.

`DoubleUnboxed` (#1488) is an IEEE-754 double in a register, also legal only inside a
function. Only `DoubleArith`, `DoubleCompare`, `DoubleBox`, and `Copy` read one, and
only an edge to a `DoubleUnboxed` parameter carries one: no tagged operand, return,
branch condition, call argument, or root slot may hold it (`verify_double`).

`State` is the runtime state that `SaveState(region)` captures when a try region is
entered (#497): today's `Handler` record holds the previous handler, the shadow-stack
depth, and the GC-disable flag. It is not a Clojure value: no tagged operand, edge
argument, or `Return` may carry it, and only the region's `RestoreState` reads it.
Dynamic bindings and `with-open` resources are not part of it. `with-open` expands
to a `finally` region, so its exceptional path runs the same `close` as the normal
path. `binding` calls a runtime thunk that restores the Var before the exception
leaves the call, so in the IR it is an ordinary throwing call.

### 6.3 Effects

Effects are orthogonal flags, not a single optimistic enum:

```text
ReadsState
WritesState
MayAllocate
MaySafepoint
MayThrow
MayPerformIO
```

An instruction with no flags is pure. Unknown or indirect calls receive every effect
that cannot be disproved. Runtime imports use one centralized effect table shared with
the final lowering.

The table is injected (D39 of #497): `clojure-ir` defines `RuntimeDescriptor`
(C parameter count and minimum effects) and the `RuntimeTable` trait, and
`verify_runtime_calls` rejects an unknown symbol, a wrong argument count, or a call
that declares fewer effects than the minimum. Codegen implements the trait as
`AbiRuntimeTable`, built once from `runtime/abi.tsv`. Its `gc` column gives the
allocation minimum: an `alloc` row requires `MayAllocate | MaySafepoint`, and a
`noalloc` row requires nothing. Its `effects` column (#502, D51) adds `MayThrow` for
`throw`, `MayPerformIO` for `io`, and `ReadsState | WritesState` for `state`; the
derivation does not tell a read from a write. Codegen verifies every lowered scalar
island against it, and a `clojure-codegen` test checks that every catalog row and
every lowered primitive call declares at least these minimums.

`make runtime-abi-gc` derives both columns from the runtime's call graph
(`scripts/runtime_inventory/call_effects.py`), and `make runtime-abi` fails when the
table disagrees with the graph. A function has an effect when it reaches one of its
seeds:

- `throw`: `cljn_throw`, a `throw_*` helper, or `longjmp`;
- `io`: a C library function outside the pure memory, string, number, and `malloc`
  functions;
- `state`: a writable global that programs observe, outside the collector, the stack
  guard, scratch buffers, interning and constant caches, and the handler chain;
- every effect: an indirect call, which can run any function value or hook.

The walk stops at the collector's entry points and at the raising functions, and it
ignores a fatal diagnostic, whose only I/O writes `stderr` before `exit`. Both columns
are lower bounds. The graph counts paths it cannot rule out, such as `conj` reaching
the hash of a user value, and it does not derive the mutation of a heap object that a
function receives, such as `conj!` on a transient; the catalog row declares that
effect.

Effect rules:

- `MayThrow` preserves observable exception and evaluation order.
- `MaySafepoint` constrains movement and triggers root-liveness requirements.
- `WritesState` prevents common-subexpression elimination and unsafe reordering.
- `MayPerformIO` is never removed or duplicated.
- Removing an unused result is legal only when the instruction has no observable
  effect.
- A runtime function whose allocation, throw, I/O, or state effect changes must update
  `runtime/abi.tsv` (`make runtime-abi-gc`) and the catalog rows that call it in the same
  change.

### 6.4 Instructions

The first model must represent:

- tagged and unboxed constants;
- numeric, boolean, comparison, and tag operations;
- checked fixnum arithmetic whose overflow and type slow paths the final lowering
  emits (D53 of #505): a checked `Unary` or `Binary` stays one instruction, and its
  declared effects cover the runtime call of its slow path;
- collection construction and access;
- direct, indirect, primitive, and runtime calls;
- global reads and initialization;
- closure construction and capture reads;
- guards with explicit success and slow-path behavior;
- root-frame operations introduced after liveness;
- source-related throw and runtime error operations; and
- structural operations required by records, protocols, and multimethod dispatch.

The model may grow only when the verifier, printer, final lowering, effects, and tests
are updated together.

Analyzer AST to IR map (#496). Every model row is implemented. A lowering marked
**Implemented** is done by the `clojure-ir-lower` crate (#499), which only the
integral pipeline (#508, §4.1) uses. Every construct lowers since #1441. A future construct without a lowering must
name its owner issue: `lower_program` returns an error naming that issue (D43), and
`lowering_owner` exposes the map. No construct is silently left in the AST.

| Analyzer construct | IR representation | Lowering |
| --- | --- | --- |
| `Program.functions`, `Function` | tagged `Function`, `FunctionId` by order | **Implemented** (#499, lambdas #501) |
| `FnMethod` (`params`, `rest`) | method block of `ArityDispatch`, then a header that method `recur` re-enters | **Implemented** (#499) |
| `is_lambda`, `MakeFn` captures, `Capture(i)` | `captures`, `MakeClosure`, `Capture { closure: self }` | **Implemented** (#501) |
| `FnRef` | `FunctionRef` | **Implemented** (#501) |
| `Dispatch::Protocol`, `Dispatch::Multi` | an entry that ends in `ForwardDispatch` | **Implemented** (#504) |
| `MethodOptimization.specialized_fixnum_abi` | private `Function` | **Partial** (#512): the backend's `add_private_entries` gives a fixed-arity method a private entry with tagged parameters; raw-fixnum parameters are **Planned** |
| `Program.main_body`, `main_local_count` | `Module.main` | **Implemented** (#499) |
| `Program.global_count`, `GlobalRef`, `DefGlobal` | `global_count`, `GlobalRead`, `GlobalDefine` | **Implemented** (#504) |
| `Int`, `Bool`, `Nil` | `Constant` | **Implemented** (#499) |
| `Float`, `Str`, `Keyword`, `Symbol` | `LoadConstant` of a pool entry | **Implemented** (#499) |
| `VecLit`, `SetLit`, `MapLit` of constants | `LoadConstant` of a pool collection | **Implemented** (#499) |
| the same with a non-constant item | the call sequence of `vector`, `hash-set`, or `hash-map` | **Implemented** (#1435) |
| `Local`, `Let`, `If`, `Do`, `Loop`, `Recur` | SSA values, blocks, and block parameters | **Implemented** (#499) |
| `Call` of `Callee::Fn` | `Call` of the generic entry; `CoreFast` for a compiled-core arity with an inline fast path | **Implemented** (#501, `CoreFast` #1455) |
| `Call` of `Callee::Prim`, `ProvenFixnumPrim` | `RuntimeCall`s of the catalog row (#500); `TypeTest` for the three inline type tests; `InlineCall` for a primitive with an inline fast path | **Implemented** (#1435, type tests #1441, `InlineCall` #1456) |
| `CallValue`, `Apply` | `CallValue`, `Apply` | **Implemented** (#501) |
| `Prim::Throw` | `Throw` terminator | **Implemented** (#499) |
| `Prim::Try` | `RuntimeCall cljn_try` over closures | **Implemented** (#503, D52) |
| `MakeRecord`, `RegisterMethod`, `RegisterMulti` | runtime calls | **Implemented** (#504) |

`LoadConstant` declares the effects of the backend's constant cache: the evaluation
that builds the constant reads state, allocates, and may reach a safepoint.

Calls (#501). The callee is evaluated first, then the arguments from left to right, as
in the direct path:

- **Direct calls:** a `Call` of `Callee::Fn` targets the generic tagged entry. This
  includes a function calling itself (D47).
- **Run-time checks:** arity and callability are checked at run time, so a call with a
  wrong argument count or a non-callable value still lowers.
- **Rest sequence:** the caller passes only tagged values. The callee's entry builds
  the rest sequence (D48).
- **Core fast paths (#1455, D65):** a direct call to a compiled-core arity that has
  the direct path's inline fast path becomes `CoreFast { op, callee, arguments }`
  instead. The arities are `bit-and`, `bit-or`, `bit-xor`, `bit-and-not`, `bit-not`,
  the three shifts, `pos?`, `neg?`, `==`, `zero?`, `even?`, `odd?`, `integer?`,
  `reduced?`, `some?`, `true?`, `false?`, `.charAt`, and `next` (#1476). The table
  is `CoreFastOp`, which the direct path shares. Another arity of the same function
  stays a `Call`.
  - Its slow path calls the generic entry of `callee`, so it declares every effect,
    like `Call`.
  - `some?`, `true?`, and `false?` never call. They are pure, with a boolean result.
  - `next` reads the tail of a cons cell inline when the tail is a cons cell, `nil`
    or `()`. A cons cell with any other tail calls `cljn_seq` on the tail, which is
    `(seq (rest c))`. Any other receiver calls `callee`.
  - The module verifier checks that `callee` is the tagged compiled-core function
    whose linkage name and arity are those of `op`.
- **Inline primitives (#1456, D66):** a call of `unchecked-inc`, `quot`, `mod`,
  `max`, `min`, `count`, two-argument `nth`, or `zero?` becomes
  `InlineCall { op, arguments }`, with the representation and effects of its
  catalog row. A `quot` or `mod` whose divisor is a positive power-of-two literal
  selects the shift or mask of the direct path (`quot.pow2(8)`). The slow path is
  the runtime call of `InlineOp::slow_symbol`, so the instruction stores no symbol;
  the verifier checks the argument count of `op` and the runtime table checks the
  symbol's signature.
- **Call effects:** `Call`, `CallValue`, and `Apply` declare every effect.
- **Closure effects:** `MakeClosure` allocates (`MayAllocate | MaySafepoint`).
- **Function references:** `FunctionRef` has the effects of the constant cache, like
  `LoadConstant`.
- **Captures:** `Capture` reads the `self` parameter of a lambda and is pure. A capture
  outside a lambda is an error.
- **Capture count:** a lambda declares the capture count that its `MakeFn` passes. A
  lambda that is never constructed declares one more than the highest index it reads.
  The verifier rejects a construction and a body that disagree.

Primitive calls (#1435, D50). Every argument is evaluated from left to right. The
operation then becomes `RuntimeCall`s of the symbols of its catalog row (§6.4.1), each
declaring the row's effects:

- **`Runtime` and `ByArity`:** one call of the row's symbol, chosen by argument count
  for `ByArity`.
- **`Inline`:** the slow-path symbol, with no fast path, except checked fixnum
  arithmetic (#1452, D62): `+`, `-`, `*`, `inc`, `dec`, `<`, `<=`, `>`, `>=`, and `=`
  become a checked `Unary` or `Binary` instead, with the row's effects. The backend
  emits its fixnum fast path inline, and its slow path calls the row's symbol, so
  the root plan stores values live across it on the slow path only (§7.2).
  `unchecked-inc`, `quot`, `mod`, `max`, `min`, `count`, two-argument `nth`, and
  `zero?` become an `InlineCall` the same way (#1456, see Calls). `get` and
  three-argument `nth` stay runtime calls, as on the direct path. The final lowering
  of a two-argument `cljn_get_keyword`, which `(:k x)` and `(get x :k)` with a
  literal keyword become, reads a declared field of a record or an entry of an array
  map inline on both paths (#1168). Each site keeps the index of the entry it last
  read in a writable word of its own, and the read checks that the receiver's key at
  that index is the keyword, so a receiver of another layout at the same site only
  rescans the keys. An array map without the key gives nil inline. Any other
  receiver, a record of more than 32 fields, and a key that is no declared field of
  a record call `cljn_get_keyword`.
  - Variadic `+`, `-`, and `*` fold from the left, as the direct path's slow path does,
    one checked `Binary` per step.
  - `(- x)` subtracts `x` from zero.
  - `get` and `nth` choose their symbol by arity, and `get` also by whether the key is
    a keyword literal.
- **`Sequence`:** the direct path's call order.
  - Printing evaluates every argument before the first byte.
  - A vector of one to `VECTOR_OF_MAX` (32) items is one `VectorOf { items }`
    (#1458), whose final lowering spills the items into consecutive shadow-stack
    slots and calls `cljn_vec_of`, as the direct path does. The verifier rejects an
    empty or wider `VectorOf`. A longer vector builds through one transient, which
    also matches the direct path.
  - Hash sets and maps pass untagged counts, indexes, and the uniqueness flags of
    `runtime/40_hash_collections.c` as `FixnumUnboxed` constants.
- **Computed collection literals:** a vector, set, or map literal with a computed item
  builds like `vector`, `hash-set`, or `hash-map`, except that a repeated key throws.
- **Type tests (#1441):** the three inline type tests without a runtime symbol
  (`map?`, the persistent-vector test, and the host-object test) become
  `TypeTest { kind, value }`, with kind `Map`, `PersistentVector`, or `HostObject`.
  It is pure and its result is `BooleanImmediate`; the verifier rejects any other
  result and an operand that is not a tagged value. Every immediate answers `false`.
  The backend owns the type bytes, the same as the direct path's (`cljn_mapp`
  accepts array, hash, and sorted maps and records).
- **Fast paths:** they belong to later optimizing passes and the backend.

`try` (#503, D52). The analyzer turns `(try body (catch …) (finally …))` into
`Prim::Try` over three thunks: a body closure, a one-argument handler that selects by
class and rethrows when no class matches, and a cleanup closure. A missing handler or
cleanup is nil. The lowering keeps the direct path's call: each thunk is a
`MakeClosure` of its own IR function, or a nil constant, and the operation is
`RuntimeCall cljn_try(body, catch, finally)` with every effect. The caller sees
neither the handler nor the unwind edge, so the lowering emits no region (§6.5).
Optimizations inside the body run on the thunk's function.

The runtime (`runtime/100_exceptions.c`) owns the frame base and the thrown value in
every transition:

| Transition | Frame base | Thrown value |
| --- | --- | --- |
| entry | a `Handler` saves the shadow-stack depth, the no-GC nesting, and the previous handler | — |
| body returns | the handler is popped; `finally` runs with the result pushed on the shadow stack | — |
| body throws | the `longjmp` restores the saved depth and nesting, pops the handler, and re-arms the stack guard | `exception_value`, a permanent root |
| catch runs | when a `finally` exists, under a second handler saved the same way | passed to the handler |
| catch throws, or no class matches | the second handler restores the depth | pushed on the shadow stack while `finally` runs, then rethrown |
| no catch | — | pushed on the shadow stack while `finally` runs, then rethrown |
| `finally` throws | the exception propagates to the enclosing handler | the new exception replaces it |

On the caller's side, the call is a safepoint, so the root plan roots its three
closure operands, along with every heap value live after it. An exception that leaves
`cljn_try` unwinds the caller's frame too, through an enclosing handler that restores
its own saved depth.

Globals, records, and dispatch (#504):

- **Globals:** `main` initializes the globals in source order. A `DefGlobal` evaluates
  its value, then `GlobalDefine` writes state and the form yields nil. The global's
  slot is a permanent root. Every `GlobalRef` is a `GlobalRead` that reads state, so
  no pass may treat it as a constant: a later `def` can run between two reads.
- **Records:** `MakeRecord` evaluates its fields in declaration order, as the direct
  path does ([ADR-0036](adr/0036-record-fixed-field-layout.md)). The vector of the field
  keywords is a `LoadConstant`, built once per site, and the record type's keyword
  constant follows. `cljn_record_alloc(type, keys)` allocates the record, and one
  `cljn_record_set_field(record, i, value)` per field, with `i` a `FixnumUnboxed`
  constant, fills it. Each store writes state, so it keeps its order, and it is not a
  safepoint: it neither allocates nor throws.
- **deftype fields:** field `i` of a deftype instance is slot `i` of its host object
  ([ADR-0037](adr/0037-deftype-field-slots.md)). `cljn_host_object_slot` reads state
  and `cljn_host_object_set` reads and writes it; neither is a safepoint, so no value
  is rooted across them, and no pass moves a read across a write (#1387).
- **Registrations:** `RegisterMethod` calls `cljn_register_method(method, key,
  implementation)`, and `RegisterMulti` calls `cljn_multi_register(method, dispatch)`.
  Each passes the identifier as a `FixnumUnboxed` constant and yields nil. Both calls
  declare every effect, so they keep their order relative to the calls whose dispatch
  they change.
- **Stubs:** a protocol-method or multimethod stub is a function whose only block
  takes `self` and ends in `ForwardDispatch`. It forwards the received arguments to
  the protocol lookup, with the missing-implementation message, or to the multimethod
  dispatcher with its `:default` fallback.

#### 6.4.1 Primitive catalog

`clojure-ir-lower` owns the primitive taxonomy (D44 of #500). `descriptor(prim)`
returns a `PrimDescriptor` for each concrete operation: a top-level `Prim` variant
or one operation of a parameterized family (`StringOp`, `QueryOp`, `RefOp`,
`BuilderOp`, `HostObjectOp`, `RegexOp`, `PrintOp`). `PRIMITIVES` lists the 242
operations. The catalog is a match with no wildcard arm, so a new operation without
a row does not compile. A test also parses the analyzer sources and fails on an
operation that `PRIMITIVES` omits.

A descriptor is declarative (D45) and names no Cranelift item:

| Field | Contents |
| --- | --- |
| `arity` | accepted argument counts: exact, either of two, at least *n*, even, odd and at least 3, or any |
| `result` | `Value`, `Fixnum`, `Immediate` (boolean or nil), or `NoReturn` |
| `effects` | the minimum `Effects` of §6.3 that a lowering must declare |
| `errors` | `None`, `Catchable` (a Clojure exception that `try` can catch), or `Fatal` (process exit) |
| `path` | how the direct backend lowers the operation today |

The path matrix:

| Path | Operations | Meaning |
| --- | ---: | --- |
| `Runtime(symbol)` | 201 | one call of a runtime symbol |
| `ByArity` | 3 | a runtime symbol chosen by argument count |
| `Inline { fast, slow }` | 24 | an inline fast path (fixnum arithmetic with an overflow edge, comparison, division, equality, bounds-checked `nth`, keyword lookup, count, type test) that keeps every `slow` runtime symbol for its guard failures |
| `Sequence` | 12 | an ordered sequence of runtime calls |
| `Control` | 2 | `Throw`, which becomes the `Throw` terminator (§6.5), and `Try`, which becomes the call `cljn_try` (§6.4) |

Only `ProcessControl` is `Fatal`. Operations that may run Clojure code declare every
effect: forcing a lazy sequence (`first`, `rest`, `seq`), protocol and multimethod
dispatch, and the thunks of `try`, `with-out-str`, and `binding`.

The direct path does not read the catalog (D6). Codegen tests keep the two in step:
every symbol of a row exists in `runtime/abi.tsv`, the row's effects include the
symbol's minimum effects, the C parameter count of a `Runtime` or `ByArity` symbol
matches, the result fact equals the direct path's fixnum and immediate
classifications, and compiling each operation at each sample arity imports a symbol
of its row. Another codegen test checks every runtime call that the IR lowering of each
operation emits against the same table.

### 6.5 Terminators

Every block ends with exactly one:

```text
Branch(target, arguments)
CondBranch(condition, then_target, then_arguments, else_target, else_arguments)
Return(value)
Throw(value)
Unreachable
ArityDispatch(methods)          generic entry only; no match raises the arity error
ForwardDispatch(target)         protocol or multimethod stub entry only
Invoke(call, normal, unwind)    a throwing call inside a try region
```

Exceptions use explicit CFG edges (D38 of #497). A try body is a region:
`Region { parent, landing, state }`, where `parent` is the enclosing region and
`state` is the result of `SaveState(region)` executed before the body. Each block
names its innermost region, or none.

- Inside a region, no instruction may declare `MayThrow` and `Throw` is rejected:
  every operation that can throw is an `Invoke`, whose `normal` edge receives the
  call result first and whose `unwind` edge receives the thrown value first.
- An `Invoke` lives in a region, has a result, declares `MayThrow`, and unwinds to its
  region's landing block.
- A landing block belongs to the parent region, takes the thrown value as an
  `UnknownTagged` first parameter, and starts with `RestoreState(region, state)`.
  A `finally` rethrow inside a nested region therefore unwinds to the outer landing.
- An edge may stay in its region, exit to an enclosing region, or enter a direct
  child region; it may not enter a region at any other block.
- An `Invoke` is a safepoint when its effects say so: the values live out of the
  block and its operands need root slots.

When unreachable-block removal deletes a landing, region pruning deletes that region
and its `SaveState`/`RestoreState`, moves its blocks to the nearest kept ancestor, and
renumbers the remaining regions. Lowering `Prim::Try` to regions is **Planned** in
#503, which keeps `cljn_try` until #1384 lowers `Invoke` to Cranelift.

## 7. Lowering contracts

### 7.1 Analyzer AST to IR

Lowering preserves:

- left-to-right evaluation;
- source spans on effectful and potentially throwing operations;
- lexical captures and current function ABI;
- direct versus indirect calls;
- exact type, overflow, bounds, and arity slow paths;
- `if`, `loop`, and `recur` control flow;
- global initialization order; and
- the current persistent/transient collection boundary.

The lowering itself performs canonicalization but no profitability transform.
`(not x)` of one argument lowers to the `Unary` `not`, whose result is the boolean
the runtime's `cljn_not` returns, so that a branch can fuse it (#1463, §7.2).

### 7.2 IR to Cranelift

Final lowering receives verified IR and:

- maps block parameters to Cranelift block parameters;
- maps internal unboxed values to machine integers;
- emits current tagged ABI values at external boundaries;
- emits the same runtime slow paths as direct codegen;
- lowers planned root slots to the existing shadow-stack frame ABI;
- preserves source-related diagnostics where Cranelift supports them; and
- emits portable Cranelift operations rather than target-specific assembly text.

`compile_ir_module` (#505) implements this lowering for the following subset:
- blocks, block parameters, constants, and copies, with unboxed payloads retagged at
  a tagged use;
- checked fixnum `inc`, `dec`, `+`, `-`, `*`, comparisons, `=`, and `not`, each with
  the direct path's fast path and the catalog's runtime slow path (`cljn_add`, …);
- `TypeTest` (#1441), through the direct path's pointer guard and type-byte test;
- calls and closures (#1444), in the direct path's sequence of runtime calls:
  - `Call` calls the callee's generic entry directly, with `nil` as `self`;
  - `CoreFast` (#1455) emits the direct path's fast path through the same `FnGen`
    helpers (`core_fast_values`, `char_at_values`, and the constant tests), with the
    generic call of its callee as the slow path;
  - `VectorOf` (#1458) pushes its items on the shadow stack, which roots them
    while `cljn_vec_of` allocates, and pops them after the call;
  - `InlineCall` (#1456) emits the direct path's fast path through the shared
    helpers (`division_values`, `extremum_values`, `count_values`, `nth_values`,
    `zero_values`, and `gen_fix_unop`), with the runtime call of its slow symbol as
    the slow path;
  - `CallValue` and `Apply` call the entry at `Fn.code` of a callee that is a
    function object, and pass any other callee through `cljn_as_fn` first (#1180);
    `Apply` spreads its sequence with `cljn_spread_args`;
  - `FunctionRef` is the direct path's cached function constant;
  - `MakeClosure` is `cljn_make_fn` followed by `cljn_fn_set_free` for each
    capture, and `Capture` is `cljn_fn_free`;
- runtime calls, heap constants, and globals (#1445):
  - `RuntimeCall` calls the import of its symbol, declared from `runtime/abi.tsv`,
    with an unboxed fixnum argument as the machine word the parameter expects; the
    value of a `void` function is nil, as on the direct path;
  - `LoadConstant` rebuilds the pool entry as its analyzer literal and emits the
    direct path's literal code, so it keeps that path's constant cache and
    construction;
  - `GlobalRead` and `GlobalDefine` are `cljn_global_get` and `cljn_global_set` on
    the global's raw index;
- `Branch`, `CondBranch` on Clojure truth, `Return`, `Throw` through `cljn_throw`,
  and `Unreachable` as a trap;
- a checked fixnum comparison that only the `CondBranch` of its block uses, also
  through a `not` used only there, is fused into it (#1463): the fast path is one
  `icmp` and a branch to the targets, swapped under `not`, and the slow path calls
  the comparison's runtime function and branches on the truth of its result, so no
  boolean is materialized;
- the generic entry with its stack check and the arity dispatch, which loads the
  arguments from `argv` and raises the arity error otherwise; a variadic method
  accepts at least its fixed count and receives the others as the list
  `cljn_collect_rest` builds (#1446);
- no stack check in a leaf entry, whose calls all reach runtime functions that
  cannot call generated code back (#1117), nor, once every function of the module
  is emitted and before any is defined, in a bounded one (#1167). Every call of a
  strictly bounded function is direct and reaches a quiet runtime function or a
  strictly bounded function; a private entry, which no indirect call reaches, is
  bounded when its direct calls of generated functions reach bounded ones, whatever
  else it calls. The chain of generated calls below a bounded function is at most 8
  deep. A runtime function is quiet when #1117 names it or when its `effects`
  column in `runtime/abi.tsv` lacks `io`, which the runtime's call graph gives to
  every function that reaches an indirect call or generated code. A function in a
  cycle of direct calls keeps the check, and so does a generic entry that calls a
  value, a protocol, `apply`, a runtime function that may run generated code, such
  as `cljn_nth` on a `deftype`, or a function that is not strictly bounded, so
  every unbounded recursion passes a checked generic entry and still throws a
  catchable `StackOverflowError`;
- protocol and multimethod dispatch stubs (#1446), through the direct path's
  protocol lookup and missing-implementation error, and `cljn_multi_call`;
- private entries (#1446), local, with one word per parameter and a word result,
  each in its IR representation; a direct call passes each argument in its
  parameter's representation, without `argv`. Before the subset check, the
  backend runs `add_private_entries` (#512). A tagged function qualifies when it is
  not `main` or a record factory, has no captures or `try` regions, and its entry
  dispatches to one fixed-arity method without reading `self`. It also needs a direct
  `Call` of that arity. It then gets a copy named `<name>.private` behind a private
  entry with the method's tagged parameters. Every direct call of that arity calls the
  copy, recursive calls included, without `argc`, `argv`, or the arity check. The tagged
  function keeps its generic entry for function values, closures, compiled-core slow
  paths, and calls of another argument count. A caller lists such a callee in
  `private_callees`. An argument that dies at the call then gets no root slot, since
  the private entry roots each parameter it still needs before its first safepoint. So
  a lazy sequence passed to a private `reduce` helper is not held for the whole call.
- inlining of small leaf calls (#515), which runs before `add_private_entries`: a
  direct `Call` of a small leaf gets a copy of the leaf's method body in its place,
  with fresh values and blocks. The calling block branches to the copy of the method
  block with the call's arguments, each `return` of the copy branches to a new
  continuation block whose parameter is the call's result, and the copied
  instructions keep their effects and spans. A leaf is a function that could get a
  private entry and whose method body has at most `LEAF_BUDGET` (32) instructions,
  none of them `Call`, `CallValue`, `Apply`, `Capture`, `GlobalDefine`, or an
  instruction of root planning or `try`; so it is in no recursion. A site is skipped
  in a `try` region, for another argument count or an argument representation the
  method block does not accept, or once the caller has gained `CALLER_BUDGET` (256)
  instructions; sites are taken in block order. A leaf with a loop is copied only at a
  site that runs on every iteration of the innermost caller loop holding it (the site
  dominates that loop's back edges) or outside loops: on a path that only some
  iterations take, the copied loop's register pressure costs every iteration while the
  removed call was rare. A leaf loads no non-empty collection literal, since the backend
  caches one per emission site and a copy would build a second object. A caller whose copies would give a division a
  proven double operand it lacked keeps all its calls: the IEEE 754 choice of `/`
  follows the JVM's static types (#1473), which do not cross a call.
  `OptimizationStats::inlined_calls`
  counts the replaced calls. A direct call already binds its `defn`, whose
  redefinition is unsupported (#42), so the copy observes the same function;

Before any emission, every runtime call must name a function of `runtime/abi.tsv`
with its argument count and at least its effects (`verify_runtime_calls`). Every
function is exported under its name with the generic `(self, argc, argv)`
signature, and `main` as `__cljn_ir_main` with none. `compile_ir_program` also
defines the process entry `main(argc, argv)`, which stores the arguments with
`cljn_set_args`, runs `__cljn_ir_main`, and returns 0, as the direct path's `main`
does. A whole `.clj` program compiled this way, without the AST emitter, matches
the direct path's stdout, stderr, and status in the backend's tests (#1446), and
`build --ir-pipeline integral` selects it (#508, §4.1). A call pushes its callee and
arguments on the shadow stack, so `argv` points into roots for the whole call, and
pops them after it returns.

Roots (#507). The backend runs `plan_roots` on each function, and the strict verifier
(`require_root_plan`) must prove the plan. A function with planned slots:
- enters one frame of them in its entry block, after the stack check and before the
  arity dispatch, through the direct path's `enter_frame`, which initializes the
  cached `gc_sp` there and clears every slot to nil;
- emits each `RootStore` where the plan places it (§10), and each
  `SlowPathRootStore` at the start of the slow path of the checked operation or
  `CoreFast` or `InlineCall` after it, before the call (#510, #1455, #1456);
- leaves the frame at every return; a `throw` leaves it to the runtime's unwinding.

A function without planned slots opens no frame. It stores its cached `gc_sp` in the
global at every return: a call flushes `gc_sp` with its pushes and pops them only in
the cached copy, so without that store the global kept the pushes of the last call
and a loop of such calls overflowed the shadow stack.

An argument loaded from `argv` gets no slot, because the caller roots `argv` for the
whole call (D61 of #510). Before planning, the backend records in each function's
`argv_callees` the callees of its direct calls with a tagged entry (#1464). An
argument of such a call, the callee and arguments of `CallValue` and the fixed
arguments of `Apply`, and the items of `VectorOf` are on the shadow stack while the
call runs, so they are not live across it and need no slot there. Neither does the
sequence of `Apply` that dies there (#1469): `cljn_spread_args` roots what it forces
and pushes the items as the arguments, as on the direct path, and a slot would keep
the whole realized sequence alive while the callee runs. The frame size is
`Function::root_frame_len`, one more than the highest slot (#1465).

`plan_roots` also sets `Function::releases_argv` when no heap-capable argument that
the caller roots is live at a safepoint, operands of the safepoint included, and
some safepoint is more than the slow path of checked arithmetic or of a double box,
which allocate a bounded box and run no user code. The generic entry of such a
function then stores nil in the `argv` words of the selected method after the arity
dispatch, as the direct path does (#1510, a generic entry consumes its `argv`);
otherwise `argv` stays the root of those arguments. In that case `plan_roots` ends
with an `ArgvClear` of each word whose arguments, and every block parameter or copy
that may hold them, are dead at one of two points (#1514):
- at the end of a block with an edge into a loop from outside it. An argument of
  that edge counts as live only when its parameter is also rooted by `argv`; any
  other parameter, such as one that `recur` also sets, has a root slot of its own;
- right before a call whose result the block returns, through copies or through
  empty join blocks that return their parameter, as the join of a `cond` in tail
  position does. The call must invoke a Clojure function (`Call`, `CallValue` or
  `Apply`) other than the function itself (`Function::own_id`). A runtime operation
  in tail position, such as `cons`, gets no clear, nor does a tail call of the
  function itself, whose frames the native stack keeps alive anyway.

These are the points after which the call may run unboundedly, as the direct path's
clears at a tail call and at a `loop` entry (#1511). A call that is neither in tail
position nor in a loop gets no clear, nor does a tail call of the function itself,
so a recursive function such as `fib` or `tak` keeps its instructions. A
forward dataflow clears each word at most once on a path, and only below the fixed
arity of every method that reaches the clear. The strict verifier proves that no
safepoint sees a live argument whose word some path has cleared.

Every other construct is a diagnostic naming its owner, emitted before any code. They
are **Planned** as follows:
- exception regions and `Invoke` in #1384;
- guards in #513;
- unboxed results of checked operations in #516.

The first equivalence milestone must support every construct accepted by the current
direct codegen path. An unsupported IR operation is a build error in opt-in mode and
must never silently fall back after partially applying transformations.

## 8. Verifier

The verifier runs:

1. after AST-to-IR lowering;
2. after every pass in tests and diagnostic builds; and
3. once after the complete pass pipeline in release builds.

It rejects:

- use before definition;
- duplicate value definitions;
- invalid block or global references;
- predecessor/parameter arity mismatch;
- incompatible representation facts at merges;
- blocks without terminators;
- instructions after a terminator;
- invalid dominance;
- unboxed values crossing tagged ABI boundaries;
- illegal movement across effect barriers;
- unknown runtime-call effects;
- heap-capable values live across a safepoint without an assigned root; and
- root slots read before initialization.

Verifier failure is a compiler diagnostic, never undefined behavior or a panic in a
user build.

## 9. Safe optimization profile

Pass order is deterministic and versioned. The initial `safe` profile is:

1. unreachable-block and empty-block elimination;
2. sparse conditional constant propagation;
3. checked constant folding;
4. local copy propagation;
5. common-subexpression elimination for pure operations;
6. dead-code elimination for effect-free operations;
7. branch simplification;
8. dominance-based redundant tag/guard elimination;
9. conservative loop-invariant code motion; and
10. liveness-based root planning.

### 9.1 Checked constant folding

Folding must use Clojure-native fixnum limits and current error behavior. It must not
turn a runtime overflow, invalid type, divide-by-zero, bounds error, or exception into a
different value or compile-time failure.

### 9.2 Common-subexpression elimination

CSE is limited to instructions proven pure and non-throwing. It must not merge:

- allocation sites whose identity can be observed;
- collection operations that may allocate;
- global or dynamic-var reads;
- I/O;
- indirect calls; or
- operations with different source-related failure behavior.

### 9.3 Guard elimination

A guard may be removed only when a dominating fact proves the same condition on every
incoming path and no intervening state change invalidates it. Unknown calls invalidate
facts conservatively.

**Implemented (#1163), integral pipeline:** `clojure_ir::analyze` is a sparse
conditional propagation (*Engineering a Compiler*, 2nd ed., §9.3 and §10.7.1) of value
facts over the SSA of a function. A fact is a set of value classes (`nil`, `false`,
`true`, fixnum, double, character, persistent vector, map or record, host object,
other) and a fixnum interval; its desired representation is `FixnumRaw`, `DoubleRaw`,
`CondFlag` or `TaggedValue`.

- A block is evaluated only from an executable edge, and a conditional branch whose
  condition has a known truth makes one edge executable.
- Edges refine facts: a numeric comparison makes both operands numbers and bounds a
  fixnum operand by a fixnum on the other side; a type test gives the tested value its
  classes or removes them; any condition is truthy or falsy. The refinement reaches the
  parameters the edge binds and, through a per-block overlay, the blocks that the edge
  alone enters.
- Copies, checked arithmetic and comparisons, `not` and type tests compute their facts
  from their operands. Checked arithmetic on fixnums is a fixnum only when the interval
  of its result stays in the fixnum range: past it, the slow path returns a boxed long.
  Every other instruction's fact comes from its declared representation.
- A block parameter widens its interval to the fixnum range after three changes, so
  the analysis terminates.

`clojure_ir::propagate_facts` then turns each branch with one executable edge into a
jump and removes the blocks no edge reaches, removes each `IsFixnum` guard on a proven
fixnum, and gives `FixnumTagged` to each copy, checked operation and block parameter
proven a fixnum. A parameter is narrowed only when every edge into its block passes
arguments that are all `FixnumTagged`. The backend then drops the tag guards of the
checked operations that use a narrowed value and plans no root slot for it, and a
checked operation with one narrowed operand tests only the other operand's tag.
Checked `inc`, `dec`, `+` and `-` whose result is narrowed with operands that are
fixnums cannot overflow, since an overflow would produce a boxed long: the
propagation clears their effects, and the backend emits them as a plain add or
subtract, without overflow check or slow path (#1164). Other checked arithmetic keeps
its overflow check. `clojure_ir::verify_facts` recomputes the facts and rejects a
`FixnumTagged` copy, checked operation or parameter that no fact justifies, and
checked additive arithmetic without effects whose result or operands are not
fixnum-represented.

#### 9.3.1 Unboxed doubles

**Implemented (#1488), integral pipeline:** `clojure_ir::unbox_doubles` runs before the
SCCP propagation. A value is a *proven double* when every value it can hold is one:

- a double constant of the module pool;
- the result of `+`, `-`, `*`, `/` (`cljn_div`), `inc`, or `dec` with a proven double
  operand, since the runtime converts both operands with `num_to_double` when one is a
  double;
- the result of `(double x)` (`cljn_double`), the coercion of a `^double` hint (#1530);
- a copy of a proven double;
- a parameter of a block that only branch edges enter, all with proven doubles.

The set is a greatest fixed point, so a loop parameter fed by its own update stays a
double; the entry block and blocks entered by other edges keep tagged parameters. A
function with exception regions is left unchanged.

The pass gives each proven double `DoubleUnboxed` and rewrites the operations:

- arithmetic with a proven double result becomes `DoubleArith` (`fadd`, `fsub`,
  `fmul`, `fdiv`; `inc` and `dec` add or subtract `1.0`);
- an ordering comparison with a proven double operand becomes `DoubleCompare`, false
  on NaN;
- each other operand is converted by a `DoubleUnbox` right before the operation. It
  converts a fixnum inline and reads a boxed double inline. On the cold path,
  `cljn_number_double_bits` converts any other number and throws for a non-number as
  the operator does.
- a double constant gets a `Constant::Double` for its double uses. Its load, which
  boxes a new double each time it runs, stays only when it also has an escaping use.
- a `(double x)` gets a `DoubleUnbox` for `double` right after it for its double uses,
  whose cold path throws as `cljn_double` does (#1530). The call stays only when its
  result also has an escaping use, since it returns a double argument itself, and the
  conversion then reads that result; the argument of a kept call escapes. A
  `^double` parameter is therefore converted once at the method entry, and the
  arithmetic on it runs unboxed.

A use *escapes* unless it is an operand of a rewritten operation or an argument of an
edge to a `DoubleUnboxed` parameter. A value with escaping uses gets one `DoubleBox`.
The box goes in the only block of those uses when that block lies in no loop that
excludes the definition, and right after the definition otherwise. So no path boxes a
value more often than its definition runs. `=` keeps its category rule and is not
rewritten.

`DoubleArith` and `DoubleCompare` are pure. A proven double is statically a double as
the JVM's compiler infers a primitive `double`, so a `DoubleArith` division follows
IEEE 754 for a zero divisor, as `divide(double, double)` does (#1473). A function with
exception regions keeps its tagged values; its divisions with a proven double operand
call `cljn_div_double`, also IEEE 754, while `cljn_div` of two values of unknown type
throws "Divide by zero" as `divide(Object, Object)`. `DoubleUnbox` and `DoubleBox` are
safepoints only on their slow paths, so their roots are slow-path stores (§10).

#### 9.3.2 Scalar replacement of fresh tuples and records

**Implemented (#1176), integral pipeline:** `clojure_ir::replace_scalars` runs first.
Two instructions build a fresh, immutable object of known contents:

- `VectorOf`, a vector of its items;
- a direct call of a *record factory*, a record whose field `i` is argument `i`.

`clojure_ir::record_factories` names the factories of a module. A factory is a
function whose single fixed-arity method only allocates the record with
`cljn_record_alloc`, fills each field in order from the parameter of the same
position, and returns it. This is the `->R` that `defrecord` defines and that
`(R. …)` calls.

A use *reads* the object when the object is only its first operand and the use is
one of these:

- `nth` (inline, `cljn_nth`, or the vector called as a function) at a constant
  index within the vector;
- `cljn_nth_or` at a constant index, which yields the default past the end;
- `count`;
- `cljn_get_keyword` of a record with the keyword of one of its fields.

Every other use *escapes*: an argument of any other call, an item of a collection,
a closure capture, a `def`, a returned or thrown value, or an edge argument.

Since the object is immutable, every read becomes its value, whether the object
escapes or not. An object without escaping uses is not built. An object whose
escaping uses all lie in one later block is built there instead, before the first
of them. That block must lie outside any loop that excludes the definition. An
`nth` outside the vector escapes, so its exception is kept. A function with
exception regions is left unchanged.

**Planned:** a record built by a call that inlining (#515) exposes, such as the
`step` of the `record` benchmark, which returns it.

#### 9.3.3 Counted-loop versioning

**Implemented (#1164), integral pipeline:** `clojure_ir::version_counted_loops` runs
before the SCCP propagation. A *counted loop* is an innermost natural loop
(*Engineering a Compiler*, 2nd ed., §8.6.2 and §9.5.1) with one entry, a branch from
its preheader. Its header ends in a branch on `<`, `<=`, `>` or `>=` between a
header parameter, the counter, and a bound defined outside the loop. Every back edge
sets the counter to `(inc i)`, `(dec i)`, `(+ i k)`, `(+ k i)` or `(- i k)` for a
fixnum constant `k`: a basic induction variable of §10.7.2.

The loop is versioned when its bound or the counter's start may be a fixnum but the
facts do not prove it. These *tested* values are those of a parameter, for example.
The preheader then tests each one with the `Fixnum` type test, a tag-bit test. When
every test holds, a copy of the loop runs. In the copy, the tested values that the loop
uses are header parameters that every back edge passes on, so their fixnum fact holds
in every iteration. Otherwise, the original loop runs unchanged. The edge refinement
of the loop test then bounds the counter of the copy by a fixnum bound, which proves
its step exact (§9.3).

Versioning applies only when the outcome pays off and the transformation is simple:

- A loop with a tested value that is never a fixnum, such as a `nil` bound, is not
  versioned.
- A copy whose counter the facts still do not prove a fixnum is undone. An example is
  a step of 3 below a parameter bound, which may pass `FIXNUM_MAX`.
- A loop whose values are used after it outside the blocks that a dedicated exit
  dominates is not versioned. A dedicated exit is a block with a single predecessor
  edge from the loop. Each dedicated exit gets one parameter per such value, passed
  from both copies.
- A function with `try` regions is left unchanged.

In `(loop [i 0 acc 0] (if (< i n) (recur (inc i) (+ acc i)) acc))`, the accumulator
stays checked, but its guard tests only its own tag. The loop runs 18 machine
instructions per iteration at `--opt-level none` and 11 at `speed`, 12 before the
fused fixnum test of §9.3.4. At `45addaf2` it ran 34 at both levels. The direct
pipeline runs it in 44 and 39.

**Implemented (#1528), integral pipeline:** `clojure_ir::reduce_derived_indices` runs
after the counted-loop versioning. In an innermost loop, a product `(* k i)` or
`(* i k)` of a fixnum constant `k`, other than 0 and 1, and a counter `i` that every
back edge steps by the same fixnum constant `s` is a derived index (*Engineering a
Compiler*, 2nd ed., §10.7.2). The header gets a parameter `j` that the preheader starts
at `k` times the counter's start, and that every back edge steps by the constant `k·s`.
Every product of `i` by `k` in the loop becomes a copy of `j`, so the loop no longer
multiplies.

The SCCP widens the interval of every loop parameter, so on its own it cannot prove the
step of `j` exact. It therefore keeps `j = k·i` as a *derived induction*
(`sccp_induction`). The relation is recognized on the edges of any block, so a
reduction written in the source is recognized too:

- a base edge passes `(* k a)` for `j` where it passes `a` for `i`, or the constants
  `k·c` and `c`;
- a step edge passes `(+ i s)` and `(+ j k·s)`;
- an edge that passes the pair itself keeps the relation.

Checked arithmetic is exact or throws, so the relation holds between the values
themselves. Where an edge refinement narrows a fixnum `i`, as the loop test does in the
body, the overlay narrows `j` to `k` times the interval of `i`.

A reduction is kept only when the facts then prove `j` and every replaced product
fixnums. Otherwise it is undone, as below a parameter bound, where `k·i` may leave the
fixnum range. A start that is not a constant is multiplied once in the preheader, and
only when its product is proven in the range. A function with `try` regions is left
unchanged.

In `(loop [i 0 s 0] (if (< i 50000) (recur (inc i) (+ s (* 2 i))) s))`, the loop runs
13 machine instructions per iteration at `--opt-level none` instead of 23, the same as
without the product. `(nth v (+ 1 (* 2 i)))` below the same bound goes from 85.4 to
78.4.

**Planned:** a scale that is an invariant but not a constant, and a product below a
parameter bound, which would need the preheader to test the bound's range.

#### 9.3.4 Region versioning on a fixnum test

**Implemented (#513), integral pipeline:** `clojure_ir::version_fixnum_regions` runs
before the counted-loop versioning. A checked operation tests the tag of each operand
that may be a fixnum. Its slow path rejoins the code after it, so the next checked use
of the same value tests the tag again. In `fib`, `(< n 2)`, `(- n 1)` and `(- n 2)` test
`n` three times. An SSA value never changes, so a call or a state change between two
uses does not invalidate its tag. The redundancy is the dominator-based kind of
*Engineering a Compiler*, 2nd ed., §10.5.2, but only a path that no slow path joins
keeps the fact. The pass therefore duplicates the region the first use dominates.

A checked use of `v` is versioned when all of these hold:

- `v` may be a fixnum and is not proven one;
- the use dominates at least one other checked use of `v`, counting only uses whose
  other operands are proven fixnums, such as `(- v 1)`. A use like `(< v w)` would still
  test `w`, which does not pay for the test;
- no edge leaves the region for a block that dominates the use: the test would run on
  every iteration of a loop the region lies in, and §9.3.3 owns counted loops;
- the use, the rest of its block and the blocks that block dominates hold at most 64
  instructions, end in branches, returns or throws, and none is already versioned.

The pass splits the block before the use and ends the head in a `Fixnum` type test of
`v`. When the test holds, the region runs with `v' = v` first and `v'` in place of `v`.
The SCCP proves `v'` a fixnum, so the region's checked operations on it lose their tag
guards and may become exact. Otherwise, a copy of the region runs with `v'' = v`, which
the SCCP proves not a fixnum, so running the pass again changes nothing. A value
defined in the region is used only in the blocks it contains, by dominance, so no other
block changes. A function grows by at most one copy of each block, and a function with
`try` regions is left unchanged.

The backend fuses a `Fixnum` type test used only by its block's branch into that branch
(§9.3.3 uses it too): one tag-bit test and a conditional jump, without a boolean. For
`(fib 25)`, the machine instructions go from 18.86 M to 16.67 M at `--opt-level none`
and from 17.03 M to 15.46 M at `speed`, against `45addaf2`.

#### 9.3.5 Short-circuit threading and loops versioned on unboxed invariants

**Implemented (#1529), integral pipeline:** `clojure_ir::thread_jumps` runs after the
scalar replacement, and `clojure_ir::version_invariant_reads` right after the
double unboxing of §9.3.1. §9.4 extends that versioning to `count`.

`or` and `and` lower to a join whose parameter receives either test's value and whose
only work is a branch on it. The first test's value then has two uses, so the backend
materializes it as a boolean, and the join tests it again. `thread_jumps` sends each
edge into such a join to the join's targets:

- a `Branch` that passes `x` becomes a `CondBranch` on `x` to the join's targets, the
  *hoist a branch* transformation of the `Clean` pass of *Engineering a Compiler*, 2nd
  ed., §10.2.2, with the join's parameter replaced by the edge's argument;
- the edge of a `CondBranch` on `c` that passes `c` goes to the join's target for that
  truth. This jump threading, which uses the truth the edge already knows, goes beyond
  `Clean`.

A join is a block other than the entry with no instructions, whose parameters only its
branch uses, ending in a branch to other blocks. A join whose branch tests a value
defined before it, such as the repeated test that threading an `or` leaves on the true
edge of its first test, takes only the edges of a `CondBranch` on that same value: an
unconditional branch into it stays. Threading then removes the blocks no edge reaches.
The backend fuses a `DoubleCompare` used only by its block's branch into that branch, as
it fuses checked comparisons: one `fcmp` flag and a conditional jump.

`unbox_doubles` converts each operand of a double operation that is not a proven double
right before the operation. In a loop, a value defined before it, such as a parameter,
is then converted in every iteration: its tag, pointer and type tests and its load.
`version_invariant_reads` versions each innermost loop that converts such an
invariant, when the invariant's facts on entry admit a double. The loop needs a single
preheader that enters its header by a branch, copyable terminators, and its values used
after it only in blocks dominated by exits whose predecessors are all in the loop, as
for §9.3.3. The loop holds at most 128 instructions.

The preheader tests each invariant with a `Double` type test, the pointer guard and the
`T_FLOAT` type byte. When every one holds, the block that enters the copy converts each
invariant once, and the copy's conversions become copies of that double. Otherwise the
original loop runs unchanged, so a fixnum, a ratio or a bigint invariant takes the
original conversions, and a non-number throws where and as before. A versioned loop and
its copy are never versioned again, and a function with `try` regions is left
unchanged.

For the `float` case of `benchmarks/lisp`, with its `mandel` loop over `^double`
parameters, the machine instructions go from 485 M to 208 M at `--opt-level none` and
from 430 M to 141 M at `speed`, against the build of §9.3.4.

#### 9.3.6 Invariant block parameters

**Implemented (#1535), integral pipeline:** `clojure_ir::forward_invariant_parameters`
runs right after the scalar replacement, before `thread_jumps`. It removes each block
parameter other than the entry's that, on every incoming edge, receives either itself or
one value `x` of its own representation, a trivial phi (Braun et al., *Simple and
Efficient Construction of Static Single Assignment Form*, 2013, §3.1). It drops the
parameter's argument from each incoming edge, replaces its uses with `x`, and repeats
until none is left.

Every path from the entry first reaches the block through an edge that passes `x`,
since an edge that passes the parameter itself leaves a block that the parameter's
block dominates. So `x` dominates every replaced use. Only joins and loop headers
qualify: blocks with at least two incoming edges, each passing explicit arguments. A
method block of `ArityDispatch`, a successor of `Invoke`, and a block with one
predecessor keep their parameters. Renaming the copies of a single-predecessor block
changed Cranelift's register allocation for identical code and cost up to 8.9% more
instructions in tight recursive loops, such as cracking `01-fibonacci`. In one round, a parameter whose `x` is
another parameter removed in that round waits for the next round. So a cycle of
parameters that only hold each other, which only unreachable code has, stays.

A `recur` that passes a loop parameter unchanged, such as `f` and `v` in
`(recur f next-acc v (inc i))`, leaves such a parameter in the loop header. Removing it
puts the definition of `x` outside the loop. Root placement then stores `x` once, before
the loop, instead of before each safepoint in it (§10).

### 9.4 Loop-invariant code motion

LICM moves only pure, non-throwing, non-allocating operations whose operands dominate
the loop header. It cannot move an operation across a `MaySafepoint`, `MayThrow`, state,
I/O, or global-initialization boundary.

**Measured, not implemented (#514):** on the integral pipeline, the only pure operations
of an innermost loop with invariant operands, in `benchmarks/lisp` and
`benchmarks/cormen`, are copies, which Cranelift already treats as aliases. Moving them
changed no case's machine instructions beyond noise, so no pure-operation LICM pass
exists. The invariant work that loops do repeat is a read that may throw, call or
realize a sequence, which only a type test can make safe to move.

**Implemented (#514), integral pipeline:** `clojure_ir::version_invariant_reads` of
§9.3.5 also versions an innermost loop on `(count v)` of an invariant `v`, an
`InlineOp::Count` whose facts on entry admit a vector. The preheader tests `v` with a
`PersistentVector` type test, the `T_VEC` type byte. When it holds, the block that enters
the copy counts `v` once, and the copy's counts of it become copies of that count: a
persistent vector's count never changes. Otherwise the original loop runs, so a lazy
sequence is still realized, and a value that `count` rejects still throws, at the same
point. A value is tested for one type only: its first read in the loop, a conversion,
a count or an index read, picks the test, and a later read that needs another type stays.
For `05-knuth-morris-pratt` of `benchmarks/cormen`, which counts
its text and pattern in every iteration, the machine instructions go from 46.05 M to
38.71 M at `--opt-level none` and from 47.26 M to 39.71 M at `speed`, against the build of
§9.3.5.

**Implemented (#1532), integral pipeline:** the same versioning also takes `(nth v i)`
of an invariant `v`, an `InlineOp::Nth` whose facts on entry admit a vector. Its index
varies, so the read stays in the copy. There `v` is a header parameter, as a tested
bound is in §9.3.3, so its vector fact holds in every iteration, and the read becomes an
`InlineOp::VectorNth`. The backend then reads the vector without the pointer and type
tests. After the SCCP, `propagate_facts` marks each such read whose index the facts
prove a fixnum, and the backend also drops the index's tag test. The read keeps its
bounds check and `cljn_nth` as its slow path, which throws on an index out of range.
`verify_facts` rejects a `VectorNth` whose vector, or marked index, no fact justifies.
`get` has no inline read, so it stays a runtime call.

`(loop [i 0 acc 0] (if (< i (count v)) (recur (inc i) (+ acc (nth v i))) acc))` goes from
76.4 to 59.4 machine instructions per iteration at `--opt-level none`, and
`(nth v (+ 1 (* 2 i)))` below a constant bound of §9.3.3 goes from 78.4 to 64.4.

### 9.5 Inlining and interprocedural passes

Inlining is not part of the first `safe` profile. It may be added later for small,
known, non-recursive functions after:

- call graph and code-size budgets are explicit;
- exception and source-span behavior is preserved;
- recursive and indirect calls remain unchanged; and
- the pass independently satisfies the Cormen gate.

The analyses from ADR-0010 may migrate into `clojure-ir`; their semantics must not be
silently widened during that migration.

## 10. GC and safepoint contract

The optimization IR adopts the ADR-0006 invariant:

> Before every safepoint, every heap-capable value live during or after that safepoint
> is stored in a root slot visible to the collector.

The IR keeps `MaySafepoint` explicit. Liveness runs after transformations and assigns
root slots by interference coloring (#1465): two values that are never live at the
same program point may share a slot, so the store of the second overwrites the first
after its last use. The coloring is greedy in value order and prefers the slot of a
value linked by a branch argument, so a loop parameter and the value of the next
iteration share one slot when their lives allow it. Final lowering may clear dead
roots before a later safepoint.

Root stores are explicit (D40 of #498). `plan_roots` replaces any earlier stores.
Since #510 (D60 and D61) it places them as late as it can:

- A value that the caller roots gets no slot: in a tagged function, a fixed argument
  that the arity dispatch loads from `argv` into a method block reached only from
  that dispatch, and a block parameter or copy that only ever holds such arguments.
  Every caller passes `argv` in the shadow stack for the whole call. The rest list
  of a variadic method and every value of a private entry are not exempt. In
  exchange, an argument that dies at a call of a private entry of
  `private_callees` gets no slot in the caller (#512), as one of a generic entry's
  call of `argv_callees` does.
- A value with a safepoint in a natural loop that does not contain its definition is
  *hoisted*: stored once, right after its definition (after the instruction that
  produces it, at the start of its block for a parameter, after the leading
  `RestoreState` of a landing block for the thrown value), so the loop does not
  repeat the store.
- Every other value is *sunk*: a `RootStore` right before each safepoint that needs
  it, unless a forward walk in reverse postorder proves that its slot already holds
  it. A path without a safepoint stores nothing.
- At a checked `Unary` or `Binary`, or at a `CoreFast` or `InlineCall` that may call
  (#1455, #1456), whose
  only safepoint is its slow path, a sunk value gets a `SlowPathRootStore` instead,
  which the final lowering emits on that cold path only. After the operation, the
  slot is not known to hold the value. When a later *hot* safepoint of the same
  block also needs the value, it gets one full store instead (#1465). A safepoint is
  hot unless it is a checked operation whose operands are not known to be boxed
  numbers; a value may be a boxed number when it is a heap reference, such as a
  loaded double constant, or flows from one through scalar operations, copies, and
  block parameters. A loop over doubles, whose operations always take their slow
  path, then stores each value once instead of at every operation, and a fixnum
  loop keeps its fast path free of stores.
- **Clears (#1457):** after the stores, a forward *may* dataflow finds the values
  that each slot may hold. Before a safepoint where one of them is dead, a
  `RootClear` stores nil. At a checked operation, a `SlowPathRootClear` stores nil on
  its slow path only, and the slot may still hold the value after the operation; it
  is a full clear when a later hot safepoint of the block follows (#1465). It is
  also a full clear when at least four slots that an earlier slow path of the
  block already cleared are dead there, since every later slow path would repeat
  their clears: the clears of a block grow with its slots plus its slow paths,
  not with their product (#1467). A store
  that the slow-path run writes into a slot replaces its content at that safepoint,
  so a value stored into a shared slot needs no clear of the dead one. A cleared
  slot is known empty until a value is stored in it again, so a loop clears at most
  once per iteration and slot. Without clears, a slot kept a dead object
  reachable until the next store or the return. On the lisp-bench `binary-trees`
  program, the integral pipeline peaked at 372 MB against 169 MB on the direct
  path.

The collector does not move objects. The frame clears
every slot to nil on entry, so a slot that no path has stored yet holds nil, never
garbage. The strict
verifier (`require_root_plan`) checks the placement instead of trusting it:

| Invariant | Holds where | Checked by |
| --- | --- | --- |
| Root assigned | every heap-capable value in the live set of a safepoint has a slot, unless the caller roots it through `argv`; no two values of one slot are in the live set of one safepoint, and no slot holds an immediate | `verify_roots` |
| Store emitted | each `RootStore` and `SlowPathRootStore` writes its value's own slot, and a run of `SlowPathRootStore` and `SlowPathRootClear` is followed by a checked `Unary`, `Binary`, `CoreFast`, or `InlineCall` | `prove_root_stores` |
| Slot initialized | just before each reachable safepoint, the slot of every heap-capable live value certainly holds that value on every incoming path, unwind edges included | forward *must* dataflow in `prove_root_stores` |
| No retention | no reachable safepoint sees a slot that may hold a value dead there (#1457); the slow-path run before an operation counts only at that operation | forward *may* dataflow in `prove_no_retained_roots` |
| Lifetime | a value is live across a safepoint when it is live after it or is its operand; an instruction's own result exists only after it and is excluded, and an invoke's result reaches only its normal successor | `analysis::safepoints` |

A `SlowPathRootStore` counts only at the safepoint of the operation right after it.
The dataflow starts with no slot known at the entry, applies each `RootStore`, forgets
a slot at each clear and at a slow-path store of another value, and keeps at a join
only the slots that hold the same value on every predecessor. The
iteration terminates because a block's contents only shrink after its first visit.
Unreachable blocks have no safepoint to prove. After the dataflow, checking the
safepoints costs O(instructions + total live-set size).

`GC:` a pass may not remove, duplicate, or move a safepoint until it proves that
allocation, exception, and root visibility remain equivalent.

`GC:` a value classified as immediate needs no root. `UnknownTagged` is treated as
heap-capable.

`GC:` calls through Clojure's direct or indirect ABI are safepoints unless a reviewed,
central declaration proves otherwise.

GC-stress equivalence is mandatory for transformed cases. A future moving or
asynchronous collector requires a new decision and verifier rules.

## 11. Correctness and determinism gates

Before performance is considered:

- every active conformance case passes with `--ir-opt none` and `safe`;
- every existing `xfail` still fails for its declared reason unless independently
  promoted;
- output, exit status, and deterministic diagnostics match;
- the complete Cormen suite produces the same 30 checksums;
- differential tests compare direct codegen, optimized IR, and the interpreter where
  the interpreter supports the program;
- randomized IR/pass tests preserve behavior;
- GC stress passes for allocation and loop sentinels;
- runtime ASan and UBSan gates remain green; and
- the same source and options produce byte-identical textual IR dumps.

Optimization may change object bytes and assembly shape. It may not change observable
program semantics.

## 12. Structural performance evidence

Each optimization pass has positive and negative structural tests. Depending on the
pass, tests assert:

- fewer runtime arithmetic calls in a hot loop;
- fewer tag guards dominated by an earlier guard;
- fewer root stores between safepoints;
- removal of unreachable blocks or unused pure instructions;
- unchanged calls that may throw, allocate, write state, or perform I/O; and
- bounded frame and code-size growth.

Tests inspect canonical optimization IR and Cranelift IR. Target-specific `objdump`
output may be recorded for investigation but is not a portable correctness contract.

## 13. Blocking Cormen non-regression gate

### 13.1 Comparison

The gate compares two native configurations built from the same commit and Rust/C
toolchain:

```text
Control:   --ir-opt none --opt-level none
Candidate: --ir-opt safe --opt-level none
```

Clojure/JVM values remain in the published comparison for context, but they do not
decide whether the IR regressed native execution. Historical JVM measurements must not
be rewritten by this A/B gate.

### 13.2 Measurement protocol

**Implemented for gate execution:** `benchmarks/cormen/compare-ir.sh`:

- builds the control and candidate compilers or modes once;
- runs all 30 cases at scale 25;
- validates the checksum before accepting a sample;
- performs at least seven paired repetitions;
- alternates control/candidate order per repetition;
- records host, kernel, CPU, affinity, governor when available, Rust version,
  Cranelift version, C compiler, commit, options, and timestamp;
- stores every raw sample rather than only an aggregate;
- reports median, median absolute deviation, paired ratio, and a 95% bootstrap
  confidence interval for wall and CPU time; and
- records compile time, maximum RSS, executable size, and code size as secondary
  metrics.

A run with throttling, checksum mismatch, non-zero status, missing case, or different
scale is invalid rather than a pass. A run whose recorded effective configuration does
not match the requested profiles is refused before any sample is taken.

### 13.3 Promotion rules

A pass or combined `safe` pipeline is not promoted when any of these is true:

1. any Cormen checksum differs;
2. aggregate median wall time or aggregate median CPU time is greater than control;
3. any chapter has a confirmed wall-time or CPU-time regression;
4. any individual case has a confirmed regression;
5. the worst individual median point estimate exceeds control by more than 3%; or
6. the candidate fails correctness, GC, sanitizer, coverage, or deterministic-IR gates.

A confirmed regression means:

```text
candidate/control median ratio > 1.01
and the paired 95% confidence interval is entirely above 1.00
```

The 1% effect threshold prevents timer noise from being mislabeled as a regression; it
is not a regression budget. Aggregate time must still be non-increasing.

For the first complete IR release, the candidate must additionally improve aggregate
median wall time by at least 3%. If it only ties the control, the IR may remain an
internal experiment but is not advertised as an execution-time optimization.

Every pass is measured alone and in the complete pipeline. A combination that regresses
is rejected even when each constituent pass passed independently. A rejected pass stays
outside `safe` until changed and remeasured.

### 13.4 Permanent optional status

Passing this gate permits explicit use of `--ir-opt safe`; it does not permit changing
the default. This ADR intentionally keeps `none` as the default. The conditions for a
later default change are those of
[ADR-0034](adr/0034-ir-migration-promotion-and-direct-path-retirement.md) D7.

## 14. Test matrix

### Unit tests in `clojure-ir`

- builder IDs and deterministic ordering;
- CFG predecessor and successor construction;
- verifier success and every rejection category;
- representation-fact joins;
- effect joins and barriers;
- dominance, loop discovery, and liveness;
- printer normalization;
- each pass: recognition, conservative non-recognition, idempotence, and verifier
  preservation; and
- malformed IR property tests that never panic the verifier.

### Integration tests

- Analyzer AST to unoptimized IR golden cases;
- IR to Cranelift lowering for each instruction and terminator family;
- direct versus IR execution for arithmetic, branches, loops, closures, collections,
  exceptions, protocols, globals, I/O, and GC;
- invalid type, overflow, bounds, and arity slow paths;
- `CLJN_GC_STRESS=1` with heap values live across calls and allocations; and
- CLI default/explicit-option behavior.

### Broad gates

```bash
make quality
make coverage
make compatibility
make test-runtime-sanitize
make benchmarks-cormen
```

The dedicated Cormen A/B gate is additional; a single ordinary benchmark run does not
replace it.

## 15. Delivery sequence

### IR-0 — Freeze the baseline

- version control and environment metadata for the latest Cormen control;
- implement raw paired-sample format and non-regression analysis;
- add small CLIF and runtime-call structural sentinels.

Exit: the gate detects a deliberately slowed control program.

### IR-1 — Model, printer, and verifier

- create `clojure-ir`;
- implement identifiers, blocks, instructions, effects, facts, terminators, printer,
  and verifier;
- add unit and property tests.

Exit: hand-built valid and invalid functions are deterministically verified.

### IR-2 — Semantics-preserving optional lowering

- lower the complete supported Analyzer AST to IR;
- lower unoptimized IR to Cranelift;
- add `--ir-opt`;
- run differential, conformance, GC, and sanitizer gates with no optimization passes.

Exit: opt-in IR is semantically equivalent and default output still uses the direct
path.

### IR-3 — Local safe passes

- CFG simplification, SCCP, checked folding, copies, CSE, and DCE;
- pass-by-pass structural and Cormen gates.

Exit: only individually non-regressing passes enter `safe`.

### IR-4 — Guards, loops, and root liveness

- dominance-based facts and guard elimination;
- conservative LICM;
- liveness-based root plan and safepoint verification;
- GC-stress and sanitizer expansion.

Exit: hot numeric loops contain no redundant runtime or root traffic.

### IR-5 — Interprocedural migration

- move suitable ADR-0010 summaries and transforms behind the verified IR boundary;
- consider bounded inlining separately;
- retain conservative fallback on every unknown call or escape.

Exit: migrated transforms preserve their existing tests and pass the combined Cormen
gate.

### IR-6 — Publish the optional profile

- run seven or more complete paired Cormen repetitions;
- version raw samples and the generated report;
- document accepted passes, rejected passes, compile-time cost, binary-size cost, and
  observed execution improvement.

Exit: every acceptance criterion below is satisfied.

## 16. Acceptance criteria

The specification is implemented only when:

1. `--ir-opt` defaults to `none` in every build profile;
2. the current direct pipeline remains available and supported;
3. `clojure-ir` has deterministic model, printer, verifier, and pass APIs;
4. every currently compiled construct has an IR lowering and Cranelift lowering;
5. all active conformance cases pass in both modes;
6. direct, optimized, and interpreter-supported executions are observationally equal;
7. GC stress, ASan, and UBSan are green;
8. structural tests demonstrate fewer redundant operations in selected hot paths;
9. all 30 Cormen checksums match;
10. the Cormen gate reports zero aggregate, chapter, and confirmed per-case execution
    time regressions;
11. aggregate Cormen wall time improves by at least 3%;
12. raw samples, environment, commit, options, and statistics are versioned; and
13. documentation continues to describe the IR as optional rather than default.

## 17. Risks

| Risk | Mitigation |
| --- | --- |
| misoptimization changes semantics | conservative facts, effect barriers, verifier, differential tests |
| missing root causes use-after-free | explicit safepoints, post-pass liveness, GC stress, ASan |
| optimizer improves totals but harms a case | per-case and per-chapter blocking Cormen rules |
| noise hides a regression | paired repetitions, alternating order, confidence interval, raw samples |
| code size and spills repeat the Cranelift `speed` failure | structural frame/code-size reports and 3% worst-case point-estimate guard |
| dual lowering paths drift | shared semantic operation table, complete differential corpus, planned migration only after evidence |
| compile time grows excessively | record compile time per case and publish the cost; add a budget before any default proposal |
| IR leaks Cranelift details | crate dependency rule and backend-neutral public model |
| exception or I/O is reordered | orthogonal effect flags and verifier barriers |
| optimization becomes default accidentally | CLI tests in debug/release and superseding-ADR requirement |
