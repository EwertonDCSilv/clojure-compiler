#!/usr/bin/env bash
# lisp-bench A/B (#1159): builds every selected program with a control and a
# candidate compiler, fails when their outputs differ, measures user-space
# instructions and CPU time in alternated pairs on one fixed CPU, measures
# SBCL generic once, and lets gate.py decide. Exits 1 when the gate rejects
# the candidate.
set -euo pipefail

# shellcheck source=benchmarks/lisp/lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
# shellcheck source=benchmarks/build-config.sh
source "$(dirname "${BASH_SOURCE[0]}")/../build-config.sh"
CONTROL="$ROOT/target/release/clojure-native"
CANDIDATE="$ROOT/target/release/clojure-native"
AA=0
CONTROL_FLAGS=""
CANDIDATE_FLAGS=""
PAIRS=7
CPU=11
OUT="$SUITE/results"
WORK=""
ONLY=""
MILESTONE=""
CORMEN_REPORT=""

usage() {
  cat <<'EOF'
Uso: benchmarks/lisp/compare.sh --control-compiler PATH [opções]

  --control-compiler PATH    compilador de controle (padrão target/release/clojure-native)
  --candidate-compiler PATH  compilador candidato (padrão target/release/clojure-native)
  --control-flags "..."      opções extras de build do controle (ex.: --ir-opt none)
  --candidate-flags "..."    opções extras de build do candidato (ex.: --ir-opt safe)
  --pairs N                  pares alternados por programa (padrão 7)
  --cpu N                    CPU fixa para taskset (padrão 11)
  --milestone ML             confere a meta do marco (milestones.tsv)
  --cormen-report PATH       anexa o relatório de benchmarks/cormen/compare-ir.sh
  --out DIR                  destino de ab-raw.tsv e ab-report.md (padrão benchmarks/lisp/results)
  --work DIR                 diretório dos executáveis (padrão: temporário)
  --only a,b                 compara só os programas listados
  --aa                       aceita o mesmo binário e as mesmas opções nos dois lados (A/A)
EOF
}

parse_args() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --control-compiler) CONTROL="$2"; shift 2 ;;
      --candidate-compiler) CANDIDATE="$2"; shift 2 ;;
      --control-flags) CONTROL_FLAGS="$2"; shift 2 ;;
      --candidate-flags) CANDIDATE_FLAGS="$2"; shift 2 ;;
      --pairs) PAIRS="$2"; shift 2 ;;
      --cpu) CPU="$2"; shift 2 ;;
      --milestone) MILESTONE="$2"; shift 2 ;;
      --cormen-report) CORMEN_REPORT="$2"; shift 2 ;;
      --out) OUT="$2"; shift 2 ;;
      --work) WORK="$2"; shift 2 ;;
      --only) ONLY="$2"; shift 2 ;;
      --aa) AA=1; shift ;;
      -h|--help) usage; exit 0 ;;
      *) echo "opção desconhecida: $1" >&2; usage >&2; exit 2 ;;
    esac
  done
  if ((!AA)) && [[ "$CONTROL" -ef "$CANDIDATE" && "$CONTROL_FLAGS" == "$CANDIDATE_FLAGS" ]]; then
    echo "controle e candidato são o mesmo binário com as mesmas opções; use --aa para uma qualificação A/A" >&2
    exit 2
  fi
}

# Builds program $2 with compiler $3 and flags $4 as $WORK/$1-$2.
build_side() {
  local side="$1" name="$2" compiler="$3" flags="$4"
  # shellcheck disable=SC2086 # flags are a list of build options.
  "$compiler" build "$SUITE/clj/$name.clj" -o "$WORK/$side-$name" $flags \
    >"$WORK/$side-$name.log" 2>&1 \
    || { echo "falha ao compilar $name ($side; veja $WORK/$side-$name.log)" >&2; exit 1; }
}

build_all() {
  local name
  while read -r name; do
    build_side control "$name" "$CONTROL" "$CONTROL_FLAGS"
    build_side candidate "$name" "$CANDIDATE" "$CANDIDATE_FLAGS"
    if [[ "$("$WORK/control-$name")" != "$("$WORK/candidate-$name")" ]]; then
      echo "divergência em $name: o candidato difere do controle" >&2
      exit 1
    fi
  done < <(program_names)
  mapfile -t names < <(program_names)
  build_sbcl "${names[@]}"
}

# Prints `instructions<TAB>task_clock_ms` of one run of command "$@".
sample() {
  local stat
  stat="$(taskset -c "$CPU" perf stat -x, -e instructions:u,task-clock "$@" 2>&1 >/dev/null)"
  printf '%s\t%s\n' "$(awk -F, '/instructions/ {print $1}' <<<"$stat")" \
    "$(awk -F, '/task-clock/ {print $1}' <<<"$stat")"
}

# Appends one row of program $2, side $3 and pair $4 to raw TSV $1.
record() {
  local raw="$1" name="$2" side="$3" pair="$4" binary="$5"
  printf '%s\t%s\t%s\t%s\n' "$name" "$side" "$pair" "$(sample "$binary")" | tee -a "$raw"
}

# Measures the pairs of program $2 into raw TSV $1, alternating which side
# runs first, then SBCL generic once.
measure_program() {
  local raw="$1" name="$2" pair
  for ((pair = 1; pair <= PAIRS; pair++)); do
    if ((pair % 2)); then
      record "$raw" "$name" control "$pair" "$WORK/control-$name"
      record "$raw" "$name" candidate "$pair" "$WORK/candidate-$name"
    else
      record "$raw" "$name" candidate "$pair" "$WORK/candidate-$name"
      record "$raw" "$name" control "$pair" "$WORK/control-$name"
    fi
  done
  record "$raw" "$name" sbcl 1 "$WORK/sbcl/sbcl-benches-$name"
}

# Prints the report summary of side $1, compiler $2 with flags $3: its
# effective build configuration, wrapper flags included (#1474).
describe() {
  # shellcheck disable=SC2086 # flags are a list of build options.
  build_config_summary "$1" "$2" $3
}

# Writes the repository state and both sides' build configuration next to
# raw TSV $1.
write_metadata() {
  {
    printf 'schema=clojure-compiler-benchmark-v1\nsuite=lisp\n'
    git_state_lines "$ROOT"
    # shellcheck disable=SC2086 # flags are a list of build options.
    build_config_lines control "$CONTROL" $CONTROL_FLAGS
    # shellcheck disable=SC2086 # flags are a list of build options.
    build_config_lines candidate "$CANDIDATE" $CANDIDATE_FLAGS
  } >"${1%.tsv}.metadata.txt"
}

main() {
  parse_args "$@"
  local compiler raw="$OUT/ab-raw.tsv" gate_args=() revision
  for compiler in "$CONTROL" "$CANDIDATE"; do
    [[ -x "$compiler" ]] || { echo "compilador ausente: $compiler" >&2; exit 1; }
  done
  if [[ -z "$WORK" ]]; then
    WORK="$(mktemp -d)"
    trap 'rm -rf "$WORK"' EXIT
  fi
  mkdir -p "$WORK" "$OUT"
  revision="$(git_revision_label "$ROOT")"
  write_metadata "$raw"
  build_all
  printf 'name\tside\tpair\tinstructions\ttask_clock_ms\n' >"$raw"
  while read -r name; do measure_program "$raw" "$name"; done < <(program_names)
  [[ -n "$MILESTONE" ]] && gate_args+=(--milestone "$MILESTONE")
  [[ -n "$CORMEN_REPORT" ]] && gate_args+=(--cormen-report "$CORMEN_REPORT")
  python3 "$SUITE/gate.py" "$raw" "$SUITE/programs.tsv" "$OUT/ab-report.md" "${gate_args[@]}" \
    --context "controle=$(describe control "$CONTROL" "$CONTROL_FLAGS")" \
    --context "candidato=$(describe candidate "$CANDIDATE" "$CANDIDATE_FLAGS")" \
    --context "revisão=$revision" \
    --context "CPU=taskset -c $CPU; pares=$PAIRS"
}

main "$@"
