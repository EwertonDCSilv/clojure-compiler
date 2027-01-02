<p align="center">
  <img src="docs/assets/logo.svg" alt="Logotipo do clojure-native" width="88" height="88">
</p>

<h1 align="center">Clojure Compiler</h1>

<p align="center">
  <strong>O poder do código nativo. A essência do Clojure.</strong>
  <br>
  Performance · Previsibilidade · Portabilidade · Paridade
  <br>
  Código-fonte Clojure. Código de máquina nativo. Sem JVM por padrão.
</p>

<p align="center">
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/ci.yml/badge.svg?branch=master"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/container.yml"><img alt="Imagem do compilador" src="https://github.com/EwertonDCSilv/clojure-compiler/actions/workflows/container.yml/badge.svg?branch=master"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/releases"><img alt="Release" src="https://img.shields.io/github/v/release/EwertonDCSilv/clojure-compiler?include_prereleases&sort=semver&label=release&color=b8f34b&labelColor=0b1612"></a>
  <a href="https://github.com/EwertonDCSilv/clojure-compiler/pkgs/container/clojure-compiler"><img alt="GHCR" src="https://img.shields.io/badge/ghcr.io-clojure--compiler-2496ED?logo=docker&logoColor=white&labelColor=0b1612"></a>
  <a href="tests/conformance"><img alt="Conformidade" src="https://img.shields.io/badge/conformidade-1.660%20ativos-b8f34b?labelColor=0b1612"></a>
  <a href="#compilação-e-instalação-local"><img alt="Rust" src="https://img.shields.io/badge/rust-1.97%2B-orange?logo=rust&labelColor=0b1612"></a>
  <a href="https://clojure.org/releases/downloads"><img alt="Clojure" src="https://img.shields.io/badge/Clojure-1.12.5-5881D8?logo=clojure&logoColor=white&labelColor=0b1612"></a>
  <a href="https://ewertondcsilv.github.io/clojure-compiler/"><img alt="Site" src="https://img.shields.io/badge/site-github.io-0b1612?logo=github&labelColor=0b1612"></a>
</p>

<p align="center">
  <a href="README.md">English (US)</a> · <a href="README.pt-BR.md">Português (Brasil)</a>
  <br>
  <a href="https://ewertondcsilv.github.io/clojure-compiler/">Site do projeto</a> · <a href="https://github.com/EwertonDCSilv/clojure-compiler/releases">Releases</a> · <a href="docs/README.md">Documentação</a> · <a href="https://github.com/EwertonDCSilv/clojure-compiler/issues">Issues</a>
</p>

O **clojure-compiler** é uma implementação experimental de Clojure capaz de ler,
interpretar e compilar antecipadamente (AOT) código-fonte Clojure para executáveis
nativos. Desenvolvido com **Rust, Cranelift, C11 e Clojure**, disponibiliza uma
ferramenta de linha de comando chamada `clojure-native` e um runtime embarcado.

Os programas gerados normalmente executam sem JVM, bytecode Java ou uma
distribuição Clojure instalada. A interoperabilidade com Java está disponível
por meio de uma integração explícita e opcional com a JVM.

> **Status:** desenvolvimento ativo. O compilador implementa um subconjunto
> substancial e testado de Clojure, mas ainda não está pronto para produção nem
> substitui integralmente o Clojure/JVM. Consulte o [snapshot auditado](docs/SNAPSHOT.md)
> e o [histórico de mudanças](CHANGELOG.md) para acompanhar a implementação e as releases.

## Índice

- [Por que Clojure nativo?](#por-que-clojure-nativo)
- [Os 4 Ps](#os-4-ps)
- [Início rápido com Docker](#início-rápido-com-docker)
- [Compilação e instalação local](#compilação-e-instalação-local)
- [Como utilizar o compilador](#como-utilizar-o-compilador)
- [Como funciona](#como-funciona)
- [Compatibilidade da linguagem e do ecossistema](#compatibilidade-da-linguagem-e-do-ecossistema)
- [Desempenho](#desempenho)
- [Desenvolvimento e qualidade](#desenvolvimento-e-qualidade)
- [Direção do projeto](#direção-do-projeto)
- [Documentação](#documentação)
- [Contribuições](#contribuições)

## Por que Clojure nativo?

Clojure combina uma linguagem pequena e expressiva, estruturas de dados
imutáveis, composição funcional e um sistema de macros extensível. Sua
implementação consolidada na JVM também oferece acesso a um amplo ecossistema
de bibliotecas Java.

A pergunta que motiva este projeto é se essas características podem ser
preservadas em um ambiente de execução nativo e independente, especialmente
em cargas nas quais o tempo de inicialização, o consumo de memória e a
simplicidade da implantação são importantes.

O projeto evoluiu de um reader, um interpretador bootstrap e um gerador de
código nativo para um compilador com runtime próprio, compilação de dependências
a partir do código-fonte, contratos executáveis de compatibilidade, I/O nativo
e um provedor HTTP. Essa evolução é registrada nas
[decisões arquiteturais](specs/adr/) e no [histórico das releases](CHANGELOG.md),
acompanhando desempenho e corretude ao longo do desenvolvimento.

Os casos de uso pretendidos incluem ferramentas de linha de comando,
automação, processos de curta duração e, principalmente, microsserviços web em
escala. O objetivo é cuidar da rede pesada: muitas conexões simultâneas, alto
volume de requisições e latência previsível, com instâncias pequenas que iniciam
rápido e se multiplicam conforme a demanda.

## Os 4 Ps

Quatro compromissos definem o projeto e orientam suas decisões de engenharia:

| Pilar | Compromisso | Situação atual |
| --- | --- | --- |
| **Performance** | Inicialização rápida, baixo consumo de memória e execução eficiente. | [Medições publicadas do nativo e da JVM](#desempenho) |
| **Previsibilidade** | Comportamento estável e consistente, resistente a regressões. | [Gates de conformidade, sanitizers e regressão](#desenvolvimento-e-qualidade) |
| **Portabilidade** | Liberdade para executar em diferentes plataformas, arquiteturas e ambientes, sem depender da JVM. | Linux x86-64 é o alvo testado; outras plataformas estão **planejadas** ([arquitetura](specs/ARCHITECTURE.md)) |
| **Paridade** | Fidelidade semântica ao Clojure e compatibilidade com seu ecossistema. | [Subconjunto testado, com limites documentados](#compatibilidade-da-linguagem-e-do-ecossistema) |

Os pilares se limitam mutuamente: o ganho em um não deve custar outro em silêncio.
Na prática, o projeto **preserva a semântica da linguagem, mede o resultado e
otimiza somente quando as evidências justificam a mudança**.

> Nenhuma otimização justifica perder a essência da linguagem. Nenhum avanço
> justifica comprometer a confiança de quem a utiliza.

## Início rápido com Docker

Para quem deseja apenas utilizar o compilador, a imagem de contêiner é o caminho
mais simples. Não é necessário instalar Rust, um compilador C ou Java na máquina,
nem clonar este repositório.

### Obter a imagem

O compilador é publicado no
[GitHub Container Registry (GHCR)](https://github.com/EwertonDCSilv/clojure-compiler/pkgs/container/clojure-compiler).

```bash
IMAGE=ghcr.io/ewertondcsilv/clojure-compiler:edge
docker pull "$IMAGE"
docker run --rm "$IMAGE" --help
```

Para repetir um build com a mesma imagem, selecione uma versão publicada ou um
digest verificado em vez de uma tag móvel.

| Tag da imagem | Finalidade |
| --- | --- |
| `edge` | Build mais recente da `master` publicado com sucesso. |
| `latest` | Release estável de maior versão, quando publicada; não acompanha a `master`. |
| Tag Git de release | Uma release ou pre-release específica já publicada. |
| `sha-<full-commit>` | Uma revisão específica da master publicada pelo workflow. |
| `@sha256:<digest>` | Seleciona exatamente o conteúdo de uma imagem por seu digest. |

A disponibilidade das tags depende da conclusão do workflow de publicação e
da visibilidade do pacote. Consulte o [guia de contêineres](docs/container.md)
para conhecer a política de publicação, os builds locais e a autenticação.

### Compilar seu primeiro programa

Crie um arquivo chamado `hello.clj` em um diretório com permissão de escrita:

```clojure
(ns hello.core)

(defn -main []
  (println "Hello from native Clojure"))

(-main)
```

A partir desse diretório, usando um shell compatível com Bash e a variável
`IMAGE` definida anteriormente:

```bash
docker run --rm --network none --user "$(id -u):$(id -g)" \
  --mount "type=bind,source=$PWD,target=/work" \
  "$IMAGE" build hello.clj -o hello-native

docker run --rm --network none --user "$(id -u):$(id -g)" \
  --mount "type=bind,source=$PWD,target=/work" \
  --entrypoint /work/hello-native "$IMAGE"
```

Saída esperada:

```text
Hello from native Clojure
```

O primeiro comando grava um executável no seu diretório local; o segundo
o executa no ambiente compatível do contêiner. Em um host Linux compatível,
também é possível executá-lo diretamente com `./hello-native`.

**Plataforma:** a imagem foi testada para Linux amd64. Ela utiliza Debian
Bookworm e inclui o compilador, a toolchain C e as dependências de linkagem.
Os executáveis podem depender da glibc e de outras bibliotecas do sistema;
não são necessariamente estáticos nem diretamente executáveis no macOS ou
Windows. A imagem nativa não inclui o JDK necessário para a interoperabilidade
opcional com a JVM.

Para utilizar outros diretórios de código-fonte ou recursos, monte-os no
contêiner e informe os caminhos na CLI. Caso precise construir a imagem a
partir do repositório, utilize `make container-build` e `make container-test`.

## Compilação e instalação local

A compilação local é indicada para desenvolver o compilador, executar a
verificação completa do projeto ou trabalhar sem contêineres.

**Pré-requisitos:** Git, Rust e Cargo (ao menos Rust 1.97, exigido pelo gerador
de código Cranelift vendorizado; 1.97.1 é a toolchain validada), GNU Make e um compilador C
compatível disponível como `cc` ou configurado por `CC`. Python 3.9+ é
necessário para as ferramentas de teste do repositório. Java é opcional para
o oracle JVM, benchmarks comparativos e interoperabilidade com a JVM.

```bash
git clone https://github.com/EwertonDCSilv/clojure-compiler.git
cd clojure-compiler

make release
./target/release/clojure-native --help

./target/release/clojure-native build examples/hello.clj -o hello-native
./hello-native
```

No Linux, instale a CLI no diretório local de executáveis:

```bash
make install
export PATH="$HOME/.local/bin:$PATH"
clojure-native --help
```

O destino padrão é `~/.local/bin`. A instalação aceita as variáveis `PREFIX`,
`BINDIR` e `DESTDIR`, mas não modifica automaticamente a configuração do shell.
Consulte o [guia de uso](docs/usage.md) para os requisitos completos e as opções de
instalação.

## Como utilizar o compilador

A CLI oferece caminhos de execução distintos:

| Comando | Comportamento |
| --- | --- |
| `read FILE` | Lê um arquivo e imprime uma representação determinística de suas formas. |
| `eval EXPR` | Avalia uma expressão no interpretador bootstrap. |
| `run FILE` | Executa o código no interpretador, sem gerar um executável nativo. |
| `run FILE --main` | Executa as formas de topo e chama `-main` explicitamente ao final. |
| `build FILE [-o OUTPUT]` | Compila antecipadamente e realiza a linkagem de um executável nativo; sem `-o`, a saída recebe o nome do arquivo sem a extensão. |

A partir da raiz do repositório, com a CLI instalada:

```bash
clojure-native read examples/hello.clj
clojure-native eval '(reduce + 0 (range 10))'
clojure-native run examples/demo.clj

clojure-native build examples/hello.clj -o hello-native
./hello-native
```

Para um projeto com múltiplos arquivos, utilize o arquivo de entrada e informe
os diretórios de código-fonte e de recursos necessários. Por exemplo, considere
um projeto com a seguinte estrutura:

```text
my-app/
├── src/
│   └── my_app/
│       └── main.clj
├── vendor/
└── resources/
```

```bash
clojure-native build src/my_app/main.clj \
  --source-path src \
  --source-path vendor \
  --resource-path resources \
  -o my-app-native
```

As dependências Clojure locais suportadas são compiladas a partir do
código-fonte, incluindo os namespaces alcançáveis. A ferramenta ainda não
oferece um resolvedor genérico de dependências Maven ou deps.edn: disponibilize
explicitamente os diretórios de código-fonte e recursos necessários.

As opções avançadas incluem `--print-build-config` para imprimir a configuração
efetiva do build sem compilar, `--link-report FILE` para inspecionar a seleção
dos módulos do runtime, `--opt-level none|speed|speed-and-size` para otimização
no Cranelift e `--ir-opt none|safe` para a IR própria do compilador. Ambos os
seletores de otimização utilizam `none` por padrão; os demais modos são opcionais
e possuem limites de validação documentados. Consulte o
[guia de uso](docs/usage.md) e a [especificação da IR](specs/OPTIMIZATION_IR_SPEC.md)
antes de selecioná-los.

## Como funciona

O compilador possui frontend e runtime próprios. Seu caminho de compilação
nativa não traduz Clojure para código-fonte Java nem utiliza um build
GraalVM Native Image.

```mermaid
flowchart TD
    S["Código-fonte Clojure (.clj / .cljc suportado)"] --> R["Reader: formas e posições no código"]
    R --> I["Interpretador bootstrap"]
    I --> V["eval / run"]
    R --> N["Dependências de código-fonte e expansão de macros"]
    I -. "Avaliação de macros durante o build" .-> N
    N --> A["Análise semântica"]
    A --> C["Geração de código com Cranelift"]
    A -. "IR opcional" .-> O["Otimização escalar verificada"]
    O --> C
    C --> B["Arquivo objeto nativo"]
    B --> L["Toolchain C e linker do sistema"]
    T["Runtime C11 embarcado"] --> L
    L --> E["Executável nativo"]
```

1. O **reader** reconhece a sintaxe de Clojure, cria as formas e preserva as
   posições do código-fonte para produzir diagnósticos.
2. A infraestrutura de **expansão e bootstrap** resolve namespaces de
   código-fonte suportados e expande macros e formas derivadas. O interpretador
   bootstrap também oferece execução direta do código.
3. O **analisador** resolve bindings, funções, capturas, fluxo de controle e
   outros aspectos semânticos da linguagem.
4. O **Cranelift** transforma código analisado em código de máquina nativo.
   Uma IR própria, opcional, otimiza regiões escalares suportadas antes dessa
   transformação.
5. A **toolchain C do sistema** realiza a linkagem do objeto gerado com o
   runtime embarcado e as bibliotecas de plataforma necessárias.

### Runtime e gerenciamento de memória

O runtime nativo implementa os valores da linguagem, chamadas de função,
coleções, exceções, I/O, gerenciamento de memória e operações de integração
com a plataforma. Utiliza valores imediatos com tags e objetos no heap,
estruturas de dados persistentes e um coletor de lixo preciso, não móvel,
do tipo mark-and-sweep, com raízes gerenciadas por shadow stack.

O caminho padrão de linkagem seleciona módulos do runtime de acordo com os
símbolos do runtime importados pelo programa e suas dependências. Isso permite que uma
ferramenta pequena de linha de comando evite incluir componentes como HTTP,
regex e bibliotecas matemáticas quando não forem necessários. O relatório de
linkagem e o inventário do runtime tornam essa seleção auditável.

O interpretador e a execução AOT compartilham partes da expansão do core e da
semântica da linguagem, mas ainda não são intercambiáveis em todos os casos.
A paridade bootstrap/AOT é uma frente de engenharia testada separadamente,
especialmente para macros que precisam executar antes da geração de código
nativo.

Consulte a [arquitetura](docs/architecture.md) e a
[especificação do pipeline](specs/COMPILER_PIPELINE.md) para conhecer as crates
Rust, a ABI de valores, os limites do runtime e o modelo de verificação.

## Compatibilidade da linguagem e do ecossistema

A compatibilidade é definida pelo comportamento executável, não apenas pela
capacidade de ler uma forma sintática ou pelo encerramento de uma issue.

| Área | Escopo implementado e limites |
| --- | --- |
| Linguagem | Macros do reader, destructuring, funções, closures, macros, namespaces locais, controle de fluxo, records, protocols, multimethods e comportamentos selecionados de exceções. |
| Dados e core | Coleções persistentes, transients, funções sobre sequências (incluindo operações lazy suportadas), tipos numéricos, metadados e partes suportadas de `clojure.core`. |
| Bibliotecas padrão | Implementações nativas selecionadas de namespaces como `clojure.string`, `clojure.set`, `clojure.walk`, `clojure.zip`, `clojure.edn` e `clojure.java.io`. |
| Integração com o sistema | Caminhos, arquivos, streams de texto e bytes, operações de processo e um conjunto crescente de classes de host no estilo JVM. |
| HTTP | Provedor nativo `cljn.pedestal.*` com roteamento, interceptors, tratamento de requisições/respostas e keep-alive HTTP/1.1. Isso não equivale à compatibilidade integral com o Pedestal original. |
| Bibliotecas de terceiros | Compilação a partir do código-fonte e testes direcionados de bibliotecas upstream; o suporte depende das funções exercitadas e das dependências. |

O [catálogo de compatibilidade de bibliotecas](https://ewertondcsilv.github.io/clojure-compiler/libraries.html)
registra as versões upstream testadas, os namespaces exercitados e os bloqueios.
Para a pre-release v0.0.6-alpha.1, documenta 15 bibliotecas cujos smoke tests produziram
saídas idênticas byte a byte ao Clojure/JVM 1.12.5, incluindo rewrite-clj,
tools.reader, test.check, core.unify, data.csv, data.json e math.combinatorics.
Um smoke test bem-sucedido não demonstra a compatibilidade integral da biblioteca.

### Interoperabilidade opcional com Java

Classes de host suportadas podem ser implementadas nativamente, sem JVM.
Quando um programa precisa utilizar classes Java fora desse conjunto, uma
ponte JNI opcional está disponível por meio de `--jvm-interop` e
`--jvm-classpath CP`.

Esse modo exige um JDK durante o build e acesso à biblioteca compartilhada da
JVM e ao classpath relevante em tempo de execução; a JVM é carregada na
primeira chamada Java. Sem a opção, o build nativo não inclui essa ponte.

As classes do JDK emuladas nativamente ficam ativas por padrão e desativadas
com `--jvm-interop`, quando a JVM fornece as classes reais;
`--emulated-jdk-classes` e `--no-emulated-jdk-classes` substituem essa escolha.
Trata-se de um limite deliberado de interoperabilidade, não de suporte
genérico ao ecossistema Java nem de um requisito para programas Clojure comuns.

Consulte a [ADR da integração Java](specs/adr/0024-transitive-native-compilation-and-jvm-boundary.md)
e os [contratos de conformidade](specs/conformance/README.md) para os limites
da implementação.

## Desempenho

O desempenho é avaliado com cargas Clojure determinísticas, saídas
equivalentes, dados publicados e procedimentos de medição reproduzíveis.
O projeto mantém suítes separadas para algoritmos e HTTP, permitindo medir
características distintas da execução nativa.

### Benchmarks de algoritmos

A referência publicada em **31 de dezembro de 2026**, para o compilador
[`68ba56e`](https://github.com/EwertonDCSilv/clojure-compiler/commit/68ba56e6566937a3af68aa32eee8220288410f3e),
contém 98 cargas e 980 comparações com checksums equivalentes. O lado nativo
foi medido em dez rodadas com escala 25; as medições da JVM foram reutilizadas
da referência `12dc182` (Clojure 1.12.5, OpenJDK 21).
O ambiente utilizou AMD Ryzen 5 8600G com Linux e os seletores padrão de
otimização do Cranelift e da IR (`none`).

| Suíte | Casos | Tempo de parede, nativo / JVM | Tempo de CPU, nativo / JVM | Pico de RSS mediano, nativo / JVM |
| --- | ---: | ---: | ---: | ---: |
| Cracking the Coding Interview | 60 | 1,77 / 22,39 s | 1,72 / 47,78 s | 2,0 / 120,1 MiB |
| Cormen / CLRS | 30 | 5,40 / 16,20 s | 5,36 / 30,45 s | 5,0 / 273,0 MiB |
| Exercism | 8 | 5,77 / 8,16 s | 5,75 / 11,88 s | 5,0 / 428,9 MiB |

Os tempos de parede e CPU são totais das suítes calculados a partir das
medianas por caso; a memória é a mediana do pico de RSS por processo.
O tempo de execução inclui a inicialização do processo, não medindo apenas
o desempenho da JVM em regime estável.

Consulte o [catálogo de benchmarks](benchmarks/README.md), a
[proveniência das medições](benchmarks/results/native-jvm-metadata.json) e o
[painel interativo de benchmarks](https://ewertondcsilv.github.io/clojure-compiler/)
para conhecer as cargas individuais, os perfis de execução e suas limitações.

### HTTP nativo

O [benchmark Protobuf server-driven UI](benchmarks/http/protobuf-ui/README.md)
compara uma implementação HTTP nativa com a referência JVM executando o mesmo
código-fonte da aplicação. Antes da medição, um gate de equivalência verifica
o status, os cabeçalhos comparados e os bytes das respostas.

Resultados publicados para a mesma revisão do compilador, com 32 conexões
persistentes (mediana de cinco rodadas, loopback, perfil nativo `speed`/`safe` e
referência JVM reutilizada de `12dc182`):

| Métrica | Nativo | Referência JVM |
| --- | ---: | ---: |
| Vazão | 157.660 req/s | 35.061 req/s |
| Latência P99 | 0,39 ms | 2,19 ms |
| CPU por requisição | 6,3 µs | 40,8 µs |
| Pico de memória anônima | 3,6 MiB | 164,3 MiB |

São medições controladas de uma carga específica, não afirmações gerais sobre
o Clojure/JVM, a capacidade HTTP em produção ou a superioridade de um runtime
em todos os cenários.

## Desenvolvimento e qualidade

O projeto é organizado em torno de especificações, casos executáveis de
conformidade, testes diferenciais, sanitizadores do runtime e gates de regressão.

Na [validação de pre-release de 31 de dezembro de 2026](docs/SNAPSHOT.md),
o candidato `68ba56e` passou pelo gate documentado com:

- **1.660 casos ativos de conformidade aprovados**, de 1.706 casos catalogados
  (28 falhas esperadas e 18 pendentes).
- **124/129 cenários do reader (96,12%)** com evidência nativa ativa.
- **113/129 cenários do reader (87,60%)** com igualdade estrita frente ao
  oracle Clojure 1.12.5 na JVM.

Esses números medem escopos diferentes. A cobertura do reader não equivale à
compatibilidade total da linguagem, e a aprovação de um gate de pre-release
não certifica a prontidão para produção.

Comandos frequentes, a partir da raiz do repositório:

```bash
make help                  # Consultar os alvos disponíveis
make quality               # Formatação, lint, documentação e testes
make coverage              # Gates de cobertura
make compatibility         # Matriz executável de compatibilidade A–E
make reader-syntax-coverage
make test-runtime-sanitize # Sanitizadores do runtime nativo
make parity-baseline-check # Verifica a baseline de paridade bootstrap/AOT
make benchmarks            # Cargas determinísticas nativas
make benchmarks-compare    # Comparação nativo versus Clojure/JVM
```

A verificação de conformidade executa offline por padrão. O oracle JVM é
uma operação de referência separada, utilizando artefatos com versões fixadas.
Consulte a [estratégia de testes](specs/TESTING_STRATEGY.md), a
[suíte de conformidade](specs/conformance/README.md) e a
[metodologia de cobertura do reader](specs/conformance/READER_SYNTAX_COVERAGE.md).

O projeto utiliza a branch `pre-release` para integração e a `master` para
mudanças promovidas. Siga o [guia de contribuição](CONTRIBUTING.md) para os
requisitos de validação, branches e revisão.

## Direção do projeto

As próximas etapas buscam aprofundar o compilador, em vez de simplesmente
aumentar a quantidade de formas sintáticas aceitas:

- **Paridade semântica:** alinhar a interpretação bootstrap, a avaliação de
  macros, a execução nativa e a referência Clojure/JVM.
- **Adoção no ecossistema:** ampliar a compatibilidade verificada com bibliotecas
  compiladas a partir do código-fonte e reduzir os bloqueios de aplicações reais.
- **Eficiência do runtime:** reduzir alocações, custo do coletor de lixo,
  tempo de inicialização e código vinculado desnecessariamente por meio de
  mudanças medidas.
- **Otimização do compilador:** ampliar a IR verificada e a geração de código
  nativo preservando o comportamento observável e evitando regressões.
- **Serviços de rede:** evoluir o provedor HTTP nativo, o I/O, a concorrência e
  a integração com o Pedestal original.
- **Distribuição:** aprimorar releases versionadas, a publicação de imagens de
  contêiner e a experiência de quem precisa apenas utilizar a ferramenta.

Essas são prioridades de desenvolvimento, não compromissos de que todos os
recursos estejam entregues. Acompanhe as [especificações](specs/README.md),
o [roadmap Pedestal](specs/ROADMAP_PEDESTAL.md) e as
[issues](https://github.com/EwertonDCSilv/clojure-compiler/issues) para conhecer
o escopo e o estado de cada frente.

## Documentação

| Por onde começar | O que você encontrará |
| --- | --- |
| [Guia de uso](docs/usage.md) | CLI, instalação, organização das entradas e alvos do Makefile. |
| [Guia de contêineres](docs/container.md) | Contrato da imagem, tags, publicação e verificação local. |
| [Arquitetura](docs/architecture.md) | Componentes, runtime, GC e pipeline do compilador. |
| [Snapshot auditado](docs/SNAPSHOT.md) | Evidências atuais e revisões medidas. |
| [Especificações e ADRs](specs/README.md) | Contratos da linguagem, decisões técnicas e trabalho planejado. |
| [Conformidade](specs/conformance/README.md) | Inventário executável e metodologia de compatibilidade. |
| [Benchmarks](benchmarks/README.md) | Cargas, dados e metodologia de reprodução. |
| [Changelog](CHANGELOG.md) | Mudanças por release e trabalho ainda não lançado. |

O repositório separa a implementação do compilador (`src/compiler/`), os
namespaces Clojure nativos (`src/stdlib/`), os exemplos de uso (`examples/`),
os testes (`tests/`) e as evidências de engenharia
(`benchmarks/`, `specs/`, `docs/`).

## Contribuições

Contribuições relacionadas à corretude, compatibilidade, arquitetura do
compilador, desempenho do runtime, testes e documentação são bem-vindas.
Comece pelo [CONTRIBUTING.md](CONTRIBUTING.md) e consulte a especificação
e os testes relevantes antes de propor uma mudança. As contribuições devem
incluir evidências reproduzíveis e respeitar os contratos de compatibilidade
e regressão do projeto.

Para relatar um problema, abra uma [issue no GitHub](https://github.com/EwertonDCSilv/clojure-compiler/issues)
com a revisão do compilador, sistema operacional, arquitetura, comando
executado, código Clojure mínimo e comportamento esperado versus observado.
