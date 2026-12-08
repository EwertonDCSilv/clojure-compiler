# Pinned Pedestal upstream corpus

Tracking: #198 / epic #8; first protocol delivery: #196; dependency sources: #215.
[Inventory and blockers](../../../../specs/PEDESTAL_UPSTREAM_INVENTORY.md) ·
[Proposed direction](../../../../specs/adr/0019-upstream-pedestal-source-and-native-provider.md)

## Contents and ownership

- `manifest.json`: 41 resolved reference artifacts, dependency edges, JAR/POM hashes,
  90 namespace declarations/source hashes, imports and four oracle-tool JAR hashes.
- `io/pedestal/`: six original entry sources plus the 34 Pedestal namespaces they
  reach (#215), copied byte-for-byte from the pinned Pedestal 0.8.2-beta-10
  artifacts and listed as `pinned-dependency` entries. Original notices remain
  intact; `epl-v10.html` contains the upstream Eclipse Public License 1.0.
- `clj_commons/`: the four `org.clj-commons/pretty` 3.8.0 namespaces Pedestal reaches
  (#242), copied byte-for-byte and listed as `pinned-dependency` entries with a
  `license` field. `licenses/org.clj-commons-pretty/` holds the Apache License 2.0
  text and the provenance note (archive and POM hashes); the archive ships no
  license or notice file.
- `ring/`: the 21 Ring namespaces Pedestal reaches (#428): 20 from `ring/ring-core`
  1.15.4 and `ring.util.codec` from `ring/ring-codec` 1.3.0, copied byte-for-byte and
  listed as `pinned-dependency` entries with a `license` field.
  `licenses/ring-ring-core/` and `licenses/ring-ring-codec/` hold each artifact's
  MIT license text and provenance note (archive and POM hashes).
- `native-baseline.json`: observed reader/build outcomes of all 65 pinned sources,
  the classification of every other reachable namespace and the compiler hash.

The resolved basis is the existing JVM reference for the HTTP/differential fixture:
Clojure 1.12.5, Pedestal http-kit 0.8.2-beta-10 and slf4j-simple 2.0.17. HTTP-Kit is
explicitly a JVM reference, not the native provider. Third-party dependency archives
are not redistributed here; hashes and source descriptors identify the cached inputs.

The namespace graph includes declared `ns` require/use/require-macros forms for
`:clj`, plus imported type names. It excludes implicit core, dynamic/body-level
loading, resources, data readers and runtime paths. All 90 declarations were read
without evaluating their source. Source availability does not establish native support.

## Offline checks and native audit

Normal tests need Python 3.9+, not a JVM, Maven cache or network:

```bash
make pedestal-upstream-check
make test-pedestal-upstream-audit
```

The native audit builds the compiler, bounds each subprocess to 30 seconds, builds
every pinned source with this directory as `--source-path`, and compares
phase/status/code, normalized diagnostic text/spans and the boundary classification
with the baseline:

```bash
make pedestal-upstream-audit
```

Thirty-seven pinned sources build: 31 of the 44 Pedestal and `clj-commons.*`
sources and 6 of the 21 Ring sources (`ring.middleware.flash`,
`ring.middleware.head`, `ring.middleware.session.store`, `ring.util.mime-type`,
`ring.util.parsing` and `ring.util.request`). All 65 read. The 28 first build gaps
are `extend-protocol` on `Object` in `ring.util.codec` (8; its host gaps closed
with #452/#453 and `letfn` with #465, and `reify` follows), the external
`cognitect.transit` (6), the OpenTelemetry `AttributeKey` class (6),
`java.util.Date` (3), `SimpleDateFormat` (2), `Thread.` (2) and `deftype` (1).
These are first observed gaps,
not successful compilation or server execution. Crashes/timeouts fail the tool.
Investigate changed outcomes before reviewing a baseline update. The audit does not
load dependencies from JARs or execute the upstream server.

Each build step also records `gaps`: every error of the full diagnostic, with the
construct as written at its span and a class (`language`, `host`, `regex`, `async`,
`external`); `inventory` counts the sources per subject and class, and `--check`
compares gaps too. Print the inventory with:

```bash
python3 scripts/pedestal-upstream-audit.py summary
```

Reachable namespaces not pinned are classified in `boundaries`: `native-stdlib`
when embedded (`clojure.edn`, `clojure.string`, `clojure.java.io`, `clojure.set`,
`clojure.pprint`, `clojure.walk`: 6), `platform` for other `org.clojure/clojure`
namespaces (2), and `external` for third-party artifacts
(9: core.async and transit). Native `resource` deliberately
rejects lookup; module availability does not imply JVM classloader compatibility.
Third-party sources retain their own licenses and are not redistributed here.

For a full local-cache integrity check, including all 90 original namespace sources:

```bash
python3 scripts/pedestal-upstream-audit.py check --m2 "$HOME/.m2/repository"
```

## Regeneration

Regeneration is a manual JVM oracle, separate from normal tests. Supply an existing
resolved Clojure CLI `.basis` for the roots above and its local Maven cache. The tool
reads that basis and cached archives; it neither resolves nor downloads dependencies.
It requires cached Clojure/spec/core-spec/data.json JARs at the versions recorded in
`oracle_jars`. Absolute paths are read from the local basis; the versioned lock uses
relative cache paths and qualified library names.

```bash
make pedestal-upstream-pin PEDESTAL_BASIS=/path/to/reference.basis
# Override PEDESTAL_M2 when the basis uses another cache.
```

Pedestal dependency sources are pinned from the same verified cache; each archive and
source hash is checked before any file is written, and existing bytes are never
replaced:

```bash
make pedestal-upstream-pin-sources
```

Repeating the same basis reproduces the manifest byte-for-byte. Existing pinned
sources and same-version artifact contents cannot be silently replaced. A version
upgrade needs a new pin and reviewed checksum changes.

To regenerate the observation after an intentional compiler change:

```bash
python3 scripts/pedestal-upstream-audit.py audit \
  --output tests/upstream/pedestal/0.8.2-beta-10/native-baseline.json
```

Review diagnostics and executable support; do not bless outcomes to hide regressions.
The protocol conformance cases retain this original source as their complete input
prefix. Their hand-maintained checksums remain independent of this corpus manifest.
