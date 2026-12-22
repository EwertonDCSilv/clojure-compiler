---
name: compat-analysis
description: Measure what blocks an external Clojure library or test suite from compiling and running under clojure-native, with static scanning, capability probes, skip-and-continue masking, JVM comparison and a core-function differential.
---

# Compatibility analysis

Use this skill to answer "what is still missing for X to run natively?"
for a library, an application or a test suite. Also use it to look for new
compatibility gaps beyond the first failure. The tool is
[scripts/compat_analysis](../../../scripts/compat_analysis/README.md).

1. Build the compiler (`cargo build --release -p clojure-native-cli`) inside
   the memory-limited scope that the contributor guide requires. Record the
   commit; the probe cache is keyed by the compiler fingerprint.
2. Write a JSON configuration in a scratch directory, never in the
   repository. Use `entries` for test namespaces, which run through the
   compiler's own `clojure.test`, or `programs` for entry files. Set
   `jvm_classpath` to the pinned Clojure jars and the library's dependencies;
   without them the JVM side reports `JVM sem dependências`. The format is in the `scripts/compat_analysis/cli.py`
   docstring.
3. Run `python3 scripts/compat-analysis.py --config CFG --out DIR`. Use
   `--stages scan,catalog` for a quick static pass, `--no-jvm` when Java is
   unavailable, and `--only NAME` to rerun one suite or program. Keep `jobs`
   at 4 or less.
4. Read `DIR/report.md` in order:
   - the suite table: native and JVM status, masks applied, and stop reason;
   - unsupported capabilities, grouped, with their known issues;
   - structural findings;
   - unresolved references;
   - divergences.
5. Before you report a finding as a gap, confirm it:
   - Reproduce each `unsupported` or `lead` entry with a minimal program.
   - Discard unresolved symbols that another library's macros bind.
   - Treat `bloqueado pelas máscaras` as hidden code, not as a result.
   - Check divergences against the JVM print contract.
6. Map each confirmed gap to an existing issue (`data/known-issues.json`,
   `gh issue list`). Gaps without an issue go through the
   [issue-triage skill](../issue-triage/SKILL.md), and only with the user's
   approval. When you report an effort estimate, give it per gap, with the
   owning pipeline layer (reader, analyzer, interpreter, codegen, runtime or
   stdlib).

When you change the tool, run `make test-compat-analysis`. Add a unit
contract to `tests/scripts/compat_analysis.py` for every new rule, probe
shape or divergence class. After a Clojure version change, regenerate
`data/clojure-core.tsv` as described in the README. The tool changes no
compiler semantics. Never use its masks to claim that a library is
supported.
