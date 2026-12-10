#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fixture_root="$(mktemp -d)"
trap 'rm -rf "$fixture_root"' EXIT

report="$fixture_root/report.json"
baseline="$fixture_root/baseline.json"

cat >"$report" <<'EOF'
{
  "data": [{"files": [
    {"filename": "/workspace/src/compiler/clojure-reader/src/lib.rs", "summary": {"lines": {"count": 10, "covered": 9}, "functions": {"count": 4, "covered": 3}, "regions": {"count": 12, "covered": 10}}, "segments": [[10,1,1,true,true,false], [11,1,0,true,true,false]]},
    {"filename": "/workspace/src/compiler/clojure-reader/src/token.rs", "summary": {"lines": {"count": 5, "covered": 5}, "functions": {"count": 2, "covered": 2}, "regions": {"count": 5, "covered": 5}}, "segments": [[4,1,1,true,true,false]]}
  ]}]
}
EOF

cat >"$baseline" <<'EOF'
{
  "version": 1,
  "crates": {
    "clojure-reader": {"lines": 90, "functions": 75, "regions": 83}
  },
  "modules": {
    "src/compiler/clojure-reader/src/lib.rs": {"lines": 90, "functions": 75, "regions": 83}
  }
}
EOF

summary="$fixture_root/summary.json"
"$repo_root/scripts/coverage-report.sh" summarize \
  --report "$report" --baseline "$baseline" --output "$summary"

jq -e '.crates["clojure-reader"].lines == 93.33' "$summary" >/dev/null
jq -e '.modules["src/compiler/clojure-reader/src/lib.rs"].functions == 75' "$summary" >/dev/null

cat >"$baseline" <<'EOF'
{"version":1,"crates":{"clojure-reader":{"lines":94,"functions":75,"regions":83}},"modules":{}}
EOF
if "$repo_root/scripts/coverage-report.sh" check-ratchet \
  --report "$report" --baseline "$baseline" >"$fixture_root/ratchet.stderr" 2>&1; then
  echo "expected the crate coverage ratchet to reject a regression" >&2
  exit 1
fi
rg -q 'crate clojure-reader lines' "$fixture_root/ratchet.stderr"

cat >"$baseline" <<'EOF'
{"version":1,"crates":{},"modules":{},"groups":{"reader":{"paths":["src/compiler/clojure-reader/src/lib.rs","src/compiler/clojure-reader/src/token.rs"],"lines":94,"functions":75,"regions":83}}}
EOF
if "$repo_root/scripts/coverage-report.sh" check-ratchet \
  --report "$report" --baseline "$baseline" >"$fixture_root/group.stderr" 2>&1; then
  echo "expected weighted group coverage to reject 93.33% below 94%" >&2
  exit 1
fi
rg -q 'group reader lines: 93.33% < baseline 94%' "$fixture_root/group.stderr"

jq '.groups.reader.lines = 93' "$baseline" >"$fixture_root/passing.json"
"$repo_root/scripts/coverage-report.sh" check-ratchet \
  --report "$report" --baseline "$fixture_root/passing.json"
"$repo_root/scripts/coverage-report.sh" summarize \
  --report "$report" --baseline "$fixture_root/passing.json" --output "$summary"
jq -e '.groups.reader.lines == 93.33 and .groups.reader.functions == 83.33' "$summary" >/dev/null

jq '.groups.reader.paths += ["src/compiler/clojure-reader/src/missing.rs"]' \
  "$fixture_root/passing.json" >"$fixture_root/missing.json"
if "$repo_root/scripts/coverage-report.sh" check-ratchet \
  --report "$report" --baseline "$fixture_root/missing.json" >"$fixture_root/missing.stderr" 2>&1; then
  echo "expected a missing member of a coverage group to fail" >&2
  exit 1
fi
rg -q 'group reader missing coverage: src/compiler/clojure-reader/src/missing.rs' "$fixture_root/missing.stderr"
