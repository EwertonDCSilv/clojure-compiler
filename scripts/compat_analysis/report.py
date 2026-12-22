"""Markdown and JSON reports of a compatibility analysis.

`Analysis` collects the results of every stage; `render_markdown` writes the
Portuguese report a maintainer reads, and `to_json` the same data for tools.
Capabilities and diagnostics are matched to tracking issues through
`data/known-issues.json`.
"""

from __future__ import annotations

from collections import Counter, defaultdict
from dataclasses import asdict, dataclass, field
import json
from pathlib import Path
import re
from typing import Optional

from catalog import key_text
from differential import Divergence
from lint import Finding
from mask import STUB_MESSAGE, Round
from runner import Comparison, ProgramRun, SuiteRun, suite_totals
from scan import Ref

DATA = Path(__file__).resolve().parent / "data"
DIVERGENCE_ORDER = ["wrong-value", "native-abort", "native-throws", "native-rejects",
                    "jvm-throws", "print-order"]
DIVERGENCE_TEXT = {
    "wrong-value": "valor diferente da JVM",
    "native-abort": "o processo nativo aborta (a JVM lança exceção capturável ou devolve valor)",
    "native-throws": "o nativo lança exceção onde a JVM devolve valor",
    "native-rejects": "o compilador rejeita uma chamada que a JVM avalia",
    "jvm-throws": "a JVM lança exceção onde o nativo devolve valor",
    "print-order": "mesma coleção não ordenada, impressa em outra ordem",
}

RefId = tuple[str, int, int, str, str, str]
MASKED_MARK = STUB_MESSAGE


def ref_id(ref: Ref) -> RefId:
    """Identity of a reference occurrence across targets that share a file."""
    return (ref.file, ref.line, ref.col, ref.kind, ref.name, ref.ctx)


@dataclass
class Suite:
    """Masked build and run of one target: test namespaces or a program."""

    name: str
    kind: str = "tests"
    rounds: list[Round] = field(default_factory=list)
    masked_tests: list[str] = field(default_factory=list)
    native_run: Optional[SuiteRun] = None
    jvm_run: Optional[SuiteRun] = None
    comparison: Optional[Comparison] = None
    program: Optional[ProgramRun] = None

    def status(self) -> str:
        """Short outcome of the target.

        A program that fails to load on both sides from the same overlay is
        blocked by its masked forms rather than by a new native gap.
        """
        if not self.rounds or not self.rounds[-1].ok:
            return "não compila"
        if self.kind == "program":
            return self.program_status()
        if self.native_run is None or self.native_run.load_failure:
            if self.jvm_run is not None and self.jvm_run.load_failure:
                return "carga bloqueada pelas máscaras"
            return "não carrega"
        if self.comparison is None:
            return "sem JVM"
        return "igual" if not self.comparison.divergent else "diverge"

    def program_status(self) -> str:
        """Outcome of a program target."""
        run = self.program
        if run is None:
            return "não executado"
        if run.jvm_code is not None and run.jvm_code != 0:
            if run.native_code != 0 and MASKED_MARK in run.native_err and MASKED_MARK in run.jvm_err:
                return "bloqueado pelas máscaras"
            if "ClassNotFoundException" in run.jvm_err:
                return "JVM sem dependências" + (" (nativo falha)" if run.native_code else "")
            return "JVM falha" if run.native_code == 0 else "falha nos dois lados"
        if run.native_code != 0:
            return f"nativo sai com {run.native_code}"
        if run.jvm_code is None:
            return "sem JVM"
        return "igual" if run.first_difference() is None else "diverge"

    def masked(self) -> int:
        """Forms masked over all rounds."""
        return sum(len(r.actions) for r in self.rounds)


@dataclass
class Analysis:
    """All results of one run of the pipeline; stages that did not run stay empty."""

    name: str
    compiler: str
    namespaces: list[str] = field(default_factory=list)
    refs: list[Ref] = field(default_factory=list)
    ref_targets: dict[RefId, set[str]] = field(default_factory=dict)
    status: dict[RefId, dict] = field(default_factory=dict)
    probed: bool = False
    findings: list[Finding] = field(default_factory=list)
    suites: list[Suite] = field(default_factory=list)
    divergences: list[Divergence] = field(default_factory=list)
    diff_stats: dict = field(default_factory=dict)


class IssueIndex:
    """Regex patterns from `known-issues.json` mapped to issue references."""

    def __init__(self, path: Path = DATA / "known-issues.json"):
        entries = json.loads(path.read_text())["entries"] if path.is_file() else []
        self.patterns = [(re.compile(e["pattern"]), e["issue"]) for e in entries]

    def lookup(self, *texts: str) -> str:
        """First issue whose pattern matches any text, or ''."""
        for pattern, issue in self.patterns:
            if any(pattern.search(text) for text in texts if text):
                return issue
        return ""


def short(path: str) -> str:
    """Last two path components, enough to identify a source file."""
    return "/".join(Path(path).parts[-2:])


def md_table(header: list[str], rows: list[list]) -> list[str]:
    """Markdown table lines; `|` inside cells is escaped."""
    clean = [[str(c).replace("|", "\\|").replace("\n", " ") for c in row] for row in rows]
    lines = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    return lines + ["| " + " | ".join(row) + " |" for row in clean]


def unsupported_groups(a: Analysis) -> list[dict]:
    """One row per unsupported capability with its uses, contexts, targets and examples."""
    groups: dict[str, dict] = {}
    for ref in a.refs:
        entry = a.status.get(ref_id(ref), {"status": "unprobed"})
        if entry["status"] not in ("unsupported", "lead", "inconclusive"):
            continue
        row = groups.setdefault(key_text(ref.key()), {
            "key": ref.key(), "status": entry["status"], "code": entry.get("code", ""),
            "message": entry.get("message", ""), "uses": 0, "contexts": Counter(),
            "examples": [], "files": set(), "targets": set(),
        })
        row["uses"] += 1
        row["contexts"][ref.ctx] += 1
        row["files"].add(ref.file)
        row["targets"] |= a.ref_targets.get(ref_id(ref), set())
        if len(row["examples"]) < 3:
            row["examples"].append(f"{short(ref.file)}:{ref.line}")
    return sorted(groups.values(), key=lambda r: (r["status"] != "unsupported", -len(r["targets"]), -r["uses"]))


def render_summary(a: Analysis, groups: list[dict]) -> list[str]:
    """Header and headline numbers."""
    unsupported = [g for g in groups if g["status"] == "unsupported"]
    lines = [f"# Análise de compatibilidade: {a.name}", "",
             f"- Compilador: `{a.compiler}`",
             f"- Namespaces analisados (fecho de dependências): {len(a.namespaces)}",
             f"- Referências extraídas: {len(a.refs)}; capacidades distintas: {len({r.key() for r in a.refs})}"]
    if a.probed:
        lines.append(f"- Capacidades sem suporte: {len(unsupported)}, em {sum(g['uses'] for g in unsupported)} usos")
    lines.append(f"- Achados das regras estruturais: {len(a.findings)}")
    if a.suites:
        statuses = Counter(suite.status() for suite in a.suites)
        lines.append("- Alvos: " + ", ".join(f"{n} {k}" for k, n in statuses.most_common()))
        tests = [x for x in a.suites if x.kind == "tests"]
        native = [suite_totals(x.native_run) for x in tests if x.native_run and x.comparison and not x.comparison.divergent]
        jvm = [suite_totals(x.jvm_run) for x in tests if x.jvm_run]
        if jvm:
            lines.append(f"- Asserções em namespaces iguais à JVM: {sum(t[1] for t in native)} "
                         f"de {sum(t[1] + t[2] + t[3] for t in jvm)}")
    if a.diff_stats:
        lines.append(f"- Diferencial: {a.diff_stats.get('cases', 0)} chamadas, "
                     f"{a.diff_stats.get('divergences', 0)} divergências")
    return lines + [""]


def render_suite_table(suites: list[Suite]) -> list[str]:
    """One row per target: build rounds, masks and run results."""
    rows = []
    for x in suites:
        if x.rounds and not x.rounds[-1].ok:
            last = x.rounds[-1]
            first = last.diagnostics[0] if last.diagnostics else None
            detail = f"{first.code} {first.message[:80]}" if first else "sem diagnóstico"
            rows.append([x.name, x.status(), len(x.rounds), x.masked(), f"parou: {detail}"])
        elif x.kind == "program":
            diff = x.program.first_difference() if x.program else None
            result = f"linha {diff[0]}: N `{diff[1][:50]}` J `{diff[2][:50]}`" if diff else "—"
            if x.program and x.program.native_code != 0:
                result = "nativo: " + output_tail(x.program.native_err)[:110]
            rows.append([x.name, x.status(), len(x.rounds), x.masked(), result])
        else:
            native = suite_totals(x.native_run) if x.native_run and not x.native_run.load_failure else "—"
            jvm = suite_totals(x.jvm_run) if x.jvm_run and not x.jvm_run.load_failure else "—"
            rows.append([x.name, x.status(), len(x.rounds), x.masked(), f"N {native} J {jvm}"])
    return ["## Resultado por alvo", "",
            "Testes: (testes, pass, fail, erro); um teste que derruba o processo conta como erro. "
            "Programas: primeira linha de saída diferente.", ""] + \
        md_table(["Alvo", "Situação", "Builds", "Forms mascaradas", "Resultado"], rows) + [""]


def render_capabilities(groups: list[dict], issues: IssueIndex) -> list[str]:
    """Unsupported capabilities, then low-confidence leads."""
    lines = ["## Capacidades sem suporte", "",
             "Cada linha é uma sonda isolada que o compilador rejeitou. Usos contam todas as "
             "ocorrências no código analisado, inclusive dentro de forms mascaradas.", ""]
    rows = []
    for g in [g for g in groups if g["status"] == "unsupported"]:
        kind, name, argc, ctx = g["key"]
        issue = issues.lookup(key_text(g["key"]) + "|", g["message"])
        rows.append([kind, f"`{name}`" + (f"/{argc}" if argc >= 0 else ""), ctx, g["uses"],
                     len(g["targets"]), ", ".join(g["examples"]), f"{g['code']} {g['message']}", issue or "—"])
    lines += md_table(["Tipo", "Capacidade", "Contexto", "Usos", "Alvos", "Exemplos", "Diagnóstico", "Issue"], rows)
    leads = [g for g in groups if g["status"] in ("lead", "inconclusive")]
    if leads:
        lines += ["", "### Pistas de baixa confiança", "",
                  "Membros de instância dependem do tipo inferido do receptor; a sonda isolada não "
                  "tem esse tipo. Confirme no contexto (mascaramento ou execução).", ""]
        lines += md_table(["Capacidade", "Usos", "Exemplos", "Diagnóstico"],
                          [[f"`{g['key'][1]}`/{g['key'][2]}", g["uses"], ", ".join(g["examples"]),
                            g["message"]] for g in leads])
    return lines + [""]


def render_findings(findings: list[Finding]) -> list[str]:
    """Structural rule matches."""
    lines = ["## Regras estruturais", ""]
    if not findings:
        return lines + ["Nenhum achado.", ""]
    rows = [[f.rule, f"{short(f.file)}:{f.line}", f.message, f.issue or "—"] for f in findings]
    return lines + md_table(["Regra", "Local", "Achado", "Issue"], rows) + [""]


def render_unresolved(refs: list[Ref]) -> list[str]:
    """Static references to vars that no analysed namespace defines."""
    groups: dict[str, list[Ref]] = defaultdict(list)
    for ref in refs:
        if ref.kind.startswith("unresolved") and ref.ctx != "macro-helper":
            groups[ref.name].append(ref)
    if not groups:
        return []
    rows = [[f"`{name}`", len(items), ", ".join(f"{short(r.file)}:{r.line}" for r in items[:3])]
            for name, items in sorted(groups.items(), key=lambda kv: -len(kv[1]))]
    return ["## Referências não resolvidas", "",
            "Símbolos que não são locais, nem definidos no namespace ou nos namespaces requeridos, "
            "nem do clojure.core. Podem ser vars ausentes de um namespace do projeto (por exemplo, "
            "do shim de `clojure.test`) ou nomes introduzidos por macros que a análise não conhece.", ""] + \
        md_table(["Símbolo", "Usos", "Exemplos"], rows) + [""]


def render_rounds(suite: Suite, issues: IssueIndex) -> list[str]:
    """Diagnostics per build round and the forms masked after each."""
    lines = [f"### {suite.name}: mascaramento", ""]
    for r in suite.rounds:
        status = "ok" if r.ok else f"{len(r.diagnostics)} diagnóstico(s)"
        lines += [f"Rodada {r.number}: {status} ({r.seconds:.1f} s)", ""]
        for d in r.diagnostics:
            where = f"{short(d.file)}:{d.line}" if d.file else "—"
            issue = issues.lookup(d.message)
            lines.append(f"- `{d.code}` {d.message} ({where})" + (f" — {issue}" if issue else ""))
        for act in r.actions:
            lines.append(f"  - mascarada: `{act.head} {act.name}` em {short(act.original)}:{act.line} "
                         f"→ {act.replacement} (nível {act.level})")
        if r.stop_reason:
            lines.append(f"- parada: {r.stop_reason}")
        lines.append("")
    return lines


def render_run(suite: Suite) -> list[str]:
    """Load failures, divergent tests and program output differences of one target."""
    lines: list[str] = []
    if suite.native_run and suite.native_run.load_failure:
        lines += [f"### {suite.name}: falha ao carregar", "", f"Nativo: {suite.native_run.load_failure}", ""]
        if suite.jvm_run and suite.jvm_run.load_failure:
            lines += [f"JVM com o mesmo overlay: {suite.jvm_run.load_failure}", "",
                      "Os dois lados falham: a carga depende de forms mascaradas; corrija as lacunas "
                      "da rodada 1 para medir além deste ponto.", ""]
    if suite.masked_tests:
        lines += [f"Testes removidos pelo mascaramento em {suite.name}: {', '.join(suite.masked_tests)}", ""]
    if suite.comparison and suite.comparison.divergent:
        rows = []
        for name, n, j in suite.comparison.divergent:
            native = n.crash if n and n.crash else (str(n.counts()) if n else "ausente")
            jvm = str(j.counts()) if j else "ausente"
            rows.append([name, native, jvm, "; ".join(n.messages[:3]) if n else ""])
        lines += [f"### {suite.name}: testes divergentes", ""] + \
            md_table(["Teste", "Nativo (pass, fail, erro)", "JVM", "Primeiras falhas nativas"], rows) + [""]
    if suite.program and suite.status() not in ("igual", "sem JVM"):
        lines += render_program(suite)
    return lines


def render_program(suite: Suite) -> list[str]:
    """Exit codes and the tail of each side's output for a divergent program."""
    run = suite.program
    lines = [f"### {suite.name}: execução", "",
             f"- nativo: saída {run.native_code}; stderr: {output_tail(run.native_err) or '—'}"]
    if run.jvm_code is not None:
        lines.append(f"- JVM: saída {run.jvm_code}; stderr: {output_tail(run.jvm_err) or '—'}")
    diff = run.first_difference()
    if diff:
        lines.append(f"- primeira diferença na linha {diff[0]}: nativo `{diff[1][:120]}`, JVM `{diff[2][:120]}`")
    return lines + [""]


def output_tail(text: str) -> str:
    """Last three lines of process output on one line."""
    return " | ".join(text.strip().splitlines()[-3:])[:400]


def render_divergences(divergences: list[Divergence]) -> list[str]:
    """Differential divergences grouped by function and kind."""
    if not divergences:
        return []
    groups: dict[tuple[str, str], list[Divergence]] = defaultdict(list)
    for d in divergences:
        groups[(d.kind, d.case.fn)].append(d)
    lines = ["## Diferencial de semântica (mesma chamada, nativo × JVM)", ""]
    for kind in DIVERGENCE_ORDER:
        rows = [[f"`{fn}`", len(items), "; ".join(f"`{x.case.source()}` → N `{x.native[:60]}` J `{x.jvm[:60]}`"
                                                    for x in items[:2])]
                for (k, fn), items in sorted(groups.items(), key=lambda kv: -len(kv[1])) if k == kind]
        if rows:
            lines += [f"### {kind}: {DIVERGENCE_TEXT[kind]}", ""]
            lines += md_table(["Função", "Casos", "Exemplos"], rows) + [""]
    return lines


def render_markdown(a: Analysis) -> str:
    """The full Markdown report."""
    issues = IssueIndex()
    groups = unsupported_groups(a) if a.probed else []
    lines = render_summary(a, groups)
    if a.suites:
        lines += render_suite_table(a.suites)
    if a.probed:
        lines += render_capabilities(groups, issues)
    lines += render_findings(a.findings) + render_unresolved(a.refs)
    for suite in a.suites:
        if len(suite.rounds) > 1 or (suite.rounds and not suite.rounds[-1].ok):
            lines += render_rounds(suite, issues)
        lines += render_run(suite)
    lines += render_divergences(a.divergences)
    return "\n".join(lines) + "\n"


def suite_json(suite: Suite) -> dict:
    """Machine-readable form of one target's build and runs."""
    data = {
        "name": suite.name, "kind": suite.kind, "status": suite.status(),
        "rounds": [{"number": r.number, "ok": r.ok, "seconds": r.seconds,
                    "diagnostics": [d.to_json() for d in r.diagnostics],
                    "actions": [asdict(x) for x in r.actions], "stop": r.stop_reason} for r in suite.rounds],
        "masked_tests": suite.masked_tests,
    }
    if suite.native_run:
        data["native"] = {k: asdict(v) for k, v in suite.native_run.results.items()}
        data["native_load_failure"] = suite.native_run.load_failure
    if suite.jvm_run:
        data["jvm"] = {k: asdict(v) for k, v in suite.jvm_run.results.items()}
        data["jvm_load_failure"] = suite.jvm_run.load_failure
    if suite.program:
        data["program"] = asdict(suite.program)
        data["first_difference"] = suite.program.first_difference()
    return data


def to_json(a: Analysis) -> dict:
    """Machine-readable form of the analysis."""
    groups = unsupported_groups(a) if a.probed else []
    for g in groups:
        g["contexts"], g["files"], g["targets"] = dict(g["contexts"]), sorted(g["files"]), sorted(g["targets"])
    return {
        "name": a.name, "compiler": a.compiler, "namespaces": a.namespaces,
        "reference_count": len(a.refs), "unsupported": groups,
        "findings": [asdict(f) for f in a.findings],
        "suites": [suite_json(x) for x in a.suites],
        "divergences": [{"kind": d.kind, "call": d.case.source(), "native": d.native, "jvm": d.jvm}
                        for d in a.divergences],
        "differential": a.diff_stats,
    }
