#!/usr/bin/env python3
"""Checks and writes the inventory of the runtime's heap writes (#1173).

ADR-0035 makes the C runtime record every store of a Value into a heap
object: `GC_WRITE(obj, field, value)` stores and dirties the object's card,
`GC_DIRTY(obj)` dirties it after plain stores, and `GC_INIT(field, value)`
documents a store into an object allocated in the same function with no
safepoint since. This script scans the runtime fragments for stores into the
Value fields of heap objects, as `->field =`, `.field =`, `->field[i] =` and
`memcpy`/`memmove` into a Value array field, and fails on one that uses none
of the three. It also lists every barrier site, with its function, in
`config/gc-write-inventory.tsv`: without arguments it writes the file;
`--check` compares instead and exits with status 1 on any difference.

The scan is textual. A store through a pointer alias of a field (`Value *s =
o->slots; s[i] = v;`) escapes it; `CLJN_GC_VERIFY=1` checks those at run time.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
RUNTIME = ROOT / "src" / "compiler" / "clojure-codegen" / "runtime"
INVENTORY = ROOT / "config" / "gc-write-inventory.tsv"

# Value fields of the heap object layouts of 00_types.c.
HEAP_FIELDS = (
    "head", "tail", "meta", "freev", "items", "kv", "type_name", "map", "root",
    "arr", "pairs", "key", "val", "left", "right", "cmp", "edit", "slots", "cls",
    "value", "watches", "inner", "src", "pushback", "jclass", "num", "den",
    "unscaled", "keys", "vals",
)
ARRAY_FIELDS = ("freev", "items", "kv", "arr", "pairs", "slots", "vals")
FIELD = "|".join(HEAP_FIELDS)
STORE = re.compile(rf"(?:->|\.)(?P<field>{FIELD})\b(?:\[[^\]=]*\])?\s*(?:=(?!=)|\+=|-=)")
COPY = re.compile(rf"\bmem(?:cpy|move)\(\s*[^,]*->(?P<field>{'|'.join(ARRAY_FIELDS)})\b")
STORE_FIELD = re.compile(rf"(?:->|\.)({FIELD})\b")
BARRIER = re.compile(r"\b(GC_WRITE|GC_DIRTY|GC_INIT)\b")
# A store of an immediate creates no edge to a young object and needs no
# barrier: the right-hand side is a reserved immediate or a tagged fixnum or Char.
IMMEDIATE = re.compile(r"^\s*(?:NIL|EMPTY|TRUEV|FALSEV|MNODEKEY|MNOTFOUND|KW_TOMBSTONE|MK_FIX\([^;]*\)|MK_CHAR\([^;]*\))\s*;")
FUNCTION = re.compile(r"^(?:static\s+|CLJN_INTERNAL\s+|inline\s+|__attribute__\(\([^)]*\)\)\s+)*[A-Za-z_][\w\s\*]*?\b(?P<name>\w+)\s*\((?!.*\);\s*$)")

# Stores that look like heap writes but write C state outside the GC heap.
# Each entry: fragment, a pattern of the line, and why it is exempt.
EXEMPT = (
    ("20_values_and_functions.c", r"kw_table\.slots", "the weak keyword table is malloc memory"),
    ("60_records_and_dispatch.c", r"(current|e)->key = key", "protocol method table entries are malloc memory, a root"),
    ("29_bigdec.c", r"r\.unscaled = \(RatTemp\)", "a RatTemp is a C local, not a heap object"),
    ("155_http_connections.c", r"cs->head", "the connection table is malloc memory"),
    ("99_regex_parse.c", r"nodes\[", "regex parse nodes are malloc memory"),
    ("99_regex_syntax.c", r"(n->left|n->right|nodes\[|out->cls)", "regex parse nodes are malloc memory"),
    ("99_regex_program.c", r"p\.src", "a regex program is malloc memory"),
)


@dataclass(frozen=True)
class Site:
    """One store into a heap object field, with how it is recorded."""

    fragment: str
    function: str
    field: str
    kind: str  # GC_WRITE, GC_DIRTY, GC_INIT, or RAW for a missing barrier
    line: int

    def row(self) -> str:
        """The inventory row: fragment, function, field and barrier kind."""
        return f"{self.fragment}\t{self.function}\t{self.field}\t{self.kind}"


def exempt(fragment: str, text: str) -> bool:
    """Whether the store on `text` writes memory outside the GC heap."""
    return any(f == fragment and re.search(p, text) for f, p, _ in EXEMPT)


def strip_comments(text: str) -> str:
    """`text` with its `/* ... */` and `//` comments blanked, lines kept."""
    text = re.sub(r"/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m.group(0)), text, flags=re.S)
    return re.sub(r"//[^\n]*", "", text)


def scan_fragment(fragment: str, source: str) -> list[Site]:
    """The heap stores and barrier macros of one fragment, in line order."""
    sites: list[Site] = []
    function = "<file>"
    for number, line in enumerate(strip_comments(source).splitlines(), start=1):
        header = FUNCTION.match(line)
        if header and not line.startswith((" ", "\t")):
            function = header.group("name")
        if line.lstrip().startswith("#define"):
            continue
        sites.extend(scan_line(fragment, function, number, line))
    return sites


def scan_line(fragment: str, function: str, number: int, line: str) -> list[Site]:
    """The sites of one comment-free source line."""
    sites = []
    for macro in re.finditer(r"\bGC_WRITE\s*\(", line):
        field = STORE_FIELD.search(line, macro.end())
        sites.append(Site(fragment, function, field.group(1) if field else "?", "GC_WRITE", number))
    for macro in re.finditer(r"\bGC_INIT(?:_COPY)?\s*\(", line):
        field = STORE_FIELD.search(line, macro.end())
        sites.append(Site(fragment, function, field.group(1) if field else "?", "GC_INIT", number))
    for macro in re.finditer(r"\bGC_DIRTY\s*\(", line):
        sites.append(Site(fragment, function, "*", "GC_DIRTY", number))
    if exempt(fragment, line):
        return sites
    for store in STORE.finditer(line):
        if not BARRIER.search(line) and not IMMEDIATE.match(line[store.end():]):
            sites.append(Site(fragment, function, store.group("field"), "RAW", number))
    for store in COPY.finditer(line):
        if not BARRIER.search(line):
            sites.append(Site(fragment, function, store.group("field"), "RAW", number))
    return sites


def scan(runtime: Path) -> list[Site]:
    """Every site of every runtime fragment, in fragment and line order."""
    sites: list[Site] = []
    fragments = [p for p in runtime.glob("*.c") if p.name[0].isdigit()]
    for path in sorted(fragments, key=lambda p: (int(p.name.split("_")[0]), p.name)):
        sites.extend(scan_fragment(path.name, path.read_text(encoding="utf-8")))
    return sites


def render(sites: list[Site]) -> str:
    """The inventory file: a header and one row per barrier site."""
    rows = ["# fragment\tfunction\tfield\tbarrier (generated by scripts/gc-write-barrier.py)"]
    rows.extend(site.row() for site in sites if site.kind != "RAW")
    return "\n".join(rows) + "\n"


def main() -> int:
    """Writes or checks the inventory; fails on a store without a barrier."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="compare instead of writing")
    args = parser.parse_args()
    sites = scan(RUNTIME)
    raw = [s for s in sites if s.kind == "RAW"]
    for site in raw:
        print(f"barreira ausente: runtime/{site.fragment}:{site.line} ({site.function}, campo {site.field}):"
              " use GC_WRITE, GC_DIRTY ou GC_INIT", file=sys.stderr)
    text = render(sites)
    if args.check:
        current = INVENTORY.read_text(encoding="utf-8") if INVENTORY.exists() else ""
        if current != text:
            print(f"inventário desatualizado: {INVENTORY.relative_to(ROOT)}; rode make gc-write-inventory",
                  file=sys.stderr)
            return 1
    else:
        INVENTORY.write_text(text, encoding="utf-8")
    return 1 if raw else 0


if __name__ == "__main__":
    sys.exit(main())
