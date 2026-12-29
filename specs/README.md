# Especificações — `clojure-compiler`

[README do projeto](../README.pt-BR.md) ·
[Documentação operacional](../docs/README.md) ·
[Matriz de conformidade](conformance/README.md) ·
[Benchmarks](../benchmarks/README.md)

Este diretório registra a arquitetura, o escopo e as decisões do compilador nativo. O
nome do produto e do binário é `clojure-native`; o repositório se chama
`clojure-compiler`.

> Snapshot documentado: [Reader #13](https://github.com/EwertonDCSilv/clojure-compiler/issues/13), based on `f7bcf0e`
> em 2026-11-28. A política e o benchmark de referência estão em
> [`docs/SNAPSHOT.md`](../docs/SNAPSHOT.md).

## Estado executável

Em 2026-11-28, o workspace já possui um corte vertical funcional:

- Reader com spans, reader macros e diagnósticos com arquivo, linha e coluna.
- Interpretador de bootstrap para `eval`, `run` e infraestrutura de macros.
- Analyzer e codegen Cranelift capazes de gerar executáveis nativos sem JVM.
- Fixnums tagueados, doubles IEEE-754 boxeados, strings, listas, keywords, vetores,
  mapas, sets, closures e records rastreados pelo runtime nativo.
- `loop/recur` como backedge nativo, closures transitivas, HOF, aridades
  fixas/múltiplas/variádicas e `apply`.
- Expansão compilada de `when`, `when-not`, `if-not`, `cond`, `and`, `or`, `->` e
  `->>`.
- Vetores persistentes em trie bitmap de 32 vias. Mapas e sets começam em representação
  compacta e promovem para HAMT de 32 vias.
- `defrecord`, `defprotocol`, `extend-type` and top-level `extend-protocol`,
  with record, builtin and literal-nil targets. Implementations currently require
  single-arity methods with simple parameters.
- `throw` e `try`/`catch`/`finally` nativos com unwind aninhado e restauração da
  shadow stack.
- `defmulti`/`defmethod` com dispatch por igualdade de valor e fallback `:default`.
- Transients para vetores, mapas e sets por meio de `transient`, `persistent!`,
  `conj!`, `assoc!` e `dissoc!`.
- Construção de `mapv`/`into` por vetor transient estrutural e promoção conservadora de
  acumuladores lineares de `loop`, inclusive no primeiro subconjunto interprocedural.
- Hoisting por site de vetores literais constantes formados somente por imediatos, com
  cache registrado como root permanente do GC.
- `clojure.core` compilável com 30 funções pré-carregadas em todo `build`.
- Fast paths nativos verificados para `+`, `-`, `*`, `quot`, `mod`, `inc`, `dec`,
  `<`, `<=`, `>` e `>=`; igualdade estrutural permanece no runtime.
- GC mark-sweep preciso, não móvel e single-thread, validado com
  `CLJN_GC_STRESS=1`.
- Operações diretas na shadow stack substituem `gc_push`, `gc_popn` e `gc_set` no
  caminho quente. O rooting ainda é eager; liveness em safepoints é a próxima etapa.
- Runtime C separado fisicamente por subsistema, mas amalgamado como uma única unidade
  de tradução e uma única ABI.
- I/O textual nativo com streams dinâmicos, `slurp`/`spit`, `read-string`, flush e
  redirecionamento cobertos pela matriz executável.

O workspace possui uma suíte Rust bloqueante. A matriz em
[`tests/conformance/`](../tests/conformance) contains 670 cases: 556 active, 35 expected failures and 79 pending. Os níveis D e E
agora combinam recortes executáveis com lacunas `xfail` e projetos `pending`. O gate de
cobertura exige 82% globais para linhas, funções e regiões, além de 30% de linhas por
arquivo.

Native HTTP is implemented through `cljn.pedestal.*`. Issue #196 additionally
compiles the unchanged upstream `io.pedestal.service.protocols` source and executes
its nil extension normally and under GC stress. Full original Pedestal and native
connector integration remain **Planned** in [the roadmap](ROADMAP_PEDESTAL.md).

The [2026-11-28 native comparison](../benchmarks/cormen/results/issue-196/README.md)
records 30 Cormen cases, seven alternating pairs and 420 matching samples for
master `6568db6` versus `da33eff`. Wall/CPU paired ratios are 0.9794/0.9793; their
95% intervals include equality. The promotion gate reports **NOT PROMOTED**.
The 98-workload Native × JVM reference was freshly measured with compiler
`73f6dd4`, date 2026-11-28 and ten-round medians (980 comparisons); the Make publication regenerated all
three CSVs, Pages data and 18 SVGs. See
[SNAPSHOT.md](../docs/SNAPSHOT.md) for both datasets and actual validation.

Coverage is a known failing ratchet on both measured master and candidate; no
threshold has been reduced. Shared agent rules and local book references live in
[AGENTS.md](../AGENTS.md). Source and active fixtures determine current support.

## Limites atuais

As specs descrevem tanto o que existe quanto o alvo futuro; marcações de fase e
`[FUTURO]` não devem ser lidas como funcionalidade entregue. O caminho nativo ainda não
oferece bignums, ratios, BigDecimal, macros definidas pelo usuário, lazy-seq, namespaces
dinâmicos, interop Java. Exceções ainda não têm hierarquia
tipada e multimétodos ainda não usam hierarquias. O runtime já expõe valores e
primitivas para streams, arquivos, bytes, paths, filesystem, contexto de processo e
leitura de dados. O gate completo de I/O continua aberto porque APIs derivadas, opções
EDN completas e vários contratos de lifecycle/erro ainda não possuem evidência ativa
de conformidade.

## Como ler estes documentos

Ordem sugerida:

1. [VISION.md](VISION.md) — problema, proposta de valor e métricas de sucesso.
2. [LANGUAGE_SCOPE.md](LANGUAGE_SCOPE.md) — matriz do subconjunto da linguagem.
3. [COMPATIBILITY_SPEC.md](COMPATIBILITY_SPEC.md) — níveis A–E e incompatibilidades;
   [NUMERIC_CONTRACT.md](NUMERIC_CONTRACT.md) — promoção, overflow e igualdade numérica
   nos dois motores.
   [UPSTREAM_PARITY_REPORT.md](UPSTREAM_PARITY_REPORT.md) — suítes de quatro bibliotecas
   upstream nos motores Bootstrap e AOT, com cada bloqueio ligado a uma issue.
4. [ARCHITECTURE.md](ARCHITECTURE.md) — fronteiras e fluxo de dados planejados.
5. [COMPILER_PIPELINE.md](COMPILER_PIPELINE.md) — reader, expansão, análise e codegen.
6. [RUNTIME_SPEC.md](RUNTIME_SPEC.md) — implementação atual e modelo futuro do runtime.
7. [MEMORY_MODEL.md](MEMORY_MODEL.md) — GC, roots e ownership;
   [RUNTIME_MODULE_INVENTORY.md](RUNTIME_MODULE_INVENTORY.md) — símbolos, dependências e
   módulos candidatos dos fragmentos do runtime C (gerado por `make runtime-inventory`).
8. [STANDARD_LIBRARY_SCOPE.md](STANDARD_LIBRARY_SCOPE.md) — biblioteca entregue e alvo.
9. [IO_SPEC.md](IO_SPEC.md) — gate proposto de streams, arquivos, processo e readers.
10. [PEDESTAL_NATIVE_CONNECTOR_SPEC.md](PEDESTAL_NATIVE_CONNECTOR_SPEC.md) — **Planejado**:
    full upstream namespace compilation and native connector integration; native
    `cljn.pedestal.*` HTTP and the upstream protocol-source slice already execute.
11. [OPTIMIZATION_IR_SPEC.md](OPTIMIZATION_IR_SPEC.md) — **Partially implemented**:
    optional verified scalar IR; the current scalar profile passed its Cormen gate,
    while whole-function lowering and root-plan consumption remain open.
12. [ASSOCIATIVE_INDEXED_SPEC.md](ASSOCIATIVE_INDEXED_SPEC.md) — contrato proposto de
    `assoc` persistente e `nth` genérico.
13. [NATIVE_INTEROP.md](NATIVE_INTEROP.md) — FFI em ABI C.
14. [TESTING_STRATEGY.md](TESTING_STRATEGY.md) — testes, cobertura e oracle manual.
15. [TDD_WORKFLOW.md](../.claude/skills/compiler-tdd/references/TDD_WORKFLOW.md) — evolução Red–Green–Refactor e contratos de
    regressão.
16. [TIDY_FIRST.md](../.claude/skills/tidy-first/references/TIDY_FIRST.md) — separação de mudanças estruturais e
    comportamentais para agentes de IA.
17. [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) — fases incrementais.
18. [RISK_REGISTER.md](RISK_REGISTER.md) — riscos e mitigações.
19. [CODEGEN_GC_SAFETY_GATES.md](CODEGEN_GC_SAFETY_GATES.md) — gates propostos para
    mudanças de rooting/GC no codegen, a partir do incidente da issue #181.

Documentos operacionais:

- [CONTAINER_DISTRIBUTION_DISCOVERY.md](CONTAINER_DISTRIBUTION_DISCOVERY.md) —
  **Planned** compiler image contract, Docker Hub #610 discovery and shared GHCR boundaries.
- [../docs/README.md](../docs/README.md) — índice dos guias correntes.
- [ROADMAP_PEDESTAL.md](ROADMAP_PEDESTAL.md) — original Pedestal to native HTTP.
- [start_spec.md](start_spec.md) — enunciado original do projeto, citado como
  `start_spec §N` nas especificações e ADRs.
- [../docs/usage.md](../docs/usage.md) — CLI, Makefile, instalação e gates.
- [conformance/README.md](conformance/README.md) — suíte executável A–E.
- [conformance/READER_SYNTAX_COVERAGE.md](conformance/READER_SYNTAX_COVERAGE.md) —
  denominador e métricas objetivas da sintaxe do Reader Clojure 1.12.5.
- [../benchmarks/README.md](../benchmarks/README.md) — catálogo das suítes de desempenho.
- [optime.md](optime.md) — plano de otimização.
- [adr/0006-codegen-optimization.md](adr/0006-codegen-optimization.md) — decisão e
  resultados de otimização.
- [adr/0014-optional-optimization-ir.md](adr/0014-optional-optimization-ir.md) —
  optional IR decision and its mandatory Cormen performance gate.
- [adr/0015-internal-value-root-and-abi-specialization.md](adr/0015-internal-value-root-and-abi-specialization.md)
  — internal value, shadow-stack, and call-boundary specialization with stricter
  structural and Cormen admission gates.

Para verificar o estado executável sem confundir itens futuros com recursos entregues:

```bash
make quality
make compatibility
make benchmarks
```

O [`Makefile`](../Makefile) é a interface operacional pública. Scripts individuais
continuam documentados somente quando são necessários para manutenção de baixo nível ou
para reproduzir uma medição histórica.

## ADRs

- [0001](adr/0001-code-generation-backend.md) — Cranelift como backend primário.
- [0002](adr/0002-memory-management.md) — GC tracing mark-sweep com shadow stack.
- [0003](adr/0003-value-representation.md) — modelo inicial de representação de valores.
- [0004](adr/0004-macro-execution.md) — interpretador de bootstrap para macros.
- [0005](adr/0005-bootstrap-strategy.md) — primitivas + core progressivo em Clojure.
- [0006](adr/0006-codegen-optimization.md) — fast paths de fixnum, roots e opt-level.
- [0007](adr/0007-native-io-and-runtime-reader.md) — I/O atrás da ABI C e reader de
  runtime em Clojure (proposta).
- [0008](adr/0008-associative-indexed-dispatch.md) — capabilities com fast paths para
  `assoc` persistente e `nth` genérico (proposta).
- [0009](adr/0009-benchmark-performance-study.md) — estudo da performance nativa nos
  benchmarks Cormen e prioridades de otimização.
- [0010](adr/0010-interprocedural-ephemeral-vectors.md) — análise de
  escape/unicidade para vetores efêmeros interprocedurais (parcialmente implementada).
- [0011](adr/0011-rust-crate-unit-testing-strategy.md) — estratégia de testes
  unitários, integração e gates de cobertura dos crates Rust (proposta).
- [0012](adr/0012-rust-crate-modularization.md) — modularização incremental dos crates
  Rust e controle da dívida de arquivos gigantes (proposta).
- [0013](adr/0013-compiled-clojure-pedestal-native-connector.md) — connector
  Pedestal-compatible escrito em Clojure compilado sobre provider HTTP C (proposta).
- [0014](adr/0014-optional-optimization-ir.md) — optional, backend-neutral
  optimization IR that remains disabled by default (accepted; implementation in
  progress).
- [0015](adr/0015-internal-value-root-and-abi-specialization.md) — internal unboxed
  representations, virtual roots, specialized direct calls, and classified runtime
  boundaries (accepted; experimental bundle not admitted to `safe`).
- [0016](adr/0016-conformance-oracle-classification.md) — classify native/JVM oracle
  cases as equal, not applicable, or an expected difference (accepted and implemented).
- [0017](adr/0017-selective-zero-slot-gc-frames.md) — omit zero-slot shadow-stack
  frames only when temporary-root accounting proves the function returns balanced
  (accepted and implemented).

ADRs aceitas não são reescritas para representar o estado posterior. Uma mudança
fundamental deve criar uma nova ADR que substitua explicitamente a anterior.

- [0019](adr/0019-upstream-pedestal-source-and-native-provider.md) — **Accepted**
  (2026-12-06): original Pedestal source over an explicit native provider, with pinned
  dependency inventory and measured reader/build blockers; supersedes the P2/P3
  sequencing of ADR-0013; P1 contracts remain unchanged.
- [0020](adr/0020-java-code-execution-bridge.md) — **Proposed**: execute selected
  third-party Java code through an opt-in host bridge (JNI first, GraalVM shared
  library as a candidate); default builds stay JVM-free.
- [0021](adr/0021-native-host-class-registry.md) — **Accepted** (2026-12-05): a
  closed, compiler-owned registry of basic JDK classes (`String`, `StringBuilder`,
  exceptions, numbers, streams) with build-time member checks and runtime dispatch;
  one UTF-16 index unit over WTF-8 strings; supersedes the "no Java interop" rows
  only for registered classes, slice by slice (#322–#327, #321).
- [0024](adr/0024-transitive-native-compilation-and-jvm-boundary.md) — **Proposed**:
  compile every reachable Clojure dependency natively from a pinned lock; cross into
  an on-demand JVM only at Java code or JVM-only features, with callbacks, a
  dependency report and no JVM for fully native programs; lowers every Java member
  of a non-registry class to five generic bridge operations; refines ADR-0019 item 6
  and restates ADR-0020's bridge.
- [0025](adr/0025-http-persistent-connections.md) — **Proposed**: persistent HTTP/1.1
  connections in the native provider through a private epoll set, with FIFO fairness,
  an idle timeout and a per-connection request limit; the `accept`/`respond` API does
  not change; amends ADR-0013 §3 and §5 (#485, #678, #679).
- [0026](adr/0026-boxed-64-bit-longs.md) — **Proposed**: integers outside the
  63-bit fixnum range become heap-boxed 64-bit Longs, normalized so a value in the
  fixnum range is always a fixnum; overflow moves from 2^62 to 2^63 as on the JVM,
  without changing the generated fixnum fast path (#526, #886–#889).
- [0027](adr/0027-numeric-tower.md) — **Proposed**: the full numeric tower:
  - `T_BIGINT` with inline 32-bit limbs, shared by `clojure.lang.BigInt` and
    `java.math.BigInteger` through a flavor byte;
  - `T_RATIO` and `T_BIGDEC`;
  - JVM contagion and `=`/`==`/`hash` rules;
  - `BigInteger`/`BigDecimal` interop as emulated JDK classes (#528, #908–#917).
- [0028](adr/0028-rewrite-clj-suite-gaps.md) — **Proposed**: the register of gaps
  between the native rewrite-clj test suite and the JVM:
  - silent-correctness fixes come first: regex literal identity across macro
    expansion, fixed `clojure.core/` references, hygienic core macros, and lazy,
    iterative sequence functions;
  - then metadata on symbols and lists, run-time `read-string` parity,
    interpreter parity, and host members registered by kind (#979–#1005).
- [0029](adr/0029-unified-form-resolution-and-macro-expansion.md) — **Proposed**:
  one form vocabulary for both engines, in the `clojure-expand` crate:
  - `classify_head` recognizes special forms first, then lets locals and the
    namespace's exclusions, renames and definitions shadow core macros, as on
    the JVM (#1147);
  - one macro-expansion engine, destructuring and `macroexpand` for the
    analyzer and the bootstrap interpreter (#1148–#1154); the interpreter
    keeps its own `for` and `doseq` until #1198 and #1199.
- [0030](adr/0030-bootstrap-aot-semantic-parity.md) — **Proposed**: the
  semantic parity contract between the bootstrap interpreter and the AOT
  pipeline:
  - engines (`jvm`, `aot`, `bootstrap`), contexts (`direct`, `macro-body`,
    `build-time`) and the observables two runs must share;
  - eight allowed differences, each with its reason; every other difference
    is a gap with an issue (#1184–#1190).
- [0031](adr/0031-bootstrap-on-the-c-runtime-values.md) — **Proposed**: the
  bootstrap interpreter keeps its own value model and does not compute with the
  C runtime's values (#1204):
  - a measured PoC found the value layer to be 70% of the interpreter's time,
    with quadratic `conj` and `assoc`, against persistent structures 240×
    faster in the runtime;
  - adoption would need an unsafe boundary, non-LIFO roots, trampolines for
    `longjmp` and `die()`, and a C compiler for `cargo build`, so persistent
    collections in safe Rust (#1279) are adopted instead.
- [0032](adr/0032-runtime-minimum-isa-popcnt.md) — **Proposed**: on x86-64 the C
  runtime is compiled with `-mpopcnt`, so a native executable requires POPCNT
  and refuses a CPU without it at start with a diagnostic and status 1 (#1381).
- [0034](adr/0034-ir-migration-promotion-and-direct-path-retirement.md) —
  **Proposed**: the whole-function IR is completed behind `--ir-opt safe`,
  promoted to the default only after a versioned gate and maintainer approval,
  and the direct path is retired after one release with no open IR-only
  critical defect (#491):
  - compile budgets against `--ir-opt none`: compiler instructions ≤ 1.10× in
    total and ≤ 1.15× per program, RSS ≤ 1.10×, executable and `.text` size
    ≤ 1.00×;
  - an HTTP no-regression rule on instructions per response, throughput, P99,
    and RSS;
  - after the retirement, `--ir-opt none` selects the IR without optional passes.
- [0035](adr/0035-non-moving-young-generation.md) — **Proposed**: a non-moving
  young generation refines ADR-0002 (#1169):
  - sticky mark bits; a young object is promoted where it lies at its first
    survival;
  - a 512-byte card-marking write barrier, `GC_WRITE`, at every mutation point;
  - a minor collection on the young budget, a major collection after the old
    generation grows by about one live heap;
  - `CLJN_GC_VERIFY=1` checks every minor collection against a full mark;
  - implemented by #1173 and #1174, inline allocation in #1172.

## Resumo das decisões

| Área | Implementação atual | Alvo |
| --- | --- | --- |
| Backend | Cranelift AOT + link pelo `cc` do sistema | backend C opcional |
| Macros | expansão de macros de core conhecidas | macros de usuário no bootstrap |
| Valor nativo | fixnums tagueados + ponteiros para objetos GC | especialização/unboxing medidos |
| Memória | mark-sweep preciso, não móvel, single-thread, shadow stack, gerações jovem e velha com barreira por cartões (ADR-0035) | rooting por liveness |
| Bootstrap | primitivas no runtime + core compilado em Clojure | self-hosting parcial |
| Otimização | fast paths inteiros, stores diretos, auto-transient, hoisting e IR escalar `safe` opt-in | whole-function IR, roots virtuais e ABI interna especializada admitidos somente pelos gates Cormen |
| Coleções | lista, trie vetorial, HAMT, sorted map/set por LLRB e transients iniciais | CHAMP e transients com edit tokens |
| Operações de coleção | dispatch fechado por tag para `assoc`/`nth` | capabilities extensíveis com fast paths nativos |
| I/O | active text/byte/stream, filesystem, random-access and supported EDN contracts | complete API/option/error parity under IO_SPEC |
| Plataforma | compilação e link para o host | matriz multiplataforma ampliada |

## Convenções

- `[FATO]`: observado ou verificável.
- `[JVM]`: comportamento da implementação oficial.
- `[DECISÃO]`: escolha arquitetural do projeto.
- `[HIPÓTESE]`: item ainda a validar.
- `[RISCO]`: risco registrado.
- `[FUTURO]`: fora do caminho executável atual.

Estas specs são vivas. A classificação executável da compatibilidade é sempre baseada
no código e nas fixtures atuais, não em itens aspiracionais.

The [reader span contract](READER_SPAN_SPEC.md) (#85) fixes the byte ranges of forms
that reader macros build.

The [reader resource limits](READER_LIMITS_SPEC.md) (#93) bound form nesting in the
compiler and runtime readers and explain why sizes are not limited.

The [explicit reader context API](READER_CONTEXT_SPEC.md) (#70) supplies immutable
namespace/alias/Var/class snapshots. Auto-keywords consume it in #10 through
fixed-context/source APIs; further syntax integration is planned under #11/#20/#24.
