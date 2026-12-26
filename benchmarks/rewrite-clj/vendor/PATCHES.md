# Vendored sources (native side only)

| File | Source | Change |
|---|---|---|
| `clojure/zip.clj` | Clojure 1.12.5 jar | none |
| `clojure/tools/reader/**` | `org.clojure/tools.reader` 1.6.0 jar | none |

clojure-native does not embed `clojure.zip` (#566) and does not read jars, so
the native build takes both libraries from these copies. The JVM side uses the
jars themselves. Both are under the Eclipse Public License 1.0, whose text is
in `licenses/epl-v10.html`; their original notices are intact.
`../manifest.json` records the SHA-256 of every copy and of both jars.

Until 2026-12-23, `clojure/tools/reader/impl/utils.clj` replaced
`<=clojure-1-7-alpha5` with `false` and made `compile-when` expand to `nil`,
because the original calls `eval` at macro-expansion time (#874). The compiler
now evaluates both, so the file is back to the jar's bytes.
