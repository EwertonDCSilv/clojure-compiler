# rewrite-clj extreme cases: Native × JVM × bb

[Central benchmark catalog](../README.md) ·
[Case list](cases.tsv) ·
[Manifest](manifest.json) ·
[Versioned report](results/report.md) ·
[A/A qualification](results/aa/ab-report.md)

This suite measures real library code under extreme inputs (#1389, epic #1157).
It runs 24 programs of [rewrite-clj](https://github.com/clj-commons/rewrite-clj),
pinned at upstream commit `d6346fb`. The inputs are deep nesting, huge
collections, very long tokens, Unicode outside the BMP, malformed source and
seeded random forms. These cases guided the GC, string, `deftype` and protocol
bottlenecks of the IR roadmap. The suite replaces a local harness that Git
ignored.

| Path | Content |
| --- | --- |
| [`cases.tsv`](cases.tsv) | the 24 cases: three seeded random runs (`random-extreme-*`) and 21 extreme inputs (`extreme-*`) |
| [`programs/`](programs/) | `06_random_forms.clj` (seeded generator) and `07_extreme.clj` (one case per process) |
| [`src/rct/support.clj`](src/rct/support.clj) | canonical printing, digests and the linear congruential generator the programs share |
| [`upstream/`](upstream/README.md) | the rewrite-clj sources, copied unmodified, MIT |
| [`vendor/`](vendor/PATCHES.md) | `clojure.zip` (Clojure 1.12.5) and tools.reader 1.6.0 for the native build, copied unmodified, EPL-1.0 |
| [`expected/`](expected/) | the JVM reference output of every case |
| [`manifest.json`](manifest.json) | rewrite-clj revision, JVM/JDK/bb versions, SHA-256 of the four JVM jars and of every file above |
| `results/` | versioned runs; not pinned |

## Run

```bash
make rewrite-clj-bench                    # native only; no JVM needed
make rewrite-clj-bench REWRITE_CLJ_ARGS='--jvm --bb'
make rewrite-clj-bench-ab REWRITE_CLJ_ARGS='--control-compiler /tmp/master/clojure-native'
make test-rewrite-clj-bench               # offline manifest and report tests
```

Each run starts by checking `manifest.json`, and stops if any pinned file
differs. With `--jvm`, it also checks the four jars of the Maven cache
(`M2`, default `~/.m2/repository`). The run never uses the network.

Each case runs as its own process, with `MemoryMax` (default 4G), no swap and
a timeout (default 300 s). A case is `igual` when it exits with 0 and prints
its reference output byte for byte. A divergence fails the run. Each process
is measured whole, start-up included: wall time, `instructions:u`,
`task-clock` and maximum RSS. The native process runs on one CPU (`taskset -c
11` by default). The JVM (`-Xss1g`, because the rewrite-clj parser is
recursive) and bb use the CPUs they want.

babashka resolves rewrite-clj to the copy built into it, not to `upstream/`.
Its column therefore compares a different build of the same library, and the
report records its version.

## A/B

`--compare` builds the two programs with a control and a candidate compiler. It
checks that every case matches its reference on both sides, then measures
`--pairs` alternated pairs per case (default 7). The decision comes from the
lisp-bench gate ([`../lisp/gate.py`](../lisp/gate.py), D15): a case regresses
when every paired candidate/control instruction ratio exceeds 1 beyond the
noise; time is only reported. Comparing a compiler with itself needs `--aa`.
The A/A qualification in [`results/aa/`](results/aa/ab-report.md) records the
noise of each case.

## Changing the inputs

A change of a program, the rewrite-clj revision or a reference output is a
reviewed change of this directory. Regenerate the reference outputs with the
JVM first; then rewrite the manifest explicitly with `make
rewrite-clj-bench-pin`. The check never rewrites it.
