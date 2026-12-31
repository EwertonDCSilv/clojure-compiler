"""Throw, I/O, and state effects of the runtime ABI functions (#502, D51).

The `effects` column of `runtime/abi.tsv` lists, in this order, the effects
a call of each ABI function can have beyond the GC effect of its `gc`
column (`scripts/runtime_inventory/gc_effects.py`):

- `throw`: it can raise a Clojure exception, by reaching `cljn_throw`, a
  `throw_*` helper, or `longjmp`;
- `io`: it can perform I/O, by reaching a C library function other than the
  pure ones of `PURE_LIBRARY` (memory, strings, numbers, `malloc`);
- `state`: it can read or write runtime state that a program observes, by
  referencing a writable global outside the collector and the caches of
  `INTERNAL_DATA`.

An indirect call can run any function value or hook, so it has every effect.
The derivation walks the same call graph as the GC effect, with three cuts:

- the collector (`COLLECTOR`): marking, finalizers, and the one-time read of
  its environment variables are not effects of the call that triggers them;
- raising: `cljn_throw` and the `throw_*` helpers are `throw` whatever they
  do to build and report the exception;
- fatal diagnostics: a function whose only I/O is writing `stderr` before
  `exit` reports a process-fatal error, such as an exhausted shadow stack or
  heap; that path is not I/O of the program.

The effect of a mutation of a heap object that the function receives, such
as `conj!` on a transient, is not derived: the catalog row of each primitive
declares it (`clojure-ir-lower`). The column is a lower bound that every
declaration must include.
"""

from __future__ import annotations

import gc_effects

# The functions through which the runtime raises.
THROW_ROOTS = frozenset({"cljn_throw", "longjmp"})
# The collector entry points whose callees are not effects of their caller.
COLLECTOR = frozenset({
    "gc_collect", "gc_collect_major", "gc_collect_minor", "gc_finalize", "gc_init_env",
})
# C library functions without I/O.
PURE_LIBRARY = frozenset("""
    __errno_location __popcountdi2 __stack_chk_fail _setjmp atoi calloc ceil exp
    floor free log log10 longjmp malloc memchr memcmp memcpy memmove memset mmap
    munmap pow realloc rint scalbn sigemptyset snprintf sqrt strchr strcmp
    strcspn strerror strlen strpbrk strstr strtod strtol
""".split())
# The references of a process-fatal diagnostic.
FATAL_REFERENCES = frozenset({"stderr", "fprintf", "fputc", "fwrite", "exit", "_exit"})
# Writable globals that no program observes: the collector, its stacks and
# allocation state (`cljn_alloc_state`, #1172), the stack guard, the HTTP server's signal plumbing, scratch buffers, interning
# and constant caches, and the exception handler chain of `try`.
INTERNAL_PREFIXES = ("gc_", "heap_", "alloc_", "stack_guard", "g_http")
INTERNAL_DATA = frozenset({
    "freelist", "cljn_stack_limit", "int_text_buf", "int_text_cap", "kw_table",
    "cljn_const_cache", "const_hi", "handler_top", "exception_value",
    "duplicate_key_text", "cljn_alloc_state",
})
# The effects, in column order.
ORDER = ("throw", "io", "state")
NONE, DATA = "none", "-"


def writable_data(nm_lines: str) -> set[str]:
    """The writable data symbols (`d`, `D`, `b`, `B`) of `nm` output,
    without compiler-suffixed statics (`name.N`)."""
    names = set()
    for line in nm_lines.splitlines():
        fields = line.split()
        if len(fields) == 3 and fields[1] in "dDbB" and "." not in fields[2]:
            names.add(fields[2])
    return names


def observable(writable: set[str]) -> set[str]:
    """The writable globals that hold state a program observes."""
    return {name for name in writable
            if not name.startswith(INTERNAL_PREFIXES) and name not in INTERNAL_DATA}


def raisers(refs: dict[str, set[str]]) -> set[str]:
    """`cljn_throw` and the `throw_*` helpers of the graph."""
    symbols = set(refs) | {target for targets in refs.values() for target in targets}
    return {symbol for symbol in symbols if symbol.startswith("throw_")} | {"cljn_throw"}


def is_fatal(targets: set[str], io: set[str]) -> bool:
    """Whether references `targets` are a fatal diagnostic: their only I/O
    writes `stderr` and exits."""
    return (targets & io) <= FATAL_REFERENCES and "stderr" in targets and bool(
        targets & {"exit", "_exit"})


def cut_graph(refs: dict[str, set[str]], io: set[str]) -> dict[str, set[str]]:
    """`refs` without the callees of the collector and of the raisers, and
    without the references of fatal diagnostics."""
    barriers = COLLECTOR | raisers(refs)
    graph = {}
    for source, targets in refs.items():
        if source in barriers:
            graph[source] = set()
        elif is_fatal(targets, io):
            graph[source] = targets - FATAL_REFERENCES
        else:
            graph[source] = set(targets)
    return graph


def derive(refs: dict[str, set[str]], indirect: set[str], undefined: set[str],
           writable: set[str]) -> dict[str, set[str]]:
    """The effects of every symbol that has one. O(symbols + references)
    per effect."""
    io = undefined - PURE_LIBRARY
    graph = cut_graph(refs, io)
    callers = indirect - COLLECTOR - raisers(refs)
    seeds = {
        "throw": THROW_ROOTS | raisers(refs),
        "io": io,
        "state": observable(writable),
    }
    effects: dict[str, set[str]] = {}
    for name, seed in seeds.items():
        for symbol in gc_effects.allocating(graph, seed | callers):
            effects.setdefault(symbol, set()).add(name)
    return effects


def column(kind: str, symbol: str, effects: dict[str, set[str]]) -> str:
    """The `effects` column of a row of `kind` for `symbol`."""
    if kind != "fn":
        return DATA
    found = effects.get(symbol, set())
    return ",".join(name for name in ORDER if name in found) or NONE


def mismatches(table: str, effects: dict[str, set[str]]) -> list[str]:
    """One message per row whose `effects` column disagrees with `effects`."""
    problems = []
    for columns in gc_effects.rows(table):
        expected = column(columns[0], columns[1], effects)
        actual = columns[5] if len(columns) > 5 else "(ausente)"
        if actual != expected:
            problems.append(f"{columns[1]}: efeitos={actual}, o grafo dá {expected}")
    return problems


def with_column(table: str, effects: dict[str, set[str]]) -> str:
    """`table` with every row's `effects` column set from `effects`; the
    first five columns are kept."""
    lines = []
    for line in table.splitlines():
        if line and not line.startswith("#"):
            columns = line.split("\t")[:5]
            columns.append(column(columns[0], columns[1], effects))
            line = "\t".join(columns)
        lines.append(line)
    return "\n".join(lines) + "\n"
