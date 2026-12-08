#!/usr/bin/env bash
# Opt-in gate of the generic JVM bridge (ADR-0024, #459). Needs a JDK: javac,
# the JNI headers and libjvm. The default test suite never runs these tests,
# because native verification must not require Java.
#
# 1. Compiles the bridge fragment's C unit harness with the strict lint flags
#    and runs it.
# 2. Runs the ignored E2E tests of clojure-native-cli/tests/jvm_bridge.rs.
set -euo pipefail

repository="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
c_compiler="${CC:-cc}"

if [[ -z "${JAVA_HOME:-}" ]]; then
  javac_path="$(command -v javac || true)"
  if [[ -z "${javac_path}" ]]; then
    printf 'test-jvm-bridge: JDK não encontrado (defina JAVA_HOME)\n' >&2
    exit 1
  fi
  JAVA_HOME="$(dirname "$(dirname "$(readlink -f "${javac_path}")")")"
fi
export JAVA_HOME

cd "${repository}"
scratch="$(mktemp -d)"
trap 'rm -rf "${scratch}"' EXIT

"${c_compiler}" -std=c11 -Wall -Wextra -Werror -Wshadow -Wstrict-prototypes \
  -Wformat=2 -Wundef -Wwrite-strings -Wcast-align -Wpointer-arith \
  -Wno-misleading-indentation \
  -I"${JAVA_HOME}/include" -I"${JAVA_HOME}/include/linux" \
  src/compiler/clojure-codegen/tests/c/jvm_bridge_unit.c \
  -o "${scratch}/jvm_bridge_unit" -ldl -lm
"${scratch}/jvm_bridge_unit"

cargo test -p clojure-native-cli --test jvm_bridge -- --ignored
