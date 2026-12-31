# Compiler Pipeline

The current executable path is:

```text
Reader -> known expansion -> Analyzer -> Cranelift codegen -> object -> C runtime link
```

This page indexes the implemented stages. The optional optimization IR specified by
[`OPTIMIZATION_IR_SPEC.md`](OPTIMIZATION_IR_SPEC.md) and a general macroexpander are
**Planned**, not implicit stages in the current workspace.

## 1. Reader

[`clojure-reader`](../src/compiler/clojure-reader/src/lib.rs) accepts UTF-8 text and
produces [`clojure-syntax`](../src/compiler/clojure-syntax/src/lib.rs) forms carrying
byte spans into a [`SourceMap`](../src/compiler/clojure-span/src/lib.rs).

- Whitespace, commas, comments, and a leading shebang are trivia.
- Literals cover nil, booleans, integers, floats, strings, symbols, and keywords.
- Symbolic tokens retain embedded `'`, `#`, and `%`; numeric tokens stop at all
  reader macros. Leading quote/dispatch behavior and exact UTF-8 spans are preserved
  ([issue #74](https://github.com/EwertonDCSilv/clojure-compiler/issues/74)).
- Lists, vectors, maps, and sets may nest.
- Reader macros cover quote, dereference, var quote,
  anonymous functions, metadata, and discard.
- Auto-keywords resolve through immutable namespace/alias snapshots. The fixed-context
  API never applies `ns`; explicit source mode follows static declarations without
  evaluating code or loading alias-only dependencies (#10).
- Syntax quote expands spanned constructor forms with unquote/splicing, scoped
  gensyms, metadata and symbolic namespace/Var/class resolution (#11). See the
  [expansion contract](SYNTAX_QUOTE_SPEC.md) for native execution limits.
- Regex literals retain typed opaque patterns, raw escapes and exact EOF spans (#13).
  Bootstrap evaluation preserves pattern identity. Native analysis validates each
  literal against the [ADR-0022 dialect](adr/0022-native-regex-engine.md) (E0150,
  E0151) and lowers it to a per-site Pattern compiled by the C runtime (#371); see
  the [regex contract](REGEX_READER_SPEC.md).
- **Planned:** remaining cataloged reader gaps.
- Invalid delimiters, escapes, and tokens produce deterministic diagnostics.

Reader recognition does not imply native execution support. A form may parse
successfully and still be rejected by analysis or lowering.

The [explicit reader context contract](READER_CONTEXT_SPEC.md) provides immutable
namespace, alias, Var and symbolic class resolution through the library API (#70).
`read_all` remains structural; `read_all_with_context` resolves auto-keywords from a
fixed snapshot; syntax quote consumes its symbolic bindings. Meanwhile, `read_source` follows static top-level declarations. CLI
`read`/`build` and loaded dependency files use source mode with an explicit `user`
default. The offline build loader searches local roots in order and tries
`.clj` before `.cljc` within each root, including for transitive requires (#744).
The bootstrap interpreter and runtime form reader retain their separate
contracts. Further parser consumers are **Planned** under #20/#24.
No JVM classes are loaded by this contract.

The token-state distinction follows the character-by-character scanner model in
*Engineering a Compiler*, second edition, §2.2 (Recognizing Words), checked against
the pinned Clojure/JVM 1.12.5 reader rather than importing another language's grammar.

## 2. Known expansion

The analyzer first expands the implemented core macro set:

```text
when  when-not  if-not  cond  and  or  ->  ->>  doto
when-let  if-let  when-some  if-some  cond->  cond->>  some->  some->>  condp  declare
```

Expansion produces special forms before semantic analysis. A head expands only when
it still names the core macro (ADR-0029, #1147): the special forms are recognized
first and are never shadowed; then a local, a parameter, a named `fn`, a `letfn`
name, a record field or a method parameter shadows a macro of the same name; then
the namespace's `(:refer-clojure :exclude ..)`, `(:refer-clojure :rename ..)` and
own definitions do, a definition from its position in the file on. A renamed core
macro expands under its new name. The analyzer's recognized core names (`apply`,
`satisfies?`, `binding`, ...) follow the same locals and namespace mappings. A `clojure.core/`-qualified
head (`clojure.core/when`, `clojure.core/let`, as syntax quote emits) expands and
analyzes like its unqualified spelling; qualified names never resolve to locals or
to same-named user definitions (issue #218). `and` and `or`
preserve short-circuiting and single evaluation. Vector and map binding patterns in
`let`, `loop`, `fn`, `defn` and `defn-` are rewritten into simple bindings with
`nth`, `rest`, `empty?` and `get` (issues #210/#211); malformed patterns stay
unexpanded and the analyzer reports E0110 through the same grammar. `:syms`
reads quoted-symbol keys and keyword arguments (`& {...}`) coerce their seq as
the JVM does (#275, #1150).

Before macro expansion, the CLI applies data readers to custom tagged literals
(issue #753). It reads `data_readers.clj` and `data_readers.cljc` at the root of
every source path; a malformed file or a tag mapped to two Vars is E0136. Every
file is read once with the registered tags kept in place. Once all files are
loaded, each file that used a tag is read again, and each tag calls its Var in a
bootstrap interpreter of the Var's namespace (its `ns`, `def`, `defn` and `defn-`
forms). The result replaces the literal before `quote`, syntax quote and the
enclosing collection see it, as on the JVM. The namespace must be loaded before
the file, a failing or nil result is E0047, and the interpreters share the
build's gensym counter with macro expansion. A file without registered tags is
read once. Right after reading, the CLI rewrites each prefix list of a file's
`ns` `:require`/`:use` clauses into its libspecs (#872), so dependency loading,
macro expansion and analysis read flat libspecs; a malformed prefix list is
E0137.

Before that analysis, the CLI expands same-namespace user macros at build time
(issue #212, ADR-0004): each source file and `ns` group that defines `defmacro`
gets its own bootstrap interpreter, which evaluates the macros as functions of
`&form`, `&env` and their parameters, plus earlier `def`/`defn` helpers.
The expansion tracks lexical locals with the binding rules of
`clojure_expand::rewrite_operands` (#1152): a local or parameter that shadows
a user macro in operator position is called, and `&env` maps each visible
local symbol to `nil` (the JVM maps it to a `LocalBinding`), or is `nil` where
no local is visible. User-macro expansion runs before core macros and
destructuring expand, so `&env` holds the names a pattern binds but not the
JVM's generated `vec__N`/`map__N` locals.
Calls are expanded to a fixed point (at most 256 nested expansions, E0131),
`quote` and `ns` forms are not traversed (#871), and results are converted back to forms with the call's
span (functions are rejected with E0132). A list, vector, map or set that the
macro returns unchanged from its arguments or `&form` keeps its own span, found by
identity (#1065), so a nested macro call and a diagnostic inside it keep their
source position. `(meta &form)` is `{:line l :column c}` of the call, and `*file*`
is the name its source was registered under. `defmacro` forms are removed from the
compiled program. Since issue #213 a namespace can call the public macros of the
namespaces it requires, through an alias, the full name (as syntax quote emits),
`:refer` or `:refer :all`/`:use`; each macro runs in the interpreter of its defining
namespace. Calls before a `defmacro` report E0134 and calls to another namespace's
private macro report E0135. The bootstrap interpreter provides eager finite
`(repeatedly n f)` and two-collection `interleave` to build lists in macros (#745).
Macros can construct qualified operators with `(symbol "ns" "name")`.
Macro bodies and helpers can also use `condp` (with `:>>` and a default),
`(re-find re s)` over the build-time regex subset, `Integer/parseInt` with an
optional radix, and keyword, map, set and vector values called as functions
(#1055). The one-argument `re-find` of a matcher is not available.
Macro bodies and helpers can use `case`: the interpreter expands it with the
compiled pipeline's own expander from `clojure_expand::macros` (#1220), so
both engines bind the tested value once, compare it with `=` against each
quoted constant or list of constants, and throw `No matching clause: <value>`
without a default.
They can also call `disj`, `format` (the `java.util.Formatter` subset with
the `-`, `0`, `+` and space flags, width, precision and the `s S d x X o f e
E c b B n %` conversions; no argument indexes and no `%g`), `partition-by`
and `tree-seq` (#1221), `map` and `mapv` over several collections, `set`,
`number?`, `ns-aliases` of the namespace being expanded and `clojure.walk`
(`walk`, `prewalk`, `postwalk`, the two `-replace` and the two key
conversions) through an alias or the full name (#1227). The sequence
functions are eager. `*warn-on-reflection*`, `*unchecked-math*` and `*assert*`
start with the JVM's values and `set!` changes them, as the compiler binds
them while a file compiles; `set!` of another Var works only inside a
`binding` of it and otherwise throws `Can't change/establish root binding of:
<name> with set` (#1223).
Binding patterns in `let`, `loop`, `fn` and `defn` inside macro bodies and
helpers go through the compiled pipeline's destructuring
(`clojure_expand::destructure`, #1150): the interpreter evaluates the same
`let*`/`loop*` rewrite, so vectors read with `nth`, maps with `get`, `:or`
defaults are evaluated as on the JVM and `loop` accepts patterns; `let*`,
`loop*` and `fn*` bind only simple symbols.
`clojure_expand::macros::expand` is the one expander of the core macros that
`clojure_expand::macros::CORE_MACROS` lists; the analyzer and the interpreter
call it, and a gate test fails when either, or the CLI, matches one of those
names itself (#1154). The interpreter's `assert` is the shared expansion.
Core macro heads in macro bodies resolve through the same
`clojure_expand::classify_head` as the compiled pipeline (#1151): a local
named like a core macro is called, and the shared core macros expand with
the `clojure_expand::macros` expanders. `for` and `doseq` still use the
interpreter's own expansion, because the shared one needs lazy sequences and
`reduced` (#1198, #1199).
They can also `throw` exceptions built with `ex-info` or a constructor of the
common `java.lang` exception classes, catch them with `try`/`catch` by class or
superclass, and run `finally` (#921); `ex-message`, `ex-data` and `ex-cause`
read them. An error of the interpreter itself is caught as a
`java.lang.RuntimeException`, whatever the JVM class would be. An uncaught
exception fails the expansion with E0130 and the exception's message.
They can dispatch through a `defmulti` defined earlier in their namespace, with
its `defmethod`s, `:default` or a custom default, `methods`, `get-method` and
`remove-method` (#1090). Dispatch values compare with `=`, element by element
for vectors; there are no hierarchies (`derive`, `isa?`, `prefer-method`). A
missing method throws the JVM's IllegalArgumentException `No method in
multimethod 'name' for dispatch value: v`.
A top-level `defmethod` of a multimethod that another macro namespace defined,
such as `(defmethod t/assert-expr 'roughly ...)` for `clojure.test/is`, is also
registered in that namespace's interpreter (#1091): its method and dispatch
value are evaluated in the defining namespace's interpreter, or in a scratch one
with its preceding definitions when it defines no macros, and the multimethod
runs the method there.
A top-level `do`, written or returned by a macro, is replaced by its forms, which
are handled as top-level forms in order. A top-level macro call expands one step
at a time, so a definition in a returned `do` is available to the macros of its
later forms (#967).
A macro body, and the helpers it calls, can call the public functions of the
namespaces its namespace requires, by alias, `:refer` or full name (#923). Each
such namespace that defines no macros gets its own build-time interpreter on
first use, built from its `ns` form and top-level definitions with its own
requires imported first; only required namespaces that a symbol names are
built. Calling a private function of another namespace fails with E0130 and
the JVM's `var: #'ns/name is not public`.
A required `clojure.*` namespace that the interpreter does not embed, such as
`clojure.tools.logging` or a project's own `clojure.parity.helpers`, is built
the same way; `clojure.core` and the compiler's embedded modules keep the
interpreter's bootstrap definitions, whose names a `:refer`, `:refer :all`,
`:use` or `:use … :only` of the macro's namespace makes resolve unqualified
(#1124). A data definition, such as a map or a `defonce` atom, is shared
with the requiring interpreters as its value, so a build-time registry that
one macro updates is seen by every macro (#1113). A namespace that writes no
`defmacro` gets its macro table when another macro's expansion returns one,
as macrovich's `deftime` does; the table replays the namespace's `ns` form and
earlier definitions (#1125). Each table also registers its macros, and the
public macros of the namespaces it requires, in its interpreter, so a macro
body's `macroexpand` expands them (#1114).
A macro expansion whose interpreter recursion uses more than half the command
thread's stack fails with E0130 and `java.lang.StackOverflowError`, which a
`catch` of `StackOverflowError`, `Error` or `Throwable` in the macro body can
handle, instead of aborting the compiler (#1126).
`macroexpand-1` and `macroexpand` are also values in a macro body, for `map`
or `comp`, and the build-time `clojure.walk` has `macroexpand-all` (#1153).
Each shared core macro takes the one step the JVM's macro takes and returns
its form: `and`, `or`, `doto`, `dotimes` and `while` use `clojure.core/let`,
`loop` and `when`, `cond` recurs on `clojure.core/cond`, `if-not` tests
`clojure.core/not`, `when-let` and `when-first` use `when` and `when-let`, and
the conditional threading macros keep the last step as the body; a `let`,
`loop` or `fn` of simple symbols is `let*`, `loop*` or `fn*`. Since #1232,
`case` binds a `G__N` local around the JVM's `case*` table (computed from the
`hashCode` of each constant; a constant whose hash is not reproduced, such as
a ratio, keeps an `=` chain), `letfn` is `letfn*` over named `fn`s,
`(declare a b)` is `(do (def ^{:declared true} a) ...)`, `dotimes` steps with
`unchecked-inc`, and generated locals carry the JVM's names (`G__N`,
`pred__N`, `vec__N`, `stem__N__auto__`). The analyzer then lowers `case*` and
`letfn*` through the shared special-form expansions, splices the top-level
`do` of `declare` and drops its forward declarations, which intern nothing.

## 3. Analyzer

[`clojure-analyzer`](../src/compiler/clojure-analyzer/src/lib.rs):

- splices each top-level `do` into its forms before core-macro expansion, so
  `def`, `defn`, `defprotocol` and `extend-protocol` inside it are top-level
  forms, as on the JVM. A `def` inside a `do` in any other position still
  reports E0100 (#967).
- resolves local slots and direct or transitive lexical captures;
- registers direct `defn` and `defn-` forms in a top-level `let` as namespace
  functions backed by global slots. Each closure is installed at its original
  position in the body and captures the shared lexical bindings (#808).
- lowers the first top-level `defonce` to a global definition and skips its
  initializer if an earlier `def`, `defn`, or `defonce` initialized the same
  namespace binding. This applies to static source initialization (#749).
- consumes top-level `(set! *warn-on-reflection* true)` and the corresponding
  `false` directive before code generation (#754). The native build does not
  issue the JVM compiler's reflection warnings. Elsewhere, and for
  `*unchecked-math*` everywhere, `(set! flag value)` is analyzed as `value`
  (#1001). The top-level forms are analyzed in order with the file's
  `*unchecked-math*` setting: while a truthy top-level assignment is in effect,
  a call of `+ - * inc dec` resolving to the core primitive is analyzed as the
  `unchecked-*` call of the compiled core, after the analyzer's own macros
  expand; `+` as a value stays checked (#1095).
- resolves deftype dot constructors in the current namespace and its imports.
  An imported host class stays available for normal interop lowering (#823).
  Explicit receiver hints resolve immutable public deftype fields in `(.field r)`
  and `(.-field r)`, with one receiver evaluation and a nominal check (#836).
  Explicit type hints on function parameters and sequential local bindings
  resolve the same fields within the binding's scope (#842).
  `instance?` resolves local, imported or qualified deftype classes and tests
  nominal identity (#854).
- Lowers fixed-arity lexical `defmethod` to runtime registration of its
  evaluated key and method closure. Replacing a key releases the previous
  implementation from the method table (#855).
- accepts InputStream, byte array and Object array hints on deftype fields.
  They are stored as ordinary boxed references, as on the JVM (#820).
- stores each deftype field in a slot of the instance, mutable fields included
  ([ADR-0037](adr/0037-deftype-field-slots.md), #1387). A mutable field's method
  binding holds the instance: reads load the slot on demand, and `set!` writes it
  in place. Source closures capture a snapshot of the field value. Compiler-generated
  exception thunks capture the instance so `finally` can observe a write (#761).
- validates fixed, multiple, and variadic arities;
- validates `recur` target, tail position, and arity;
- distinguishes primitives, direct calls, and indirect calls. Local and namespace
  bindings take precedence over core primitives in unqualified calls. An explicit
  `clojure.core/` qualifier still selects the primitive;
- analyzes collection literals and synthesizes closures;
- represents primitive functions when they flow as values;
- records records, protocols, extensions, and multimethod declarations;
- computes conservative summaries for linear top-level parameters;
- promotes fresh, uniquely used vector loop accumulators to transients; and
- rejects forms outside the compiled subset with spanned diagnostics.

Before code generation, the CLI calls `prune_unreachable_functions` on the
`Program` (#662). The pass keeps every function reachable from the top-level
body, which it keeps whole, through direct calls, function references and
closure lambdas. It removes the other compiled-core and user functions, so
`(println 1)` lowers 207 functions instead of 1138. A function registered as a
method, protocol implementation or var stays reachable through the
initializer that installs it. A program that uses `resolve` or `ns-resolve`
keeps every mapped function, because the namespace table holds a getter
closure for each var.

The result is the documented `Program`/`Expr` AST consumed directly by codegen by
default. An optional `clojure-ir` boundary now lowers pure scalar islands, verifies and
optimizes them, and materializes proven constants before direct codegen. It does not
yet lower complete functions or serve as the final Cranelift input. The
interprocedural transform covers
the chained-accumulator pattern in
[ADR-0010](adr/0010-interprocedural-ephemeral-vectors.md). General escape
analysis, tuple out-slots, scalar replacement, and complete function-level IR lowering
remain **Planned** under
[ADR-0014](adr/0014-optional-optimization-ir.md).

## 4. Code generation

[`clojure-codegen`](../src/compiler/clojure-codegen/src/lib.rs) lowers analyzed
functions to Cranelift IR and emits one host object.

- Every function has the `(self, argc, argv)` ABI.
- `loop`/`recur` becomes a branch to the target block.
- Closures carry a code pointer, arity information, and captured `Value`s.
- Higher-order calls use indirect-call signatures.
- Common integer arithmetic and comparisons have guarded fast paths; `=` with a
  fixnum literal operand compares immediate values inline and falls back for
  heap operands that may be numerically equal (#652, ADR-0027). A literal
  equality in an `if` uses the untagged predicate directly.
- Literal keyword lookups use the array-map pointer-equality path directly;
  other receivers retain ordinary `get` semantics, including its default value.
- `quot` and `mod` by positive power-of-two literals guard the dividend and
  lower fixnum division to a biased arithmetic shift or a mask. Other numeric
  representations retain the checked runtime fallback.
- General or invalid cases call checked C ABI slow paths.
- Functions with fixed root slots or an unbalanced heap result own a shadow-stack
  frame; proven balanced zero-slot functions omit it according to
  [ADR-0017](adr/0017-selective-zero-slot-gc-frames.md).
- Heap values live across allocation remain in root slots.
- Immediate-only vector literals use a permanently rooted site cache.
- Other vector literals of at most 32 items, which fit in one tail node, are
  built by one `cljn_vec_of` call over their rooted items; longer literals
  conjoin each item into an empty vector (#654).

`CodegenOptions` independently accepts Cranelift levels `none`, `speed`, and
`speed-and-size`, plus compiler IR modes `none` and experimental `safe`. Both dimensions
default to `none`; benchmark methodology records them explicitly.

## 5. Runtime and link

The fragments in
[`src/compiler/clojure-codegen/runtime/`](../src/compiler/clojure-codegen/runtime/) are
amalgamated in the order documented by
[`runtime_all.c`](../src/compiler/clojure-codegen/runtime/runtime_all.c). The C driver
selected by `CC` (or `cc`) compiles that translation unit and links it with the
Cranelift object. Default non-JVM builds reuse a cached runtime object keyed by
the preprocessed C source (including headers), compiler and assembler identity,
target and optimization flags. A tool's identity is its resolved path and file
stamp (device, inode, size, modification and change times). A manifest keyed
by the raw runtime source records the object key and the stamps of every header
the preprocessor read and every include directory it searched, so a warm build
skips `cc -E` while they are unchanged (#1245). A header added to an existing
subdirectory of an earlier search directory, which would shadow a later one, is
not detected. Entries are published atomically in a private
directory under the user cache (`CLJN_RUNTIME_CACHE_DIR` overrides the location;
an empty value disables reuse). Explicit `CC` overrides, JVM bridge builds and
unavailable cache/toolchain information use the ordinary source compilation.
The default build compiles and caches one object per runtime module of the
program's link plan (#1207) and links only those (#1210). Each module is its own
translation unit: the shared fragments `00_types.c`, `01_abi.c` and
`02_internal.c`, then the module's fragments, under `CLJN_SPLIT_RUNTIME`, which
turns the internal entry points one module uses from another into hidden globals.
A change to one module therefore recompiles that module only. Cached objects are
compiled with `--param=inline-unit-growth=100`, because GCC bounds inlining by the
unit's size and a module unit is smaller than the whole runtime. Concurrent builds
that miss the same object wait on its lock while one of them compiles it. If a
module object cannot be built or linked, the build links the whole runtime's
cached object, then the source.
A module enters the plan only through a runtime symbol that reachable code
imports, so compiled-core code installed at startup must not reach an optional
module for a program that does not use it (#1212, #1277). The startup hooks name
classes without `.getName`, and the date print-methods are registered by the
first GregorianCalendar or Timestamp constructor. The CLI suite bounds the size
of `(println (+ 20 22))` and checks that it has no regex, network or core.async
symbols.
On Linux, Cranelift emits each function and data object in a separate section.
The default native linker discards sections unreachable from the executable
entry and its relocations; referenced callable values, Vars and runtime symbols
remain linked. Custom CC and JVM builds retain ordinary linking. The release
compiler disables Cranelift's IR verifier; debug builds and their tests keep
it (#1245).
[`runtime.c`](../src/compiler/clojure-codegen/runtime.c) exposes the same
amalgamation to direct C runtime tests.

The runtime implements:

- tagged values and the uniform call ABI;
- precise mark-sweep collection with a shadow stack;
- closures, arity checks, `apply`, and protocol dispatch;
- strings, printing, and structural equality;
- persistent and transient collections, records, and sorted collections;
- exceptions, multimethods, and fatal runtime checks;
- dynamic I/O, string/file readers and writers, byte arrays, filesystem
  operations, command arguments, file metadata, and runtime form reading; and
- permanent roots for cached constants.

`ABI:` and `GC:` comments in the Rust codegen and C fragments are the
authoritative cross-language contracts. Default executables contain no JVM or
`.class` bytecode; JVM interop builds use the explicit bridge contract.

## 6. Compiled core

Before user code, the CLI loads
[`core_compiled.clj`](../src/compiler/clojure-native-cli/src/core_compiled.clj).
Its documented functions use the subset accepted by this pipeline. Lazy
sequence combinators realize one cell at a time and cache successful results;
other transforms follow their documented eager semantics. Native intrinsics
for `seq` and `zero?` preserve the compiled-core functions when used as
values or shadowed by user bindings.

## 7. Diagnostics and failure boundaries

The reader and analyzer use source spans to render file, line, and display
column through
[`clojure-diagnostics`](../src/compiler/clojure-diagnostics/src/lib.rs). Build errors
include malformed forms, unavailable symbols or primitives, invalid `recur`,
and host linker failures. CLI-visible messages remain Portuguese.

Explicitly thrown values cross native `try`/`catch`/`finally`. Several runtime
type, arity, arithmetic, and bounds violations still use fatal process errors.
Typed catch hierarchies, source stack traces, and conversion of all fatal
runtime checks into catchable values are **Planned**; see
[`RUNTIME_SPEC.md`](RUNTIME_SPEC.md#erros).

## Planned evolution

1. Extend the optional verified scalar IR from
   [`OPTIMIZATION_IR_SPEC.md`](OPTIMIZATION_IR_SPEC.md) to complete function CFGs.
2. Lower verified IR directly to Cranelift and consume its root plan at safepoints.
3. Specialize internal values, root state, and closed direct calls according to
   [ADR-0015](adr/0015-internal-value-root-and-abi-specialization.md).
4. Promote compiler-owned passes only after their blocking Cormen non-regression gate.
5. Extend escape and uniqueness analysis beyond current vector patterns.
6. Execute user macros deterministically through the bootstrap path.

Documentation requirements for every stage are defined in
[`DOCUMENTATION_STYLE.md`](../.claude/skills/compiler-documentation/references/DOCUMENTATION_STYLE.md), and the delivery baseline is
recorded in
[`COMPILER_DOCUMENTATION_PLAN.md`](COMPILER_DOCUMENTATION_PLAN.md).
