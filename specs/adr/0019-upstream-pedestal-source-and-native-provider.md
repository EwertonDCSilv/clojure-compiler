# ADR-0019 — Compile original Pedestal namespaces over an explicit native provider

- Status: **Accepted** (2026-12-06, by the maintainer). Compatibility contracts change
  only as each delivery slice lands with its own tests; item 6 still requires a
  separate review per platform dependency.
- Date: 2026-11-28; accepted 2026-12-06
- Tracking: [#198](https://github.com/EwertonDCSilv/clojure-compiler/issues/198),
  child of [#8](https://github.com/EwertonDCSilv/clojure-compiler/issues/8).
- Supersedes the P2/P3 sequencing and usefulness conclusion in
  [ADR-0013](0013-compiled-clojure-pedestal-native-connector.md) §1/Gate 7.
  Its P1 ownership, provider, HTTP and GC contracts remain in force.

## Context and evidence

The chosen target is original Pedestal source plus a native connector. The delivered
`cljn.pedestal.*` server already provides P1 behavior. Issue #196 compiles the
unchanged upstream protocol namespace and executes its nil extension; it does not
compile an original Pedestal application.

The [pinned corpus](../../tests/upstream/pedestal/0.8.2-beta-10/README.md) records
41 resolved reference artifacts, 90 namespaces reachable through declared namespace
dependencies, 144 declared imported type names, and six byte-exact entry sources.
Fourteen artifacts supply those namespace sources. These counts are inventory,
not a count of supported libraries or native-compatible Java classes.

The native audit builds only `io.pedestal.service.protocols`. The five remaining
entries stop in the reader: regex, an apostrophe-bearing symbol, syntax-quote, or
an auto-resolved keyword. General Java interop is therefore not their first observed
compiler error. Their transitive source also requires macros, asynchronous APIs,
platform operations, qualified protocol identity and unsupported library functions.

## Decision

1. Preserve upstream source under `io.pedestal.*` byte-for-byte. Compiler-owned
   adapters remain under `cljn.*`; replacing imports or deleting unsupported forms
   does not establish upstream compilation.
2. Use the locked dependency graph to choose bounded, useful source slices. Do not
   require a complete JVM implementation before investigating a pure source slice.
   Missing dependencies remain explicit blockers until their contract is delivered.
3. Deliver required reader syntax first, then source loading, macros, destructuring
   and library operations, using existing issues and independent tasks of at most
   eight points. Each behavioral task requires failing-first evidence and native
   conformance. This ADR does not implement or promote any of those capabilities.
4. A later native connector implements the original upstream protocol only after
   qualified protocol/method identity and the selected namespace graph work. Keep
   provider, lifecycle, GC/rooting and resource ownership at the existing boundaries:
   Clojure owns semantics; the native C provider owns sockets and byte-safe I/O.
5. Classify HTTP-Kit and `AsyncChannel` as JVM reference-provider boundaries. Their
   sources can inform differential tests; they are not the native provider and are
   not silently substituted under an upstream namespace.
6. Review each unavoidable platform dependency separately: implement an explicit
   native contract or keep the slice blocked. No general Java compatibility,
   scheduler, async semantics, threading or dependency downloading is admitted here.
7. Add a distinct original-source/native-provider application fixture only when its
   actual dependencies compile. Preserve `e.pedestal.hello_world_api`, which imports
   HTTP-Kit, as pending until that particular application works.

## Graph and audit contract

The artifact graph is the existing resolved JVM reference basis, including the
HTTP-Kit provider and logger. It is not a newly implemented Maven resolver. JAR/POM
hashes and selected versions are locked; the normal integrity check needs no JVM,
network or Maven cache. The optional full-cache check verifies all recorded source
hashes against their archives.

The namespace graph covers declared `:require`, `:use` and `:require-macros` clauses,
selected for `:clj`, and records imported type names. It excludes implicit core
bindings, dynamic loading, body-level requires, resources, data readers and execution
paths. A worklist visits each discovered namespace once. Availability of source in
this graph does not prove that the native loader or runtime implements it.

The bounded native audit measures unchanged standalone entries. It records the first
reader failure, or attempts build after successful reading. It does not load source
from dependency JARs or execute a server. Crashes/timeouts are tool failures, not
language gaps. An observed status/code change requires investigation before updating
the baseline; successful parsing alone does not promote a conformance fixture.

## Alternatives and consequences

- Keep only P1 indefinitely: smallest surface, but does not reach the selected
  original-source target.
- Implement a full JVM/http-kit stack first: broad compatibility, with substantially
  greater scope than a native-provider application requires.
- Patch or impersonate upstream namespaces: easier apparent progress, but invalid
  source-compatibility evidence; rejected.

The selected direction keeps source ownership and executable claims auditable. Its
cost is explicit adaptation work at macro, namespace, async and platform boundaries.
It is not yet known how much of the original connector graph can run natively; each
slice must demonstrate that with tests, rather than assume it from this inventory.

## Acceptance and references

Review must accept this superseding direction before code changes the P2/P3
compatibility contract. Corpus checks and native blocker evidence are deliverables of
#198; full upstream HTTP remains planned in [the roadmap](../ROADMAP_PEDESTAL.md).

Design references consulted: Cooper and Torczon, *Engineering a Compiler*, second
edition, §2.4.3 (finite monotone worklist exploration) and §6.3 (scoped name identity).
The inventory uses those principles for graph enumeration and qualified identifiers;
it does not implement an NFA transformation, namespace binding or protocol resolution.
