#!/usr/bin/env bash
# Shared by run.sh and compare.sh (#1158, #1159): paths, the program
# selection and the SBCL build. Callers set ONLY and WORK before use.

# perf prints decimals in the locale; a comma would split its CSV fields.
export LC_ALL=C

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SUITE="$ROOT/benchmarks/lisp"
IMAGE="cljn-lisp-bench-sbcl:2.2.9"

# Prints `name has_c` for every selected program of programs.tsv.
programs() {
  grep -v '^#' "$SUITE/programs.tsv" | while IFS=$'\t' read -r name has_c _; do
    if [[ -z "$ONLY" || ",$ONLY," == *",$name,"* ]]; then
      echo "$name $has_c"
    fi
  done
}

# Builds the SBCL executables of programs "$@" into $WORK/sbcl.
build_sbcl() {
  docker build -q -t "$IMAGE" "$SUITE/sbcl" >/dev/null
  mkdir -p "$WORK/sbcl"
  docker run --rm --user "$(id -u):$(id -g)" \
    -v "$SUITE/cl:/src:ro" -v "$SUITE/sbcl/build.sh:/build.sh:ro" -v "$WORK/sbcl:/out" \
    "$IMAGE" bash /build.sh "$@"
}

# Prints the names of the selected programs, one per line.
program_names() {
  programs | cut -d' ' -f1
}
