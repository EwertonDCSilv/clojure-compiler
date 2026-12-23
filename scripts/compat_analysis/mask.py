"""Skip-and-continue builds: mask each failing top-level form and rebuild.

The compiler stops at the first failing stage, so one build shows only the
first layer of problems. `MaskSession` copies each file it changes into an
overlay root that shadows the original source roots, replaces the top-level
form that holds a diagnostic with a stub, and builds again, until the program
builds or nothing more can be masked. Every round's diagnostics are kept, so
the report shows all layers.

Masking levels for one form:

1. keep what the rest of the program needs: unwrap a top-level `do` or a
   `(do ~@body)` macro call into its body, or replace a definition with a stub
   of the same name (`(defn f [& _] (throw ...))`, `(def x nil)`...);
2. replace the form with `nil`.

Line numbers are preserved: a replacement is padded with the newlines of the
text it replaces.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
import re
import shutil
from typing import Optional

from native import BuildResult, Compiler, Diagnostic
from reader import Node, ReadError, read_all

STUB_MESSAGE = "cljcompat: masked"
MACRO_FAILURE_RE = re.compile(r"^erro ao expandir macro (\S+?):")


@dataclass
class MaskAction:
    """One masked form: where, how, and the diagnostics that caused it."""

    original: str
    line: int
    head: str
    name: str
    level: int
    replacement: str
    causes: list[str] = field(default_factory=list)


@dataclass
class Round:
    """Diagnostics of one build and the masks applied after it."""

    number: int
    ok: bool
    seconds: float
    diagnostics: list[Diagnostic]
    actions: list[MaskAction] = field(default_factory=list)
    stop_reason: str = ""


def pad(replacement: str, original: str) -> str:
    """`replacement` followed by the newlines of `original`, keeping line numbers."""
    return replacement + "\n" * original.count("\n")


def stub_for(form: Node, level: int, unwrap_heads: set[str]) -> Optional[str]:
    """Replacement text for a masked form at `level`, or None for `nil`."""
    if level >= 2:
        return None
    head = (form.head_name() or "").rsplit("/", 1)[-1]
    name = form.items[1].value if len(form.items) > 1 and form.items[1].kind == "symbol" else None
    if form.head_name() == "do" or form.head_name() in unwrap_heads:
        return "UNWRAP"
    if name is None:
        return None
    return definition_stub(form, head, name)


def definition_stub(form: Node, head: str, name: str) -> Optional[str]:
    """A definition with the same name and no failing body."""
    if head in ("defrecord", "deftype"):
        fields = form.items[2] if len(form.items) > 2 and form.items[2].kind == "vector" else None
        names = " ".join(n.value for n in fields.items if n.kind == "symbol") if fields else ""
        return f"({head} {name} [{names}])"
    if head == "defprotocol":
        sigs = [f"({m.items[0].value} [x])" for m in form.items[2:]
                if m.kind == "list" and m.items and m.items[0].kind == "symbol"]
        return f"(defprotocol {name} {' '.join(sigs)})"
    if head in STUB_TABLE:
        template = STUB_TABLE[head]
        return template.format(name=name) if template else None
    if head in ("defn", "defn-") or (head.startswith("def") and len(head) > 3):
        private = "defn-" if head == "defn-" else "defn"
        return f'({private} {name} [& _] (throw (ex-info "{STUB_MESSAGE}" {{}})))'
    return None


STUB_TABLE = {
    "def": "(def {name} nil)",
    "defonce": "(def {name} nil)",
    "defmacro": "(defmacro {name} [& _] nil)",
    "defmulti": "(defmulti {name} (fn [& _] nil))",
    "deftest": None,
    "defspec": None,
    "defmethod": None,
}


def unwrap_text(text: str, form: Node) -> str:
    """Body forms of a `do` or wrapper-macro call, as source text."""
    body = form.items[1:]
    if not body:
        return "nil"
    return text[body[0].start:body[-1].end]


class MaskSession:
    """Iterative build-and-mask over an overlay of the source roots."""

    def __init__(self, compiler: Compiler, entry: Path, roots: list[Path], work: Path,
                 unwrap_heads: Optional[set[str]] = None, features: frozenset[str] = frozenset({"clj"}),
                 macro_sites: Optional[dict[str, list[tuple[str, int]]]] = None):
        self.compiler = compiler
        self.macro_sites = macro_sites or {}
        self.entry = entry
        self.roots = [Path(r).resolve() for r in roots]
        self.work = work
        self.overlay = work / "overlay"
        self.unwrap_heads = unwrap_heads or set()
        self.features = features
        self.levels: dict[tuple[str, int, int], int] = {}
        self.masked_tests: list[str] = []
        if self.overlay.exists():
            shutil.rmtree(self.overlay)
        self.overlay.mkdir(parents=True)
        located = self.original_of(str(entry))
        if located is not None:
            # A program entry under a source root is masked like any other file.
            self.entry = self.overlay_file(*located)

    def source_paths(self) -> list[Path]:
        """Overlay first, then the original roots."""
        return [self.overlay, *self.roots]

    def original_of(self, path: str) -> Optional[tuple[Path, Path]]:
        """`(original file, relative path)` for an overlay or original path."""
        p = Path(path).resolve()
        if p.is_relative_to(self.overlay.resolve()):
            rel = p.relative_to(self.overlay.resolve())
            for root in self.roots:
                if (root / rel).is_file():
                    return root / rel, rel
            return None
        for root in self.roots:
            if p.is_relative_to(root):
                return p, p.relative_to(root)
        return None

    def overlay_file(self, original: Path, rel: Path) -> Path:
        """The overlay copy of a file, created on first use."""
        target = self.overlay / rel
        if not target.exists():
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(original, target)
        return target

    def run(self, max_rounds: int = 60) -> list[Round]:
        """Build, mask, and repeat; return every round."""
        rounds: list[Round] = []
        for number in range(1, max_rounds + 1):
            result = self.compiler.build(self.entry, self.source_paths(), self.work / "app")
            current = Round(number, result.ok, result.seconds, result.diagnostics)
            rounds.append(current)
            if result.ok:
                break
            current.actions, current.stop_reason = self.plan_and_apply(result)
            if not current.actions:
                current.stop_reason = current.stop_reason or "nenhuma form mascarável"
                (self.work / f"round-{number}.log").write_text(result.log)
                break
        return rounds

    def plan_and_apply(self, result: BuildResult) -> tuple[list[MaskAction], str]:
        """Group diagnostics by top-level form and mask each form once."""
        planned: dict[tuple[str, int], tuple[Path, Node, list[str]]] = {}
        removed: list[MaskAction] = []
        stop = ""
        for diag in result.diagnostics:
            if diag.level != "error":
                continue
            if diag.code == "NS-NOT-FOUND":
                dropped = self.drop_require(diag)
                if isinstance(dropped, MaskAction):
                    removed.append(dropped)
                else:
                    stop = dropped or stop
                continue
            located = self.locate(diag)
            sites = ([located] if located else []) + self.sibling_sites(diag)
            if not sites:
                stop = stop or f"diagnóstico não mascarável: {diag.code} {diag.message}"
                continue
            for target, form in sites:
                entry = planned.setdefault((str(target), form.start), (target, form, []))
                entry[2].append(f"{diag.code}: {diag.message}")
        # Descending offsets per file keep the spans of earlier forms valid.
        ordered = sorted(planned.values(), key=lambda item: (str(item[0]), -item[1].start))
        actions = [self.mask(target, form, causes) for target, form, causes in ordered]
        actions = removed + [a for a in actions if a is not None]
        return actions, ("" if actions else stop)

    def sibling_sites(self, diag: Diagnostic) -> list[tuple[Path, Node]]:
        """Other call sites of a project macro whose expansion failed.

        Expansion stops at the first failing macro call, so one diagnostic per
        build would cost one round per call site. Every call of the same macro
        fails the same way, so all of them are masked in one round.
        """
        match = MACRO_FAILURE_RE.match(diag.message)
        if not match:
            return []
        sites = []
        for file, line in self.macro_sites.get(match.group(1), []):
            located = self.locate(Diagnostic("error", diag.code, diag.message, file, line, 1))
            if located is not None:
                sites.append(located)
        return sites

    def locate(self, diag: Diagnostic) -> Optional[tuple[Path, Node]]:
        """Overlay file and top-level form that contain a located diagnostic."""
        if diag.file is None or diag.line is None:
            return None
        found = self.original_of(diag.file)
        if found is None:
            return None
        target = self.overlay_file(*found)
        try:
            forms = read_all(target.read_text(), self.features)
        except ReadError:
            return None
        for form in forms:
            first_line, last_line = form.line, form.line + target.read_text()[form.start:form.end].count("\n")
            if first_line <= diag.line <= last_line and form.head_name() != "ns":
                return target, form
        return None

    def mask(self, target: Path, form: Node, causes: list[str]) -> Optional[MaskAction]:
        """Replace one form in its overlay file; None when already at the last level."""
        key = (str(target), form.line, form.col)
        level = self.levels.get(key, 0) + 1
        if level > 2:
            return None
        self.levels[key] = level
        text = target.read_text()
        original = text[form.start:form.end]
        stub = stub_for(form, level, self.unwrap_heads)
        replacement = unwrap_text(text, form) if stub == "UNWRAP" else (stub or "nil")
        if stub == "UNWRAP":
            replacement = replacement + "\n" * (original.count("\n") - replacement.count("\n"))
        else:
            replacement = pad(replacement, original)
        target.write_text(text[:form.start] + replacement + text[form.end:])
        head = form.head_name() or form.kind
        name = form.items[1].value if len(form.items) > 1 and form.items[1].kind == "symbol" else ""
        if head.rsplit("/", 1)[-1] in ("deftest", "defspec") and stub is None:
            self.masked_tests.append(name)
        rel = self.original_of(str(target))
        return MaskAction(str(rel[0]) if rel else str(target), form.line, head, name, level,
                          "unwrap" if stub == "UNWRAP" else ("stub" if stub else "nil"), causes)

    def drop_require(self, diag: Diagnostic) -> "MaskAction | str":
        """Remove requires of a missing namespace from overlay ns forms.

        Returns the action, or the stop reason when no require names it.
        """
        missing = diag.message.rsplit(" ", 1)[-1]
        changed: list[str] = []
        for root in self.roots:
            for path in list(root.rglob("*.clj")) + list(root.rglob("*.cljc")):
                if self.drop_require_in(path, root, missing):
                    changed.append(str(path))
        if not changed:
            return f"namespace ausente sem require removível: {missing}"
        return MaskAction(changed[0], 1, "require", missing, 1, "require removido",
                          [f"{diag.code}: {diag.message}"] + [f"também em {c}" for c in changed[1:]])

    def drop_require_in(self, path: Path, root: Path, missing: str) -> bool:
        """Blank the libspec of `missing` in one file's ns form."""
        text = path.read_text(errors="replace")
        if missing not in text:
            return False
        target = self.overlay_file(path, path.relative_to(root))
        text = target.read_text()
        try:
            forms = read_all(text, self.features)
        except ReadError:
            return False
        ns_form = next((f for f in forms if f.head_name() == "ns"), None)
        spec = find_libspec(ns_form, missing) if ns_form else None
        if spec is None:
            return False
        target.write_text(text[:spec.start] + " " * (spec.end - spec.start) + text[spec.end:])
        return True


def find_libspec(ns_form: Node, missing: str) -> Optional[Node]:
    """The `[missing ...]` or `missing` libspec inside a `(:require ...)` clause."""
    for clause in ns_form.items[2:]:
        if clause.kind != "list" or not clause.items or clause.items[0].value not in (":require", ":use"):
            continue
        for spec in clause.items[1:]:
            name = spec.value if spec.kind == "symbol" else (
                spec.items[0].value if spec.kind == "vector" and spec.items else "")
            if name == missing:
                return spec
    return None
