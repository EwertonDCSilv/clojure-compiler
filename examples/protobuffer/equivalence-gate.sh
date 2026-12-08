#!/usr/bin/env bash
# Equivalence gate for the Protobuf server-driven UI example (#334).
#
# Builds examples/protobuffer/server.clj with the native compiler, runs the same
# source on Clojure/JVM through the jvm/ adapters, and proves that both runtimes
# answer every route identically before any performance comparison:
#
#   - /health, /v2/screen and /v2/screen/details: same status, same
#     Content-Type, CORS, Cache-Control and X-Content-Type-Options headers, and
#     byte-identical bodies (cmp plus SHA-256);
#   - both screen payloads decode as native_ui.v2.UiScreen with protoc;
#   - unknown paths (404) and a wrong method (405): same status and body.
#
# The native server runs under an address-space ulimit and every server under a
# hard timeout, so a runaway process cannot exhaust the machine. The script exits
# non-zero on the first difference.
#
# Requirements: cargo (or an existing compiler binary), java, the Clojure CLI,
# curl and protoc. Runs on demand, not in CI.
#
# Usage: examples/protobuffer/equivalence-gate.sh [--native-bin PATH] [--out DIR]
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
example="${repo_root}/examples/protobuffer"
out_dir="${repo_root}/target/protobuf-poc"
native_bin=""
native_port=18081
jvm_port=18082
compiler="${repo_root}/target/release/clojure-native"

while (($# > 0)); do
  case "$1" in
    --native-bin) native_bin="$2"; shift 2 ;;
    --out) out_dir="$2"; shift 2 ;;
    *) printf 'opção desconhecida: %s\n' "$1" >&2; exit 2 ;;
  esac
done

for tool in curl java clojure protoc cmp sha256sum; do
  command -v "${tool}" >/dev/null || { printf 'ferramenta ausente: %s\n' "${tool}" >&2; exit 2; }
done

mkdir -p "${out_dir}"
pids=()
cleanup() {
  for pid in "${pids[@]}"; do kill "${pid}" 2>/dev/null || true; done
  wait 2>/dev/null || true
}
trap cleanup EXIT

port_in_use() {
  (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
}

# Build the native server. The CLI writes its temporary object next to the
# output name, so build inside the output directory with a bare name (#339).
build_native() {
  if [[ -n "${native_bin}" ]]; then return; fi
  if [[ ! -x "${compiler}" ]]; then
    cargo build --release -p clojure-native-cli --manifest-path "${repo_root}/Cargo.toml"
  fi
  (cd "${out_dir}" && "${compiler}" build "${example}/server.clj" -o server-native >/dev/null)
  native_bin="${out_dir}/server-native"
}

# Wait until GET /health answers on $1, or fail after about 60 s.
wait_ready() {
  local port="$1" _
  for _ in $(seq 1 600); do
    curl -fsS -o /dev/null "http://127.0.0.1:${port}/health" 2>/dev/null && return 0
    sleep 0.1
  done
  printf 'servidor na porta %s não respondeu /health\n' "${port}" >&2
  return 1
}

start_servers() {
  local port classpath
  for port in "${native_port}" "${jvm_port}"; do
    if port_in_use "${port}"; then printf 'porta %s ocupada\n' "${port}" >&2; exit 3; fi
  done
  (ulimit -v 2097152; export PORT="${native_port}"; exec timeout 300 "${native_bin}") >"${out_dir}/native.log" 2>&1 &
  pids+=("$!")
  classpath="$(cd "${repo_root}" && clojure -Sdeps '{:paths ["examples/protobuffer/jvm"]}' -Spath)"
  PORT="${jvm_port}" timeout 300 java -cp "${classpath}" clojure.main "${example}/server.clj" \
    >"${out_dir}/jvm.log" 2>&1 &
  pids+=("$!")
  wait_ready "${native_port}"
  wait_ready "${jvm_port}"
}

# Fetch $3 with method $2 from port $1 into <out>/<port>-<name>.{h,bin}.
fetch() {
  local port="$1" method="$2" path="$3" name="$4"
  curl -sS -X "${method}" -D "${out_dir}/${port}-${name}.h" \
    -o "${out_dir}/${port}-${name}.bin" "http://127.0.0.1:${port}${path}"
}

# Print the status line and the compared headers in a case-insensitive,
# order-independent form.
normalized_headers() {
  tr -d '\r' <"$1" | awk 'NR == 1 { print $2; next }
    { name = tolower($1); sub(/:$/, "", name)
      if (name ~ /^(content-type|access-control-allow-origin|cache-control|x-content-type-options)$/) {
        $1 = ""; sub(/^ /, ""); print name ": " $0 } }' | LC_ALL=C sort
}

# Compare one route between both runtimes; fail on any difference.
compare_route() {
  local method="$1" path="$2" name="$3" expected_status="$4" side status
  fetch "${native_port}" "${method}" "${path}" "${name}"
  fetch "${jvm_port}" "${method}" "${path}" "${name}"
  for side in "${native_port}" "${jvm_port}"; do
    status="$(normalized_headers "${out_dir}/${side}-${name}.h" | head -1)"
    if [[ "${status}" != "${expected_status}" ]]; then
      printf 'FALHA %s %s: porta %s respondeu %s, esperado %s\n' \
        "${method}" "${path}" "${side}" "${status}" "${expected_status}" >&2
      return 1
    fi
  done
  if ! diff <(normalized_headers "${out_dir}/${native_port}-${name}.h") \
    <(normalized_headers "${out_dir}/${jvm_port}-${name}.h") >&2; then
    printf 'FALHA %s %s: headers diferentes (nativo <, JVM >)\n' "${method}" "${path}" >&2
    return 1
  fi
  if ! cmp "${out_dir}/${native_port}-${name}.bin" "${out_dir}/${jvm_port}-${name}.bin" >&2; then
    printf 'FALHA %s %s: corpos diferentes\n' "${method}" "${path}" >&2
    return 1
  fi
  printf 'ok %-4s %-22s %s %s\n' "${method}" "${path}" "${expected_status}" \
    "$(sha256sum <"${out_dir}/${native_port}-${name}.bin" | cut -d' ' -f1)"
}

# Both runtimes must emit a payload that decodes with the published schema.
decode_screens() {
  local name side
  for name in screen screen-details; do
    for side in "${native_port}" "${jvm_port}"; do
      protoc --proto_path="${example}" --decode=native_ui.v2.UiScreen widgets.proto \
        <"${out_dir}/${side}-${name}.bin" >"${out_dir}/${side}-${name}.decoded"
    done
    printf 'ok protoc %s\n' "${name}"
  done
}

build_native
start_servers
compare_route GET /health health 200
compare_route GET /v2/screen screen 200
compare_route GET /v2/screen/details screen-details 200
decode_screens
compare_route GET /nope not-found 404
compare_route GET /v2/screen/missing not-found-nested 404
compare_route POST /v2/screen wrong-method 405
printf 'gate de equivalência: ok (%s)\n' "${out_dir}"
