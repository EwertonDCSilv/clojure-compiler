# Audited implementation and measurements

[Documentation index](README.md) · [Overview](overview.md) ·
[Benchmark catalog](../benchmarks/README.md)

The implementation audited on **2026-11-28** is
[`73f6dd4`](https://github.com/EwertonDCSilv/clojure-compiler/commit/73f6dd4c485f204a7d9ad18324b5f07787e4d89a),
on `feature/196-extend-protocol-native-nil`, in [draft PR #197](https://github.com/EwertonDCSilv/clojure-compiler/pull/197).
This source marker precedes the documentation commit and does not claim a merge or release.

## Executable state

- 532 conformance cases: **389 active passed, 44 expected failures, 99 pending**;
  no failures or unexpected passes in the full verification.
- Native `cljn.pedestal.*` serves HTTP, with routing, synchronous interceptors,
  response serialization, lifecycle and GC-stress contracts.
- Top-level `extend-protocol` and literal-nil `extend-type` reuse existing protocol
  dispatch. Implementations require single-arity methods with simple parameters.
- Unchanged Pedestal 0.8.2-beta-10 `io.pedestal.service.protocols` compiles and its
  nil extension executes normally and under GC stress. Full upstream namespace
  compilation, protocol identity across namespaces and connector integration remain
  **Planned** in [ROADMAP_PEDESTAL.md](../ROADMAP_PEDESTAL.md).
- Shared Codex, Claude, Cursor and Copilot rules, five skills and local book references
  are integrated. See [AGENTS.md](../AGENTS.md) and [CONTRIBUTING.md](../CONTRIBUTING.md).
- Rust modules and tests have undergone incremental modularization. The optional
  scalar IR exists in `clojure-ir`; broader lowering and optimization work remain
  bounded by their specifications and admission gates.

## Paired native comparison — 2026-11-28

Control `6568db6` (master) versus integrated candidate `da33eff`; all 30 Cormen
cases, seven alternating pairs, scale 25, 420 valid samples on CPU 2.

| Metric | Master | Integrated branch |
| --- | ---: | ---: |
| Wall time, median repetition total | 23.46 s | 22.85 s |
| CPU time, median repetition total | 23.34 s | 22.70 s |
| RSS, median of per-case medians | 13,860 KiB | 13,866 KiB |

Paired candidate/control ratios: wall **0.9794**, 95% CI **0.9678–1.0304**;
CPU **0.9793**, 95% CI **0.9675–1.0310**. Every checksum matches. Aggregate
intervals include equality; no global improvement or confirmed case/chapter
regression is established. The optimization gate reports **NOT PROMOTED**, because
its aggregate-improvement and individual point-estimate requirements are not met.
No optimization was added or promoted by the agent-guide merge.

The [versioned report and raw samples](../benchmarks/cormen/results/issue-196/README.md)
record methodology, hashes, dispersion, individual cases, limitations and reproduction.

## Published Native × JVM reference

The fresh Native × JVM reference uses compiler **`73f6dd4`**, measured on
**2026-11-28**. All suites use scale 25, Clojure 1.12.5/Java 21, and per-case
medians from ten complete Native × JVM rounds.

| Suite | Native/JVM wall | Native/JVM CPU | Native/JVM median RSS |
| --- | ---: | ---: | ---: |
| Cracking | 5.10 / 23.99 s | 4.90 / 50.56 s | 4.7 / 119.4 MiB |
| Cormen/CLRS | 23.41 / 17.32 s | 23.19 / 32.64 s | 13.4 / 271.4 MiB |
| Exercism | 18.72 / 8.68 s | 18.66 / 12.65 s | 7.8 / 429.1 MiB |

All 98 checksums match across ten complete rounds (980 Native/JVM comparisons).
`make benchmark-page-refresh` remeasured both runtimes and regenerated all three
CSVs, the Pages dataset and 18 SVGs. The earlier native-only A/B above remains a
separate experiment. [Publication provenance](../benchmarks/results/native-jvm-metadata.json)
records source/compiler/input hashes and all 30 raw CSV hashes.
See [Cracking](../benchmarks/cracking/results/README.md),
[Cormen](../benchmarks/cormen/results/README.md), and
[Exercism](../benchmarks/exercism/results/README.md).

## Validation and limits

`make pre-commit`, `make docs-check`, `make pre-push` and runtime sanitizers passed
after integration. Local HTTP tests require socket access; the sandboxed attempt
failed with EPERM and the unrestricted rerun passed. Full conformance and the
three eligible protocol-extension JVM oracle cases passed for the feature slice.

`make coverage` fails the versioned ratchet on both measured master and candidate.
Analyzer line coverage improves **82.62% → 83.48%**; other crates are unchanged.
Changed executable Rust lines cover **44/44 (100%)**. No baseline or limit was reduced.
This is a known failing gate, so the snapshot does not claim all CI gates are green.

```bash
git show --stat 73f6dd4
git diff 73f6dd4..HEAD
```

The first command identifies the audited source; the second exposes subsequent work.
