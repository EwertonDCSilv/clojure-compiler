#!/usr/bin/env bash
# Builds the conformance runner and runs one of its commands.
#
# `verify` and `parity-baseline` run in parallel processes: the suite is split
# into shards (`--shard K/N`, by a hash of the case id), one runner process
# per shard with one worker each, and their results are joined here. Every
# build is single-threaded, so the processes, not threads, use the cores.
#
# Environment:
#   CONFORMANCE_PROCS       number of processes; default: the cores, bounded
#                           by the memory limit (see default_processes)
#   CONFORMANCE_PROCESS_MB  memory budget of one process, default 1280
#   CONFORMANCE_MEMORY_MAX  memory limit of the whole run when the current
#                           cgroup has none, default 16G; `none` disables it
#
# Without a memory limit, the script runs itself again inside a systemd user
# scope with that MemoryMax and no swap, so a run that exhausts its memory is
# stopped by the kernel instead of freezing the host. Where no systemd user
# session exists (CI containers), it runs without one.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repository="$(cd -- "$script_dir/.." && pwd)"
command="${1:-verify}"
runner="$repository/target/release/clojure-conformance"

cd "$repository"

# The memory limit of the current cgroup in bytes, or `max` when it has none.
cgroup_memory_max() {
  local path
  path="/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup 2>/dev/null | head -n 1)/memory.max"
  if [ -r "$path" ]; then cat "$path"; else echo max; fi
}

# Runs this script again inside a memory-limited systemd scope, when the
# current cgroup has no limit and a user scope can be started.
enter_memory_scope() {
  local limit="${CONFORMANCE_MEMORY_MAX:-16G}"
  if [ "$limit" = none ] || [ -n "${CONFORMANCE_SCOPED:-}" ] || [ "$(cgroup_memory_max)" != max ]; then
    return 0
  fi
  if command -v systemd-run >/dev/null 2>&1 &&
    systemd-run --user --scope -q true >/dev/null 2>&1; then
    exec systemd-run --user --scope -q -p "MemoryMax=$limit" -p MemorySwapMax=0 \
      --setenv=CONFORMANCE_SCOPED=1 "$script_dir/$(basename -- "$0")" "$@"
  fi
}

# The default process count: the cores, at most one process per
# CONFORMANCE_PROCESS_MB of the cgroup limit, or of the available memory.
default_processes() {
  local cores budget_mb memory_mb limit
  cores="$(nproc)"
  budget_mb="${CONFORMANCE_PROCESS_MB:-1280}"
  limit="$(cgroup_memory_max)"
  if [ "$limit" = max ]; then
    memory_mb="$(awk '/^MemAvailable:/ { print int($2 / 1024) }' /proc/meminfo)"
  else
    memory_mb=$((limit / 1048576))
  fi
  local by_memory=$((memory_mb / budget_mb))
  local count=$((cores < by_memory ? cores : by_memory))
  echo $((count < 1 ? 1 : count))
}

# The value of option `$1` among the remaining arguments, or `$2`.
option_value() {
  local name="$1" fallback="$2"
  shift 2
  while [ "$#" -gt 1 ]; do
    if [ "$1" = "$name" ]; then fallback="$2"; fi
    shift
  done
  echo "$fallback"
}

# Whether the arguments already select a shard.
has_shard() {
  local argument
  for argument in "$@"; do
    if [ "$argument" = --shard ]; then return 0; fi
  done
  return 1
}

# Starts one runner per shard in the background, with the given arguments;
# each writes its output and reports below `$shards/<k>/`.
start_shards() {
  local shards="$1" count="$2"
  shift 2
  local index
  for ((index = 0; index < count; index++)); do
    mkdir -p "$shards/$index"
    "$runner" "$@" --shard "$index/$count" --jobs 1 \
      --report-directory "$shards/$index" >"$shards/$index/output.txt" 2>&1 &
  done
}

# Waits for every shard; fails when any shard failed.
wait_shards() {
  local status=0 pid
  for pid in $(jobs -p); do
    wait "$pid" || status=1
  done
  return "$status"
}

# Prints each shard's lines except its summary line.
print_shard_lines() {
  local shards="$1"
  grep -hv -E '^(PASS|FAIL): ' "$shards"/*/output.txt || true
}

# Adds the counters of the shards' `verify` summary lines into one line.
join_verify_summary() {
  local shards="$1" verdict="$2" elapsed_ms="$3"
  grep -h -E '^(PASS|FAIL): [0-9]+ active' "$shards"/*/output.txt |
    awk -v verdict="$verdict" -v ms="$elapsed_ms" '{
      gsub(/[,;()]/, " ")
      active += $2; xfail += $4; pending += $6; passed += $8
      expected += $10; skipped += $13; failed += $15; unexpected += $17
    } END {
      printf "%s: %d active, %d xfail, %d pending; %d passed, %d expected failures, %d skipped, %d failed, %d unexpected passes (%d ms)\n",
        verdict, active, xfail, pending, passed, expected, skipped, failed, unexpected, ms
    }'
}

# Adds the class counts of the shards' baseline summary lines into one line.
join_baseline_summary() {
  local shards="$1" verdict="$2"
  grep -h -E '^(PASS|FAIL): parity/baseline.tsv:' "$shards"/*/output.txt |
    sed -E 's/^(PASS|FAIL): parity\/baseline.tsv: //' | tr ',' '\n' |
    awk -v verdict="$verdict" '
      NF == 2 { if (!($2 in count)) order[++n] = $2; count[$2] += $1 }
      END {
        line = ""
        for (i = 1; i <= n; i++) line = line (i > 1 ? ", " : "") count[order[i]] " " order[i]
        printf "%s: parity/baseline.tsv: %s\n", verdict, line
      }'
}

# Joins the measured rows of every shard into the committed baseline: the
# header once (the comment lines and the column line `id<TAB>class...`), then
# the rows sorted by case id, as the runner writes them.
join_baseline_rows() {
  local shards="$1" target="$2" header shard
  header="$(grep -n -m 1 $'^id\t' "$shards/0/parity-baseline.tsv" | cut -d: -f1)"
  {
    head -n "$header" "$shards/0/parity-baseline.tsv"
    for shard in "$shards"/*/parity-baseline.tsv; do
      tail -n +"$((header + 1))" "$shard"
    done | LC_ALL=C sort -t $'\t' -k1,1
  } >"$target"
}

# Runs `verify` or `parity-baseline` in `count` shard processes.
run_parallel() {
  local count="$1"
  shift
  local reports root shards started status=0
  reports="$(option_value --report-directory "$repository/target/conformance" "$@")"
  root="$(option_value --root "$repository/tests/conformance" "$@")"
  shards="$reports/shards"
  rm -rf "$shards"
  started="$(date +%s%N)"
  start_shards "$shards" "$count" "$@"
  wait_shards || status=1
  local elapsed_ms=$((($(date +%s%N) - started) / 1000000))
  local verdict=PASS
  if [ "$status" -ne 0 ]; then verdict=FAIL; fi
  print_shard_lines "$shards"
  if [ "$command" = verify ]; then
    join_verify_summary "$shards" "$verdict" "$elapsed_ms"
  else
    if [ "$status" -eq 0 ] && [ "${2:-}" = --write ]; then
      join_baseline_rows "$shards" "$root/parity/baseline.tsv"
    fi
    join_baseline_summary "$shards" "$verdict"
  fi
  echo "conformance: $count processes; reports in $shards/<k>/" >&2
  return "$status"
}

case "$command" in
  verify | parity-baseline)
    enter_memory_scope "$@"
    CARGO_NET_OFFLINE=true cargo build --release --locked \
      -p clojure-native-cli \
      -p clojure-test-support
    ;;
  list | oracle | reader-coverage | parity-report | help | -h | --help)
    cargo build --release --locked -p clojure-test-support
    ;;
  *)
    echo "unknown conformance command: $command" >&2
    echo "use: verify, list, reader-coverage, parity-baseline, parity-report, oracle --check, or oracle --bless" >&2
    exit 2
    ;;
esac

# The bootstrap interpreter has no lazy sequences (#1198), so a case it runs
# can grow without bound: the baseline limits every process it starts to a
# 4 GiB address space. The limit is set after the build, which needs more.
if [ "$command" = parity-baseline ]; then
  ulimit -v 4194304
fi

if [ "$command" = verify ] || [ "$command" = parity-baseline ]; then
  processes="${CONFORMANCE_PROCS:-$(default_processes)}"
  if [ "$processes" -gt 1 ] && ! has_shard "$@"; then
    run_parallel "$processes" "$@"
    exit
  fi
fi

exec "$runner" "$@"
