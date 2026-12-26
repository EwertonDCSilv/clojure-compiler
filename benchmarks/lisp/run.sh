#!/usr/bin/env bash
# lisp-bench (#1158): builds every program of programs.tsv as a native
# executable, as two SBCL executables (generic and typed) and, when it has
# one, as C -O2; checks that all versions print the same text; measures
# user-space instructions, CPU time and maximum RSS on one fixed CPU; and
# writes the raw TSV and the Markdown report under --out.
set -euo pipefail
# perf prints decimals in the locale; a comma would split its CSV fields.
export LC_ALL=C

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SUITE="$ROOT/benchmarks/lisp"
NATIVE="${CLJN_NATIVE:-$ROOT/target/release/clojure-native}"
IMAGE="cljn-lisp-bench-sbcl:2.2.9"
RUNS=3
CPU=11
OUT="$SUITE/results"
WORK=""
ONLY=""

usage() {
  cat <<'EOF'
Uso: benchmarks/lisp/run.sh [--runs N] [--cpu N] [--out DIR] [--work DIR] [--only a,b]

  --runs N    repetições de perf stat por programa (padrão 3)
  --cpu N     CPU fixa para taskset (padrão 11)
  --out DIR   destino de raw.tsv e report.md (padrão benchmarks/lisp/results)
  --work DIR  diretório dos executáveis (padrão: temporário)
  --only a,b  mede só os programas listados
EOF
}

parse_args() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --runs) RUNS="$2"; shift 2 ;;
      --cpu) CPU="$2"; shift 2 ;;
      --out) OUT="$2"; shift 2 ;;
      --work) WORK="$2"; shift 2 ;;
      --only) ONLY="$2"; shift 2 ;;
      -h|--help) usage; exit 0 ;;
      *) echo "opção desconhecida: $1" >&2; usage >&2; exit 2 ;;
    esac
  done
}

# Prints `name has_c` for every selected program of programs.tsv.
programs() {
  grep -v '^#' "$SUITE/programs.tsv" | while IFS=$'\t' read -r name has_c _; do
    if [[ -z "$ONLY" || ",$ONLY," == *",$name,"* ]]; then
      echo "$name $has_c"
    fi
  done
}

build_native() {
  local name="$1"
  "$NATIVE" build "$SUITE/clj/$name.clj" -o "$WORK/native-$name" \
    >"$WORK/native-$name.log" 2>&1 \
    || { echo "falha ao compilar $name (veja $WORK/native-$name.log)" >&2; exit 1; }
}

build_sbcl() {
  docker build -q -t "$IMAGE" "$SUITE/sbcl" >/dev/null
  mkdir -p "$WORK/sbcl"
  docker run --rm --user "$(id -u):$(id -g)" \
    -v "$SUITE/cl:/src:ro" -v "$SUITE/sbcl/build.sh:/build.sh:ro" -v "$WORK/sbcl:/out" \
    "$IMAGE" bash /build.sh "$@"
}

build_all() {
  local names=() name has_c
  cc -O2 -o "$WORK/c-bench" "$SUITE/c/benches.c" -lm
  while read -r name has_c; do
    build_native "$name"
    names+=("$name")
  done < <(programs)
  build_sbcl "${names[@]}"
}

# Prints the command of engine $2 for program $1, or nothing when absent.
command_for() {
  local name="$1" engine="$2" has_c="$3"
  case "$engine" in
    native) echo "$WORK/native-$name" ;;
    sbcl) echo "$WORK/sbcl/sbcl-benches-$name" ;;
    sbcl-typed) echo "$WORK/sbcl/sbcl-typed-$name" ;;
    c) [[ "$has_c" == yes ]] && echo "$WORK/c-bench $name" ;;
  esac
}

# Fails when any version of program $1 prints other text than the native one.
check_outputs() {
  local name="$1" has_c="$2" expected engine cmd
  expected="$("$WORK/native-$name")"
  for engine in sbcl sbcl-typed c; do
    cmd="$(command_for "$name" "$engine" "$has_c")" || continue
    [[ -n "$cmd" ]] || continue
    if [[ "$($cmd)" != "$expected" ]]; then
      echo "divergência em $name: $engine difere do nativo" >&2
      exit 1
    fi
  done
}

# Prints `instructions<TAB>task_clock_ms<TAB>max_rss_kb` for command "$@".
measure() {
  local stat ins ms rss
  stat="$(taskset -c "$CPU" perf stat -x, -r "$RUNS" -e instructions:u,task-clock "$@" 2>&1 >/dev/null)"
  ins="$(awk -F, '/instructions/ {print $1}' <<<"$stat")"
  ms="$(awk -F, '/task-clock/ {print $1}' <<<"$stat")"
  rss="$({ /usr/bin/time -f %M taskset -c "$CPU" "$@" >/dev/null; } 2>&1 | tail -1)"
  printf '%s\t%s\t%s\n' "$ins" "$ms" "$rss"
}

measure_all() {
  local raw="$1" name has_c engine cmd
  printf 'name\tengine\tinstructions\ttask_clock_ms\tmax_rss_kb\n' >"$raw"
  while read -r name has_c; do
    check_outputs "$name" "$has_c"
    for engine in native sbcl sbcl-typed c; do
      cmd="$(command_for "$name" "$engine" "$has_c")" || continue
      [[ -n "$cmd" ]] || continue
      # shellcheck disable=SC2086 # `c` commands carry the program name.
      printf '%s\t%s\t%s\n' "$name" "$engine" "$(measure $cmd)" | tee -a "$raw"
    done
  done < <(programs)
}

main() {
  parse_args "$@"
  [[ -x "$NATIVE" ]] || { echo "compilador ausente: $NATIVE (rode make release)" >&2; exit 1; }
  if [[ -z "$WORK" ]]; then
    WORK="$(mktemp -d)"
    trap 'rm -rf "$WORK"' EXIT
  fi
  mkdir -p "$WORK" "$OUT"
  build_all
  measure_all "$OUT/raw.tsv"
  python3 "$SUITE/report.py" "$OUT/raw.tsv" "$SUITE/programs.tsv" "$OUT/report.md" \
    --context "revisão=$(git -C "$ROOT" rev-parse --short HEAD)" \
    --context "SBCL=2.2.9 (imagem $IMAGE)" \
    --context "C=$(cc --version | head -1)" \
    --context "CPU=$(lscpu | awk -F: '/Model name/ {gsub(/^ +/, "", $2); print $2; exit}') (taskset -c $CPU)" \
    --context "repetições=$RUNS"
}

main "$@"
