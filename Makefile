SHELL := /usr/bin/env bash
.DEFAULT_GOAL := help
.NOTPARALLEL:

CARGO ?= cargo
RUSTC ?= rustc
INSTALL ?= install

CLI_PACKAGE := clojure-native-cli
CLI_NAME := clojure-native
CLI_BINARY := target/release/$(CLI_NAME)
CONTAINER_IMAGE ?= clojure-compiler:local
BENCHMARK_CHART_RENDERER := target/benchmark-tools/render-benchmark-charts
BENCHMARK_CHART_TESTS := target/benchmark-tools/render-benchmark-charts-tests
IR_AB_ANALYZER_TESTS := target/benchmark-tools/analyze-ir-ab-tests
HTTP_CHART_RENDERER := target/benchmark-tools/render-http-charts
HTTP_CHART_TESTS := target/benchmark-tools/render-http-charts-tests

PROTOBUF_BUILD_DIR ?= target/protobuf-poc
PROTOBUF_PORT ?= 18091
PROTOBUF_CONNECTIONS ?= 128
PROTOBUF_SECONDS ?= 1000
PROTOBUF_REFERENCE_SHA256 ?= 35a0e8c588a2a60cfd75d89e29527ba616a49b16a7e371cfeef7f03501a47789
PROTOBUF_NATIVE := $(abspath $(PROTOBUF_BUILD_DIR))/server-native
PROTOBUF_UNIT := protobuf-native-$(PROTOBUF_PORT)
PROTOBUF_URL := http://127.0.0.1:$(PROTOBUF_PORT)

PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
DESTDIR ?=

CRACKING_ARGS ?=
CORMEN_ARGS ?=
CORMEN_IR_ARGS ?=
EXERCISM_ARGS ?=
LISP_BENCH_ARGS ?=
LISP_BENCH_AB_ARGS ?=
LISP_STRUCTURE_ARGS ?=
REWRITE_CLJ_ARGS ?=
REWRITE_CLJ_M2 ?= $(HOME)/.m2/repository
REWRITE_CLJ_COMMIT ?= d6346fb2f9731757128938a6f168b28c8b98cc9b
CRACKING_COMPARE_ARGS ?=
CORMEN_COMPARE_ARGS ?=
EXERCISM_COMPARE_ARGS ?=
CONFORMANCE_ARGS ?=
COVERAGE_ARGS ?=
AGENT_GUARD_ARGS ?=
PEDESTAL_BASIS ?=
# Three-way comparison (#1174): recorded data directories (layouts in scripts/perf_compare),
# the configuration of each side, and the output. PERF_COMPARE_PYTHON must have matplotlib.
PERF_MASTER_DIR ?=
PERF_BASE_DIR ?=
PERF_CANDIDATE_DIR ?=
PERF_CONFIG_MASTER ?=
PERF_CONFIG_BASE ?=
PERF_CONFIG_CANDIDATE ?=
PERF_COMPARE_OUT ?= target/perf-compare
PERF_COMPARE_PYTHON ?= python3
PEDESTAL_M2 ?= $(HOME)/.m2/repository
BENCHMARK_OUTPUT_DIR ?= target/benchmarks
CRACKING_COMPARISON_CSV ?= $(BENCHMARK_OUTPUT_DIR)/cracking-comparison.csv
CORMEN_COMPARISON_CSV ?= $(BENCHMARK_OUTPUT_DIR)/cormen-comparison.csv
EXERCISM_COMPARISON_CSV ?= $(BENCHMARK_OUTPUT_DIR)/exercism-comparison.csv

.PHONY: \
	help all ci quality docs-check pre-commit pre-push hooks-install agent-feature-guard \
	wiki-reference test-wiki-reference \
	build release check container-build container-test test-container-publish test-ci-docs-prerequisites \
	fmt fmt-check lint lint-files lint-rust lint-c lint-clojure \
	test test-runtime test-runtime-sanitize test-jvm-bridge test-agent-guard test-unit-test-layout test-benchmark-aggregation test-benchmark-charts test-http-charts test-ir-ab-analyzer test-rust-file-size test-cormen-build-gate test-coverage-report test-benchmark-page-refresh test-http-benchmark-page-refresh test-asm-patterns test-compat-analysis test-macro-fuzz test-runtime-inventory test-gc-write-barrier test-lisp-bench test-perf-compare perf-compare perf-compare-check-dirs perf-compare-table perf-compare-charts lisp-bench lisp-bench-ab lisp-structure lisp-structure-baseline rewrite-clj-bench rewrite-clj-bench-ab rewrite-clj-bench-pin test-rewrite-clj-bench coverage \
	compatibility reader-syntax-coverage bootstrap-inventory runtime-abi runtime-abi-gc runtime-inventory runtime-inventory-check gc-write-inventory gc-write-inventory-check runtime-modules-check parity-baseline parity-baseline-check parity-report compatibility-list compatibility-oracle fuzz-reader fuzz-runtime-reader fuzz-macroexpand \
	exercism-compatibility \
	pedestal-upstream-check pedestal-upstream-pin pedestal-upstream-pin-sources pedestal-upstream-audit test-pedestal-upstream-audit \
	benchmarks benchmarks-cracking benchmarks-cormen benchmarks-cormen-ir benchmarks-exercism benchmarks-list \
	benchmarks-charts benchmarks-http-charts benchmark-page-refresh http-benchmark-page-refresh \
	protobuf-build protobuf-start protobuf-stop protobuf-load protobuf-watch protobuf-check test-protobuf-make \
	benchmarks-ci benchmarks-compare benchmarks-compare-cracking \
	benchmarks-compare-cormen benchmarks-compare-exercism \
	install temp clean-temp \
	compilar testes compatibilidade instalar

help:
	@printf '%s\n' \
		"clojure-compiler — rotinas do projeto" \
		"" \
		"Uso: make <alvo> [VAR=valor]" \
		"" \
		"Principais alvos:" \
		"  build                    Compila todo o workspace em modo debug" \
		"  release                  Compila o CLI otimizado em target/release" \
		"  container-build          Constrói a imagem Docker do compilador amd64" \
		"  container-test           Valida a imagem sem rede e com usuário não-root" \
		"  test                     Executa cargo test no workspace" \
		"  quality                  Formatação, documentação, lint e testes" \
		"  docs-check               Valida rustdoc, doctests e contratos documentais" \
		"  wiki-reference           Gera a referência de código da wiki em WIKI_DIR" \
		"  pre-commit               Executa higiene, formato e lints locais" \
		"  pre-push                 Executa quality e sanitizers do runtime C" \
		"  hooks-install            Ativa os hooks Git versionados neste checkout" \
		"  agent-feature-guard      Bloqueia features sem estimativa ou acima de 8 pontos" \
		"  coverage                 Executa os gates de cobertura" \
		"  compatibility            Verifica a matriz de compatibilidade A–E" \
		"  reader-syntax-coverage   Mede suporte do Reader Clojure 1.12.5" \
		"  bootstrap-inventory      Regera specs/BOOTSTRAP_INVENTORY.md" \
		"  runtime-abi              Regera runtime/01_abi.c a partir de runtime/abi.tsv e confere as colunas gc e effects" \
		"  runtime-abi-gc           Escreve as colunas gc e effects de runtime/abi.tsv a partir do grafo de chamadas" \
		"  runtime-inventory        Regera specs/RUNTIME_MODULE_INVENTORY.md e config/runtime-inventory.tsv" \
		"  runtime-inventory-check  Falha quando o inventário do runtime C está desatualizado" \
		"  gc-write-inventory       Regera config/gc-write-inventory.tsv, as escritas no heap e suas barreiras (#1173)" \
		"  gc-write-inventory-check Falha numa escrita no heap sem barreira ou com o inventário desatualizado" \
		"  runtime-modules-check    Gate de promoção do runtime modular (inventário, módulos, relatório de link)" \
		"  parity-baseline          Regera tests/conformance/parity/baseline.tsv" \
		"  parity-baseline-check    Falha em divergência nova Bootstrap × AOT × JVM" \
		"  parity-report            Relatório de paridade (JSON, texto e CSV)" \
		"  fuzz-reader              Fuzzing do reader (FUZZ_ITERATIONS, FUZZ_SEED)" \
		"  fuzz-runtime-reader      libFuzzer + ASan/UBSan no leitor do runtime (FUZZ_SECONDS)" \
		"  fuzz-macroexpand         Fuzzing diferencial de macros JVM × AOT × bootstrap (FUZZ_CASES, FUZZ_SEED)" \
		"  benchmarks               Executa as suítes Cracking, Cormen e Exercism" \
		"  benchmarks-cormen-ir     Executa o gate A/B da IR opcional no Cormen" \
		"  benchmarks-charts        Atualiza os gráficos SVG dos resultados" \
		"  benchmarks-http-charts   Atualiza os gráficos SVG do servidor HTTP" \
		"  benchmarks-compare       Compara as três suítes com Clojure/JVM AOT" \
		"  benchmark-page-refresh   Testa, mede Native × JVM e atualiza a página" \
		"  http-benchmark-page-refresh Mede o servidor HTTP Native × JVM e atualiza a página" \
		"  pre-release-check        Testa, mede, julga regressões contra o master e publica" \
		"  protobuf-build           Compila o servidor Protobuf com speed/safe" \
		"  protobuf-start           Inicia na porta 18091, com 1 GiB e CPUs 2,3" \
		"  protobuf-stop            Para o serviço Protobuf" \
		"  protobuf-load            Executa wrk: 128 conexões por 1000 s" \
		"  protobuf-watch           Acompanha memória e estado a cada 5 s" \
		"  protobuf-check           Confere o SHA-256 da resposta Protobuf" \
		"  lisp-bench               Mede 20 programas Lisp: Native × SBCL 2.2.9 (Docker) × C" \
		"  lisp-bench-ab            A/B controle × candidato na lisp-bench; falha em regressão de instruções" \
		"  perf-compare             Tabela e gráficos caso a caso master × base × candidato (PERF_*_DIR)" \
		"  perf-compare-table       Só a tabela Markdown em PERF_COMPARE_OUT/tabela.md" \
		"  perf-compare-charts      Só os gráficos PNG por suíte em PERF_COMPARE_OUT/graficos (matplotlib)" \
		"  lisp-structure           Confere a baseline estrutural (assembly, IR, módulos) da lisp-bench" \
		"  lisp-structure-baseline  Regrava benchmarks/lisp/structure/baseline.tsv (explícito)" \
		"  rewrite-clj-bench        Roda os 24 casos extremos do rewrite-clj fixado contra as saídas de referência" \
		"  rewrite-clj-bench-ab     A/B controle × candidato nos 24 casos do rewrite-clj" \
		"  rewrite-clj-bench-pin    Regrava benchmarks/rewrite-clj/manifest.json (explícito)" \
		"  test-rewrite-clj-bench   Testa o manifesto e o relatório do rewrite-clj, sem JVM" \
		"  test-lisp-bench          Testa o relatório, o gate A/B e a baseline estrutural" \
		"  test-perf-compare        Testa a tabela e os gráficos master × base × candidato" \
		"  exercism-compatibility   Audita 101 práticas, 13 conceitos e 493 arquivos Exercism" \
		"  pedestal-upstream-check Verifica o corpus Pedestal fixado, sem JVM ou rede" \
		"  pedestal-upstream-audit Mede os bloqueios nativos das seis entradas originais" \
		"  pedestal-upstream-pin   Regera o inventário de uma basis JVM local já resolvida" \
		"  pedestal-upstream-pin-sources  Fixa as fontes Pedestal alcançáveis a partir do cache local verificado" \
		"  install                  Instala clojure-native em ~/.local/bin" \
		"  all                      Executa qualidade, cobertura, compatibilidade e benchmarks" \
		"  ci                       Reproduz os comandos usados pelo GitHub Actions" \
		"" \
		"Alvos auxiliares:" \
		"  fmt | fmt-check          Formata ou valida o código Rust" \
		"  lint                     Executa higiene e lints Rust, C e Clojure" \
		"  test-runtime             Testa o runtime C" \
		"  test-runtime-sanitize    Testa o runtime C com sanitizers" \
		"  test-jvm-bridge          Testa a ponte JVM (--jvm-interop; requer JDK)" \
		"  test-agent-guard         Testa o guard rail de story points sem rede" \
		"  test-benchmark-aggregation Testa a mediana das dez rodadas publicadas" \
		"  test-pre-release-check   Testa o julgamento e a orquestração do pre-release" \
		"  test-benchmark-charts    Testa o gerador Rust de gráficos" \
		"  test-http-charts         Testa o gerador dos gráficos do servidor HTTP" \
		"  test-ir-ab-analyzer      Testa o analisador estatístico do gate de IR" \
		"  test-coverage-report     Testa o relatório e ratchet de cobertura" \
		"  compatibility-list       Lista casos da matriz de compatibilidade" \
		"  compatibility-oracle     Compara com o oracle Clojure/JVM manual" \
		"  benchmarks-list          Lista todos os casos das três suítes" \
		"  benchmarks-ci            Executa o recorte de benchmarks usado no CI" \
		"  temp                     Cria o diretório temporário local temp/ (ignorado pelo Git)" \
		"  clean-temp               Apaga todo o conteúdo de temp/ e poda worktrees removidas" \
		"" \
		"Variáveis úteis:" \
		"  CONFORMANCE_ARGS='--level A --status active'" \
		"  CRACKING_ARGS='--chapter 08 --scale 10'" \
		"  CORMEN_ARGS='--chapter 05'" \
		"  CORMEN_IR_ARGS='--repetitions 7 --scale 25'" \
		"  EXERCISM_ARGS='--scale 5'" \
		"  LISP_BENCH_ARGS='--runs 5 --cpu 11 --only fib,tak'" \
		"  REWRITE_CLJ_ARGS='--jvm --bb --only extreme-unicode'" \
		"  LISP_BENCH_AB_ARGS='--control-compiler /tmp/master/clojure-native --milestone ML1'" \
		"  CRACKING_COMPARE_ARGS='--chapter 01 --scale 25'" \
		"  CORMEN_COMPARE_ARGS='--chapter 06 --scale 25'" \
		"  EXERCISM_COMPARE_ARGS='--scale 5'" \
		"  COVERAGE_ARGS='--html'" \
		"  ISSUE=101 make agent-feature-guard" \
		"  CRACKING_COMPARISON_CSV=/tmp/cracking.csv" \
		"  CORMEN_COMPARISON_CSV=/tmp/cormen.csv" \
		"  EXERCISM_COMPARISON_CSV=/tmp/exercism.csv" \
		"  PREFIX=/usr/local ou BINDIR=/outro/diretorio/bin" \
		"  PROTOBUF_PORT=18091 PROTOBUF_CONNECTIONS=32 PROTOBUF_SECONDS=600" \
		"" \
		"Observação: coverage, all e ci exigem cargo-llvm-cov e llvm-tools-preview." \
		"" \
		"Aliases em português: compilar, testes, compatibilidade, instalar"

# Project-local scratch space (builds, worktrees, logs) kept out of the system
# /tmp, which may be a small tmpfs. Fixed path: `clean-temp` deletes it entirely.
PROJECT_TEMP := $(CURDIR)/temp

temp:
	@mkdir -p -- "$(PROJECT_TEMP)"

clean-temp:
	@rm -rf -- "$(PROJECT_TEMP)"
	@mkdir -p -- "$(PROJECT_TEMP)"
	@git worktree prune
	@printf 'temp/ limpo: %s\n' "$(PROJECT_TEMP)"

all: quality coverage compatibility benchmarks

ci: quality coverage benchmarks-ci compatibility

quality: fmt-check docs-check lint test

docs-check:
	scripts/check-docs.sh

pre-commit:
	scripts/pre-commit.sh --all

pre-push: quality test-runtime-sanitize

hooks-install:
	scripts/install-git-hooks.sh

agent-feature-guard:
	scripts/check-agent-story-points.sh $(if $(ISSUE),--issue $(ISSUE)) $(AGENT_GUARD_ARGS)

build:
	$(CARGO) build --workspace

release:
	$(CARGO) build --release -p $(CLI_PACKAGE)

container-build:
	docker build --platform linux/amd64 --provenance=false --build-arg VCS_REF=$$(git rev-parse HEAD) --tag "$(CONTAINER_IMAGE)" .

container-test:
	scripts/test-container.sh "$(CONTAINER_IMAGE)"

test-container-publish:
	python3 -m unittest discover -s tests/scripts -p container_publish.py -v

test-ci-docs-prerequisites:
	python3 -m unittest discover -s tests/scripts -p ci_docs_prerequisites.py -v

test-wiki-reference:
	python3 -m unittest discover -s tests/scripts -p wiki_reference.py -v

wiki-reference:
	@test -n "$(WIKI_DIR)" || { echo "defina WIKI_DIR=<clone de clojure-compiler.wiki>" >&2; exit 2; }
	python3 scripts/wiki_reference/generate.py --source . --out "$(WIKI_DIR)"

check:
	$(CARGO) check --workspace --all-targets

fmt:
	$(CARGO) fmt --all
	rustfmt --edition 2021 benchmarks/render-benchmark-charts.rs
	rustfmt --edition 2021 benchmarks/render-http-charts.rs
	rustfmt --edition 2021 benchmarks/analyze-ir-ab.rs

fmt-check:
	$(CARGO) fmt --all --check
	rustfmt --edition 2021 --check benchmarks/render-benchmark-charts.rs
	rustfmt --edition 2021 --check benchmarks/render-http-charts.rs
	rustfmt --edition 2021 --check benchmarks/analyze-ir-ab.rs

lint: lint-files lint-rust lint-c lint-clojure

lint-files:
	scripts/check-file-hygiene.sh --tracked
	scripts/check-rust-file-size.sh

lint-rust:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

lint-c:
	scripts/lint-c.sh

lint-clojure:
	scripts/lint-clojure.sh

test: test-ci-docs-prerequisites test-wiki-reference test-container-publish test-agent-guard test-unit-test-layout test-benchmark-aggregation test-benchmark-charts test-http-charts test-ir-ab-analyzer test-rust-file-size test-cormen-build-gate test-coverage-report test-benchmark-page-refresh test-http-benchmark-page-refresh test-pedestal-upstream-audit test-protobuf-make test-pre-release-check test-asm-patterns test-compat-analysis test-macro-fuzz test-runtime-inventory test-gc-write-barrier test-lisp-bench test-rewrite-clj-bench test-perf-compare
	$(CARGO) test --workspace

test-agent-guard:
	tests/scripts/check-agent-story-points.sh

test-unit-test-layout:
	tests/scripts/check-unit-test-layout.sh
	python3 -m unittest discover -s tests/scripts -p unit_test_layout.py -v

test-runtime:
	scripts/test-runtime-c.sh

test-runtime-sanitize:
	scripts/test-runtime-c.sh --sanitize

test-jvm-bridge:
	scripts/test-jvm-bridge.sh

fuzz-http:
	scripts/fuzz-http.sh $(FUZZ_SECONDS)

FUZZ_ITERATIONS ?= 200000
FUZZ_SEED ?= 0xc10e5eed89

fuzz-reader:
	CLJN_READER_FUZZ_ITERATIONS=$(FUZZ_ITERATIONS) CLJN_READER_FUZZ_SEED=$(FUZZ_SEED) \
		$(CARGO) test --release -p clojure-reader --test fuzz

fuzz-runtime-reader:
	scripts/fuzz-runtime-reader.sh $(FUZZ_SECONDS)

FUZZ_CASES ?= 20

fuzz-macroexpand: release
	python3 scripts/fuzz-macroexpand.py --iterations $(FUZZ_CASES) --seed $(FUZZ_SEED)

$(IR_AB_ANALYZER_TESTS): benchmarks/analyze-ir-ab.rs
	mkdir -p "$(dir $@)"
	$(RUSTC) --edition=2021 -D warnings --test "$<" -o "$@"

test-ir-ab-analyzer: $(IR_AB_ANALYZER_TESTS)
	$(IR_AB_ANALYZER_TESTS)

test-rust-file-size:
	tests/scripts/check-rust-file-size.sh

test-cormen-build-gate:
	tests/scripts/compare-cormen-builds.sh

test-coverage-report:
	tests/scripts/coverage-report.sh

test-asm-patterns:
	python3 tests/scripts/asm-patterns.py

test-compat-analysis:
	python3 -m unittest discover -s tests/scripts -p compat_analysis.py -v

test-macro-fuzz:
	python3 -m unittest discover -s tests/scripts -p macro_fuzz.py -v

test-runtime-inventory:
	python3 -m unittest discover -s tests/scripts -p runtime_inventory.py -v

# The write-barrier scan of ADR-0035 (#1173): its unit contracts, then the runtime itself.
test-gc-write-barrier:
	python3 -m unittest discover -s tests/scripts -p gc_write_barrier.py -v
	python3 scripts/gc-write-barrier.py --check

test-rewrite-clj-bench:
	python3 -m unittest discover -s tests/scripts -p rewrite_clj_bench.py -v

test-lisp-bench:
	python3 -m unittest discover -s tests/scripts -p 'lisp_bench_*.py' -v

# The three-way benchmark table and charts (#1174): unit contracts, no matplotlib needed.
test-perf-compare:
	python3 -m unittest discover -s tests/scripts -p perf_compare_tools.py -v

test-pedestal-upstream-audit:
	python3 tests/scripts/pedestal-upstream-audit.py
	python3 scripts/pedestal-upstream-audit.py check

pedestal-upstream-check:
	python3 scripts/pedestal-upstream-audit.py check

pedestal-upstream-pin:
	python3 scripts/pedestal-upstream-audit.py pin --basis "$(PEDESTAL_BASIS)" --m2 "$(PEDESTAL_M2)"

pedestal-upstream-pin-sources:
	python3 scripts/pedestal-upstream-audit.py pin-sources --m2 "$(PEDESTAL_M2)"

pedestal-upstream-audit: release
	python3 scripts/pedestal-upstream-audit.py audit --compiler "$(abspath $(CLI_BINARY))" --check

test-benchmark-page-refresh:
	tests/scripts/refresh-benchmark-page.sh
	tests/scripts/render-benchmark-page-data.sh

test-http-benchmark-page-refresh:
	tests/scripts/refresh-http-benchmark-page.sh
	tests/scripts/http-collect-rounds.py

test-benchmark-aggregation:
	tests/scripts/aggregate-benchmark-runs.sh
	tests/scripts/compare-clojure-jvm-reference.sh

coverage: test-coverage-report
	scripts/coverage.sh $(COVERAGE_ARGS)

compatibility:
	scripts/conformance.sh reader-coverage
	scripts/conformance.sh verify $(CONFORMANCE_ARGS)

reader-syntax-coverage:
	scripts/conformance.sh reader-coverage $(CONFORMANCE_ARGS)

parity-baseline:
	scripts/conformance.sh parity-baseline --write $(CONFORMANCE_ARGS)

parity-baseline-check:
	scripts/conformance.sh parity-baseline --check $(CONFORMANCE_ARGS)

parity-report:
	scripts/conformance.sh parity-report $(CONFORMANCE_ARGS)

bootstrap-inventory:
	CLJN_BLESS_INVENTORY=1 $(CARGO) test -q -p clojure-native-cli --test bootstrap_inventory

runtime-abi:
	CLJN_BLESS_RUNTIME_ABI=1 $(CARGO) test -q -p clojure-codegen --lib the_generated_prototypes_are_the_table
	python3 scripts/runtime-abi-gc.py --check

# Writes the GC-effect and call-effect columns of runtime/abi.tsv from the runtime's call graph (#1263, #502).
runtime-abi-gc:
	python3 scripts/runtime-abi-gc.py

runtime-inventory:
	python3 scripts/runtime-inventory.py

gc-write-inventory:
	python3 scripts/gc-write-barrier.py

gc-write-inventory-check:
	python3 scripts/gc-write-barrier.py --check

runtime-inventory-check:
	python3 scripts/runtime-inventory.py --check
	python3 scripts/runtime-abi-gc.py --check

# Promotion gate of the modular runtime (#1215): the inventory is current,
# every module builds and links on its own, and the link-report, symbol and
# executable-size contracts of tests/link_report.rs hold.
runtime-modules-check: runtime-inventory-check
	$(CARGO) test -q -p clojure-codegen --test runtime_c every_runtime_module_compiles_and_links_on_its_own
	$(CARGO) test -q -p clojure-native-cli --test link_report

compatibility-list:
	scripts/conformance.sh list $(CONFORMANCE_ARGS)

compatibility-oracle:
	scripts/conformance.sh oracle --check $(CONFORMANCE_ARGS)

exercism-compatibility: release
	benchmarks/exercism/compile-all.sh
	benchmarks/exercism/compile-all.sh \
		--scope concepts \
		--report tests/conformance/level-d-pure-libraries/external/exercism/compilation.tsv
	benchmarks/exercism/compile-all.sh \
		--scope all \
		--report benchmarks/exercism/results/all-files.tsv

benchmarks: benchmarks-cracking benchmarks-cormen benchmarks-exercism

benchmarks-cracking: release
	benchmarks/cracking/run.sh $(CRACKING_ARGS)

benchmarks-cormen: release
	benchmarks/cormen/run.sh $(CORMEN_ARGS)

benchmarks-cormen-ir: release
	benchmarks/cormen/compare-ir.sh $(CORMEN_IR_ARGS)

benchmarks-exercism: release
	benchmarks/exercism/run.sh $(EXERCISM_ARGS)

lisp-bench: release
	benchmarks/lisp/run.sh $(LISP_BENCH_ARGS)

lisp-bench-ab: release
	benchmarks/lisp/compare.sh $(LISP_BENCH_AB_ARGS)

# Case-by-case comparison of recorded benchmark data (#1174); runs no benchmark.
perf-compare: perf-compare-table perf-compare-charts

perf-compare-check-dirs:
	@test -n "$(PERF_MASTER_DIR)" -a -n "$(PERF_BASE_DIR)" -a -n "$(PERF_CANDIDATE_DIR)" || \
		{ echo "erro: defina PERF_MASTER_DIR, PERF_BASE_DIR e PERF_CANDIDATE_DIR" >&2; exit 2; }

perf-compare-table: perf-compare-check-dirs
	mkdir -p "$(PERF_COMPARE_OUT)"
	python3 scripts/perf-compare-table.py --master "$(PERF_MASTER_DIR)" --base "$(PERF_BASE_DIR)" \
		--candidate "$(PERF_CANDIDATE_DIR)" --config-master "$(PERF_CONFIG_MASTER)" \
		--config-base "$(PERF_CONFIG_BASE)" --config-candidate "$(PERF_CONFIG_CANDIDATE)" \
		--out "$(PERF_COMPARE_OUT)/tabela.md"

perf-compare-charts: perf-compare-check-dirs
	$(PERF_COMPARE_PYTHON) scripts/perf-compare-charts.py --master "$(PERF_MASTER_DIR)" \
		--base "$(PERF_BASE_DIR)" --candidate "$(PERF_CANDIDATE_DIR)" \
		--out-dir "$(PERF_COMPARE_OUT)/graficos" \
		--subtitle "master: $(PERF_CONFIG_MASTER) · base: $(PERF_CONFIG_BASE) · candidato: $(PERF_CONFIG_CANDIDATE)"

lisp-structure: release
	benchmarks/lisp/structure.sh $(LISP_STRUCTURE_ARGS)

lisp-structure-baseline: release
	benchmarks/lisp/structure.sh --write-baseline $(LISP_STRUCTURE_ARGS)

rewrite-clj-bench: release
	benchmarks/rewrite-clj/run.sh $(REWRITE_CLJ_ARGS)

rewrite-clj-bench-ab: release
	benchmarks/rewrite-clj/run.sh --compare $(REWRITE_CLJ_ARGS)

rewrite-clj-bench-pin:
	python3 benchmarks/rewrite-clj/manifest.py write benchmarks/rewrite-clj --m2 "$(REWRITE_CLJ_M2)" \
		--meta rewrite-clj.commit=$(REWRITE_CLJ_COMMIT) \
		--meta rewrite-clj.upstream=https://github.com/clj-commons/rewrite-clj \
		--meta rewrite-clj.license=MIT --meta jvm.clojure=1.12.5 --meta jvm.tools-reader=1.6.0 \
		--meta "jvm.jdk=$$(java -version 2>&1 | head -1 | sed -E 's/^openjdk version \"([^\"]+)\".*/openjdk \1/')" \
		--meta "bb=$$(bb --version)"

benchmarks-list:
	benchmarks/cracking/run.sh --list $(CRACKING_ARGS)
	benchmarks/cormen/run.sh --list $(CORMEN_ARGS)
	benchmarks/exercism/run.sh --list $(EXERCISM_ARGS)

$(BENCHMARK_CHART_RENDERER): benchmarks/render-benchmark-charts.rs
	mkdir -p "$(dir $@)"
	$(RUSTC) --edition=2021 -D warnings -O "$<" -o "$@"

$(BENCHMARK_CHART_TESTS): benchmarks/render-benchmark-charts.rs
	mkdir -p "$(dir $@)"
	$(RUSTC) --edition=2021 -D warnings --test "$<" -o "$@"

test-benchmark-charts: $(BENCHMARK_CHART_TESTS)
	$(BENCHMARK_CHART_TESTS)

$(HTTP_CHART_RENDERER): benchmarks/render-http-charts.rs
	mkdir -p "$(dir $@)"
	$(RUSTC) --edition=2021 -D warnings -O "$<" -o "$@"

$(HTTP_CHART_TESTS): benchmarks/render-http-charts.rs
	mkdir -p "$(dir $@)"
	$(RUSTC) --edition=2021 -D warnings --test "$<" -o "$@"

test-http-charts: $(HTTP_CHART_TESTS)
	$(HTTP_CHART_TESTS)

# Charts of the HTTP server benchmark (#353): versioned results and project page.
benchmarks-http-charts: $(HTTP_CHART_RENDERER)
	$(HTTP_CHART_RENDERER) benchmarks/http/protobuf-ui/results/rounds.csv \
		benchmarks/http/protobuf-ui/results/charts
	$(HTTP_CHART_RENDERER) benchmarks/http/protobuf-ui/results/rounds.csv \
		docs/assets/benchmarks/http

benchmarks-charts: $(BENCHMARK_CHART_RENDERER)
	$(BENCHMARK_CHART_RENDERER) \
		benchmarks/cracking/results/extreme.csv \
		benchmarks/cracking/results/charts \
		"Cracking"
	$(BENCHMARK_CHART_RENDERER) \
		benchmarks/cormen/results/extreme.csv \
		benchmarks/cormen/results/charts \
		"Cormen/CLRS"
	$(BENCHMARK_CHART_RENDERER) \
		benchmarks/exercism/results/extreme.csv \
		benchmarks/exercism/results/charts \
		"Exercism"
	$(BENCHMARK_CHART_RENDERER) \
		benchmarks/cracking/results/extreme.csv \
		docs/assets/benchmarks/cracking \
		"Cracking"
	$(BENCHMARK_CHART_RENDERER) \
		benchmarks/cormen/results/extreme.csv \
		docs/assets/benchmarks/cormen \
		"Cormen/CLRS"
	$(BENCHMARK_CHART_RENDERER) \
		benchmarks/exercism/results/extreme.csv \
		docs/assets/benchmarks/exercism \
		"Exercism"

benchmark-page-refresh:
	scripts/refresh-benchmark-page.sh

http-benchmark-page-refresh:
	scripts/refresh-http-benchmark-page.sh

pre-release-check:
	python3 scripts/pre-release-check.py $(PRE_RELEASE_ARGS)

test-pre-release-check:
	python3 tests/scripts/pre-release-check.py
	python3 tests/scripts/benchmark-artifacts.py
	python3 tests/scripts/benchmark_build_config.py

# Manual Protobuf lifecycle: one port and systemd unit for load and monitoring.
protobuf-build: release
	mkdir -p "$(PROTOBUF_BUILD_DIR)"
	cd "$(PROTOBUF_BUILD_DIR)" && "$(abspath $(CLI_BINARY))" build \
		"$(abspath examples/protobuffer/server.clj)" -o server-native --opt-level speed --ir-opt safe

protobuf-start:
	@test -x "$(PROTOBUF_NATIVE)" || { printf '%s\n' "Execute make protobuf-build primeiro." >&2; exit 2; }
	systemd-run --user --unit="$(PROTOBUF_UNIT)" --collect \
		-p MemoryAccounting=yes -p MemoryMax=1G -p MemorySwapMax=0 \
		-p WorkingDirectory="$(abspath $(PROTOBUF_BUILD_DIR))" \
		env PORT="$(PROTOBUF_PORT)" taskset -c 2,3 "$(PROTOBUF_NATIVE)"
	@curl --fail --silent --retry 10 --retry-connrefused \
		--retry-delay 1 --retry-max-time 15 --max-time 2 --output /dev/null "$(PROTOBUF_URL)/health" || { \
		systemctl --user stop "$(PROTOBUF_UNIT)"; \
		printf '%s\n' "Servidor não respondeu em $(PROTOBUF_URL)/health; consulte journalctl --user -u $(PROTOBUF_UNIT)." >&2; exit 1; }

protobuf-stop:
	systemctl --user stop "$(PROTOBUF_UNIT)"

protobuf-check:
	mkdir -p "$(PROTOBUF_BUILD_DIR)"
	curl --fail --silent --show-error --max-time 5 \
		--output "$(PROTOBUF_BUILD_DIR)/screen.bin" "$(PROTOBUF_URL)/v2/screen"
	@printf '%s  %s\n' "$(PROTOBUF_REFERENCE_SHA256)" "$(PROTOBUF_BUILD_DIR)/screen.bin" | sha256sum --check

protobuf-load: protobuf-check
	taskset -c 4,5,10,11 wrk -t$$(( $(PROTOBUF_CONNECTIONS) < 4 ? $(PROTOBUF_CONNECTIONS) : 4 )) \
		-c$(PROTOBUF_CONNECTIONS) -d$(PROTOBUF_SECONDS)s --latency "$(PROTOBUF_URL)/v2/screen"
	$(MAKE) --no-print-directory protobuf-check

protobuf-watch:
	watch -n5 systemctl --user show "$(PROTOBUF_UNIT)" -p MemoryCurrent -p MemoryPeak -p ActiveState

test-protobuf-make:
	tests/scripts/protobuf-make.sh

benchmarks-ci: release
	benchmarks/cracking/run.sh --chapter 01
	benchmarks/cormen/run.sh

benchmarks-compare: benchmarks-compare-cracking benchmarks-compare-cormen benchmarks-compare-exercism

benchmarks-compare-cracking: release
	mkdir -p "$(dir $(CRACKING_COMPARISON_CSV))"
	benchmarks/cracking/compare-clojure.sh --csv "$(CRACKING_COMPARISON_CSV)" $(CRACKING_COMPARE_ARGS)

benchmarks-compare-cormen: release
	mkdir -p "$(dir $(CORMEN_COMPARISON_CSV))"
	benchmarks/cormen/compare-clojure.sh --csv "$(CORMEN_COMPARISON_CSV)" $(CORMEN_COMPARE_ARGS)

benchmarks-compare-exercism: release
	mkdir -p "$(dir $(EXERCISM_COMPARISON_CSV))"
	benchmarks/exercism/compare-clojure.sh --csv "$(EXERCISM_COMPARISON_CSV)" $(EXERCISM_COMPARE_ARGS)

install: release
	@test -n "$(BINDIR)" || { printf '%s\n' "BINDIR não pode ser vazio." >&2; exit 2; }
	$(INSTALL) -d "$(DESTDIR)$(BINDIR)"
	$(INSTALL) -m 0755 "$(CLI_BINARY)" "$(DESTDIR)$(BINDIR)/$(CLI_NAME)"
	@printf 'Instalado: %s\n' "$(DESTDIR)$(BINDIR)/$(CLI_NAME)"
	@case ":$$PATH:" in \
		*":$(BINDIR):"*) ;; \
		*) printf 'Aviso: adicione %s ao PATH para chamar %s diretamente.\n' \
			"$(BINDIR)" "$(CLI_NAME)" ;; \
	esac

compilar: release

testes: test

compatibilidade: compatibility

instalar: install
