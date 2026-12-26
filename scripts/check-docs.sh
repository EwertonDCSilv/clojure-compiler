#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repository="$(cd -- "$script_dir/.." && pwd)"

cd "$repository"

echo "Checking changelog contract..."
if [[ ! -s CHANGELOG.md ]]; then
  echo "missing CHANGELOG.md" >&2
  exit 1
fi
if ! grep -Fq '## [Unreleased]' CHANGELOG.md; then
  echo "CHANGELOG.md does not contain an Unreleased section" >&2
  exit 1
fi

echo "Checking controlled-state evidence..."
state_evidence="specs/CONTROLLED_STATE_SPEC.md"
state_evidence_rows="$(awk '
  /^\| Observable contract \| Evidence \|$/ { current = 1; getline; next }
  current && /^\|/ { print; next }
  current { exit }
' "$state_evidence")"
if [[ -z "$state_evidence_rows" ]]; then
  echo "missing controlled-state evidence table: $state_evidence" >&2
  exit 1
fi
while IFS= read -r evidence_row; do
  active_fixture=false
  while IFS= read -r case_path; do
    if [[ ! -f "specs/$case_path" ]]; then
      echo "missing controlled-state fixture: $case_path" >&2
      exit 1
    fi
    if grep -Fxq 'status = "active"' "specs/$case_path"; then
      active_fixture=true
    fi
  done < <(awk '{
    while (match($0, /\.\.\/tests\/conformance\/[^)]+\/case\.toml/)) {
      print substr($0, RSTART, RLENGTH)
      $0 = substr($0, RSTART + RLENGTH)
    }
  }' <<< "$evidence_row")
  if [[ "$active_fixture" != true ]]; then
    echo "missing active evidence in $state_evidence: $evidence_row" >&2
    exit 1
  fi
done <<< "$state_evidence_rows"

echo "Checking AI contributor instructions..."
for required_rule in \
  AGENTS.md \
  CLAUDE.md \
  .cursor/rules/compiler-documentation-and-tdd.mdc \
  .github/copilot-instructions.md \
  .claude/rules/rust-code.md \
  .claude/rules/clojure-code.md \
  .claude/rules/c-code.md \
  .claude/skills/compiler-documentation/references/DOCUMENTATION_STYLE.md \
  .claude/skills/compiler-tdd/references/TDD_WORKFLOW.md; do
  if [[ ! -s "${required_rule}" ]]; then
    echo "missing AI contributor rule: ${required_rule}" >&2
    exit 1
  fi
done

for adapter in \
  CLAUDE.md \
  .cursor/rules/compiler-documentation-and-tdd.mdc \
  .github/copilot-instructions.md; do
  if ! grep -Fq "AGENTS.md" "${adapter}"; then
    echo "AI adapter does not reference AGENTS.md: ${adapter}" >&2
    exit 1
  fi
done

for policy in \
  .claude/skills/compiler-documentation/references/DOCUMENTATION_STYLE.md \
  .claude/skills/compiler-tdd/references/TDD_WORKFLOW.md; do
  if ! grep -Fq "${policy}" AGENTS.md; then
    echo "AGENTS.md does not reference mandatory policy: ${policy}" >&2
    exit 1
  fi
done

for feature_policy in \
  "feature/<issue-number>-<semantic-description>" \
  "clojure-compiler Roadmap" \
  "make agent-feature-guard ISSUE=<issue-number>" \
  "at most 8" \
  "pull request from the feature branch to"; do
  if ! grep -Fq "${feature_policy}" AGENTS.md; then
    echo "AGENTS.md does not contain mandatory feature workflow: ${feature_policy}" >&2
    exit 1
  fi
done

for guard_file in \
  scripts/check-agent-story-points.sh \
  tests/scripts/check-agent-story-points.sh \
  tests/scripts/fixtures/gh; do
  if [[ ! -x "${guard_file}" ]]; then
    echo "missing executable agent story-point guard file: ${guard_file}" >&2
    exit 1
  fi
done

echo "Checking Rust module documentation..."
# Capture discovery status; process substitution otherwise hides tool failures.
rust_sources="$(rg --files src/compiler -g '*.rs' | sort)"
module_failures=0
while IFS= read -r source; do
  if ! awk '
    /^[[:space:]]*$/ { next }
    /^#!\[/ { next }
    /^\/\/!/ { found = 1; exit }
    { exit 1 }
    END { if (!found) exit 1 }
  ' "$source"; then
    echo "missing //! module documentation: $source" >&2
    module_failures=1
  fi
done <<< "$rust_sources"
if ((module_failures != 0)); then
  exit 1
fi

echo "Checking C subsystem and ABI contracts..."
c_sources="$(
  {
    printf '%s\n' src/compiler/clojure-codegen/runtime.c
    rg --files src/compiler/clojure-codegen/runtime -g '*.c'
  } | sort
)"
c_header_failures=0
while IFS= read -r source; do
  if ! awk '
    /^[[:space:]]*$/ { next }
    /^\/\*/ { found = 1; exit }
    { exit 1 }
    END { if (!found) exit 1 }
  ' "$source"; then
    echo "missing C subsystem header: $source" >&2
    c_header_failures=1
  fi
done <<< "$c_sources"
if ((c_header_failures != 0)); then
  exit 1
fi

perl -0777 -e '
  my $failed = 0;
  for my $file (@ARGV) {
    open my $handle, "<", $file or die "cannot read $file: $!\n";
    local $/;
    my $source = <$handle>;
    while ($source =~ /^(?:[A-Za-z_][A-Za-z0-9_]*[ \t]+)+(?:\*?[ \t]*)?(cljn_[A-Za-z0-9_]+)[ \t]*\([^;{}]*?\)[ \t]*\{/mg) {
      my ($name, $start) = ($1, $-[0]);
      my $prefix = substr($source, 0, $start);
      if ($prefix !~ m{/\*.*?\*/[ \t\r\n]*\z}s) {
        my $line = 1 + (substr($source, 0, $start) =~ tr/\n//);
        warn "missing ABI contract comment: $file:$line ($name)\n";
        $failed = 1;
      }
    }
  }
  exit $failed;
' src/compiler/clojure-codegen/runtime/*.c

echo "Checking compiled core docstrings..."
perl -0777 -e '
  my ($file) = @ARGV;
  open my $handle, "<", $file or die "cannot read $file: $!\n";
  local $/;
  my $source = <$handle>;
  my $failed = 0;
  while ($source =~ /\(defn[ \t\r\n]+([^\s\[\(]+)/g) {
    my ($name, $after_name) = ($1, $+[0]);
    my $tail = substr($source, $after_name);
    if ($tail !~ /^[ \t\r\n]+"(?:\\.|[^"\\])*"/s) {
      warn "missing Clojure docstring: $file ($name)\n";
      $failed = 1;
    }
  }
  exit $failed;
' src/compiler/clojure-native-cli/src/core_compiled.clj

echo "Building rustdoc with documentation warnings denied..."
RUSTDOCFLAGS="${RUSTDOCFLAGS:-} -D missing-docs -D rustdoc::broken_intra_doc_links -D rustdoc::private_intra_doc_links" \
  CARGO_NET_OFFLINE=true \
  cargo doc --locked --workspace --no-deps --document-private-items

echo "Running workspace doctests..."
CARGO_NET_OFFLINE=true cargo test --locked --workspace --doc
