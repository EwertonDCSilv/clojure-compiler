#!/usr/bin/env bash
# One measured round of the Protobuf HTTP server benchmark (#353, epic #333).
#
# Starts one server in its own `systemd-run --user` scope (MemoryMax, no swap,
# pinned CPUs), waits for /health, warms up, measures `GET /v2/screen` with wrk
# and records memory, CPU, TCP counters and payload integrity in
# <out>/<runtime>/c<concurrency>-r<round>/. The server is stopped on exit.
# `collect-rounds.py` turns the round directories into rounds.csv.
#
# Usage: round.sh RUNTIME ROUND OUT_DIR CONCURRENCY SECONDS
#   RUNTIME is `native` or `jvm-512`.
# Environment:
#   NATIVE_BIN        native server binary (required for `native`)
#   JVM_CLASSPATH     classpath with Clojure and examples/protobuffer/jvm (`jvm-512`)
#   REFERENCE_SHA256  expected SHA-256 of the /v2/screen body (required)
#   SERVER_CPUS=2,3  WRK_CPUS=4,5,10,11  MEMORY_MAX=1G  WARMUP_SECONDS=10
#   CONNECTION_MODE=keep-alive (wrk reuses its connections) or close (every
#                     request carries `Connection: close`, ADR-0025 §7, #679)
# Exit status: 0 after a measured round (validity is decided by the collector),
# 2 for usage errors, 3 when the port is busy, 4 when the server never answers.
set -uo pipefail

if (($# != 5)); then
  printf 'uso: %s RUNTIME RODADA SAIDA CONEXOES SEGUNDOS\n' "$0" >&2
  exit 2
fi
runtime=$1 round=$2 out_root=$3 connections=$4 seconds=$5
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
server_cpus=${SERVER_CPUS:-2,3}
wrk_cpus=${WRK_CPUS:-4,5,10,11}
memory_max=${MEMORY_MAX:-1G}
warmup=${WARMUP_SECONDS:-10}
reference_sha=${REFERENCE_SHA256:?REFERENCE_SHA256 é obrigatório}
connection_mode=${CONNECTION_MODE:-keep-alive}
case "${connection_mode}" in
  keep-alive) wrk_headers=() ;;
  close) wrk_headers=(-H "Connection: close") ;;
  *) printf 'CONNECTION_MODE desconhecido: %s\n' "${connection_mode}" >&2; exit 2 ;;
esac

case "${runtime}" in
  native)
    port=18081
    command=(env PORT="${port}" "${NATIVE_BIN:?NATIVE_BIN é obrigatório para native}") ;;
  jvm-512)
    port=18082
    command=(env PORT=18082 java -Xms128m -Xmx512m -cp "${JVM_CLASSPATH:?JVM_CLASSPATH é obrigatório para jvm-512}"
             clojure.main "${repo_root}/examples/protobuffer/server.clj") ;;
  *) printf 'runtime desconhecido: %s\n' "${runtime}" >&2; exit 2 ;;
esac

out="${out_root}/${runtime}/c${connections}-r${round}"
mkdir -p "${out}"
unit="http-bench-${runtime}-c${connections}-r${round}-$$"
url="http://127.0.0.1:${port}/v2/screen"
cd "${repo_root}"

if ss -lnt "sport = :${port}" | grep -q LISTEN; then
  printf 'porta %s ocupada\n' "${port}" >"${out}/invalid.txt"
  exit 3
fi

launcher=""
# Stops the server's systemd scope and waits for its launcher.
stop_server() {
  systemctl --user stop "${unit}.scope" 2>/dev/null
  [[ -z "${launcher}" ]] || wait "${launcher}" 2>/dev/null
}
trap stop_server EXIT

started=$(date +%s%N)
systemd-run --user --scope --collect --quiet --unit="${unit}" \
  -p MemoryAccounting=yes -p MemoryMax="${memory_max}" -p MemorySwapMax=0 \
  taskset -c "${server_cpus}" "${command[@]}" >"${out}/server.log" 2>&1 &
launcher=$!

# Startup: the first /health, then the first business response.
health_ms=null
for _ in $(seq 1 3000); do
  if curl -fs -o /dev/null "http://127.0.0.1:${port}/health"; then
    health_ms=$(( ($(date +%s%N) - started) / 1000000 ))
    break
  fi
  sleep 0.02
done
if [[ "${health_ms}" == null ]]; then
  printf 'servidor não respondeu /health em 60 s\n' >"${out}/invalid.txt"
  exit 4
fi
curl -fs "${url}" -o "${out}/first-screen.bin"
screen_ms=$(( ($(date +%s%N) - started) / 1000000 ))

cgroup="/sys/fs/cgroup$(systemctl --user show -P ControlGroup "${unit}.scope")"
pid=$(head -1 "${cgroup}/cgroup.procs")
processes=$(wc -l <"${cgroup}/cgroup.procs")

# Memory and process snapshot `$1` of the scope.
snapshot() {
  { printf '== %s %s\n' "$1" "$(date +%s.%N)"
    printf 'current %s\n' "$(cat "${cgroup}/memory.current")"
    printf 'peak %s\n' "$(cat "${cgroup}/memory.peak")"
    printf 'swap %s\n' "$(cat "${cgroup}/memory.swap.current")"
    grep -E '^(anon|file|kernel|sock|shmem) ' "${cgroup}/memory.stat"
    cat "${cgroup}/memory.events"
    grep -E 'VmRSS|VmHWM|Threads' "/proc/${pid}/status"
    grep -E '^(Rss|Pss|Pss_Anon|Pss_File)' "/proc/${pid}/smaps_rollup"
  } >"${out}/memory-$1.txt"
}

snapshot idle
taskset -c "${wrk_cpus}" wrk -t$((connections < 2 ? connections : 2)) -c"${connections}" \
  -d"${warmup}s" "${wrk_headers[@]}" "${url}" >"${out}/warmup.txt" 2>&1
snapshot after-warmup

# One-second memory series during the measured window.
( while sleep 1; do
    printf '%s %s %s %s\n' "$(date +%s.%N)" "$(cat "${cgroup}/memory.current")" \
      "$(awk '$1 == "anon" { print $2 }' "${cgroup}/memory.stat")" "$(cat "${cgroup}/memory.swap.current")"
  done ) >"${out}/memory-series.txt" 2>/dev/null &
sampler=$!
nstat -n >/dev/null 2>&1
cat "${cgroup}/cpu.stat" >"${out}/cpu-stat-before.txt"
window_start=$(date +%s%N)
taskset -c "${wrk_cpus}" wrk -t$((connections < 4 ? connections : 4)) -c"${connections}" \
  -d"${seconds}s" --latency "${wrk_headers[@]}" "${url}" >"${out}/http.txt" 2>&1
window_end=$(date +%s%N)
cat "${cgroup}/cpu.stat" >"${out}/cpu-stat-after.txt"
nstat -z 2>/dev/null | grep -E 'TcpExtListenOverflows|TcpExtListenDrops|TcpRetransSegs' >"${out}/tcp-delta.txt"
kill "${sampler}" 2>/dev/null
wait "${sampler}" 2>/dev/null
snapshot end

# Integrity after the load: the payload must still equal the reference.
curl -fs "${url}" -o "${out}/after-screen.bin"
# Prints true when file $1 has the reference screen's SHA-256, else false.
sha_ok() { [[ "$(sha256sum <"$1" | cut -d' ' -f1)" == "${reference_sha}" ]] && echo true || echo false; }
events_max=$(awk '$1 == "max" { print $2 }' "${cgroup}/memory.events")
oom_kill=$(awk '$1 == "oom_kill" { print $2 }' "${cgroup}/memory.events")

cat >"${out}/round.json" <<EOF
{"config": "${runtime}", "round": ${round}, "concurrency": ${connections}, "seconds": ${seconds},
 "connection_mode": "${connection_mode}",
 "unit": "${unit}", "memory_max": "${memory_max}", "server_processes": ${processes},
 "startup_health_ms": ${health_ms}, "startup_screen_ms": ${screen_ms},
 "window_ns": $((window_end - window_start)), "first_sha_ok": $(sha_ok "${out}/first-screen.bin"),
 "after_sha_ok": $(sha_ok "${out}/after-screen.bin"),
 "events_max": ${events_max:-null}, "oom_kill": ${oom_kill:-null}}
EOF
