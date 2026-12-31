#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
runner="$repo_root/benchmarks/cormen/compare-ir.sh"
work="$(mktemp -d /tmp/cormen-build-gate.XXXXXX)"
# Removes the scratch directory on exit, only when it is under /tmp.
cleanup() {
  if [[ "$work" == /tmp/* ]]; then
    rm -rf -- "$work"
  fi
}
trap cleanup EXIT

# Writes a fake compiler at $1 whose effective build configuration reports
# opt_level $2 and ir_pipeline $3, whatever flags it receives; any other
# command fails, so a comparison that passes the manifest check stops there.
fake_compiler() {
  local path="$1" opt_level="$2" pipeline="$3"
  cat > "$path" <<EOF
#!/usr/bin/env bash
if [[ "\${1:-}" == build && "\${2:-}" == --print-build-config ]]; then
  ir_opt=none
  experiment=none
  while ((\$# > 0)); do
    case "\$1" in
      --ir-opt) ir_opt="\$2"; shift 2 ;;
      --ir-experiment) experiment="\$2"; shift 2 ;;
      *) shift ;;
    esac
  done
  printf 'ir_pipeline=%s\nir_opt=%s\nir_experiment=%s\nopt_level=%s\n' \
    "$pipeline" "\$ir_opt" "\$experiment" "$opt_level"
  printf 'jvm_interop=false\njdk_emulation=enabled\n'
  exit 0
fi
exit 1
EOF
  chmod +x "$path"
}

# Runs the comparison with the arguments "$@" and expects it to fail with a
# message matching the first argument.
expect_refusal() {
  local pattern="$1"
  shift
  if "$runner" --raw "$work/raw.csv" --report "$work/report.md" "$@" \
    > "$work/out.txt" 2>&1; then
    echo "expected the comparison to be refused: $*" >&2
    exit 1
  fi
  if ! rg -q -- "$pattern" "$work/out.txt"; then
    echo "expected '$pattern' in the refusal of: $*" >&2
    cat "$work/out.txt" >&2
    exit 1
  fi
}

"$runner" --help | rg -q -- '--control-compiler PATH'
"$runner" --help | rg -q -- '--opt-level LEVEL'
expect_refusal 'Compilador não encontrado: /missing/compiler' \
  --compiler /bin/true --candidate-compiler /missing/compiler
expect_refusal 'Nível de otimização inválido: fast' --compiler /bin/true --opt-level fast

fake_compiler "$work/ignores-opt-level" none direct
fake_compiler "$work/speed" speed direct
fake_compiler "$work/integral" speed integral
expect_refusal 'controle: opt_level efetivo none, pedido speed' \
  --compiler "$work/ignores-opt-level" --opt-level speed
expect_refusal 'ir_pipeline diverge entre controle \(direct\) e candidato \(integral\)' \
  --control-compiler "$work/speed" --candidate-compiler "$work/integral" \
  --compiler "$work/speed" --opt-level speed
grep -qx 'requested_opt_level=speed' "$work/raw.metadata.txt"
grep -qx 'control=--ir-opt none --opt-level speed' "$work/raw.metadata.txt"
