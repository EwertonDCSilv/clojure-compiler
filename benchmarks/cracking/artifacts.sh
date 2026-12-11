#!/usr/bin/env bash
# Retention of measured native executables for run.sh (#657).
#
# Sourced by run.sh, which serves the cracking, Cormen and Exercism suites. When
# CLJN_BENCHMARK_ARTIFACT_DIR is set, each executable is hashed after its build
# and before it runs, copied once into $dir/elf/<sha256> (identical bytes from
# other cases or rounds are deduplicated), and described by one row of
# $dir/manifest.tsv. Without that variable nothing is hashed or retained.
#
# CLJN_BENCHMARK_ARTIFACT_ROUND labels the rows (default `-`).
# CLJN_BENCHMARK_ARTIFACT_MAX_MB bounds $dir/elf (default 2048). A copy that would
# exceed it is not made and its row says `omitted-budget`; it never fails a case.
# A stored copy whose bytes no longer match its name fails the case instead.
# The store has no expiry of its own: it lives as long as its directory.

ARTIFACT_COLUMNS=(round suite benchmark mode scale opt_level ir_opt ir_experiment
  runtime_c_profile toolchain compiler_sha256 source_sha256 build_source_sha256
  elf_sha256 elf_bytes build_id retention command)
ARTIFACT_DEFAULT_MAX_MB=2048

artifact_dir="${CLJN_BENCHMARK_ARTIFACT_DIR:-}"
artifact_round="${CLJN_BENCHMARK_ARTIFACT_ROUND:--}"

# SHA-256 of file $1 in lowercase hex.
artifact_sha256() {
  sha256sum -- "$1" | cut -d' ' -f1
}

# GNU build ID of ELF $1, or `unavailable` when the linker emitted none.
artifact_build_id() {
  local id
  id="$(LC_ALL=C readelf -n -- "$1" 2>/dev/null | awk '/Build ID:/ { print $3; exit }')"
  printf '%s' "${id:-unavailable}"
}

# Prepares the store and the run-wide columns: $1 is the compiler, $2 the suite name,
# $3 the mode, $4 the scale, $5 the Cranelift level, $6 the IR mode, $7 the experiment.
# Returns 1 when the store cannot be created or the limit is invalid.
artifact_init() {
  local max_mb="${CLJN_BENCHMARK_ARTIFACT_MAX_MB:-$ARTIFACT_DEFAULT_MAX_MB}"
  if [[ ! "$max_mb" =~ ^[0-9]+$ ]]; then
    printf 'Limite de artefatos inválido: %s\n' "$max_mb" >&2
    return 1
  fi
  mkdir -p -- "$artifact_dir/elf" || return 1
  artifact_max_bytes=$((max_mb * 1024 * 1024))
  artifact_compiler_sha="$(artifact_sha256 "$1")" || return 1
  artifact_suite="$2"
  artifact_profile=("$3" "$4" "${5:-default}" "$6" "$7" "${CC:-cc} -O3")
  artifact_toolchain="$("${CC:-cc}" --version 2>/dev/null | head -n 1)"
  artifact_toolchain="${artifact_toolchain:-unknown}"
}

# Copies executable $1 with hash $2 into the store unless present or over budget.
# Prints retained, deduplicated or omitted-budget; returns 1 on a corrupt copy.
artifact_retain() {
  local store="$artifact_dir/elf/$2"
  if [[ -e "$store" ]]; then
    [[ "$(artifact_sha256 "$store")" == "$2" ]] || return 1
    printf 'deduplicated'
    return 0
  fi
  local size used
  size="$(stat -c %s -- "$1")"
  used="$(du -sb -- "$artifact_dir/elf" | cut -f1)"
  if ((used + size > artifact_max_bytes)); then
    printf 'omitted-budget'
    return 0
  fi
  cp -- "$1" "$store.partial.$$" && mv -- "$store.partial.$$" "$store" || return 1
  [[ "$(artifact_sha256 "$store")" == "$2" ]] || return 1
  printf 'retained'
}

# Appends one tab-separated manifest row made of the arguments, writing the
# header first when the manifest is new.
artifact_record() {
  local manifest="$artifact_dir/manifest.tsv"
  if [[ ! -s "$manifest" ]]; then
    (IFS=$'\t'; printf '%s\n' "${ARTIFACT_COLUMNS[*]}") > "$manifest"
  fi
  (IFS=$'\t'; printf '%s\n' "$*") >> "$manifest"
}

# Retains executable $2 of benchmark $1 built from $3 (scaled input $4) by the
# command in the remaining arguments, before it runs. Returns 1 on failure.
artifact_capture() (
  if [[ ${CLJN_BENCHMARK_ARTIFACT_LOCK:-0} == 1 ]]; then
    exec 9>"$artifact_dir/.lock" || return 1
    flock -x 9 || return 1
  fi
  local benchmark=$1 executable=$2 source=$3 build_source=$4
  shift 4
  local sha retention
  sha="$(artifact_sha256 "$executable")" || return 1
  retention="$(artifact_retain "$executable" "$sha")" || return 1
  artifact_record "$artifact_round" "$artifact_suite" "$benchmark" "${artifact_profile[@]:0:2}" \
    "${artifact_profile[@]:2:3}" "${artifact_profile[5]}" "$artifact_toolchain" \
    "$artifact_compiler_sha" "$(artifact_sha256 "$source")" "$(artifact_sha256 "$build_source")" \
    "$sha" "$(stat -c %s -- "$executable")" "$(artifact_build_id "$executable")" "$retention" \
    "${*//$'\t'/ }"
)
