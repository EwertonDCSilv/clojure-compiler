# MEMORY_MODEL.md

Modelo de gerenciamento automático de memória do runtime. Decisão registrada em
[adr/0002-memory-management.md](adr/0002-memory-management.md).

## Requisitos derivados da semântica de Clojure

Clojure produz padrões de alocação específicos (start_spec §9):
- **closures** e **lazy sequences** (podem formar **ciclos**: `(def xs (lazy-seq (cons 1
  xs)))`, closures que se referenciam via atoms/Vars);
- **estruturas persistentes** com **compartilhamento estrutural** intenso (muitos objetos
  imutáveis compartilhados — refcount teria contenção/churn alto);
- **metadata**, **caches** (dispatch/hash), **Vars** (raízes globais de longa duração);
- muitos **objetos temporários** em operações de sequência (garbage de curta vida).

Conclusão `[DECISÃO]`: **reference counting puro é insuficiente** (vaza ciclos de
lazy-seq/closure e sofre churn no sharing). É necessário um **coletor tracing**.

## Comparação de abordagens

| Abordagem | Prós | Contras | Veredito |
| --- | --- | --- | --- |
| Refcount (`Rc`/`Arc`) | simples, determinístico, casa com Rust | vaza ciclos; churn no sharing; contenção `Arc` | só no **interp de bootstrap** |
| Mark-sweep tracing precisa | correto p/ ciclos; sem barreiras (não-móvel) | pausas stop-the-world; fragmentação | **MVP (não-móvel)** |
| Generational | ótimo p/ garbage jovem (seqs) | write barriers, mais complexo | **implementado sem mover** (ADR-0035, #1173, #1174) |
| Incremental/concurrent | pausas menores | muito complexo | **[FUTURO]** |
| Boehm (conservativo) | fácil, sem rooting | impreciso, vaza, dep C | rejeitado (impreciso) |
| MMTk | produção, geracional, pluggável | integração pesada (object model + roots) | **alvo [FUTURO]** |
| Cycle collector sobre refcount | mantém refcount | complexo, ainda churn | rejeitado |
| Arenas | rápido p/ fases | não serve a lifetimes gerais de Clojure | uso pontual (compilador, não runtime) |
| GC próprio | controle total | trabalho/bugs | é o mark-sweep do MVP |

## Decisão MVP

**Coletor tracing mark-sweep, preciso, não-móvel, single-thread**, com **shadow-stack de
roots** (rooting explícito por handles). O plano original previa um crate
`clojure-gc`; o corte executável atual implementa o coletor no runtime C embutido em
`clojure-codegen`.

Por que essas propriedades:
- **Preciso** (não conservativo): sem vazamentos por falsos ponteiros; requer conhecer os
  roots e o layout dos objetos — que controlamos (`Obj` tem cabeçalho + tracer por tipo).
- **Não-móvel** (mark-sweep, sem cópia/compactação): dispensa **write barriers** e
  atualização de ponteiros; simplifica a integração com o código gerado e o FFI. Custo:
  fragmentação (mitigável com free-lists por tamanho; compactação é `[FUTURO]`).
- **Shadow-stack de roots**: o código gerado e o runtime **registram** valores vivos em um
  stack de roots por frame (push na entrada, pop na saída), em vez de escanear a pilha
  nativa (que é dependente de backend/plataforma e frágil com Cranelift). Trade-off:
  disciplina de rooting no runtime/codegen, mas **portável e preciso**. Alternativa de
  stack-map preciso do backend é `[FUTURO]` (depende de suporte de Cranelift).
- **Single-thread**: coletor stop-the-world simples; multithreading + GC concorrente são
  `[FUTURO]` junto com `future`/threads.

## O que o documento fixa

- **Ownership no runtime:** o heap gerenciado é dono dos `Obj`; código Rust do runtime
  segura valores vivos via `Rooted<T>`/handles enquanto manipula. `Value` imediatos não
  são heap. Fixnums, characters and Bytes (#461) are immediates; the collector traces
  only words with low bits `000`.
- **Roots:** (1) Vars/namespaces globais (raízes permanentes); (2) shadow-stack por frame
  de chamada; (3) registradores temporários rooteados durante operações do runtime;
  (4) o valor sendo retornado.
- **Stack scanning:** **não** escaneamos a pilha nativa no MVP (usamos shadow-stack).
- **Preciso vs. conservativo:** preciso.
- **Write barriers:** nenhuma no MVP (não-móvel, não-geracional). Entram com geracional
  `[FUTURO]`.
- **Finalização:** evitada por padrão (não-determinística). Recursos externos (FFI,
  arquivos) usam fechamento explícito / `with-open`-like, **não** finalizers. Finalizers
  fracos ⇒ `[FUTURO]` se necessário. Exception (ADR-0020's bounded finalization,
  #459): the sweep releases the JNI global reference of an unreachable Java handle
  (`T_JAVA`); it runs no Java code and needs no ordering. The sweep consults a per-type
  table and finalizes only types that own something outside the heap: out-of-line text,
  writer, reader and string-builder buffers, byte arrays, Java handles and server
  descriptors (#479).
- **Weak references:** `[FUTURO]` em geral (necessárias para caches de dispatch que não
  devem reter). No MVP, caches são limpáveis ou de tamanho limitado. Exception: the
  keyword intern table (#478) is weak; each collection tombstones the entries of
  unmarked keywords between mark and sweep (see RUNTIME_SPEC, *Keywords internadas*).
- **Thread safety:** N/A no MVP (single-thread). Modelo multi-thread (safepoints, handshake
  de coleção) é `[FUTURO]`.
- **Pausas:** stop-the-world; medir no benchmark de GC pause (PERF). Objetivo MVP: pausas
  aceitáveis para CLIs/serverless; não otimizar prematuramente.
- **Integração com código compilado:** via ABI C — `gc_stack`/`gc_sp` delimitam frames.
  O objeto gerado abre frames de até 16 slots inline (o overflow chama
  `cljn_gc_enter`, que encerra o processo), chama `cljn_gc_enter` para frames maiores e
  restaura `gc_sp` diretamente na saída; alocações no runtime podem disparar coleta.
- **Integração com FFI:** objetos passados a C são **pinados/rooteados** durante a chamada;
  ponteiros crus obtidos de C não são gerenciados (ver
  [NATIVE_INTEROP.md](NATIVE_INTEROP.md)).
- **Comportamento em panic:** panic do Rust (bug) faz unwinding controlado na fronteira
  ABI; o heap é abandonado com segurança (processo tende a abortar de forma limpa) — nunca
  corromper e continuar.
- **Destruição na saída do processo:** na saída normal **não** é preciso coletar tudo (o
  SO recupera a memória); só executar efeitos externos pendentes explícitos (flush de
  stdout). Sem dependência de finalizers para correção.

## Estratégia de validação (protótipos obrigatórios — start_spec §27)

Antes de produção, protótipos descartáveis respondem:
- #5 alocação + tracing básico funcionam;
- #6 shadow-stack roots capturam todos os vivos (teste de ciclos e de seqs longos);
- coleção de `(def xs (lazy-seq (cons 1 xs)))` sem vazar; `(reduce + (take 1e6 (range)))`
  em memória O(1).
Testes de stress/ciclos/retenção e uso de **Miri** nos blocos `unsafe` do GC — ver
[TESTING_STRATEGY.md](TESTING_STRATEGY.md).

## Estado da implementação (2026-07-26)

`[FATO]` O runtime **compilado** (`src/compiler/clojure-codegen/runtime/`, amalgamado por
`src/compiler/clojure-codegen/runtime.c`) já implementa o
**coletor mark-sweep preciso, não-móvel, single-thread com shadow-stack de roots**
descrito acima:

- **Roots**: generated code (`clojure-codegen`) maintains a shadow stack. Functions
  with local slots or a temporarily rooted heap result delimit a frame inline (at most
  16 slots) or through `cljn_gc_enter`, and restore `gc_sp` directly on exit; proven
  balanced zero-slot functions omit the frame according to
  [ADR-0017](adr/0017-selective-zero-slot-gc-frames.md). Locals and temporaries use
  direct loads/stores in `gc_stack`/`gc_sp`; generated objects do not import
  `cljn_gc_push`, `cljn_gc_popn`, or `cljn_gc_set` on the common path. The collector
  scans `[0, gc_sp)` and **never** scans the native stack.
- **Objetos** de até 544 bytes vivem em slabs de 1 MiB segregados por classe de
  tamanho de 16 bytes, com um bitmap de alocação e um de marca por slab (#1316);
  o limite cobre um nó cheio da HAMT, de 536 bytes (#1175). Um slab ocioso, sem
  nenhuma alocação, por duas coletas seguidas volta ao sistema quando os ociosos
  passam dos em uso mais quatro, salvo o mais novo da classe (#1170);
  objetos maiores são alocações diretas numa lista própria, com a marca no header.
  `mark` itera a cauda de listas (não recursa) para não estourar a pilha em listas
  longas. After marking, the collection frees every allocated, unmarked object by
  the bitmaps, finalizing those that own a native resource, and leaves each slab
  unswept: an allocation whose free list is empty sweeps the next slab of its size
  class, returning its free slots to that list. No phase walks the live objects or a
  list of all objects.
- **Collection trigger:** allocations collect once either base limit is spent:
  100,000 objects or 3 MiB of charged bytes. The previous byte budget was
  4 MiB (#474). Charged bytes include object storage, owned text and byte-array
  payloads; writer and string-builder buffers remain outside this counter.
  Both limits scale with the live heap (#1010): a collection retaining `live`
  objects multiplies the object limit by `live / 100000 + 1` and the byte limit
  by `live bytes / 3 MiB + 1` (#1105). Live bytes count the size classes of the
  surviving objects; direct allocations and owned text are left out, so the
  byte limit never exceeds one scaled from exact bytes. The limits are
  calculated once after marking, with saturated multiplication, and allocation
  safepoints compare the counters against the stored limits. This preserves
  amortized linear collection work for a growing live heap.
  `CLJN_GC_STRESS=1` collects at every allocation safepoint to verify rooting;
  `CLJN_GC_OFF=1` disables collections for diagnostics.
- **Validação**: a suíte e2e roda sob `CLJN_GC_STRESS=1` (coleta a cada alocação) e
  mantém a saída correta — evidência de que o rooting é preciso (rooting incorreto
  liberaria valor vivo). Medida de reclamação: loop alocando 10M cons descartáveis →
  RSS ~6 MB **com** GC vs. ~470 MB **sem** (`CLJN_GC_OFF=1`).

Ainda `[FUTURO]` (conforme o caminho de evolução): geracional/write-barriers, móvel/
compactação, multi-thread/concorrente (possivelmente MMTk). O interpretador de bootstrap
segue com `Rc` (conforme previsto). O rooting do código compilado ainda é eager; o
próximo refinamento posiciona roots usando liveness somente nos safepoints de alocação.

## Caminho de evolução

MVP (mark-sweep não-móvel, single-thread) → geracional + write barriers (garbage jovem de
seqs) → móvel/compactação → multi-thread + concorrente, possivelmente adotando **MMTk**
como implementação (mantendo a fronteira de rooting estável para não reescrever codegen).
