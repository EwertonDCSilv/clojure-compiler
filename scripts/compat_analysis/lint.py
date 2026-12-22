"""Structural rules: source patterns the native compiler handles differently.

Probes test one capability in isolation. These rules look at how capabilities
combine in the analysed source, which a probe cannot see:

- `macro-cross-ns-call`: a used macro calls, during expansion, a function of
  another namespace;
- `protocol-subclass-dispatch`: a protocol is extended to a JDK class while
  the code constructs a subclass of it, so dispatch relies on the class
  hierarchy;
- `macro-time-callable-literal`: a set, map, keyword or vector literal called
  as a function in macro-time code.

Each finding names the rule, the position and, when known, the tracking issue
(`KNOWN_ISSUES`). Rules report candidates; the masking pass confirms them.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Iterable

from project import Namespace, Project
from reader import Node, walk
from scan import Ref

# Rule -> tracking issue in EwertonDCSilv/clojure-compiler, when one exists.
KNOWN_ISSUES = {
    "macro-cross-ns-call": "#923",
    "protocol-subclass-dispatch": "#1056",
    "macro-time-callable-literal": "#1055",
}
# Direct superclasses of JDK classes that programs commonly construct.
JDK_SUPERCLASS = {
    "clojure.lang.LineNumberingPushbackReader": "java.io.PushbackReader",
    "java.io.PushbackReader": "java.io.FilterReader",
    "java.io.FilterReader": "java.io.Reader",
    "java.io.StringReader": "java.io.Reader",
    "java.io.BufferedReader": "java.io.Reader",
    "java.io.InputStreamReader": "java.io.Reader",
    "java.io.FileReader": "java.io.InputStreamReader",
    "java.io.StringWriter": "java.io.Writer",
    "java.io.BufferedWriter": "java.io.Writer",
    "java.io.PrintWriter": "java.io.Writer",
    "java.io.FileInputStream": "java.io.InputStream",
    "java.io.ByteArrayInputStream": "java.io.InputStream",
    "java.io.PushbackInputStream": "java.io.FilterInputStream",
    "java.io.FilterInputStream": "java.io.InputStream",
    "java.lang.StringBuilder": "java.lang.AbstractStringBuilder",
    "java.util.ArrayList": "java.util.AbstractList",
    "java.util.HashMap": "java.util.AbstractMap",
}


@dataclass(frozen=True)
class Finding:
    """One rule match."""

    rule: str
    file: str
    line: int
    col: int
    message: str
    issue: str = ""


def finding(rule: str, ns: Namespace, node: Node, message: str) -> Finding:
    """A finding at `node` with the rule's known issue."""
    return Finding(rule, str(ns.path), node.line, node.col, message, KNOWN_ISSUES.get(rule, ""))


def do_wrapping_macros(namespaces: Iterable[Namespace]) -> set[str]:
    """Qualified names of macros whose syntax-quote template is a `do` form."""
    found: set[str] = set()
    for ns in namespaces:
        for form in ns.forms:
            for node in walk(form):
                if node.head_name() == "defmacro" and len(node.items) > 1 and template_is_do(node):
                    found.add(f"{ns.name}/{node.items[1].value}")
    return found


def template_is_do(macro: Node) -> bool:
    """True when the macro body syntax-quotes `(do ~@param)` for one of its parameters.

    Only then is a call `(m a b)` equivalent to its arguments at top level,
    which makes unwrapping it a faithful workaround.
    """
    params = {sym for vector in walk(macro) if vector.kind == "vector"
              for sym in (n.value for n in vector.items if n.kind == "symbol")}
    for node in walk(macro):
        if node.head_name() != "syntax-quote" or len(node.items) < 2:
            continue
        inner = node.items[1]
        if inner.head_name() not in ("do", "clojure.core/do") or len(inner.items) != 2:
            continue
        splice = inner.items[1]
        if splice.head_name() == "unquote-splicing" and len(splice.items) == 2 \
                and splice.items[1].kind == "symbol" and splice.items[1].value in params:
            return True
    return False


def rule_macro_cross_ns(refs: list[Ref]) -> list[Finding]:
    """Macro-time calls to functions of another namespace from macros that are used."""
    used = {r.name for r in refs if r.kind == "project-call"}
    findings: list[Finding] = []
    for ref in refs:
        if ref.ctx not in ("macro-time", "macro-helper") or ref.kind != "project-call":
            continue
        target_ns = ref.name.rsplit("/", 1)[0]
        macro = ref.owner if ref.ctx == "macro-time" else ref.detail
        if target_ns != ref.ns and (ref.ctx == "macro-helper" or ref.owner in used):
            findings.append(Finding("macro-cross-ns-call", ref.file, ref.line, ref.col,
                                    f"{macro} chama {ref.name} durante a expansão",
                                    KNOWN_ISSUES["macro-cross-ns-call"]))
    return findings


def superclasses(cls: str) -> list[str]:
    """Known JDK superclass chain of `cls`, nearest first."""
    chain = []
    while cls in JDK_SUPERCLASS:
        cls = JDK_SUPERCLASS[cls]
        chain.append(cls)
    return chain


def rule_protocol_subclass_dispatch(refs: list[Ref]) -> list[Finding]:
    """Protocols extended to a JDK superclass of a class the code constructs."""
    extended = {}
    for ref in refs:
        if ref.kind == "extend-class":
            extended.setdefault(ref.name, ref)
    findings: list[Finding] = []
    seen: set[tuple[str, str]] = set()
    for ref in refs:
        if ref.kind != "ctor":
            continue
        for parent in superclasses(ref.name):
            if parent in extended and (ref.name, parent) not in seen:
                seen.add((ref.name, parent))
                ext = extended[parent]
                findings.append(Finding(
                    "protocol-subclass-dispatch", ref.file, ref.line, ref.col,
                    f"{ref.name} é construída, mas o protocolo é estendido a {parent} "
                    f"({ext.file.rsplit('/', 1)[-1]}:{ext.line}); o despacho depende da hierarquia",
                    KNOWN_ISSUES["protocol-subclass-dispatch"]))
                break
    return findings


def rule_callable_literal(refs: list[Ref]) -> list[Finding]:
    """Collection or keyword literals called as functions in macro-time code."""
    return [Finding("macro-time-callable-literal", r.file, r.line, r.col,
                    f"literal {r.name} chamado como função em tempo de macro",
                    KNOWN_ISSUES["macro-time-callable-literal"])
            for r in refs if r.kind == "callable-literal"]


def run_rules(project: Project, namespaces: list[Namespace], refs: list[Ref]) -> list[Finding]:
    """Every rule over the analysed namespaces, sorted by position."""
    findings = (rule_macro_cross_ns(refs) + rule_protocol_subclass_dispatch(refs)
                + rule_callable_literal(refs))
    return sorted(set(findings), key=lambda f: (f.file, f.line, f.col, f.rule))
