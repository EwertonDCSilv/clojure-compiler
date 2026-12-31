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


RUNTIME_LISTING = """
0000000000002000 <user__fib>:
    2000:\tlea    0x10(%rip),%rsi        # 9000 <gc_sp>
    2007:\tmov    (%rsi),%r12
    200b:\tlea    0x10(%rip),%r11        # 9010 <gc_stack>
    2012:\tmovq   $0x2,(%r11,%rax,1)
    201a:\ttest   $0x1,%rax
    2020:\tlea    0x10(%rip),%rcx        # 9000 <gc_sp>
    2027:\tmov    %rbx,(%rcx)
    202a:\tlea    0x10(%rip),%rax        # 3000 <cljn_lt>
    2031:\tmov    %r13,%rdi
    2034:\tcall   *%rax
    2036:\tlea    0x10(%rip),%rcx        # 3100 <cljn_check_arity>
    203d:\tcall   *%rcx
    203f:\tmov    %rbx,(%rcx)
    2042:\tmov    0x8(%rdx),%rax
    2046:\tcall   *%rax
    2048:\tret
"""


class RuntimeSentinels(unittest.TestCase):
    """Stores through `lea`-materialized globals and calls through registers."""

    def setUp(self):
        self.fib = ASM.scan_functions(RUNTIME_LISTING)["user__fib"]

    def test_gc_sp_and_gc_stack_stores(self):
        self.assertEqual(self.fib["gc_sp_stores"], 1)
        self.assertEqual(self.fib["gc_stack_stores"], 1)

    def test_loads_are_not_stores(self):
        listing = RUNTIME_LISTING.replace("mov    %rbx,(%rcx)", "mov    (%rcx),%rbx")
        self.assertEqual(ASM.scan_functions(listing)["user__fib"]["gc_sp_stores"], 0)

    def test_calls_clobber_materialized_registers(self):
        # The store after the call goes through %rcx, which the call clobbered.
        self.assertEqual(self.fib["gc_sp_stores"], 1)

    def test_known_and_unknown_register_calls(self):
        self.assertEqual(self.fib["icall"], 3)
        self.assertEqual(self.fib["icall_known"], 2)
        self.assertEqual(self.fib["check_arity"], 1)

    def test_register_aliases(self):
        for alias, full in (("eax", "rax"), ("al", "rax"), ("ax", "rax"), ("esi", "rsi"),
                            ("sil", "rsi"), ("r8d", "r8"), ("r10", "r10"), ("r11b", "r11"),
                            ("ebp", "rbp"), ("rsp", "rsp")):
            self.assertEqual(ASM.register(alias), full)

    def test_fixnum_bit_is_a_tag_test(self):
        self.assertEqual(self.fib["tag_tests"], 1)

    def test_thirty_two_bit_writes_clear_the_register(self):
        listing = RUNTIME_LISTING.replace("    2027:\tmov    %rbx,(%rcx)",
                                          "    2025:\tmov    $0x1,%ecx\n    2027:\tmov    %rbx,(%rcx)")
        self.assertEqual(ASM.scan_functions(listing)["user__fib"]["gc_sp_stores"], 0)


if __name__ == "__main__":
    unittest.main()
