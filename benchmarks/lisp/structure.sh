#!/usr/bin/env bash
# lisp-bench structural baseline (#492): builds every program with
# `--ir-stats` and `--link-report`, collects the x86-64 sentinels, the IR
# counters and the runtime manifest with structure.py, and checks them
# against structure/baseline.tsv or --baseline. `--write-baseline` regenerates
# the baseline instead; a check never writes it. CLJN_NATIVE selects the
# compiler, so a control compiler can write a baseline that a candidate is
# checked against. Exits 1 when the check rejects.
set -euo pipefail

# shellcheck source=benchmarks/lisp/lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
NATIVE="${CLJN_NATIVE:-$ROOT/target/release/clojure-native}"
BASELINE="$SUITE/structure/baseline.tsv"
FLAGS=""
WRITE=0
REPORT=""
WORK=""
ONLY=""

usage() {
  cat <<'EOF'
Uso: benchmarks/lisp/structure.sh [--flags "..."] [--baseline PATH] [--report PATH] [--work DIR] [--write-baseline]

  --flags "..."      opções extras de build (ex.: --ir-opt safe)
  --baseline PATH    baseline a conferir ou gravar (padrão structure/baseline.tsv)
  --report PATH      grava o relatório Markdown da conferência
  --work DIR         diretório dos executáveis (padrão: temporário)
  --write-baseline   regrava structure/baseline.tsv em vez de conferir
EOF
}

parse_args() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --flags) FLAGS="$2"; shift 2 ;;
      --baseline) BASELINE="$2"; shift 2 ;;
      --report) REPORT="$2"; shift 2 ;;
      --work) WORK="$2"; shift 2 ;;
      --write-baseline) WRITE=1; shift ;;
      -h|--help) usage; exit 0 ;;
      *) echo "opção desconhecida: $1" >&2; usage >&2; exit 2 ;;
    esac
  done
}

# Builds program $1 as $WORK/$1 with its IR stats and link report.
build_program() {
  local name="$1"
  # shellcheck disable=SC2086 # FLAGS is a list of build options.
  "$NATIVE" build "$SUITE/clj/$name.clj" -o "$WORK/$name" $FLAGS \
    --ir-stats "$WORK/$name.json" --link-report "$WORK/$name.link" \
    >"$WORK/$name.log" 2>&1 \
    || { echo "falha ao compilar $name (veja $WORK/$name.log)" >&2; exit 1; }
}

# Prints the --meta arguments that identify the toolchain and options.
metadata() {
  local cranelift
  cranelift="$(awk '/^name = "cranelift-codegen"$/ {getline; gsub(/"/, "", $3); print $3; exit}' "$ROOT/Cargo.lock")"
  printf '%s\n' \
    "--meta" "commit=$(git -C "$ROOT" rev-parse --short HEAD)" \
    "--meta" "toolchain=$(rustc -V)" \
    "--meta" "cranelift=$cranelift" \
    "--meta" "target=$(rustc -vV | awk '/^host:/ {print $2}')" \
    "--meta" "options=${FLAGS:-default}" \
    "--meta" "objdump=$(objdump --version | head -1)"
}

main() {
  parse_args "$@"
  [[ -x "$NATIVE" ]] || { echo "compilador ausente: $NATIVE (rode make release)" >&2; exit 1; }
  if [[ -z "$WORK" ]]; then
    WORK="$(mktemp -d)"
    trap 'rm -rf "$WORK"' EXIT
  fi
  mkdir -p "$WORK"
  local name meta=() target="$WORK/current.tsv"
  while read -r name; do build_program "$name"; done < <(program_names)
  mapfile -t meta < <(metadata)
  ((WRITE)) && target="$BASELINE"
  python3 "$SUITE/structure.py" collect "$SUITE/programs.tsv" "$WORK" "$target" "${meta[@]}"
  if ((WRITE)); then
    echo "baseline regravada: ${BASELINE#"$ROOT/"}"
    return
  fi
  local report_args=()
  [[ -n "$REPORT" ]] && report_args=(--report "$REPORT")
  python3 "$SUITE/structure.py" check "$BASELINE" "$target" "${report_args[@]}"
}

main "$@"
