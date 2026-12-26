# Escopo da biblioteca padrão

O projeto mantém primitivas próximas da representação nativa e escreve funções
deriváveis no subconjunto Clojure compilável. Esta página distingue a biblioteca que
entra hoje em `clojure-native build` do alvo de compatibilidade.

## Categorias

- **P — Forma/primitiva de compilador:** reconhecida pelo analyzer/codegen.
- **R — Runtime C:** toca representação, GC, coleções ou IO.
- **C — Core em Clojure:** definido em `src/compiler/clojure-native-cli/src/core_compiled.clj`.
- **M — Macro conhecida:** expandida antes da análise.
- **A — Adiada:** planejada, não executável.
- **X — Incompatível:** dependente da JVM.

## Snapshot executável

### Formas, primitivas e macros

| Grupo | Itens atuais |
| --- | --- |
| Controle | `if`, `do`, `let`, `loop`, `recur`, `fn`, `defn`, `throw`, `try`/`catch`/`finally`; sequential and associative destructuring in `let`/`loop`/`fn`/`defn` (issues #210/#211) |
| Aritmética | `+`, `-`, `*`, `quot`, `mod`, `inc`, `dec` |
| Comparação/predicados | `=`, `==` (#801, exact integer and mixed double comparison), `<`, `<=`, `>`, `>=`, `not`, `not=` (#257), `some?` (#261), `boolean`, `boolean?`, `simple-keyword?` (#278), `ident?`, `simple-ident?`, `qualified-ident?`, `simple-symbol?`, `qualified-symbol?`, `qualified-keyword?` (#295), `fn?`, `sorted?`, `satisfies?` (#290), `set?`, `list?` (#308), `record?` (#313), `nil?`, `empty?`, `symbol?` |
| Sequências | `cons`, `first`, `rest`, `count`, `list`; `seq`, `seq?`, `sequential?`, `vec`, `sort`, `sort-by`, `list*`, `flatten`, `interpose` (with its transducer) and `run!` (#1350), `partition`, `juxt`, `fnil`, `partial` (#225); `subvec`, `map-indexed` (#261); `reduced`, `reduced?`, `unreduced` (#265), `ensure-reduced` (#807), with `reduced` returning a `clojure.lang.Reduced` value that `deref` unwraps (#877); `map`/`mapv` over several collections (#258); `next`, `keep`, `drop-last`, `drop-while`, `distinct`, `constantly`, `every-pred` (#277); `butlast`, `partition-by` (#313); `take-while`, `split-with`, `interleave` and `some-fn` with the JVM's argument order and falsey result (#394); `lazy-seq` memoizes its body on demand, with incremental traversal by `seq`, `first`, `rest`, `next`, `nth` and `empty?` (#812); `iterate` memoizes successors and `take`, `take-while`, and `drop-while` retain delayed traversal for LazySeq and Iterate (#814); zero-argument `range` and `repeatedly` produce values incrementally (#826); `ffirst`, `find`, `distinct?`, `not-empty`, `nthrest`, `nthnext`, `nnext` (#1128), `split-at` and `trampoline`, and the lazy `cycle`, `reductions`, `keep-indexed`, `partition-all`, `tree-seq` and `dedupe` (with its transducer) (#998) |; `counted?` (vectors, maps, sets and lists, though a realized cons seq is counted and a `range` is not) and `bounded-count` (#1347)
| Coleções | `get` (arities 2 and 3 with not-found, issue #211), `get-in`, `assoc-in`, `update`, `update-in`, `merge`, `select-keys`, `zipmap`, `reduce-kv`, `group-by` (#224), `frequencies` (#989), `enumeration-seq` over a `StringTokenizer`, its first element read at creation and the rest on demand (#976), `merge-with`, `number?`, `true?`, `false?` (#394), `nth`, `assoc`, `dissoc`, `contains?`, `keys`, `vals`, `conj` (onto a map it also takes a map, nil or a sequence of entries, as `APersistentMap.cons`; natively entries are vectors, so a sequence of pair vectors is accepted where the JVM throws ClassCastException, #957), `transient`, `persistent!`, `conj!`, `assoc!`, `dissoc!`; native `object-array`, `to-array`, `aget`, `aset`, and `alength` for Object[] (#818), and `aclone` of a byte array or native Object[] (#999); `long-array` builds a native long[] that the same functions, `aset` with a Long or Byte, and the sequence functions read (#1092); in `clojure-native run` and macro bodies, `aset`, `aclone`, `amap` and `areduce` change these arrays in place too, and `byte-array` builds a byte array of signed bytes, where `byte` and `unchecked-byte` give Longs, as the interpreter has no Byte values (#1312); `char-array` and `short-array` build native char[] and short[] that the same functions read in both engines, `aset` storing a char or an integer that fits a short, `float` returns the double of its argument and throws for one out of the float range, the casts `booleans`, `chars`, `doubles`, `floats`, `ints`, `longs` and `shorts` return their argument unchecked, `Class/forName` finds the array classes by binary name (`[J`), and `class` of a byte array is `[B` (#1355); `short` returns a Long in the short range (`Value out of range for short` otherwise), and `.getChars`, `(String. chars)` and `(String. chars offset count)` read and fill char arrays (#1313) |
| Strings/IO | `str`, `print`, `println`; `symbol`, `name`, `namespace` (#214); `subs`, `keyword` (#229); `pr-str` (#282); `print-str`, `println-str` (#1076); `prn-str`, `printf` (#1219); readable `pr`/`prn`/`pr-str` with quoted, escaped strings and named characters at every level, raw `print`/`println`, and `str` raw at the top level but readable inside collections (#350); `format` subset, with explicit argument indexes and `%t` date conversions (#900), `*print-length*`, `*print-level*` (#293); `*print-readably*` (true), `*print-dup*` and `*print-meta*` (false), bindable but not consulted by the native printer (#1350); `*read-eval*`, true at the root, bindable but not consulted: the runtime reader always rejects `#=` (#990); `*assert*`, true at the root, bindable but not consulted: compiled `assert` forms always check (#1300); `*print-namespace-maps*`, true by default, lifting a shared key namespace to `#:ns{...}` (#642); `gensym` (#290); `resolve`, `requiring-resolve`, `find-ns`, `ns-name`, `*ns*` (#266/#281), with Namespace objects, `the-ns` and `ns-aliases` (#901); `ns-interns`, `ns-publics`, `ns-refers`, `ns-map`, `class?` and `coll?` (#902); `ns-resolve`, `empty` (#308); `print-method` (#391): a multimethod on `class` that pr/prn/print/println/pr-str call for every record and host object, also inside collections and `str` collections; `str` of a record or host object at the top level uses its native text, as the JVM calls toString, so a print-method may call `str` on its own value (#931), with `.write` on the `java.io.Writer` and the native form as `:default`; other values never reach it; `print-dup` (#894): a multimethod on `class` whose `:default` writes maps and sorted sets as `#=(Class/create ...)`, Bytes as `#=(java.lang.Byte. "n")` and other values as `pr`; `pr` does not consult `*print-dup*` |
| Funções | closures, aridades múltiplas/variádicas e `apply`; `memoize` (#280) |
| Referências | `atom`, `deref`/`@`, `reset!`, `swap!`, `compare-and-set!`, `volatile!`, `vreset!`, `vswap!`, `delay`, `force`, `realized?` (#280/#43/#44); single-threaded, no validators; `swap-vals!`, `reset-vals!`, `add-watch` and `remove-watch` on atoms (#1129), with watches called as `(f key ref old new)` after every successful update in the native map's order, and `ex-info` `{:kind :unsupported}` for watches on other references; `(atom x :meta m)`, `meta`, `reset-meta!` and `alter-meta!` on atoms (#903), with ClassCastException for a value that is not a reference and `ex-info` `{:kind :unsupported}` for a Var, whose metadata is not native (#920) |
| Macros conhecidas | `when`, `when-not`, `if-not`, `cond`, `and`, `or`, `->`, `->>`, `when-let`, `if-let`, `when-some`, `if-some`, `cond->`, `cond->>`, `some->`, `some->>`, `condp`, `declare` (#226), `assert` (#270), `comment` (#276), `case` (#228), `for`, `doseq` (#227), `as->`, `when-first`, `lazy-cat`, `time`, `memfn`, `with-redefs` (over `with-redefs-fn`, not for `defn` Vars), `locking`, `areduce` and `amap` (#999); user `defmacro` in the same namespace (#212) and across required namespaces (#213) |
| Tipos/dispatch | `defrecord` (with `->Name`, and `map->Name` when referenced, #313), `defprotocol`, `extend-type`, `extend-protocol`, `defmulti`, `defmethod`; `type` (#313: a record's type is the value its name evaluates to; other types are JVM class-name symbols, see its docstring; maps and sets name their concrete classes, such as `PersistentArrayMap`, #417); `instance?` with a class known at run time accepts its JVM superclasses and interfaces (#417) |

Isso não implica todas as aridades e coerções de Clojure/JVM. O contrato exato é dado
pelos casos `active` e `xfail` da suíte de conformidade.

Top-level `extend-protocol` supports the existing single-arity protocol subset,
including literal `nil`, through `extend-type`. Dynamic extension and qualified
protocol identity remain unsupported; see [RUNTIME_SPEC](RUNTIME_SPEC.md#protocolos-e-records).

### `clojure.core` compilado

O arquivo de bootstrap define 30 funções:

| Família | Funções |
| --- | --- |
| Numéricas | `zero?`, `pos?`, `neg?`, `even?`, `odd?`, `max`, `min`, `max-key`, `min-key` (#1076) |
| Transformação | `map`, `filter`, `remove`, `mapv`, `mapcat` |
| Redução/construção | `reduce`, `into`, `count-if` |
| Sequência | `reverse`, `rseq` (eager on vectors, sorted maps and sorted sets, #849), `take`, `drop`, `range`, `second`, `last`, `concat` |
| Predicados/HOF | `every?`, `some`, `comp`, `identity`, `special-symbol?` (#852) |
| Exceptions | `ex-info`, `ex-data`, `ex-message`; `Throwable->map` with an empty `:trace` and no `:at` (#1219); `.getStackTrace` is an empty Object[] for a Throwable and holds the first two frames for a Thread (#1292), and `.setStackTrace` discards its frames (#1230) |
| Runtime reader | `read`; `reader-conditional` and `reader-conditional?` for printable values with `:form` and `:splicing?` lookup (#851) |
| Regex (ADR-0022, #371/#372) | `re-pattern`, `re-matches`, `re-find` (pattern and string; no Matcher arity), `re-seq` (eager); `#"…"` literals and run-time patterns as `java.util.regex.Pattern` values in a closed dialect, checked at build time (E0150/E0151) or throwing PatternSyntaxException; `Pattern/compile` (1 arity), `Pattern/quote`, `.pattern`; `re-matcher`, `re-groups` and Matcher objects are outside |

Compiled core also supports `complement` for variadic predicate negation and
eager `take-nth` for finite collections. `take-nth` accepts a positive integer
step and a collection (#748). Eager `mapcat` accepts one or more collections
and stops at the shortest (#750).

`bit-and` folds two or more integers with two's-complement AND, eagerly, and
widens Bytes to Longs; a non-integer operand throws IllegalArgumentException
(#859). `bit-or`, `bit-xor` and `bit-and-not` fold the same way, and
`bit-not`, `bit-shift-left`, `bit-shift-right`, `unsigned-bit-shift-right`,
`bit-test`, `bit-set`, `bit-clear` and `bit-flip` complete the set (#890). All
of them work on the full 64-bit Long range (ADR-0026), and a shift distance or
bit index keeps only its low six bits, as on the JVM, so a shift by 64 is a
shift by 0. A double or BigInt operand throws IllegalArgumentException.

`long`, `int`, `unchecked-long` and `unchecked-int` follow `clojure.lang.RT`
(#890). `long` truncates a double, Ratio or BigDecimal toward zero, gives 0 for
NaN and throws IllegalArgumentException `Value out of range for long: ...`
outside the 64-bit range. `int` also throws ArithmeticException `integer
overflow` outside the 32-bit range and returns a Long, where the JVM returns an
Integer; a double literal outside that range throws ArithmeticException instead
of the JVM's compile-time IllegalArgumentException. The unchecked casts keep
the low 64 or 32 bits of an integer and saturate a double.

`unchecked-add`, `unchecked-subtract`, `unchecked-multiply`, `unchecked-inc`,
`unchecked-dec` and `unchecked-negate` wrap two Longs (or Bytes) around 64 bits
instead of throwing `long overflow`; any other number computes as `+ - *` do,
and a non-number throws their ClassCastException (#1076). Of the `-int`
variants, only `unchecked-inc-int`, the step of `areduce`, is implemented: it
coerces with `int`, wraps at the int range and returns a Long (#1251). `max-key` and `min-key` return the last of the tied
arguments, as the JVM 1.12 does.

`completing` turns a two-argument function into a reducing function with a
completion arity (#878). `transduce` folds a collection through a transducer and
calls its completion once, also after an early `reduced` stop (#879).
`(map f)` and `(filter pred)` return transducers (#880); the step arities of
the `map` transducer accept several inputs.
`(take n)`, `(drop n)`, `(remove pred)` and `(keep f)` return transducers; the
`take` and `drop` counts start afresh for each reducing function (#881).

Persistent vectors support `meta`, `with-meta` and `vary-meta` (#857), as do maps,
records (#962) and symbols (#987).
Non-empty lists and cons cells carry metadata too (#978): the copy shares the rest
of the list, and `=`, hashing and printing ignore the metadata. Unlike the JVM,
`conj` onto a list with metadata returns a list without it, and the empty list
returns unchanged from `with-meta`.
Hash and sorted sets carry metadata (#1101), and `conj` and `into` keep it. A set
of at most eight items becomes a hash set when it receives metadata. A non-empty
lazy seq, iterate or repeat realizes its first item and becomes a cons cell with
the metadata over its unrealized rest; an empty lazy seq returns unchanged.
`disj` keeps the set's kind, sort order and metadata (#1074); it rebuilds the
set, O(n) where the JVM is O(log n).
Their metadata survives `conj`, `assoc`, `pop` and `empty`, with no effect on
equality or hashing. Vector literals evaluate explicit metadata in lexical
scope, while quoted vectors keep it as data. Transients discard metadata.

Hash sets and hash maps iterate, print and seq in the JVM's order (#1112):
the PersistentHashMap trie of Clojure's hasheq, read by 5-bit chunks from the
lowest, with nil first and keys of equal hash in insertion order. Every set
follows it, including literals and sets of at most eight members; a map is an
array map in insertion order up to eight entries and a hash map past them, or
whatever its size when `hash-map` builds it. `dissoc` keeps a hash map one,
O(log n) as on the JVM. BigDecimals place by the JVM hash since #1201.
Collections and host objects as members or keys share fallback hashes, so
their relative order can differ from the JVM's; `array-map` past eight pairs gives a hash map, where the JVM keeps an
array map.

Array, hash and sorted maps and records support the same three functions (#962).
`assoc`, `dissoc`, `conj`, `merge`, `update`, `into` and `empty` keep a map's
metadata, also across the promotion to a hash map, and a record's
metadata survives field updates. Map literals evaluate explicit metadata like
vector literals, and quoted maps keep it as data. Metadata never affects
equality or hashing. Unlike the JVM, a transient of a map keeps the map's
metadata through `persistent!`.

Active function-level conformance cases define supported arities, normal behavior,
boundaries and errors; they do not imply complete JVM API parity.

### Namespaces

| Namespace | Estado no caminho compilado | Conformidade |
| --- | --- | --- |
| `clojure.core` | subconjunto acima, pré-carregado em `build` | ativo |
| `clojure.string` | compiler-owned subset (#230): `join`, `starts-with?`, `ends-with?`, `includes?`, `index-of`, `blank?`, `replace` (strings/chars), `upper-case`, `lower-case`, `trim`, `triml`, `trimr`; `split-lines`, `last-index-of`, `capitalize` (#279); `escape` with a map or a function of the character (#1128); with a Pattern (#372): `split` (2 and 3 arities, Java's limit and trailing rules), `replace` and `replace-first` (Java replacement strings with `$n`/`\`, or a function of the groups), and literal `replace-first`; `trim-newline` (#1229); ASCII case and whitespace, UTF-16 indices | active (15) |
| `clojure.java.shell` | `sh` with `:in` (string), `:dir`, `:env` and UTF-8 output over the `__cljn-process-run` runtime primitive (`runtime/170_process.c`); a program that cannot start throws IOException `Cannot run program ...`; other `:in` types and encodings throw `:unsupported`; no `*sh-dir*`, `*sh-env*`, `with-sh-dir` or `with-sh-env` (#993) | active (1) |
| `clojure.java.io` | native File objects from `as-file` and UTF-8/truncating `writer` over `cljn.io` for File or path inputs (#455); native `file` and UTF-8 `reader` for files, paths and input streams (#832); existing writers retain identity; options throw `:unsupported` (#232); `resource` finds UTF-8 files embedded from `build --resource-path` roots as `java.net.URL` objects that `slurp` reads, or nil (#409); no classpath | active (7) |
| `clojure.set` | compiler-owned subset (#231): `union`, `intersection`, `difference`, `subset?`, `superset?`, `map-invert`; results of `intersection`/`difference` are unsorted | active (6) |
| `clojure.pprint` | compiler-owned subset (#243): `pprint` (optional writer), `simple-dispatch` (since #1349 a multimethod on `class`, whose `:default` method is the single-line `pr` and to which programs add methods, with a public `write-out` for nested values; outside a session `write-out` prints to `*out*`, where the JVM throws), `write` with `:stream`/`:dispatch`; since #1315 `*print-pprint-dispatch*`, `with-pprint-dispatch` and `formatter-out` with `~w`, `~_`/`~:_`/`~@_`/`~:@_`, `~^`, `~%`, `~~`, `~{…~}`/`~@{…~}` and the logical block `~<…~;…~;…~:>`, laid out at the 72-column `*print-right-margin*` (miser width 40) by a port of the JVM's pretty-writer, in both engines; `simple-dispatch` keeps the single-line `pr` output, other directives throw `{:kind :unsupported}`, `:length`/`:level` ignored | active (8) |
| `clojure.zip` | compiler-owned, complete (#1216): `zipper`, `seq-zip`, `vector-zip`, `xml-zip`, navigation (`down`, `up`, `left`, `right`, `leftmost`, `rightmost`, `root`, `next`, `prev`, `end?`), queries (`node`, `branch?`, `children`, `make-node`, `path`, `lefts`, `rights`) and edits (`replace`, `edit`, `insert-left`, `insert-right`, `insert-child`, `append-child`, `remove`), with the JVM's location layout; not available inside macro bodies | active (1) |
| `clojure.data` | compiler-owned, complete (#1218): `diff` over atoms, sets, maps, records, sequentials and nested values with the JVM's `[only-a only-b both]` results; the equality partition is fixed, not the extensible `EqualityPartition`/`Diff` protocols | active (1) |
| `clojure.core.reducers` | compiler-owned (#1217): `reduce`, `reducer`, `folder`, `map`, `mapcat`, `filter`, `remove`, `flatten`, `take-while`, `take`, `drop` (curried arities too), `fold`, `foldcat`, `cat`, `append!`, `monoid` and the `CollFold` protocol; `fold` is sequential (no fork/join, #56) and `cat`/`foldcat` build vectors | active (1) |
| `clojure.core.rrb-vector` | compiler-owned (#1302): `catvec`, `subvec`, `vector`, `vec` and `vector-of` of core.rrb-vector 0.1.2 over native persistent vectors, embedded in place of the library's source, which needs the JVM vector internals; `catvec` and `subvec` copy, in linear time, where the JVM's take logarithmic time, and `vector-of` does not coerce its items to the primitive type | active (1) |
| `clojure.java.browse` | compiler-owned (#1229): `browse-url` runs the opener of `*open-url-script*` (resolved once: `/usr/bin/open` on macOS, `xdg-open` elsewhere) through `clojure.java.shell` and waits for it; no `java.awt.Desktop` or Swing fallback | active (1) |
| `clojure.stacktrace` | compiler-owned (#1219): `root-cause`, `print-trace-element`, `print-throwable`, `print-stack-trace`, `print-cause-trace`; native traces print ` at [empty stack trace]`; no `e` | active (1) |
| `clojure.main` | compiler-owned error-reporting subset (#1219): `demunge`, `root-cause`, `stack-element-str`, `ex-triage`, `ex-str`, `err->msg`, `repl-caught`; spec explanations print as maps; no REPL, `main` or `load-script` | active (1) |
| `clojure.repl` | compiler-owned subset (#1219): `demunge`, `root-cause`, `stack-element-str`, `pst` (no frames, no `*e`), `dir-fn`, `dir`, `doc` over Var metadata, which native Vars do not carry yet (#920); no `apropos`, `find-doc` or `source` | active (1) |
| `clojure.walk` | compiler-owned subset (#262): `walk`, `postwalk`, `prewalk`, `postwalk-replace`, `prewalk-replace`, `stringify-keys` over records (#313, keeping their type), maps, vectors, lists and seqs; sets are leaves; `keywordize-keys` waits for `keyword` (#229) | active (4) / pending (`macroexpand-all`; the build-time `clojure.walk` of macro bodies has it, #1153) |
| `clojure.core.async` / `clojure.core.async.impl.protocols` | compiler-owned single-threaded subset (ADR-0023, #369): `chan` (unbuffered or fixed size), `put!`, `take!`, `close!`, `<!!`/`>!!` (run the dispatch queue; deadlock throws IllegalStateException), `go` rewritten at build time with `<!`/`>!` in `do`, `if`, `let`, `loop`, call operands and collection literals (elsewhere E0100); `ReadPort`/`WritePort` for `instance?`; queued work runs at program exit; no threads, `alts!`, `timeout`, buffers or transducers; dynamic bindings not captured (#390) | active (1) |
| `clojure.core.protocols` | compiler-owned (#1133): `CollReduce`/`coll-reduce`, `InternalReduce`/`internal-reduce`, `IKVReduce`/`kv-reduce`, `Datafiable`/`datafy` and `Navigable`/`nav`, extended to nil and every native value; once loaded, `reduce`, `reduce-kv`, `transduce` and `into` fold a host object, such as a deftype extending `CollReduce` or `IKVReduce`, through the protocol, while native collections, seqs and records fold natively; no metadata extension, no `seq-reduce`/`iter-reduce` helpers | active (`c.clojure_core_protocols.reduce_protocols`) |
| `clojure.edn` | bundled native `read` / `read-string` subset | active and remaining gaps |
| `cljn.io` / `cljn.process` | bundled native I/O and process-context slices | active and remaining gaps |
| `cljn.http.*` / `cljn.pedestal.*` | bundled native HTTP, routing and synchronous service | active and planned expansion |
| `clojure.test` | compiler-owned subset (#1065): `deftest`, `deftest-`, `with-test`, `testing`, `is` (predicate calls, `thrown?`, `thrown-with-msg?`, optional message), `are` (#1066), `use-fixtures` (`:once`, `:each`), `compose-fixtures`, `join-fixtures` (#1067), the `report` multimethod with `do-report`, `inc-report-counter`, `testing-vars-str`, `testing-contexts-str`, `with-test-out`, `*test-out*` and `*initial-report-counters*` (#1068), `test-var`, `test-vars`, `test-ns`, `run-tests`, `run-all-tests`, `successful?`; the JVM's console report and summary map; tests in a registry rather than Var `:test` metadata (#920), run in definition order; a `def`/`defn` whose name has `:test` metadata, written directly or by a macro such as test.check's `defspec`, registers that test (#1093); ERROR without stack frames; `(run-tests)` runs the namespaces that registered tests; `use-fixtures` is a macro bound to the namespace it expands in; namespace reports carry the namespace symbol; `assert-expr` dispatches at expansion time, and a `defmethod` of it in a namespace that requires `clojure.test` serves the later `is` forms (#1091) | active (13) |
| `clojure.instant` | compiler-owned copy of the pinned source (#1354): `parse-timestamp`, `validated`, `read-instant-date`, `read-instant-calendar` and `read-instant-timestamp` over the emulated GregorianCalendar, TimeZone, Date and Timestamp (#897); no print-method or print-dup methods, since both engines already print a Date or Timestamp as `#inst` (#1280) | active (`c.clojure_instant.read_instant`) |
| `clojure.template` | compiler-owned (#1066): `apply-template` and `do-template`, substituting symbols through lists, seqs, vectors, maps and sets | active (via `c.clojure_test.are`) |

As pastas pending tornam o escopo futuro auditável, mas não contam como suporte.

The I/O inventory includes active `clojure.core`, `clojure.edn`, `cljn.io` and
`cljn.process` slices. Remaining API/options/errors stay `xfail` or `pending` under
[IO_SPEC](IO_SPEC.md). O runtime possuir uma primitiva não promove,
por si só, a API pública correspondente.

## Alvo progressivo

O objetivo é mover para Clojure tudo que possa ser expresso eficientemente sobre as
primitivas e manter no runtime apenas operações que dependem da representação:

1. ampliar `clojure.core` com seqs, predicados, composição e coleções;
2. introduzir namespaces e carregamento AOT multi-arquivo;
3. ativar `clojure.string`, `clojure.set`, `clojure.walk`, `clojure.edn` e um
   `clojure.test` mínimo;
4. adicionar lazy seqs, exceções tipadas, metadata e estado;
5. avaliar bibliotecas puras dos níveis D–E.

Funções dependentes da JVM (`proxy`, `gen-class`, `bean` e interop Java) permanecem
fora do runtime nativo.

## Recursos ainda não entregues

- `/` com ratios, `rem` de doubles, bignums e BigDecimal;
- Typed exception hierarchies, multiple catches and general fatal-fault conversion;
- `defmacro` de usuário, syntax-quote executável e `macroexpand`;
- Chunked sequences and most lazy combinators. `lazy-seq` realizes one cell
  at a time (#812), and `(repeat x)` is consumed incrementally (#415);
- atoms, delays e futures concorrentes (o `future` nativo roda na thread chamadora, #432);
- `deftype`, `reify` e hierarquias de multimétodos;
- `disj!`, `pop!`, edit tokens e invalidação completa de transients;
- require dinâmico, classpath/JAR e bibliotecas JVM.
- APIs públicas completas de `clojure.edn`, `cljn.io` e `cljn.process`, além dos
  contratos restantes de lifecycle/erro (ver [IO_SPEC](IO_SPEC.md)).

Uma função só deve sair desta lista quando houver implementação e caso de conformidade
ativo.
