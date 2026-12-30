# Runtime nativo

Este documento separa o runtime executável atual do modelo de longo prazo. No caminho
compilado, o runtime é C embutido em `clojure-codegen` e exposto ao objeto Cranelift por
ABI C. Os crates Rust `clojure-value` e `clojure-interp` mantêm a representação do
interpretador de bootstrap; eles não são a representação ABI do executável nativo.

Os subsistemas C ficam em arquivos separados sob `clojure-codegen/runtime/`, concatenados
na ordem declarada pelo codegen. O build padrão compila cada módulo do runtime como unidade
de tradução própria e liga só os módulos do plano de link (#1210); `CC` explícito, a ponte
JVM e o fallback compilam uma única unidade. O modelo de módulos e o gate de promoção estão
em [ARCHITECTURE](ARCHITECTURE.md#módulos-do-runtime). `clojure-codegen/runtime.c`
permanece como entrada compatível para ferramentas C diretas.

## Representação atual

The entry points and data objects that generated code imports are rows of
`runtime/abi.tsv` (#1209), with their C types, in declaration order. `make
runtime-abi` generates their prototypes into `runtime/01_abi.c`, which the C compiler
checks against each definition; `clojure-codegen` declares its Cranelift imports from
the same table. A signature that changes on one side only fails to compile. The fifth
column states each function's GC effect (#1263): `alloc` when the function can reach
`obj_alloc` or `gc_collect` in the runtime's call graph, or makes an indirect call,
and `noalloc` otherwise. `make runtime-abi-gc` derives the column from the relocations
of the runtime compiled with one section per function; `make runtime-abi` and `make
runtime-inventory-check` fail when the table disagrees with the graph. Codegen reads
the effect to assert that the calls it emits with unrooted live values are `noalloc`.
The sixth column states the call effects (#502): the subset of `throw,io,state`, in
that order, that a call can raise, perform, or touch, or `none`. The same command
derives it from the same graph, and the optimization IR requires each call to declare
at least these effects ([OPTIMIZATION_IR_SPEC §6.3](OPTIMIZATION_IR_SPEC.md)).

O tipo ABI `Value` é uma palavra do tamanho de ponteiro (`intptr_t`):

- fixnums são inteiros tagueados;
- `nil`, `false`, `true` e a lista vazia usam valores imediatos reservados;
- characters are immediates with low bits `100` and the code point above them;
- Bytes (`java.lang.Byte`, #461) are immediates with low bits `1110`, the octet of
  the value's two's complement in bits 4..11 and every other bit zero. Generated fast
  paths test the fixnum bit only, so a Byte always reaches the runtime slow path, which
  widens it to the fixnum of the same value for arithmetic, comparison, `=`, `hash`,
  `compare` and printing; `cljn_type_key` gives it the dispatch key 1019;
- strings, keywords, cons cells, funções, vetores, mapas, sets, records e nós internos
  são ponteiros para objetos com cabeçalho de GC.

O intervalo seguro do fixnum é `[-2^62, 2^62 - 1]` nas plataformas de 64 bits atuais.
Fast paths gerados validam tag e overflow antes de devolver o valor retagueado; tipos
inválidos e overflow seguem para o slow path do runtime.

Integers outside the fixnum range are `T_LONG` heap boxes holding an `int64_t`
([ADR-0026](adr/0026-boxed-64-bit-longs.md), #887). `num_long` (`20_values_and_functions.c`)
is their only constructor and returns a fixnum whenever the value fits, so a box never
equals a fixnum. `=`, `hash`, `compare`, printing, `cljn_type_key` (the Long key 1000)
and `integer?` treat a box as the Long of the same value. Compiled code builds a
literal outside the fixnum range with `cljn_long_from_halves` from its two 32-bit
halves (#888), and the runtime reader returns boxes for such integers. The slow
paths of `+ - * inc dec quot mod` compute on `int64_t`, return a box past the fixnum
range and throw the catchable `java.lang.ArithmeticException` "long overflow" past
2^63 (#889); generated fast paths are unchanged.

O caminho compilado representa `f64` como objeto `Float` boxeado e executa aritmética
mista fixnum/float.
Doubles have two fast paths (#1181):

- `cljn_add`, `cljn_sub`, `cljn_mul`, `cljn_div`, `cljn_lt`, `cljn_le`, `cljn_gt` and
  `cljn_ge` first test for a pair of fixnums or `Float`s that are not two fixnums, and
  then compute in C on the two doubles, before the exact dispatch;
- where an operand may be a boxed number, the generated `+`, `-`, `*`, `/`, `<`, `<=`,
  `>` and `>=` do the same inline after a failed fixnum guard, and box the result
  inline. In the IR, a value may be a boxed number when it is a heap constant, the
  result of an operation on one, or a block parameter that receives one; on the direct
  path, when an operand is a double literal. Everywhere else the code is unchanged,
  since an inline path in fixnum code costs fast-path instructions through register
  allocation.

Two fixnums (an overflow or an exact `/`), any other operand and a double divisor of
zero keep the general path, so results, `-0.0`, NaN, infinities and exceptions are
unchanged. `=` keeps its call: `(= 1 1.0)` is false.

`java.lang.Math` statics (#996) reach `cljn_math` (`82_math.c`) through the internal
`__cljn-math`: one libm operation over the double values of two numbers, with Java's
results for NaN, the infinities and -0.0 (`max`/`min`, `signum`, `abs`), `round` to a
Long and `getExponent` to an integer. `Math/random` is a splitmix64 sequence seeded by
the clock and process id, not the JVM's.
`System/exit`, `Thread/sleep` (#606), `System/nanoTime` (#999) and
`System/currentTimeMillis` (#606) reach `cljn_process_control` (`170_process.c`)
through `__cljn-process-control`: exit flushes stdout and stderr and calls `exit`
without unwinding, so no `finally` runs; sleep waits with `poll(2)` in whole
milliseconds; the clocks read the C11 calendar clock (`timespec_get`), since
strict C11 hides the monotonic `clock_gettime`.

`cljn_math` is the runtime's only libm client. Code generation records the
runtime symbols each program imports, and `runtime_modules::link_plan` maps them
to the runtime modules of `config/runtime-inventory.tsv` and their platform
libraries (#1207). The default Linux link passes only those libraries, so it adds
`-lm` only for a program that imports the math module; custom `CC`, JVM and
non-Linux builds keep the whole runtime and always add `-lm`.

**`T_BIGINT`** ([ADR-0027](adr/0027-numeric-tower.md), #909) holds
arbitrary-precision integers for both `clojure.lang.BigInt` and
`java.math.BigInteger`:

- **Layout and code:** a sign, a flavor byte and inline 32-bit limbs, in
  `25_bigint.c`, with no new dependency.
- **Construction:** the internal `__cljn-bigint-parse` (`cljn_bigint_parse`)
  builds them from text in radix 2 to 36.
- **No normalization:** unlike `T_LONG`, a BigInt is never normalized, so `2N`
  keeps its class.
- **Equality, hashing, ordering and printing:**
  - `=`, `hash` and `compare` treat it as the integer of the same value;
  - `pr` appends `N` for `clojure.lang.BigInt`;
  - `class` names either class (dispatch keys 1021 and 1022).
- **Arithmetic:**
  - `+ - * inc dec quot mod rem` with a BigInt operand return a
    `clojure.lang.BigInt`;
  - `quot` and `mod` use Knuth's algorithm D in `26_bigint_division.c`;
  - a zero divisor with a BigInt operand throws the catchable
    ArithmeticException "Divide by zero";
  - Long operands keep the "long overflow" contract.
- **Conversions and promotion** (`27_bigint_conversion.c`, #911):
  - a BigInt becomes the nearest double, ties to even, as
    `BigInteger.doubleValue`, for contagion with doubles, comparisons and
    `double`;
  - `long` of a BigInt outside the Long range throws IllegalArgumentException;
  - `/` of integers returns the exact quotient, a BigInt when either operand
    is one;
  - `__cljn-promoting-arith` (`cljn_promoting_arith`) backs `+' -' *'`,
    promoting only a Long result that would overflow;
  - `__cljn-double-to-integer` (`cljn_double_to_integer`) truncates a double
    read from its shortest decimal digits, for `bigint` and `biginteger`.
- **Text:** `__cljn-integer-to-string` (`cljn_integer_to_string`) writes any
  integer in radix 2 to 36.
- **Generated `=`:** compared with a fixnum literal, a heap operand goes to
  `cljn_eq`.
- **Planned:** BigDecimal, literals and the emulated `BigInteger` methods
  (#913–#917).

**`T_RATIO`** ([ADR-0027](adr/0027-numeric-tower.md), #912) holds a
`clojure.lang.Ratio` in `28_ratio.c`:

- **Layout:** two `java.math.BigInteger` flavored `T_BIGINT` edges, `num` and
  `den`, reduced by their gcd (Euclid's algorithm over algorithm D) with
  `den > 1`; `gc_mark` traces both.
- **Arithmetic:** `+ - * / inc dec` of rationals are exact. A result whose
  denominator reduces to 1 is a `clojure.lang.BigInt`, except that `/` of two
  Longs returns a Long when the quotient fits. A zero divisor throws the
  catchable ArithmeticException "Divide by zero".
- **Comparison, equality and hashing:** comparisons cross-multiply in scratch
  buffers without heap allocation; a Ratio is `=` only to an equal Ratio and
  hashes from its parts.
- **Double value:** 16 significant digits rounded half to even, then the
  nearest double, as `Ratio.doubleValue` with `MathContext.DECIMAL64`.
- **Text:** `num/den` under both `pr` and `str`; `__cljn-ratio-part`
  (`cljn_ratio_part`) reads the parts.

**`T_BIGDEC`** ([ADR-0027](adr/0027-numeric-tower.md), #914) holds a
`java.math.BigDecimal` in `29_bigdec.c`:

- **Layout:** a `java.math.BigInteger` flavored `T_BIGINT` edge `unscaled` and a
  32-bit `scale`, for the value unscaled · 10^-scale, unnormalized; `gc_mark`
  traces the edge.
- **Arithmetic:** the `exact_*` dispatch of the numeric slow paths sends any
  operation with a BigDecimal and an integer, Ratio or BigDecimal operand to
  decimal arithmetic: `+ -` at the larger scale, `*` at the sum of the scales,
  `/` exact at the preferred scale. A Ratio converts through its exact expansion;
  a scale outside 32 bits throws "Underflow" or "Overflow".
- **Comparison, equality and hashing:** values compare after aligning scales,
  deciding first by decimal exponent so that distant scales are never multiplied
  out; `=` holds between BigDecimals of equal value; the hash strips trailing
  zeros.
- **Conversion and text:** the double value reads the decimal text with
  `strtod`; the text is `BigDecimal.toString`. `__cljn-to-bigdec`
  (`cljn_to_bigdec`) backs `bigdec` and `__cljn-bigdec-integer`
  (`cljn_bigdec_integer`) the truncation of `bigint` and `biginteger`.
- **Zero predicate:** generated `zero?` handles immediate fixnums and Bytes
  inline. Heap values use `cljn_zerop`, which recognizes exact integer and
  decimal zero and signed double zero without allocating. Ratios are nonzero;
  nonnumeric arguments retain the native false result.

### Objetos rastreados

O runtime atual possui tags para:

- string, keyword, `Float`, `Long` (ADR-0026) e `Bytes` (o `byte[]` do interop, mutável por `aset`;
  `first`/`rest`/`empty?` o percorrem como Bytes com sinal, #452);
- cons;
- closure/função;
- vetor persistente e seus nós;
- array-map e HAMT, incluindo nós e colisões;
- array-set e HAMT set;
- record;
- sorted map/set e nós LLRB;
- Java handle (`T_JAVA`, #459): one JNI global reference, created only by builds with
  `--jvm-interop`; a GC leaf whose reference the sweep releases through the bridge hooks;
- tipos internos usados pelo runtime.

Símbolos são necessários durante leitura/análise, mas não são objetos de primeira classe
do runtime compilado atual. Metadata em valores compilados também permanece futura. Vars dinâmicas e `binding` já
restauram os valores anteriores inclusive durante unwind. Valores lançados
explicitamente são mantidos como roots enquanto atravessam handlers nativos.

### Cache de literais constantes

O codegen atribui IDs aos vetores literais não vazios cujos elementos são todos
imediatos (`Int`, `Bool` ou `Nil`). Cada site constrói o vetor apenas no primeiro uso e
registra o valor em `cljn_const_cache`; avaliações seguintes reutilizam o objeto
imutável.

Literais de keyword e de símbolo (`:a`, `:ns/a`, `'a`, chaves keyword de mapas
literais) usam o mesmo cache (#472). Há um slot por tipo e texto no programa
inteiro: a primeira avaliação constrói o objeto com `cljn_kw`/`cljn_sym` e o
registra, e as seguintes só leem o slot, sem alocar. Por isso, duas avaliações do
mesmo literal de keyword devolvem o mesmo objeto. Keywords e símbolos criados em
tempo de execução (`keyword`, `symbol`) não passam pelo cache.

### Keywords internadas

Keywords are interned (#478), as on the JVM: `cljn_kw` returns the one live keyword
object for a text, creating it on first use. Every constructor reaches it: literals,
`keyword`, the HTTP parser and the EDN reader. Two keywords are therefore equal exactly
when they are the same object. `=`, `identical?` and array-map lookups compare keyword
pointers, and `hash` reads the text hash stored in the object header when the keyword
was interned.

The intern table is weak: it is not a root. After marking, each collection replaces the
entries of unmarked keywords with tombstones before the sweep frees them, so keyword
names received from the network do not grow memory without bound. The table is rebuilt
when keyword entries and tombstones reach half its capacity, sized for the live
keywords. Lookups that must not allocate, such as reading response fields in the HTTP
serializer, ask the table and treat an absent text as an absent key.

### Texto de strings, símbolos e keywords

Strings, symbols and keywords keep their text inside the object when it has at most
`STR_INLINE_MAX` bytes (480: a 512-byte size class minus the 32-byte header), #479;
the limit stays at 512 bytes although the size classes reach 544 since #1175. Longer text lives in its own buffer, which the sweep frees. The
`Str` layout does not change: `data` points just past the header or to the buffer, and
never changes after creation.

O GC percorre as entradas registradas como roots permanentes antes do sweep. O cache
não é finalizer nem weak reference e não se aplica a literais com elementos dinâmicos.
O limite atual é 8.192 slots por objeto compilado, somando sites de vetor e nomes
de keyword e símbolo; depois dele o codegen volta a construir o valor a cada avaliação.

## Igualdade e hash

- `=` usa igualdade estrutural para strings, listas, vetores, maps, sets e records.
- Maps e sets com representações físicas diferentes continuam iguais quando seus
  elementos são iguais.
- O hash interno precisa ser consistente com igualdade para navegação HAMT.
- Metadata não participa de igualdade ou hash quando esse suporte for introduzido.
- Não existe compromisso de reproduzir valores numéricos de hash da JVM.

## Coleções persistentes

| Coleção | Implementação atual | Estado |
| --- | --- | :-: |
| Lista/Cons | lista ligada imutável | ✅ |
| Vetor | trie bitmap de 32 vias, tail e path-copying | ✅ |
| Mapa pequeno | array-map em ordem de inserção, até 8 entradas | ✅ |
| Mapa grande | HAMT bitmap de 32 vias com nós de colisão; hash escalar = hasheq da JVM, iteração na ordem do trie da JVM, `dissoc` por path-copy (#1112) | ✅ |
| Set pequeno | array-set compacto, membros na ordem de iteração da JVM (#1112) | ✅ |
| Set grande | HAMT de 32 vias | ✅ |
| Record | nome nominal + mapa persistente de campos | ✅ |
| Queue | duas sequências | futuro |
| Sorted map/set | árvore LLRB persistente | ✅ |
| Transients | vetor com buffer mutável; map/set em caixa sobre valor persistente | ✅ parcial |
| CHAMP | evolução do HAMT para localidade/iteração | futuro |

Mapas e sets promovem automaticamente da representação pequena para HAMT. As operações
persistentes retornam novos roots e preservam os caminhos não alterados.

O subconjunto transient implementa `transient`, `persistent!`, `conj!`, `assoc!` e
`dissoc!`. Vetores usam mutação real e crescimento amortizado; mapas e sets atualizam
uma caixa com o novo valor persistente. Ainda faltam edit tokens, invalidação depois de
`persistent!`, `disj!`, `pop!` e mutação in-place nos nós HAMT.

O core compilado usa esse vetor transient em `mapv` e `into`. O analyzer também o
seleciona para acumuladores de `loop` comprovadamente lineares, inclusive no primeiro
subconjunto de chamadas interprocedurais. O valor é persistido na fronteira final; usos
ambíguos, capturas e chamadas não resumidas preservam o caminho imutável.

## Modelo de funções

Todas as funções nativas geradas usam uma convenção uniforme:

```text
(self, argc, argv) -> Value
```

- `self` aponta para a closure e seu vetor de valores capturados;
- `argc` informa a aridade efetiva;
- `argv` aponta para os argumentos já protegidos na shadow stack;
- dispatch de multi-aridade e variádico ocorre a partir de `argc`;
- chamadas indiretas permitem HOF e closures;
- `apply` materializa os argumentos na shadow stack e usa a mesma convenção;
- `loop/recur` é um backedge, não uma chamada.

A generic entry consumes its `argv` (#1510): every caller pushes the arguments in
slots of its own and pops them after the call without reading them, and the entry
may store nil in `argv[0..argc)` once it has bound the arguments. The direct
pipeline does so after binding them into frame slots (and building the rest list)
when the method body has a `loop`, a `recur` or a call of a function, so a lazy seq
passed as an argument and walked by the callee is not kept alive by the caller; a
body of only primitives skips the stores. The runtime callers `call_fn1..3` push
the arguments for the call only; their callers root any argument they use
afterwards. `cljn_multi_call` passes a copy of `argv` to the dispatch function and
`argv` itself to the method.

The direct pipeline also clears dead local roots (#1511). At a call in tail
position of its method (the body, the last form of a `do`, the body of a `let` or
`loop`, or an `if` branch in such a position), once the callee and the arguments
are on the shadow stack, it stores nil in every local root slot of the frame; at
the entry of a `loop` in tail position, in the slots of the locals the loop body
does not read. `try`, `binding` and `with-out-str` run their bodies in separate
lambdas, whose locals no handler reads. The integral pipeline clears dead slots
through its own `RootClear` plan (#1457) and does not clear `argv` words a method
still reads.

An indirect call or `apply` first passes the callee through `cljn_as_fn` (#317).
A function object is used as is: generated code tests its type byte inline and
reads the entry at `Fn.code`, calling `cljn_as_fn` only for another callee
(#1180; the offset is checked by `_Static_assert` in `00_types.c`). A keyword, symbol, map (array, hash or sorted),
set or vector gets a fresh wrapper function whose C entry looks up as Clojure's
`IFn` does: keywords and symbols look themselves up in their argument and maps
look up their argument, both with an optional not-found; sets take one argument
and vectors index with `nth`. The wrapper is not rooted, so generated code calls it
before any further allocation; its entry allocates only to throw a wrong-arity error. A Var calls its
current value (#956). Records and other values stay non-callable, as on the JVM:
`cljn_as_fn` calls the hook that the compiled core installs with
`__cljn-not-fn-hook!` (`cljn_set_not_fn_hook`, a permanent GC root), which
throws the JVM's catchable ClassCastException to `clojure.lang.IFn`, or a
NullPointerException for nil (#963). Before the hook is installed the call
exits with `valor chamado não é uma função`.

A numeric operation (`+ - * /` and their `'` variants, `inc`, `dec`, `quot`,
`rem`, `mod`, the comparisons, `min` and `max`) given an operand that is not a
number calls `throw_not_number`. A Java handle keeps its catchable
unsupported-operation error (#602); any other value goes to the hook that the
compiled core installs with `__cljn-cast-hook!` (`cljn_set_cast_hook`, a
permanent GC root), which receives a detail string and the operand: the class
name `java.lang.Number`, for the JVM's catchable ClassCastException with the
JVM's message naming both classes and their modules, or for nil the message of
the NullPointerException it throws, `Cannot invoke "Object.getClass()" because
"x" is null` (#1062). Before the hook is installed the operation exits with
`argumento não-numérico em <op>`. The class name of a character is still
`java.lang.Object` (#1094).

The same hook, through `die_cast(target, null_message, v, fatal)`, throws the
JVM's exception of a wrong receiver (#1063): `conj` (`IPersistentCollection`),
`assoc` (`Associative`), `dissoc` (`IPersistentMap`), `conj!`, `assoc!`,
`dissoc!` and `persistent!` (their transient interfaces), `name` and
`namespace` (`Named`), `subs`, `symbol` and `keyword` (`String`), and the
bounds of `subs` and the argument of `char` (`Number`). A nil receiver gets
the JVM's NullPointerException message of the operation where the JVM throws
one; where it is not verified the call keeps its fatal diagnostic, as every
such call does before the hook is installed. A double bound of `subs`
truncates, as on the JVM.

Chamadas em tail que não usam `recur` ainda consomem a pilha nativa. TCO geral,
stack traces de linguagem e conversão portátil de stack overflow permanecem futuros.

## Protocolos e records

O subconjunto atual implementa:

- `defrecord` com construtor `->Nome`, acesso por keyword, `assoc`, `keys`, `count`,
  igualdade e impressão nominal;
- `defprotocol`, gerando funções de dispatch;
- `extend-type` and top-level `extend-protocol` for records, builtins, and literal `nil`;
- lookup por `(method_id, type_key(primeiro-argumento))` (`cljn_lookup_protocol`):
  sem implementação exata, um record usa a de `java.util.Map` (chave 1006), uma seq
  lazy, `iterate` ou `repeat` (chaves `clojure.lang.LazySeq`, `Iterate`, `Repeat`) usa
  a de `clojure.lang.ISeq` (chave 1002, #977), a host class uses the one of its
  nearest listed ancestor in the `105_class_hierarchy.c` parent table, superclass
  before interfaces at each level (#1056), e qualquer valor não-nil usa a de
  `Object` (chave 1020), como na JVM (#462). The fallbacks run out of line, so the
  exact-key path is unchanged; multimétodos e
  capacidades do core usam o lookup exato (`cljn_lookup_method`);
- a direct-mapped cache of 1024 entries holds the full result of each protocol
  lookup, fallbacks and "no implementation" included, keyed by method and type key
  identity (#1106). A hit costs O(1) instead of a walk of the method table;
  `cljn_register_method` empties the cache, and its keys and implementations are GC
  roots;
- a method without an implementation for its receiver calls
  `cljn_no_method(missing, receiver)`. `missing` is the JVM message up to the class
  name, which the analyzer builds for each dispatch stub. The runtime hands both to
  the hook that the compiled core installs with `__cljn-no-method-hook!`
  (`cljn_set_no_method_hook`, a permanent GC root). The hook throws the catchable
  `IllegalArgumentException`
  `No implementation of method: :m of protocol: #'ns/P found for class: C`, with
  `nil` for nil (#1057). Before the hook is installed the call exits with
  `protocolo não implementado para o tipo`;
- the same hook throws the type errors of seq coercion (#1061): `first`, `rest`
  and `seq` of a value that is not seqable, which `concat`, `reduce`, `into`,
  `map` and `apply` reach, throw `IllegalArgumentException`
  `Don't know how to create ISeq from: <class>`, and `nth` of a value that is
  neither indexed nor sequential throws `UnsupportedOperationException`
  `nth not supported on this type: <simple class name>`. Before the core installs
  the hook these calls keep their fatal diagnostics. `apply` spreads a last
  argument that is not a vector, set or cons chain through `seq`, so strings,
  maps, byte arrays and queues spread their items;
- the same hook throws the remaining type errors of a wrong receiver (#1063):
  `keys` and `vals` of a value that is not seqable reach `first`; `count` of a
  number, boolean, keyword or symbol throws `UnsupportedOperationException`
  `count not supported on this type: <simple class name>`; `symbol` of a value
  it cannot convert throws `IllegalArgumentException`
  `no conversion to symbol`. A `missing` that does not end with `: ` is the
  whole message;
- tabela de métodos mantida como root permanente do GC.

`extend-protocol` expands into ordered `extend-type` declarations before analysis.
Only single-arity methods with simple parameters are supported. Literal `nil` uses
the existing type key 1010; a record named `Nil` retains its distinct record key.
Protocol method names remain project-wide identifiers; qualified protocol identity
and same-named methods from different protocols are not implemented by this slice.
Design reference: Cooper and Torczon, *Engineering a Compiler*, second edition,
section 4.4, on syntax-directed translation. Here the frontend rewrites forms
before semantic analysis and reuses the existing dispatch representation.

`reify` existe só para `clojure.lang.IReduceInit` (#462): um host object cuja slot 0
é o método `reduce` como função de `[f init]`, chamado pelo `reduce` com valor
inicial. Impls inline em `deftype`, outras interfaces de `reify`, hierarquias e
devirtualização continuam futuros.

O runtime também implementa `defmulti`/`defmethod`: a função de dispatch recebe os
argumentos originais, o resultado é comparado estruturalmente com os valores registrados
e `:default` é usado como fallback. A função de dispatch precisa ser uma `fn` explícita;
keywords invocáveis, preferências, hierarquias `derive`/`isa?` e cache de hierarquia
ainda não estão disponíveis.

## Sequences

Lists, vectors and other supported collections participate in sequence operations.
The native runtime implements memoized `LazySeq`, `Iterate` and infinite repeat.
The compiled core realizes lazy cells on demand without JVM chunking.

The native `cljn_seq` returns a concrete cons unchanged, realizes a lazy sequence
to determine emptiness, snapshots a native LinkedList, and materializes other
supported collections through their first/rest contracts. `cljn_lazy_seq`
constructs a pending lazy body directly; `cljn_lazy_filter` stores the predicate
and input cursor without evaluating either; `cljn_lazy_range` stores the next
item, end and step of a finite range whose three numbers are fixnums, and
returns nil for other numbers so that the compiled core's `range` builds its
own chunks (#1515). All three use the existing T_HOST layout.
Slot 0 holds the pending thunk, predicate or next range item, slot 1 holds the
pending filter input, the range end or the cached sequence, slot 2 is an
immediate pending-state marker, and slot 3 holds a range's immediate step.
Realizing a pending range builds up to 32 cons cells and a pending range for
the rest, or nil at the end; an item past the fixnum limit is past the end.
The GC traces slots 0 and 1 and permanently roots the shared LazySeq class
symbol; successful realization stores the result and clears
the pending state. A thrown predicate leaves the cell pending. Filter traversal
roots the cursor and item across calls and allocations.

Chunked sequence realization remains **Planned**.

Strings are sequences of UTF-16 code units, as on the JVM (#216, #322; ADR-0021
§5): `count`, `nth`, `get`, `contains?`, `first`, `rest`, `seq`, `subs` and
`clojure.string/index-of` all count units. Strings are stored as generalized UTF-8
(WTF-8): valid UTF-8 plus the 3-byte encoding of an unpaired surrogate. A
character outside the BMP is one 4-byte sequence and two units; reading either
unit yields its surrogate half as a Char, its seq yields both halves, and `subs`
may split the pair. `cljn_str_from` and `cljn_str_concat` join an adjacent
high/low surrogate pair into its 4-byte character, so `(apply str (seq s))`
round-trips and equal texts have equal bytes. Converting a unit index to a byte
offset scans the text, except in ASCII text, where unit `i` is byte `i` (#1099).
The first index query on a string records its unit count and an ASCII flag in
the otherwise unused `h.hash` header word. After that, `count` is O(1) for any
string, and `nth`, `get`, `.charAt` and `subs` are O(1) for an ASCII string.
Because every runtime string already
holds no adjacent pair, `cljn_str_concat` checks only the seam between its operands
(#653). For a three-argument `str` whose final argument is a string literal,
`cljn_str_concat3` concatenates the converted values in one allocation and
normalizes each seam. `(str s)` of a string returns `s` itself, as `String.toString` does on the
JVM, so `(identical? s (str s))` is true; `str` of any other value, or of several
arguments, builds a new string. Writing to stdout, stderr or a file
writer replaces an unpaired surrogate by `?`, as the JVM's encoder does; `spit`
and `bytes` still emit its WTF-8 bytes (a known difference). Indices convert by
scanning in O(n); byte lengths remain available through `bytes`.

Maps and records are sequences of `[k v]` entries (#316) in the order `keys` uses;
entries are two-item vectors that the runtime marks as map entries (#1116): the
`VEC_ENTRY_FLAG` in the header hash field gives them type key 1027, class
`clojure.lang.MapEntry`, and protocol dispatch on `MapEntry` and `AMapEntry`
before the vector key and on `java.util.Map$Entry` and `IMapEntry` (key 1031)
after it, as the JVM tries the `APersistentVector` superclass of an entry
before its interfaces (#1356). They equal and hash
as the vector `[k v]`; `conj`, `assoc`, `pop` and other updates return plain
vectors. `key`/`val` read positions 0 and 1. `first`/`rest` materialize the entries eagerly in O(n).

## GC e roots

O coletor atual é tracing mark-sweep preciso, não móvel e single-thread. Ele não
escaneia conservadoramente a pilha nativa: o codegen mantém referências vivas em uma
shadow stack.
The heap (`runtime/11_gc_heap.c`, #1316) keeps objects of up to 544 bytes in slabs
segregated by size class (a full HAMT node is 536 bytes, #1175), with allocation and
mark bitmaps; a collection marks and sweeps every slab by its bitmaps, putting each
dead slot on its class's free list. A slab that two consecutive sweeps find idle, with
no allocation bit (no survivor and no object allocated since the previous sweep), stays
on its class with its slots listed; once the idle slabs outnumber those in use by more
than four (`HEAP_IDLE_SPARE`), the surplus returns to the system with `munmap`, after
its slots leave the free list. A class's newest slab, the one allocation bumps into,
always stays (#1170).
Generated code allocates cons cells and the boxed doubles of float literals inline
(#1172): it checks both budgets in `cljn_alloc_state`, pops the class's free list,
sets the slot's allocation bit, writes the header and the fields, and charges the
counters. A spent budget, an empty free list or a cons tail that is not nil, the
empty list or a cons calls `cljn_cons` or `cljn_float_from_bits` in a cold block,
where a collection can run. The runtime keeps the budget at zero before
`gc_init_env` and under `CLJN_GC_STRESS`, so every allocation takes the call there,
and at its maximum under `CLJN_GC_OFF`. The layout of `cljn_alloc_state` is ABI:
the static asserts of `runtime/00_types.c` pin it for `src/inline_alloc.rs`.

The heap has two generations without moving objects
([ADR-0035](adr/0035-non-moving-young-generation.md), #1173, #1174;
`runtime/12_gc_generations.c`):

- marks are sticky: an object that survives a collection stays marked, so it is old,
  and an object allocated since is young. When the policy has already made the next
  collection major, the sweep clears the marks instead, as the collector before
  ADR-0035 did;
- every store of a Value into a heap object in the C runtime uses `GC_WRITE`, which,
  when the object is flagged old, dirties its card (512 bytes of its slab; the cards
  are the last 2 KiB of the slab) or flags a direct allocation. `GC_INIT` marks a
  store that needs no barrier: into an object with no possible collection since its
  allocation, or one that only permutes the references the object already holds.
  `cljn_fn_set_free`, `cljn_set_push` and `cljn_map_init` fill only an object that
  generated code allocated just before, with no safepoint between; `conj!` and
  `assoc!` store into the tail of a transient vector without a barrier, and every
  collection traces that tail again. Generated code stores into the shadow stack,
  and into the fields of a cons cell or a boxed double it has just allocated
  inline, which is young. `make gc-write-inventory-check` fails on any other store and keeps
  `config/gc-write-inventory.tsv` current;
- a minor collection marks from the roots and from the old objects on dirty cards,
  stops at old objects and frees only dead young ones; the survivors become old;
- a major collection clears every mark, unless the previous sweep did, and traces
  the whole heap. Every collection is major while the live heap after the last
  major one is below one base budget (100000 objects or 3 MiB); otherwise a major
  collection runs once the old generation has grown by a third of the budget B
  that the live heap scales (`gc_budget_after`), at once after the minor
  collection that makes it due, for a streak of 8 collections after a minor
  one that promoted more than half of what was allocated since the previous one
  (doubled, up to 256, while such minor collections end each streak), at a phase
  boundary such as the end of startup, and under `CLJN_GC_STRESS=1` at every 64th
  collection;
- the young budget of a minor collection is half the room left under the heap
  limit, the last major collection's survivors plus B, and the whole room
  otherwise: the old garbage minor collections promote waits for a major one, and
  with the whole room as the young budget it held size-class slabs the young
  objects then needed, so the resident set grew past the full collector's.

- Functions with local slots or a temporarily rooted heap result delimit the root
  frame; proven balanced zero-slot functions omit it according to
  [ADR-0017](adr/0017-selective-zero-slot-gc-frames.md).
- Slots locais e temporários são atualizados por loads/stores diretos no código gerado.
- `gc_push`, `gc_popn` e `gc_set` continuam no runtime por compatibilidade, mas não são
  importados pelo novo objeto para o caminho comum.
- Operações multi-alocação do runtime usam uma zona sem GC e executam um safepoint na
  entrada.
- `CLJN_GC_STRESS=1` força coleta em toda alocação permitida: menor, e maior a cada
  64.
- `CLJN_GC_VERIFY=1` checks the write barrier at every minor collection: it marks the
  heap again from scratch and stops with `erro: CLJN_GC_VERIFY: barreira de escrita
  ausente` when the full mark reaches an object the minor marking missed, naming its
  type and the type of an object that holds it.

O rooting ainda é eager. O próximo refinamento planejado usa liveness para manter roots
somente ao redor de operações que podem alocar.

## Erros

`throw` e `try`/`catch`/`finally` já são capturáveis no caminho nativo. O unwind
restaura shadow stack e estado do GC, suporta nesting e executa `finally` nos caminhos
normal e capturado, and also when a `catch` clause throws (#325).

Class-based `catch` follows the registered host-class hierarchy (ADR-0021 slice 3,
#325): `Throwable` → `Exception` → `RuntimeException` →
`IllegalArgumentException`/`IllegalStateException`/`ClassCastException` (#903)/
`ArithmeticException`/`clojure.lang.ExceptionInfo`. Several clauses are tried in order; when none matches,
the value is rethrown after `finally`. Throwables are `T_HOST` objects
(`runtime/98_host_objects.c`) holding their class symbol, message, cause and, for
`ExceptionInfo`, data; `type` returns the class, `str` the JVM `toString`, and print a
one-line `#error {:cause … :via […] :trace []}`. `getStackTrace` returns a native Object[]
of StackTraceElements (#1292): empty for a Throwable, because native frames are not
reported, and for a Thread the two frames the JVM's starts with,
`java.lang.Thread.getStackTrace` and an unknown caller `cljn.native.unknown`. Values thrown directly (data maps, keywords) have no class:
`catch Exception` and `catch Throwable` select them, narrower classes do not. A class
name outside the registry (for example `cljn.io/IOException`) still catches every value.

Unbounded recursion in compiled code throws `java.lang.StackOverflowError`
(`runtime/102_stack_guard.c`, #1100), registered under `java.lang.VirtualMachineError`
→ `Error`, so `catch Exception` does not select it. The entry of every generated
function compares the machine stack pointer with `cljn_stack_limit` and, below it,
calls `cljn_throw_stack_overflow`, which throws the error built by the compiled core's
hook (`__cljn-stack-overflow-hook!`) through the normal `cljn_throw` path; the handler
that catches it restores the limit. The core arms the guard at startup from the
`[stack]` mapping of `/proc/self/maps` and `RLIMIT_STACK`, keeping 256 KiB for C runtime
frames; an unlimited stack leaves it disabled. Recursion inside the C runtime (printing,
equality, hashing or GC marking of deeply nested values) is not checked: a SIGSEGV
handler on an alternate signal stack recognizes a fault in the stack guard zone and exits
1 with `erro: java.lang.StackOverflowError: estouro da pilha nativa dentro do runtime`,
which is not catchable. Only the main thread is guarded. Exhausting the shadow stack
(`GC_STACK_CAP` slots) stays a fatal diagnostic.

A call that no arity accepts throws the JVM's catchable `clojure.lang.ArityException`,
an `IllegalArgumentException` (#1064). The fallthrough of a generated entry's arity
dispatch calls `cljn_throw_arity` with the argument count and the static bytes of the
function's JVM name (`ns/name`, or `fn` for a lambda); a key or collection wrapper
passes the called value. Both reach the hook that the compiled core installs with
`__cljn-arity-hook!` (`cljn_set_arity_hook`, a permanent GC root), which builds
`Wrong number of args (n) passed to: <target>`, naming a keyword by itself and a
collection or symbol by its class. Before the hook is installed the call exits with
`erro: aridade errada (recebeu n argumentos)`. A call with a wrong arity that the
analyzer sees statically is still E0103.

A multimethod call whose dispatch value has neither an exact nor a class method asks
the hook that the compiled core installs with `__cljn-multi-isa-hook!`
(`cljn_set_multi_isa_hook`, a permanent GC root) before the `:default` method (#1272).
The runtime passes the multimethod ID fixnum, the dispatch value and a fresh vector of
the multimethod's dispatch values; the hook returns the one chosen by `isa?` of the
multimethod's hierarchy and its `prefer-method` table, or nil. The core installs the
hook with the first `derive` into the global hierarchy or the first `:hierarchy`
option, so a program without hierarchies never pays for it.

Erros de tipo, overflow, divisão por zero e índices inválidos continuam
diagnósticos fatais e não são convertidos em valores capturáveis. Source stack traces
remain planned. `ex-info` returns an `ExceptionInfo` (a nil data map throws
`IllegalArgumentException`); `ex-message` and `ex-cause` read any throwable; `ex-data`
returns an `ExceptionInfo`'s data, a directly thrown map as-is, and nil otherwise.
Native I/O and host-member errors are directly thrown maps or `ExceptionInfo` values
rather than exceptions of the JVM's specific classes.

## I/O e recursos externos

O runtime executável atual oferece output, flush, redirecionamento dinâmico,
`slurp`/`spit`, `read-string` e streams de string. Handles e arquivos textuais já
atendem esses caminhos, mas stdin geral, binários, filesystem amplo, EDN completo e
parte dos erros/lifecycles ainda não estão cobertos pelo gate.

O contrato completo está em [IO_SPEC](IO_SPEC.md): handles abertos são objetos GC
ligados a um registro explícito de recursos externos; buffers e syscalls permanecerão
atrás da ABI C; `close!` remove o registro. Finalizers não são requisito de correção.
A base genérica de unwind, Vars dinâmicas e `binding` já existem; a matriz restante
continua registrando os contratos ainda não promovidos.

**JVM bridge (ADR-0024, #459).** Every runtime has the `cljn_jvm` entry and the
`T_JAVA` handle type, but only `build --jvm-interop` appends the bridge fragment
(`clojure-codegen/jvm_bridge/jvm_bridge.c`).

- The fragment loads `libjvm` with `dlopen` on the first bridge operation, from
  `$CLJN_JVM_LIB` or `$JAVA_HOME/lib/server/libjvm.so`.
- It runs the JVM with `-Xrs` and the classpath from `$CLJN_JVM_CLASSPATH`, else the
  one `--jvm-classpath` recorded in the binary.
- Starting the JVM sets the process locale from the environment. The fragment then
  restores `LC_NUMERIC` to `"C"`, so native doubles keep printing as `12.5` under
  any locale (#607). The runtime's only locale-sensitive conversion is the
  `%.*e` formatting and `strtod` reading of doubles in `89_double_text.c` (#619).
- It defines the JDK-only class `cljn.bridge.Invoke` from bytes embedded at build
  time.
- Handle tests (`catch`, guarded registered members) never start the JVM.
- A failure to find or start the JVM is the catchable `{:kind :jvm-unavailable}`.
- A core operation given a handle it does not support (arithmetic, numeric
  comparison, `first`, `rest`, `count`, `nth`) throws the catchable
  `{:kind :jvm-unsupported-operation :op "+" :class "java.math.BigDecimal"}` (#602)
  instead of the fatal diagnostic native values keep. The type test runs only on
  the failure path. `close`, and so `with-open`, calls the handle's `close` method.
- `count`, `get`, `nth`, `contains?` and `empty?` on a handle call
  `Invoke.collection`, with the `clojure.lang.RT` rules (#600): `size`/`isEmpty`
  of a `Collection`, `Map`, `CharSequence` or array; `get` of a `Map`, or of a
  `String` or array by index; `nth` of a `CharSequence`, array, `RandomAccess` list
  or `Map.Entry`; `containsKey` or `contains` of a `Map` or `Set`. A key without a
  Java counterpart is `:jvm-unsupported-value`.
- `first` and `rest` of an `Iterable` or `Map` handle call `Invoke.items` (#599):
  `first` reads one item, `rest` copies every remaining item into a native list.
  A `Map` yields `[k v]` vectors of its entries. Every sequence function built on
  them follows; the read is eager, unlike the JVM's chunked `RT.seq`.
- `=`, `identical?`, `cljn_hash` and `compare` reach `jvm_hooks.relate` only when
  a handle meets their generic path (#601): `Invoke.equiv` (`equals`, with the
  numeric categories of `clojure.lang.Numbers`), `IsSameObject`, a hash
  consistent with `equiv` (an integer in the fixnum range hashes as that fixnum)
  and `Invoke.compare`. The codegen lowers `=` against a fixnum literal to an
  immediate comparison, which a handle never matches.

**Stop signals (ADR-0013 §6, #647).** `SIGINT` and `SIGTERM` keep their default
action, terminating the process without running `finally`, until a handler is
installed:

- `http-server-open` installs it for the service loop;
- `(cljn.process/stop-handler!)` installs it in a program without a server, such as
  a consumer loop.

The handler only sets an atomic flag and writes one byte to the self-pipe.
`(cljn.process/stop-requested?)` reports the flag. A loop that polls it between
iterations leaves through its normal path, so its `finally` and `with-open`
cleanup run and the process exits with its normal status. `http-server-stop`
sets the same flag. There are no shutdown hooks: the embedded JVM runs with `-Xrs`.
A signal that arrives during a blocking call is seen only when the call returns.

## Estado futuro

O modelo arquitetural preserva espaço para:

- números de precisão arbitrária;
- metadata;
- lazy seqs;
- stack traces de fonte;
- atoms, volatiles e delays;
- namespaces e carregamento AOT multi-arquivo;
- threads e um coletor apropriado a concorrência.
- APIs públicas e contratos restantes de I/O conforme [IO_SPEC](IO_SPEC.md).

Esses itens não devem ser tratados como recursos disponíveis até aparecerem como casos
`active` na suíte de conformidade.
