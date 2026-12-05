# Clojure Native — HTTP Benchmark & Performance Evaluation

**Documento de referência para uma nova suíte de benchmarks do `clojure-compiler`**\
**Data:** 05/12/2026\
**Projeto:** [EwertonDCSilv/clojure-compiler](https://github.com/EwertonDCSilv/clojure-compiler)\
**Estado:** proposta de protocolo experimental baseada na PoC discutida e executada neste chat.\
**Acompanhamento:** épico [#333](https://github.com/EwertonDCSilv/clojure-compiler/issues/333) — fatias #334 (versionar a PoC e gate de equivalência), #335 (controle de memória por cgroup), #336 (workloads e rodadas pareadas), #337 (memória mínima por SLO e soak), #338 (telemetria de GC nativa), #339 (bug do `-o` relativo).

## 1. Objetivo

Construir uma suíte de benchmarks HTTP reproduzível, capaz de medir a eficiência do compilador nativo em workloads próximos de aplicações reais, além dos benchmarks algorítmicos existentes. O objetivo não é apenas maximizar requests/sec: é reduzir o custo computacional por requisição válida, preservando correção semântica, throughput, latência e estabilidade.

A suíte deverá comparar:

- Clojure Native sem otimizações opcionais;
- Clojure Native com otimizações Cranelift;
- Clojure Native com otimizações da IR própria;
- Clojure/JVM executando a mesma lógica de aplicação, com um adaptador HTTP equivalente;
- posteriormente, Pedestal/JVM + Jetty e GraalVM Native Image, quando for possível reproduzir contratos e condições equivalentes.

O benchmark deverá distinguir a eficiência do compilador/codegen da eficiência do runtime, do encoder Protobuf, do roteamento e da implementação HTTP/TCP. Não atribuir automaticamente ao compilador diferenças produzidas pela infraestrutura de rede ou pela estratégia de cache.

## 2. Contexto e estado do projeto

O `clojure-native` compila um subconjunto de Clojure para executáveis nativos usando Rust, Cranelift e runtime C. O projeto é experimental. Na versão documental consultada no chat, havia um servidor HTTP síncrono, roteamento e interceptors próprios, suporte a `Bytes` e garbage collector preciso, não móvel, single-threaded e mark-sweep.

O servidor usa os namespaces `cljn.*`, não o Pedestal upstream completo. A integração com as classes e namespaces upstream continua em evolução. O código de aplicação utiliza mapas, vetores persistentes, funções, operações de bytes e recursão, exercitando partes relevantes do runtime.

O repositório já publica uma comparação algorítmica de 98 workloads Native × JVM. O snapshot medido em 28/11/2026 (commit `73f6dd4`) reportou os valores abaixo. Eles contextualizam o potencial de redução de memória, mas não são resultados HTTP.

| Suíte | Wall Native / JVM (s) | CPU Native / JVM (s) | RSS mediano Native / JVM (MiB) |
|---|---:|---:|---:|
| Cracking | 5,10 / 23,99 | 4,90 / 50,56 | 4,7 / 119,4 |
| Cormen | 23,41 / 17,32 | 23,19 / 32,64 | 13,4 / 271,4 |
| Exercism | 18,72 / 8,68 | 18,66 / 12,65 | 7,8 / 429,1 |

Os 98 workloads apresentaram checksums equivalentes conforme o README consultado; a JVM vence em alguns casos de wall time e CPU. Não extrapolar essas reduções de RSS para serviços HTTP sem medições próprias.

## 3. PoC: Server-Driven UI via Protobuf

### 3.1. V1 — Código Dart encapsulado

O primeiro servidor responde a `GET /v1/screen` na porta 18080 com `application/x-protobuf`, contendo:

```protobuf
syntax = "proto3";
package native_ui;
message ScreenResponse {
  string screen_id = 1;
  string dart_code = 2;
  uint32 version = 3;
}
```

O encoder foi implementado em Clojure, sem biblioteca Protobuf externa, usando varint, campos length-delimited, vetores de bytes e `cljn.io`. Na V1 original, a mensagem era serializada a cada requisição.

**Validação realizada pelo usuário:** o servidor foi compilado e executado; o cliente Dart decodificou com sucesso `home`, versão `1` e o código Dart recebido. Uma resposta HTTP observada tinha `Content-Length: 562` bytes e `Connection: close`. Essa validação não demonstra execução dinâmica do código Dart pelo Flutter nem valida todas as respostas sob carga.

### 3.2. V2 — Árvore declarativa de widgets

A evolução proposta substitui o código Dart por dados tipados, permitindo que um renderer Flutter genérico instancie componentes previamente compilados. O novo `widgets.proto` define `UiScreen` e `UiNode` recursivo, com campos de texto, cor ARGB, padding, spacing, tamanho de fonte, radius, filhos e ações conhecidas. As telas home e details são definidas pelo backend. Não há execução arbitrária de código Dart.

Endpoints V2:

| Método | Caminho | Porta nativa | Finalidade |
|---|---|---:|---|
| GET | `/health` | 18081 | Health check |
| GET | `/v2/screen` | 18081 | Tela principal |
| GET | `/v2/screen/details` | 18081 | Tela secundária |

A versão V2 proposta pré-serializa os payloads estáticos na inicialização (`home-response`, `details-response`). Isso reduz alocações da aplicação por requisição, mas não elimina as do transporte. A V2 substitui a V1 no `server.clj` atual proposto. O chat não contém resultados numéricos de benchmark V2 nem confirmação explícita da equivalência com a JVM ou da renderização V2; tais validações permanecem pendentes para esta suíte.

## 4. Baseline HTTP já observada

Comando executado pelo usuário no Kubuntu:

```bash
wrk -t4 -c32 -d60s --latency http://127.0.0.1:18080/v1/screen
```

| Métrica | V1 Native — observado |
|---|---:|
| Threads do gerador de carga | 4 |
| Conexões concorrentes | 32 |
| Duração nominal | 60 s |
| Requisições concluídas pelo wrk | 206.641 |
| Throughput | 3.441,54 req/s |
| Latência média | 17,43 ms |
| Desvio-padrão da latência | 91,32 ms |
| P50 | 4,08 ms |
| P75 | 4,75 ms |
| P90 | 6,62 ms |
| P99 | 492,07 ms |
| Máxima | 1,67 s |
| Timeouts reportados | 20 |
| Erros de connect / read / write | 0 / 0 / 0 |
| Dados recebidos | 129,87 MB |
| Transferência | 2,16 MB/s |

P99/P50 ≈ 120,6. Há uma cauda de latência expressiva, apesar da baixa mediana. O total de respostas HTTP 200 válidas e a integridade de todos os payloads durante a carga não foram medidos; `wrk` conta respostas concluídas, não necessariamente respostas semanticamente corretas. Os 20 timeouts são contadores do gerador, não uma taxa de falha de negócio inferida. O throughput efetivo de respostas válidas pode ser diferente.

Não foram registrados CPU, RSS, commit exato do binário, hardware, configuração do kernel ou opções de compilação dessa execução. Portanto, é uma referência histórica, não uma baseline controlada apta a sustentar alegações de superioridade sobre JVM. V1 e V2 têm payloads e estratégias de serialização diferentes.

## 5. Hipóteses de gargalos e linhas de investigação

Os arquivos consultados no repositório durante o chat:

| Local | Evidência observada | Hipótese a testar |
|---|---|---|
| `src/compiler/clojure-codegen/runtime/160_server.c` | `listen(fd, 16)`, accept/recv bloqueantes, servidor síncrono | Pressão na fila TCP, retransmissões e head-of-line blocking |
| `src/compiler/clojure-codegen/runtime/150_http.c` | Resposta força `connection: close`; parser/serializer com regiões sem GC | Custo de novas conexões, cópias e serialização HTTP |
| `src/compiler/clojure-codegen/runtime/10_gc.c` | Mark-sweep síncrono; `gc_threshold = 100000`; `CLJN_GC_STRESS`, `CLJN_GC_OFF` | Pausas de coleta e pressão de alocação |
| `examples/protobuffer/server.clj` | Encoder baseado em vetores e `reduce`; V2 com payloads pré-computados | Custo de alocação, operações persistentes e dispatch |
| `src/stdlib/cljn/pedestal/route.clj` | Busca linear de rotas | Custo crescente com número de rotas |

Nenhuma dessas hipóteses foi confirmada como causa dominante da P99 de 492 ms. Aumentar backlog, pré-serializar e implementar keep-alive são intervenções diferentes; testar isoladamente. Keep-alive exige mudanças de lifecycle, framing e gestão de conexões, não apenas a alteração de um header. Não ativar múltiplas threads no runtime antes de estabelecer segurança do GC e das estruturas compartilhadas.

## 6. Organização proposta

Raiz local informada pelo usuário: `~/github/clojure-compiled`.

```text
clojure-compiled/
├── examples/protobuffer/
│   ├── server.clj              # V2 atual proposto
│   ├── screen.proto            # V1
│   ├── widgets.proto           # V2
│   ├── dart_client/            # cliente CLI V1
│   ├── flutter_web/            # renderer Web + Linux
│   └── jvm/cljn/               # adaptadores JVM (existentes, não versionados ainda: #334)
│       ├── io.clj
│       └── pedestal/
│           ├── connector.clj
│           └── service.clj
├── benchmarks/http/            # destino proposto para suíte permanente
│   ├── README.md
│   ├── fixtures/               # payloads e aplicações congelados
│   ├── workloads/              # cenários HTTP e encode-only
│   ├── scripts/                # build, execução, validação e relatório
│   └── results/                # resultados versionáveis selecionados
└── target/http-bench/          # binários, perf.data e saídas brutas locais
```

`benchmarks/http/` é um caminho sugerido: o repositório já menciona benchmarks HTTP; inventariar a estrutura existente antes de criar arquivos ou substituir a suíte. Preservar o padrão de Makefile e relatórios já usado no projeto.

## 7. Build reproduzível — mesma aplicação V2

### 7.1. Preparação

```bash
cd "$HOME/github/clojure-compiled"
sudo apt install -y wrk sysstat protobuf-compiler curl binutils time lsof iproute2
make release
mkdir -p target/http-bench
```

Registrar a versão do compilador, do runtime C e dos fixtures. Os pacotes do `perf` dependem do kernel (`linux-tools-common`, `linux-tools-$(uname -r)` em instalações Ubuntu compatíveis); verificar `perf --version` e disponibilidade dos contadores.

### 7.2. Bug conhecido do argumento `-o`

O usuário observou `erro ao escrever objeto: No such file or directory (os error 2)` ao informar `-o target/native-ui-server`. A implementação consultada em `src/compiler/clojure-native-cli/src/main.rs` construía o objeto e runtime C temporários a partir de `out_name`:

```rust
let tmp = std::env::temp_dir();
let obj_path = tmp.join(format!("{out_name}.o"));
let rt_path = tmp.join(format!("{out_name}.cljn_runtime.c"));
```

O caminho relativo virava, por exemplo, `/tmp/target/native-ui-server.o`. O contorno abaixo usa nome de saída simples e depois `mv`. A correção estrutural proposta é usar diretório temporário exclusivo por build (por exemplo, `tempfile::tempdir`), com nomes internos fixos, mantendo o `-o` apenas para o destino final. Em 05/12/2026 o código continuava igual no `master` (`5547b06`); a correção é a issue #339.

### 7.3. Matriz de compilação A/B

```bash
cd "$HOME/github/clojure-compiled"
mkdir -p target/http-bench

build_variant() {
  local name="$1" opt="$2" ir="$3"
  ./target/release/clojure-native build \
    examples/protobuffer/server.clj \
    --opt-level "$opt" --ir-opt "$ir" \
    --ir-stats "target/http-bench/$name-ir.json" \
    -o "$name" && mv "$name" "target/http-bench/$name"
}

build_variant http-native-base none none
build_variant http-native-speed speed none
build_variant http-native-ir none safe
build_variant http-native-full speed safe
```

| Variante | Cranelift | IR |
|---|---|---|
| Native-base | none | none |
| Native-speed | speed | none |
| Native-ir | none | safe |
| Native-full | speed | safe |

`speed-and-size` pode integrar um experimento adicional de tamanho de binário. Manter o source e payload idênticos entre essas variantes. As opções são conhecidas na documentação consultada; confirmar via `clojure-native build --help` conforme o commit local. Não assumir que as otimizações são sempre vantajosas.

Para reproduzir a configuração otimizada discutida:

```bash
./target/http-bench/http-native-full
```

As variantes nativas usam a mesma porta 18081: executar uma de cada vez e verificar o processo correto antes da coleta.

## 8. Comparação com Clojure/JVM

O mesmo `server.clj` pode ser executado na JVM mediante uma camada de compatibilidade para os namespaces específicos do compilador. A implementação proposta neste chat inclui:

- `cljn.io`: conversões entre UTF-8, `byte[]` e vetor de inteiros 0–255; usar `unchecked-byte` na conversão JVM dos valores unsigned;
- `cljn.pedestal.connector`: roteamento por segmentos e método, com dispatch para o handler;
- `cljn.pedestal.service`: adaptador para `com.sun.net.httpserver.HttpServer`, usando um executor com um worker, backlog 16 e `Connection: close`; override de porta via `PORT`.

Os adaptadores existem em `examples/protobuffer/jvm/cljn/` (`io.clj`, `pedestal/connector.clj`, `pedestal/service.clj`). O `server.clj` é o **mesmo arquivo** nos dois runtimes; só a camada `cljn.*` muda. A porta da JVM vem de `PORT` (lida pelo adaptador `service.clj`); o nativo usa a porta 18081 do próprio `server.clj`.

Nunca executar o servidor fora de um scope com limite de memória durante as medições (seção 11.1). Para desenvolvimento e validação funcional, a forma direta continua válida:

```bash
cd "$HOME/github/clojure-compiled"
java -version
clojure -Sdescribe
PORT=18082 clojure \
  -Sdeps '{:paths ["examples/protobuffer/jvm"]}' \
  -M examples/protobuffer/server.clj
```

Para medição, resolver o classpath **antes** e iniciar `java` diretamente, para que o scope contenha só a JVM do servidor (o `clojure` CLI pode iniciar uma JVM extra do tools.deps quando o cache está frio, e ela seria contada no pico do cgroup):

```bash
cd "$HOME/github/clojure-compiled"
CP=$(clojure -Sdeps '{:paths ["examples/protobuffer/jvm"]}' -Spath)
echo "$CP" > target/http-bench/jvm.classpath   # registrar no manifest
```

### 8.1. Perfis de memória da JVM

Todos os perfis rodam sob o mesmo teto de cgroup do nativo (seção 11.1); o perfil é parte do resultado, nunca um detalhe omitido.

| Perfil | Flags | Uso |
|---|---|---|
| J-ergo | nenhuma flag de heap (`-XX:+UseContainerSupport` é padrão: a JVM lê o `memory.max` do scope; heap máximo ≈ 25% do limite) | JVM "como vem", dentro do limite |
| J-512 | `-Xms128m -Xmx512m` | configuração de referência informada pelo usuário |
| J-aligned | `-Xms128m -Xmx512m -XX:+UseSerialGC -XX:MaxMetaspaceSize=128m -XX:ReservedCodeCacheSize=64m -XX:MaxDirectMemorySize=64m -Xss512k` | orçamento explícito e GC single-thread, como o runtime nativo |

Orçamento do perfil J-aligned dentro de 1 GiB: heap 512 MiB + metaspace ≤128 MiB + code cache ≤64 MiB + direct ≤64 MiB + pilhas de threads, estruturas do GC e libs nativas. A sobra é necessária: `-Xmx` limita só o heap, e o processo inteiro precisa caber no `MemoryMax`. Não usar `-XX:+AlwaysPreTouch` (inflaria o RSS medido). Registrar `java -XX:+PrintFlagsFinal -version` filtrado (`MaxHeapSize`, `UseSerialGC`, `UseG1GC`, `MaxRAMPercentage`) com o scope ativo, para provar o que a JVM efetivamente usou. Logs de GC: `-Xlog:gc*:file=<run>/jvm-gc.log:uptime,level,tags` em rodadas separadas de diagnóstico, não na rodada principal.

### 8.2. Clientes Flutter web e desktop

O app `examples/protobuffer/flutter_web/` (alvos web e Linux desktop) é o cliente de referência deste servidor. Ele já escolhe o backend por `--dart-define=API_URL=...` (padrão `http://127.0.0.1:18081`) e decodifica `UiScreen` de `widgets.proto`; o servidor envia `access-control-allow-origin: *` para o alvo web.

```bash
cd "$HOME/github/clojure-compiled/examples/protobuffer/flutter_web"
flutter run -d chrome --dart-define=API_URL=http://127.0.0.1:18081   # nativo
flutter run -d chrome --dart-define=API_URL=http://127.0.0.1:18082   # JVM
flutter run -d linux  --dart-define=API_URL=http://127.0.0.1:18081   # desktop
```

O cliente valida a renderização e a navegação (home → details → home); ele **não** é gerador de carga. O gate de equivalência abaixo, e não a renderização, decide se uma rodada é válida.

O adaptador foi proposto, mas não validado nesta conversa. Ele implementa apenas o subconjunto usado pela PoC, não todo o Pedestal. A linha de log do `server.clj` ainda pode indicar 18081 por estar hardcoded; conferir a porta efetiva 18082. `HttpServer` possui infraestrutura própria de I/O/threads; um único worker não implica que todo o processo seja single-threaded. O teste mede o sistema completo, não somente o compilador. Documentar JVM flags, heap, GC e versão; comparar JVM default e uma configuração ajustada explicitamente, sem tratar limites arbitrários de heap como vantagem do Native.

### 8.3. Gate de equivalência obrigatório

Com ambos os servidores em execução, comparar cada endpoint antes de medir:

```bash
cd "$HOME/github/clojure-compiled"
for route in screen screen/details; do
  name=${route//\//-}
  for port in 18081 18082; do
    curl --fail -sS -D "target/http-bench/$port-$name.headers" \
      "http://127.0.0.1:$port/v2/$route" \
      -o "target/http-bench/$port-$name.bin" || exit 1
  done
  cmp "target/http-bench/18081-$name.bin" \
      "target/http-bench/18082-$name.bin" || exit 1
  sha256sum target/http-bench/{18081,18082}-"$name".bin
done
protoc --proto_path=examples/protobuffer \
  --decode=native_ui.v2.UiScreen widgets.proto \
  < target/http-bench/18081-screen.bin
```

Verificar HTTP status, Content-Type, tamanho, SHA-256, campos semânticos e CORS quando aplicável. Validar também 404/405, desconexão, shutdown e comportamento em GC stress como testes separados. Para comparação de bytes, usar mensagens e campos em ordem determinística; se uma futura implementação Protobuf emitir ordem diferente, validar a igualdade semântica e registrar a diferença binária. Não misturar respostas inválidas com throughput útil.

## 9. Workloads propostos

| ID | Workload | Finalidade |
|---|---|---|
| H01 | GET `/health`, corpo curto | Overhead de transporte/dispatch |
| H02 | GET Protobuf pré-serializado | Transporte binário e cache |
| H03 | GET Protobuf serializado a cada request | Encoder, alocação e GC |
| H04 | GET árvore UI pequena, média e grande (fixtures fixas) | Escalabilidade por bytes e nós |
| H05 | GET roteamento com 1, 10, 100, 1000 rotas | Custo de busca e captura de parâmetros |
| H06 | POST com corpo binário e validação/eco | Parser, entrada, cópias e saída; implementar e validar antes |
| H07 | Carga sustentada (15–60 min) | Estabilidade, RSS, pausas e falhas |
| H08 | Carga com taxa de chegada controlada | P99/P99.9 versus offered load |
| E01 | Encoder Protobuf sem HTTP | Isolar compilador/runtime/serialização |
| S01 | Startup até primeira resposta HTTP válida | Tempo de inicialização e cold start |

Cada caso deve ter contrato, fixture, tamanho em bytes, número de nós/rotas, modo de cache e hash fixados. H03 deve usar a mesma árvore e bytes de H02, mudando apenas a estratégia de serialização. Workloads novos são propostas, não funcionalidades já testadas.

## 10. Protocolo de medição

1. Registrar commit, dirty state, CPU, RAM, kernel, toolchain, arquitetura, CPU governor, afinidade, versão Java e opções de build.
2. Executar validação funcional antes da carga, incluindo comparação com oracle JVM quando possível.
3. Rodar aquecimento fixo (ex.: 30 s), verificando estabilização do JIT e métricas; separar cold start do steady state.
4. Executar 60 s por variante, pelo menos 5 rodadas válidas (preferencialmente 10), alternando a ordem em pares A/B e B/A. Não rodar carga simultaneamente nos dois servidores.
5. Separar concorrências de 1, 2, 4, 8, 16, 32, 64 e 128. Fixar parâmetros do gerador entre comparações. Registrar timeouts, erros, status e integridade das respostas.
6. Fixar CPU disponível, backlog, política de conexão e configuração de rede quando possível. Em loopback, separar núcleos do gerador de carga e do servidor; em benchmark distribuído, registrar as máquinas e rede. Comparar cenários de um worker e múltiplos workers separadamente.
7. Executar cada servidor em seu próprio scope com o mesmo `MemoryMax` e `MemorySwapMax=0` (11.1); registrar tempo de CPU do scope, pico e série temporal de memória do cgroup, `VmHWM`, contadores de hardware e GC. Executar profiling amostral em rodadas separadas para evitar contaminar o benchmark principal.
8. Publicar medianas por rodada, dispersão, amostras brutas e intervalos de confiança (por exemplo, bootstrap de diferenças ou razões pareadas). Não fundir percentis de rodadas como se fossem amostras individuais; para percentis globais, preservar histogramas apropriados.

O `wrk` opera em carga fechada (closed-loop); a latência observada não representa toda a distribuição sob taxa de chegada fixa, particularmente em saturação. Adicionar ferramenta de taxa controlada (ex.: wrk2 ou equivalente) para avaliar coordinated omission, registrar offered load e avaliar SLO. Separar a política `Connection: close` da futura versão keep-alive.

### 10.1. Benchmark básico

```bash
ROOT="$HOME/github/clojure-compiled"
OUT="$ROOT/target/http-bench/results"
mkdir -p "$OUT"
URL=http://127.0.0.1:18081/v2/screen

wrk -t2 -c8 -d30s "$URL"
wrk -t4 -c32 -d60s --latency "$URL" | tee "$OUT/native-full-http.txt"

for c in 1 2 4 8 16 32 64 128; do
  wrk -t1 -c"$c" -d30s --latency "$URL" \
    | tee "$OUT/native-full-c$c.txt"
  sleep 3
done
```

Caminhos absolutos evitam o erro de `tee` observado quando o usuário executou a partir de `flutter_web`/`dart_client`. Use `set -o pipefail` em scripts para propagar erros do `wrk`.

### 10.2. Rodadas pareadas Native × JVM

Exemplo de coleta HTTP após validar e aquecer os dois servidores. Na suíte (#336), cada servidor é iniciado e encerrado por rodada dentro do seu scope de memória (11.1), com afinidade separada e warm-up e estado de heap documentados; o laço abaixo mostra só a alternância da carga.

```bash
set -o pipefail
OUT="$HOME/github/clojure-compiled/target/http-bench/results"
mkdir -p "$OUT"
for round in 1 2 3 4 5; do
  if (( round % 2 == 1 )); then ports=(18081 18082); else ports=(18082 18081); fi
  for port in "${ports[@]}"; do
    url="http://127.0.0.1:$port/v2/screen"
    wrk -t4 -c32 -d30s "$url" > "$OUT/$port-$round-warmup.txt" || exit 1
    wrk -t4 -c32 -d60s --latency "$url" \
      | tee "$OUT/$port-$round-http.txt" || exit 1
    sleep 5
  done
done
```

Para medir eficiência e não apenas throughput, executar o protocolo integrado de recursos para cada caso/rodada (seção seguinte). Manter o gerador e as condições de rede idênticos.

## 11. Instrumentação: CPU, memória, TCP e assembly

### 11.1. Controle e medição de memória

**Princípio:** o teto de memória é imposto de fora do processo, de forma idêntica para os dois runtimes, e a memória é medida no mesmo cgroup que impõe o teto. O runtime nativo não tem limite de heap próprio (o `xalloc` usa `malloc`, a coleta dispara a cada `gc_threshold = 100000` alocações e o shadow stack de GC é um array estático de 32 MiB que só ocupa RSS quando tocado); a JVM tem `-Xmx`, mas ele não cobre metaspace, code cache, threads e memória nativa. Só o cgroup limita os dois do mesmo jeito.

Ambiente verificado em 05/12/2026: cgroup v2; o `user@.service` delega `cpu memory pids` (não `cpuset`, então afinidade de CPU fica com `taskset`, não `AllowedCPUs`); há swap ativo, por isso `MemorySwapMax=0` é obrigatório (sem ele, um processo no limite troca para o swap e distorce latência e RSS).

#### Regras

1. Um scope systemd por servidor **e por rodada**, com nome único e `--collect` (o scope é removido ao terminar, mesmo com falha). O scope contém só o processo servidor: nada de `clojure` CLI resolvendo dependências, `wrk` ou scripts dentro dele.
2. Mesmo `MemoryMax` (padrão 1 GiB) e `MemorySwapMax=0` para Native e JVM; `MemoryAccounting=yes`. Não usar `MemoryHigh` na rodada principal (throttling mudaria a latência sem aparecer como falha); ele pertence ao experimento de memória mínima (#337).
3. Afinidade: servidor e gerador de carga em núcleos disjuntos, com `taskset -c` dentro do scope para o servidor e fora para o `wrk`.
4. Reiniciar o processo a cada rodada; `memory.peak` e `VmHWM` são da vida do processo.
5. **Validade:** uma rodada só entra no resultado se `memory.events` tiver `oom_kill = 0` e `max = 0`, `memory.swap.current = 0` durante toda a janela e o gate de equivalência tiver passado. Rodadas inválidas são registradas com o motivo, nunca descartadas em silêncio.
6. Nunca `CLJN_GC_OFF` ou `CLJN_GC_STRESS` em rodada de medição (11.4).

#### Iniciar os servidores

Native — máximo de 1 GiB:

```bash
cd "$HOME/github/clojure-compiled"
RUN=$(date +%Y%m%dT%H%M%S)
systemd-run --user --scope --collect --quiet \
  --unit="bench-native-$RUN" \
  -p MemoryAccounting=yes \
  -p MemoryMax=1G \
  -p MemorySwapMax=0 \
  taskset -c 2-3 ./target/http-bench/http-native-full &
```

JVM — máximo de 1 GiB (perfil J-512; trocar as flags pelo perfil da rodada, seção 8.1):

```bash
cd "$HOME/github/clojure-compiled"
CP=$(cat target/http-bench/jvm.classpath)
systemd-run --user --scope --collect --quiet \
  --unit="bench-jvm-$RUN" \
  -p MemoryAccounting=yes \
  -p MemoryMax=1G \
  -p MemorySwapMax=0 \
  env PORT=18082 taskset -c 2-3 java \
    -Xms128m -Xmx512m \
    -cp "$CP" clojure.main examples/protobuffer/server.clj &
```

Para uso interativo, a forma original (`./target/native-ui-server-optimized` e `clojure -J-Xms128m -J-Xmx512m -Sdeps ... -M ...` em `systemd-run --user --scope --unit=bench-native|bench-jvm`) continua válida. Mas com `clojure` CLI o scope inclui o script de lançamento e, com cache frio, a JVM do tools.deps; nomes fixos de unit também falham se o scope anterior ainda existir.

#### Coletar

```bash
UNIT="bench-native-$RUN.scope"        # ou bench-jvm-$RUN.scope
OUT="$HOME/github/clojure-compiled/target/http-bench/results/$RUN"
mkdir -p "$OUT"
CG="/sys/fs/cgroup$(systemctl --user show -P ControlGroup "$UNIT")"
PID=$(head -1 "$CG/cgroup.procs")
test "$(wc -l < "$CG/cgroup.procs")" -eq 1 || echo 'scope com mais de um processo' >&2

cat "$CG/memory.max" "$CG/memory.swap.max" > "$OUT/limits.txt"
snapshot() {   # $1 = rótulo: idle, after-warmup, end
  { echo "== $1"; date +%s.%N
    echo "current $(cat "$CG/memory.current")"
    echo "peak $(cat "$CG/memory.peak")"
    echo "swap $(cat "$CG/memory.swap.current")"
    grep -E '^(anon|file|kernel|sock|shmem) ' "$CG/memory.stat"
    cat "$CG/memory.events"
    grep -E 'VmRSS|VmHWM|Threads' "/proc/$PID/status"
    grep -E '^(Rss|Pss|Pss_Anon|Pss_File)' "/proc/$PID/smaps_rollup"
  } >> "$OUT/memory-$1.txt"
}
snapshot idle
# série temporal de 1 s durante a janela de carga (encerrar com kill ao fim)
( while sleep 1; do
    echo "$(date +%s.%N) $(cat "$CG/memory.current") $(cat "$CG/memory.swap.current")"
  done ) > "$OUT/memory-series.txt" & SAMPLER=$!
# ... aquecimento: snapshot after-warmup; janela medida com wrk ...
kill "$SAMPLER"; snapshot end
grep -E '^(max|oom_kill) ' "$CG/memory.events"   # ambos devem ser 0
systemctl --user stop "$UNIT"
```

#### O que reportar

| Métrica | Fonte | Observação |
|---|---|---|
| Limite efetivo | `memory.max`, `memory.swap.max` | prova de que as duas rodadas tiveram o mesmo teto |
| Pico total do cgroup | `memory.peak` | inclui page cache atribuído ao scope (por exemplo, jars lidos pela JVM) |
| Pico anônimo | máximo de `anon` (série/snapshots de `memory.stat`) | memória de heap/runtime; principal comparação de eficiência |
| RSS idle, pós-aquecimento e fim | `VmRSS`, `memory.current` | separar custo de startup do custo sob carga |
| Pico do processo | `VmHWM` | conferir contra `memory.peak` |
| PSS | `smaps_rollup` | distingue páginas compartilhadas |
| Eventos | `memory.events` (`high`, `max`, `oom`, `oom_kill`) | qualquer `max`/`oom_kill` invalida a rodada |
| Swap | `memory.swap.current` | deve ser 0 |
| Inclinação em soak | regressão linear de `memory.current` | crescimento anormal de RSS (H07) |

O `RSS` do `ps` é em KiB, e `VSZ` não equivale à memória física consumida. Não usar `%CPU` instantâneo do `ps` como substituto de tempo de CPU no intervalo. Reportar a métrica de memória sempre com o perfil JVM (8.1) e o limite do cgroup.

#### Memória mínima para o SLO (#337)

Além do teto comum, medir a eficiência de memória como o **menor `MemoryMax`** em que cada runtime/perfil sustenta a carga-alvo dentro do SLO, sem `oom_kill`, sem eventos `max` e sem erros: bisseção em 64M, 96M, 128M, 192M, 256M, 384M, 512M, 768M e 1G, com rodadas curtas e confirmação no limite encontrado. Para a JVM, a bisseção é feita por perfil (J-ergo escala o heap com o limite; J-512 deixa de caber abaixo de ~640 MiB). Esse número compara densidade de forma mais justa do que o RSS sob um teto folgado.

Instrumentação de GC do runtime nativo (contagem, pausas, bytes vivos) é a fatia #338; até lá, a memória nativa é observada só de fora (cgroup e `/proc`).

#### CPU no mesmo scope

O controlador `cpu` é delegado, então o tempo de CPU do servidor na janela medida sai do próprio scope, sem depender do PID: `usage_usec`, `user_usec` e `system_usec` de `$CG/cpu.stat`, lidos imediatamente antes e depois da janela do `wrk` (delta ÷ goodput = CPU por request). `pidstat -u -r -w -p "$PID" 1` continua útil como série temporal de diagnóstico.

Para tempo de CPU e contadores por requisição, sincronizar a coleta com a janela de carga (script futuro com barreira de início/fim; também é possível medir deltas de `/proc/$PID/stat` em torno do `wrk`). Exemplo diagnóstico:

```bash
sudo perf stat -p "$PID" \
  -e task-clock,cycles,instructions,cache-references,cache-misses,branches,branch-misses,context-switches,page-faults \
  -o "$OUT/perf-${UNIT%.scope}.txt" -- sleep 60
```

Executar o `wrk` simultaneamente. Essa coleta manual é aproximadamente alinhada, não adequada para precisão de instruções/request sem sincronização adicional. Contadores podem estar indisponíveis, multiplexados ou sujeitos às permissões do kernel; registrar esses estados em vez de substituir por zero.

### 11.2. Profiling de funções e alocações

```bash
sudo perf record -F 999 -g -p "$PID" \
  -o "$OUT/perf-${UNIT%.scope}.data" -- sleep 30
sudo perf report --stdio -i "$OUT/perf-${UNIT%.scope}.data" \
  > "$OUT/perf-${UNIT%.scope}-report.txt"
```

Analisar GC mark/sweep, `obj_alloc`, operações persistentes, encoder Protobuf, parser/serializer HTTP, syscalls e cópias. Símbolos e unwind do binário podem limitar a qualidade dos stacks; para JVM, considerar suporte a símbolos JIT e ferramentas de profiling apropriadas, documentando o overhead.

Instrumentação futura no runtime: número de alocações, bytes alocados, objetos vivos, número de coletas, duração de cada GC (monotonic clock), total e máximo de pausa, tempo de mark/sweep, bytes copiados por resposta, tempo de dispatch, accept/read/write e encoder. Correlacionar timestamps de pausas com amostras de latência. Não registrar logs por request no hot path do benchmark padrão.

### 11.3. TCP

```bash
ss -lntp 'sport = :18081'
nstat -az | grep -E 'ListenOverflows|ListenDrops|RetransSegs'
```

Capturar os contadores antes e depois de cada rodada e calcular deltas; são contadores do sistema. Comparar backlog 16 e backlog ampliado em binários diferentes, com demais parâmetros congelados. Verificar `somaxconn` e pressão da fila. A política de fechamento de conexão deve ser a mesma em comparações diretas.

### 11.4. Diagnóstico do GC

`CLJN_GC_OFF=1` existe no runtime consultado; não é uma otimização admissível para produção. Se necessário, executar exclusivamente em experimento curto e isolado, dentro de um scope com `MemoryMax` baixo e `MemorySwapMax=0` (11.1) e monitoramento: sem coleta, o processo cresce até o `oom_kill` do scope, que é o resultado esperado desse diagnóstico. Comparar com GC habilitado, mantendo a mesma carga e duração. Não utilizar métricas com GC desativado como benchmark principal. `CLJN_GC_STRESS=1` deve ser reservado a validação de correção; não comparar desempenho de stress com execução padrão.

### 11.5. Assembly e tamanho

```bash
BIN="$HOME/github/clojure-compiled/target/http-bench/http-native-full"
file "$BIN"
ldd "$BIN"
size "$BIN"
stat -c '%s bytes' "$BIN"
objdump -d -Mintel "$BIN" > "$OUT/native-full.asm"
nm -n "$BIN" > "$OUT/native-full-symbols.txt"
readelf -S "$BIN" > "$OUT/native-full-sections.txt"
```

`-Mintel` é adequado ao ambiente x86; adaptar a arquitetura quando necessário. Associar hot functions, instruções por request, alocações e estatísticas da IR para fundamentar melhorias de codegen. O projeto independente de exploração de memória/CPU poderá consumir esses artefatos.

## 12. Tempo de execução e cold start

Não confundir tempo de compilação, tempo de inicialização do servidor, wall time de uma requisição, latência sob carga e tempo de CPU.

| Métrica | Definição |
|---|---|
| Build time | Wall e CPU do comando de compilação/linking; distinguir build frio e incremental |
| Startup | Tempo monotônico entre spawn e primeira resposta de health check válida |
| First business response | Tempo até primeira resposta Protobuf válida; inclui custos de inicialização pertinentes |
| Request latency | Tempo observado pelo cliente por operação, com percentis |
| CPU time | Tempo efetivo de execução do processo servidor (user + system) na janela medida |
| Wall time | Tempo decorrido da execução do workload |
| RSS peak | Maior memória residente do processo durante a execução |

Para cold start, implementar harness que cria um novo processo, usa relógio monotônico, aguarda `/health` e `/v2/screen` com deadline e valida o payload, encerra o processo e repete (ex.: 20–30 vezes). Registrar o intervalo de polling para estimar resolução, separar processos com dependências JVM previamente baixadas daqueles com cache frio, e não incluir downloads no startup de aplicação. Para JVM, medir tanto lançamento com CLI (experiência de desenvolvimento) quanto distribuição empacotada/`java` (cenário de produção), sem misturar os dois. Atribuir corretamente os recursos a todos os processos filhos relevantes. Para RSS máximo de uma execução completa, usar `/usr/bin/time -v` no servidor e encerramento gracioso após a carga.

## 13. Métricas normalizadas

Considerar apenas respostas válidas na contagem `N` e usar janelas alinhadas de `T` segundos.

| Indicador | Fórmula |
|---|---|
| Goodput (req/s) | `N / T` |
| CPU por request (µs) | `CPU_seconds × 1e6 / N` |
| Instruções por request | `instructions / N` |
| Ciclos por request | `cycles / N` |
| IPC | `instructions / cycles` |
| Requests/s por núcleo efetivo | `N / CPU_seconds` |
| Requests/s por MiB | `goodput / MiB` com o pico anônimo do cgroup (11.1); informar também com o pico total |
| Redução de CPU Native vs JVM (%) | `100 × (1 - CPU_native_per_req / CPU_jvm_per_req)` |
| Redução de memória (%) | `100 × (1 - pico_anon_native / pico_anon_jvm)`, mesmo `MemoryMax` e perfil JVM declarado |
| Razão de memória mínima | `MemoryMax_min_jvm / MemoryMax_min_native` no mesmo SLO (#337) |
| Speedup de tempo | `wall_time_jvm / wall_time_native` para o mesmo trabalho |

A eficiência de memória não basta para estimar redução financeira. Só comparar custo por milhão de requisições sob mesmo SLO, com configurações de capacidade e utilização documentadas. Modelo hipotético para compute: `1e6 × custo_por_hora_da_capacidade / (3600 × goodput)`, incluindo réplicas, recursos ociosos, proxies e demais componentes quando aplicável. A economia real depende de resource requests, limites, densidade de pods, possibilidade de remover capacidade e custos de operação/manutenção.

## 14. Resultado e gates de promoção

### 14.1. Matriz mínima a preencher

| Métrica | Native-base | Native-speed | Native-ir | Native-full | JVM shim |
|---|---:|---:|---:|---:|---:|
| Goodput req/s | — | — | — | — | — |
| P50 / P90 (ms) | — | — | — | — | — |
| P99 / P99.9 (ms) | — | — | — | — | — |
| Timeouts / HTTP não-200 | — | — | — | — | — |
| CPU µs/request | — | — | — | — | — |
| Instructions/request | — | — | — | — | — |
| Limite do cgroup (`MemoryMax` / swap) | 1 GiB / 0 | 1 GiB / 0 | 1 GiB / 0 | 1 GiB / 0 | 1 GiB / 0 |
| Perfil JVM (8.1) | n/a | n/a | n/a | n/a | — |
| RSS idle / pós-aquecimento (MiB) | — | — | — | — | — |
| Pico anônimo / pico total do cgroup (MiB) | — | — | — | — | — |
| `VmHWM` (MiB) | — | — | — | — | — |
| Eventos `max` / `oom_kill` | — | — | — | — | — |
| Memória mínima para o SLO (MiB, #337) | — | — | — | — | — |
| Startup (ms) | — | — | — | — | — |
| Build time (s) | — | — | — | — | — |
| GC count / pause max (ms) | — | — | — | — | — |

Todos os valores desta matriz estão pendentes. Não preencher com a V1 histórica.

### 14.2. Gate experimental sugerido

- Equivalência semântica e nenhum erro inesperado de payload/status nas validações.
- Zero timeouts e falhas inesperadas na carga-alvo definida; publicar todas as falhas, não descartar silenciosamente rodadas.
- P99 dentro do SLO fixado antes do experimento; comparar goodput no mesmo SLO.
- Nenhuma regressão material por workload em CPU/latência/RSS fora do orçamento previamente aprovado.
- Melhoria mensurável de custo computacional por unidade de trabalho, com incerteza reportada e reprodução em rodadas independentes.
- Ausência de crescimento anormal de RSS em soak test; shutdown e recuperação corretos.
- Toda rodada aceita rodou sob o mesmo `MemoryMax`, com `MemorySwapMax=0`, `oom_kill = 0`, eventos `max = 0` e swap 0 (11.1); rodadas inválidas aparecem no relatório com o motivo.

Metas indicativas mencionadas no chat para a PoC (não requisitos comprovados): >10.000 req/s, P50 ≤1 ms, P99 ≤10 ms, zero timeouts. Essas metas dependem de hardware, payload, concorrência e política TCP; não usar como promessa nem como critério universal. O histórico de gates do projeto deve orientar a definição final de limites estatísticos e regressões por caso.

### 14.3. Primeira execução — 05/12/2026

**Ambiente:** AMD Ryzen 5 8600G (6 núcleos/12 threads), governor `performance`, kernel 6.14.0-37, cgroup v2; servidor fixado nos núcleos 2–3 (irmãos SMT 8–9 ociosos), `wrk` em 4,5,10,11; OpenJDK 21.0.9 com Clojure 1.12.8 (CLI; o repositório fixa 1.12.5 para o oracle); `wrk2` ausente (só carga fechada). Cada servidor em seu próprio scope `systemd-run --user` com `MemoryMax=1G` e `MemorySwapMax=0`, reiniciado por rodada; 10 s de aquecimento, 30 s medidos, 32 conexões, 5 rodadas pareadas em ordem alternada; `GET /v2/screen` (478 bytes, `Connection: close`). Binários nativos `base` (`none`/`none`) e `full` (`speed`/`safe`); JVM `ergo` (sem flags de heap) e `512` (`-Xms128m -Xmx512m`), ambas com `java -cp ... clojure.main`.

**Gate de equivalência:** `/health`, `/v2/screen` e `/v2/screen/details` idênticos byte a byte (SHA-256 e `cmp`), mesmos status e headers (só a capitalização difere, irrelevante em HTTP); `protoc --decode` ok; 405 igual. Diferença: o 404 nativo tem corpo vazio e o adaptador JVM devolve `Not Found` (ajustar em #334). O payload continuou igual à referência depois de toda rodada.

**Execução 1 — compilador do `master` `5547b06`: inválida para o nativo.** O servidor nativo reteve ~1,6 KiB por requisição e foi morto pelo `oom_kill` do scope em 9 das 10 rodadas nativas (~25–55 MiB/s de crescimento). Causa: `gc_sweep` não liberava o texto das keywords, e cada avaliação de keyword literal aloca uma nova (#223). Corrigido na branch `fix/223-keyword-text-release` (PR #340); a execução 1 está em `target/http-bench/results/master-leak-5547b06`.

**Execução 2 — compilador com a correção de #223** (`target/http-bench/results/main`; nenhuma rodada inválida, `oom_kill = 0`, swap 0, um processo por scope):

| Métrica (mediana [mín–máx], c=32, 5 rodadas) | Native-base | Native-full | JVM ergo | JVM 512 |
|---|---:|---:|---:|---:|
| Goodput (req/s) | 39.925 [39.815–40.935] | 39.527 [27.135–40.058] | 33.502 [32.044–33.984] | 31.521 [30.076–33.057] |
| P50 / P90 (ms) | 0,34 / 0,44 | 0,34 / 0,45 | 0,29 / 0,67 | 0,31 / 0,70 |
| P99 (ms) | 93,06 [79,20–111,76] | 80,49 [4,46–244,58] | 1,53 [1,34–11,29] | 2,91 [2,07–3,46] |
| Latência máxima (ms) | 419 | 417 | 410 | 416 |
| Timeouts (wrk) | 0 | 0 [0–17] | 0 | 0 |
| CPU µs/request (`cpu.stat` do scope) | 24,7 | 24,8 | 41,2 | 42,3 |
| CPU usada (núcleos) | 0,98 | 0,98 | 1,37 | 1,32 |
| RSS idle (MiB) | 4,6 | 4,6 | 106,8 | 116,9 |
| Pico anônimo do cgroup (MiB) | 10,6 | 10,6 | 479,2 | 184,1 |
| Pico total do cgroup (MiB) | 12,8 | 12,7 | 484,3 | 188,1 |
| `VmHWM` (MiB) | 12,4 | 12,4 | 503,9 | 209,4 |
| Threads | 1 | 1 | 22 | 22 |
| Startup até `/health` / 1º Protobuf (ms) | 34 / 39 | 34 / 39 | 686 / 693 | 680 / 688 |

Razões pareadas por rodada, Native-full × JVM 512 (mediana [mín–máx], n=5): goodput 1,26× [0,82–1,31]; CPU por request 1,71× menor [1,69–1,72]; pico anônimo 17,4× menor [15,4–18,1]; pico do cgroup 14,8× menor; P99 **34× pior** no nativo (razão JVM/Native 0,03 [0,01–0,59]). Contra JVM ergo: pico anônimo 45× menor, CPU 1,67× menor. Native-base e Native-full não diferem de forma mensurável neste workload (a rodada 1 do full, com 27 mil req/s e 17 timeouts, é o único outlier).

Varredura de concorrência (1 rodada, 20 s, Native-full × JVM 512): c=1 — 16.991 × 13.942 req/s, P99 1,98 × 0,52 ms; c=8 — 39.982 × 24.349 req/s, P99 2,31 × 1,10 ms; c=128 — **12.062 × 34.906 req/s, P99 523 × 87 ms, 32 timeouts no nativo**. Memória do nativo constante (10,6 MiB) em todas as concorrências.

**Leitura:** com o vazamento corrigido, o mesmo `server.clj` compilado nativamente usa ~1,7× menos CPU por requisição, ~17× menos memória anônima que a JVM limitada a 512 MiB de heap (45× menos que a JVM ergonômica sob 1 GiB), inicia ~20× mais rápido e entrega ~26% mais requisições por segundo a 32 conexões. A cauda de latência é o ponto fraco: a partir de 32 conexões o P99 do nativo sobe para dezenas a centenas de ms, e a 128 conexões o throughput desaba. Os dois servidores têm overflows da fila de `listen` (backlog 16) em proporção parecida (~0,05% das conexões), o que explica a latência máxima de ~417 ms nos dois, mas não o P99 do nativo; a hipótese principal é o servidor nativo de uma só thread, com `accept`/`recv` bloqueantes por conexão. Um diagnóstico curto com `CLJN_GC_OFF=1` foi inconclusivo (sem coleta o processo estoura 1 GiB em ~5 s). Investigação registrada em #341.

**Limites desta execução:** uma máquina, loopback, carga fechada (sem `wrk2`, sem coordinated omission), um único workload (H02, payload pré-serializado), sem `perf` de contadores, JVM com Clojure 1.12.8 executando o fonte via `clojure.main` (inclui compilação no startup) e sem perfil `J-aligned`. Não extrapolar para custo de produção.

## 15. Artefatos e automação da suíte

Para cada run, registrar `run_id`, timestamp, git SHA, dirty state, runtime, build flags, unidade systemd, `MemoryMax`/`MemorySwapMax`, perfil JVM e flags efetivas (`PrintFlagsFinal`), classpath, ambiente, workload ID, payload SHA-256, concorrência, offered load (quando aplicável), duração efetiva, warm-up, status counts, falhas, goodput, percentis, CPU, RSS, GC e contadores disponíveis. Salvar saída bruta de ferramentas, manifest JSON e CSV de métricas normalizadas. Usar `null` para dados ausentes. Não confundir medidas reais com estimativas.

Exemplo de saída local:

```text
target/http-bench/results/<run-id>/
├── manifest.json
├── correctness.json
├── http.txt
├── resources.txt
├── limits.txt              # memory.max e memory.swap.max do scope
├── memory-idle.txt         # snapshots de cgroup e /proc (idle, after-warmup, end)
├── memory-series.txt       # memory.current/swap a cada 1 s
├── cpu-stat-before.txt     # cpu.stat do scope em torno da janela
├── cpu-stat-after.txt
├── perf.txt
├── tcp-before.txt
├── tcp-after.txt
├── ir-stats.json
└── metrics.json
```

Integração proposta ao Makefile (nomes a harmonizar com targets existentes): `benchmarks-http`, `benchmarks-http-compare`, `benchmarks-http-report`, `benchmarks-http-check` e opcionalmente `benchmarks-http-profile`. Smoke tests curtos em CI; benchmarks de promoção em hardware dedicado/estável. Publicar tabela, curvas throughput × concorrência, latência P99 × carga, CPU/request, RSS e startup. Preservar amostras e hashes para auditoria.

## 16. Plano de implementação por etapas

1. Inventariar suíte HTTP existente, APIs e opções de build no HEAD; versionar a PoC (servidor, adaptadores JVM, clientes Dart e Flutter web/desktop), congelar a fixture V2 e criar o oracle de igualdade Native × JVM (#334). Corrigir o `-o` relativo (#339).
2. Validar ambos os runtimes com `protoc` e checksums. Construir variante sem cache e com cache mantendo o mesmo payload.
3. Automatizar build/run/stop dentro de scopes com limite de memória, perfis JVM, coleta de cgroup e `/proc` e regras de validade (#335); depois medição de startup, coleta HTTP e recursos em janelas sincronizadas, com os quatro perfis de compilação Native (#336).
4. Reproduzir a baseline em concorrências baixas e altas; investigar a cauda de latência com deltas TCP, profiling e telemetria de GC (#338). Medir a memória mínima para o SLO e o soak (#337).
5. Testar uma intervenção por vez: pré-serialização, backlog, otimização de encoder, IR, codegen, alocações. Implementar keep-alive e concorrência como trilhas independentes com gates de correção.
6. Comparar com JVM aquecida e cold start, depois ampliar para Pedestal/Jetty e GraalVM. Adicionar ARM64/Graviton quando suportado e validado.
7. Consolidar regressões, resultados por workload e custo unitário, integrando a documentação e os gates existentes.

## 17. Relevância para o Nubank

A PoC fornece um caso de aplicação próximo de Server-Driven UI e serviços Clojure de plataforma, útil para demonstrar interoperabilidade e eficiência em cargas reais. Uma comparação robusta deve evidenciar quanto CPU, memória, startup e capacidade de infraestrutura podem ser economizados sob o mesmo contrato e SLO. A estratégia mais prudente é adoção seletiva (jobs, serviços stateless e transformações) com referência JVM, validação diferencial, observabilidade e rollback, não substituição indiscriminada de microsserviços críticos. Não existem dados internos de custos ou infraestrutura do Nubank disponíveis nesta conversa.

## 18. Referências e limitações

- [README do compilador](https://github.com/EwertonDCSilv/clojure-compiler/blob/master/README.md)
- [Benchmarks existentes](https://github.com/EwertonDCSilv/clojure-compiler/tree/master/benchmarks)
- [Roadmap Pedestal](https://github.com/EwertonDCSilv/clojure-compiler/blob/master/specs/ROADMAP_PEDESTAL.md)
- [Runtime HTTP server](https://github.com/EwertonDCSilv/clojure-compiler/blob/master/src/compiler/clojure-codegen/runtime/160_server.c)
- [Runtime HTTP parser/serializer](https://github.com/EwertonDCSilv/clojure-compiler/blob/master/src/compiler/clojure-codegen/runtime/150_http.c)
- [Runtime GC](https://github.com/EwertonDCSilv/clojure-compiler/blob/master/src/compiler/clojure-codegen/runtime/10_gc.c)
- [CLI / linking](https://github.com/EwertonDCSilv/clojure-compiler/blob/master/src/compiler/clojure-native-cli/src/main.rs)

Atualização de 05/12/2026: o controle de memória (8.1, 11.1) foi reescrito e o caminho de coleta foi verificado nesta máquina (scope de teste com `MemoryMax=64M` e `MemorySwapMax=0`: `memory.max`, `memory.swap.max`, `memory.peak`, `memory.stat` e `memory.events` legíveis em `app.slice/<unit>.scope`). Nenhum benchmark foi executado nessa atualização; o épico #333 acompanha a implementação.

Este documento consolida o chat, incluindo as leituras do repositório realizadas durante a conversa, o resultado HTTP V1 fornecido pelo usuário e propostas metodológicas para uma nova suíte. Não houve nova execução de benchmarks, inspeção do checkout local ou confirmação de mudanças no HEAD durante sua elaboração. Os comandos, adapters, metas e arquitetura da nova suíte são propostas a validar. Os links para `master` são mutáveis; capturar permalinks por SHA nos relatórios finais.
