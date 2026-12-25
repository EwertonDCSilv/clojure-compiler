"""Symbols and references of the native C runtime object (#1205).

The runtime is one translation unit (`runtime_all.c` includes the fragments
in order). [`compile_runtime`] builds it once without optimization, with
debug lines and one section per function and object, so every function and
`static` survives and each section's relocations name what it refers to.

- `nm -l --defined-only` gives each defined symbol with the source line that
  defines it, hence its fragment ([`defined_symbols`]);
- `readelf -rW` gives, for each `.rela.<section>`, the symbols that section
  refers to ([`references`]); a section is named after its symbol, such as
  `.text.cljn_gc_enter`;
- `nm -u` lists the symbols the platform libraries provide
  ([`undefined_symbols`]), each mapped to the library that defines it from
  the dynamic symbol tables of the C and math libraries ([`library_of`]).

The parsers are pure functions of the tool output, so they are tested
without a compiler. Function-local statics (`alphabet.9`) and anonymous
sections (`.rodata`) are dropped: their numbering depends on the compiler
and they are private to one definition.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import re
import subprocess

# Flags that keep every definition and give each one its own section.
COMPILE_FLAGS = ("-O0", "-g", "-ffunction-sections", "-fdata-sections", "-c")

# The prefixes of per-symbol sections; the rest of the name is the symbol.
SECTION_PREFIXES = (
    ".text.",
    ".data.rel.ro.local.",
    ".data.rel.ro.",
    ".data.rel.local.",
    ".data.rel.",
    ".data.",
    ".bss.",
    ".rodata.",
    ".tbss.",
    ".tdata.",
)

# The shared platform libraries a runtime symbol can come from, in lookup
# order; the compiler's support library (`libgcc`) is tried last.
LIBRARIES = ("libm.so.6", "libc.so.6")
SUPPORT_LIBRARY = "libgcc"

NM_LINE = re.compile(r"^[0-9a-f]+\s+(?P<kind>\w)\s+(?P<name>\S+)\s+(?P<file>[^:\s]+):\d+$")
RELA_HEADER = re.compile(r"^Relocation section '\.rela(?P<section>\.[^']+)'")
RELA_ENTRY = re.compile(r"^[0-9a-f]+\s+[0-9a-f]+\s+R_\S+\s+[0-9a-f]+\s+(?P<symbol>[^\s+]+)")


@dataclass(frozen=True)
class Symbol:
    """A symbol the runtime object defines."""

    name: str
    fragment: str
    exported: bool
    function: bool


def compile_runtime(cc: str, runtime_dir: Path, output: Path) -> None:
    """Compile `runtime_all.c` of `runtime_dir` to the object `output`."""
    source = runtime_dir / "runtime_all.c"
    subprocess.run([cc, *COMPILE_FLAGS, str(source), "-o", str(output)], check=True)


def tool_output(command: list[str]) -> str:
    """The standard output of `command`, which must succeed."""
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def defined_symbols(nm_lines: str) -> list[Symbol]:
    """The symbols of `nm -l --defined-only` output with their fragments.

    An uppercase kind is a global symbol; `T`/`t` are functions. A symbol
    without a source line or with a compiler suffix (`name.N`) is skipped.
    """
    symbols = []
    for line in nm_lines.splitlines():
        match = NM_LINE.match(line)
        if match is None or "." in match["name"]:
            continue
        kind = match["kind"]
        symbols.append(
            Symbol(
                name=match["name"],
                fragment=Path(match["file"]).name,
                exported=kind.isupper(),
                function=kind in "Tt",
            )
        )
    return sorted(symbols, key=lambda symbol: symbol.name)


def section_symbol(section: str) -> str | None:
    """The symbol a per-symbol section is named after, or None."""
    for prefix in SECTION_PREFIXES:
        if section.startswith(prefix):
            return section[len(prefix):]
    return None


def references(readelf_lines: str) -> dict[str, set[str]]:
    """Each symbol's referenced symbols, from `readelf -rW` output.

    A reference through a section symbol (`.text.helper`) names that
    section's symbol; references to anonymous sections are dropped.
    """
    refs: dict[str, set[str]] = {}
    current: str | None = None
    for line in readelf_lines.splitlines():
        header = RELA_HEADER.match(line)
        if header is not None:
            current = section_symbol(header["section"])
            continue
        entry = RELA_ENTRY.match(line.strip())
        if current is None or entry is None:
            continue
        target = entry["symbol"]
        if target.startswith("."):
            target = section_symbol(target)
        if target and "." not in target and target != current:
            refs.setdefault(current, set()).add(target)
    return refs


def undefined_symbols(nm_lines: str) -> list[str]:
    """The names of `nm -u` output, sorted."""
    names = (line.split()[-1] for line in nm_lines.splitlines() if line.strip())
    return sorted(set(names))


def library_exports(nm_dynamic_lines: str) -> set[str]:
    """The defined names of `nm --defined-only` output over a shared library
    (`-D`) or an archive, without symbol versions; an archive's member
    headers have one field and are skipped."""
    exports = set()
    for line in nm_dynamic_lines.splitlines():
        fields = line.split()
        if len(fields) >= 3:
            exports.add(fields[2].split("@")[0])
    return exports


def library_of(symbol: str, exports: dict[str, set[str]]) -> str:
    """The first library of [`LIBRARIES`], then [`SUPPORT_LIBRARY`], that
    exports `symbol`, or `unknown` when none does."""
    for library in (*LIBRARIES, SUPPORT_LIBRARY):
        if symbol in exports.get(library, set()):
            return library
    return "unknown"
