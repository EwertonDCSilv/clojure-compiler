#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ -n "${CLJ_KONDO_BIN:-}" ]]; then
  clj_kondo="${CLJ_KONDO_BIN}"
elif command -v clj-kondo >/dev/null 2>&1; then
  clj_kondo="$(command -v clj-kondo)"
else
  clj_kondo="$("${repo_root}/scripts/install-clj-kondo.sh")"
fi

if [[ ! -x "${clj_kondo}" ]]; then
  printf 'clj-kondo executable not found: %s\n' "${clj_kondo}" >&2
  exit 1
fi

# Runs clj-kondo on the given paths with the repository configuration, failing
# on warnings.
lint_scope() {
  "${clj_kondo}" \
    --lint "$@" \
    --cache false \
    --config-dir "${repo_root}/.clj-kondo" \
    --fail-level warning
}

cd "${repo_root}"

# The two bootstrap cores intentionally define the same clojure.core vars with
# different supported arities. Isolated runs prevent one implementation from
# contaminating the other's analysis.
lint_scope src/compiler/clojure-interp/src/core.clj
lint_scope src/compiler/clojure-native-cli/src/core_compiled.clj

# The Protobuf example ships JVM stand-ins for the native cljn.* namespaces so
# the same server.clj runs on both runtimes. Lint them in isolation; analysing
# them with the other examples would shadow the compiler's own cljn.* API.
jvm_adapters=examples/protobuffer/jvm
mapfile -t example_sources < <(
  find examples -path "${jvm_adapters}" -prune -o -type f \
    \( -name '*.clj' -o -name '*.cljc' -o -name '*.edn' \) -print | LC_ALL=C sort
)
lint_scope "${jvm_adapters}"

# The compatibility-analysis shim defines its own clojure.test; lint it alone so
# it neither shadows nor is shadowed by the real namespace.
lint_scope scripts/compat_analysis/assets/shim

# Conformance case inputs include deliberate syntax errors and expected failures.
# Only the maintained JVM oracle belongs in the lint gate.
lint_scope \
  scripts/reader-resolution-export.clj \
  scripts/compat_analysis/data/export-core-vars.clj \
  "${example_sources[@]}" \
  benchmarks/cracking \
  benchmarks/cormen \
  tests/conformance/oracle/runner.clj \
  src/compiler/clojure-reader/tests/fixtures/context/oracle.clj \
  src/compiler/clojure-reader/tests/fixtures/auto_keywords/oracle.clj \
  src/compiler/clojure-reader/tests/fixtures/syntax_quote/oracle.clj \
  src/compiler/clojure-reader/tests/fixtures/regex/oracle.clj

# The pinned Exercism reference solution for two-fer intentionally names its
# parameter `name`. Preserve the external source and scope that one upstream
# shadowing convention away without weakening the project's own Clojure lint.
"${clj_kondo}" \
  --lint benchmarks/exercism/01-practice \
  --cache false \
  --config-dir "${repo_root}/.clj-kondo" \
  --config '{:linters {:shadowed-var {:level :off}}}' \
  --fail-level warning
