#!/usr/bin/env python3
"""Offline integrity contracts for the Pedestal source/dependency inventory."""

import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile
import subprocess
import sys

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "pedestal_audit", ROOT / "scripts/pedestal-upstream-audit.py"
)
AUDIT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(AUDIT)


class Integrity(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / "demo.clj"
        self.source.write_text("(ns demo)\n")
        self.lock = self.root / "manifest.json"
        self.data = {
            "schema": 1,
            "roots": ["demo/demo"],
            "artifacts": [{"coordinate": "demo/demo", "version": "1",
                           "dependencies": [], "jar_sha256": "a" * 64}],
            "namespaces": [{"name": "demo", "artifact": "demo/demo",
                            "requires": [], "source_sha256": self.digest()}],
            "entries": [{"namespace": "demo", "path": "demo.clj"}],
        }

    def digest(self):
        """SHA-256 of the fixture source."""
        return hashlib.sha256(self.source.read_bytes()).hexdigest()

    def write(self):
        """Write the fixture manifest."""
        self.lock.write_text(json.dumps(self.data))

    def test_valid_lock_and_source(self):
        self.write()
        self.assertEqual(AUDIT.verify(self.lock)["schema"], 1)

    def test_changed_source_is_rejected(self):
        self.write()
        self.source.write_text("(ns altered)\n")
        with self.assertRaisesRegex(ValueError, "source hash"):
            AUDIT.verify(self.lock)

    def test_unpinned_artifact_dependency_is_rejected(self):
        self.data["artifacts"][0]["dependencies"] = ["missing/library"]
        self.write()
        with self.assertRaisesRegex(ValueError, "unpinned dependency"):
            AUDIT.verify(self.lock)

    def test_unsafe_source_path_is_rejected(self):
        self.data["entries"][0]["path"] = "../outside.clj"
        self.write()
        with self.assertRaisesRegex(ValueError, "unsafe path"):
            AUDIT.verify(self.lock)

    def test_duplicate_coordinates_are_rejected(self):
        self.data["artifacts"].append(self.data["artifacts"][0].copy())
        self.write()
        with self.assertRaisesRegex(ValueError, "duplicate artifact"):
            AUDIT.verify(self.lock)

    def test_unrecorded_namespace_edge_is_rejected(self):
        self.data["namespaces"][0]["requires"] = ["missing.namespace"]
        self.write()
        with self.assertRaisesRegex(ValueError, "unrecorded namespace dependency"):
            AUDIT.verify(self.lock)

    def test_missing_source_is_rejected(self):
        self.write()
        self.source.unlink()
        with self.assertRaisesRegex(ValueError, "source hash"):
            AUDIT.verify(self.lock)

    def test_cached_archive_and_its_source_are_verified(self):
        jar = self.root / "demo.jar"
        with zipfile.ZipFile(jar, "w") as archive:
            archive.writestr("demo.clj", self.source.read_bytes())
        pom = self.root / "demo.pom"
        pom.write_text("<project/>")
        self.data["artifacts"][0].update({
            "jar": "demo.jar", "pom": "demo.pom",
            "jar_sha256": AUDIT.digest(jar.read_bytes()),
            "pom_sha256": AUDIT.digest(pom.read_bytes()),
        })
        self.data["namespaces"][0]["resource"] = "demo.clj"
        self.write()
        AUDIT.verify(self.lock, self.root)
        jar.write_bytes(b"changed archive")
        with self.assertRaisesRegex(ValueError, "artifact hash mismatch"):
            AUDIT.verify(self.lock, self.root)

    def test_gap_diagnostic_is_preserved_and_path_normalized(self):
        result = subprocess.CompletedProcess([], 1, "", f"error[E0012]: regex\n --> {ROOT}/demo.clj:3:4\n")
        with patch.object(AUDIT.subprocess, "run", return_value=result):
            value = AUDIT.measure(Path("compiler"), "read", self.source, self.root / "out")
        self.assertEqual(value["status"], "gap")
        self.assertEqual(value["code"], "E0012")
        self.assertIn("./demo.clj:3:4", value["diagnostic"])

    def test_crash_and_timeout_are_tool_failures(self):
        with patch.object(AUDIT.subprocess, "run", return_value=subprocess.CompletedProcess([], -11, "", "")):
            with self.assertRaisesRegex(ValueError, "tool failure"):
                AUDIT.measure(Path("compiler"), "build", self.source, self.root / "out")
        with patch.object(AUDIT.subprocess, "run", side_effect=subprocess.TimeoutExpired([], 30)):
            with self.assertRaisesRegex(ValueError, "timeout"):
                AUDIT.measure(Path("compiler"), "read", self.source, self.root / "out")
        with patch.object(AUDIT.subprocess, "run", return_value=subprocess.CompletedProcess([], 1, "", "")):
            with self.assertRaisesRegex(ValueError, "missing diagnostic"):
                AUDIT.measure(Path("compiler"), "read", self.source, self.root / "out")

    def test_versioned_corpus_integrity_and_baseline(self):
        lock = AUDIT.verify(AUDIT.CORPUS / "manifest.json")
        baseline = json.loads((AUDIT.CORPUS / "native-baseline.json").read_text())
        self.assertEqual({e["namespace"] for e in lock["entries"]},
                         {e["namespace"] for e in baseline["observations"]})
        roles = [e["role"] for e in lock["entries"]]
        self.assertEqual(roles.count("pinned-dependency"), 59)
        self.assertEqual(len(lock["entries"]), 65)
        licensed = {e["namespace"]: e["license"] for e in lock["entries"] if "license" in e}
        clj_commons = {"clj-commons.ansi", "clj-commons.pretty-impl",
                       "clj-commons.format.exceptions", "clj-commons.format.table"}
        self.assertEqual({n for n in licensed if n.startswith("clj-commons.")}, clj_commons)
        self.assertEqual(len([n for n in licensed if n.startswith("ring.")]), 21)
        self.assertEqual(licensed["ring.util.codec"], "licenses/ring-ring-codec/LICENSE")
        self.assertEqual(licensed["ring.util.response"], "licenses/ring-ring-core/LICENSE")
        self.assertEqual(set(licensed.values()), {"licenses/org.clj-commons-pretty/LICENSE",
                                                  "licenses/ring-ring-codec/LICENSE",
                                                  "licenses/ring-ring-core/LICENSE"})
        self.assertEqual(len(lock["artifacts"]), 41)
        self.assertEqual(len(lock["namespaces"]), 90)
        self.assertEqual(baseline["boundaries"], AUDIT.boundaries(lock))
        self.assertEqual(baseline["boundaries"]["clojure.edn"], "native-stdlib")
        self.assertEqual(baseline["boundaries"]["clojure.string"], "native-stdlib")
        self.assertEqual(baseline["boundaries"]["clojure.java.io"], "native-stdlib")
        self.assertEqual(baseline["boundaries"]["clojure.set"], "native-stdlib")
        self.assertEqual(baseline["boundaries"]["clojure.pprint"], "native-stdlib")
        self.assertEqual(baseline["boundaries"]["clojure.walk"], "native-stdlib")
        self.assertEqual(baseline["boundaries"]["clojure.core.async"], "external")
        self.assertNotIn("clj-commons.ansi", baseline["boundaries"])
        self.assertNotIn("ring.util.response", baseline["boundaries"])
        self.assertEqual(baseline["boundaries"]["cognitect.transit"], "external")

    def test_ring_artifacts_are_pinned_with_their_mit_licenses(self):
        self.assertEqual(AUDIT.pin_policy("ring/ring-core"),
                         (True, "licenses/ring-ring-core/LICENSE"))
        self.assertEqual(AUDIT.pin_policy("ring/ring-codec"),
                         (True, "licenses/ring-ring-codec/LICENSE"))
        self.assertEqual(AUDIT.pin_policy("com.cognitect/transit-clj"), (False, None))

    def dependency_lock(self, dependency_source):
        """A manifest whose entry requires one Pedestal and one external namespace."""
        m2 = self.root / "m2"
        m2.mkdir()
        jar = m2 / "demo.jar"
        with zipfile.ZipFile(jar, "w") as archive:
            archive.writestr("demo/dep.clj", dependency_source)
        pom = m2 / "demo.pom"
        pom.write_text("<project/>")
        real = b"(ns demo.dep)\n"
        self.data["artifacts"] = [
            {"coordinate": "io.pedestal/demo", "version": "1", "dependencies": [],
             "jar": "demo.jar", "pom": "demo.pom", "jar_sha256": AUDIT.digest(jar.read_bytes()),
             "pom_sha256": AUDIT.digest(pom.read_bytes())},
            {"coordinate": "other/ext", "version": "1", "dependencies": [], "jar_sha256": "b" * 64},
            {"coordinate": "org.clojure/clojure", "version": "1", "dependencies": [], "jar_sha256": "c" * 64},
        ]
        self.data["roots"] = ["io.pedestal/demo"]
        self.data["namespaces"] = [
            {"name": "demo", "artifact": "io.pedestal/demo", "requires": ["demo.dep", "ext.lib", "clojure.datafy", "clojure.edn"],
             "source_sha256": self.digest()},
            {"name": "demo.dep", "artifact": "io.pedestal/demo", "requires": [], "resource": "demo/dep.clj",
             "source_sha256": AUDIT.digest(real)},
            {"name": "ext.lib", "artifact": "other/ext", "requires": [], "source_sha256": "d" * 64},
            {"name": "clojure.datafy", "artifact": "org.clojure/clojure", "requires": [], "source_sha256": "e" * 64},
            {"name": "clojure.edn", "artifact": "org.clojure/clojure", "requires": [], "source_sha256": "f" * 64},
        ]
        self.data["entries"] = [{"namespace": "demo", "path": "demo.clj", "role": "native-source-candidate"}]
        self.write()
        return m2

    def test_pin_sources_extracts_only_verified_pedestal_dependencies(self):
        m2 = self.dependency_lock(b"(ns demo.dep)\n")
        lock = AUDIT.pin_sources(self.lock, m2)
        self.assertEqual((self.root / "demo/dep.clj").read_bytes(), b"(ns demo.dep)\n")
        self.assertEqual([(e["namespace"], e["role"]) for e in lock["entries"]],
                         [("demo", "native-source-candidate"), ("demo.dep", "pinned-dependency")])
        self.assertFalse((self.root / "ext").exists())
        self.assertEqual(AUDIT.pin_sources(self.lock, m2)["entries"], lock["entries"])

    def test_pin_sources_rejects_archive_bytes_that_differ_from_the_manifest(self):
        m2 = self.dependency_lock(b"(ns demo.dep) ; altered\n")
        with self.assertRaisesRegex(ValueError, "archive source hash"):
            AUDIT.pin_sources(self.lock, m2)
        self.assertFalse((self.root / "demo/dep.clj").exists())

    def test_boundaries_classify_unpinned_reachable_namespaces(self):
        m2 = self.dependency_lock(b"(ns demo.dep)\n")
        lock = AUDIT.pin_sources(self.lock, m2)
        self.assertEqual(AUDIT.boundaries(lock), {
            "clojure.edn": "native-stdlib", "clojure.datafy": "platform", "ext.lib": "external",
        })

    def test_native_java_io_is_not_a_platform_boundary(self):
        self.dependency_lock(b"(ns demo.dep)\n")
        self.data["namespaces"][0]["requires"].append("clojure.java.io")
        self.data["namespaces"].append({
            "name": "clojure.java.io", "artifact": "org.clojure/clojure",
            "requires": [], "source_sha256": "f" * 64,
        })
        self.assertEqual(AUDIT.boundaries(self.data)["clojure.java.io"], "native-stdlib")

    def test_build_uses_the_corpus_as_source_root(self):
        calls = []
        def fake_run(command, **_):
            """Record `command` instead of running it."""
            calls.append(command)
            return subprocess.CompletedProcess(command, 0, "", "")
        with patch.object(AUDIT.subprocess, "run", side_effect=fake_run):
            AUDIT.measure(Path("compiler"), "build", self.source, self.root / "out", self.root)
        self.assertEqual(calls[0][-2:], ["--source-path", str(self.root)])

    def hygiene(self, relative, text):
        """Write `text` at `relative` and run the file hygiene check on it."""
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return subprocess.run([str(ROOT / "scripts/check-file-hygiene.sh"), relative],
                              cwd=self.root, capture_output=True, text=True)

    def test_pinned_source_keeps_its_original_whitespace(self):
        result = self.hygiene("tests/upstream/pedestal/test/io/pedestal/example.clj", "(ns example)  \n")
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_pinned_ring_source_keeps_its_original_whitespace(self):
        result = self.hygiene("tests/upstream/pedestal/test/ring/util/example.clj", "(ns example)  \n")
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_pinned_source_still_rejects_conflict_markers(self):
        result = self.hygiene("tests/upstream/pedestal/test/io/pedestal/example.clj", "<<<<<<< HEAD\n")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("merge-conflict marker", result.stderr)

    def test_corpus_documentation_still_checks_whitespace(self):
        result = self.hygiene("tests/upstream/pedestal/test/README.md", "documentation  \n")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("trailing whitespace", result.stderr)


DIAGNOSTIC = """error[E0101]: função não resolvida: floorDiv
  --> ./tests/x/pretty_impl.clj:31:19
31 |         max-width (Math/floorDiv ^long remaining 2)]
                       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  help: defina-a com defn, use uma primitiva, um local ou um fn

error[E0101]: função não resolvida: reduced
  --> ./tests/x/pretty_impl.clj:24:17
24 |                 (reduced c)))
                     ^^^^^^^^^^^

error[E0101]: função não resolvida: StringBuilder.
  --> ./tests/x/pretty_impl.clj:7:14
7 |     (let [sb (StringBuilder. (int x))]
                 ^^^^^^^^^^^^^^^^^^^^^^^^

error[E0101]: função não resolvida: .append
  --> ./tests/x/ansi.clj:9:3
9 |   (.append sb x)
      ^^^^^^^^^^^^^^

error[E0101]: símbolo não resolvido: Object
  --> ./tests/x/ansi.clj:12:18
12 |   (extend-type Object P (f [x] x))
                    ^^^^^^

error[E0100]: literal regex ainda não é compilável
  --> ./tests/x/ansi.clj:14:12
14 |   (re-find #"a" s)
                ^^^^

error[E0101]: função não resolvida: re-matches
  --> ./tests/x/ansi.clj:15:3
15 |   (re-matches p s)
      ^^^^^^^^^^^^^^^^

error[E0100]: def/defn só é permitido no nível de topo
  --> ./tests/x/ansi.clj:16:3
16 |   (defn inner [] 1)
      ^^^^^^^^^^^^^^^^^
"""


class GapInventory(unittest.TestCase):
    def test_every_error_is_extracted_with_the_subject_at_its_span(self):
        gaps = AUDIT.diagnostic_gaps(DIAGNOSTIC, {})
        subjects = [(gap["code"], gap["class"], gap["subject"]) for gap in gaps]
        self.assertEqual(subjects, [
            ("E0100", "language", "def/defn só é permitido no nível de topo"),
            ("E0100", "regex", "literal regex ainda não é compilável"),
            ("E0101", "host", ".append"),
            ("E0101", "host", "Math/floorDiv"),
            ("E0101", "host", "Object"),
            ("E0101", "host", "StringBuilder."),
            ("E0101", "language", "reduced"),
            ("E0101", "regex", "re-matches"),
        ])

    def test_missing_namespaces_are_classified_by_their_boundary(self):
        boundaries = {"clojure.core.async.impl.protocols": "external",
                      "cognitect.transit": "external", "clojure.datafy": "platform"}
        cases = {"clojure.core.async.impl.protocols": "async", "cognitect.transit": "external",
                 "clojure.datafy": "language"}
        for namespace, expected in cases.items():
            gaps = AUDIT.diagnostic_gaps(f"namespace não encontrado no source-path: {namespace}\n", boundaries)
            self.assertEqual(gaps, [{"code": None, "class": expected, "subject": namespace, "count": 1}])

    def test_repeated_errors_are_counted_once_per_subject(self):
        twice = DIAGNOSTIC.split("\n\n")[1] + "\n\n" + DIAGNOSTIC.split("\n\n")[1]
        self.assertEqual(AUDIT.diagnostic_gaps(twice, {}),
                         [{"code": "E0101", "class": "language", "subject": "reduced", "count": 2}])

    def test_interop_types_and_regex_helpers_are_not_language_gaps(self):
        text = """error[E0100]: tipo desconhecido em extend-type: Double
  --> ./x.clj:3:3
3 |   (extend-protocol P Double (f [x] x))
      ^^^^^^^^^^^^^^^^

error[E0101]: função não resolvida: ..
  --> ./x.clj:4:3
4 |   (.. x y z)
      ^^^^^^^^^^

error[E0101]: função não resolvida: split
  --> ./x.clj:5:3
5 |   (str/split s #"a")
      ^^^^^^^^^^^^^^^^^^
"""
        gaps = [(gap["class"], gap["subject"]) for gap in AUDIT.diagnostic_gaps(text, {})]
        self.assertEqual(gaps, [("host", "Double"), ("host", ".."), ("regex", "str/split")])

    def test_host_registry_diagnostics_are_host_gaps_named_as_written(self):
        text = """error[E0140]: classe do host não suportada: StringBuilder
  --> ./x.clj:2:12
2 |   (let [sb (StringBuilder. (int x))]
               ^^^^^^^^^^^^^^^^^^^^^^^^

error[E0140]: classe do host não suportada: Math
  --> ./x.clj:3:3
3 |   (Math/floorDiv a b)
      ^^^^^^^^^^^^^^^^^^^

error[E0140]: classe do host não suportada: Foo
  --> ./x.clj:4:3
4 |   (new Foo)
      ^^^^^^^^^

error[E0141]: membro do host não suportado: .append com 1 argumento(s)
  --> ./x.clj:5:3
5 |   (.append sb "x")
      ^^^^^^^^^^^^^^^^
"""
        gaps = [(gap["code"], gap["class"], gap["subject"]) for gap in AUDIT.diagnostic_gaps(text, {})]
        self.assertEqual(gaps, [("E0140", "host", "Foo"), ("E0140", "host", "Math/floorDiv"),
                                ("E0140", "host", "StringBuilder."), ("E0141", "host", ".append")])

    def test_summary_counts_sources_per_subject_and_lists_language_first(self):
        observations = [
            {"namespace": "a", "steps": [{"gaps": [
                {"code": "E0101", "class": "language", "subject": "reduced", "count": 2},
                {"code": "E0101", "class": "host", "subject": "StringBuilder.", "count": 1}]}]},
            {"namespace": "b", "steps": [{"gaps": [
                {"code": "E0101", "class": "language", "subject": "reduced", "count": 1}]}]},
            {"namespace": "c", "steps": [{"gaps": []}]},
        ]
        inventory = AUDIT.gap_inventory(observations)
        self.assertEqual(inventory["language"], {"reduced": 2})
        self.assertEqual(inventory["host"], {"StringBuilder.": 1})
        text = AUDIT.summary_markdown({"language": {"a": 1, "z": 3}, "host": {}})
        self.assertLess(text.index("`z`"), text.index("`a`"))
        text = AUDIT.summary_markdown(inventory)
        self.assertLess(text.index("language"), text.index("host"))
        self.assertIn("| `reduced` | 2 |", text)

    def test_measure_records_gaps_from_the_untruncated_diagnostic(self):
        long_tail = DIAGNOSTIC + ("x" * 4096)
        completed = subprocess.CompletedProcess([], 1, "", long_tail)
        with patch.object(AUDIT.subprocess, "run", return_value=completed):
            step = AUDIT.measure(Path("cljn"), "build", Path("demo.clj"), Path("app"))
        self.assertEqual(len(step["diagnostic"]), 2048)
        self.assertEqual(len(step["gaps"]), 8)


class LicensedPins(unittest.TestCase):
    """Third-party sources are pinned only together with their license text."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / "demo.clj").write_text("(ns demo)\n")
        m2 = self.root / "m2"
        m2.mkdir()
        self.m2 = m2
        jar = m2 / "ext.jar"
        with zipfile.ZipFile(jar, "w") as archive:
            archive.writestr("ext/lib.clj", b"(ns ext.lib)\n")
        self.lock = self.root / "manifest.json"
        self.lock.write_text(json.dumps({
            "schema": 1,
            "roots": ["io.pedestal/demo"],
            "artifacts": [
                {"coordinate": "io.pedestal/demo", "version": "1", "dependencies": [], "jar_sha256": "a" * 64},
                {"coordinate": "other/ext", "version": "1", "dependencies": [], "jar": "ext.jar",
                 "jar_sha256": AUDIT.digest(jar.read_bytes())},
            ],
            "namespaces": [
                {"name": "demo", "artifact": "io.pedestal/demo", "requires": ["ext.lib"],
                 "source_sha256": AUDIT.digest((self.root / "demo.clj").read_bytes())},
                {"name": "ext.lib", "artifact": "other/ext", "requires": [], "resource": "ext/lib.clj",
                 "source_sha256": AUDIT.digest(b"(ns ext.lib)\n")},
            ],
            "entries": [{"namespace": "demo", "path": "demo.clj", "role": "native-source-candidate"}],
        }))

    def test_licensed_external_sources_are_pinned_with_their_license(self):
        license_path = self.root / "licenses/ext/LICENSE"
        license_path.parent.mkdir(parents=True)
        license_path.write_text("license text\n")
        with patch.dict(AUDIT.PINNABLE_ARTIFACTS, {"other/ext": "licenses/ext/LICENSE"}):
            lock = AUDIT.pin_sources(self.lock, self.m2)
        self.assertEqual(lock["entries"][-1], {"namespace": "ext.lib", "path": "ext/lib.clj",
                                               "role": "pinned-dependency",
                                               "license": "licenses/ext/LICENSE"})
        self.assertEqual(AUDIT.boundaries(lock), {})
        license_path.unlink()
        with self.assertRaisesRegex(ValueError, "missing license"):
            AUDIT.verify(self.lock)

    def test_a_licensed_artifact_without_its_license_file_is_not_pinned(self):
        with patch.dict(AUDIT.PINNABLE_ARTIFACTS, {"other/ext": "licenses/ext/LICENSE"}):
            with self.assertRaisesRegex(ValueError, "missing license"):
                AUDIT.pin_sources(self.lock, self.m2)
        self.assertFalse((self.root / "ext/lib.clj").exists())

    def test_unlisted_external_artifacts_stay_external(self):
        lock = AUDIT.pin_sources(self.lock, self.m2)
        self.assertEqual([e["namespace"] for e in lock["entries"]], ["demo"])
        self.assertEqual(AUDIT.boundaries(lock), {"ext.lib": "external"})


if __name__ == "__main__":
    unittest.main()
