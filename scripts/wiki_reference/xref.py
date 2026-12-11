"""Cross-references between documented items: callers, callees and tests.

References are lexical. A name is tracked only when exactly one item of a
language defines it, so common names such as `new` or `fmt` are not guessed.
Comments are removed before scanning; string literals are kept because the
Rust ABI table names C runtime functions as strings. An occurrence counts as a
reference from the innermost item whose line range contains it.
"""

from __future__ import annotations

import re
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path

from model import Item, SourceFile

RUST_C_WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
CLJ_WORD = re.compile(r"[A-Za-z_*+!?<>=][\w*+!?<>=\-'.]*")
COMMENTS = {"Rust": re.compile(r"//[^\n]*|/\*.*?\*/", re.S),
            "C": re.compile(r"//[^\n]*|/\*.*?\*/", re.S),
            "Clojure": re.compile(r";[^\n]*"),
            "Python": re.compile(r"#[^\n]*"),
            "Shell": re.compile(r"(?m)^\s*#[^\n]*")}
FAMILY = {"Rust": "Rust", "C": "C", "Clojure": "Clojure", "Python": "Python", "Shell": "Shell"}
CALLABLE = {"fn", "method", "c function", "macro", "py function", "shell function"}
MIN_NAME = 3


@dataclass(frozen=True)
class Ref:
    """One reference site: the referring file, item (if any) and line."""

    path: str
    item: str
    kind: str
    line: int


@dataclass
class CrossReferences:
    """Callers and callees per item, keyed by (path, item name, line)."""

    callers: dict[tuple, list[Ref]] = field(default_factory=lambda: defaultdict(list))
    callees: dict[tuple, list[Ref]] = field(default_factory=lambda: defaultdict(list))

    def file_users(self, source: SourceFile) -> dict[str, int]:
        """Count references from other files to items defined in `source`."""
        users: dict[str, int] = defaultdict(int)
        for item in source.items:
            for ref in self.callers.get(key(source.path, item), []):
                if ref.path != source.path:
                    users[ref.path] += 1
        return users

    def file_dependencies(self, source: SourceFile) -> dict[str, int]:
        """Count references from `source` to items defined in other files."""
        deps: dict[str, int] = defaultdict(int)
        for item in source.items:
            for ref in self.callees.get(key(source.path, item), []):
                if ref.path != source.path:
                    deps[ref.path] += 1
        return deps


def key(path: str, item: Item) -> tuple:
    """Return the identity of an item across the reference index."""
    return path, item.name, item.line


def crate_dependencies(root: Path) -> dict[str, set[str]]:
    """Map each compiler crate directory to the crate directories it may reference."""
    deps = {}
    for manifest in (root / "src" / "compiler").glob("*/Cargo.toml"):
        crate = f"src/compiler/{manifest.parent.name}"
        names = re.findall(r"(?m)^(clojure-[a-z-]+)(?:\.workspace)?\s*=", manifest.read_text())
        deps[crate] = {crate} | {f"src/compiler/{name}" for name in names}
    return deps


def build(root: Path, sources: dict[str, SourceFile]) -> CrossReferences:
    """Scan every code file and record references to uniquely named items."""
    definitions = unique_definitions(sources)
    deps = crate_dependencies(root)
    namespaces = clojure_namespaces(root, sources)
    xrefs = CrossReferences()
    for path, source in sources.items():
        text = COMMENTS[source.language].sub(blank, (root / path).read_text())
        word = CLJ_WORD if source.language == "Clojure" else RUST_C_WORD
        enclosing = Enclosing(source)
        seen = set()
        for number, line in enumerate(text.split("\n"), 1):
            for match in word.finditer(line):
                target = lookup(definitions, source.language, match.group(0))
                if not target or (path, number) == (target[0], target[1].line):
                    continue
                if not visible(path, target) or not used_as_reference(line, match, target[1]):
                    continue
                if not crate_allows(deps, path, target[0]):
                    continue
                if source.language == "Clojure" and not ns_allows(namespaces, path, target[0]):
                    continue
                caller = enclosing.at(number)
                if caller is target[1] or (match.group(0), caller and caller.name, path) in seen:
                    continue
                seen.add((match.group(0), caller and caller.name, path))
                record(xrefs, path, caller, number, target)
    return xrefs


def lookup(definitions: dict, language: str, name: str) -> tuple[str, Item] | None:
    """Resolve a token in its own language; Rust also reaches `cljn_*` C symbols."""
    target = definitions.get((FAMILY[language], name))
    if target is None and language == "Rust" and name.startswith("cljn_"):
        target = definitions.get(("C", name))
    return target


def owner(path: str) -> str:
    """Return the crate directory or top-level folder that owns a path."""
    parts = path.split("/")
    return "/".join(parts[:3]) if path.startswith("src/compiler/") else parts[0]


CORE_FILE = "src/compiler/clojure-native-cli/src/core_compiled.clj"


def clojure_namespaces(root: Path, sources: dict[str, SourceFile]) -> dict[str, tuple[str, set[str]]]:
    """Map each Clojure file to its namespace and the namespaces its `ns` form names."""
    result = {}
    for path, source in sources.items():
        if source.language != "Clojure":
            continue
        text = (root / path).read_text()
        match = re.search(r"\(ns\s+(?:\^\S+\s+)?([\w.\-]+)", text)
        if not match:
            result[path] = ("", set())
            continue
        form_end = text.find("\n(", match.end())
        ns_form = text[match.start():form_end if form_end > 0 else len(text)]
        result[path] = (match.group(1), set(re.findall(r"[\[\s(]([a-z][\w\-]*(?:\.[\w\-]+)+)", ns_form)))
    return result


def ns_allows(namespaces: dict, path: str, target_path: str) -> bool:
    """A Clojure file sees its own definitions, the compiled core and required namespaces."""
    if path == target_path or target_path == CORE_FILE:
        return True
    target_ns = namespaces.get(target_path, ("", set()))[0]
    return bool(target_ns) and target_ns in namespaces.get(path, ("", set()))[1]


def crate_allows(deps: dict[str, set[str]], path: str, target_path: str) -> bool:
    """Rust may only reference crates it depends on; C stays inside its crate."""
    source_crate, target_crate = owner(path), owner(target_path)
    if source_crate not in deps or target_crate not in deps:
        return True
    return target_crate in deps[source_crate]


def visible(path: str, target: tuple[str, Item]) -> bool:
    """Apply visibility: test helpers per file, private items per crate or file."""
    target_path, item = target
    if "/tests/" in target_path or target_path.startswith("tests/"):
        return path == target_path
    if item.visibility == "static":
        return path == target_path or owner(path) == owner(target_path) and path.endswith(".c")
    if item.visibility in ("private", "pub(crate)") or item.visibility.startswith("pub(in"):
        return owner(path) == owner(target_path)
    return True


def used_as_reference(line: str, match: re.Match, item: Item) -> bool:
    """Require call or path syntax for functions; any use counts for types and data."""
    if item.kind not in CALLABLE:
        return True
    before = line[:match.start()].rstrip()
    after = line[match.end():].lstrip()
    if before.endswith("\"") and after.startswith("\""):
        return True
    if item.kind == "method":
        return (before.endswith(".") or before.endswith("::")) and after.startswith(("(", "::<"))
    if before.endswith("."):
        return False
    return after.startswith(("(", "!", "::<")) or (item.kind == "shell function")


def blank(match: re.Match) -> str:
    """Replace a comment by spaces, preserving line numbers."""
    return re.sub(r"[^\n]", " ", match.group(0))


def unique_definitions(sources: dict[str, SourceFile]) -> dict[tuple, tuple[str, Item]]:
    """Map (language family, name) to its single defining item."""
    found: dict[tuple, list[tuple[str, Item]]] = defaultdict(list)
    for path, source in sources.items():
        for item in source.items:
            if item.kind in ("test", "trait impl method") or len(item.name) < MIN_NAME:
                continue
            found[(FAMILY[source.language], item.name)].append((path, item))
    return {name: entries[0] for name, entries in found.items() if len(entries) == 1}


def record(xrefs: CrossReferences, path: str, caller: Item | None, line: int,
           target: tuple[str, Item]) -> None:
    """Store one reference in both directions."""
    target_path, target_item = target
    caller_name = caller.name if caller else "(top level)"
    caller_kind = caller.kind if caller else ""
    xrefs.callers[key(target_path, target_item)].append(Ref(path, caller_name, caller_kind, line))
    if caller:
        xrefs.callees[key(path, caller)].append(
            Ref(target_path, target_item.name, target_item.kind, target_item.line))


class Enclosing:
    """Find the innermost item of a file that contains a line."""

    def __init__(self, source: SourceFile):
        """Index the items of `source` by their line ranges."""
        self.items = sorted(source.items, key=lambda item: (item.line, -item.end_line))

    def at(self, line: int) -> Item | None:
        """Return the innermost item whose range contains `line`."""
        best = None
        for item in self.items:
            if item.line > line:
                break
            if item.end_line >= line and (best is None or item.line >= best.line):
                best = item
        return best
