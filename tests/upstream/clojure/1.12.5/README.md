# Pinned Clojure 1.12.5 reader tests

Tracking: [#88](https://github.com/EwertonDCSilv/clojure-compiler/issues/88), epic #9.
Ported cases: [`level-a-syntax/official-reader`](../../../conformance/level-a-syntax/official-reader/).

## Contents

- `test/clojure/test_clojure/reader.cljc`: the official reader test namespace of
  Clojure 1.12.5, copied byte for byte from tag `clojure-1.12.5` (commit
  `3bc2b3e91fdff462620d84bbdfd40379d9c562e5`). Its notices are unchanged.
- `epl-v10.html`: the Eclipse Public License 1.0 text from the same commit, which
  covers the copied file.
- `manifest.json`: repository, tag, commit, and the SHA-256 of every file here.
  The `clojure-test-support` unit test `pinned_official_reader_tests_match_their_manifest`
  fails when a file and its recorded hash disagree.

The pinned file is the source of record for the port, not an executable input:
it depends on `clojure.test`, `clojure.test.generative`, `java.io.File`, runtime
`read-string` with reader options and JVM classes the native compiler does not
provide. Each assertion that exercises the reader is ported to a conformance case
under `level-a-syntax/official-reader/`, whose `reason` names the `deftest` and
the source line it comes from. The case inventory in the conformance README lists
what is ported and why the rest is not.

## Updating

Change the pin only with a deliberate Clojure version update: copy the new file
from the new tag, update `manifest.json` with the tag, commit and hashes, and
re-run the JVM oracle over the ported cases.
