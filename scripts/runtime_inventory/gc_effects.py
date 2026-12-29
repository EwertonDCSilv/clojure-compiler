"""GC effects of the runtime ABI functions (#1263).

A function `alloc`s when it can allocate on the GC heap or collect: it
reaches `obj_alloc` or `gc_collect`, or it makes an indirect call, which is
how the runtime calls function values and the hooks that modules register.
Every other function is `noalloc`: generated code may keep unrooted values
live across a call to it. The effect is derived from the object's
per-function references (`objects.references`) and its disassembly, and
`runtime/abi.tsv` records it in its `gc` column; `scripts/runtime-abi-gc.py`
writes or checks that column.

The derivation is conservative: a reference to a function is treated as a
call, even when the function's address is only stored.
"""

from __future__ import annotations

from collections import deque
import re

# The functions through which the runtime allocates or collects.
ALLOC_ROOTS = ("obj_alloc", "gc_collect")
# The values of the `gc` column.
ALLOC, NOALLOC, NONE = "alloc", "noalloc", "-"
# `objdump -d` lines: a symbol header and an indirect call. The runtime is
# compiled at -O0 for the inventory, so no indirect tail call (`jmp *`) occurs.
SYMBOL_HEADER = re.compile(r"^[0-9a-f]+ <(?P<name>[^>]+)>:$")
INDIRECT_CALL = re.compile(r"\scall\s+\*")


def indirect_callers(objdump_lines: str) -> set[str]:
    """The functions of `objdump -d` output that make an indirect call."""
    callers: set[str] = set()
    current: str | None = None
    for line in objdump_lines.splitlines():
        header = SYMBOL_HEADER.match(line)
        if header is not None:
            current = header["name"]
        elif current is not None and INDIRECT_CALL.search(line):
            callers.add(current)
    return callers


def allocating(refs: dict[str, set[str]], seeds: set[str]) -> set[str]:
    """The symbols that reach one of `seeds` through `refs`, the seeds
    included. O(symbols + references)."""
    callers: dict[str, set[str]] = {}
    for source, targets in refs.items():
        for target in targets:
            callers.setdefault(target, set()).add(source)
    found = set(seeds)
    queue = deque(seeds)
    while queue:
        for caller in callers.get(queue.popleft(), ()):
            if caller not in found:
                found.add(caller)
                queue.append(caller)
    return found


def effect(kind: str, symbol: str, allocators: set[str]) -> str:
    """The `gc` column of a row of `kind` for `symbol`."""
    if kind != "fn":
        return NONE
    return ALLOC if symbol in allocators else NOALLOC


def rows(table: str) -> list[list[str]]:
    """The columns of each non-comment row of the ABI table."""
    return [line.split("\t") for line in table.splitlines()
            if line and not line.startswith("#")]


def mismatches(table: str, allocators: set[str]) -> list[str]:
    """One message per row whose `gc` column disagrees with `allocators`."""
    problems = []
    for columns in rows(table):
        expected = effect(columns[0], columns[1], allocators)
        actual = columns[4] if len(columns) > 4 else "(ausente)"
        if actual != expected:
            problems.append(f"{columns[1]}: gc={actual}, o grafo dá {expected}")
    return problems


def with_effects(table: str, allocators: set[str]) -> str:
    """`table` with every row's `gc` column set from `allocators`; the other
    columns are kept."""
    lines = []
    for line in table.splitlines():
        if line and not line.startswith("#"):
            columns = line.split("\t")
            columns[4:5] = [effect(columns[0], columns[1], allocators)]
            line = "\t".join(columns)
        lines.append(line)
    return "\n".join(lines) + "\n"
