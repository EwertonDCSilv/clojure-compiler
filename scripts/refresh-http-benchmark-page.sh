#!/usr/bin/env bash
# Measure the Protobuf HTTP server Native × JVM and refresh its published results,
# SVG charts and project-page data (#353, epic #333).
#
# Sequence: test the chart renderer, build the compiler and the native server
# (`--opt-level speed --ir-opt safe`), prove both runtimes answer identically
# (equivalence gate), run paired rounds at 32 connections in alternating order
# plus a concurrency sweep, collect rounds.csv (failing on any invalid round),
# then publish it with environment metadata and regenerate the charts.
#
# Environment (defaults in brackets):
#   HTTP_BENCH_ROUNDS [5]  HTTP_BENCH_SECONDS [30]  HTTP_BENCH_SWEEP ["1 8 128"]
#   HTTP_BENCH_SWEEP_SECONDS [20]  HTTP_BENCH_WORK_DIR [target/http-benchmark-page.*]
#   SERVER_CPUS, WRK_CPUS, MEMORY_MAX, WARMUP_SECONDS: passed to round.sh
#   HTTP_BENCH_SKIP_JVM [unset]: when set, run only the native rounds; the
#     equivalence gate still compares both runtimes, and the caller supplies the
#     jvm-512 rows (scripts/pre-release-check.py reuses production's)
#   MAKE_BIN, CLI_BINARY, JVM_CLASSPATH, HTTP_BENCH_ROUND, HTTP_BENCH_COLLECTOR,
#   HTTP_BENCH_GATE, HTTP_BENCH_RESULTS_DIR: overrides used by the script's test.
# Requires systemd user scopes (cgroup v2), taskset, wrk, nstat, curl, java, the
# Clojure CLI and protoc. Runs on demand, not in CI.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${repo_root}"
make_bin="${MAKE_BIN:-make}"
cli_binary="${CLI_BINARY:-${repo_root}/target/release/clojure-native}"
round_script="${HTTP_BENCH_ROUND:-${repo_root}/benchmarks/http/protobuf-ui/round.sh}"
collector="${HTTP_BENCH_COLLECTOR:-${repo_root}/benchmarks/http/protobuf-ui/collect-rounds.py}"
gate="${HTTP_BENCH_GATE:-${repo_root}/examples/protobuffer/equivalence-gate.sh}"
results_dir="${HTTP_BENCH_RESULTS_DIR:-benchmarks/http/protobuf-ui/results}"
rounds="${HTTP_BENCH_ROUNDS:-5}"
seconds="${HTTP_BENCH_SECONDS:-30}"
sweep="${HTTP_BENCH_SWEEP:-1 8 128}"
sweep_seconds="${HTTP_BENCH_SWEEP_SECONDS:-20}"
runtimes=(native jvm-512)
jvm_rounds=measured
if [[ -n "${HTTP_BENCH_SKIP_JVM:-}" ]]; then
  runtimes=(native)
  jvm_rounds=reference
fi

mkdir -p target
work_dir="${HTTP_BENCH_WORK_DIR:-$(mktemp -d "${repo_root}/target/http-benchmark-page.XXXXXX")}"
mkdir -p "${work_dir}/rounds"

printf '%s\n' '==> chart renderer tests and release compiler'
"${make_bin}" test-http-charts
"${make_bin}" release

printf '%s\n' '==> native server (speed/safe)'
# The CLI writes temporaries next to the output name: build inside the directory (#339).
(cd "${work_dir}" && "${cli_binary}" build "${repo_root}/examples/protobuffer/server.clj" \
  --opt-level speed --ir-opt safe -o server-native >/dev/null)
export NATIVE_BIN="${work_dir}/server-native"
if [[ -z "${JVM_CLASSPATH:-}" ]]; then
  JVM_CLASSPATH="$(clojure -Sdeps '{:paths ["examples/protobuffer/jvm"]}' -Spath)"
fi
export JVM_CLASSPATH

printf '%s\n' '==> equivalence gate'
"${gate}" --native-bin "${NATIVE_BIN}" --out "${work_dir}/gate"
REFERENCE_SHA256="$(sha256sum <"${work_dir}/gate/18081-screen.bin" | cut -d' ' -f1)"
export REFERENCE_SHA256

printf '==> %d paired rounds at 32 connections, %d s each\n' "${rounds}" "${seconds}"
for round in $(seq 1 "${rounds}"); do
  order=("${runtimes[@]}")
  if ((round % 2 == 0 && ${#runtimes[@]} == 2)); then order=(jvm-512 native); fi
  for runtime in "${order[@]}"; do
    printf '    round %d %s\n' "${round}" "${runtime}"
    "${round_script}" "${runtime}" "${round}" "${work_dir}/rounds" 32 "${seconds}"
  done
done
for connections in ${sweep}; do
  for runtime in "${runtimes[@]}"; do
    printf '    sweep c%s %s\n' "${connections}" "${runtime}"
    "${round_script}" "${runtime}" 1 "${work_dir}/rounds" "${connections}" "${sweep_seconds}"
  done
done

printf '%s\n' '==> rounds.csv (every round must be valid)'
"${collector}" "${work_dir}/rounds" "${work_dir}/rounds.csv"

printf '%s\n' '==> publish results, environment and charts'
mkdir -p "${results_dir}"
{
  printf 'date: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf 'compiler: %s%s\n' "$(git rev-parse --short HEAD)" "$(git diff --quiet HEAD -- src || echo ' (dirty)')"
  printf 'cpu: %s\n' "$(lscpu 2>/dev/null | sed -n 's/^Model name: *//p' || true)"
  printf 'kernel: %s\n' "$(uname -r)"
  printf 'java: %s\n' "$(java -version 2>&1 | head -1 || true)"
  printf 'wrk: %s\n' "$(wrk --version 2>&1 | head -1 || true)"
  printf 'protocol: %s paired rounds x %s s at 32 connections; sweep %s at %s s\n' \
    "${rounds}" "${seconds}" "${sweep}" "${sweep_seconds}"
  printf 'cpus: server %s, wrk %s; memory max %s\n' \
    "${SERVER_CPUS:-2,3}" "${WRK_CPUS:-4,5,10,11}" "${MEMORY_MAX:-1G}"
  printf 'jvm_rounds: %s\n' "${jvm_rounds}"
} >"${results_dir}/environment.txt"
mv "${work_dir}/rounds.csv" "${results_dir}/rounds.csv"
"${make_bin}" benchmarks-http-charts
printf 'Raw rounds retained in %s\n' "${work_dir}"
