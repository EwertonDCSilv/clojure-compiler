# Pedestal upstream dependency and blocker inventory

Tracking: [#198](https://github.com/EwertonDCSilv/clojure-compiler/issues/198),
[epic #8](https://github.com/EwertonDCSilv/clojure-compiler/issues/8).
Native audit: issue #10 on `086767e`, 2026-11-28; the baseline records the compiler hash.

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
| `io.pedestal.interceptor.chain` | build | gap | — | — | missing source namespace `clojure.core.async`; complete entry reads |
| `io.pedestal.http.route` | read | gap | E0012 | 228:28 | regex literal |
| `io.pedestal.connector` | build | gap | — | — | missing source namespace `io.pedestal.http.route`; complete entry reads |
| `io.pedestal.http.http-kit` | read | gap | E0012 | 191:84 | regex literal; auto-keywords now read |

Three entries stop at regex in the reader; chain and connector pass reading and
reach missing dependencies in standalone builds. The audit does not supply source
paths from the locked JAR graph, so missing source is not evidence of a failing
implementation inside that dependency. Only the protocol entry builds successfully.

Issues #74/#70/#10/#11 deliver token boundaries, explicit context, auto-keywords and
syntax quote. Original source hashes remain unchanged. The protocol's normal and
GC-stress execution remain protected by issue-196 conformance cases. Regex (#13)
is the next reader slice; full interceptor and connector execution remain planned.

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
