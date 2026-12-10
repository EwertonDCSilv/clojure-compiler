#!/usr/bin/env python3
"""Offline contracts for the generated-code pattern counter (scripts/asm-patterns.py)."""

import importlib.util
from pathlib import Path
import sys
import unittest

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("asm_patterns", ROOT / "scripts/asm-patterns.py")
ASM = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ASM)

LISTING = """
0000000000001000 <cljn_add>:
    1000:\tlea    0x10(%rip),%rax        # 2000 <gc_sp>
    1007:\tret

0000000000001010 <app_core__cell>:
    1010:\tsub    $0x20,%rsp
    1014:\tlea    0x10(%rip),%rax        # 2000 <gc_sp>
    101b:\tmov    %rax,0x8(%rsp)
    1020:\ttest   $0x7,%rdi
    1027:\tlea    0x10(%rip),%rax        # 3000 <cljn_nth>
    102e:\tcall   *%rax
    1030:\tcall   1100 <cljn_check_arity>
    1035:\tret

0000000000001040 <__lambda_7>:
    1040:\tcall   1010 <app_core__cell>
    1045:\tret

0000000000001050 <clojure_core__first>:
    1050:\tret
"""


class Classification(unittest.TestCase):
    def test_compiled_symbols(self):
        self.assertTrue(ASM.is_compiled("app_core__cell"))
        self.assertTrue(ASM.is_compiled("__lambda_7"))
        self.assertTrue(ASM.is_compiled("cljn_pedestal_route__find-route"))
        self.assertFalse(ASM.is_compiled("cljn_add"))
        self.assertFalse(ASM.is_compiled("__libc_start_main"))


class Counting(unittest.TestCase):
    def test_counts_patterns_of_compiled_functions_only(self):
        functions = ASM.scan_functions(LISTING)
        self.assertEqual(set(functions), {"app_core__cell", "__lambda_7", "clojure_core__first"})
        cell = functions["app_core__cell"]
        self.assertEqual(cell["ins"], 8)
        self.assertEqual(cell["lea_gc"], 1)
        self.assertEqual(cell["spill_after_lea"], 1)
        self.assertEqual(cell["frame_bytes"], 0x20)
        self.assertEqual(cell["tag_tests"], 1)
        self.assertEqual((cell["icall"], cell["dcall"], cell["check_arity"]), (1, 1, 1))
        self.assertEqual(cell["rsp_ops"], 1)  # `sub $N,%rsp` is not a memory operand

    def test_exclude_prefix_and_total(self):
        functions = ASM.scan_functions(LISTING, ["clojure_core__"])
        summary = ASM.total(functions)
        self.assertEqual(summary["fns"], 2)
        self.assertEqual(summary["dcall"], 2)

    def test_function_listing(self):
        lines = ASM.function_listing(LISTING, "__lambda_7")
        self.assertEqual(len(lines), 3)
        self.assertIn("<app_core__cell>", lines[1])


if __name__ == "__main__":
    unittest.main()
