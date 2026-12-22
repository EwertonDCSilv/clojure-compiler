"""Namespace discovery and `ns` declarations for a set of Clojure source roots.

`Project` maps each namespace found under the source roots to its file, reads
it once and records what the static scan needs to resolve symbols: aliases,
`:refer`s, `:refer-clojure :exclude`, `:import`s, top-level definitions and the
deftype/defrecord classes the namespace declares.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Iterable, Optional

from reader import Node, ReadError, read_all

DATA = Path(__file__).resolve().parent / "data"
EXTENSIONS = (".clj", ".cljc")
DEF_HEADS = {
    "def", "defn", "defn-", "defmacro", "defonce", "defmulti", "defprotocol",
    "defrecord", "deftype", "definterface", "declare", "deftest", "defspec",
    "defstruct",
}
TYPE_HEADS = {"defrecord", "deftype", "definterface"}
# Classes that Clojure imports into every namespace (java.lang plus a few).
JAVA_LANG = {
    "Appendable", "ArithmeticException", "ArrayIndexOutOfBoundsException",
    "AssertionError", "Boolean", "Byte", "Character", "CharSequence", "Class",
    "ClassCastException", "ClassNotFoundException", "Cloneable", "Comparable",
    "Double", "Enum", "Error", "Exception", "Float", "IllegalArgumentException",
    "IllegalStateException", "IndexOutOfBoundsException", "Integer",
    "InterruptedException", "Iterable", "Long", "Math", "NullPointerException",
    "Number", "NumberFormatException", "Object", "Process", "ProcessBuilder",
    "ProcessHandle", "Runnable", "Runtime", "RuntimeException", "Short",
    "StackOverflowError", "StrictMath", "String", "StringBuffer", "StringBuilder",
    "System", "Thread", "ThreadDeath", "Throwable", "UnsupportedOperationException",
    "Void", "ThreadLocal", "InheritableThreadLocal", "AutoCloseable", "Readable",
    "SecurityException", "ClassLoader", "Package", "Record", "Iterable",
}


@dataclass
class Namespace:
    """Resolution context of one namespace file."""

    name: str
    path: Path
    forms: list[Node]
    aliases: dict[str, str] = field(default_factory=dict)
    refers: dict[str, str] = field(default_factory=dict)
    excludes: set[str] = field(default_factory=set)
    imports: dict[str, str] = field(default_factory=dict)
    defs: dict[str, str] = field(default_factory=dict)
    types: set[str] = field(default_factory=set)
    requires: list[str] = field(default_factory=list)
    refer_all: list[str] = field(default_factory=list)

    def class_name(self, short: str) -> str:
        """JVM class name of a deftype/defrecord declared here."""
        return f"{self.name.replace('-', '_')}.{short}"


def load_core_vars(path: Path = DATA / "clojure-core.tsv") -> dict[str, tuple[str, bool]]:
    """`name -> (kind, dynamic)` for clojure.core and the special forms."""
    table: dict[str, tuple[str, bool]] = {}
    for line in path.read_text().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        name, kind, dynamic = line.split("\t")
        table[name] = (kind, dynamic == "true")
    return table


class Project:
    """All namespaces reachable under ordered source roots (first root wins)."""

    def __init__(self, roots: Iterable[Path], features: frozenset[str] = frozenset({"clj"})):
        self.roots = [Path(r).resolve() for r in roots]
        self.features = features
        self.cache: dict[str, Optional[Namespace]] = {}

    def find_file(self, ns: str) -> Optional[Path]:
        """Source file for `ns`: `.clj` before `.cljc`, earlier roots first."""
        rel = ns.replace(".", "/").replace("-", "_")
        for root in self.roots:
            for ext in EXTENSIONS:
                candidate = root / (rel + ext)
                if candidate.is_file():
                    return candidate
        return None

    def namespace(self, ns: str) -> Optional[Namespace]:
        """Parsed namespace, or None when no source file declares it."""
        if ns not in self.cache:
            path = self.find_file(ns)
            self.cache[ns] = parse_namespace_file(path, self.features) if path else None
        return self.cache[ns]

    def closure(self, entries: Iterable[str]) -> list[Namespace]:
        """Entry namespaces and everything they require, in dependency order."""
        order: list[Namespace] = []
        seen: set[str] = set()

        def visit(name: str) -> None:
            if name in seen:
                return
            seen.add(name)
            ns = self.namespace(name)
            if ns is None:
                return
            for dep in ns.requires:
                visit(dep)
            order.append(ns)

        for entry in entries:
            visit(entry)
        return order


def parse_namespace_file(path: Path, features: frozenset[str]) -> Optional[Namespace]:
    """Read a file and build its Namespace; None when it has no `ns` form."""
    try:
        forms = read_all(path.read_text(), features)
    except ReadError:
        return None
    ns_form = next((f for f in forms if f.head_name() == "ns"), None)
    if ns_form is None or len(ns_form.items) < 2 or ns_form.items[1].kind != "symbol":
        return None
    ns = Namespace(ns_form.items[1].value, path, forms)
    for clause in ns_form.items[2:]:
        apply_ns_clause(ns, clause)
    collect_definitions(ns)
    return ns


def apply_ns_clause(ns: Namespace, clause: Node) -> None:
    """Record one `(:require ...)`, `(:use ...)`, `(:import ...)` or `(:refer-clojure ...)`."""
    if clause.kind != "list" or not clause.items or clause.items[0].kind != "keyword":
        return
    key = clause.items[0].value
    if key in (":require", ":use"):
        for spec in clause.items[1:]:
            apply_libspec(ns, spec, prefix="", use=key == ":use")
    elif key == ":import":
        for spec in clause.items[1:]:
            apply_import(ns, spec)
    elif key == ":refer-clojure":
        options = option_map(clause.items[1:])
        ns.excludes.update(symbol_names(options.get(":exclude")))
        for pair in pairs(options.get(":rename")):
            ns.excludes.add(pair[0])


def apply_libspec(ns: Namespace, spec: Node, prefix: str, use: bool = False) -> None:
    """Record a require/use libspec, including prefix lists `(a.b [c :as d])`.

    `:refer :all`, and `:use` without `:only`, refer every public var.
    """
    if spec.kind == "symbol":
        ns.requires.append(prefix + spec.value)
        if use:
            ns.refer_all.append(prefix + spec.value)
        return
    if spec.kind == "list" and spec.items and spec.items[0].kind == "symbol":
        for sub in spec.items[1:]:
            apply_libspec(ns, sub, prefix + spec.items[0].value + ".", use)
        return
    if spec.kind != "vector" or not spec.items or spec.items[0].kind != "symbol":
        return
    target = prefix + spec.items[0].value
    ns.requires.append(target)
    options = option_map(spec.items[1:])
    alias = options.get(":as") or options.get(":as-alias")
    if alias is not None and alias.kind == "symbol":
        ns.aliases[alias.value] = target
    refer = options.get(":refer") or options.get(":only")
    if (refer is not None and refer.kind == "keyword" and refer.value == ":all") or (use and refer is None):
        ns.refer_all.append(target)
    for name in symbol_names(refer):
        ns.refers[name] = target
    for old, new in pairs(options.get(":rename")):
        ns.refers[new] = f"{target}/{old}"


def apply_import(ns: Namespace, spec: Node) -> None:
    """Record `(:import [pkg A B])`, `(pkg A)` and fully qualified symbols."""
    if spec.kind == "symbol":
        full = spec.value
        ns.imports[full.rsplit(".", 1)[-1]] = full
    elif spec.kind in ("vector", "list") and spec.items and spec.items[0].kind == "symbol":
        package = spec.items[0].value
        for cls in spec.items[1:]:
            if cls.kind == "symbol":
                ns.imports[cls.value] = f"{package}.{cls.value}"


def option_map(items: list[Node]) -> dict[str, Node]:
    """Keyword/value pairs of a libspec or ns clause."""
    options: dict[str, Node] = {}
    for i in range(0, len(items) - 1, 2):
        if items[i].kind == "keyword":
            options[items[i].value] = items[i + 1]
    return options


def symbol_names(node: Optional[Node]) -> list[str]:
    """Symbol texts inside a vector/list, or [] for `:all` and missing nodes."""
    if node is None or node.kind not in ("vector", "list"):
        return []
    return [n.value for n in node.items if n.kind == "symbol"]


def pairs(node: Optional[Node]) -> list[tuple[str, str]]:
    """`(old, new)` symbol pairs of a `:rename` map."""
    if node is None or node.kind != "map":
        return []
    items = node.items
    return [(items[i].value, items[i + 1].value) for i in range(0, len(items) - 1, 2)
            if items[i].kind == "symbol" and items[i + 1].kind == "symbol"]


def collect_definitions(ns: Namespace) -> None:
    """Record top-level definition names (looking through `do` and `comment`-free forms)."""
    for form in ns.forms:
        for target in definition_forms(form):
            head = target.head_name()
            names = target.items[1:] if head == "declare" else target.items[1:2]
            if head == "defprotocol":
                names = names + [m.items[0] for m in target.items[2:] if m.kind == "list" and m.items]
            for name in names:
                if name.kind == "symbol":
                    ns.defs[name.value] = head
                    if head in TYPE_HEADS:
                        ns.types.add(name.value)
                        ns.defs["->" + name.value] = "defn"
                    if head == "defrecord":
                        ns.defs["map->" + name.value] = "defn"


def definition_forms(form: Node) -> list[Node]:
    """Definition forms anywhere inside `form`, outside quoted templates.

    A `def` nested in `let`, `do` or a reader conditional still interns its
    var when the enclosing form runs, so nested definitions count as well.
    """
    found: list[Node] = []
    stack = [form]
    while stack:
        node = stack.pop()
        head = node.head_name()
        if head in ("quote", "syntax-quote"):
            continue
        if head in DEF_HEADS or is_custom_definer(node):
            found.append(node)
        stack.extend(node.items)
    return found


def is_custom_definer(node: Node) -> bool:
    """`(defsomething name ...)` with a non-core `def*` head, such as `defn-switchable`.

    Heuristic: libraries name their definition macros `def...`; the first
    argument is then the defined name.
    """
    head = node.head_name()
    if not head:
        return False
    local = head.rsplit("/", 1)[-1]
    return (local.startswith("def") and local not in DEF_HEADS and len(local) > 3
            and len(node.items) > 1 and node.items[1].kind == "symbol")


def definition_name(form: Node) -> Optional[str]:
    """Name a top-level form defines, when it is a definition form."""
    if (form.head_name() in DEF_HEADS or is_custom_definer(form)) and len(form.items) > 1 \
            and form.items[1].kind == "symbol":
        return form.items[1].value
    return None
