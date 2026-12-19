#!/usr/bin/env bash
# Tests scripts/refresh-http-benchmark-page.sh with fake make, compiler, gate,
# round and collector: step order, paired alternation, sweep, publication, and
# that an invalid run publishes nothing.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fixture_root="$(mktemp -d)"
trap 'rm -rf "${fixture_root}"' EXIT
log="${fixture_root}/calls"

# Write an executable fake named $1 whose body is the remaining arguments.
fake() {
  local path="${fixture_root}/$1"
  shift
  printf '%s\n' '#!/usr/bin/env bash' "$@" >"${path}"
  chmod +x "${path}"
}
fake make 'printf "make %s\n" "$*" >> "$HTTP_TEST_LOG"'
fake cli 'printf "build %s\n" "$*" >> "$HTTP_TEST_LOG"' 'touch "${@: -1}"'
fake gate 'printf "gate\n" >> "$HTTP_TEST_LOG"' 'mkdir -p "$4"' 'printf payload > "$4/18081-screen.bin"'
fake round 'printf "round %s %s c%s %s s ref=%s\n" "$1" "$2" "$4" "$5" "${REFERENCE_SHA256:0:8}" >> "$HTTP_TEST_LOG"'
fake collector 'printf "collect\n" >> "$HTTP_TEST_LOG"' 'printf "config\n" > "$2"' 'exit "${HTTP_TEST_COLLECT_STATUS:-0}"'

# Run the refresh with the fakes into results directory $1.
refresh() {
  HTTP_TEST_LOG="${log}" MAKE_BIN="${fixture_root}/make" CLI_BINARY="${fixture_root}/cli" \
    HTTP_BENCH_GATE="${fixture_root}/gate" HTTP_BENCH_ROUND="${fixture_root}/round" \
    HTTP_BENCH_COLLECTOR="${fixture_root}/collector" JVM_CLASSPATH=fake-classpath \
    HTTP_BENCH_ROUNDS=2 HTTP_BENCH_SECONDS=3 HTTP_BENCH_SWEEP="1 128" HTTP_BENCH_SWEEP_SECONDS=2 \
    HTTP_BENCH_WORK_DIR="${fixture_root}/work" HTTP_BENCH_RESULTS_DIR="$1" \
    "${repo_root}/scripts/refresh-http-benchmark-page.sh" >/dev/null
}

refresh "${fixture_root}/published"
reference="$(printf payload | sha256sum | cut -c1-8)"
expected="make test-http-charts
make release
build build ${repo_root}/examples/protobuffer/server.clj --opt-level speed --ir-opt safe -o server-native
gate
round native 1 c32 3 s ref=${reference}
round jvm-512 1 c32 3 s ref=${reference}
round jvm-512 2 c32 3 s ref=${reference}
round native 2 c32 3 s ref=${reference}
round native 1 c1 2 s ref=${reference}
round jvm-512 1 c1 2 s ref=${reference}
round native 1 c128 2 s ref=${reference}
round jvm-512 1 c128 2 s ref=${reference}
collect
make benchmarks-http-charts"
if [[ "$(cat "${log}")" != "${expected}" ]]; then
  printf 'sequência inesperada:\n%s\n' "$(cat "${log}")" >&2
  exit 1
fi
for file in rounds.csv environment.txt; do
  [[ -s "${fixture_root}/published/${file}" ]] || { printf 'não publicado: %s\n' "${file}" >&2; exit 1; }
done
grep -q '^protocol: 2 paired rounds x 3 s at 32 connections; sweep 1 128 at 2 s$' \
  "${fixture_root}/published/environment.txt"
grep -q '^jvm_rounds: measured$' "${fixture_root}/published/environment.txt"

# HTTP_BENCH_SKIP_JVM keeps the equivalence gate but measures only the native server.
: >"${log}"
HTTP_BENCH_SKIP_JVM=1 refresh "${fixture_root}/native-only"
expected="make test-http-charts
make release
build build ${repo_root}/examples/protobuffer/server.clj --opt-level speed --ir-opt safe -o server-native
gate
round native 1 c32 3 s ref=${reference}
round native 2 c32 3 s ref=${reference}
round native 1 c1 2 s ref=${reference}
round native 1 c128 2 s ref=${reference}
collect
make benchmarks-http-charts"
if [[ "$(cat "${log}")" != "${expected}" ]]; then
  printf 'sequência só nativa inesperada:\n%s\n' "$(cat "${log}")" >&2
  exit 1
fi
grep -q '^jvm_rounds: reference$' "${fixture_root}/native-only/environment.txt"

# An invalid round makes the collector fail: nothing is published.
: >"${log}"
if HTTP_TEST_COLLECT_STATUS=1 refresh "${fixture_root}/rejected" 2>/dev/null; then
  printf 'refresh com rodada inválida deveria falhar\n' >&2
  exit 1
fi
if [[ -e "${fixture_root}/rejected/rounds.csv" ]] || grep -q benchmarks-http-charts "${log}"; then
  printf 'rodada inválida publicou resultados\n' >&2
  exit 1
fi
printf '%s\n' 'refresh-http-benchmark-page: ok'
