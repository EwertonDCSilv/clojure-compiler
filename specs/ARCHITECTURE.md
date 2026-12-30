# Arquitetura do compilador

O `clojure-compiler` é um workspace Cargo modular. Seu binário é `clojure-native`.
Esta página descreve a árvore executável atual; componentes planejados aparecem em uma
seção separada.

## Fluxo atual

```text
Source (.clj, UTF-8)
  │
  ▼
clojure-reader ──► forms + spans
  │
  ▼
expansão de macros conhecidas + clojure-analyzer
  │                  └──► scopes, closures, aridades, recur, records, protocols
  ▼
Program / Expr analisado
  │
  ▼
clojure-codegen ──► Cranelift IR ──► objeto do host
  │
  ▼
cc + runtime C embutido
  │
  ▼
executável autônomo, sem JVM e sem .class
```

O interpretador de bootstrap é um caminho paralelo usado pelos comandos `eval` e `run`.
O core compilável em `src/compiler/clojure-native-cli/src/core_compiled.clj` é analisado junto
com o programa do usuário em todo `build`.

No snapshot documentado em
[`73f6dd4`](https://github.com/EwertonDCSilv/clojure-compiler/commit/73f6dd4c485f204a7d9ad18324b5f07787e4d89a),
o analyzer também executa um pós-passe conservador de unicidade para acumuladores de
vetor. O primeiro subconjunto interprocedural propaga um parâmetro linear entre funções
de topo; ausência de prova mantém o caminho persistente.

## Crates atuais

| Crate | Responsabilidade |
| --- | --- |
| `clojure-span` | `SourceId`, posições e spans |
| `clojure-diagnostics` | diagnósticos estruturados e renderização |
| `clojure-syntax` | forms, símbolos, keywords e metadata de leitura |
| `clojure-expand` | vocabulário de formas comum ao analyzer, ao interpretador e à expansão de macros da CLI (`core_names`, `head`, `scope`), expansores das macros do core (`macros`) e destructuring (`destructure`), épico #1143 |
| `clojure-reader` | tokenizer, reader macros e parser |
| `clojure-value` | representação de valores do interpretador |
| `clojure-interp` | interpretador tree-walking de bootstrap |
| `clojure-analyzer` | resolução léxica, AST, macros conhecidas e validações |
| `clojure-ir` | optional verified scalar IR, opt-in through `--ir-opt safe` |
| `clojure-ir-lower` | whole-program AST → IR lowering of every analyzer construct (values, control flow, calls, closures, primitive calls and type tests, `try`, globals, records, and dispatch), plus the primitive catalog; not used by builds yet |
| `clojure-codegen` | codegen Cranelift, backend do IR (ainda sem uso nos builds) e runtime C embutido |
| `clojure-native-cli` | comandos `read`, `eval`, `run` e `build` |
| `clojure-test-support` | conformidade, schema, checksums, oracle e relatórios |

## Dependências e fronteiras

- `span`, `diagnostics` e `syntax` são crates de dados.
- O reader não depende do analyzer nem do codegen.
- `clojure-expand` depende só de `span`, `syntax` e `diagnostics`; o analyzer, o interpretador e a CLI
  dependem dele, e ele não depende de nenhum dos três.
- O interpretador usa `clojure-value`; ele não compartilha a ABI de `Value` do runtime C.
- O analyzer recebe forms e produz a representação consumida pelo codegen.
- O codegen incorpora os fragmentos de `clojure-codegen/runtime/` na ordem declarada.
  O build padrão compila cada módulo do runtime como unidade C própria e liga ao objeto
  Cranelift só os módulos do plano de link (ver [Módulos do runtime](#módulos-do-runtime)).
  `CC` explícito, a ponte JVM e o fallback compilam todos os fragmentos como uma única
  unidade C. `clojure-codegen/runtime.c` permanece como entrada amalgamada compatível
  para compilação e ferramentas C diretas.
- A CLI fica no topo e orquestra os caminhos de leitura, interpretação e build.
- `clojure-test-support` executa o produto pela interface pública da CLI.

## Runtime ABI

O código gerado chama o runtime por ABI C. `Value` nativo é uma palavra do tamanho de
ponteiro, com fixnums tagueados e ponteiros para objetos GC. Funções Clojure usam a
convenção uniforme `(self, argc, argv)`.

O runtime fornece:

- alocação e GC mark-sweep;
- strings, cons, vetores, maps, sets e records;
- closures, aridade, `apply` e dispatch de protocolos;
- operações de coleção, streams, arquivos textuais e o reader de runtime;
- slow paths de tipo, overflow e divisão.

Fast paths numéricos e operações da shadow stack são gerados diretamente sempre que
possível.

Vetores literais constantes compostos apenas por imediatos são cacheados por site de
codegen. O cache pertence ao runtime e é marcado como raiz permanente em toda coleta.
Literais dinâmicos não participam dessa otimização.

## Módulos do runtime

O runtime C é dividido em módulos declarados em `clojure_codegen::runtime_modules::MODULES`:
`core`, `math`, `regex`, `io`, `reader`, `http` e `process`. Cada módulo tem uma lista de
fragmentos, dependências, versão de ABI e bibliotecas de plataforma.

- **Fonte única da ABI.** `runtime/abi.tsv` declara as funções e os dados que o código
  gerado importa (#1209). `make runtime-abi` gera `runtime/01_abi.c` a partir dela, e o
  codegen declara as importações pela mesma tabela. A quinta coluna registra o efeito de
  GC de cada função (`alloc`/`noalloc`, #1263), e a sexta, os efeitos de chamada
  (`throw`, `io`, `state` ou `none`, #502). Ambas são derivadas e verificadas pelo grafo
  de chamadas do runtime (`make runtime-abi-gc`).
- **Seleção.** O codegen registra os símbolos do runtime que o objeto importa. O
  `link_plan` os mapeia, pelo inventário `config/runtime-inventory.tsv`, para módulos e
  bibliotecas (#1207). `core` entra sempre. Os demais entram por símbolo ou por
  dependência, e `-lm` só entra com `math`.
- **Registro.** O GC alcança estado de módulos opcionais só por raízes e finalizadores
  registrados na primeira utilização (#1208). O `core` não referencia nenhum outro
  módulo.
- **Build por módulo.** Cada módulo é uma unidade C: `00_types.c`, `01_abi.c`,
  `02_internal.c` e os fragmentos do módulo, sob `CLJN_SPLIT_RUNTIME`. Os pontos de
  entrada internos compartilhados viram globais ocultos (`CLJN_INTERNAL`). A CLI guarda
  um objeto por módulo no cache, com lock entre processos (#1210).
- **Código compilado.** Funções do core compilado alcançáveis desde a inicialização não
  podem chegar a um módulo opcional que o programa não usa. Um programa sem regex, rede
  ou core.async não tem símbolos deles (#1212–#1214, #1277).

`clojure-native build --link-report ARQUIVO` grava os módulos ligados e o motivo de cada
um (#1211).

### Gate de promoção

`make runtime-modules-check` é o gate do modelo de módulos, e o `pre-release-check` o
executa depois de `make compatibility` (#1215). Ele verifica:

- se o inventário do runtime está atualizado (`make runtime-inventory-check`);
- se cada módulo compila sozinho e liga com o `core`, com
  `-Wall -Wextra -Werror` (`tests/runtime_c.rs`);
- os contratos de `tests/link_report.rs`:
  - o relatório de link e as dependências ELF;
  - a ausência de símbolos de regex, rede e core.async num programa simples;
  - o limite de tamanho de `(println (+ 20 22))`.

Um módulo novo precisa de entrada em `MODULES`, fragmentos listados no inventário e
nenhuma referência a partir do `core`. Os fragmentos do coletor (`10_gc.c`,
`11_gc_heap.c`, `12_gc_generations.c`) são um item próprio do manifesto,
`GC_FRAGMENTS`, mas continuam no `core`, então o plano de link não muda (#1170). Um ponto de entrada interno usado por outro
módulo precisa estar declarado em `02_internal.c`.

O gate proposto em [IO_SPEC](IO_SPEC.md) preserva essa fronteira: handles, buffers e
syscalls ficarão atrás da ABI C, enquanto opções, macros de lifecycle e readers
derivados serão implementados em Clojure. A [ADR-0007](adr/0007-native-io-and-runtime-reader.md)
registra as alternativas. Essa arquitetura ainda não é uma capacidade executável,
exceto pelo baseline de saída.

## Persistência e memória

Vetores usam trie bitmap de 32 vias. Mapas e sets começam compactos e promovem para
HAMT. Todas essas coleções são imutáveis e preservam estrutura não alterada por
path-copying.

`mapv`, `into` e acumuladores cuja unicidade é provada usam o vetor transient estrutural
durante a construção e voltam à representação persistente na fronteira de escape.

The GC is precise, non-moving, and single-threaded. Functions with local slots or a
temporarily rooted heap result open a shadow-stack frame and close it by restoring
`gc_sp`. Frames of at most 16 slots are entered inline, with a cold call to
`cljn_gc_enter` only on overflow; larger frames call `cljn_gc_enter`. Proven balanced
zero-slot functions omit the frame according to
[ADR-0017](adr/0017-selective-zero-slot-gc-frames.md). Generated code updates
intermediate slots through direct loads and stores. The collector does not scan the
native stack.

## Componentes planejados

Os nomes a seguir aparecem em documentos históricos, mas ainda não são crates do
workspace:

- `clojure-ir`: optional verified optimization IR and compiler-owned passes specified
  by [OPTIMIZATION_IR_SPEC](OPTIMIZATION_IR_SPEC.md) and
  [ADR-0014](adr/0014-optional-optimization-ir.md);
- `clojure-macroexpander`: macros de usuário em build-time;
- `clojure-loader` e `clojure-project`: namespaces e projetos multi-arquivo;
- `clojure-ffi`: interop C;
- primitivas ABI para streams, arquivos e filesystem descritas em
  [IO_SPEC](IO_SPEC.md);
- crates Rust separados para GC, runtime e coleções persistentes;
- backend C alternativo e linker dedicado.

Eles só devem ser introduzidos quando a separação trouxer uma fronteira testável melhor
que o corte atual.

## Plataformas

O build atual gera objeto e executável para o host suportado por Cranelift e pelo
compilador C disponível. Linux x86_64 é o ambiente exercitado no repositório. Windows,
macOS, ARM64 e cross-compilation permanecem metas de matriz; não são afirmados como
plataformas validadas até existirem jobs e fixtures ativos.

O gate de I/O é ainda mais estreito: Linux x86_64 é sua primeira plataforma
bloqueante, com operação síncrona, bloqueante e UTF-8 estrito.

## Upstream protocol prerequisite

Top-level `extend-protocol` expands into existing `extend-type` declarations. Nil
uses the existing dispatch ABI, preserving nominal record identity. The unchanged
Pedestal protocol source is executable in normal/GC-stress conformance; the full
namespace graph and native adapter remain planned in
[ROADMAP_PEDESTAL.md](ROADMAP_PEDESTAL.md). Shared contributor rules and technical
book references are indexed by [AGENTS.md](../AGENTS.md).
