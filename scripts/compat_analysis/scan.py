"""Static reference extraction: what each namespace asks of the compiler.

`scan_namespace` walks every top-level form with lexical scope (let, fn, loop,
for, doseq, letfn, catch, destructuring, deftype fields, gensyms) and emits one
`Ref` per use of something the native compiler must provide: a clojure.core
var in call or value position, a special form, a library var, a host class or
member, a protocol extension to a host class, an interface implemented by a
deftype/reify, a `binding` or `set!` of a var.

Each reference carries a context:

- `runtime`: ordinary code compiled into the program;
- `macro-time`: evaluated by the build-time interpreter (a `defmacro` body
  outside syntax-quote, or an unquote inside it);
- `emitted`: inside a syntax-quote, so compiled where the macro is used;
- `macro-helper`: runtime code of a function that a macro calls during
  expansion, so the interpreter evaluates it too (see `macro_time_closure`).
"""

from __future__ import annotations

from dataclasses import dataclass, replace
import re
from typing import Iterable, Optional

from project import JAVA_LANG, Namespace, Project, definition_name
from reader import Node, symbol_parts

BINDING_HEADS = {
    "let", "let*", "loop", "loop*", "when-let", "if-let", "when-some", "if-some",
    "with-open", "dotimes", "when-first", "with-local-vars", "with-redefs",
}
THREADING_FIRST = {"->", "some->", "doto"}
THREADING_LAST = {"->>", "some->>"}
SKIPPED_HEADS = {"quote", "comment", "ns", "in-ns", "defprotocol", "definterface", "declare"}
DEF_LIKE = {"def", "defn", "defn-", "defmacro", "defonce", "defmulti", "deftest", "defspec"}
# `%` names in `#(...)` bodies and in `:post` conditions are never vars.
ANON_ARG_RE = re.compile(r"%(\d+|&)?")
# clojure.test assertion syntax inside `is`; not vars.
ASSERT_EXPRS = {"thrown?", "thrown-with-msg?"}


@dataclass(frozen=True)
class Ref:
    """One use of a compiler-provided capability at a source position."""

    kind: str
    name: str
    argc: int
    ctx: str
    ns: str
    file: str
    line: int
    col: int
    owner: str
    detail: str = ""

    def key(self) -> tuple[str, str, int, str]:
        """Identity of the capability, independent of where it is used."""
        ctx = "macro-time" if self.ctx in ("macro-time", "macro-helper") else "runtime"
        return (self.kind, self.name, self.argc, ctx)


@dataclass(frozen=True)
class Resolution:
    """What a symbol denotes in a namespace: a category and a qualified name."""

    category: str
    name: str


class Scanner:
    """Walks the forms of one namespace and collects references."""

    def __init__(self, project: Project, ns: Namespace, core: dict[str, tuple[str, bool]]):
        self.project = project
        self.ns = ns
        self.core = core
        self.refs: list[Ref] = []
        self.owner = ""

    # -- resolution -------------------------------------------------------

    def resolve(self, text: str, locals_: frozenset[str]) -> Resolution:
        """Resolve a symbol text the way the Clojure compiler would."""
        if text in locals_ or text.endswith("#") or ANON_ARG_RE.fullmatch(text):
            return Resolution("local", text)
        ns_part, name = symbol_parts(text)
        if ns_part is not None:
            return self.resolve_qualified(ns_part, name)
        return self.resolve_simple(text)

    def resolve_qualified(self, ns_part: str, name: str) -> Resolution:
        """Resolve `ns_part/name` through aliases, namespaces and classes."""
        target = self.ns.aliases.get(ns_part, ns_part)
        if target == "clojure.core":
            return Resolution("core", name) if name in self.core else Resolution("unresolved", f"clojure.core/{name}")
        cls = self.resolve_class(ns_part)
        if cls is not None and ns_part not in self.ns.aliases:
            return Resolution("static", f"{cls}/{name}")
        other = self.project.namespace(target)
        if other is not None:
            if name not in other.defs:
                return Resolution("unresolved", f"{target}/{name}")
            return Resolution("project", f"{target}/{name}")
        if ns_part in self.ns.aliases or "." in target:
            return Resolution("lib", f"{target}/{name}")
        return Resolution("unresolved", f"{ns_part}/{name}")

    def resolve_simple(self, text: str) -> Resolution:
        """Resolve an unqualified symbol."""
        kind = self.core.get(text, ("", False))[0]
        if kind == "special":
            return Resolution("special", text)
        if text in ASSERT_EXPRS:
            return Resolution("local", text)
        if text.startswith(".") and text not in (".", ".."):
            return Resolution("imethod", text[1:])
        if text.endswith(".") and text not in (".", ".."):
            return Resolution("ctor", self.resolve_class(text[:-1]) or text[:-1])
        if text in self.ns.defs:
            return Resolution("project", f"{self.ns.name}/{text}")
        if text in self.ns.refers:
            return self.resolve_refer(self.ns.refers[text], text)
        referred = self.referred_all(text)
        if referred is not None:
            return referred
        if kind and text not in self.ns.excludes:
            return Resolution("core", text)
        cls = self.resolve_class(text)
        return Resolution("class", cls) if cls else Resolution("unresolved", text)

    def referred_all(self, text: str) -> Optional[Resolution]:
        """Resolve through `:refer :all`/`:use` of a project namespace."""
        for target in self.ns.refer_all:
            other = self.project.namespace(target)
            if other is not None and text in other.defs:
                return Resolution("project", f"{target}/{text}")
        return None

    def resolve_refer(self, target: str, text: str) -> Resolution:
        """Resolve a `:refer`/`:rename` entry to project, core or library."""
        qualified = target if "/" in target else f"{target}/{text}"
        ns_name = qualified.rsplit("/", 1)[0]
        if ns_name == "clojure.core":
            return Resolution("core", qualified.rsplit("/", 1)[1])
        other = self.project.namespace(ns_name)
        if other is None:
            return Resolution("lib", qualified)
        name = qualified.rsplit("/", 1)[1]
        return Resolution("project" if name in other.defs else "unresolved", qualified)

    def resolve_class(self, text: str) -> Optional[str]:
        """JVM class name for a class symbol, or None."""
        if text in self.ns.imports:
            return self.ns.imports[text]
        if text in JAVA_LANG:
            return f"java.lang.{text}"
        if text in self.ns.types:
            return self.ns.class_name(text)
        last = text.rsplit(".", 1)[-1]
        if "." in text and last[:1].isupper():
            return text
        return None

    # -- emission ---------------------------------------------------------

    def emit(self, node: Node, kind: str, name: str, ctx: str, argc: int = -1, detail: str = "") -> None:
        """Record a reference at `node`'s position."""
        self.refs.append(Ref(kind, name, argc, ctx, self.ns.name, str(self.ns.path),
                             node.line, node.col, self.owner, detail))

    def emit_head(self, node: Node, res: Resolution, argc: int, ctx: str) -> None:
        """Record the head symbol of a call."""
        kinds = {
            "special": "special", "project": "project-call", "lib": "lib-call",
            "static": "static-call", "imethod": "imethod", "ctor": "ctor",
            "unresolved": "unresolved-call",
        }
        if res.category == "core":
            core_kind = self.core[res.name][0]
            kind = {"macro": "core-macro", "fn": "core-call"}.get(core_kind, "core-value")
            self.emit(node, kind, res.name, ctx, argc)
        elif res.category in kinds:
            self.emit(node, kinds[res.category], res.name, ctx, argc)
        elif res.category == "class":
            self.emit(node, "class", res.name, ctx)

    def emit_value(self, node: Node, res: Resolution, ctx: str) -> None:
        """Record a symbol used as a value."""
        if res.category == "core":
            core_kind, dynamic = self.core[res.name]
            if core_kind in ("fn", "var"):
                self.emit(node, "core-value", res.name, ctx, detail="dynamic" if dynamic else "")
        elif res.category in ("project", "lib", "static", "class", "unresolved"):
            kind = {"project": "project-value", "lib": "lib-value", "static": "static-field",
                    "class": "class", "unresolved": "unresolved-value"}[res.category]
            self.emit(node, kind, res.name, ctx)

    # -- walking ----------------------------------------------------------

    def scan_top(self, form: Node) -> None:
        """Walk one top-level form, looking through a top-level `do`."""
        if form.head_name() == "do":
            for item in form.items[1:]:
                self.scan_top(item)
            return
        name = definition_name(form)
        self.owner = f"{self.ns.name}/{name}" if name else f"<{form.head_name() or form.kind}@{form.line}>"
        self.walk(form, frozenset(), "runtime")

    def walk(self, node: Node, locals_: frozenset[str], ctx: str) -> None:
        """Walk any form in a lexical scope and context."""
        if node.kind == "symbol":
            self.emit_value(node, self.resolve(node.value, locals_), ctx)
        elif node.kind == "list":
            self.walk_list(node, locals_, ctx)
        elif node.kind in ("vector", "map", "set", "tagged"):
            self.walk_all(node.items, locals_, ctx)
        if "param-tags" in node.features:
            self.emit(node, "reader-feature", "param-tags", ctx)

    def walk_all(self, nodes: Iterable[Node], locals_: frozenset[str], ctx: str) -> None:
        """Walk each node in the same scope."""
        for item in nodes:
            self.walk(item, locals_, ctx)

    def walk_list(self, node: Node, locals_: frozenset[str], ctx: str, extra: int = 0) -> None:
        """Walk a call or special form; `extra` adds threaded arguments to the arity."""
        if not node.items:
            return
        head = node.items[0]
        if head.kind != "symbol":
            if ctx == "macro-time" and head.kind in ("set", "map", "keyword", "vector"):
                self.emit(node, "callable-literal", head.kind, ctx, len(node.items) - 1 + extra)
            self.walk_all(node.items, locals_, ctx)
            return
        if head.value in ("syntax-quote", "unquote", "unquote-splicing"):
            self.walk_quoting(node, locals_, ctx)
            return
        res = self.resolve(head.value, locals_)
        argc = len(node.items) - 1 + extra
        self.emit_head(head, res, argc, ctx)
        name = res.name if res.category in ("core", "special") else None
        if name in SKIPPED_HEADS:
            return
        if self.walk_special(name, node, locals_, ctx):
            return
        args = node.items[1:]
        local_name = res.name.rsplit("/", 1)[-1]
        if local_name in DEF_LIKE and args and args[0].kind == "symbol":
            args = args[1:]
        elif res.category in ("project", "lib") and local_name.startswith("def") and args \
                and args[0].kind == "symbol":
            self.walk_fn_tail(args[1:], locals_, ctx)
            return
        if res.category == "project" and self.is_project_macro(res.name) and args and args[0].kind == "vector":
            self.walk_bindings(args, locals_, ctx, "let")
            return
        self.walk_all(args, locals_, ctx)

    def is_project_macro(self, qualified: str) -> bool:
        """True when `qualified` names a defmacro of a project namespace."""
        ns_name, _, name = qualified.rpartition("/")
        other = self.project.namespace(ns_name)
        return other is not None and other.defs.get(name) == "defmacro"

    def walk_quoting(self, node: Node, locals_: frozenset[str], ctx: str) -> None:
        """Syntax-quote switches to `emitted`; unquote returns to the macro's context."""
        head = node.items[0].value
        inner = node.items[1] if len(node.items) > 1 else None
        if inner is None:
            return
        if head == "syntax-quote":
            if ctx == "macro-time":
                self.walk(inner, locals_, "emitted")
            else:
                self.walk_unquotes(inner, locals_, ctx)
        else:
            self.walk(inner, locals_, "macro-time" if ctx == "emitted" else ctx)

    def walk_unquotes(self, node: Node, locals_: frozenset[str], ctx: str) -> None:
        """Inside runtime syntax-quote, only unquoted parts are code."""
        if node.kind == "list" and node.head_name() in ("unquote", "unquote-splicing"):
            self.walk_all(node.items[1:], locals_, ctx)
            return
        for item in node.items:
            self.walk_unquotes(item, locals_, ctx)

    def walk_special(self, name: Optional[str], node: Node, locals_: frozenset[str], ctx: str) -> bool:
        """Handle binding and definition forms; False when `name` is ordinary."""
        args = node.items[1:]
        handler = SPECIAL_HANDLERS.get(name or "")
        if handler is not None:
            handler(self, node, args, locals_, ctx)
            return True
        if name in BINDING_HEADS:
            self.walk_bindings(args, locals_, ctx, name)
            return True
        if name in THREADING_FIRST or name in THREADING_LAST:
            self.walk_threading(args, locals_, ctx)
            return True
        return False

    def walk_bindings(self, args: list[Node], locals_: frozenset[str], ctx: str, name: str) -> None:
        """let-like forms: bind each pattern after walking its init expression."""
        if not args or args[0].kind != "vector":
            self.walk_all(args, locals_, ctx)
            return
        items = args[0].items
        scope = locals_
        for i in range(0, len(items) - 1, 2):
            if name == "with-redefs":
                self.walk(items[i], scope, ctx)
            self.walk(items[i + 1], scope, ctx)
            if name != "with-redefs":
                scope = scope | pattern_symbols(items[i])
        self.walk_all(args[1:], scope, ctx)

    def walk_threading(self, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
        """`->`-style forms: each step receives one more argument."""
        if not args:
            return
        self.walk(args[0], locals_, ctx)
        for step in args[1:]:
            if step.kind == "list":
                self.walk_list(step, locals_, ctx, extra=1)
            elif step.kind == "symbol":
                res = self.resolve(step.value, locals_)
                self.emit_head(step, res, 1, ctx)
            else:
                self.walk(step, locals_, ctx)

    def walk_fn_tail(self, tail: list[Node], locals_: frozenset[str], ctx: str) -> None:
        """Arities of fn/defn after the name: `[args] body` or `([args] body)...`."""
        while tail and tail[0].kind in ("symbol", "string", "map"):
            if tail[0].kind == "symbol":
                locals_ = locals_ | {tail[0].value}
            tail = tail[1:]
        if tail and tail[0].kind == "vector":
            self.walk_all(tail[1:], locals_ | pattern_symbols(tail[0]), ctx)
            return
        for arity in tail:
            if arity.kind == "list" and arity.items and arity.items[0].kind == "vector":
                self.walk_all(arity.items[1:], locals_ | pattern_symbols(arity.items[0]), ctx)

    def walk_impls(self, specs: list[Node], locals_: frozenset[str], ctx: str, kind: str) -> None:
        """Protocol/interface names and method bodies of deftype, reify and extend forms."""
        for spec in specs:
            if spec.kind == "symbol" or spec.kind == "nil":
                self.emit_type_target(spec, locals_, ctx, kind)
            elif spec.kind == "list" and spec.items:
                self.walk_fn_tail(spec.items[1:], locals_, ctx)

    def emit_type_target(self, spec: Node, locals_: frozenset[str], ctx: str, kind: str) -> None:
        """Record a host class or interface named in a type body."""
        if spec.kind == "nil":
            self.emit(spec, kind, "nil", ctx)
            return
        res = self.resolve(spec.value, locals_)
        if res.category == "class" and not res.name.startswith(self.ns.name.replace("-", "_") + "."):
            self.emit(spec, kind, res.name, ctx)
        elif res.category == "unresolved" and spec.value[:1].isupper():
            self.emit(spec, kind, spec.value, ctx, detail="unresolved")


def handle_fn(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(fn name? ...)`."""
    s.walk_fn_tail(args, locals_, ctx)


def handle_defn(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(defn name doc? attr? ...)`; a `defmacro` body is macro-time."""
    is_macro = s.resolve(node.items[0].value, locals_).name == "defmacro"
    s.walk_fn_tail(args[1:], locals_, "macro-time" if is_macro else ctx)


def handle_def(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(def name doc? init?)`."""
    s.walk_all(args[1:], locals_, ctx)


def handle_for(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`for`/`doseq` bindings with `:let`, `:when` and `:while` modifiers."""
    if not args or args[0].kind != "vector":
        s.walk_all(args, locals_, ctx)
        return
    items = args[0].items
    scope = locals_
    for i in range(0, len(items) - 1, 2):
        key, value = items[i], items[i + 1]
        if key.kind == "keyword" and key.value == ":let":
            scope = handle_let_vector(s, value, scope, ctx)
        else:
            s.walk(value, scope, ctx)
            if key.kind != "keyword":
                scope = scope | pattern_symbols(key)
    s.walk_all(args[1:], scope, ctx)


def handle_let_vector(s: Scanner, vector: Node, scope: frozenset[str], ctx: str) -> frozenset[str]:
    """Walk a binding vector sequentially; return the scope after its last binding."""
    items = vector.items if vector.kind == "vector" else []
    for i in range(0, len(items) - 1, 2):
        s.walk(items[i + 1], scope, ctx)
        scope = scope | pattern_symbols(items[i])
    return scope


def handle_letfn(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(letfn [(f [x] ...) ...] body)`."""
    if not args or args[0].kind != "vector":
        return
    fns = [f for f in args[0].items if f.kind == "list" and f.items]
    scope = locals_ | {f.items[0].value for f in fns if f.items[0].kind == "symbol"}
    for f in fns:
        s.walk_fn_tail(f.items[1:], scope, ctx)
    s.walk_all(args[1:], scope, ctx)


def handle_try(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`try` with `catch Class e` clauses and `finally`."""
    for arg in args:
        head = arg.head_name()
        if head == "catch" and len(arg.items) >= 3:
            cls = arg.items[1]
            res = s.resolve(cls.value, locals_) if cls.kind == "symbol" else Resolution("x", "")
            if res.category == "class":
                s.emit(cls, "catch-class", res.name, ctx)
            binding = {arg.items[2].value} if arg.items[2].kind == "symbol" else set()
            s.walk_all(arg.items[3:], locals_ | binding, ctx)
        elif head == "finally":
            s.walk_all(arg.items[1:], locals_, ctx)
        else:
            s.walk(arg, locals_, ctx)


def handle_case(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`case`: test constants are not evaluated."""
    if not args:
        return
    s.walk(args[0], locals_, ctx)
    clauses = args[1:]
    for i, clause in enumerate(clauses):
        if i % 2 == 1 or i == len(clauses) - 1:
            s.walk(clause, locals_, ctx)


def handle_type(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(deftype T [fields] Iface (m [this] ...))` and defrecord."""
    if len(args) < 2:
        return
    fields = pattern_symbols(args[1]) if args[1].kind == "vector" else frozenset()
    s.walk_impls(args[2:], locals_ | fields, ctx, "implements")


def handle_reify(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(reify Iface (m [this] ...))`."""
    s.walk_impls(args, locals_, ctx, "implements")


def handle_extend_protocol(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(extend-protocol P Class (m [x] ...) ...)`."""
    s.walk_impls(args[1:], locals_, ctx, "extend-class")


def handle_extend_type(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(extend-type Class P (m [x] ...))`."""
    if args:
        s.emit_type_target(args[0], locals_, ctx, "extend-class")
        s.walk_impls([a for a in args[1:] if a.kind == "list"], locals_, ctx, "implements")


def handle_extend(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(extend Class P {...})`."""
    if args and args[0].kind == "symbol":
        s.emit_type_target(args[0], locals_, ctx, "extend-class")
    s.walk_all(args[1:], locals_, ctx)


def handle_binding(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(binding [*v* init] body)`: each bound var is a capability."""
    if not args or args[0].kind != "vector":
        return
    items = args[0].items
    for i in range(0, len(items) - 1, 2):
        if items[i].kind == "symbol":
            res = s.resolve(items[i].value, locals_)
            s.emit(items[i], "binding", res.name, ctx, detail=res.category)
        s.walk(items[i + 1], locals_, ctx)
    s.walk_all(args[1:], locals_, ctx)


def handle_set(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(set! *v* value)`; `detail` says whether the form is top-level."""
    if args and args[0].kind == "symbol":
        res = s.resolve(args[0].value, locals_)
        if res.category != "local":
            top = "top-level" if s.owner.startswith("<set!@") else "nested"
            s.emit(args[0], "set!", res.name, ctx, detail=top)
    s.walk_all(args[1:] if args and args[0].kind == "symbol" else args, locals_, ctx)


def handle_as(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(as-> expr name & forms)`."""
    if len(args) >= 2 and args[1].kind == "symbol":
        s.walk(args[0], locals_, ctx)
        s.walk_all(args[2:], locals_ | {args[1].value}, ctx)


def handle_proxy(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(proxy [Class Ifaces] [ctor-args] (method [args] body)...)`; `this` is bound."""
    if len(args) < 2:
        return
    if args[0].kind == "vector":
        s.walk_impls(args[0].items, locals_, ctx, "implements")
    s.walk(args[1], locals_, ctx)
    s.walk_impls(args[2:], locals_ | {"this"}, ctx, "implements")


def handle_new(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(new Class args...)`."""
    if args and args[0].kind == "symbol":
        s.emit(args[0], "ctor", s.resolve_class(args[0].value) or args[0].value, ctx, len(args) - 1)
    s.walk_all(args[1:], locals_, ctx)


def handle_var(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(var x)` / `#'x`."""
    if args and args[0].kind == "symbol":
        res = s.resolve(args[0].value, locals_)
        s.emit(args[0], "var-quote", res.name, ctx, detail=res.category)


def handle_defmethod(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`(defmethod multi dispatch-value [args] body)`."""
    if len(args) >= 2:
        s.walk(args[0], locals_, ctx)
        s.walk(args[1], locals_, ctx)
        s.walk_fn_tail(args[2:], locals_, ctx)


def handle_cond_threading(s: Scanner, node: Node, args: list[Node], locals_: frozenset[str], ctx: str) -> None:
    """`cond->`/`cond->>`: tests are plain; each step receives one more argument."""
    if not args:
        return
    s.walk(args[0], locals_, ctx)
    for i, item in enumerate(args[1:]):
        if i % 2 == 1 and item.kind == "list":
            s.walk_list(item, locals_, ctx, extra=1)
        else:
            s.walk(item, locals_, ctx)


SPECIAL_HANDLERS = {
    "fn": handle_fn, "fn*": handle_fn,
    "defn": handle_defn, "defn-": handle_defn, "defmacro": handle_defn,
    "def": handle_def, "defonce": handle_def,
    "for": handle_for, "doseq": handle_for,
    "letfn": handle_letfn, "letfn*": handle_letfn,
    "try": handle_try, "case": handle_case,
    "deftype": handle_type, "defrecord": handle_type, "reify": handle_reify,
    "extend-protocol": handle_extend_protocol, "extend-type": handle_extend_type,
    "extend": handle_extend, "binding": handle_binding, "set!": handle_set,
    "as->": handle_as, "new": handle_new, "var": handle_var,
    "defmethod": handle_defmethod, "proxy": handle_proxy,
    "cond->": handle_cond_threading, "cond->>": handle_cond_threading,
}


def pattern_symbols(pattern: Node) -> frozenset[str]:
    """Symbols a destructuring pattern binds."""
    if pattern.kind == "symbol":
        return frozenset() if pattern.value == "&" else frozenset({pattern.value})
    if pattern.kind == "vector":
        return frozenset().union(*(pattern_symbols(p) for p in pattern.items)) if pattern.items else frozenset()
    if pattern.kind == "map":
        return map_pattern_symbols(pattern.items)
    return frozenset()


def map_pattern_symbols(items: list[Node]) -> frozenset[str]:
    """Symbols bound by a map destructuring pattern."""
    bound: set[str] = set()
    for i in range(0, len(items) - 1, 2):
        key, value = items[i], items[i + 1]
        if key.kind == "keyword" and key.value.lstrip(":").split("/")[-1] in ("keys", "syms", "strs"):
            bound.update(symbol_parts(v.value.lstrip(":"))[1] for v in value.items
                         if v.kind in ("symbol", "keyword"))
        elif key.kind == "keyword" and key.value == ":as" and value.kind == "symbol":
            bound.add(value.value)
        elif key.kind != "keyword":
            bound.update(pattern_symbols(key))
    return frozenset(bound)


def scan_namespace(project: Project, ns: Namespace, core: dict[str, tuple[str, bool]]) -> list[Ref]:
    """Every reference in one namespace."""
    scanner = Scanner(project, ns, core)
    for form in ns.forms:
        scanner.scan_top(form)
    return scanner.refs


def macro_time_closure(refs: list[Ref]) -> list[Ref]:
    """Add `macro-helper` copies of refs in functions that macros call at expansion.

    A function called from the macro-time code of a macro that is used
    somewhere (directly or through other project functions) runs in the
    build-time interpreter, so its runtime references are interpreter
    requirements too.
    """
    by_owner: dict[str, list[Ref]] = {}
    for ref in refs:
        by_owner.setdefault(ref.owner, []).append(ref)
    used = {r.name for r in refs if r.kind == "project-call"}
    pending = [r.name for r in refs if r.ctx == "macro-time" and r.owner in used
               and r.kind in ("project-call", "project-value")]
    reached: dict[str, str] = {}
    while pending:
        name = pending.pop()
        if name in reached:
            continue
        reached[name] = name
        pending.extend(r.name for r in by_owner.get(name, [])
                       if r.ctx == "runtime" and r.kind in ("project-call", "project-value"))
    extra = [replace(r, ctx="macro-helper", detail=f"via {r.owner}")
             for name in reached for r in by_owner.get(name, []) if r.ctx == "runtime"]
    return refs + extra
