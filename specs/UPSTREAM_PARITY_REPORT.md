# Upstream parity report: Bootstrap × AOT × JVM

This report records how four upstream libraries run their own test suites
under the two engines of `clojure-native`, measured against the pinned JVM
oracle (Clojure 1.12.5). The AOT engine is compiled code; the Bootstrap
engine is the build-time interpreter behind `clojure-native run` and macro
expansion. [ADR-0030](adr/0030-bootstrap-aot-semantic-parity.md) defines
the engines. Issue #1203 owns the measurement.

The report records one measurement, not a support claim. A suite counts as
supported only when it runs unmasked and agrees with the JVM.

## Method

`scripts/compat-analysis.py` ran each suite with
`--stages scan,mask,run`, once with `"engine": "aot"` and once with
`"engine": "bootstrap"`:

- **AOT** builds the suite with skip-and-continue masking. A form the
  compiler rejects becomes a stub, and masked tests are removed. The JVM
  then runs the same masked sources, so the comparison covers the code that
  still compiles.
- **Bootstrap** runs the suite unmasked through `clojure-native run` and
  compares it with the JVM run of the original sources.

The compiler binary had fingerprint `24e73abdbe19593d`, built from the
group 9 working tree of `feature/1193-shared-build-session`.
`scripts/compat_analysis/README.md` documents the configuration format.

| Library | Commit | Tag base | JVM dependencies beyond Clojure |
|---|---|---|---|
| camel-snake-kebab | `92b1ee45` | `version-0.4.3-7` | — |
| core.match | `267373a5` | `v1.1.1-2` | — |
| data.json | `94463ffb` | — | `data.json-2.5.2.jar` (test `InternalPBR`), `test.check-1.1.3.jar` |
| slingshot | `b0875f5c` | `0.12.2-2` | — |

## Results

Test counts read (tests, pass, fail, error). "Masked" counts the forms
replaced on the AOT side.

| Library | Suite | AOT | Masked | Bootstrap | JVM, unmasked |
|---|---|---|---|---|---|
| camel-snake-kebab | `core-test` | agrees, all tests masked | 11 | does not load | (2, 130, 0, 0) |
| camel-snake-kebab | `extras-test` | agrees, all tests masked | 11 | does not load | (2, 11, 0, 0) |
| camel-snake-kebab | `internals.string-separator-test` | agrees, all tests masked | 3 | does not load | (1, 22, 0, 0) |
| core.match | `test.core` | builds, all tests masked | 139 | does not load | (97, 115, 0, 0) |
| core.match | `test.regex` | builds, all tests masked | 30 | does not load | (1, 1, 0, 0) |
| core.match | `test.java` | builds, all tests masked | 33 | does not load | (2, 2, 0, 0) |
| core.match | `test.date` | builds, all tests masked | 31 | does not load | (1, 1, 0, 0) |
| core.match | `test.impl` | diverges: (2, 10, 9, 0) | 36 | does not load | (8, 25, 0, 0) |
| core.match | `test.core.error-msg` | builds, all tests masked | 41 | does not load | (12, 12, 0, 0) |
| data.json | `json-test` | diverges: (68, 13, 2, 99) vs (68, 122, 0, 3) | 50 | does not load | (76, 139, 0, 0) |
| data.json | `json-compat-0-1-test` | diverges: (39, 7, 0, 46) vs (39, 56, 0, 0) | 40 | does not load | (39, 56, 0, 0) |
| data.json | `json-gen-test` | agrees, all tests masked | 50 | does not load | (1, 1, 0, 0) |
| data.json | `json-test-suite-test` | diverges: (128, 83, 0, 45) vs (128, 128, 0, 0) | 40 | does not load | (128, 128, 0, 0) |
| slingshot | `slingshot-test` | diverges: (10, 21, 12, 8) vs (10, 33, 16, 7) | 12 | does not load | (18, 113, 0, 0) |
| slingshot | `support-test` | agrees: (6, 25, 0, 4) | 1 | does not load | (6, 36, 1, 0) |
| slingshot | `test-test` | agrees, all tests masked | 2 | does not load | (1, 2, 0, 0) |

For core.match, the JVM did not complete a run of the masked AOT sources, so
the AOT column shows only the native counts.

No suite runs unmasked on either engine. On the AOT engine, only
slingshot's `support-test` keeps tests and agrees with the JVM; its four
errors also occur on the JVM over the same masked sources. On the
Bootstrap engine, no suite loads.

## Blockers

Each blocker is mapped to the issue that owns it. A library can hit the
next blocker only after the first is fixed, so this list is not complete.

### Bootstrap engine

| Blocker | Libraries | Issue |
|---|---|---|
| `defmacro` and user macros in interpreted code ("símbolo não resolvido: defmacro"); `clojure.test`'s `deftest` fails for the same reason | camel-snake-kebab, slingshot | #1234 |
| `definterface` ("símbolo não resolvido: definterface") | data.json, core.match | #538 |
| Host interop in interpreted code | all four, after #1234 | #1235 |
| Standard-library namespaces in interpreted code | all four, after #1234 | #1236 |

### AOT engine

| Blocker | Diagnostic | Libraries | Issue |
|---|---|---|---|
| `String/valueOf`, `Double/valueOf`, `Arrays/copyOfRange`, `.isInfinite` | E0141 | camel-snake-kebab, data.json, slingshot | #1259 |
| `reify` of a user protocol (`StringSeparator`) | E0100 | camel-snake-kebab | #540 |
| `defconversion` expansion calls `split` on the masked `generic-separator` (`nil`) | E0130, caused by the masked `reify` | camel-snake-kebab | #540 |
| `:as` inside a `:use` libspec (`::m/array`) | E0024 | core.match | #1256 |
| `binding` of the macro's own dynamic var from another namespace (`*line*`) | E0130 | core.match | #1257 |
| `resolve` of a record or JDK class at expansion time (`try+` class selectors) | E0101 | slingshot | #1258 |
| `derive` and hierarchies | E0101 | slingshot | #533 |
| `definterface` and `deftype` methods from a non-protocol interface | E0101, E0100 | data.json | #538, #876 |
| `char-array`, `short-array` | E0101 | data.json | #527 |
| `extend-type` over JDK classes without a native type | E0100 | data.json | #1260 |
| `clojure.pprint/formatter-out` | E0101 | data.json | #561 |
| `java.io.PrintWriter` | E0140 | data.json | #548 |
| Runtime `eval` of a generated form (`test-else`) | runtime error | slingshot | #539 |

## Reproduction

1. Check out each library at its commit.
2. Write one configuration per library and engine. Each holds the
   library's `src` and `test` roots, the test namespaces as `entries`, the
   Clojure, spec.alpha and core.specs.alpha jars as `jvm_classpath`, plus
   the extra jars listed above, and `"engine"`.
3. Run `python3 scripts/compat-analysis.py --config CFG --out DIR
   --stages scan,mask,run` inside a memory-limited scope.
