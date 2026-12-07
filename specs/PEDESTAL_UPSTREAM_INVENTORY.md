# Pedestal upstream dependency and blocker inventory

Tracking: [#198](https://github.com/EwertonDCSilv/clojure-compiler/issues/198),
[epic #8](https://github.com/EwertonDCSilv/clojure-compiler/issues/8).
Native audit: issue #293 on base `df13687`, 2026-12-04; the baseline records the compiler hash.

## Locked scope

[The corpus](../tests/upstream/pedestal/0.8.2-beta-10/README.md) pins the existing
resolved JVM reference basis: **41 artifacts**, **90 declared-source namespaces**,
**144 imported type names**, and **six byte-exact entry files**. Fourteen artifacts
provide the namespace sources. All three reference roots are explicit:

| Root | Version | Role |
| --- | --- | --- |
| `org.clojure/clojure` | 1.12.5 | manual reader/reference runtime |
| `io.pedestal/pedestal.http-kit` | 0.8.2-beta-10 | existing upstream application/JVM provider reference |
| `org.slf4j/slf4j-simple` | 2.0.17 | reference logging |

The [manifest](../tests/upstream/pedestal/0.8.2-beta-10/manifest.json) records every
selected artifact version, resolved dependency edge, JAR/POM hash and namespace
source hash. Its `requires`, `require_specs` and `imports` fields expose source,
macro and platform boundaries. It retains fully qualified coordinate names rather
than collapsing `group/artifact` to a bare name.

This is the resolved **reference graph**, not a declaration that all its artifacts
must ship in the native binary. HTTP-Kit and `AsyncChannel` are JVM-provider
boundaries. In particular, a generated record class named in an import is not
necessarily an external Java implementation: imported names require individual
classification before any native adaptation.

The static namespace graph reads declared `:require`, `:use` and `:require-macros`
clauses for `:clj`. It excludes implicit core bindings, dynamic/body-level loading,
resources, data readers and execution paths. Source presence is not native support.
No source declaration was evaluated or dependency downloaded to build this inventory.

## First observed native blocker

`make pedestal-upstream-audit` reads each original entry, then attempts build only
if reading succeeds. It does not load source from JARs or execute the application.
The [raw baseline](../tests/upstream/pedestal/0.8.2-beta-10/native-baseline.json)
retains source hashes, exact diagnostic text/spans and the compiler hash.

| Original namespace | Phase | Result | Code | Line:column | First observed construct |
| --- | --- | --- | --- | --- | --- |
| `io.pedestal.service.protocols` | build | pass | — | — | standalone source builds |
| `io.pedestal.interceptor` | build | gap | — | — | missing source namespace `clojure.core.async.impl.protocols`; complete entry reads |
| `io.pedestal.interceptor.chain` | build | gap | — | — | missing source namespace `clojure.core.async`; complete entry reads |
| `io.pedestal.http.route` | build | gap | — | — | missing source namespace `clojure.core.async.impl.protocols`; complete entry reads |
| `io.pedestal.connector` | build | gap | — | — | missing source namespace `clojure.core.async.impl.protocols`; complete entry reads |
| `io.pedestal.http.http-kit` | build | gap | — | — | missing source namespace `cognitect.transit`; complete entry reads |

All six entries pass reading. All 65 pinned sources, including the four
`org.clj-commons/pretty` 3.8.0 namespaces pinned with their Apache-2.0 license
(#242) and the 21 reachable Ring namespaces pinned with their MIT licenses (#428),
are audited with the corpus as `--source-path`; 36 build (measured on 2026-12-06,
see the [corpus README](../tests/upstream/pedestal/0.8.2-beta-10/README.md)). When
#242 landed, four built. With the native
`clojure.pprint` subset (#243), destructured macro parameters (#245) and
`with-meta`/`array-map`, `gensym`, `*ns*` and `dissoc` in the macro interpreter
(#246, #247, #256) and build-time configuration reads (`System/getProperty`,
`System/getenv`, `Boolean/valueOf`, `when-let`; #268), the first
gaps are `dotimes` (21, #349; behind it since the native `StringBuilder` of #324), the external
`clojure.core.async.impl.protocols` (13), the external `cognitect.transit` (4),
`clojure.core.async` (1), and `re-matches` (1). The namespace bridge does not implement resource/classloader
lookup; later source and JVM boundaries remain visible.

Behind those first gaps, the baseline's gap inventory (#263) classifies every error
of every source: 47 `language` (after #273), 39 `host`, 4 `regex`, 2 `async` and 1 `external`
subjects. `python3 scripts/pedestal-upstream-audit.py summary` prints it; the
roadmap maps each language gap to its issue and defines the step-4 exit criterion.

## Dependency boundaries after the reader

- Original interceptors require exception formatting, internal helpers, strings
  and JVM/Clojure classes.
- The chain requires `clojure.core.async`, queue/atomic types, logging and interceptor
  helpers; imports such as `go`, `<!` and `take!` cannot be silently removed.
- Routing includes the definition/matcher namespace graph, record types, string
  operations and URL encoding/decoding.
- The connector requires its original development/service interceptors, route,
  protocols, body parameters, Ring middleware, CORS, headers and tracing graph.
- HTTP-Kit requires its JVM server/AsyncChannel and async stack. It remains a
  reference provider; the target application uses an explicit native connector.

## Architectural decision boundary

ADR-0013 originally concluded that P2 was not useful before general Java interop,
async and user macros, and did not propose P3. That accepted decision is retained
as history. The selected original-source/native-provider direction is proposed in
[ADR-0019](adr/0019-upstream-pedestal-source-and-native-provider.md); it supersedes
that sequencing only upon review/acceptance. P1 ownership and GC/provider contracts
remain unchanged. The corpus itself does not accept or implement P2/P3 compatibility.

Next deliveries follow [ROADMAP_PEDESTAL.md](ROADMAP_PEDESTAL.md), following
the measured namespace and language gaps. Full upstream HTTP remains planned, and the HTTP-Kit
application fixture remains pending.
