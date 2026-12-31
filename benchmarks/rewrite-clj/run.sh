#!/usr/bin/env bash
# rewrite-clj benchmark (#1389): the 24 extreme cases of cases.tsv over the
# pinned rewrite-clj sources. Every run first checks manifest.json, then
# builds the two programs natively and runs each case in its own memory- and
# time-limited process. A case is `igual` when it exits with 0 and prints its
# JVM reference output (expected/) byte for byte. Each process is measured
# whole: wall time (perf duration_time), user-space instructions, CPU time
# and maximum RSS.
#
#   run.sh [--jvm] [--bb]   native, plus the JVM and babashka when asked
#   run.sh --compare --control-compiler A [--candidate-compiler B] [--pairs N] [--aa]
#                           A/B of two native builds in alternated pairs,
#                           decided by benchmarks/lisp/gate.py
#
# The native process runs on one CPU (taskset); the JVM and bb use the CPUs
# they want. Nothing here uses the network: the JVM reads the jars of the
# Maven cache that manifest.json pins.
set -euo pipefail
# C.UTF-8: perf prints `.` decimals, and the JVM writes UTF-8 like the references.
export LC_ALL=C.UTF-8

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
RELEASE="$ROOT/target/release/clojure-native"
M2="${M2:-$HOME/.m2/repository}"
BB="${BB:-bb}"
MEMORY_MAX=4G
TIMEOUT=300
CPU=11
PAIRS=7
OUT="$HERE/results"
WORK=""
ONLY=""
WITH_JVM=0
WITH_BB=0
COMPARE=0
AA=0
CONTROL="$RELEASE"
CANDIDATE="$RELEASE"
SOURCES=(--source-path "$HERE/upstream/rewrite-clj/src" --source-path "$HERE/vendor" --source-path "$HERE/src")
# shellcheck source=benchmarks/build-config.sh
source "$HERE/../build-config.sh"

usage() {
  cat <<'EOF'
Uso: benchmarks/rewrite-clj/run.sh [--jvm] [--bb] [opções]
     benchmarks/rewrite-clj/run.sh --compare --control-compiler PATH [opções]

  --jvm                      também roda a JVM (jars do cache Maven fixados no manifesto)
  --bb                       também roda o babashka e registra a versão
  --compare                  A/B de dois builds nativos em pares alternados
  --control-compiler PATH    compilador de controle (padrão target/release/clojure-native)
  --candidate-compiler PATH  compilador candidato (padrão target/release/clojure-native)
  --pairs N                  pares por caso no A/B (padrão 7)
  --aa                       aceita o mesmo compilador nos dois lados (A/A)
  --only a,b                 roda só os casos listados
  --cpu N                    CPU do processo nativo (padrão 11)
  --memory-max M             limite de memória por processo (padrão 4G)
  --timeout S                segundos por processo (padrão 300)
  --out DIR                  destino dos TSVs e relatórios (padrão benchmarks/rewrite-clj/results)
  --work DIR                 diretório dos executáveis e saídas (padrão: temporário)
EOF
}

parse_args() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --jvm) WITH_JVM=1; shift ;;
      --bb) WITH_BB=1; shift ;;
      --compare) COMPARE=1; shift ;;
      --control-compiler) CONTROL="$2"; shift 2 ;;
      --candidate-compiler) CANDIDATE="$2"; shift 2 ;;
      --pairs) PAIRS="$2"; shift 2 ;;
      --aa) AA=1; shift ;;
      --only) ONLY="$2"; shift 2 ;;
      --cpu) CPU="$2"; shift 2 ;;
      --memory-max) MEMORY_MAX="$2"; shift 2 ;;
      --timeout) TIMEOUT="$2"; shift 2 ;;
      --out) OUT="$2"; shift 2 ;;
      --work) WORK="$2"; shift 2 ;;
      -h|--help) usage; exit 0 ;;
      *) echo "opção desconhecida: $1" >&2; usage >&2; exit 2 ;;
    esac
  done
  if ((COMPARE && !AA)) && [[ "$CONTROL" -ef "$CANDIDATE" ]]; then
    echo "controle e candidato são o mesmo binário; use --aa para uma qualificação A/A" >&2
    exit 2
  fi
}

# Fails unless every pinned input, and with --jvm every jar, matches manifest.json.
check_manifest() {
  local m2_args=()
  ((WITH_JVM)) && m2_args=(--m2 "$M2")
  python3 "$HERE/manifest.py" check "$HERE" "${m2_args[@]}" \
    || { echo "manifesto não confere: as entradas fixadas mudaram" >&2; exit 2; }
}

# Prints `name program args...` for every selected case.
cases() {
  grep -v '^#' "$HERE/cases.tsv" | while IFS=$'\t' read -r name program args; do
    if [[ -z "$ONLY" || ",$ONLY," == *",$name,"* ]]; then
      echo "$name $program $args"
    fi
  done
}

# Runs "$@" under the memory limit, without swap, and the timeout.
limited() {
  systemd-run --user --scope -q -p MemoryMax="$MEMORY_MAX" -p MemorySwapMax=0 timeout "$TIMEOUT" "$@"
}

# Builds program $3 with compiler $2 as $WORK/$1-$3.
build() {
  local side="$1" compiler="$2" program="$3"
  limited "$compiler" build "$HERE/programs/$program.clj" -o "$WORK/$side-$program" "${SOURCES[@]}" \
    >"$WORK/$side-$program.log" 2>&1 \
    || { echo "falha ao compilar $program ($side; veja $WORK/$side-$program.log)" >&2; exit 1; }
}

# Runs "$@" with stdout in $1, measured; prints
# `status<TAB>wall_ms<TAB>instructions<TAB>task_clock_ms<TAB>max_rss_kb` for case $2.
measure() {
  local out="$1" name="$2" code=0 status
  shift 2
  limited perf stat -x, -o "$WORK/perf" -e instructions:u,task-clock,duration_time \
    /usr/bin/time -o "$WORK/time" -f '%M' "$@" >"$out" 2>"$out.err" || code=$?
  if ((code)); then
    status="saída $code"
  elif cmp -s "$out" "$HERE/expected/$name.out"; then
    status=igual
  else
    status=diverge
  fi
  # GNU time puts "Command exited with non-zero status N" before the RSS.
  printf '%s\t%s\t%s\t%s\t%s\n' "$status" \
    "$(awk -F, '/duration_time/ {printf "%.1f", $1 / 1e6}' "$WORK/perf")" \
    "$(awk -F, '/instructions/ {print $1}' "$WORK/perf")" \
    "$(awk -F, '/task-clock/ {print $1}' "$WORK/perf")" \
    "$(tail -1 "$WORK/time")"
}

# Prints the command line of engine $1 for program $2 with args "${@:3}".
engine_command() {
  local engine="$1" program="$2"
  shift 2
  case "$engine" in
    native) echo taskset -c "$CPU" "$WORK/native-$program" "$@" ;;
    jvm) echo java -Xss1g -cp "$(jvm_classpath)" clojure.main "$HERE/programs/$program.clj" "$@" ;;
    bb) echo "$BB" -cp "$HERE/src" "$HERE/programs/$program.clj" "$@" ;;
  esac
}

jvm_classpath() {
  python3 - "$HERE/manifest.py" "$M2" "$HERE" <<'PY'
import importlib.util, sys
spec = importlib.util.spec_from_file_location("manifest", sys.argv[1])
module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
print(":".join([f"{sys.argv[2]}/{jar}" for jar in module.JARS] + [f"{sys.argv[3]}/upstream/rewrite-clj/src", f"{sys.argv[3]}/src"]))
PY
}

run_engines() {
  local raw="$1" engines=(native) name program engine
  ((WITH_JVM)) && engines+=(jvm)
  ((WITH_BB)) && engines+=(bb)
  printf 'case\tengine\tstatus\twall_ms\tinstructions\ttask_clock_ms\tmax_rss_kb\n' >"$raw"
  while read -r name program args; do
    for engine in "${engines[@]}"; do
      # shellcheck disable=SC2046,SC2086 # the command and the case args are word lists.
      printf '%s\t%s\t%s\n' "$name" "$engine" \
        "$(measure "$WORK/$engine-$name.out" "$name" $(engine_command "$engine" "$program" $args))" | tee -a "$raw"
    done
  done < <(cases)
}

# Writes the metadata of raw file $1: the repository, then the build
# configuration of each side "${@:2}", given as `side=compiler` (#1474).
write_metadata() {
  local raw="$1" item
  shift
  {
    printf 'schema=clojure-compiler-benchmark-v1\nsuite=rewrite-clj\n'
    git_state_lines "$ROOT"
    for item in "$@"; do build_config_lines "${item%%=*}" "${item#*=}"; done
  } >"${raw%.tsv}.metadata.txt"
}

context_args() {
  printf '%s\n' --context "revisão=$(git_revision_label "$ROOT")" \
    --context "compilador=$(build_config_summary native "$CANDIDATE")" \
    --context "rewrite-clj=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["rewrite-clj.commit"])' "$HERE/manifest.json")" \
    --context "limites=memória $MEMORY_MAX, ${TIMEOUT} s por processo; nativo em taskset -c $CPU"
  ((WITH_JVM)) && printf '%s\n' --context "JVM=$(java -version 2>&1 | head -1)"
  ((WITH_BB)) && printf '%s\n' --context "bb=$("$BB" --version)"
  return 0
}

run_default() {
  local program context=()
  mapfile -t context < <(context_args)
  write_metadata "$OUT/raw.tsv" "native=$CANDIDATE"
  for program in 06_random_forms 07_extreme; do build native "$CANDIDATE" "$program"; done
  run_engines "$OUT/raw.tsv"
  python3 "$HERE/report.py" "$OUT/raw.tsv" "$OUT/report.md" "${context[@]}"
}

# Appends one measured A/B row of case $2, side $3 and pair $4 to $1.
ab_sample() {
  local raw="$1" name="$2" side="$3" pair="$4" program="$5" row
  shift 5
  row="$(measure "$WORK/$side-$name.out" "$name" taskset -c "$CPU" "$WORK/$side-$program" "$@")"
  [[ "$row" == igual* ]] || { echo "$side difere da referência em $name: ${row%%$'\t'*}" >&2; exit 1; }
  printf '%s\t%s\t%s\t%s\n' "$name" "$side" "$pair" "$(cut -f3,4 <<<"$row")" | tee -a "$raw"
}

run_compare() {
  local raw="$OUT/ab-raw.tsv" catalog="$WORK/catalog.tsv" name program args pair
  local revision
  revision="$(git_revision_label "$ROOT")"
  write_metadata "$raw" "control=$CONTROL" "candidate=$CANDIDATE"
  for program in 06_random_forms 07_extreme; do
    build control "$CONTROL" "$program"
    build candidate "$CANDIDATE" "$program"
  done
  printf 'name\tside\tpair\tinstructions\ttask_clock_ms\n' >"$raw"
  : >"$catalog"
  while read -r name program args; do
    printf '%s\tno\tno\t%s\n' "$name" "$program" >>"$catalog"
    for ((pair = 1; pair <= PAIRS; pair++)); do
      # shellcheck disable=SC2086 # the case args are a word list.
      if ((pair % 2)); then
        ab_sample "$raw" "$name" control "$pair" "$program" $args
        ab_sample "$raw" "$name" candidate "$pair" "$program" $args
      else
        ab_sample "$raw" "$name" candidate "$pair" "$program" $args
        ab_sample "$raw" "$name" control "$pair" "$program" $args
      fi
    done
  done < <(cases)
  python3 "$ROOT/benchmarks/lisp/gate.py" "$raw" "$catalog" "$OUT/ab-report.md" \
    --suite rewrite-clj \
    --context "controle=$(build_config_summary control "$CONTROL")" \
    --context "candidato=$(build_config_summary candidate "$CANDIDATE")" \
    --context "revisão=$revision" \
    --context "CPU=taskset -c $CPU; pares=$PAIRS; limites=memória $MEMORY_MAX, ${TIMEOUT} s"
}

main() {
  parse_args "$@"
  local compiler
  for compiler in "$CONTROL" "$CANDIDATE"; do
    [[ -x "$compiler" ]] || { echo "compilador ausente: $compiler (rode make release)" >&2; exit 1; }
  done
  check_manifest
  if [[ -z "$WORK" ]]; then
    WORK="$(mktemp -d)"
    trap 'rm -rf "$WORK"' EXIT
  fi
  mkdir -p "$WORK" "$OUT"
  if ((COMPARE)); then run_compare; else run_default; fi
}

main "$@"
