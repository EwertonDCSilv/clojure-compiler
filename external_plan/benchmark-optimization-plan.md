# Plano de otimização e benchmark — Clojure Native HTTP

**Projeto:** `clojure-compiled`\
**Workload:** Backend-Driven UI, HTTP GET `/v2/screen`, resposta Protocol Buffers\
**Baseline:** 5 de dezembro de 2026\
**Escopo:** compilador AOT, Cranelift, runtime nativo, servidor HTTP e serialização Protobuf.

## 1. Objetivo

Evoluir o compilador Clojure nativo e seu runtime para oferecer throughput competitivo com servidores Java de alto desempenho, latência previsível e baixo custo de CPU e memória por requisição. A prioridade inicial é eliminar a latência de cauda excessiva sem sacrificar o throughput já alcançado.

## 2. Baseline medida

Os resultados abaixo foram reportados pelo usuário com `wrk`, em loopback, no Kubuntu. O modelo de CPU, configuração de workers, versão do compilador, RSS e perfil de alocações ainda não foram registrados.

| Métrica | 2 threads / 8 conexões / 10 s | 4 threads / 32 conexões / 60 s — A | 4 threads / 32 conexões / 60 s — B |
|---|---:|---:|---:|
| Requisições/s | 37.989,41 | 37.602,45 | 37.705,89 |
| Requisições totais | 383.676 | 2.256.267 | 2.266.133 |
| Latência média | 230,87 µs | 2,39 ms | 2,33 ms |
| p50 | — | 364 µs | 362 µs |
| p75 | — | 393 µs | 391 µs |
| p90 | — | 491 µs | 491 µs |
| p99 | — | 73,28 ms | 81,40 ms |
| Máxima | 6,39 ms | 824,33 ms | 417,39 ms |
| Transferência/s | 24,09 MB | 23,85 MB | 23,91 MB |

O throughput variou cerca de 1% entre os testes, apesar do aumento de concorrência. A razão p99/p50 no último teste foi aproximadamente 225. Isso sugere saturação ou espera irregular em algum componente, mas não identifica a causa. O gerador de carga e o servidor compartilham a máquina; as correções de latência do `wrk` também precisam ser consideradas.

**Baseline principal:** teste B, 37.705,89 req/s, p50 de 362 µs, p90 de 491 µs, p99 de 81,40 ms.

## 3. Metas de engenharia

| Indicador | Baseline | Marco intermediário | Meta final aspiracional |
|---|---:|---:|---:|
| Throughput | 37.706 req/s | ≥ 38.000 req/s | ≥ 100.000 req/s |
| p50 | 362 µs | ≤ 250 µs | 100–150 µs |
| p90 | 491 µs | ≤ 400 µs | 200–300 µs |
| p99 | 81,40 ms | ≤ 2 ms | < 1 ms |
| p99.9 | Não medido | Medir e estabilizar | Definir após baseline |
| Erros HTTP / socket | Não reportados no log | 0 durante a carga-alvo | 0 durante a carga-alvo |
| CPU por requisição | Não medido | Estabelecer baseline | Reduzir em relação à baseline |
| Alocações e bytes alocados/req | Não medidos | Instrumentar | Reduzir sem alterar semântica |
| RSS / pico de RSS | Não medidos | Estabelecer baseline | Manter estabilidade sob carga prolongada |

A meta de p50 de 150 µs representa redução de 58,6%; p99 de 1 ms, redução de 98,8%; e 100 mil req/s, ganho de 2,65× sobre a baseline B.

**Critério de comparação:** medir latência a uma carga fixa equivalente (por exemplo, 30 mil req/s) e também medir throughput máximo sustentável sob um SLO de p99. As metas finais não são previsões nem garantias; sua viabilidade depende do hardware e do trabalho realizado pelo endpoint. Não é válido comparar a melhor latência de uma configuração com o maior throughput de outra como se fossem simultâneos. Como primeiro gate, manter pelo menos 95% do throughput de referência ao reduzir o p99. A meta intermediária de 38 mil req/s deve ser avaliada considerando a variabilidade dos testes.

## 4. Referências Java e Clojure JVM

Construir comparações locais com:

| Implementação | Papel |
|---|---|
| Java JDK `HttpServer` | Baseline HTTP Java sem framework externo |
| Jetty | Servidor Java tradicional otimizado |
| Netty ou Vert.x | Referência event-driven de alto desempenho |
| Clojure JVM + HTTP-Kit ou Pedestal/Jetty | Referência mais próxima da linguagem e do workload |
| Spring MVC ou WebFlux (opcional) | Referência de framework generalista |

A comparação anterior da conversa citou p50 na ordem de centenas de microssegundos para servidores Java otimizados (por exemplo, 270 µs para Jetty, 370 µs para Vert.x e 440 µs para HTTP-Kit), e valores maiores para Spring MVC. Esses números não foram revalidados na criação deste plano, provêm de condições heterogêneas e não são critérios de aprovação. Usar os resultados locais equivalentes como fonte de verdade.

### Contrato de equivalência

- Mesmo endpoint `/v2/screen`, mensagem e campos do contrato `widgets.proto`.
- Mesmo status HTTP, content type, conteúdo decodificado, e condições de keep-alive, compressão e TLS (inicialmente sem TLS e sem compressão).
- Separar **payload pré-serializado** de **serialização por requisição**; não comparar caminhos com volumes de trabalho distintos.
- Mesmo hardware, afinidade, concorrência, duração, política de warm-up e gerador de carga.
- Registrar quantidade de threads, GC, heap da JVM e parâmetros do runtime nativo; não exigir que implementações diferentes usem o mesmo número de threads se isso distorcer a comparação, mas reportar ambas as configurações e, quando possível, testar com orçamento de CPU equivalente.
- Não confundir o número de threads do `wrk` com o número de workers do servidor.

## 5. Protocolo de benchmark reproduzível

### 5.1. Registrar ambiente

```bash
cd "$HOME/github/clojure-compiled"
OUT="$PWD/examples/protobuffer/benchmarks"
mkdir -p "$OUT"
{
  date -Is
  git rev-parse HEAD
  git status --short
  uname -a
  lscpu
  free -h
  java -version
  wrk --version
} > "$OUT/environment.txt" 2>&1
```

Registrar também flags AOT/Cranelift, configuração do runtime, versão de bibliotecas, governor de CPU, temperatura, binário e comando de execução. `wrk --version` pode não ser aceito por algumas builds; registrar a versão do pacote instalado nesse caso. Verificar que os servidores estão ativos nas portas esperadas (nativo 18081, JVM 18082 — ajustar conforme configuração real).

### 5.2. Verificar resposta antes de medir

```bash
for port in 18081 18082; do
  curl -fsS -D "$OUT/headers-$port.txt" \
    "http://127.0.0.1:$port/v2/screen" \
    -o "$OUT/payload-$port.bin" || exit 1
  wc -c "$OUT/payload-$port.bin"
done
sha256sum "$OUT"/payload-*.bin
```

Se os hashes divergirem, decodificar as mensagens usando o schema antes de concluir que os contratos diferem; a serialização Protobuf não é necessariamente canônica. Confirmar também por inspeção ou instrumentação que o trabalho de serialização é equivalente. O servidor JVM depende da correção do classpath/implementação de compatibilidade `cljn.pedestal.connector`, ainda pendente na conversa.

### 5.3. Curva de saturação e repetibilidade

```bash
cd "$HOME/github/clojure-compiled"
OUT="$PWD/examples/protobuffer/benchmarks"
mkdir -p "$OUT"
set -o pipefail

# Executar com o servidor já iniciado. Alternar a ordem em rodadas adicionais.
for rep in 1 2 3; do
  for port in 18081 18082; do
    for c in 4 8 16 32 64 128 256; do
      url="http://127.0.0.1:$port/v2/screen"
      wrk -t4 -c"$c" -d30s "$url" > /dev/null || exit 1
      wrk -t4 -c"$c" -d60s --latency "$url" \
        | tee "$OUT/port-${port}-c${c}-r${rep}.txt" || exit 1
      sleep 5
    done
  done
done
```

Executar somente os ports disponíveis durante a fase inicial. O warm-up de 30 s é ponto de partida, não garantia de estabilização do JIT; observar throughput/GC e prolongar se necessário. Repetir em ordem alternada, preferencialmente com apenas um servidor ativo por vez. Registrar mediana e dispersão entre execuções, não apenas a melhor execução. Fazer ensaio de 10–30 minutos após a seleção das melhores configurações.

### 5.4. Carga fixa

Usar `wrk2` (binário instalado separadamente; ajustar o nome conforme instalação) ou outro gerador open-loop com histograma HDR. Validar a taxa efetivamente entregue e erros/timeouts. Exemplo, quando o executável estiver disponível como `wrk2`:

```bash
for rate in 10000 20000 30000 35000 40000 50000 75000 100000; do
  wrk2 -t4 -c128 -d60s -R"$rate" --latency \
    http://127.0.0.1:18081/v2/screen \
    | tee "$OUT/fixed-rate-$rate.txt"
done
```

Aumentar conexões se necessário para que o cliente consiga manter a taxa planejada. Reportar o maior throughput que respeite p99 < 1 ms, separadamente do pico de throughput. Evitar coordinated omission e não interpretar resultados de sobrecarga como capacidade sustentável.

## 6. Profiling e investigação do p99

### 6.1. CPU, memória e escalonamento

```bash
sudo apt install -y sysstat linux-tools-common
# Instalar linux-tools-$(uname -r) se disponível para o kernel usado.
sudo ss -ltnp 'sport = :18081'
PID=12345 # substituir pelo PID real antes de executar
```

Em um terminal, durante a janela de benchmark:

```bash
pidstat -u -r -w -t -p "$PID" 1 60 | tee "$OUT/pidstat.txt"
```

Em outra execução equivalente:

```bash
sudo perf stat -e task-clock,cycles,instructions,cache-references,cache-misses,branches,branch-misses,context-switches,cpu-migrations,page-faults \
  -p "$PID" -- sleep 60 2>&1 | tee "$OUT/perf-stat.txt"
```

Sincronizar a janela de profiling com o teste de carga. Capturar todas as threads relevantes; usar medições por CPU/cgroup quando a instrumentação por processo não cobrir todos os workers. Eventos de hardware podem estar indisponíveis ou multiplexados: verificar o relatório e repetir com grupos menores de eventos. Medir overhead do profiler.

### 6.2. Perfis de execução e espera

```bash
sudo perf record -F 199 -g -p "$PID" -- sleep 60
sudo perf report --stdio > "$OUT/perf-report.txt"
```

Preservar símbolos e informações de unwind no build de profiling. Avaliar frame pointers ou DWARF conforme a cadeia de compilação. Investigar off-CPU com `perf sched` ou ferramentas eBPF (quando disponíveis); correlacionar bloqueios, wakeups e filas com os picos de latência. CPU profiling isolado não identifica todo tempo de espera.

### 6.3. Hipóteses e evidências exigidas

| Hipótese | Evidência a coletar | Intervenção se confirmada |
|---|---|---|
| Worker único/saturado | CPU por thread; fila de conexões | Distribuir trabalho entre workers, avaliar event loop |
| Contenção de locks | Tempo bloqueado; futex; off-CPU stacks | Reduzir seção crítica, particionar estado |
| Alocador ou runtime de memória | Alocações, bytes/req, lifetime, pausas | Reduzir temporários, reusar buffers com ownership seguro |
| Escritas pequenas e syscalls | Contagem de read/write/send; tamanho das escritas | Agrupar escritas e ajustar buffers, se comprovado |
| Backpressure HTTP/TCP | Filas de sockets, retransmissões, espera de escrita | Limitar filas e controlar backpressure |
| Scheduling ou competição com `wrk` | Context switches, migrações, CPU por core | Isolar CPUs do gerador, testar cliente em host separado |
| Cache/instruções | IPC, misses, perf annotate | Otimizar hotspots concretos no código gerado |
| Logging ou I/O síncrono | Stacks de espera, syscalls, timestamps | Desacoplar trabalho não essencial |

Não pressupor que Cranelift ou o alocador seja o gargalo sem medições. Examinar também se a latência de cauda é reproduzível com gerador open-loop.

## 7. Frentes de otimização

### Fase A — Baseline e observabilidade (P0)

- [ ] Corrigir e validar o servidor JVM de referência.
- [ ] Registrar ambiente, commits e configurações.
- [ ] Construir curva de saturação, carga fixa e repetibilidade.
- [ ] Validar payload e erros, separar serialização dinâmica de resposta pré-calculada.
- [ ] Medir CPU, RSS, alocações, instruções e p99.9.

**Entrega:** relatório reproduzível com baseline local nativo/JVM e artefatos brutos.

### Fase B — Latência de cauda (P0)

- [ ] Identificar waits, locks, filas, saturação e interferência do cliente.
- [ ] Instrumentar duração de accept/read, dispatch, handler, serialização e write; amostrar para reduzir overhead.
- [ ] Corrigir uma hipótese por vez e repetir o benchmark.
- [ ] Validar estabilidade por 10–30 minutos, sem crescimento anormal de RSS.

**Gate:** p99 ≤ 2 ms na carga fixa acordada, sem redução superior a 5% do throughput de referência e sem erros. Reportar simultaneamente a latência na configuração de throughput máximo.

### Fase C — Servidor HTTP e serialização (P1)

- [ ] Medir parse, routing, criação de headers e cópias de payload.
- [ ] Investigar reuso de buffers e escrita vetorizada quando suportada e vantajosa.
- [ ] Medir separadamente encode Protobuf e transporte HTTP.
- [ ] Avaliar configuração de workers, keep-alive e backpressure.
- [ ] Preservar correção, limites de memória e comportamento sob clientes lentos.

**Gate:** melhorar custo por requisição e alcançar p50 ≤ 250 µs e p90 ≤ 400 µs no workload definido, sem regressão de p99.

### Fase D — Runtime e código gerado (P1)

- [ ] Mapear funções Clojure → IR → símbolos nativos → instruções assembly.
- [ ] Identificar boxing/unboxing, chamadas indiretas, bounds checks redundantes e temporários.
- [ ] Avaliar escape analysis, especialização de tipos e inlining conforme suporte real do compilador.
- [ ] Revisar layout de objetos, localidade de cache e alocação de coleções.
- [ ] Verificar otimizações de Cranelift e gerar microbenchmarks dos hotspots.
- [ ] Introduzir testes de correção e regressão semântica para cada otimização.

**Gate:** redução mensurável de ciclos, instruções ou alocações por requisição, sem regressões funcionais.

### Fase E — Escalabilidade e validação final (P2)

- [ ] Repetir curva de saturação e carga fixa.
- [ ] Medir scaling por número de cores e workers, incluindo afinidade controlada.
- [ ] Comparar contra Java e Clojure JVM sob mesmo orçamento de CPU.
- [ ] Executar teste prolongado e teste de sobrecarga com recuperação.
- [ ] Avaliar meta aspiracional de 100 mil req/s, p50 de 100–150 µs e p99 < 1 ms, reportando se foram atingidos simultaneamente.

**Entrega:** relatório final com evidências, trade-offs e próximas prioridades.

## 8. Métricas derivadas e dashboard

| Indicador | Cálculo |
|---|---|
| CPU por requisição | tempo total de CPU / requisições bem-sucedidas na mesma janela |
| Ciclos por requisição | ciclos do servidor / requisições bem-sucedidas |
| Instruções por requisição | instruções do servidor / requisições bem-sucedidas |
| IPC | instruções / ciclos |
| Cache miss rate | cache-misses / cache-references (conforme semântica dos eventos) |
| Branch miss rate | branch-misses / branches |
| Alocações por requisição | alocações do runtime / requisições bem-sucedidas |
| Bytes alocados por requisição | bytes alocados / requisições bem-sucedidas |
| Throughput por core | req/s / cores disponíveis ao servidor; reportar também CPU efetivamente utilizada |
| Amplificação de cauda | p99 / p50 |

Coletar também cold start, tamanho do binário, tempo de build, RSS/PSS quando disponível, pico de memória e pausas de GC no JVM. Para cold start, medir do lançamento até a primeira resposta válida com porta livre, em execuções independentes; não misturar com o benchmark aquecido.

## 9. Gates de regressão e organização dos artefatos

Estrutura proposta (não criada no repositório local):

```text
examples/protobuffer/benchmarks/
├── environment.txt
├── baseline/
├── java-reference/
├── scaling/
├── fixed-rate/
├── profiling/
├── optimized/
└── reports/
```

Automatizar a coleta em script e salvar resultados por commit, workload e configuração. Em CI com runner dedicado, comparar pelo menos três execuções válidas com referência recente; sinalizar queda de throughput > 5% ou aumento de p50/p99 > 10% como limites iniciais, ajustados após medir ruído. Não estabelecer gates rígidos de performance em runners compartilhados antes de caracterizar sua variabilidade.

Formato de registro sugerido: commit, runtime, workload, modo de serialização, duração, warm-up, threads cliente/servidor, conexões, taxa alvo/real, sucessos, erros, p50/p90/p95/p99/p99.9, RSS, CPU, ciclos, instruções, alocações, flags e caminho dos logs.

## 10. Referências técnicas para implementação

- wrk: https://github.com/wg/wrk
- wrk2: https://github.com/giltene/wrk2
- Linux perf: https://perf.wiki.kernel.org/
- Cranelift: https://cranelift.dev/
- Protocol Buffers: https://protobuf.dev/
- Netty: https://netty.io/
- HTTP-Kit: https://http-kit.github.io/

Links indicados como pontos de partida; não constituem validação dos números de benchmarks externos discutidos anteriormente.

## 11. Decisão de prioridade

**Primeiro previsibilidade; depois eficiência por requisição; por último throughput máximo.** O p99 atual é o principal risco técnico demonstrado. Não perseguir 100 mil req/s ao custo de filas, latência de cauda, crescimento de memória ou alteração semântica do workload.

Este plano foi elaborado a partir dos resultados informados na conversa. Não houve acesso ao repositório local, execução dos benchmarks ou inspeção do código do runtime. As metas, gates intermediários, ferramentas e estrutura de artefatos são propostas de engenharia sujeitas a validação no ambiente real.
