# Pinned Pedestal upstream corpus

Tracking: #198 / epic #8; first protocol delivery: #196.
[Inventory and blockers](../../../../specs/PEDESTAL_UPSTREAM_INVENTORY.md) ·
[Proposed direction](../../../../specs/adr/0019-upstream-pedestal-source-and-native-provider.md)

## Contents and ownership

- `manifest.json`: 41 resolved reference artifacts, dependency edges, JAR/POM hashes,
  90 namespace declarations/source hashes, imports and four oracle-tool JAR hashes.
- `io/pedestal/`: six original entry sources copied byte-for-byte from the pinned
  Pedestal 0.8.2-beta-10 artifacts. Original notices remain intact;
  `epl-v10.html` contains the upstream Eclipse Public License 1.0.
- `native-baseline.json`: observed standalone reader/build outcomes and compiler hash.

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

The native audit builds the compiler, bounds each subprocess to 30 seconds, and
compares phase/status/code and normalized diagnostic text/spans with the baseline:

```bash
make pedestal-upstream-audit
```

Only the protocol entry builds. All six original entries now pass reading; the
other five standalone builds reach missing source namespaces. These are recorded
gaps, not successful compilation. Crashes/timeouts fail the tool. Investigate changed
outcomes before reviewing a baseline update. The audit does not load dependencies
from JARs or execute the upstream server.

Issues #10/#11/#13 resolve auto-keywords, syntax quote and opaque regex literals.
The interceptor, route and HTTP-Kit builds reach missing `clojure.string`; chain
reaches `clojure.core.async`; connector reaches `io.pedestal.http.route`. Pattern
validation/matching remain planned. Original source bytes and hashes are unchanged.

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
