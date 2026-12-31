#!/usr/bin/env python3
"""Offline unit contracts for the write-barrier scan of ADR-0035 (#1173).

Covers what `scripts/gc-write-barrier.py` counts as a heap store and as a
barrier, on small C samples: a raw store is reported, a store through
GC_WRITE, GC_INIT, GC_INIT_COPY or followed by GC_DIRTY is not, nor a store of
an immediate, a store in a comment or a store into exempt C memory. Nothing
here compiles C.
"""

import importlib.util
from pathlib import Path
import sys
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("gc_write_barrier", ROOT / "scripts" / "gc-write-barrier.py")
scan = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(scan)


def kinds(source: str, fragment: str = "30_vector.c") -> list[tuple[str, str, str]]:
    """The (function, field, kind) triples the scan finds in `source`."""
    return [(s.function, s.field, s.kind) for s in scan.scan_fragment(fragment, source)]


class StoreDetection(unittest.TestCase):
    """Which stores are heap writes, and which of them lack a barrier."""

    def test_a_raw_field_store_is_reported(self):
        source = "static void f(VNode *n, Value x) {\n    n->slots[3] = x;\n}\n"
        self.assertEqual(kinds(source), [("f", "slots", "RAW")])

    def test_barrier_macros_are_inventoried_with_their_field(self):
        source = (
            "Value g(Ref *r, Value v) {\n"
            "    GC_WRITE(r, r->value, v);\n"
            "    GC_INIT(r->meta, v);\n"
            "    GC_INIT_COPY(n->slots, items, 8);\n"
            "    GC_DIRTY(r);\n"
            "}\n"
        )
        self.assertEqual(kinds(source), [
            ("g", "value", "GC_WRITE"), ("g", "meta", "GC_INIT"),
            ("g", "slots", "GC_INIT"), ("g", "*", "GC_DIRTY"),
        ])

    def test_an_immediate_store_needs_no_barrier(self):
        source = "static void h(Reader *r) {\n    r->pushback = NIL;\n    r->src = MK_FIX(0);\n}\n"
        self.assertEqual(kinds(source), [])

    def test_a_memcpy_into_a_value_array_is_reported(self):
        source = "static void k(VNode *n, VNode *s) {\n    memcpy(n->slots, s->slots, 256);\n}\n"
        self.assertEqual(kinds(source), [("k", "slots", "RAW")])

    def test_comments_and_comparisons_are_not_stores(self):
        source = "static int m(Cons *c) {\n    /* c->head = x; */\n    return c->head == NIL; // c->tail = y;\n}\n"
        self.assertEqual(kinds(source), [])

    def test_exempt_c_memory_is_not_a_heap_store(self):
        source = "static void p(int i, Value k) {\n    kw_table.slots[i] = k;\n}\n"
        self.assertEqual(kinds(source, "20_values_and_functions.c"), [])

    def test_a_one_line_function_names_its_sites(self):
        source = "void cljn_set(Value f, Value v) { ((Fn *)f)->freev[0] = v; }\n"
        self.assertEqual(kinds(source), [("cljn_set", "freev", "RAW")])


class Inventory(unittest.TestCase):
    """The inventory lists the barrier sites and never a raw store."""

    def test_render_omits_raw_stores(self):
        sites = [
            scan.Site("30_vector.c", "f", "slots", "RAW", 2),
            scan.Site("30_vector.c", "g", "value", "GC_WRITE", 5),
        ]
        rows = scan.render(sites).splitlines()
        self.assertEqual(rows[1:], ["30_vector.c\tg\tvalue\tGC_WRITE"])

    def test_the_runtime_has_no_raw_store(self):
        raw = [s for s in scan.scan(scan.RUNTIME) if s.kind == "RAW"]
        self.assertEqual(raw, [])


if __name__ == "__main__":
    unittest.main()
