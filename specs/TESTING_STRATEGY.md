# Estratégia de testes

[Índice das especificações](README.md) ·
[Guia de uso](../docs/usage.md) ·
[Contrato de conformidade](conformance/README.md)

A estratégia combina testes Rust, execução nativa end-to-end, conformidade versionada,
GC stress, cobertura e benchmarks. Clojure/JVM é apenas um oracle manual: não é
dependência da CI, do runner `verify` nem do binário produzido.

Testes unitários Rust ficam em `src/compiler/<crate>/tests/unit/<módulo>/mod.rs`, espelhando
os módulos de produção. A implementação mantém somente a declaração `#[cfg(test)]`
com `#[path]`; isso conserva a privacidade do módulo sem misturar assertions ao código
de produção. Arquivos diretamente sob `src/compiler/<crate>/tests/` continuam reservados a
contratos de integração, E2E e harnesses públicos.

## Camadas

| Camada | Entrada recomendada | Implementação | Contrato |
| --- | --- | --- | --- |
| Formatação | `make fmt-check` | `cargo fmt --all --check` | nenhuma divergência |
| Lints | `make lint` | Clippy + `clj-kondo` | zero erros e warnings |
| Unitários/integração | `make test` | `cargo test --workspace` | todos verdes |
| Runtime C | `make test-runtime` | harnesses C dedicados | invariantes, ABI, erros e GC stress |
| Cobertura | `make coverage` | `cargo-llvm-cov` | gates globais e por arquivo |
| Conformidade | `make compatibility` | runner A–E offline | ativos/xfail/checksums corretos |
| Cobertura de sintaxe | `make reader-syntax-coverage` | catálogo congelado do Reader 1.12.5 | denominador, fixtures e issues rastreáveis |
| GC | casos com `CLJN_GC_STRESS=1` | runtime e conformidade | coleta a cada alocação sem corrupção |
| Barreira de escrita | `CLJN_GC_VERIFY=1`, `make test-gc-write-barrier` | runtime, conformidade e varredura do runtime C | toda coleta menor confere com uma marcação completa; nenhuma escrita no heap sem `GC_WRITE`/`GC_INIT` (ADR-0035) |
| Benchmarks | `make benchmarks` | runners Cracking, Cormen e Exercism | checksum e métricas comparáveis |
| Corpus externo | `make exercism-compatibility` | 101 práticas, 13 conceitos e 493 arquivos pinados | transições PASS/FAIL rastreáveis |
| Oracle JVM | `make compatibility-oracle` | Clojure 1.12.5 local | operação exclusivamente manual |

Benchmarks respondem quanto custa executar a mesma carga em Native e JVM, medindo
tempo, CPU e memória após validar o checksum. Conformidade responde quais formas da
linguagem e APIs são aceitas e semanticamente corretas, usando estados
`active`/`xfail`/`pending`. Um caso de conformidade só vira benchmark quando também
oferece uma carga de desempenho determinística e útil.

Os agregadores são:

```bash
make quality  # formato, lints e testes
make all      # quality + cobertura + conformidade + 98 benchmarks
make ci       # comandos usados pelos jobs do GitHub Actions
```

Property testing, fuzzing, Miri, sanitizers e uma matriz multiplataforma mais ampla
continuam recomendados para as fases que introduzirem novas superfícies de `unsafe`,
concorrência e FFI.

### Reader fuzzing (#89)

The reader has two fuzzers with reproducible seeds:

- `make fuzz-reader` runs `src/compiler/clojure-reader/tests/fuzz.rs`. Half of the
  cases come from a grammar generator (tokens, Unicode trivia, escapes, reader macros
  and collections nested up to 24 levels); the other half mutate a level-A
  conformance input at character boundaries. Every input must be read without a
  panic, within 5 seconds, with every form and diagnostic span inside the input, on
  character boundaries and inside its parent, and with the same result through
  `FormReader` as through `read_all`. A failure prints the case seed, which
  reproduces it with `FUZZ_SEED=<seed> FUZZ_ITERATIONS=1`. Ordinary `cargo test`
  runs 2000 cases from a fixed seed. The versioned regression corpus in
  `tests/fuzz-corpus/` replays on every test run; add each input the fuzzer finds
  there. Nesting depth beyond the generator's bound is covered by the
  [reader resource limits](READER_LIMITS_SPEC.md) tests (#93).
- `make fuzz-runtime-reader` runs libFuzzer with ASan and UBSan on the runtime EDN
  reader behind `read-string`, with arbitrary bytes, including invalid UTF-8. The
  Rust reader takes `&str`, so invalid UTF-8 is rejected earlier, where the CLI
  loads source files. LeakSanitizer is off by default (`FUZZ_DETECT_LEAKS=1`
  enables it), as in the HTTP parser harness.

CI runs 300000 Rust cases, seeded by the workflow run number, and 60 seconds of
libFuzzer in the sanitizer job.

### Macroexpansion differential fuzzing (#1202)

`make fuzz-macroexpand` runs `scripts/fuzz-macroexpand.py`, the macroexpansion
profile beside the reader fuzzers. Each case draws a program from the grammar in
`scripts/macro_fuzz/grammar.py`: twelve expressions that nest core macros (`let`
destructuring, `if-let`, `cond`, `condp`, `case`, the threading macros, `loop`,
`letfn`, `dotimes`, `for` and `doseq`) over integers, booleans, vectors and maps.
The program runs on the pinned JVM Clojure (`target/benchmark-clojure/`), as a
compiled program and on the bootstrap interpreter, each process bounded by a
timeout and a 2 GiB memory scope. An expression whose printed result differs is
shrunk to a local minimum and written under `target/fuzz-macroexpand/` as a draft
fixture: `input.clj`, the JVM `expected.stdout`, each engine's result and a
`case.toml.draft` to complete with its tracking issue before the case moves under
`tests/conformance/`. Every case has its own seed, printed as it runs, and
`--replay <seed> --print` reproduces it. `FUZZ_CASES` (default 20) and `FUZZ_SEED`
select the cases; `--no-jvm` compares only the two native engines. The fuzzer is
an explicit operation, like the JVM oracle, and is not part of `make test`;
`make test-macro-fuzz` checks its generator, shrinker and output parsing offline.

O runtime C possui harnesses próprios em `src/compiler/clojure-codegen/tests/c/`. O harness
unitário inclui `runtime.c` na mesma unidade de tradução para observar invariantes
internos sem ampliar a ABI de produção. O harness de integração é compilado e linkado
separadamente, consumindo somente os símbolos públicos; os contratos fatais são
executados em subprocessos para validar status e `stderr`. As suítes rodam normalmente e
com `CLJN_GC_STRESS=1`; o harness unitário e o geracional
(`runtime_gc_generations.c`) rodam também com `CLJN_GC_STRESS=1 CLJN_GC_VERIFY=1`,
que confere a barreira de escrita em toda coleta menor (ADR-0035). Para executar
também ASan e UBSan:

```bash
make test-runtime-sanitize
```

## Suíte de conformidade

As fixtures executáveis vivem em [`tests/conformance/`](../tests/conformance):

```text
tests/conformance/
├── level-a-syntax/
│   ├── literals/
│   ├── collections/
│   ├── reader-macros/
│   ├── metadata/
│   ├── trivia/
│   └── diagnostics/
├── level-b-semantics/
│   ├── arithmetic/
│   ├── control-flow/
│   ├── functions/
│   ├── closures/
│   ├── macros/
│   ├── collections/
│   ├── records-protocols/
│   ├── exceptions/
│   ├── multimethods/
│   ├── collections/transients/
│   ├── errors/
│   ├── gc/
│   └── io/
├── level-c-stdlib/
│   ├── clojure-core/
│   ├── cljn-io/
│   ├── cljn-process/
│   ├── clojure-java-io/
│   ├── clojure-string/
│   ├── clojure-set/
│   ├── clojure-walk/
│   ├── clojure-edn/
│   └── clojure-test/
├── level-d-pure-libraries/
└── level-e-ecosystem/
```

The current inventory contains 670 cases:

- 556 `active`: executable, blocking contracts;
- 35 `xfail`: must fail for their declared reason; an unexpected pass also blocks;
- 79 `pending`: schema/checksum inventory, not implementation evidence.

Níveis A–C classificam a sintaxe, a semântica e a biblioteca realmente executáveis.
O nível D executa bibliotecas puras autocontidas, incluindo recuperação por exceção, e
registra lacunas de macros, namespaces, lazy seqs e metadata. O nível E executa aplicações autônomas de
arquivo único e transforma dependências, JARs, Java, carregamento dinâmico e concorrência
em `xfail` concretos. Projetos que exigem loader/packaging continuam `pending`.
Entre eles está uma API HTTP Hello World em Pedestal, com `deps.edn`, fonte, requisição
e resposta esperada versionados como contrato do alvo.

Cada caso é autocontido e tem `case.toml`, `input.clj` e a expectativa aplicável. O
manifesto registra `status`, `class`, `target`, `oracle`, timeout, modo GC stress, razão
e tracking. Casos `build-run` podem ainda declarar `[run]` com argv, ambiente, stdin,
exit code, plataformas e symlinks. Cada execução usa um diretório temporário:
`work.before/` define o estado inicial e `work.after/` o snapshot exato esperado.
Streams `.bin` são comparados byte a byte; mapas/sets são comparados estruturalmente;
newlines e caminhos temporários de expectativas textuais são normalizados.

A quantidade de sintaxe do Reader ainda ausente não é calculada dividindo casos
`active` pelo inventário A existente. O denominador independente está em
[`conformance/clojure-1.12.5-reader.toml`](conformance/clojure-1.12.5-reader.toml), e
as fórmulas estão em
[`conformance/READER_SYNTAX_COVERAGE.md`](conformance/READER_SYNTAX_COVERAGE.md).
`make compatibility` valida esse catálogo antes de executar as fixtures.

A matriz de I/O descrita em [IO_SPEC](IO_SPEC.md) acrescenta cenários normal, limite e
erro para core/EDN e `cljn.*`. Há casos ativos para output, flush, redirecionamento,
texto em arquivo, `read-string` e streams de string; as lacunas restantes continuam
`xfail` e não afirmam implementação.

`verify` builds the release CLI once and reuses it. `scripts/conformance.sh` runs
the suite in one process per shard, as many as the logical cores and the memory
limit allow (see [conformance/README.md](conformance/README.md#parallel-processes)),
and each shard writes `target/conformance/shards/<k>/report.json` and
`report-summary.txt`. With `CONFORMANCE_PROCS=1`, one process runs at most four
cases at a time and writes `target/conformance/report.json` and
`target/conformance/report-summary.txt`.

A `build-run` case can also run on the bootstrap interpreter, in the
`direct` and `macro-body` contexts of
[ADR-0030](adr/0030-bootstrap-aot-semantic-parity.md). The manifest lists the
engines and contexts; each run has its own report entry with engine, context
and failure phase. 188 active cases run on both engines; with them, the
offline `verify` took 164.0 s instead of 133.2 s (4 jobs, #1188). The format
is in [conformance/README.md](conformance/README.md#engines-and-contexts).
`make parity-baseline` classifies every `build-run` case on the three
engines into `tests/conformance/parity/baseline.tsv` and links each
divergence to its issue or allowed difference (#1186). In CI, `make
parity-baseline-check` fails on a new divergence (#1190) and `make
parity-report` writes the parity metrics as JSON, text and CSV (#1189).

Os checksums em `tests/conformance/checksums.sha256` tornam alterações acidentais nas
fixtures bloqueantes, incluindo os arquivos internos de projetos. O contrato completo
está em
[`conformance/README.md`](conformance/README.md).

## Oracle Clojure/JVM

O oracle é fixado em Clojure 1.12.5, não faz downloads e só roda quando o mantenedor
fornece `CLOJURE_CLASSPATH`.

```bash
CLOJURE_CLASSPATH=/caminho/clojure-1.12.5.jar:/caminho/spec.alpha.jar:/caminho/core.specs.alpha.jar \
  make compatibility-oracle
```

`oracle --bless` altera expectativas somente quando solicitado explicitamente, apenas
em casos `oracle = "equal"`, e atualiza os checksums. Divergências declaradas nunca são
sobrescritas pelo resultado da JVM.

Na comparação diferencial:

- maps e sets são comparados estruturalmente, sem depender de ordem de hash;
- erros são comparados por categoria e fragmento estável;
- diferenças documentadas usam `expected-diff`;
- acidentes de implementação da JVM não são promovidos a contrato.

## Gates de cobertura

Each `make coverage` run also writes `target/coverage/coverage.json` and a readable
crate/module summary. `config/coverage-baseline.json` is a versioned ratchet for every
crate and the high-risk modules identified in ADR-0011: a recorded line, function, or
region percentage cannot decline. Changed executable Rust lines require 90% coverage;
comments, whitespace, and lines without an LLVM coverage segment are outside the diff
denominator.

`make coverage` chama `scripts/coverage.sh`, que usa `cargo-llvm-cov` e aplica:

- no mínimo 82% de regiões;
- no mínimo 82% de funções;
- no mínimo 82% de linhas;
- no mínimo 30% de linhas em cada arquivo medido.

A historical global result recorded 84.08% regions, 82.66% functions and 83.45% lines.
The 2026-11-28 measurements on master `6568db6` and candidate `da33eff` both fail the
versioned per-crate/module ratchet. Analyzer line coverage improves 82.62% → 83.48%;
other crates are unchanged. Changed executable Rust lines cover 44/44 (100%).
No thresholds were reduced; see [the audited snapshot](../docs/SNAPSHOT.md).

## Benchmarks

Os benchmarks validam o resultado antes de aceitar métricas:

- [`benchmarks/cracking/`](../benchmarks/cracking): 60 casos por capítulo;
- [`benchmarks/cormen/`](../benchmarks/cormen): 30 casos CLRS.

Os CSVs registram, por caso e implementação, tempo de parede, CPU e pico de memória. A
comparação JVM deve manter versões, warmup, repetição e escala registrados para evitar
comparar Cranelift frio com HotSpot aquecido sem contexto.

`make benchmark-page-refresh` is the publication gate for the comparison CSVs and
Pages assets. It requires ten complete Native × JVM rounds, verifies that case
identity, scale, runtime version, checksum, and status are stable across the sample
set, then publishes the per-case median for every measured field. Ratios are
recomputed from those medians, and the ten raw CSVs are retained under `target/` for
audit. A failed or incomplete round must leave the published artifacts unchanged.

The optional optimization IR has an additional executable native A/B gate defined by
[OPTIMIZATION_IR_SPEC](OPTIMIZATION_IR_SPEC.md#13-blocking-cormen-non-regression-gate).
It compares `--ir-opt none` with `--ir-opt safe` on the same commit for at least seven
paired Cormen repetitions. A checksum difference, aggregate regression, confirmed
chapter regression, or confirmed per-case regression blocks pass promotion. The JVM
columns remain contextual and are not rewritten by that native A/B gate.

`scripts/conformance.sh verify --status active --ir-opt safe` executes the active
compiled corpus through the opt-in IR adapter. The dedicated performance gate is
`make benchmarks-cormen-ir`; passing ordinary conformance alone does not promote the
profile. The historically recorded seven-pair, scale-25 result passed at 0.9568 wall and 0.9565 CPU
candidate/control while preserving every Cormen checksum.

ADR-0015 candidates use the same paired runner with an explicit control:

```bash
benchmarks/cormen/compare-ir.sh \
  --control-ir-opt safe \
  --candidate-ir-opt safe \
  --candidate-experiment adr15 \
  --repetitions 7 --scale 25
```

The first ADR-0015 run was correctly rejected at 1.0066 wall and 1.0054 CPU because it
regressed in aggregate and exceeded the per-case median point-estimate ceiling.

## Current cross-commit native evidence

The [issue-196 report](../benchmarks/cormen/results/issue-196/README.md) records
420 matching samples across seven Cormen pairs at scale 25. Both compilers use the
same `none` profiles. Aggregate intervals include equality and the unchanged
optimization-promotion gate reports **NOT PROMOTED**. This is separate from the
historical none-versus-safe admission result and the ten-round Native/JVM reference.

## Aceite

Uma mudança está pronta quando:

1. `make quality` passa;
2. os gates de cobertura permanecem acima dos limites;
3. `make compatibility` passa sem rede e sem JVM;
4. casos novos têm status, razão, tracking e checksum;
5. mudanças de desempenho relevantes incluem checksum e metodologia reproduzível.

An IR optimization is ready only after the additional Cormen gate reports zero
aggregate, chapter, and confirmed per-case execution-time regressions.

Para promover o gate de I/O, também são obrigatórios zero handles vazados, GC stress,
sanitizers, leitura/escrita em blocos e os snapshots isolados definidos na
[IO_SPEC](IO_SPEC.md).
