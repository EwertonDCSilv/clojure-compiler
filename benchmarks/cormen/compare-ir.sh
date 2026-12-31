#!/usr/bin/env bash
set -u

suite_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$suite_dir/../.." && pwd)"
runner="$suite_dir/run.sh"
# shellcheck source=benchmarks/build-config.sh
source "$suite_dir/../build-config.sh"
compiler="$repo_root/target/release/clojure-native"
control_compiler=""
candidate_compiler=""
analyzer_source="$repo_root/benchmarks/analyze-ir-ab.rs"
analyzer="$repo_root/target/benchmark-tools/analyze-ir-ab"
repetitions=7
scale=25
raw_path="$suite_dir/results/ir-ab-raw.csv"
report_path="$suite_dir/results/ir-ab-report.md"
chapter=""
control_ir_opt="none"
candidate_ir_opt="safe"
candidate_experiment="none"
opt_level="none"

# Prints the Portuguese usage text.
usage() {
  printf '%s\n' \
    "Uso: benchmarks/cormen/compare-ir.sh [opções]" \
    "" \
    "Compara dois perfis nativos, inclusive builds distintas do compilador." \
    "A ordem control/candidate é alternada para reduzir viés temporal." \
    "" \
    "  --repetitions N    Pares por caso (padrão: 7; mínimo do gate: 7)" \
    "  --scale N          Multiplicador da carga (padrão: 25)" \
    "  --chapter PREFIX   Restringe a um capítulo; não satisfaz o gate global" \
    "  --compiler PATH    Usa um compilador release específico" \
    "  --control-compiler PATH  Build de controle (padrão: --compiler)" \
    "  --candidate-compiler PATH  Build candidata (padrão: --compiler)" \
    "  --control-ir-opt M IR do controle: none ou safe (padrão: none)" \
    "  --candidate-ir-opt M IR candidata: none ou safe (padrão: safe)" \
    "  --candidate-experiment ID  Experimento candidato: none ou adr15" \
    "  --opt-level LEVEL  Cranelift dos dois lados: none, speed ou speed-and-size" \
    "                     (padrão: none, o gate primário)" \
    "  --raw PATH         CSV de amostras brutas" \
    "  --report PATH      Relatório Markdown agregado" \
    "  -h, --help         Mostra esta ajuda"
}

while (($# > 0)); do
  case "$1" in
    --repetitions)
      repetitions="${2:-}"
      shift 2
      ;;
    --scale)
      scale="${2:-}"
      shift 2
      ;;
    --chapter)
      chapter="${2:-}"
      shift 2
      ;;
    --compiler)
      compiler="${2:-}"
      shift 2
      ;;
    --control-compiler)
      control_compiler="${2:-}"
      shift 2
      ;;
    --candidate-compiler)
      candidate_compiler="${2:-}"
      shift 2
      ;;
    --control-ir-opt)
      control_ir_opt="${2:-}"
      shift 2
      ;;
    --candidate-ir-opt)
      candidate_ir_opt="${2:-}"
      shift 2
      ;;
    --candidate-experiment)
      candidate_experiment="${2:-}"
      shift 2
      ;;
    --opt-level)
      opt_level="${2:-}"
      shift 2
      ;;
    --raw)
      raw_path="${2:-}"
      shift 2
      ;;
    --report)
      report_path="${2:-}"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      printf 'Opção desconhecida: %s\n' "$1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ ! "$repetitions" =~ ^[1-9][0-9]*$ ]]; then
  printf 'Número de repetições inválido: %s\n' "$repetitions" >&2
  exit 2
fi
if [[ ! "$scale" =~ ^[1-9][0-9]*$ ]]; then
  printf 'Escala inválida: %s\n' "$scale" >&2
  exit 2
fi
case "$opt_level" in
  none|speed|speed-and-size) ;;
  *)
    printf 'Nível de otimização inválido: %s\n' "$opt_level" >&2
    exit 2
    ;;
esac
case "$control_ir_opt:$candidate_ir_opt:$candidate_experiment" in
  none:none:none|none:safe:none|safe:none:none|safe:safe:none|safe:safe:adr15) ;;
  *)
    printf 'Combinação de perfis IR inválida\n' >&2
    exit 2
    ;;
esac

if [[ ! -x "$compiler" ]]; then
  cargo build --manifest-path "$repo_root/Cargo.toml" --release \
    -p clojure-native-cli || exit 1
fi
control_compiler="${control_compiler:-$compiler}"
candidate_compiler="${candidate_compiler:-$compiler}"
for selected_compiler in "$control_compiler" "$candidate_compiler"; do
  if [[ ! -x "$selected_compiler" ]]; then
    printf 'Compilador não encontrado: %s\n' "$selected_compiler" >&2
    exit 2
  fi
done

mkdir -p "$(dirname "$analyzer")" "$(dirname "$raw_path")" "$(dirname "$report_path")"
rustc --edition=2021 -D warnings -O "$analyzer_source" -o "$analyzer" || exit 1
metadata_path="${raw_path%.csv}.metadata.txt"
control_label="--ir-opt $control_ir_opt --opt-level $opt_level"
candidate_label="--ir-opt $candidate_ir_opt --ir-experiment $candidate_experiment --opt-level $opt_level"

{
  printf 'schema=clojure-compiler-ir-ab-v1\n'
  git_state_lines "$repo_root"
  printf 'recorded_at_utc=%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf 'kernel=%s\n' "$(uname -srmo)"
  printf 'cpu=%s\n' "$(sed -n 's/^model name[[:space:]]*: //p' /proc/cpuinfo | head -n 1)"
  printf 'affinity=%s\n' "$(taskset -pc $$ 2>/dev/null | sed 's/^.*: //')"
  if compgen -G '/sys/devices/system/cpu/cpu*/cpufreq/scaling_governor' >/dev/null; then
    printf 'cpu_governor=%s\n' "$(
      head -n 1 /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor | head -n 1
    )"
  else
    printf 'cpu_governor=unavailable\n'
  fi
  printf 'rustc=%s\n' "$(rustc --version)"
  printf 'cc=%s\n' "$(cc --version | head -n 1)"
  printf 'cranelift_codegen=%s\n' "$(
    awk '/name = "cranelift-codegen"/{found=1; next}
         found && /version = /{gsub(/"/, "", $3); print $3; exit}' "$repo_root/Cargo.lock"
  )"
  # The compiler, its SHA-256 and its effective build configuration (#1474).
  build_config_lines control "$control_compiler" --ir-opt "$control_ir_opt" \
    --opt-level "$opt_level"
  candidate_flags=(--ir-opt "$candidate_ir_opt" --opt-level "$opt_level")
  if [[ "$candidate_experiment" != "none" ]]; then
    candidate_flags+=(--ir-experiment "$candidate_experiment")
  fi
  build_config_lines candidate "$candidate_compiler" "${candidate_flags[@]}"
  printf 'repetitions=%s\n' "$repetitions"
  printf 'scale=%s\n' "$scale"
  printf 'chapter=%s\n' "${chapter:-all}"
  printf 'control=%s\n' "$control_label"
  printf 'candidate=%s\n' "$candidate_label"
  # The request the analyzer checks against each side's effective build
  # configuration before anything is measured (#495).
  printf 'requested_opt_level=%s\n' "$opt_level"
  printf 'requested_control_ir_opt=%s\n' "$control_ir_opt"
  printf 'requested_candidate_ir_opt=%s\n' "$candidate_ir_opt"
  printf 'requested_candidate_ir_experiment=%s\n' "$candidate_experiment"
} > "$metadata_path"
"$analyzer" --check-metadata "$metadata_path" || exit 2

temporary="$(mktemp -d)"
# Removes the temporary directory on exit, only when it is under /tmp.
cleanup() {
  if [[ "$temporary" == /tmp/* ]]; then
    rm -rf -- "$temporary"
  fi
}
trap cleanup EXIT

printf '%s\n' \
  "benchmark,repetition,order,profile,wall_time_s,cpu_total_s,max_rss_kb,checksum,status" \
  > "$raw_path"

# Appends the rows of one run's CSV ($1) to the raw sample file, tagged with
# repetition ($2), order ($3) and profile ($4).
append_samples() {
  local csv="$1"
  local repetition="$2"
  local order="$3"
  local profile="$4"
  while IFS=, read -r benchmark _mode _scale _compile wall _user _system cpu \
    _cpu_percent rss checksum _expected status; do
    if [[ "$benchmark" == "benchmark" ]]; then
      continue
    fi
    printf '%s,%s,%s,%s,%s,%s,%s,%s,%s\n' \
      "$benchmark" "$repetition" "$order" "$profile" "$wall" "$cpu" \
      "$rss" "$checksum" "$status" >> "$raw_path"
  done < "$csv"
}

# Runs the suite once for a profile with its IR mode, experiment and compiler,
# then appends its samples; fails when the runner fails.
run_profile() {
  local profile="$1"
  local repetition="$2"
  local order="$3"
  local ir_opt="$4"
  local experiment="$5"
  local selected_compiler="$6"
  local csv="$temporary/$repetition-$order-$profile.csv"
  local -a arguments=(--compiler "$selected_compiler" --scale "$scale" --ir-opt "$ir_opt"
    --opt-level "$opt_level" --csv "$csv")
  if [[ "$experiment" != "none" ]]; then
    arguments+=(--ir-experiment "$experiment")
  fi
  if [[ -n "$chapter" ]]; then
    arguments+=(--chapter "$chapter")
  fi
  printf 'Repetição %s/%s, ordem %s: %s (IR %s, experimento %s, Cranelift %s)\n' \
    "$repetition" "$repetitions" "$order" "$profile" "$ir_opt" "$experiment" "$opt_level" >&2
  "$runner" "${arguments[@]}" >"$temporary/$repetition-$order-$profile.log" || return 1
  append_samples "$csv" "$repetition" "$order" "$profile"
}

for ((repetition = 1; repetition <= repetitions; repetition++)); do
  if ((repetition % 2 == 1)); then
    run_profile control "$repetition" 1 "$control_ir_opt" none "$control_compiler" || exit 1
    run_profile candidate "$repetition" 2 "$candidate_ir_opt" \
      "$candidate_experiment" "$candidate_compiler" || exit 1
  else
    run_profile candidate "$repetition" 1 "$candidate_ir_opt" \
      "$candidate_experiment" "$candidate_compiler" || exit 1
    run_profile control "$repetition" 2 "$control_ir_opt" none "$control_compiler" || exit 1
  fi
done

declare -a analyzer_args=(
  "$raw_path"
  "$report_path"
  "--repetitions"
  "$repetitions"
  "--scale"
  "$scale"
  "--control-profile"
  "control"
  "--candidate-profile"
  "candidate"
  "--control-label"
  "$control_label"
  "--candidate-label"
  "$candidate_label"
)
if [[ -n "$chapter" ]]; then
  analyzer_args+=("--partial")
fi
"$analyzer" "${analyzer_args[@]}"
