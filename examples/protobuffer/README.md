# Protobuf server-driven UI — one source, two runtimes

A single Clojure server, [`server.clj`](server.clj), describes two UI screens as
`native_ui.v2.UiScreen` Protocol Buffers messages ([`widgets.proto`](widgets.proto))
and serves them over HTTP. A Flutter client renders whatever the server sends.

The same `server.clj` runs on both runtimes:

- **native** — compiled by `clojure-native` against the built-in `cljn.io`,
  `cljn.pedestal.connector` and `cljn.pedestal.service` namespaces;
- **JVM** — run by `clojure.main` with the stand-ins in [`jvm/`](jvm/), which
  implement the subset of those namespaces the example uses on top of the JDK
  `com.sun.net.httpserver` server (single worker thread, `SOMAXCONN` listen
  backlog of 4096 as in the native listener since #344, `Connection: close`,
  empty 404/405 bodies, like the native server).

The JVM stand-ins exist only for this comparison; they are not a port of the
compiler's `cljn.*` modules.

## Routes

| Route | Response |
| --- | --- |
| `GET /health` | `200 text/plain` `OK` |
| `GET /v2/screen` | `200 application/x-protobuf`, home screen |
| `GET /v2/screen/details` | `200 application/x-protobuf`, details screen |
| other path / other method | `404` / `405`, empty body |

Both screen payloads are serialized once at startup. Responses carry
`Access-Control-Allow-Origin: *` so the Flutter web build can call the server.

## Run

From the repository root:

```bash
# Native (port 18081). Build inside the output directory: -o with a directory
# component is not supported yet (#339).
cargo build --release -p clojure-native-cli
mkdir -p target/protobuf-poc
(cd target/protobuf-poc && ../release/clojure-native build \
  ../../examples/protobuffer/server.clj -o server-native)
target/protobuf-poc/server-native

# JVM (port 18082)
PORT=18082 clojure -Sdeps '{:paths ["examples/protobuffer/jvm"]}' \
  -M examples/protobuffer/server.clj
```

## Equivalence gate

[`equivalence-gate.sh`](equivalence-gate.sh) builds the native server, starts
both runtimes, and fails unless every route returns the same status, compared
headers and byte-identical body, and both screen payloads decode with `protoc`:

```bash
examples/protobuffer/equivalence-gate.sh            # artifacts in target/protobuf-poc
examples/protobuffer/equivalence-gate.sh --native-bin PATH
```

It needs `java`, the Clojure CLI, `curl` and `protoc`, and runs on demand, not in
CI. Run it before any Native × JVM measurement so throughput is only compared
between servers that answer identically.

## Flutter client (web and Linux desktop)

[`flutter_web/`](flutter_web/) reads the server address from the `API_URL`
compile-time define (default `http://127.0.0.1:18081`, the native server):

```bash
cd examples/protobuffer/flutter_web
flutter pub get
flutter run -d chrome --dart-define=API_URL=http://127.0.0.1:18081   # native
flutter run -d linux  --dart-define=API_URL=http://127.0.0.1:18082   # JVM
```

`flutter test` covers the widget renderer with fixed trees, without a server.

## Dart command-line client

[`dart_client/`](dart_client/) fetches both screens, applies the same checks as
the Flutter client (status 200, `application/x-protobuf`, at most 1 MiB, schema
version 2, root widget) and prints each widget tree; it exits with status 1 on
the first violation. The base URL comes from the argument, then `API_URL`, then
`http://127.0.0.1:18081`:

```bash
cd examples/protobuffer/dart_client
dart pub get
dart run bin/screen_client.dart                         # native
dart run bin/screen_client.dart http://127.0.0.1:18082  # JVM
```

The Dart code under `flutter_web/lib/proto/` and `dart_client/lib/proto/` is
generated from `widgets.proto` with `protoc --dart_out`.

## Plans

The benchmark protocol and the optimization plan for this workload, with the
first execution's results, are kept in Portuguese under
[`external_plan/`](../../external_plan/).

## Benchmark

The memory-controlled Native × JVM HTTP benchmark built on this example is
tracked in epic [#333](https://github.com/EwertonDCSilv/clojure-compiler/issues/333).
