#!/usr/bin/env python3
"""Offline unit contracts for the runtime inventory (#1205).

Covers the parsers of `nm` and `readelf` output, library attribution, the
fragment graph, the candidate-module boundaries and the deterministic
outputs, the GC effects of the ABI table (#1263), and its throw, I/O, and
state effects (#502), from sample tool output; nothing here runs a compiler.
"""

from pathlib import Path
import sys
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "runtime_inventory"))

import call_effects  # noqa: E402
import gc_effects  # noqa: E402
import graph  # noqa: E402
import objects  # noqa: E402
import render  # noqa: E402

NM = """\
0000000000000000 T cljn_gc_enter\t/r/10_gc.c:12
0000000000000000 b gc_sp\t/r/10_gc.c:3
0000000000000000 t helper\t/r/82_math.c:40
0000000000000000 T cljn_math\t/r/82_math.c:50
0000000000000000 r alphabet.9\t/r/25_bigint.c:325
0000000000000000 T cljn_spawn\t/r/170_process.c:9
0000000000000000 T java_nano_time\t/r/82_math.c:70
"""

READELF = """\
Relocation section '.rela.text.cljn_gc_enter' at offset 0x1 contains 2 entries:
    Offset             Info             Type               Symbol's Value  Symbol's Name + Addend
0000000000000013  0000073a00000002 R_X86_64_PC32          0000000000000000 gc_sp - 4
000000000000004d  0000000600000002 R_X86_64_PC32          0000000000000000 .rodata - 4

Relocation section '.rela.text.cljn_math' at offset 0x2 contains 3 entries:
    Offset             Info             Type               Symbol's Value  Symbol's Name + Addend
0000000000000013  0000073a00000004 R_X86_64_PLT32         0000000000000000 .text.helper - 4
0000000000000039  0000073c00000004 R_X86_64_PLT32         0000000000000000 pow - 4
0000000000000040  0000073c00000002 R_X86_64_PC32          0000000000000000 gc_sp - 4

Relocation section '.rela.text.cljn_spawn' at offset 0x3 contains 2 entries:
    Offset             Info             Type               Symbol's Value  Symbol's Name + Addend
0000000000000013  0000073a00000004 R_X86_64_PLT32         0000000000000000 java_nano_time - 4
0000000000000014  0000073a00000004 R_X86_64_PLT32         0000000000000000 fork - 4

Relocation section '.rela.debug_info' at offset 0x4 contains 1 entry:
    Offset             Info             Type               Symbol's Value  Symbol's Name + Addend
0000000000000013  0000073a00000001 R_X86_64_64            0000000000000000 .debug_abbrev + 0
"""

TABLES = {"libm.so.6": {"pow"}, "libc.so.6": {"fork", "pow"}, "libgcc": {"__popcountdi2"}}
ORDER = ["10_gc.c", "82_math.c", "170_process.c"]


def fragments():
    """The sample graph."""
    symbols = objects.defined_symbols(NM)
    refs = objects.references(READELF)
    return graph.build(symbols, refs, lambda s: objects.library_of(s, TABLES), ORDER)


class ObjectParsing(unittest.TestCase):
    def test_defined_symbols_carry_fragment_and_visibility(self):
        symbols = {s.name: s for s in objects.defined_symbols(NM)}
        self.assertNotIn("alphabet.9", symbols)
        self.assertEqual(symbols["helper"].fragment, "82_math.c")
        self.assertFalse(symbols["helper"].exported)
        self.assertTrue(symbols["cljn_math"].exported)
        self.assertFalse(symbols["gc_sp"].function)

    def test_references_follow_section_symbols_and_skip_anonymous_sections(self):
        refs = objects.references(READELF)
        self.assertEqual(refs["cljn_gc_enter"], {"gc_sp"})
        self.assertEqual(refs["cljn_math"], {"helper", "pow", "gc_sp"})
        self.assertNotIn("debug_info", refs)

    def test_section_symbol_strips_the_known_prefixes(self):
        self.assertEqual(objects.section_symbol(".text.foo"), "foo")
        self.assertEqual(objects.section_symbol(".data.rel.local.table"), "table")
        self.assertIsNone(objects.section_symbol(".rodata"))

    def test_libraries_are_tried_math_first_then_c_then_support(self):
        self.assertEqual(objects.library_of("pow", TABLES), "libm.so.6")
        self.assertEqual(objects.library_of("fork", TABLES), "libc.so.6")
        self.assertEqual(objects.library_of("__popcountdi2", TABLES), "libgcc")
        self.assertEqual(objects.library_of("mystery", TABLES), "unknown")

    def test_library_exports_drop_versions_and_archive_headers(self):
        lines = "_popcountsi2.o:\n0000 T __popcountdi2\n0000 T pow@@GLIBC_2.29\n"
        self.assertEqual(objects.library_exports(lines), {"__popcountdi2", "pow"})

    def test_undefined_symbols_are_sorted_and_unique(self):
        self.assertEqual(objects.undefined_symbols("  U pow\n  U fork\n  U pow\n"), ["fork", "pow"])


class FragmentGraph(unittest.TestCase):
    def test_references_become_fragment_and_platform_dependencies(self):
        graph_ = fragments()
        self.assertEqual(graph_["82_math.c"].requires, {"10_gc.c": {"gc_sp"}})
        self.assertEqual(graph_["82_math.c"].platform, {"libm.so.6": {"pow"}})
        self.assertEqual(graph_["170_process.c"].requires, {"82_math.c": {"java_nano_time"}})
        self.assertEqual(graph_["10_gc.c"].requires, {})

    def test_candidates_report_inbound_symbols_and_libraries(self):
        found = {c.name: c for c in graph.candidates(fragments())}
        self.assertEqual(found["math"].inbound, {"170_process.c": {"java_nano_time"}})
        self.assertEqual(found["math"].libraries, {"libm.so.6"})
        self.assertEqual(found["process"].inbound, {})
        self.assertEqual(found["regex"].libraries, set())


class Outputs(unittest.TestCase):
    def test_baseline_is_sorted_records(self):
        lines = render.baseline(fragments()).splitlines()
        self.assertEqual(lines, sorted(lines))
        self.assertIn("platform\t82_math.c\tlibm.so.6\tpow", lines)
        self.assertIn("require\t170_process.c\t82_math.c\tjava_nano_time", lines)
        self.assertIn("define\t82_math.c\thelper\tlocal", lines)

    def test_outputs_are_deterministic(self):
        first = fragments()
        second = fragments()
        candidates = graph.candidates(first)
        self.assertEqual(render.baseline(first), render.baseline(second))
        self.assertEqual(
            render.report(first, candidates),
            render.report(second, graph.candidates(second)),
        )

    def test_report_names_libm_and_the_module_edges(self):
        text = render.report(fragments(), graph.candidates(fragments()))
        self.assertIn("| libm.so.6 | `pow` | `82_math.c` |", text)
        self.assertIn("process -.-> math", text)


OBJDUMP = """\
0000000000000000 <cljn_apply>:
   0:\tpush   %rbp
   4:\tcall   *%rdx
0000000000000010 <cljn_truthy>:
  10:\tcmp    $0x1,%rdi
  14:\tcall   2a <helper>
0000000000000020 <dispatch>:
  20:\tnotrack jmp *%rax
"""

ABI = """\
# comment
fn\tcljn_cons\tValue\tValue h, Value t\talloc
fn\tcljn_truthy\tint\tValue v\tnoalloc
data\tgc_sp\tint64_t\t\t-
"""


class GcEffects(unittest.TestCase):
    def test_indirect_calls_mark_their_function_but_jump_tables_do_not(self):
        self.assertEqual(gc_effects.indirect_callers(OBJDUMP), {"cljn_apply"})

    def test_a_function_allocates_when_it_reaches_a_seed(self):
        refs = {"cljn_cons": {"obj_alloc"}, "wrapper": {"cljn_cons"},
                "cycle_a": {"cycle_b"}, "cycle_b": {"cycle_a"}, "cljn_truthy": {"helper"}}
        found = gc_effects.allocating(refs, {"obj_alloc"})
        self.assertEqual(found, {"obj_alloc", "cljn_cons", "wrapper"})

    def test_a_table_that_agrees_with_the_graph_has_no_mismatch(self):
        self.assertEqual(gc_effects.mismatches(ABI, {"cljn_cons", "obj_alloc"}), [])

    def test_a_noalloc_function_that_starts_to_allocate_fails_the_check(self):
        problems = gc_effects.mismatches(ABI, {"cljn_cons", "cljn_truthy", "obj_alloc"})
        self.assertEqual(problems, ["cljn_truthy: gc=noalloc, o grafo dá alloc"])

    def test_a_missing_column_fails_the_check_and_writing_fills_it(self):
        bare = "fn\tcljn_cons\tValue\tValue h, Value t\ndata\tgc_sp\tint64_t\t\n"
        self.assertEqual(gc_effects.mismatches(bare, {"cljn_cons"}),
                         ["cljn_cons: gc=(ausente), o grafo dá alloc",
                          "gc_sp: gc=(ausente), o grafo dá -"])
        written = gc_effects.with_effects(bare, {"cljn_cons"})
        self.assertEqual(gc_effects.mismatches(written, {"cljn_cons"}), [])
        self.assertEqual(gc_effects.with_effects(ABI, {"cljn_cons"}), ABI)


CALL_ABI = """\
fn\tcljn_add\tValue\tValue a, Value b\talloc\tthrow
fn\tcljn_truthy\tint\tValue v\tnoalloc\tnone
data\tgc_sp\tint64_t\t\t-\t-
"""

CALL_REFS = {
    "cljn_add": {"throw_not_number", "obj_alloc"},
    "throw_not_number": {"cljn_throw", "hook_check"},
    "cljn_throw": {"longjmp", "fwrite", "stderr", "exit", "handler_top"},
    "obj_alloc": {"gc_collect", "xalloc"},
    "gc_collect": {"gc_finalize", "gc_stack"},
    "gc_finalize": {"fclose"},
    "xalloc": {"malloc", "fprintf", "stderr", "exit"},
    "cljn_print": {"fwrite", "stdout", "print_hook"},
    "cljn_apply": {"call_fn1"},
    "cljn_gensym": {"gensym_counter"},
    "cljn_exit": {"fflush", "stdout", "exit", "stderr"},
}
CALL_UNDEFINED = {"longjmp", "fwrite", "stderr", "stdout", "exit", "malloc",
                  "fprintf", "fclose", "fflush"}
CALL_WRITABLE = {"handler_top", "gc_stack", "print_hook", "gensym_counter"}


class CallEffects(unittest.TestCase):
    def derive(self, indirect=frozenset({"call_fn1", "hook_check"})):
        return call_effects.derive(CALL_REFS, set(indirect), CALL_UNDEFINED, CALL_WRITABLE)

    def test_raising_is_a_throw_whatever_the_raise_path_does(self):
        effects = self.derive()
        self.assertEqual(effects["cljn_add"], {"throw"})
        self.assertEqual(effects["cljn_throw"], {"throw"})

    def test_collection_and_fatal_diagnostics_are_not_effects(self):
        effects = self.derive()
        self.assertEqual(effects.get("obj_alloc", set()), set())
        self.assertEqual(effects.get("xalloc", set()), set())

    def test_output_and_observable_globals_are_io_and_state(self):
        effects = self.derive()
        self.assertEqual(effects["cljn_print"], {"io", "state"})
        self.assertEqual(effects["cljn_gensym"], {"state"})
        self.assertEqual(effects["cljn_exit"], {"io"})

    def test_an_indirect_call_has_every_effect(self):
        self.assertEqual(self.derive()["cljn_apply"], {"throw", "io", "state"})

    def test_the_column_lists_the_effects_in_a_fixed_order(self):
        effects = {"cljn_add": {"state", "throw"}}
        self.assertEqual(call_effects.column("fn", "cljn_add", effects), "throw,state")
        self.assertEqual(call_effects.column("fn", "cljn_truthy", effects), "none")
        self.assertEqual(call_effects.column("data", "gc_sp", effects), "-")

    def test_a_table_that_disagrees_names_the_row_and_writing_fixes_it(self):
        effects = {"cljn_add": {"throw"}}
        self.assertEqual(call_effects.mismatches(CALL_ABI, effects), [])
        changed = {"cljn_add": {"throw", "io"}}
        self.assertEqual(call_effects.mismatches(CALL_ABI, changed),
                         ["cljn_add: efeitos=throw, o grafo dá throw,io"])
        written = call_effects.with_column(CALL_ABI, changed)
        self.assertEqual(call_effects.mismatches(written, changed), [])
        self.assertEqual(call_effects.with_column(CALL_ABI, effects), CALL_ABI)

    def test_writable_data_comes_from_nm(self):
        nm = "0000 b gc_sp\n0000 D cljn_globals\n0000 T cljn_add\n0000 r table.3\n"
        self.assertEqual(call_effects.writable_data(nm), {"gc_sp", "cljn_globals"})


if __name__ == "__main__":
    unittest.main()
