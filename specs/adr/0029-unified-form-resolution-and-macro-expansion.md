# ADR-0029 — Unified form resolution and macro expansion

- Status: **Proposed** (2026-12-23). Merging the delivery PR of #1144 accepts this
  document.
- Date: 2026-12-23
- Tracking: epic [#1143](https://github.com/EwertonDCSilv/clojure-compiler/issues/1143),
  sub-issues #1144 to #1154.
- Related: [ADR-0004](0004-macro-execution.md) (macro execution),
  [ADR-0005](0005-bootstrap-strategy.md) (bootstrap interpreter),
  [ADR-0012](0012-rust-crate-modularization.md) (crate boundaries) and
  [ADR-0028](0028-rewrite-clj-suite-gaps.md) decision 4 (core-qualified expansions).

## Context and evidence

Two engines run Clojure source: the analyzer, which compiles it ahead of time, and
the bootstrap interpreter, which runs macro bodies at build time. Before this
decision, four components each decided on their own what the head of a list names
and how a macro expands:

| Component | Location | How it recognizes the head |
| --- | --- | --- |
| Core-macro expansion (AOT) | `clojure-analyzer/src/expand.rs` and 14 modules (about 3,500 lines) | the symbol's text, unqualified or `clojure.core/` |
| Special forms (AOT) | `analyze_list` in `clojure-analyzer/src/analysis.rs`, which also treats `let`, `fn`, `loop`, `binding` and `with-open` as special | `match` on the name |
| Bootstrap interpreter | `eval_list`, `expand_macro`, `iteration.rs`, `condp.rs` and `destructure.rs` in `clojure-interp` (about 1,650 lines) | `match` on the name |
| User-macro expansion | `clojure-native-cli/src/macroexpand*` | the name; locals are not tracked and `&env` is `nil` |

The `expand.rs` module header records the duplication: "Core-macro expansion
mirrors the bootstrap interpreter without creating a dependency on it;
destructuring is implemented only for the compiled pipeline". Most open
bootstrap-interpreter issues (#873, #921, #922, #1055, #1073, #1090, #1122) are
symptoms of it.

Measured at `0510873e` against Clojure 1.12.5, each of these programs prints a
different value natively, without a diagnostic:

| Program | JVM | Native |
| --- | --- | --- |
| `(let [when (fn [a b] [:local a b])] (when 1 2))` | `[:local 1 2]` | `2` |
| `((fn when [x] (if (pos? x) (when (dec x)) :done)) 3)` | `:done` | `nil` |
| `(defn f [and] (and 1 2))` called with a function | the function's result | `2` |
| `(ns b (:refer-clojure :exclude [when])) (defn when ...) (when 1 2)` | the namespace's `when` | `2` |
| `(:refer-clojure :rename {when w})` then `(w true :x)` | `:x` | E0101 |
| a local that shadows a user macro | the local | the macro |
| a local `when` inside a macro body | the local | the macro |
| `(first (macroexpand-1 '(if-let [a 1] a 0)))` | `clojure.core/let` | `let*` |

The JVM's rule (`Compiler.analyzeSeq` and `Compiler.isMacro`) is: a special form
is recognized first and is never shadowed; a local in operator position is never a
macro; otherwise the symbol resolves through the namespace's mappings, which
`:refer-clojure :exclude`/`:rename` and the namespace's own definitions change.

## Decision

1. **One crate owns the form vocabulary.** `clojure-expand` sits between
   `clojure-syntax` and both engines and depends on neither. The analyzer, the
   interpreter and the CLI depend on it.
2. **One head classification.** `classify_head(symbol, locals, ns_env)` returns
   `Special`, `Local`, `Namespace`, `Core(name)` or `Qualified`, in the JVM's order.
   `SpecialForm` is the closed set of `clojure.lang.Compiler` special forms. `NsEnv`
   holds a namespace's core exclusions, renames and own definitions. Only a
   `Core` head may expand as a core macro.
3. **Scope is tracked while forms are rewritten.** `rewrite_operands` applies the
   scoping rule of each binding form (`let`-like, `fn`, `defn`, `defmethod`, `letfn`,
   `catch`, record fields, `reify` and `extend-type` methods) and binds every name
   of a destructuring pattern. An unmodeled form scopes nothing, so it keeps the
   previous behavior.
4. **One expansion engine.** The core-macro expanders move from the analyzer to
   `clojure-expand` (#1148, #1149). `macroexpand-1`, `macroexpand` and
   `clojure.walk/macroexpand-all` use it and return the JVM's expansion shape (#1153).
   User macros run through a `MacroRuntime` trait that `clojure-interp` implements,
   with `&env` holding the visible locals (#1152).
5. **Engines evaluate special forms only.** Destructuring is implemented once:
   `let`, `fn` and `loop` expand to `let*`, `fn*` and `loop*` (#1150). The bootstrap
   interpreter uses the same engine and drops its own macro copies (#1151).
6. **A parity gate.** A test checks that no engine matches macro names outside
   `clojure-expand`, and the epic records compendium and rewrite-clj measurements
   before and after (#1154).

## Alternatives

- **Keep two engines and add parity tests.** Rejected: tests find a divergence
  after it exists, and each new macro still needs two implementations.
- **Expand everything with the interpreter, as the JVM does with its compiled
  core.** Rejected for now: core macros would run in the interpreter on every
  build, and the interpreter does not run the whole core. The `MacroRuntime` trait
  keeps that path open.
- **Resolve heads in the analyzer only.** Rejected: the interpreter and the CLI
  would keep their own rules, which are part of the divergence.

## Consequences

- A local, a parameter, a field or a namespace definition shadows a macro as on
  the JVM. Programs that relied on the old shadowing behavior change meaning; the
  conformance cases record each case.
- The analyzer still recognizes some core functions (`apply`, `satisfies?`,
  `instance?`, `binding`) in `analyze_list`. From #1147 on it does so only for a
  `Core` head, and calls a local or a namespace definition of the same name.
- The analyzer's namespace definitions do not shadow those functions there yet;
  core-macro expansion handles definitions in source order.
- Delivered without the `MacroRuntime` trait: the CLI calls the interpreter
  directly (#1152). The interpreter keeps its own `for` and `doseq` until it has
  lazy sequences and `reduced` (#1198, #1199), and some one-step forms still
  differ from the JVM's (#1232).
- The size and nesting limits of the code-quality rules apply to the moved
  modules; the moves in #1148 and #1149 are tidies that change no generated code.

## Validation

- Conformance cases with the JVM oracle for each divergence above, `active` once
  fixed and `xfail` with the fixing issue until then (#1145).
- Unit tests of `classify_head`, `NsEnv`, `pattern_names` and each binder.
- Tidies: identical generated binaries for the Cormen suite and the macro,
  destructuring and namespace conformance inputs.
- Behavior changes: `make compatibility`, CLI end-to-end tests, coverage, and the
  Cormen A/B against `master`, including compile time.
