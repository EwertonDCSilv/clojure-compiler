"""Probe the native compiler for each distinct capability a project uses.

Every distinct `Ref.key()` becomes a minimal probe: one line of Clojure that
uses only that capability (a core call with the same arity, a static member,
a protocol extension to a host class, an interpreter call inside a macro...).
All probes go into one program. After each build, the probes on the lines of
reported errors are recorded as unsupported and removed, until the program
builds. Results are cached per compiler fingerprint.

A probe answers "does the compiler accept this use in isolation?". It does not
prove run-time equivalence with the JVM; see `differential.py` for that.
"""

from __future__ import annotations

from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import re
from typing import Iterable, Optional

from native import Compiler, Diagnostic
from scan import Ref

# Top-level-only or definition macros: the masking pass measures them in context.
UNPROBED_MACROS = {
    "ns", "comment", "defmacro", "defn", "defn-", "def", "defonce", "defmulti",
    "defmethod", "defprotocol", "defrecord", "deftype", "definterface", "defstruct",
    "extend-protocol", "extend-type", "import", "require", "use", "refer",
    "refer-clojure", "in-ns", "declare", "gen-class", "gen-interface", "proxy",
    "reify", "deftest", "load", "letfn", "fn", "binding", "case", "for", "doseq",
    "let", "loop", "try", "set!", "with-open", "cond->", "cond->>",
}
UNRESOLVED_RE = re.compile(r"não resolvid|não suportad|desconhecid|não encontrad|não implementad")
# Macros whose first argument is a binding vector.
BINDING_MACROS = {
    "if-let", "when-let", "if-some", "when-some", "when-first", "with-local-vars",
    "with-open", "dotimes", "with-redefs",
}
# Calls whose first argument must name a protocol at compile time.
PROTOCOL_ARG_CALLS = {"satisfies?", "extends?", "extend"}
PROBED_KINDS = {
    "core-call", "core-macro", "core-value", "lib-call", "lib-value", "static-call",
    "static-field", "ctor", "imethod", "class", "catch-class", "extend-class",
    "binding", "set!", "var-quote", "callable-literal",
}
# Instance members resolve against the receiver's inferred or hinted type, which
# an isolated probe cannot reproduce: a failure is only a lead.
LOW_CONFIDENCE_KINDS = {"imethod"}


@dataclass
class Probe:
    """One probe line and the capability key it tests."""

    key: tuple[str, str, int, str]
    text: str
    requires: tuple[str, ...] = ()
    shape_sensitive: bool = False
    low_confidence: bool = False


def key_text(key: tuple[str, str, int, str]) -> str:
    """Stable string form of a capability key, for caches and reports."""
    return "|".join(str(part) for part in key)


def arg_list(argc: int, prefix: str = "a") -> str:
    """`a0 a1 ...` for `argc` parameters (none for a negative count)."""
    return " ".join(f"{prefix}{i}" for i in range(max(argc, 0)))


def lib_namespace(name: str) -> str:
    """Namespace part of a qualified library var."""
    return name.rsplit("/", 1)[0]


def runtime_probe(key: tuple[str, str, int, str], i: int, program_prefix: str) -> Optional[Probe]:
    """Probe text for a run-time capability, or None when it is not probed."""
    kind, name, argc, _ = key
    args = arg_list(argc)
    p = f"p{i}"
    if kind in ("core-call", "core-macro"):
        if kind == "core-macro" and name in UNPROBED_MACROS:
            return None
        if name in PROTOCOL_ARG_CALLS:
            return protocol_arg_probe(key, p)
        call_args = args
        if name == "as->":
            return Probe(key, f"(defn {p} [a0] (clojure.core/as-> a0 x x))", shape_sensitive=True)
        if name in BINDING_MACROS and argc >= 1:
            call_args = " ".join(["[b0 a0]"] + [f"a{i}" for i in range(1, argc)])
        return Probe(key, f"(defn {p} [{args}] (clojure.core/{name} {call_args}))",
                     shape_sensitive=kind == "core-macro")
    if kind == "core-value":
        return Probe(key, f"(def {p} clojure.core/{name})")
    if kind in ("lib-call", "lib-value"):
        body = f"({name} {args})" if kind == "lib-call" else name
        return Probe(key, f"(defn {p} [{args}] {body})", requires=(lib_namespace(name),))
    return host_probe(key, p, args, program_prefix)


def protocol_arg_probe(key: tuple[str, str, int, str], p: str) -> Probe:
    """`satisfies?`/`extends?`/`extend` with a real protocol in first position."""
    name = key[1]
    proto = f"(defprotocol P{p} (m{p} [x]))"
    use = {
        "satisfies?": f"(defn {p} [x] (satisfies? P{p} x))",
        "extends?": f"(defn {p} [] (extends? P{p} String))",
        "extend": f"(extend String P{p} {{:m{p} (fn [x] 1)}})",
    }[name]
    return Probe(key, f"{proto} {use}")


def host_probe(key: tuple[str, str, int, str], p: str, args: str, program_prefix: str) -> Optional[Probe]:
    """Probe text for host interop, protocol extension and var capabilities."""
    kind, name, argc, _ = key
    if name.startswith(program_prefix) and kind in ("ctor", "class", "implements", "extend-class"):
        return None
    templates = {
        "static-call": f"(defn {p} [{args}] ({name} {args}))",
        "static-field": f"(defn {p} [] {name})",
        "ctor": f"(defn {p} [{args}] (new {name} {args}))",
        "imethod": f"(defn {p} [o {arg_list(argc - 1)}] (.{name} o {arg_list(argc - 1)}))",
        "class": f"(def {p} {name})",
        "catch-class": f"(defn {p} [] (try nil (catch {name} e nil)))",
        "extend-class": f"(defprotocol P{p} (m{p} [x])) (extend-type {name} P{p} (m{p} [x] 1))",
        "implements": f"(deftype T{p} [] {name})",
        "binding": f"(defn {p} [] (binding [{qualify(name)} nil] nil))",
        "set!": f"(set! {qualify(name)} false)",
        "var-quote": f"(def {p} (var {qualify(name)}))",
    }
    if kind not in templates or (kind == "implements" and name in ("java.lang.Object", "Object")):
        return None
    requires = (lib_namespace(name),) if kind in ("binding", "var-quote") and "/" in name else ()
    return Probe(key, templates[kind], requires=requires, low_confidence=kind in LOW_CONFIDENCE_KINDS)


def qualify(name: str) -> str:
    """Fully qualified var symbol: core names gain `clojure.core/`."""
    return name if "/" in name else f"clojure.core/{name}"


def macro_time_probe(key: tuple[str, str, int, str], i: int) -> Optional[Probe]:
    """Probe for a capability evaluated by the build-time interpreter."""
    kind, name, argc, _ = key
    args = " ".join(["1"] * max(argc, 0))
    m = f"m{i}"
    if kind in ("core-call", "core-macro"):
        if name in UNPROBED_MACROS:
            return None
        expr = f"(clojure.core/{name} {args})"
    elif kind == "core-value":
        expr = f"clojure.core/{name}"
    elif kind == "static-call":
        expr = f"({name} {args})"
    elif kind == "static-field":
        expr = name
    elif kind == "lib-call":
        expr = f"({name} {args})"
    elif kind == "callable-literal":
        literal = {"set": "#{1}", "map": "{1 1}", "keyword": ":k", "vector": "[1]"}[name]
        expr = f"({literal} 1)"
    else:
        return None
    requires = (lib_namespace(name),) if kind == "lib-call" else ()
    text = f"(defmacro {m} [] (let [v# {expr}] nil)) ({m})"
    return Probe(key, text.replace("v#", "v"), requires=requires, shape_sensitive=True)


def is_project_var(name: str, project_namespaces: frozenset[str]) -> bool:
    """True for `ns/var` when `ns` is one of the analysed namespaces."""
    return "/" in name and name.rsplit("/", 1)[0] in project_namespaces


def make_probes(keys: Iterable[tuple[str, str, int, str]], project_namespaces: frozenset[str]) -> list[Probe]:
    """Probes for every probed key, deterministic in key order.

    Project vars are not probed: the masking pass compiles them in context.
    """
    program_prefixes = tuple(ns.replace("-", "_") + "." for ns in project_namespaces)
    probes: list[Probe] = []
    for i, key in enumerate(sorted(set(keys))):
        if key[0] not in PROBED_KINDS or is_project_var(key[1], project_namespaces):
            continue
        if key[3] == "macro-time":
            probe = macro_time_probe(key, i)
        else:
            probe = runtime_probe(key, i, program_prefixes)
        if probe is not None:
            probes.append(probe)
    return probes


def classify(probe: Probe, diagnostics: list[Diagnostic]) -> dict:
    """Catalog entry for a probe that drew diagnostics."""
    first = diagnostics[0]
    messages = [f"{d.code}: {d.message}" for d in diagnostics]
    unresolved = any(UNRESOLVED_RE.search(d.message) for d in diagnostics)
    if probe.key[0] == "callable-literal":
        unresolved = unresolved or any("não é chamável" in d.message for d in diagnostics)
    if probe.shape_sensitive and not unresolved:
        return {"status": "supported", "note": "probe shape rejected: " + messages[0]}
    status = "lead" if probe.low_confidence else "unsupported"
    return {"status": status, "code": first.code, "message": first.message, "all": messages}


# Capabilities whose answer depends on the source roots (library namespaces).
ROOT_DEPENDENT_KINDS = {"lib-call", "lib-value", "binding", "var-quote"}


class Catalog:
    """Probe results keyed by `key_text`, cached on disk per compiler.

    Core and host capabilities share one cache per compiler fingerprint;
    library capabilities are cached per set of source roots.
    """

    def __init__(self, compiler: Compiler, work: Path, cache_dir: Path, source_paths: Iterable[Path] = ()):
        self.compiler = compiler
        self.source_paths = list(source_paths)
        self.work = work
        roots = hashlib.sha256("\n".join(str(p) for p in self.source_paths).encode()).hexdigest()[:8]
        self.shared_path = cache_dir / f"catalog-{compiler.fingerprint}.json"
        self.roots_path = cache_dir / f"catalog-{compiler.fingerprint}-{roots}.json"
        self.entries: dict[str, dict] = {}
        for path in (self.shared_path, self.roots_path):
            if path.is_file():
                self.entries.update(json.loads(path.read_text()))

    def save(self) -> None:
        """Persist both caches."""
        self.shared_path.parent.mkdir(parents=True, exist_ok=True)
        shared = {k: v for k, v in self.entries.items() if k.split("|", 1)[0] not in ROOT_DEPENDENT_KINDS}
        rooted = {k: v for k, v in self.entries.items() if k not in shared}
        for path, data in ((self.shared_path, shared), (self.roots_path, rooted)):
            path.write_text(json.dumps(data, indent=1, sort_keys=True, ensure_ascii=False))

    def lookup(self, ref: Ref) -> dict:
        """Entry for a reference's capability, or `{"status": "unprobed"}`."""
        return self.entries.get(key_text(ref.key()), {"status": "unprobed"})

    def probe(self, refs: list[Ref], project_namespaces: frozenset[str], max_rounds: int = 40) -> None:
        """Probe every capability of `refs` that the cache does not know."""
        probes = [p for p in make_probes((r.key() for r in refs), project_namespaces)
                  if key_text(p.key) not in self.entries]
        missing_ns: set[str] = set()
        for _ in range(max_rounds):
            probes = [p for p in probes if not set(p.requires) & missing_ns]
            if not probes:
                break
            progressed = self.probe_round(probes, missing_ns)
            probes = [p for p in probes if key_text(p.key) not in self.entries]
            if not progressed:
                break
        for probe in probes:
            self.entries[key_text(probe.key)] = {
                "status": "inconclusive",
                "message": "the probe program failed without a diagnostic on this probe",
            }
        self.save()

    def probe_round(self, probes: list[Probe], missing_ns: set[str]) -> bool:
        """Build all probes once; record failures. True when something was learned."""
        entry, line_of = self.write_program(probes)
        result = self.compiler.build(entry, self.source_paths, self.work / "probe-bin", timeout=600)
        if result.ok:
            for probe in probes:
                self.entries[key_text(probe.key)] = {"status": "supported"}
            return True
        return self.record_failures(probes, line_of, result.diagnostics, missing_ns)

    def write_program(self, probes: list[Probe]) -> tuple[Path, dict[int, Probe]]:
        """Write the probe program; map each probe's line number to it."""
        requires = sorted({ns for p in probes for ns in p.requires})
        header = "(ns cljcompat.probe" + (f" (:require {' '.join(requires)})" if requires else "") + ")"
        lines = [header]
        line_of: dict[int, Probe] = {}
        for probe in probes:
            lines.append(probe.text)
            line_of[len(lines)] = probe
        self.work.mkdir(parents=True, exist_ok=True)
        entry = self.work / "probe.clj"
        entry.write_text("\n".join(lines) + "\n")
        return entry, line_of

    def record_failures(self, probes: list[Probe], line_of: dict[int, Probe],
                        diagnostics: list[Diagnostic], missing_ns: set[str]) -> bool:
        """Attribute diagnostics to probe lines or missing namespaces."""
        by_probe: dict[str, list[Diagnostic]] = {}
        learned = False
        for diag in diagnostics:
            if diag.code == "NS-NOT-FOUND":
                missing = diag.message.rsplit(" ", 1)[-1]
                learned |= missing not in missing_ns
                missing_ns.add(missing)
                self.mark_missing_namespace(probes, missing)
            elif diag.line in line_of and diag.file and diag.file.endswith("probe.clj"):
                by_probe.setdefault(key_text(line_of[diag.line].key), []).append(diag)
        for probe in probes:
            diags = by_probe.get(key_text(probe.key))
            if diags:
                self.entries[key_text(probe.key)] = classify(probe, diags)
                learned = True
        return learned

    def mark_missing_namespace(self, probes: list[Probe], ns: str) -> None:
        """Every probe that needs `ns` is unsupported: the namespace is absent."""
        for probe in probes:
            if ns in probe.requires:
                self.entries[key_text(probe.key)] = {
                    "status": "unsupported", "code": "NS-NOT-FOUND",
                    "message": f"namespace não encontrado no source-path: {ns}",
                }
