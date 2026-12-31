#!/usr/bin/env python3
"""Count code-generation patterns in the compiled Clojure functions of native binaries.

The script disassembles each binary with `objdump -d` (AT&T syntax) and classifies
symbols: a compiled Clojure function has a namespace separator (`ns__name`) or is a
`__lambda_N`; C runtime symbols (`cljn_*` without `__`, `gc_*`, libc) are excluded.
For every compiled function it counts:

- `ins`: instructions;
- `lea_gc`: RIP-relative address materializations of `gc_sp`/`gc_stack`;
- `spill_after_lea`: such an address stored to the stack by the next instruction;
- `icall`/`dcall`: register (`call *reg`) and direct calls;
- `icall_known`: register calls whose register holds a `lea`-materialized
  symbol, such as a runtime function;
- `check_arity`: calls to `cljn_check_arity`, direct or through a register;
- `rsp_ops`: instructions addressing `(%rsp)` (spills, reloads, argv);
- `frame_bytes`: the `sub $N,%rsp` frame allocation;
- `tag_tests`: `test`/`and` with the fixnum bit `$0x1` or the 3-bit tag mask
  `$0x7`;
- `gc_sp_stores`: `mov` stores through a register holding `gc_sp`;
- `gc_stack_stores`: `mov` stores through a register holding `gc_stack`, the
  shadow stack (every root write, not only the `--ir-stats` fixed slots).

Register contents come from a linear scan of each function: a RIP-relative
`lea` names the symbol its destination holds, any other write to that
register forgets it, and a call forgets the caller-saved registers. The
scan ignores control flow, so the counts are x86-64 AT&T heuristics; the
portable equivalents are the `--ir-stats` counters.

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
TAG_TEST = re.compile(r"(and|test) +\$0x[17],")
COUNTERS = ("ins", "lea_gc", "spill_after_lea", "icall", "icall_known", "dcall",
            "check_arity", "rsp_ops", "frame_bytes", "tag_tests", "gc_sp_stores",
            "gc_stack_stores")
LEA_SYMBOL = re.compile(r"^lea +\S*\(%rip\),%(\w+) +# [0-9a-f]+ <([^>+]+)>")
REGISTER_CALL = re.compile(r"call +\*%(\w+)$")
CALLER_SAVED = ("rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11")
ALIASES = {
    **{alias: "r" + base for base in ("ax", "bx", "cx", "dx")
       for alias in ("r" + base, "e" + base, base, base[0] + "l", base[0] + "h")},
    **{alias: "r" + base for base in ("si", "di", "bp", "sp")
       for alias in ("r" + base, "e" + base, base, base + "l")},
}
STORE_TARGETS = {"gc_sp": "gc_sp_stores", "gc_stack": "gc_stack_stores"}


def is_compiled(name):
    """Return whether a symbol name belongs to compiled Clojure code."""
    if name.startswith("__lambda_"):
        return True
    if name.startswith("_"):
        return False
    return "__" in name


def register(name):
    """The 64-bit register that register operand `name` (without `%`) aliases."""
    if re.match(r"^r\d+", name):
        return re.sub(r"[dwb]$", "", name)
    return ALIASES.get(name, name)


def instruction(line):
    """The instruction text of a disassembled line, without address or comment."""
    text = line.split("\t", 1)[-1]
    return text.split("#", 1)[0].strip(), text


def destination(text):
    """The last AT&T operand of instruction `text`, or an empty string."""
    parts = text.split(None, 1)
    if len(parts) < 2:
        return ""
    depth, start = 0, 0
    for index, char in enumerate(parts[1]):
        depth += char == "("
        depth -= char == ")"
        if char == "," and depth == 0:
            start = index + 1
    return parts[1][start:].strip()


def track_registers(registers, text, full):
    """Update the register-to-symbol map `registers` after instruction `text`."""
    lea = LEA_SYMBOL.match(full)
    target = destination(text)
    if lea:
        registers[register(lea.group(1))] = lea.group(2)
    elif target.startswith("%"):
        registers.pop(register(target[1:]), None)
    if text.startswith("call"):
        for name in CALLER_SAVED:
            registers.pop(name, None)


def count_store(counts, registers, text):
    """Count a `mov` store through a register holding `gc_sp` or `gc_stack`."""
    target = destination(text)
    base = re.match(r"^[^(]*\(%(\w+)", target)
    if text.startswith("mov") and base:
        counter = STORE_TARGETS.get(registers.get(register(base.group(1))))
        if counter:
            counts[counter] += 1


def count_call(counts, registers, text):
    """Count a direct or register call, before the call clobbers registers."""
    indirect = REGISTER_CALL.match(text)
    if indirect:
        counts["icall"] += 1
        symbol = registers.get(register(indirect.group(1)))
        counts["icall_known"] += symbol is not None
        counts["check_arity"] += symbol == "cljn_check_arity"
    elif text.startswith("call"):
        counts["dcall"] += 1


def count_instruction(counts, line, state):
    """Add one disassembled instruction line to `counts`, updating the scan
    `state` (`after_lea` and the `registers` map)."""
    text, full = instruction(line)
    counts["ins"] += 1
    after_lea, state["after_lea"] = state["after_lea"], bool(LEA_GC.search(line))
    if state["after_lea"]:
        counts["lea_gc"] += 1
    elif after_lea and STACK_SPILL.search(line):
        counts["spill_after_lea"] += 1
    count_call(counts, state["registers"], text)
    counts["check_arity"] += text.startswith("call") and "<cljn_check_arity>" in full
    count_store(counts, state["registers"], text)
    if "(%rsp)" in line:
        counts["rsp_ops"] += 1
    frame = FRAME.search(line)
    if frame:
        counts["frame_bytes"] += int(frame.group(1), 16)
    if TAG_TEST.search(line):
        counts["tag_tests"] += 1
    track_registers(state["registers"], text, full)


def scan_functions(disassembly, exclude_prefixes=()):
    """Map each compiled function in an objdump listing to its pattern counters."""
    functions = {}
    current, state = None, {"after_lea": False, "registers": {}}
    for line in disassembly.splitlines():
        symbol = SYMBOL.match(line)
        if symbol:
            name = symbol.group(1)
            keep = is_compiled(name) and not name.startswith(tuple(exclude_prefixes))
            current = functions.setdefault(name, dict.fromkeys(COUNTERS, 0)) if keep else None
            state = {"after_lea": False, "registers": {}}
        elif current is not None and line.startswith(" "):
            count_instruction(current, line, state)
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
