#!/usr/bin/env python3
"""Offline unit contracts for scripts/compat_analysis.

Covers the pure layers: reader, namespace model, scanner, structural rules,
probe generation and classification, mask stubs, diagnostic parsing, and the
differential classifier. Nothing here runs the native compiler or the JVM.
"""

from pathlib import Path
import sys
import tempfile
import textwrap
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "compat_analysis"))

import catalog  # noqa: E402
import cli  # noqa: E402
import differential  # noqa: E402
import lint  # noqa: E402
import mask  # noqa: E402
import native  # noqa: E402
import project  # noqa: E402
import report  # noqa: E402
import reader  # noqa: E402
import scan  # noqa: E402


def read_one(text: str, features: frozenset[str] = frozenset({"clj"})) -> reader.Node:
    """The single top-level form of `text`."""
    forms = reader.read_all(text, features)
    assert len(forms) == 1, forms
    return forms[0]


class ProjectCase(unittest.TestCase):
    """A temporary source root with helpers to write namespaces."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def write(self, ns: str, body: str) -> Path:
        """Write namespace `ns` with `body` and return its path."""
        path = self.root / (ns.replace(".", "/").replace("-", "_") + ".clj")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(textwrap.dedent(body))
        return path

    def refs(self, *entries: str) -> tuple[project.Project, list, list[scan.Ref]]:
        """Project, namespaces and refs (with the macro-time closure) of `entries`."""
        proj = project.Project([self.root])
        namespaces = proj.closure(entries)
        core = project.load_core_vars()
        refs = [r for ns in namespaces for r in scan.scan_namespace(proj, ns, core)]
        return proj, namespaces, scan.macro_time_closure(refs)


class ReaderTests(unittest.TestCase):
    def test_positions_are_one_based_lines_and_columns(self):
        forms = reader.read_all("(a)\n  (b c)")
        self.assertEqual([(f.line, f.col) for f in forms], [(1, 1), (2, 3)])
        self.assertEqual(forms[1].start, 6)

    def test_quote_is_a_symbol_constituent(self):
        form = read_one("(children' x)")
        self.assertEqual(form.head_name(), "children'")

    def test_reader_conditional_picks_the_feature_branch(self):
        self.assertEqual(read_one("#?(:cljs 1 :clj 2)").value, "2")
        self.assertEqual(reader.read_all("#?(:cljs 1)"), [])

    def test_splicing_conditional_spreads_into_the_parent(self):
        form = read_one("[0 #?@(:clj [1 2])]")
        self.assertEqual([n.value for n in form.items], ["0", "1", "2"])

    def test_discard_and_comments_are_skipped(self):
        form = read_one("(a #_(ignored) ; note\n b)")
        self.assertEqual([n.value for n in form.items], ["a", "b"])

    def test_metadata_is_attached_not_read_as_an_item(self):
        form = read_one("(def ^:private x 1)")
        self.assertEqual([n.kind for n in form.items], ["symbol", "symbol", "number"])

    def test_unbalanced_input_raises_read_error(self):
        with self.assertRaises(reader.ReadError):
            reader.read_all("(a [b)")

    def test_symbol_parts_splits_namespace(self):
        self.assertEqual(reader.symbol_parts("str/join"), ("str", "join"))
        self.assertEqual(reader.symbol_parts("/"), (None, "/"))


class ProjectTests(ProjectCase):
    def test_ns_clauses_build_the_resolution_context(self):
        self.write("demo.core", """
            (ns demo.core
              (:require [clojure.string :as str] [demo.util :refer [helper]])
              (:import (java.io StringReader)))
            (defn run [] (helper))
            (defrecord Point [x y])
        """)
        ns = project.Project([self.root]).namespace("demo.core")
        self.assertEqual(ns.aliases["str"], "clojure.string")
        self.assertEqual(ns.refers["helper"], "demo.util")
        self.assertEqual(ns.imports["StringReader"], "java.io.StringReader")
        self.assertIn("run", ns.defs)
        self.assertTrue({"->Point", "map->Point"} <= set(ns.defs))

    def test_closure_orders_dependencies_first(self):
        self.write("demo.a", "(ns demo.a (:require [demo.b]))")
        self.write("demo.b", "(ns demo.b)")
        names = [n.name for n in project.Project([self.root]).closure(["demo.a"])]
        self.assertEqual(names, ["demo.b", "demo.a"])

    def test_core_inventory_lists_specials_and_macros(self):
        core = project.load_core_vars()
        self.assertEqual(core["if"][0], "special")
        self.assertEqual(core["when"][0], "macro")
        self.assertTrue(core["*out*"][1])


class ScanTests(ProjectCase):
    def kinds(self, refs: list[scan.Ref]) -> set[tuple[str, str]]:
        return {(r.kind, r.name) for r in refs}

    def test_locals_shadow_core_and_unknowns_are_reported(self):
        self.write("demo.core", """
            (ns demo.core)
            (defn f [first] (let [{:keys [a]} first] (first a) (missing a)))
        """)
        _, _, refs = self.refs("demo.core")
        found = self.kinds(refs)
        self.assertNotIn(("core-call", "first"), found)
        self.assertIn(("core-macro", "let"), found)
        self.assertTrue(any(r.name.endswith("missing") for r in refs if r.kind.startswith("unresolved")))

    def test_member_chain_macro_is_not_a_constructor(self):
        self.write("demo.core", "(ns demo.core)\n(defn f [x] (.. x (getClass) (getName)) (. x toString))\n")
        _, _, refs = self.refs("demo.core")
        self.assertFalse([r for r in refs if r.kind == "ctor"])
        self.assertIn(("core-macro", ".."), self.kinds(refs))

    def test_anonymous_fn_arguments_are_locals(self):
        self.write("demo.core", "(ns demo.core)\n(def g #(+ % %2))\n")
        _, _, refs = self.refs("demo.core")
        self.assertFalse([r for r in refs if r.kind.startswith("unresolved")])

    def test_macro_helpers_inherit_macro_time_context(self):
        self.write("demo.core", """
            (ns demo.core)
            (defn helper [x] (condp = x 1 :one :other))
            (defmacro m [x] (helper x))
            (defn use-it [] (m 1))
        """)
        _, _, refs = self.refs("demo.core")
        helper = [r for r in refs if r.name == "condp" and r.ctx == "macro-helper"]
        self.assertTrue(helper)
        self.assertEqual(helper[0].key()[3], "macro-time")

    def test_unused_macros_do_not_root_the_closure(self):
        self.write("demo.core", """
            (ns demo.core)
            (defn helper [x] (condp = x 1 :one :other))
            (defmacro m [x] (helper x))
        """)
        _, _, refs = self.refs("demo.core")
        self.assertFalse([r for r in refs if r.ctx == "macro-helper"])


class LintTests(ProjectCase):
    def test_transforming_template_is_not_a_do_wrapper(self):
        macro = read_one("(defmacro lazy [& body] `(do ~@(map f body)))")
        self.assertFalse(lint.template_is_do(macro))
        self.assertTrue(lint.template_is_do(read_one("(defmacro w [& body] `(do ~@body))")))

    def test_superclass_chain_is_nearest_first(self):
        chain = lint.superclasses("java.io.PushbackReader")
        self.assertEqual(chain[-1], "java.io.Reader")


class IssueIndexTests(unittest.TestCase):
    def test_macro_time_gaps_map_before_run_time_ones(self):
        index = report.IssueIndex()
        self.assertEqual(index.lookup("core-call|ffirst|1|macro-time"), "#1072")
        self.assertEqual(index.lookup("core-call|ffirst|1|runtime"), "#998")

    def test_runtime_messages_map_to_their_issue(self):
        index = report.IssueIndex()
        self.assertEqual(index.lookup("erro: protocolo não implementado para o tipo (método 4)"), "#1057")
        self.assertEqual(index.lookup("", "core-call|disj|2|runtime"), "#1074")

    def test_subclass_dispatch_skips_hierarchy_dispatched_classes(self):
        extend = scan.Ref("extend-class", "java.io.Reader", 0, "runtime", "n", "f.clj", 1, 1, "n/m")
        ctor = scan.Ref("ctor", "java.io.BufferedReader", 1, "runtime", "n", "f.clj", 2, 1, "n/m")
        emulated = scan.Ref("ctor", "java.io.PushbackReader", 1, "runtime", "n", "f.clj", 3, 1, "n/m")
        findings = lint.rule_protocol_subclass_dispatch([extend, ctor, emulated])
        self.assertEqual([(f.line, f.issue) for f in findings], [(2, "")])


class CatalogTests(unittest.TestCase):
    def probe_for(self, key, namespaces=frozenset()):
        probes = catalog.make_probes([key], namespaces)
        return probes[0] if probes else None

    def test_core_call_probe(self):
        probe = self.probe_for(("core-call", "ffirst", 1, "runtime"))
        self.assertIn("(clojure.core/ffirst a0)", probe.text)
        self.assertFalse(probe.shape_sensitive)

    def test_binding_macro_probe_gets_a_binding_vector(self):
        probe = self.probe_for(("core-macro", "when-let", 2, "runtime"))
        self.assertIn("(clojure.core/when-let [b0 a0] a1)", probe.text)
        self.assertTrue(probe.shape_sensitive)

    def test_project_vars_are_not_probed(self):
        self.assertIsNone(self.probe_for(("lib-call", "demo.core/run", 0, "runtime"),
                                         frozenset({"demo.core"})))

    def test_lib_probe_requires_its_namespace(self):
        probe = self.probe_for(("lib-call", "clojure.string/join", 1, "runtime"))
        self.assertEqual(probe.requires, ("clojure.string",))

    def test_shape_rejection_is_not_unsupported(self):
        probe = catalog.Probe(("core-macro", "as->", 1, "runtime"), "", shape_sensitive=True)
        diag = native.Diagnostic("error", "E0100", "aridade inválida")
        self.assertEqual(catalog.classify(probe, [diag])["status"], "supported")

    def test_unresolved_symbol_is_unsupported(self):
        probe = catalog.Probe(("core-call", "cycle", 1, "runtime"), "")
        diag = native.Diagnostic("error", "E0001", "símbolo não resolvido: cycle")
        self.assertEqual(catalog.classify(probe, [diag])["status"], "unsupported")

    def test_low_confidence_probe_is_a_lead(self):
        probe = catalog.Probe(("imethod", ".shiftLeft", 1, "runtime"), "", low_confidence=True)
        diag = native.Diagnostic("error", "E0001", "método não suportado")
        self.assertEqual(catalog.classify(probe, [diag])["status"], "lead")


class MaskTests(unittest.TestCase):
    def test_level_one_keeps_the_definition_name(self):
        stub = mask.stub_for(read_one("(defn f [x] (bad x))"), 1, set())
        self.assertIn("(defn f [& _]", stub)
        self.assertIn(mask.STUB_MESSAGE, stub)
        self.assertEqual(mask.stub_for(read_one("(def x (bad))"), 1, set()), "(def x nil)")

    def test_records_keep_their_fields(self):
        stub = mask.stub_for(read_one("(defrecord P [x y] Proto (m [_] 1))"), 1, set())
        self.assertEqual(stub, "(defrecord P [x y])")

    def test_do_and_wrapper_macros_unwrap(self):
        self.assertEqual(mask.stub_for(read_one("(do (def a 1))"), 1, set()), "UNWRAP")
        self.assertEqual(mask.stub_for(read_one("(wrap (def a 1))"), 1, {"wrap"}), "UNWRAP")

    def test_level_two_and_tests_become_nil(self):
        self.assertIsNone(mask.stub_for(read_one("(defn f [] 1)"), 2, set()))
        self.assertIsNone(mask.stub_for(read_one("(deftest t (is 1))"), 1, set()))

    def test_padding_preserves_line_count(self):
        self.assertEqual(mask.pad("nil", "(a\n b\n c)"), "nil\n\n")

    def test_find_libspec_locates_the_missing_require(self):
        ns_form = read_one("(ns demo (:require [a.b :as b] [c.d]))")
        spec = mask.find_libspec(ns_form, "c.d")
        self.assertEqual(spec.items[0].value, "c.d")


class DiagnosticTests(unittest.TestCase):
    def test_located_diagnostic_with_note(self):
        text = ("error[E0134]: símbolo não resolvido: foo\n"
                "  --> src/demo.clj:3:5\n"
                "  note: definido depois do uso\n")
        [diag] = native.parse_diagnostics(text)
        self.assertEqual((diag.code, diag.file, diag.line, diag.col), ("E0134", "src/demo.clj", 3, 5))
        self.assertEqual(diag.notes, ["definido depois do uso"])

    def test_unlocated_messages_are_recognised(self):
        text = ("namespace não encontrado no source-path: x.y\n"
                "ciclo de dependência de namespace: a -> b -> a\n"
                "thread 'main' has overflowed its stack\n")
        codes = [d.code for d in native.parse_diagnostics(text)]
        self.assertEqual(codes, ["NS-NOT-FOUND", "NS-CYCLE", "COMPILER-STACK-OVERFLOW"])


class DifferentialTests(unittest.TestCase):
    def test_divergence_kinds(self):
        kind = differential.divergence_kind
        self.assertIsNone(kind("1", "1"))
        self.assertEqual(kind("{:b 2, :a 1}", "{:a 1, :b 2}"), "print-order")
        self.assertEqual(kind("{:b 2, :a 1}", "{:a 1, :b 2}", "sorted-map"), "wrong-value")
        self.assertEqual(kind(":abort", "1"), "native-abort")
        self.assertEqual(kind(":throws", "1"), "native-throws")
        self.assertEqual(kind("1", ":throws"), "jvm-throws")
        self.assertEqual(kind("false", "true"), "wrong-value")

    def test_native_rejection_counts_only_when_the_jvm_succeeds(self):
        cases = differential.make_cases([("first", 1)])[:2]
        rejected = {cases[0].ident: "E0001", cases[1].ident: "E0001"}
        jvm = {cases[0].ident: "nil", cases[1].ident: ":throws"}
        found = differential.classify_all(cases, {}, jvm, rejected)
        self.assertEqual([d.kind for d in found], ["native-rejects"])

    def test_cases_cover_the_value_pool(self):
        cases = differential.make_cases([("count", 1)])
        self.assertEqual(len(cases), len(differential.VALUES + differential.FUNCTIONS))
        self.assertTrue(all(c.fn == "count" for c in cases))


class EngineConfigTests(unittest.TestCase):
    def config(self, extra: str) -> Path:
        directory = Path(tempfile.mkdtemp())
        path = directory / "target.json"
        path.write_text('{"compiler": "cljn", "entries": ["a.core-test"]' + extra + "}")
        return path

    def test_engine_defaults_to_aot_and_accepts_bootstrap(self):
        self.assertEqual(cli.load_config(self.config("")).engine, "aot")
        self.assertEqual(cli.load_config(self.config(', "engine": "bootstrap"')).engine, "bootstrap")

    def test_unknown_engine_stops_the_analysis(self):
        with self.assertRaises(SystemExit):
            cli.load_config(self.config(', "engine": "jit"'))

    def test_bootstrap_target_runs_the_interpreter_unmasked(self):
        work = Path(tempfile.mkdtemp())
        entry = work / "main.clj"
        entry.write_text('(ns main) (println "oi")')
        cfg = cli.load_config(self.config(', "engine": "bootstrap"'))
        cfg.compiler = Path("/bin/echo")
        target = cli.Target("main", [work], ["main"], entry_file=entry)
        suite = cli.build_and_run(cfg, target, None, work / "out", True, False)
        self.assertTrue(suite.rounds[-1].ok)
        self.assertIn(f"run {entry} --source-path {work}", suite.program.native_out)


if __name__ == "__main__":
    unittest.main()
