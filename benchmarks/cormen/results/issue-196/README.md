# Agent-guide integration: native performance comparison

Control: refreshed `origin/master`, `6568db6`.
Candidate: `da33eff`, merging `chore/shared-agent-guidance` (`7c67037`) into
`feature/196-extend-protocol-native-nil`, in the original worktree.

The merge changes agent configuration, contributor documentation and OSACA analysis
scripts. Compiler/runtime sources, Cargo.lock and benchmark workloads are identical
to the pre-merge feature commit `f22a04a`.

## Method

Cormen/CLRS, all 30 cases, scale 25, seven alternating control/candidate pairs:
420 samples and 210 pairs. Both native compilers use `--ir-opt none` and
`--opt-level none`; the runtime retains the existing C optimization flags.
Both processes inherit CPU affinity 2, with the performance governor. Compilers
were built offline with the same Rust/C toolchain. Validation completed before
measurement; no other repository test suite was run concurrently.

See `comparison-context.json` and `cormen-raw.metadata.txt` for exact commits,
compiler hashes, toolchain and host. The runner's governor field contains a shell
header; `comparison-context.json` records the actual CPU-2 governor. Its dirty-tree
flag reflects two unrelated untracked notes; tracked files were clean.

## Results

| Metric | Master | Integrated branch | Paired result |
| --- | ---: | ---: | --- |
| Total wall time, median across repetitions | 23.46 s | 22.85 s | 0.9794 ratio; 95% CI 0.9678–1.0304 |
| Total CPU time, median across repetitions | 23.34 s | 22.70 s | 0.9793 ratio; 95% CI 0.9675–1.0310 |
| RSS, median of per-case medians | 13,860 KiB | 13,866 KiB | +6 KiB (+0.04%) |

The median paired ratios are calculated before taking the median; they need not
equal the ratio between the two marginal medians in the table.
All 420 statuses are OK. Every case has the same checksum in both profiles and
all repetitions. No chapter or case has a confirmed wall/CPU regression under
the repository criterion (median above 1.01 and lower 95% bound above 1.00).
The aggregate intervals include equality: this run establishes no execution-time
improvement attributable to the change.

The unchanged ADR-0014 analyzer reports **NOT PROMOTED**, exiting 1. Its optimization
admission gate additionally requires at least 3% aggregate improvement and a maximum
3% individual median slowdown. Aggregate improvement was about 2.1%; insertion-sort,
merge-sort, binary-search-tree, topological-sort, and rabin-karp exceed an individual
point-estimate ceiling in wall or CPU time, with intervals including equality.
This integration introduces no optimization to promote. No gate, threshold, workload
or expected checksum was changed to turn that result into a pass.

## Reproduction and evidence

The release compilers are local artifacts. Rebuild the control from `git archive
6568db6` and the candidate from `da33eff`, using the same release toolchain and
Cargo.lock, before rerunning the command below. The archived source used here lives
under ignored `target/`; no additional Git worktree is needed.

From the repository root, with the preserved release compilers:

```bash
env -u CLJN_GC_STRESS -u CLJN_GC_OFF LC_ALL=C taskset -c 2 \
  benchmarks/cormen/compare-ir.sh \
  --compiler "$PWD/target/performance/issue196-merged/candidate-native" \
  --control-compiler "$PWD/target/performance/issue196-merged/control-native" \
  --candidate-compiler "$PWD/target/performance/issue196-merged/candidate-native" \
  --control-ir-opt none --candidate-ir-opt none \
  --repetitions 7 --scale 25 \
  --raw target/performance/issue196-merged/cormen-raw.csv \
  --report target/performance/issue196-merged/cormen-report.md
```

- `cormen-raw.csv`: every measured sample, order and checksum.
- `cormen-report.md`: paired aggregate, chapter and case estimates, MAD and 95% CIs.
- `summary.json`: validated sample inventory, totals, memory and paired ratios.
- Merge checks: `make pre-commit`, `make docs-check`, five skill-symlink checks,
  and `CARGO_NET_OFFLINE=true make pre-push` passed, including runtime sanitizers.
  The first sandboxed pre-push attempt failed because local sockets were denied;
  rerunning with socket access passed.

Scope: native Cormen execution across commits. Cracking, Exercism, HTTP throughput
and a fresh JVM comparison were not measured in this run. Published dashboards were
not regenerated. The previously measured coverage-ratchet baseline failure remains
outside this maintenance integration.
