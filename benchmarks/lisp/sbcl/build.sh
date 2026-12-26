#!/usr/bin/env bash
# Runs inside the lisp-bench SBCL image: saves one executable per variant
# (`benches`, `typed`) and program into /out, each printing the program's
# result as the other versions print it.
set -euo pipefail
for variant in benches typed; do
  for name in "$@"; do
    fn="b-$name"
    sbcl --noinform --non-interactive --load "/src/$variant.lisp" \
      --eval "(sb-ext:save-lisp-and-die \"/out/sbcl-$variant-$name\" :executable t :toplevel (lambda () (let ((v ($fn))) (when v (format t \"~D~%\" v))) (finish-output) (sb-ext:exit)))" \
      >/dev/null
  done
done
