#!/usr/bin/env bash
# Tests benchmarks/cracking/compare-clojure.sh --jvm-reference with a fake suite,
# native runner and java: a case found in the reference CSV reuses its JVM
# columns without starting Java, its checksum is still compared with the native
# one, and a case absent from the reference is measured on the JVM.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
compare="${repo_root}/benchmarks/cracking/compare-clojure.sh"
fixture="$(mktemp -d)"
trap 'rm -rf "${fixture}"' EXIT
suite="${fixture}/suite"
bin="${fixture}/bin"
mkdir -p "${suite}" "${bin}"
export JAVA_LOG="${fixture}/java-calls"
: >"${JAVA_LOG}"

for name in a b; do
  printf '(ns bench.%s)\n(defn -main [] (println 42))\n(-main)\n' "${name}" >"${suite}/${name}.clj"
done
# The native runner writes one OK row per case with checksum 42.
cat >"${suite}/run.sh" <<'EOF'
#!/usr/bin/env bash
while (($#)); do case "$1" in --csv) csv=$2; shift 2;; *) shift;; esac; done
{
  printf 'benchmark,mode,scale,compile_ms,wall,user,system,cpu,cpu_percent,rss,checksum,expected,status\n'
  printf 'a.clj,extreme,1,100,0.5,0.4,0.1,0.5,99%%,2000,42,42,OK\n'
  printf 'b.clj,extreme,1,100,0.5,0.4,0.1,0.5,99%%,2000,42,42,OK\n'
} >"${csv}"
EOF
chmod +x "${suite}/run.sh"
# A fake java: version query, AOT compile and a run that prints the checksum.
cat >"${bin}/java" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"${JAVA_LOG}"
case "$*" in
  *"clojure-version"*) printf '1.12.5' ;;
  *clojure.lang.Compile*) ;;
  *clojure.main*) printf '42\n' ;;
esac
EOF
chmod +x "${bin}/java"

header="$(sed -n 's/^header="\(.*\)"$/\1/p' "${compare}")"
# Write reference CSV $1 whose JVM row for a.clj has checksum $2.
reference() {
  printf '%s\n' "${header}" >"$1"
  printf 'a.clj,1,9,0.1,0,0,0.1,1%%,9,1.12.4,777,3.5,3.0,0.5,3.5,101%%,90000,42,%s,,,,OK\n' "$2" >>"$1"
}

# Run the comparison on the fake suite with reference CSV $1 into CSV $2.
run_compare() {
  PATH="${bin}:/usr/bin:/bin" CLJN_BENCHMARK_SUITE_DIR="${suite}" \
    "${compare}" --scale 1 --clojure-classpath fake.jar --jvm-reference "$1" --csv "$2" >/dev/null
}

fail() { printf 'compare-clojure-jvm-reference: %s\n' "$1" >&2; exit 1; }

reference "${fixture}/reference.csv" 42
run_compare "${fixture}/reference.csv" "${fixture}/out.csv" || fail "comparação falhou"
row_a="$(grep '^a.clj,' "${fixture}/out.csv")"
[[ "$(cut -d, -f10-17 <<<"${row_a}")" == "1.12.4,777,3.5,3.0,0.5,3.5,101%,90000" ]] ||
  fail "a.clj não reutilizou as colunas da JVM: ${row_a}"
[[ "$(cut -d, -f20,23 <<<"${row_a}")" == "7.000,OK" ]] || fail "razão ou status de a.clj: ${row_a}"
[[ "$(grep -c '^b.clj,.*,OK$' "${fixture}/out.csv")" == 1 ]] || fail "b.clj não foi medido"
grep -q 'bench.a' "${JAVA_LOG}" && fail "a JVM executou a.clj, que estava na referência"
grep -q 'bench.b' "${JAVA_LOG}" || fail "a JVM não mediu b.clj, ausente da referência"

# A reused JVM checksum that differs from the native one fails the comparison.
reference "${fixture}/mismatch.csv" 41
if run_compare "${fixture}/mismatch.csv" "${fixture}/mismatch-out.csv" 2>/dev/null; then
  fail "checksum divergente da referência deveria falhar"
fi
grep -q '^a.clj,.*,CLOJURE_CHECKSUM_MISMATCH$' "${fixture}/mismatch-out.csv" ||
  fail "a.clj deveria registrar CLOJURE_CHECKSUM_MISMATCH"

# Without any case to measure, Java is not started at all, not even for its version.
: >"${JAVA_LOG}"
sed -i '/b\.clj,extreme/d' "${suite}/run.sh"
run_compare "${fixture}/reference.csv" "${fixture}/no-java.csv" ||
  fail "referência completa falhou"
[[ ! -s "${JAVA_LOG}" ]] || fail "referência completa iniciou a JVM: $(head -1 "${JAVA_LOG}")"
[[ "$(grep -c '^a.clj,.*,OK$' "${fixture}/no-java.csv")" == 1 ]] || fail "a.clj ausente sem java"
printf '%s\n' 'compare-clojure-jvm-reference: ok'
