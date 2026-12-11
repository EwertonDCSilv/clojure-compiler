"""Extraction and rendering contracts of the wiki code-reference generator."""

from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "wiki_reference"))

from c_items import scan_c_file  # noqa: E402
from clj_items import scan_clj_file  # noqa: E402
from generate import build_folders, owning_folder  # noqa: E402
from pages import page_name, render_docs  # noqa: E402
from rust_items import scan_rust_file  # noqa: E402
from script_items import scan_python_file, scan_shell_file  # noqa: E402
import xref  # noqa: E402


class SourceFixture(unittest.TestCase):
    """Write small source files into a temporary checkout."""

    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory()
        self.addCleanup(self.scratch.cleanup)
        self.root = Path(self.scratch.name)

    def write(self, path, text):
        """Create `path` under the temporary root and return its relative path."""
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
        return path


class CExtraction(SourceFixture):
    """C definitions, including one-line bodies with casts, keep their contracts."""

    def test_functions_prototypes_and_comments(self):
        path = self.write("rt.c", "/*\n * Subsystem header.\n */\n"
                                  "static void helper(void);\n"
                                  "/* Restore the stack base. */\n"
                                  "void leave(Value base) { sp = (size_t)base; }\n"
                                  "static int helper(void) {\n    if (x) { return 1; }\n"
                                  "    return \"}\"[0];\n}\n")
        source = scan_c_file(self.root, path)
        self.assertEqual(source.header, "Subsystem header.")
        self.assertEqual([(item.name, item.line, item.end_line) for item in source.items],
                         [("leave", 6, 6), ("helper", 7, 10)])
        self.assertEqual(source.items[0].docs, "Restore the stack base.")
        self.assertEqual(source.items[1].visibility, "static")


class ClojureExtraction(SourceFixture):
    """Clojure definitions keep docstrings, arities and private markers."""

    def test_definitions(self):
        path = self.write("core.clj", ";; Core header.\n"
                                      "(defn f \"Adds.\" ([a] a) ([a b] (+ a b)))\n"
                                      "(defn- g [x] (str \"(\" x))\n"
                                      "(defprotocol P (m [this] \"Method doc.\"))\n")
        source = scan_clj_file(self.root, path)
        self.assertEqual(source.header, "Core header.")
        names = [(item.kind, item.name, item.visibility) for item in source.items]
        self.assertEqual(names, [("defn", "f", "public"), ("defn-", "g", "private"),
                                 ("defprotocol", "P", "public")])
        self.assertEqual(source.items[0].signature, "(defn f [a])\n(defn f [a b])")
        self.assertEqual(source.items[2].members[0].docs, "Method doc.")


class RustAndShellFallback(SourceFixture):
    """Files outside rustdoc targets are still enumerated with their docs."""

    def test_rust_tests_and_shell_functions(self):
        rust = self.write("t.rs", "//! Module doc.\n/// Helper doc.\nfn helper() {}\n"
                                  "#[test]\nfn checks() {\n    helper();\n}\n")
        source = scan_rust_file(self.root, rust)
        self.assertEqual(source.header, "Module doc.")
        self.assertEqual([(item.kind, item.name, item.docs) for item in source.items],
                         [("fn", "helper", "Helper doc."), ("test", "checks", "")])
        shell = self.write("s.sh", "#!/bin/sh\n# Script header.\n\n# Prints.\nsay() {\n  echo hi\n}\n")
        script = scan_shell_file(self.root, shell)
        self.assertEqual(script.header, "Script header.")
        self.assertEqual([(item.name, item.docs, item.end_line) for item in script.items],
                         [("say", "Prints.", 7)])


class TestClassification(SourceFixture):
    """Python and C test cases are tests, not undocumented functions; helpers stay functions."""

    def test_python_test_cases_and_c_test_functions(self):
        python = self.write("t.py", '"""Doc."""\nimport unittest\n\n\ndef helper():\n    """Helps."""\n\n\n'
                                    "class Checks(unittest.TestCase):\n    def setUp(self):\n        pass\n\n"
                                    "    def reference(self):\n        pass\n\n"
                                    "    def test_one(self):\n        pass\n\n\ndef test_free():\n    pass\n\n\n"
                                    "class More(Checks):\n    def test_two(self):\n        pass\n")
        kinds = [(item.kind, item.name) for item in scan_python_file(self.root, python).items]
        self.assertEqual(kinds, [("py function", "helper"), ("test", "Checks"), ("test", "setUp"),
                                 ("py function", "reference"), ("test", "test_one"),
                                 ("test", "test_free"), ("test", "More"), ("test", "test_two")])
        c = self.write("unit.c", "static void test_alloc(void) {\n}\nstatic int helper(void) { return 0; }\n")
        self.assertEqual([(item.kind, item.name) for item in scan_c_file(self.root, c).items],
                         [("test", "test_alloc"), ("c function", "helper")])


class CrossReferenceRules(SourceFixture):
    """Callers are recorded only where the reference is lexically and structurally valid."""

    def test_calls_respect_syntax_visibility_and_crates(self):
        self.write("src/compiler/clojure-a/Cargo.toml", "[package]\nname = \"clojure-a\"\n")
        self.write("src/compiler/clojure-b/Cargo.toml",
                   "[package]\nname = \"clojure-b\"\n[dependencies]\nclojure-a.workspace = true\n")
        a = self.write("src/compiler/clojure-a/src/lib.rs",
                       "pub fn shared_api() {}\nfn hidden() {}\n")
        b = self.write("src/compiler/clojure-b/src/lib.rs",
                       "fn user() {\n    shared_api();\n    hidden();\n    let shared_api = 1;\n}\n")
        sources = {a: scan_rust_file(self.root, a), b: scan_rust_file(self.root, b)}
        refs = xref.build(self.root, sources)
        api = sources[a].items[0]
        hidden = sources[a].items[1]
        self.assertEqual([(ref.path, ref.item, ref.line) for ref in refs.callers[xref.key(a, api)]],
                         [(b, "user", 2)])
        self.assertEqual(refs.callers.get(xref.key(a, hidden), []), [])

    def test_crate_without_dependency_is_not_linked(self):
        self.write("src/compiler/clojure-a/Cargo.toml", "[package]\nname = \"clojure-a\"\n")
        self.write("src/compiler/clojure-c/Cargo.toml", "[package]\nname = \"clojure-c\"\n")
        a = self.write("src/compiler/clojure-a/src/lib.rs", "pub fn shared_api() {}\n")
        c = self.write("src/compiler/clojure-c/src/lib.rs", "fn other() {\n    shared_api();\n}\n")
        sources = {a: scan_rust_file(self.root, a), c: scan_rust_file(self.root, c)}
        refs = xref.build(self.root, sources)
        self.assertEqual(refs.callers.get(xref.key(a, sources[a].items[0]), []), [])


class Pages(unittest.TestCase):
    """Page names, folder collapsing and doc rendering follow the wiki contract."""

    def test_page_names_avoid_extensions(self):
        self.assertEqual(page_name("src/compiler/clojure-reader/src/lib.rs"), "clojure-reader-src-lib_rs")
        self.assertEqual(page_name("src/stdlib/clojure/string.clj"), "stdlib-clojure-string_clj")
        self.assertEqual(page_name(""), "Code-Reference")

    def test_data_trees_collapse(self):
        self.assertEqual(owning_folder("tests/conformance/a/b/c/d.clj"), "tests/conformance/a/b")
        self.assertEqual(owning_folder("src/x/tests/fixtures/y/z.clj"), "src/x/tests/fixtures")
        folders = build_folders(["src/a/b.rs", "tests/conformance/l/c/k/case.clj"])
        self.assertIn("src", folders[""].subfolders)
        self.assertIn("src/a", folders["src"].subfolders)
        self.assertEqual(folders["tests/conformance/l/c"].listed_only, {".clj": 1})

    def test_rustdoc_markup_becomes_wiki_markdown(self):
        docs = "See [`Span`] and [Form](crate::Form).\n\n# Examples\n\n```\n# use x;\nrun();\n```"
        self.assertEqual(render_docs(docs, "Rust"),
                         "See `Span` and Form.\n\n#### Examples\n\n```rust\nrun();\n```")


if __name__ == "__main__":
    unittest.main()
