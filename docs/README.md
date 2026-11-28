# Documentação

Este diretório reúne os guias correntes do `clojure-compiler` e a página publicada no
GitHub Pages. O repositório se chama `clojure-compiler`; o executável produzido se chama
`clojure-native`.

> Snapshot documentado: [`HEAD da33eff`](https://github.com/EwertonDCSilv/clojure-compiler/commit/da33eff3a880ff89b7193526be044bbfb3542ba7)
> em 2026-11-28. Consulte [SNAPSHOT.md](SNAPSHOT.md) para distinguir o HEAD auditado do
> commit do compilador medido.

## Comece aqui

| Documento | Conteúdo |
| --- | --- |
| [Visão geral](overview.md) | capacidades entregues, runtime, qualidade e limites atuais |
| [Uso do compilador](usage.md) | requisitos, Makefile, CLI, instalação, testes e benchmarks |
| [Arquitetura](architecture.md) | crates, pipeline AOT, modelo de valores, runtime e gates |
| [Snapshot](SNAPSHOT.md) | HEAD auditado, mudanças incluídas e benchmark de referência |
| [Changelog](../CHANGELOG.md) | alterações ainda não lançadas e histórico das releases |
| [Especificações](../specs/README.md) | escopo da linguagem, decisões, planos e ADRs |
| [Connector Pedestal](../specs/PEDESTAL_NATIVE_CONNECTOR_SPEC.md) | native HTTP subset, upstream compatibility boundaries and planned work |
| [IR opcional de otimização](../specs/OPTIMIZATION_IR_SPEC.md) | implementação parcial, gates e política de não regressão Cormen |
| [Valores, roots e ABI internos](../specs/adr/0015-internal-value-root-and-abi-specialization.md) | implementação experimental isolada de unboxing, compactação de roots e chamadas diretas especializadas |
| [Conformidade](../specs/conformance/README.md) | contrato executável da matriz A–E |
| [Benchmarks](../benchmarks/README.md) | 98 cargas de comparação de desempenho Native × JVM |

A apresentação pública fica em [index.html](index.html), com traduções em
[i18n.js](i18n.js). Ela inclui um painel interativo de Cormen, Cracking e Exercism;
os SVGs versionados ficam em [`assets/benchmarks/`](assets/benchmarks/) e são
regenerados por `make benchmarks-charts`. O dataset
[`assets/benchmarks/data.js`](assets/benchmarks/data.js) é derivado dos CSVs
comparativos por `make benchmark-page-refresh`. The refresh publishes per-case
medians from ten complete rounds and retains the raw samples under `target/`; Native/JVM dashboard metrics
are not maintained manually in the HTML. Os gráficos permanecem neutros em relação ao
idioma; títulos, legendas e descrições acessíveis são traduzidos pelo HTML. O arquivo
`.nojekyll` permite que o conteúdo desta pasta seja publicado diretamente pelo GitHub
Pages.

The [current paired native report](../benchmarks/cormen/results/issue-196/README.md)
compares master and the integrated branch. The page also links the
[upstream Pedestal roadmap](../ROADMAP_PEDESTAL.md) and
[shared agent rules](../AGENTS.md). The Native × JVM panel retains its measured
reference revision and date; a native-only experiment does not update its dataset.

## Fonte de verdade

- O comportamento entregue é definido pelo código e pelos casos `active` em
  [`tests/conformance/`](../tests/conformance).
- O [`Makefile`](../Makefile) é a entrada operacional recomendada para build, testes,
  cobertura, compatibilidade, benchmarks e instalação.
- As especificações também descrevem trabalho futuro. Itens marcados como `[FUTURO]`,
  `xfail` ou `pending` não representam funcionalidade disponível.
- Os READMEs em `benchmarks/*/results/` são fotografias de rodadas específicas. Seus
  comandos, ambiente e versões devem permanecer associados aos CSVs correspondentes.
- O marcador em [`SNAPSHOT.md`](SNAPSHOT.md) identifica o HEAD que foi auditado. O
  commit que grava uma revisão documental é posterior por definição e não substitui
  silenciosamente esse baseline.

## Validação rápida

Execute a partir da raiz do repositório:

```bash
make help
make quality
make compatibility
```

`make all` acrescenta cobertura e os 98 benchmarks. Consulte o
[guia de uso](usage.md) para requisitos opcionais e filtros.
