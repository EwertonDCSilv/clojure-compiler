#!/usr/bin/env bash
# libFuzzer harness for the runtime EDN reader behind read-string (#89).
#
# Usage: scripts/fuzz-runtime-reader.sh [max_total_time_seconds]
# Requires clang with libFuzzer; without it the run is skipped. The harness runs
# under ASan and UBSan from a fresh seed corpus in a temporary directory. Set
# FUZZ_DETECT_LEAKS=1 to enable LeakSanitizer. A single input that runs longer
# than 10 seconds is reported as a hang. New-function symbolization is off
# (-print_funcs=0) because it can stall without llvm-symbolizer.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

cc="${CLANG:-clang}"
if ! "$cc" --version >/dev/null 2>&1; then
  printf 'clang indisponível; pulando o fuzzing do leitor do runtime\n' >&2
  exit 0
fi

max_time="${1:-30}"
src="src/compiler/clojure-codegen/tests/fuzz/edn_read_fuzz.c"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
corpus="$work/corpus"
mkdir -p "$corpus"

# Seeds cover every form the runtime reader accepts and its trivia.
printf '[1 -2 :k "s\\n" \\a \\u00e9 nil true]' >"$corpus/seed-vector"
printf '{:a (1 2) :b #{3}}' >"$corpus/seed-map"
printf '#:a{:x 1 :_ 2 :_/y 3 :b/z #:c{}}' >"$corpus/seed-namespaced-map"
printf ';c\r\xe3\x80\x80[\xe2\x80\x83:x\xc2\xa0y]' >"$corpus/seed-unicode-trivia"

"$cc" -std=c11 -g -O1 -fsanitize=fuzzer,address,undefined -fno-omit-frame-pointer \
  -I "src/compiler/clojure-codegen" "$src" -o "$work/edn_reader_fuzz" -lm

leaks="${FUZZ_DETECT_LEAKS:-0}"
ASAN_OPTIONS="${ASAN_OPTIONS:-detect_leaks=${leaks}}" \
  "$work/edn_reader_fuzz" -max_total_time="$max_time" -timeout=10 -print_funcs=0 \
  -print_final_stats=1 "$corpus"
