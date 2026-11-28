# Pedestal upstream dependency and blocker inventory

Tracking: [#198](https://github.com/EwertonDCSilv/clojure-compiler/issues/198),
[epic #8](https://github.com/EwertonDCSilv/clojure-compiler/issues/8).
Native audit: issue #74 on `342197e`, 2026-11-28; the baseline records the compiler hash.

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
| `io.pedestal.interceptor` | read | gap | E0012 | 49:72 | regex literal |
| `io.pedestal.interceptor.chain` | read | gap | E0017 | 54:18 | auto-resolved keyword (`::error`); apostrophe-bearing symbols now read |
| `io.pedestal.http.route` | read | gap | E0012 | 228:28 | regex literal |
| `io.pedestal.connector` | read | gap | E0010 | 85:3 | syntax-quote |
| `io.pedestal.http.http-kit` | read | gap | E0017 | 45:13 | auto-resolved keyword |

Thus the first five failed entries currently stop in the reader, before reaching
most of their dependency/platform requirements. Earlier descriptions of async,
Java or user macros as the *first compilation error* were architectural inventories,
not measured reader/build results; the table above corrects that distinction.

The protocol source remains unchanged and builds through the native pipeline.
Its normal/GC-stress execution is protected by the existing issue-196 conformance
cases. Issue #74 fixes macro/token boundaries and promotes the corresponding
reader fixtures; the chain's next blocker is explicit reader context (#70), then
auto-resolved keywords (#11). No complete interceptor namespace builds yet.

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

Next deliveries follow [ROADMAP_PEDESTAL.md](../ROADMAP_PEDESTAL.md), beginning with
the measured reader gaps. Full upstream HTTP remains planned, and the HTTP-Kit
application fixture remains pending.
