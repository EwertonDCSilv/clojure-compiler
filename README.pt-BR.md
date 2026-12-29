<p align="center">
  <img src="docs/assets/logo.svg" alt="clojure-native" width="112">
</p>

<h1 align="center">clojure-compiler</h1>

<p align="center"><strong>Clojure compilado em código nativo. Sem JVM.</strong></p>

<p align="center">
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/ci.yml/badge.svg?branch=master"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/container.yml"><img alt="Imagem do compilador" src="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/container.yml/badge.svg?branch=master"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/releases"><img alt="Release" src="https://img.shields.io/github/v/release/EwertonDCSilv/clojure-compiler?include_prereleases&sort=semver&label=release&color=b8f34b&labelColor=0b1612"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/pkgs/container/clojure-compiler"><img alt="GHCR" src="https://img.shields.io/badge/ghcr.io-clojure--compiler-2496ED?logo=docker&logoColor=white&labelColor=0b1612"></a>
  <a href="tests/conformance"><img alt="Conformidade" src="https://img.shields.io/badge/conformidade-913%20ativos-b8f34b?labelColor=0b1612"></a>
  <a href="Cargo.toml"><img alt="Rust" src="https://img.shields.io/badge/rust-1.74%2B-orange?logo=rust&labelColor=0b1612"></a>
  <a href="https://clojure.org/releases/downloads"><img alt="Clojure" src="https://img.shields.io/badge/Clojure-1.12.5-5881D8?logo=clojure&logoColor=white&labelColor=0b1612"></a>
  <a href="Cargo.toml"><img alt="Licença" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?labelColor=0b1612"></a>
  <a href="https://ewertondcsilv.github.io/clojure-compiler/"><img alt="Site" src="https://img.shields.io/badge/site-github.io-0b1612?logo=github&labelColor=0b1612"></a>
</p>

[English](README.md) · [Português (Brasil)](README.pt-BR.md)

[Site do projeto](https://ewertondcsilv.github.io/clojure-compiler/) ·
[Código-fonte](https://github.com/EwertonDCSilv/clojure-compiler)

Compilação nativa de Clojure sem JVM, construída com Rust, Cranelift e um runtime C
compacto. O repositório se chama `clojure-compiler`; seu binário de linha de comando se
chama `clojure-native`.

> Projeto experimental em desenvolvimento ativo. Ele implementa um subconjunto
> documentado de Clojure e ainda não está pronto para produção.

> Snapshot auditado da implementação:
> [Reader #10](https://github.com/EwertonDCSilv/clojure-compiler/issues/10), based on `086767e`
> (2026-11-28).
> Consulte a [política do snapshot e as medições atuais](docs/SNAPSHOT.md).

## Visão geral

O `clojure-native` lê, interpreta e compila antecipadamente código-fonte Clojure para
executáveis nativos autônomos. O programa gerado não precisa de JVM em tempo de
execução: o Cranelift produz um objeto nativo, que é linkado com o runtime C embutido.

O repositório funciona tanto como implementação quanto como registro arquitetural.
Especificações, limites de compatibilidade, planos de implementação e decisões
arquiteturais ficam em [`specs/`](specs/README.md).

## Documentação

| Guia | Conteúdo |
| --- | --- |
| [`docs/README.md`](docs/README.md) | Índice documental e política de fonte de verdade |
| [`docs/overview.md`](docs/overview.md) | Recursos e limitações atuais |
| [`docs/usage.md`](docs/usage.md) | CLI, Makefile, instalação, testes e benchmarks |
| [`docs/architecture.md`](docs/architecture.md) | Crates, pipeline AOT, runtime e GC |
| [`docs/SNAPSHOT.md`](docs/SNAPSHOT.md) | HEAD auditado, commit medido e resultados atuais |
| [`CHANGELOG.md`](CHANGELOG.md) | Trabalho ainda não lançado e histórico das releases |
| [Reader context API](specs/READER_CONTEXT_SPEC.md) | Immutable resolution snapshot, structural mode and planned syntax consumers |
| [`specs/conformance/README.md`](specs/conformance/README.md) | Contrato executável de compatibilidade A–E |
| [`specs/PEDESTAL_NATIVE_CONNECTOR_SPEC.md`](specs/PEDESTAL_NATIVE_CONNECTOR_SPEC.md) | Connector HTTP nativo planejado e subconjunto compatível com Pedestal |
| [`specs/ROADMAP_PEDESTAL.md`](specs/ROADMAP_PEDESTAL.md) | Original Pedestal namespaces → native connector; delivered slice and planned work |
| [Pinned upstream corpus](tests/upstream/pedestal/0.8.2-beta-10/README.md) | Dependency lock, original sources and reproducible native blockers |
| [`benchmarks/README.md`](benchmarks/README.md) | Catálogo e metodologia de 98 cargas de desempenho Native × JVM |

## Recursos atuais

- Reader com spans de código-fonte, macros de leitura, suporte a Unicode e diagnósticos
  determinísticos.
- [Syntax quote](specs/SYNTAX_QUOTE_SPEC.md) expands templates, unquote/splicing,
  metadata and scoped gensyms with explicit source resolution (#11). Os templates rodam
  em build-time dentro de macros do usuário (#212/#213); dados com `quote`, símbolos e
  templates em runtime compilam nativamente (#214).
- [Regex literals](specs/REGEX_READER_SPEC.md) retain typed opaque patterns and raw
  escapes (#13). Bootstrap data preserves their identity; native matching and closed-
  pattern validation remain planned.
- Interpretador de bootstrap usado por `eval`, scripts e infraestrutura de macros.
- Geração AOT com Cranelift para executáveis nativos autônomos.
- Carregamento estático de fontes multi-arquivo com globais de topo qualificados por
  namespace; formas `ns` aceitam aliases em `:require`, `:refer`, `:refer :all` e `:use`.
- Macros do usuário (`defmacro`) no mesmo namespace e em namespaces requeridos,
  expandidas em build-time pelo interpretador de bootstrap, que também lê configuração
  de build (`System/getenv`).
- Funções, closures, funções de ordem superior, aridades fixas, variádicas e múltiplas,
  além de `apply`.
- `if`, `do`, `let`, `loop/recur`, recursão direta, `case`, `cond`, `condp`, `for`,
  `doseq`, macros de threading e condicionais (`->`, `cond->`, `some->`, `when-let`,
  `if-some`, ...), destructuring sequencial e associativo (inclusive `& {:keys ...}`)
  e `fn` nomeada autorreferente.
- Fixnums tagueados com fast paths nativos verificados para `+`, `-`, `*`, `quot`,
  `mod`, `inc`, `dec` e comparações inteiras.
- Strings, listas, keywords, vetores persistentes e mapas/sets persistentes híbridos.
  Vetores usam trie bitmap de 32 vias; mapas/sets pequenos promovem para HAMT de 32 vias.
- Strings indexadas em unidades UTF-16 sobre armazenamento WTF-8, como na JVM (`count`,
  `nth`, `subs`, `clojure.string/index-of`, inclusive caracteres astrais); strings,
  mapas e records são sequências; keywords, símbolos, mapas, sets e vetores podem ser
  chamados como funções.
- Mapas e sets ordenados apoiados em árvore rubro-negra persistente inclinada à esquerda.
- Vetores transientes com construção mutável em lote, além de wrappers transientes de
  map/set com `transient`, `persistent!`, `conj!`, `assoc!` e `dissoc!`.
- `mapv` e `into` constroem por transientes estruturais. Um passe conservador do
  analyzer também promove acumuladores frescos de vetor em loops, incluindo o primeiro
  padrão suportado de parâmetro linear interprocedural.
- Vetores literais constantes formados somente por imediatos são construídos uma vez
  por site compilado, mantidos em cache e registrados como roots permanentes do GC.
- Records e protocolos com `defrecord` (métodos inline, `->Nome`, `map->Nome`),
  `defprotocol`, `extend-type`, `extend-protocol` no topo (incluindo alvos `nil`),
  `satisfies?`, `record?` e `type`. Implementações de protocolos
  aceitam atualmente métodos de aridade única com parâmetros simples.
- `throw` e `try`/`catch`/`finally` nativos, incluindo unwind aninhado e capturas
  léxicas seguras sob GC.
- Dispatch de multimétodos por valor com `defmulti`, `defmethod`, fallback `:default`
  e funções de dispatch keyword.
- `clojure.core` compilado com cerca de 105 funções sobre ~160 primitivas do runtime:
  funções de sequência (`map`, `filter`, `reduce` com `reduced`, `partition-by`,
  `group-by`, ...), de mapas e strings (`subs`, subconjunto de `format`), referências
  (`atom`, `swap!`, `volatile!`, `delay`, `memoize`), Vars `^:dynamic` do usuário com
  `binding` e reflexão de namespaces (`resolve`, `ns-resolve`, `find-ns`).
- `clojure.string` (sem regex), `clojure.set`, `clojure.walk`, `clojure.zip`,
  `clojure.data`, `clojure.core.reducers` (`fold` sequencial),
  `clojure.java.browse`, a parte de relatório de erros de `clojure.repl`,
  `clojure.main` e `clojure.stacktrace`, subconjunto de
  `clojure.pprint`, `clojure.edn/read-string` e `clojure.java.io` sobre o `cljn.io`
  nativo (arquivos, diretórios, streams de texto e bytes, acesso aleatório, symlinks)
  e `cljn.process` (`getenv`, `cwd`).
- GC mark-sweep preciso, não móvel e single-thread com shadow stack de roots gerado.
- Loads/stores diretos na pilha de roots no código gerado, retirando chamadas auxiliares
  dos caminhos quentes.
- O runtime C está separado por subsistema para manutenção, mas continua compilado como
  uma única unidade de tradução com a mesma ABI.
- Servidor HTTP nativo `cljn.pedestal.*`, com roteamento, interceptors síncronos,
  parsing HTTP/1.x, serialização e testes de lifecycle.
- O namespace original `io.pedestal.service.protocols` do Pedestal compila e executa
  sua extensão para nil normalmente e sob GC stress. A aplicação upstream completa
  e sua integração com o connector nativo seguem no
  [roadmap](specs/ROADMAP_PEDESTAL.md).

Ainda não disponível nativamente: interop Java (o registro da
[ADR-0021](specs/adr/0021-native-host-class-registry.md) está sendo entregue por
fatias), regex, sequências lazy ou infinitas, bignums e ratios, threads, futures e
`core.async`, `eval` e `require` em runtime, metadados e `catch` por classe. Das 44
fontes fixadas do Pedestal upstream, 4 compilam hoje.

O estado detalhado está em [`specs/README.md`](specs/README.md). O roteiro de otimização
e sua decisão arquitetural estão em [`specs/optime.md`](specs/optime.md) e na
[`ADR-0006`](specs/adr/0006-codegen-optimization.md). O estudo de alocação e a decisão
interprocedural parcialmente implementada estão na
[`ADR-0009`](specs/adr/0009-benchmark-performance-study.md) e na
[`ADR-0010`](specs/adr/0010-interprocedural-ephemeral-vectors.md).
O gate proposto de I/O nativo está separado na
[`IO_SPEC`](specs/IO_SPEC.md) e na
[`ADR-0007`](specs/adr/0007-native-io-and-runtime-reader.md); hoje só estão entregues
os casos de conformidade marcados como `active`.

## Requisitos

- Rust e Cargo compatíveis com Cargo.lock (Cranelift exige Rust 1.94;
  este snapshot foi validado com Rust 1.97.1).
- GNU Make.
- Python 3.9+ (somente biblioteca padrão) para o corpus offline em `make test`.
- Um compilador C disponível como `cc` ou configurado pela variável de ambiente `CC`.
- GNU `time` em `/usr/bin/time` para os benchmarks.
- `cargo-llvm-cov` e o componente Rust `llvm-tools-preview` para `make coverage`,
  `make all` e `make ci`.
- Java para a comparação opcional `make benchmarks-compare` com Clojure/JVM. Os
  relatórios de referência usam Java 21; `curl` e rede são necessários somente para
  preencher o cache de artefatos na primeira execução.
- Uma plataforma host suportada pela configuração atual do Cranelift e do linker nativo.

## Compilar o compilador

```bash
make release
./target/release/clojure-native --help
```

Use `make help` para listar os alvos de build, qualidade, testes, compatibilidade,
benchmarks e instalação.

A [imagem Docker experimental](docs/container.md) oferece uma alternativa de
instalação para Linux amd64: `make container-build container-test`.
A publicação no GitHub ficará disponível após a integração do workflow em `master`.

## Instalar no Linux

```bash
make install
~/.local/bin/clojure-native --help
```

O destino padrão é `~/.local/bin`. Garanta que ele esteja no `PATH` ou altere o destino
com `PREFIX=/usr/local`, `BINDIR=/outro/bin` e, para empacotamento, `DESTDIR`. Uma
instalação global pode usar `sudo make install PREFIX=/usr/local`.

## Compilar e executar um programa nativo

```bash
./target/release/clojure-native build examples/hello.clj -o hello-native
./hello-native
```

Saída esperada:

```text
Hello from native Clojure
```

A otimização do Cranelift pode ser escolhida com `--opt-level none`, `speed` ou
`speed-and-size`. O padrão atual é `none`; os modos otimizados continuam explícitos
enquanto suas regressões nos benchmarks são investigadas.

A IR mantida pelo compilador pode ser ativada explicitamente com `--ir-opt safe`. A
implementação parcial atual otimiza ilhas escalares verificadas e propaga fatos
conservadores de fixnum por loops e chamadas diretas que não escapam. O gate Cormen com
sete pares e escala 25 passou, com melhorias medianas de 4,32% em wall e 4,35% em CPU;
`--ir-opt none` permanece como padrão.

A ADR-0015 possui um candidato diagnóstico adicional:
`--ir-opt safe --ir-experiment adr15`. Ele adiciona regiões fixnum sem tag, frames de
roots compactos e entradas especializadas para chamadas diretas. O candidato continua
fora de `safe`: o primeiro gate completo registrou razões candidato/controle de 1,0066
em wall e 1,0054 em CPU, em vez do ganho de 3% exigido, e ultrapassou o teto de
estimativa pontual por caso. `--ir-stats relatorio.json` grava métricas estruturais
agregadas e determinísticas.

## Outros comandos da CLI

```bash
# Imprime as forms produzidas pelo reader
./target/release/clojure-native read examples/hello.clj

# Avalia uma expressão com o interpretador de bootstrap
./target/release/clojure-native eval '(reduce + 0 (range 10))'

# Executa um arquivo-fonte pelo interpretador
./target/release/clojure-native run examples/demo.clj
```

## Testes e validação

```bash
make quality
make coverage
make compatibility
make benchmarks

# Executa todos os gates locais acima
make all

# Reproduz os comandos usados pelo GitHub Actions
make ci
```

O gate de lint Clojure usa uma versão de `clj-kondo` fixada e validada por checksum. No
Linux x86_64, o script instala a ferramenta em `target/tools/` quando necessário; em
outras plataformas, instale `clj-kondo` e exponha o executável no `PATH` ou em
`CLJ_KONDO_BIN`. Fixtures de conformidade deliberadamente inválidas ficam fora, mas os
dois cores de bootstrap, exemplos, benchmarks de algoritmos e o oracle JVM são
verificados com warnings tratados como erro.

A matriz executável de compatibilidade contém 959 casos nos níveis A–E:
913 ativos, 23 falhas esperadas e 23 pendentes. As contagens são verificadas por
`make compatibility`. Os níveis D e E
agora incluem recortes executáveis de bibliotecas puras e aplicações autônomas, além de
lacunas esperadas concretas e inventário de projetos, incluindo uma API HTTP Hello
World em Pedestal e 13 exemplares conceituais oficiais do Exercism. A matriz também
abrange toda a superfície proposta de I/O: os recortes implementados estão ativos e as
lacunas executáveis restantes continuam como falhas esperadas. A verificação roda
offline e sem JVM, confere a integridade das fixtures e grava relatórios em
`target/conformance/`.

O progresso da sintaxe do Reader usa um denominador separado e congelado do Clojure
1.12.5, impedindo que uma sintaxe sem fixture desapareça do cálculo. O catálogo inicial
possui 46 capacidades e 129 cenários aplicáveis de caso normal, limite e erro: 96,12%
têm evidência nativa ativa e 87,60% têm igualdade estrita comprovada com a JVM.

```bash
make reader-syntax-coverage
make compatibility-list CONFORMANCE_ARGS="--level A"
make compatibility-list CONFORMANCE_ARGS="--namespace clojure.core"
make compatibility
```

Consulte
[`specs/conformance/READER_SYNTAX_COVERAGE.md`](specs/conformance/READER_SYNTAX_COVERAGE.md)
para as fórmulas e [`specs/conformance/README.md`](specs/conformance/README.md) para
filtros, checksums, relatórios e o oracle manual opcional com Clojure/JVM 1.12.5.

## Benchmarks

As três suítes têm um runner nativo e um runner de comparação. Seus CSVs registram
tempo de parede, tempo de CPU e pico de memória:

Comece pelo [catálogo central de benchmarks](benchmarks/README.md) para consultar a
metodologia, as métricas, os relatórios e os links diretos para os 98 casos de desempenho.

```bash
make benchmarks
make benchmarks-compare
make benchmarks-charts

# Filtra uma suíte mantendo a mesma entrada
make benchmarks-cracking CRACKING_ARGS="--chapter 08 --scale 10"
```

- [`benchmarks/cracking`](benchmarks/cracking/README.md): 60 casos organizados por
  capítulo, inspirados em *Cracking the Coding Interview*.
- [`benchmarks/cormen`](benchmarks/cormen/README.md): 30 casos de algoritmos no estilo
  CLRS, com validação por checksum.
- [`benchmarks/exercism`](benchmarks/exercism/README.md): oito soluções públicas com
  cargas determinísticas Native × JVM. O inventário mais amplo de suporte às 114
  soluções é mantido separadamente pela suíte de conformidade.

A referência Native × JVM publicada usa o compilador `12dc182`, medido em
2026-12-25 na escala 25×, com medianas por caso de dez rodadas completas. Exercism
fixa a revisão upstream `4a4c4fd`.

| Suíte | Parede nativo/JVM | CPU nativo/JVM | RSS mediano nativo/JVM |
| --- | ---: | ---: | ---: |
| Cracking | 2,74 / 22,39 s | 2,61 / 47,79 s | 2,0 / 120,1 MiB |
| Cormen/CLRS | 6,75 / 16,20 s | 6,67 / 30,45 s | 5,0 / 273,0 MiB |
| Exercism | 7,24 / 8,16 s | 7,22 / 11,88 s | 5,0 / 428,9 MiB |

Os 98 checksums coincidem. As medições foram refeitas com `make pre-release-check`: dez rodadas completas,
980 comparações Native/JVM validadas, novos dados e 18 SVGs regenerados. A
[proveniência](benchmarks/results/native-jvm-metadata.json) registra os hashes do
compilador, das entradas e das amostras brutas.

A [comparação nativa pareada de 2026-11-28](benchmarks/cormen/results/issue-196/README.md)
compara master `6568db6` com a branch integrada `da33eff`: 30 casos Cormen,
sete pares alternados, escala 25 e 420 amostras válidas. As razões pareadas de
parede/CPU são 0,9794/0,9793; os intervalos de 95% incluem empate. Não há ganho global
ou regressão por caso/capítulo estatisticamente confirmados. Gate de promoção:
**NOT PROMOTED**. Essa comparação não substitui a referência Native × JVM.

## Estrutura do projeto

O repositório é um workspace Cargo. Os crates Rust ficam em `src/compiler/`, os
namespaces Clojure compilados em `src/stdlib/`, e os demais diretórios de primeiro nível
servem à verificação, à medição de desempenho ou à documentação.

```text
clojure-compiler/
├── src/
│   ├── compiler/        Crates Rust do workspace: reader → analyzer → IR → codegen → CLI
│   └── stdlib/          Namespaces Clojure nativos (cljn.*, clojure.edn/string/java.io)
├── tests/
│   ├── conformance/     Matriz executável de compatibilidade A–E e oracle JVM
│   ├── differential/    Comparações diferenciais Nativo × JVM
│   ├── upstream/        Fontes upstream fixadas e sem alterações (Pedestal)
│   └── scripts/         Testes e fixtures dos scripts do repositório
├── benchmarks/          Suítes Cracking, Cormen, Exercism e HTTP, com relatórios de resultados
├── examples/            Programas Clojure curtos usados nos guias e em smoke tests
├── specs/               Especificações, planos, registro de riscos e ADRs
├── docs/                Guias de uso, snapshot auditado e site do projeto
├── scripts/             Automação de qualidade, cobertura, conformidade e benchmarks
├── config/              Baselines de cobertura e de tamanho de arquivos Rust usadas nos gates
├── .github/             Workflow de CI, Dependabot e template de pull request
├── .githooks/           Hooks de pre-commit e pre-push
├── Makefile             Ponto de entrada único para build, qualidade, testes e benchmarks
└── Cargo.toml           Membros do workspace e dependências compartilhadas
```

### Crates do compilador (`src/compiler/`)

Listados na ordem do pipeline. Os contratos de cada componente estão indexados em
[`docs/architecture.md`](docs/architecture.md) e
[`specs/COMPILER_PIPELINE.md`](specs/COMPILER_PIPELINE.md).

| Crate | Responsabilidade |
| --- | --- |
| `clojure-span` | Armazenamento de fonte UTF-8, spans em bytes e posições de exibição |
| `clojure-diagnostics` | Códigos de diagnóstico estáveis e renderização determinística |
| `clojure-syntax` | Formas do reader com spans e representação de metadados |
| `clojure-expand` | Vocabulário de formas compartilhado pelo compilador e pelo interpretador de bootstrap: como um símbolo nomeia uma forma ou macro de `clojure.core`, os expansores das macros do core e o destructuring |
| `clojure-reader` | Tokenização, reader macros, syntax quote e parsing de formas |
| `clojure-value` | Valores do interpretador de bootstrap |
| `clojure-interp` | Interpretador de bootstrap usado por `eval`, `run` e pela infraestrutura de macros |
| `clojure-analyzer` | Expansão de macros, resolução léxica, closures, `recur`, records, protocolos e análise de transients |
| `clojure-ir` | IR escalar opcional com verificação (`--ir-opt safe`) |
| `clojure-ir-lower` | lowering AST → IR do programa inteiro, para toda construção do analisador (valores, controle de fluxo, chamadas, closures, chamadas de primitiva e testes de tipo, `try`, globais, registros e dispatch), e catálogo de primitivas; ainda não usado pelos builds |
| `clojure-codegen` | Lowering Cranelift, frames de GC e emissão de objeto, mais o backend do IR para código escalar, chamadas e closures, ainda não usado pelos builds; o runtime C embutido fica em `runtime/` |
| `clojure-native-cli` | Comandos `read`, `eval`, `run` e `build`; embute o subconjunto compilado de `clojure.core` (`src/core_compiled.clj`) |
| `clojure-test-support` | Runner de conformidade, schema de fixtures, oracle, checksums e relatórios |

### Namespaces Clojure nativos (`src/stdlib/`)

| Caminho | Conteúdo |
| --- | --- |
| `cljn/io.clj`, `cljn/process.clj` | I/O nativo e contexto de processo |
| `cljn/http/` | Modelo de requisição e resposta HTTP |
| `cljn/pedestal/` | Roteamento, cadeia de interceptors, serviço e conector compatíveis com Pedestal |
| `clojure/edn.clj` | Subconjunto suportado de `clojure.edn` |
| `clojure/java/io.clj` | Native path-string `as-file` and UTF-8 `writer`; options and `resource` explicitly unsupported (#232) |

### Testes, benchmarks e exemplos

| Caminho | Finalidade |
| --- | --- |
| [`tests/conformance`](specs/conformance/README.md) | Fixtures dos níveis A (sintaxe) a E (ecossistema), checksums e oracle Clojure/JVM opcional |
| `tests/differential/pedestal` | Comparação Nativo × JVM da cadeia de interceptors do Pedestal |
| [`tests/upstream/pedestal`](tests/upstream/pedestal/0.8.2-beta-10/README.md) | Corpus upstream fixado do Pedestal e bloqueios nativos reproduzíveis |
| `tests/scripts` | Testes e fixtures dos scripts de `scripts/` |
| [`benchmarks`](benchmarks/README.md) | Catálogo de desempenho, metodologia, geradores de gráficos e resultados publicados |
| `examples` | Exemplos Clojure e cargas de desempenho |

Os testes unitários e de integração em Rust ficam junto de cada crate, em
`src/compiler/<crate>/tests/`.

### Documentação e especificações

| Caminho | Finalidade |
| --- | --- |
| [`docs/`](docs/README.md) | Visão geral, uso, arquitetura, snapshot auditado e site (`index.html`) |
| [`specs/`](specs/README.md) | Escopo da linguagem e da biblioteca, modelo de runtime e memória, planos e registro de riscos |
| [`specs/adr/`](specs/adr) | Registros de decisões arquiteturais (ADRs) |
| [`specs/conformance/`](specs/conformance/README.md) | Contrato de compatibilidade e catálogo de cobertura da sintaxe do reader |
| [`CHANGELOG.md`](CHANGELOG.md) | Trabalho não publicado e histórico de releases |
| [`specs/ROADMAP_PEDESTAL.md`](specs/ROADMAP_PEDESTAL.md) | Roadmap do conector nativo Pedestal |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Fluxo de contribuição |

### Ferramentas e automação para contribuidores

| Caminho | Finalidade |
| --- | --- |
| [`Makefile`](Makefile) | Build, qualidade, testes, compatibilidade, benchmarks e instalação Linux (`make help`) |
| `scripts/` | Scripts de lint, cobertura, documentação, higiene de arquivos, conformidade e página de benchmarks chamados pelo `make` |
| `config/` | Baselines de cobertura e de tamanho de arquivos Rust aplicadas pelos gates de qualidade |
| `.github/`, `.githooks/` | Workflow de CI, Dependabot, template de pull request e hooks Git locais |
| [`AGENTS.md`](AGENTS.md), `.claude/`, `.agents/`, `.cursor/` | Instruções, regras e skills para contribuidores de IA |

`target/`, `books/` e `osaca-analysis/` são diretórios locais, ignorados pelo Git, e não
fazem parte da árvore publicada.

## Limitações conhecidas

- Este é um subconjunto de Clojure, não um substituto direto para Clojure/JVM.
- A execução nativa compilada aceita doubles IEEE-754 boxeados e aritmética mista entre
  fixnums e floats. Bignums, ratios e BigDecimal não existem.
- Macros definidas pelo usuário, sequências lazy/infinitas, carregamento dinâmico de
  namespaces e resolução geral de dependências não estão disponíveis no caminho
  nativo. O carregamento estático de fontes locais multi-arquivo já é suportado.
- `ex-info`, `ex-data` e `ex-message` compilados usam mapas nativos tagueados.
  Os catches ainda são catch-all: hierarquia tipada, múltiplas cláusulas de catch
  e conversão geral de falhas fatais em valores capturáveis permanecem
  incompletos.
- Multimétodos exigem uma função de dispatch explícita e suportam igualdade mais
  `:default`; dispatch por hierarquia com `derive`/`isa?` ainda não existe.
- O runtime nativo inclui streams padrão e em memória, arquivos textuais e binários,
  paths, bytes, primitivas de filesystem, contexto do processo e leitura de dados em
  runtime. O gate completo de I/O continua aberto porque APIs derivadas, opções EDN
  completas e vários contratos de lifecycle/erro ainda estão incompletos.
- A compilação nativa usa o host e invoca um linker C do sistema.
- O GC é single-thread e não móvel. O rooting ainda é eager; uma fase planejada usará
  liveness para posicionar roots nos safepoints de alocação.
- Mapas/sets CHAMP, edit tokens de transients, `disj!`, `pop!` e invalidação depois de
  `persistent!` continuam como trabalho futuro.
- A interoperabilidade Java e bibliotecas do ecossistema JVM estão fora do runtime
  nativo atual.
