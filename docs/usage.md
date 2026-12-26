# Uso do compilador

[Índice da documentação](README.md) · [Visão geral](overview.md) ·
[Arquitetura](architecture.md) · [README em português](../README.pt-BR.md)

> Comandos revisados no [Reader #13](https://github.com/EwertonDCSilv/clojure-compiler/issues/13), based on `f7bcf0e`.
> Veja o [snapshot documentado](SNAPSHOT.md).

O repositório se chama `clojure-compiler`; os comandos abaixo usam o binário
`clojure-native`.

Todos os comandos devem ser executados na raiz do repositório.

## Requisitos

- Rust/Cargo compatible with Cargo.lock (Cranelift requires 1.94; validated here
  with Rust 1.97.1);
- GNU Make;
- Python 3.9+ (standard library only) for offline corpus checks in `make test`;
- compilador C disponível como `cc` ou definido em `CC`;
- GNU `time` em `/usr/bin/time` para benchmarks;
- `cargo-llvm-cov` e `llvm-tools-preview` para cobertura;
- Java para a comparação opcional com Clojure/JVM; os relatórios versionados usam Java
  21, e `curl` com acesso à rede só é necessário para preencher o cache inicial.

## Preparar o CLI

```bash
make release
./target/release/clojure-native --help
```

O build nativo requer um compilador C disponível como `cc` ou definido em `CC`.
Use `make help` para consultar todas as rotinas disponíveis.

## Instalar no Linux

```bash
make install
~/.local/bin/clojure-native --help
```

O destino padrão é `~/.local/bin`. Ele pode ser alterado com `PREFIX`, `BINDIR` e
`DESTDIR`; o Makefile não modifica automaticamente o `PATH` nem arquivos de configuração
do shell.

No snapshot documentado, `make install` recompila o pacote `clojure-native-cli` em
release, cria o diretório de destino e instala `clojure-native` com modo `0755`.

Exemplos:

```bash
# Instalação global
sudo make install PREFIX=/usr/local

# Staging para empacotamento, sem escrever no prefixo real
make install PREFIX=/usr DESTDIR=/tmp/pacote

# Diretório final explícito
make install BINDIR=/opt/clojure-native/bin
```

## Source keyword resolution

`read` and `build` resolve `::name` from an explicit `user` default and subsequent
static top-level `ns` declarations. `::alias/name` uses declared `:as`/`:as-alias`
bindings; an alias-only declaration does not load a library. Each dependency file
starts with its own context. Declarations are inspected without evaluation.

The Rust library exposes separate structural, fixed-context and source-file APIs;
see [the context contract](../specs/READER_CONTEXT_SPEC.md). This does not extend
the bootstrap interpreter or native runtime `read-string` namespace contract.

## Rotinas do Makefile

`make help` é a referência curta e sempre acompanha os alvos implementados.

| Alvo | O que executa |
| --- | --- |
| `make build` | workspace completo em modo debug |
| `make release` | CLI otimizado em `target/release/clojure-native` |
| `make quality` | formato, lints Rust/Clojure e testes do workspace |
| `make coverage` | gates globais e por arquivo |
| `make compatibility` | matriz de conformidade A–E |
| `make reader-syntax-coverage` | percentual objetivo da sintaxe do Reader 1.12.5 |
| `make benchmarks` | 60 casos Cracking, 30 Cormen e 8 Exercism |
| `make benchmarks-compare` | comparação nativo × Clojure/JVM AOT |
| `make all` | qualidade, cobertura, compatibilidade e benchmarks completos |
| `make ci` | mesmos comandos dos jobs do GitHub Actions |
| `make install` | build release e instalação do binário |

Alvos auxiliares:

| Alvo | Uso |
| --- | --- |
| `make check` | análise rápida de todos os targets sem produzir release |
| `make fmt` / `make fmt-check` | aplicar ou apenas validar `rustfmt` |
| `make lint` | Clippy com warnings bloqueantes e lint Clojure |
| `make test` | testes Rust do workspace |
| `make test-runtime` | harnesses dedicados do runtime C |
| `make test-runtime-sanitize` | runtime C com ASan e UBSan |
| `make reader-syntax-coverage` | catálogo normal/limite/erro e lacunas restantes |
| `make compatibility-list` | inventário filtrável sem executar a matriz |
| `make compatibility-oracle` | comparação manual com Clojure/JVM |
| `make benchmarks-list` | lista os casos das três suítes |
| `make benchmarks-ci` | recorte de checksums usado na CI |
| `make benchmarks-charts` | regenera os SVGs dos relatórios e da página do projeto |
| `make benchmark-page-refresh` | testa, executa dez rodadas Native × JVM e publica medianas, dados e gráficos |
| `make pre-release-check` | testa, mede Native × JVM e HTTP, julga regressões contra os dados publicados no `master` e publica se aprovado |
| `make benchmarks-compare-cracking` | comparação JVM somente da suíte Cracking |
| `make benchmarks-compare-cormen` | comparação JVM somente da suíte Cormen |
| `make benchmarks-compare-exercism` | comparação JVM do subconjunto Exercism promovido |
| `make exercism-compatibility` | compila as 101 referências e os 493 arquivos do checkout externo |

Variáveis frequentes:

| Variável | Exemplo |
| --- | --- |
| `CONFORMANCE_ARGS` | `--level A --status active` |
| `CRACKING_ARGS` | `--chapter 08 --scale 10` |
| `CORMEN_ARGS` | `--chapter 05` |
| `EXERCISM_ARGS` | `--scale 5` |
| `CRACKING_COMPARE_ARGS` | `--chapter 01 --scale 25` |
| `CORMEN_COMPARE_ARGS` | `--chapter 06 --scale 25` |
| `EXERCISM_COMPARE_ARGS` | `--scale 5` |
| `COVERAGE_ARGS` | `--html` |
| `PREFIX`, `BINDIR`, `DESTDIR` | destino da instalação |

Os aliases `compilar`, `testes`, `compatibilidade` e `instalar` também estão
disponíveis.

## Comandos

```bash
# Lê e imprime as forms
./target/release/clojure-native read arquivo.clj

# Avalia uma expressão no interpretador
./target/release/clojure-native eval '(+ 1 2)'

# Executa um script pelo interpretador
./target/release/clojure-native run arquivo.clj

# Executa as forms de topo e chama -main explicitamente ao final
./target/release/clojure-native run arquivo.clj --main

# Compila e linka um executável nativo
./target/release/clojure-native build arquivo.clj -o programa
./programa
```

`build` aceita `--opt-level none`, `speed` ou `speed-and-size`. O padrão atual é
`none`; os modos otimizados são opt-in enquanto as regressões observadas na suíte Cormen
são investigadas.

`--ir-opt none|safe` seleciona separadamente a IR mantida pelo compilador. `none`
continua sendo o padrão estável. `safe` é opt-in e a implementação continua parcial,
e o resultado historicamente registrado de `make benchmarks-cormen-ir` foi: 0,9568 em wall e 0,9565 em CPU
contra o pipeline direto no gate de sete pares e escala 25.

O bundle diagnóstico da ADR-0015 exige o perfil `safe`:

```bash
clojure-native build arquivo.clj -o programa-adr15 \
  --ir-opt safe --ir-experiment adr15 \
  --ir-stats target/arquivo-adr15.stats.json
```

O experimento não integra o perfil `safe`: o primeiro gate completo preservou os
checksums, mas registrou 1,0066 em wall e 1,0054 em CPU no agregado e ultrapassou o teto
de estimativa pontual por caso.

`--link-report ARQUIVO` grava um registro por linha, separado por tabulação, com os
módulos do runtime ligados ao executável e o motivo de cada um (#1211). O `core` entra
sempre; os demais entram por um símbolo importado pelo programa ou por exigência de
outro módulo. O relatório também lista as bibliotecas de plataforma e a qual módulo
cada uma pertence:

```text
# clojure-native link report v1: kind, name, reason, detail
module	core	always
module	math	symbol	cljn_math
library	-lm	module	math
```

O relatório depende só dos símbolos importados, então o mesmo programa gera o mesmo
relatório. Builds com `CC` explícito ou com `--jvm-interop` ligam o runtime inteiro.

`--ir-dump ARQUIVO`, que requer `--ir-opt safe`, grava a IR de otimização de cada ilha
escalar dobrada a partir de uma chamada primitiva (#494). Para cada ilha, o arquivo
mostra a função de origem, a IR de entrada e o estado depois de cada passe do pipeline
`safe`. Um passe que não mudou nada aparece só como cabeçalho. `--ir-dump-fn NOME`
restringe o dump a uma função, como `user/f`. O dump é determinístico e o executável é
idêntico ao de um build sem ele. O formato está na seção 4.3 de
[`OPTIMIZATION_IR_SPEC.md`](../specs/OPTIMIZATION_IR_SPEC.md#43-diagnostic-output).

Um programa que não usa regex, rede ou core.async não liga o código deles (#1212,
#1213, #1214): o motor de regex só entra com `re-*`, `Pattern` ou uma função que os
use, e o servidor HTTP e os sockets só com o módulo `http`. `(println (+ 20 22))`
gera cerca de 318 KB (#1277).

Sem `-o`/`--output`, o nome de saída é o nome do arquivo sem a extensão. O binário
produzido não requer JVM em tempo de execução, mas o build invoca o compilador C do
sistema para o link final.

## Testes e gates

```bash
make quality
make coverage
make compatibility
make benchmarks

# Todos os gates locais
make all

# Recorte equivalente aos comandos da CI
make ci
```

`scripts/lint-clojure.sh` verifica com `clj-kondo` os cores de bootstrap, exemplos,
benchmarks e o oracle JVM. No Linux x86_64, a versão fixada é instalada automaticamente
em `target/tools/`; em outras plataformas, use `CLJ_KONDO_BIN` ou disponibilize
`clj-kondo` no `PATH`.

O gate de cobertura exige no mínimo 82% de linhas, funções e regiões no workspace e 30%
de linhas por arquivo. Ele requer `cargo-llvm-cov` e o componente
`llvm-tools-preview`. A suíte de conformidade roda offline e escreve:

- `target/conformance/report.json`;
- `target/conformance/report-summary.txt`.

Filtros úteis:

```bash
make compatibility-list CONFORMANCE_ARGS="--level A --status active"
make compatibility-list CONFORMANCE_ARGS="--area arithmetic"
make compatibility-list CONFORMANCE_ARGS="--namespace clojure.core"
```

O oracle Clojure/JVM 1.12.5 é exclusivamente manual. Os comandos `oracle --check` e
`oracle --bless`, incluindo a configuração de `CLOJURE_CLASSPATH`, estão documentados
em [`specs/conformance/README.md`](../specs/conformance/README.md).

## Benchmarks

```bash
make benchmarks
make benchmarks-compare
make benchmarks-charts
make benchmarks-cracking CRACKING_ARGS="--chapter 08 --scale 10"
```

Os runners preparam as variantes nativa e Clojure/JVM e geram resultados CSV com tempo
de parede, CPU e memória. `make benchmarks` não requer JVM; somente os alvos
`benchmarks-compare*` usam Java e os artefatos Clojure fixados. O alvo
`benchmarks-charts` usa os CSVs comparativos versionados para atualizar tanto os
relatórios quanto o painel de benchmarks da página do projeto.

`make benchmark-page-refresh` runs the full publication flow: tests, ten complete
Native × JVM rounds for all three suites, cross-round schema/checksum/status
validation, per-case medians, generation of
`docs/assets/benchmarks/data.js`, and SVG updates. It reports the directory under
`target/` containing all raw samples. The dashboard values are derived directly from
the versioned CSV files and must not be transcribed manually into HTML. Editorial
text and interpretation remain subject to human review.

Consulte o [catálogo central](../benchmarks/README.md) e os READMEs de
[`Cracking`](../benchmarks/cracking/README.md) e
[`Cormen`](../benchmarks/cormen/README.md) para filtros, repetições e caminhos de saída.

## Current protocol and HTTP boundaries

Top-level `extend-protocol` accepts the existing single-arity protocol subset and
literal nil. The unchanged upstream protocol source is an offline conformance input:

```bash
scripts/conformance.sh verify --area extend-protocol
```

Native `cljn.pedestal.*` serves HTTP. Compiling the remaining original Pedestal
namespaces and connecting them to the native provider follows
[ROADMAP_PEDESTAL.md](../specs/ROADMAP_PEDESTAL.md). Agent workflows and local book
references are shared through [AGENTS.md](../AGENTS.md).

For the measured master-versus-branch experiment, use the
[paired Cormen report](../benchmarks/cormen/results/issue-196/README.md), which links
all 420 samples and compiler hashes. Both profiles are `none`; this is distinct from
the historical opt-in `safe` gate described above. Its optimization-promotion result
is **NOT PROMOTED**, with aggregate confidence intervals including equality.

The latest full Native × JVM publication ran `make benchmark-page-refresh` on
2026-11-28 with compiler `73f6dd4`: ten rounds, 98 workloads, 980 matching
comparisons, all three CSVs, the Pages dataset and 18 regenerated SVGs. Source,
compiler, input and raw-file hashes live in
[publication provenance](../benchmarks/results/native-jvm-metadata.json).

## Pinned upstream dependency/blocker checks

```bash
make pedestal-upstream-check       # offline manifest/source integrity
make test-pedestal-upstream-audit  # isolated tests, no JVM/cache/network
make pedestal-upstream-audit       # bounded native read/build versus baseline
```

Corpus regeneration is an explicit local JVM operation over an already resolved
basis. [Corpus instructions](../tests/upstream/pedestal/0.8.2-beta-10/README.md)
describe its exact scope, cache hashes and limitations. It is not a dependency
resolver or a native application compatibility claim.
