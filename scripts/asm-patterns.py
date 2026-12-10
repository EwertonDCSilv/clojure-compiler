#!/usr/bin/env python3
"""Count code-generation patterns in the compiled Clojure functions of native binaries.

The script disassembles each binary with `objdump -d` (AT&T syntax) and classifies
symbols: a compiled Clojure function has a namespace separator (`ns__name`) or is a
`__lambda_N`; C runtime symbols (`cljn_*` without `__`, `gc_*`, libc) are excluded.
For every compiled function it counts:

- `ins`: instructions;
- `lea_gc`: RIP-relative address materializations of `gc_sp`/`gc_stack`;
- `spill_after_lea`: such an address stored to the stack by the next instruction;
- `icall`/`dcall`: indirect (`call *reg`) and direct calls;
- `check_arity`: direct calls to `cljn_check_arity`;
- `rsp_ops`: instructions addressing `(%rsp)` (spills, reloads, argv);
- `frame_bytes`: the `sub $N,%rsp` frame allocation;
- `tag_tests`: `test`/`and` with the 3-bit tag mask `$0x7`.

Usage:

    scripts/asm-patterns.py BINARY...                  # one TSV row per binary
    scripts/asm-patterns.py --exclude-prefix clojure_core__ BINARY...
    scripts/asm-patterns.py --top 15 --sort lea_gc BINARY
    scripts/asm-patterns.py --function cormen_graphs_floyd-warshall__cell BINARY

The counts are structural evidence for generated-code reviews; they do not
measure execution time (see `.claude/rules/performance.md`).
"""

import argparse
import re
import subprocess
import sys

SYMBOL = re.compile(r"^[0-9a-f]+ <(.+)>:")
FRAME = re.compile(r"sub +\$0x([0-9a-f]+),%rsp")
LEA_GC = re.compile(r"lea .*<gc_(sp|stack)>")
STACK_SPILL = re.compile(r"mov +%r\w+,0x[0-9a-f]+\(%rsp\)")
INDIRECT_CALL = re.compile(r"call +\*")
TAG_TEST = re.compile(r"(and|test) +\$0x7,")
COUNTERS = ("ins", "lea_gc", "spill_after_lea", "icall", "dcall", "check_arity",
            "rsp_ops", "frame_bytes", "tag_tests")


def is_compiled(name):
    """Return whether a symbol name belongs to compiled Clojure code."""
    if name.startswith("__lambda_"):
        return True
    if name.startswith("_"):
        return False
    return "__" in name


def count_instruction(counts, line, after_lea):
    """Add one disassembled instruction line to `counts`; return whether it was a `lea_gc`."""
    counts["ins"] += 1
    if LEA_GC.search(line):
        counts["lea_gc"] += 1
        return True
    if after_lea and STACK_SPILL.search(line):
        counts["spill_after_lea"] += 1
    if INDIRECT_CALL.search(line):
        counts["icall"] += 1
    elif "call" in line:
        counts["dcall"] += 1
        counts["check_arity"] += "<cljn_check_arity>" in line
    if "(%rsp)" in line:
        counts["rsp_ops"] += 1
    frame = FRAME.search(line)
    if frame:
        counts["frame_bytes"] += int(frame.group(1), 16)
    if TAG_TEST.search(line):
        counts["tag_tests"] += 1
    return False


def scan_functions(disassembly, exclude_prefixes=()):
    """Map each compiled function in an objdump listing to its pattern counters."""
    functions = {}
    current, after_lea = None, False
    for line in disassembly.splitlines():
        symbol = SYMBOL.match(line)
        if symbol:
            name = symbol.group(1)
            keep = is_compiled(name) and not name.startswith(tuple(exclude_prefixes))
            current = functions.setdefault(name, dict.fromkeys(COUNTERS, 0)) if keep else None
            after_lea = False
        elif current is not None and line.startswith(" "):
            after_lea = count_instruction(current, line, after_lea)
    return functions


def disassemble(binary):
    """Return the `objdump -d` listing of a binary."""
    return subprocess.run(["objdump", "-d", "--no-show-raw-insn", binary],
                          capture_output=True, text=True, check=True).stdout


def function_listing(disassembly, name):
    """Return the disassembly lines of one symbol, or an empty list."""
    lines, inside = [], False
    for line in disassembly.splitlines():
        if SYMBOL.match(line):
            inside = line.endswith(f"<{name}>:")
        if inside and line.strip():
            lines.append(line)
    return lines


def total(functions):
    """Sum the counters of all functions, adding the function count."""
    summary = dict.fromkeys(COUNTERS, 0)
    for counts in functions.values():
        for key in COUNTERS:
            summary[key] += counts[key]
    summary["fns"] = len(functions)
    return summary


def print_rows(rows, keys):
    """Print TSV rows with a header."""
    print("\t".join(["name", *keys]))
    for name, counts in rows:
        print("\t".join([name, *(str(counts[key]) for key in keys)]))


def parse_args(argv):
    """Parse the command line."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("binaries", nargs="+", metavar="BINARY")
    parser.add_argument("--exclude-prefix", action="append", default=[],
                        help="skip compiled symbols with this prefix (repeatable)")
    parser.add_argument("--top", type=int, metavar="N",
                        help="list the N functions with the highest --sort counter")
    parser.add_argument("--sort", default="ins", choices=COUNTERS)
    parser.add_argument("--function", metavar="SYMBOL",
                        help="print the disassembly and counters of one function")
    return parser.parse_args(argv)


def main(argv=None):
    """Run the selected report over every binary."""
    args = parse_args(argv)
    for binary in args.binaries:
        listing = disassemble(binary)
        functions = scan_functions(listing, args.exclude_prefix)
        if args.function:
            print("\n".join(function_listing(listing, args.function)))
            if args.function in functions:
                print_rows([(args.function, functions[args.function])], COUNTERS)
        elif args.top:
            ranked = sorted(functions.items(), key=lambda item: -item[1][args.sort])
            print_rows(ranked[:args.top], COUNTERS)
        else:
            summary = total(functions)
            print_rows([(binary.rsplit("/", 1)[-1], summary)], ("fns", *COUNTERS))
    return 0


if __name__ == "__main__":
    sys.exit(main())
