#!/usr/bin/env bash
# Exercise the Protobuf Make targets with fake compiler, systemd, curl and wrk.
# No server, systemd session, network access or long-running load is required.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fixture_root="$(mktemp -d)"
trap 'rm -rf "${fixture_root}"' EXIT
mkdir -p "${fixture_root}/bin"
log="${fixture_root}/calls"

cat >"${fixture_root}/bin/tool" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
tool=${0##*/}
{ printf '%s' "$tool"; printf ' <%s>' "$@"; printf '\n'; } >>"${PROTOBUF_TEST_LOG}"
case "$tool" in
  compiler)
    while (($#)); do
      if [[ "$1" == -o ]]; then
        printf '%s\n' '#!/usr/bin/env bash' 'exit 0' >"$2"
        chmod +x "$2"
        break
      fi
      shift
    done ;;
  systemd-run) exit "${PROTOBUF_TEST_START_STATUS:-0}" ;;
  taskset) shift 2; exec "$@" ;;
  wrk) exit "${PROTOBUF_TEST_LOAD_STATUS:-0}" ;;
  curl)
    [[ "${PROTOBUF_TEST_CURL_STATUS:-0}" == 0 ]] || exit "${PROTOBUF_TEST_CURL_STATUS}"
    while (($#)); do
      if [[ "$1" == --output ]]; then
        printf '%s' "${PROTOBUF_TEST_PAYLOAD:-fixture}" >"$2"
        break
      fi
      shift
    done ;;
esac
EOF
chmod +x "${fixture_root}/bin/tool"
for tool in cargo compiler systemd-run systemctl taskset curl wrk watch; do
  ln -s tool "${fixture_root}/bin/${tool}"
done
reference=$(printf fixture | sha256sum | cut -d' ' -f1)

# Run a target against the real Makefile with controlled commands and payload.
run_make() {
  PATH="${fixture_root}/bin:$PATH" PROTOBUF_TEST_LOG="${log}" \
    make --no-print-directory -C "${repo_root}" \
    CARGO="${fixture_root}/bin/cargo" CLI_BINARY="${fixture_root}/bin/compiler" \
    PROTOBUF_BUILD_DIR="${fixture_root}/build" PROTOBUF_PORT=18191 \
    PROTOBUF_REFERENCE_SHA256="${reference}" "$@" >/dev/null
}

# Assert a command/argument boundary in the mocked call log.
called() { grep -Fq -- "$1" "${log}"; }

# Missing artifacts fail before any service is started.
: >"${log}"
if run_make protobuf-start 2>/dev/null; then
  printf 'start sem build deveria falhar\n' >&2; exit 1
fi
! called 'systemd-run '

run_make protobuf-build
test -x "${fixture_root}/build/server-native"
called 'cargo <build> <--release> <-p> <clojure-native-cli>'
called '<--opt-level> <speed> <--ir-opt> <safe>'

run_make protobuf-start
called 'systemd-run <--user> <--unit=protobuf-native-18191>'
called '<MemoryMax=1G> <-p> <MemorySwapMax=0>'
called '<env> <PORT=18191> <taskset> <-c> <2,3>'
called '<http://127.0.0.1:18191/health>'

run_make protobuf-load PROTOBUF_CONNECTIONS=8 PROTOBUF_SECONDS=2
called 'taskset <-c> <4,5,10,11> <wrk> <-t4> <-c8> <-d2s> <--latency> <http://127.0.0.1:18191/v2/screen>'
[[ $(grep -c '^curl .*<http://127.0.0.1:18191/v2/screen>' "${log}") == 2 ]]

run_make protobuf-watch
called 'watch <-n5> <systemctl> <--user> <show> <protobuf-native-18191>'
run_make protobuf-stop
called 'systemctl <--user> <stop> <protobuf-native-18191>'

# Connection counts below four use no more threads than connections.
: >"${log}"
run_make protobuf-load PROTOBUF_CONNECTIONS=1 PROTOBUF_SECONDS=1
called 'wrk <-t1> <-c1> <-d1s>'

# A failed start must not pass readiness; invalid payloads must not start load.
: >"${log}"
if PROTOBUF_TEST_START_STATUS=9 run_make protobuf-start 2>/dev/null; then
  printf 'falha de start não foi propagada\n' >&2; exit 1
fi
! called 'curl '
! called 'systemctl '
: >"${log}"
if PROTOBUF_TEST_CURL_STATUS=7 run_make protobuf-start 2>/dev/null; then
  printf 'falha de prontidão não foi propagada\n' >&2; exit 1
fi
called 'curl '
called 'systemctl <--user> <stop> <protobuf-native-18191>'
: >"${log}"
if PROTOBUF_TEST_PAYLOAD=corrupt run_make protobuf-load 2>/dev/null; then
  printf 'payload inválido iniciou carga\n' >&2; exit 1
fi
! called 'wrk '

# Load failure must remain a failure, not be hidden by a successful final check.
: >"${log}"
if PROTOBUF_TEST_LOAD_STATUS=7 run_make protobuf-load 2>/dev/null; then
  printf 'falha do wrk não foi propagada\n' >&2; exit 1
fi
[[ $(grep -c '^curl .*<http://127.0.0.1:18191/v2/screen>' "${log}") == 1 ]]
printf '%s\n' 'protobuf-make: ok'
