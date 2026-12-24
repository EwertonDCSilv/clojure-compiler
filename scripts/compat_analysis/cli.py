"""Command line for the static and differential compatibility analysis.

Usage:

    python3 scripts/compat-analysis.py --config target.json --out DIR \\
        [--stages scan,catalog,mask,run,diff] [--no-jvm] [--only NAME,...]

The configuration is a JSON object; relative paths resolve against its file.
A test-suite target lists the test namespaces in `entries`:

    {
      "name": "rewrite-clj",
      "compiler": "../../target/release/clojure-native",
      "source_paths": ["~/github/rewrite-clj/src", "~/github/rewrite-clj/test"],
      "entries": ["rewrite-clj.parser-test"],
      "jvm_classpath": ["~/.m2/repository/org/clojure/clojure/1.12.5/clojure-1.12.5.jar"]
    }

A program target lists programs, each with its entry file and source paths
(added to the shared `source_paths`):

    {
      "name": "compendio",
      "compiler": "...",
      "programs": [{"name": "medley", "entry": "smoke/medley_smoke.clj",
                    "source_paths": ["medley/src"]}],
      "jvm_classpath": ["..."]
    }

Test namespaces run through the compiler's own `clojure.test` and are compared
per test; programs are compared by standard output. `engine` selects the
native side: `aot` (default) builds the target with masks and runs the
executable; `bootstrap` runs it unmasked on the build-time interpreter
(`clojure-native run`), so the same configuration measures both engines
(#1203). `jobs`
(default 3) bounds the targets built and run at once; `timeout` is the run
timeout in seconds; `features` selects reader-conditional branches.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
import json
import os
from pathlib import Path
import sys
from typing import Optional

from catalog import Catalog
from differential import DifferentialRun, make_cases
from lint import do_wrapping_macros, run_rules
from mask import MaskSession, Round
from native import Compiler
from project import Project, load_core_vars, parse_namespace_file
from report import Analysis, Suite, render_markdown, ref_id, to_json
from runner import compare, jvm_command, run_isolated, run_program_pair, write_mains
from scan import macro_time_closure, scan_namespace

STAGES = ("scan", "catalog", "mask", "run", "diff")


@dataclass
class Target:
    """One unit of analysis: test namespaces or a program entry, with its roots."""

    name: str
    roots: list[Path]
    namespaces: list[str]
    entry_file: Optional[Path] = None
    project: Optional[Project] = None
    analysed: list[str] = field(default_factory=list)
    refs: list = field(default_factory=list)


@dataclass
class Config:
    """Validated configuration with absolute paths."""

    name: str
    compiler: Path
    source_paths: list[Path]
    entries: list[str]
    programs: list[dict]
    jvm_classpath: list[str]
    features: frozenset[str]
    timeout: int
    jobs: int
    engine: str = "aot"


def resolve_path(base: Path, text: str) -> Path:
    """Absolute path for a config value: `~` and `$VARS` expand, relative to `base`."""
    path = Path(os.path.expandvars(os.path.expanduser(text)))
    return path if path.is_absolute() else (base / path).resolve()


def load_config(path: Path) -> Config:
    """Read and validate a JSON configuration file."""
    raw = json.loads(path.read_text())
    base = path.resolve().parent
    if "compiler" not in raw or not (raw.get("entries") or raw.get("programs")):
        raise SystemExit("a configuração precisa de compiler e de entries ou programs")
    programs = [{"name": prog["name"], "entry": resolve_path(base, prog["entry"]),
                 "source_paths": [resolve_path(base, p) for p in prog.get("source_paths", [])]}
                for prog in raw.get("programs", [])]
    return Config(
        name=raw.get("name", path.stem),
        compiler=resolve_path(base, raw["compiler"]),
        source_paths=[resolve_path(base, p) for p in raw.get("source_paths", [])],
        entries=list(raw.get("entries", [])),
        programs=programs,
        jvm_classpath=[str(resolve_path(base, p)) for p in raw.get("jvm_classpath", [])],
        features=frozenset(raw.get("features", ["clj"])),
        timeout=int(raw.get("timeout", 300)),
        jobs=max(1, int(raw.get("jobs", 3))),
        engine=parse_engine(raw.get("engine", "aot")),
    )


ENGINES = ("aot", "bootstrap")


def parse_engine(text: str) -> str:
    """The native engine named `text`; any other name stops the analysis."""
    if text not in ENGINES:
        raise SystemExit(f"motor desconhecido: {text} (use {' ou '.join(ENGINES)})")
    return text


def make_targets(cfg: Config, only: Optional[set[str]]) -> list[Target]:
    """Test-namespace targets (one per entry) and program targets."""
    targets = [Target(entry, list(cfg.source_paths), [entry]) for entry in cfg.entries]
    for prog in cfg.programs:
        entry: Path = prog["entry"]
        parsed = parse_namespace_file(entry, cfg.features)
        if parsed is None:
            raise SystemExit(f"programa sem forma ns legível: {entry}")
        roots = prog["source_paths"] + cfg.source_paths + [entry.parent]
        targets.append(Target(prog["name"], roots, [parsed.name], entry_file=entry))
    return [t for t in targets if only is None or t.name in only]


def scan_target(target: Target, cfg: Config, analysis: Analysis, core: dict) -> list:
    """Extract the references and structural findings of one target into the analysis."""
    project = Project(target.roots, cfg.features)
    target.project = project
    namespaces = project.closure(target.namespaces)
    if any(project.namespace(n) is None for n in target.namespaces):
        raise SystemExit(f"namespace de entrada não encontrado: {', '.join(target.namespaces)}")
    target.analysed = [ns.name for ns in namespaces]
    refs = macro_time_closure([ref for ns in namespaces for ref in scan_namespace(project, ns, core)])
    target.refs = refs
    known = set(analysis.ref_targets)
    for ref in refs:
        analysis.ref_targets.setdefault(ref_id(ref), set()).add(target.name)
    analysis.refs.extend(r for r in refs if ref_id(r) not in known)
    analysis.namespaces.extend(n for n in target.analysed if n not in analysis.namespaces)
    analysis.findings = sorted(set(analysis.findings) | set(run_rules(project, namespaces, refs)),
                               key=lambda f: (f.file, f.line, f.col, f.rule))
    return refs


def catalog_target(target: Target, refs: list, analysis: Analysis, compiler: Compiler, out: Path) -> None:
    """Probe the capabilities of one target and record each reference's status."""
    catalog = Catalog(compiler, out / "work" / "catalog" / safe_name(target.name), out / "cache", target.roots)
    catalog.probe(refs, frozenset(target.analysed))
    for ref in refs:
        entry = catalog.lookup(ref)
        if ref_id(ref) not in analysis.status or entry["status"] != "supported":
            analysis.status[ref_id(ref)] = entry


def safe_name(name: str) -> str:
    """A file-system friendly form of a target name."""
    return "".join(c if c.isalnum() or c in "-_." else "_" for c in name)


def build_and_run(cfg: Config, target: Target, compiler: Compiler, out: Path, run: bool,
                  use_jvm: bool) -> Suite:
    """Mask-build one target and, when asked, run it on both sides."""
    namespaces = [target.project.namespace(n) for n in target.analysed] if target.project else []
    wrappers = {q.rsplit("/", 1)[1] for q in do_wrapping_macros([n for n in namespaces if n])}
    suite = Suite(target.name, kind="program" if target.entry_file else "tests")
    work = out / "work" / "suites" / safe_name(target.name)
    if target.entry_file is None:
        native_main, jvm_main = write_mains(work, target.namespaces)
    else:
        native_main = jvm_main = target.entry_file
    if cfg.engine == "bootstrap":
        suite.rounds = [Round(1, True, 0.0, [])]
        if run:
            run_bootstrap(cfg, target, suite, (native_main, jvm_main), use_jvm)
        return suite
    session = MaskSession(compiler, native_main, target.roots, work, wrappers, cfg.features,
                          macro_call_sites(target))
    suite.rounds = session.run()
    suite.masked_tests = session.masked_tests
    if run and suite.rounds[-1].ok:
        run_target(cfg, target, suite, session, jvm_main, use_jvm)
    return suite


def macro_call_sites(target: Target) -> dict[str, list[tuple[str, int]]]:
    """`macro local name -> [(file, line)]` for every call of a project macro."""
    sites: dict[str, list[tuple[str, int]]] = {}
    for ref in target.refs:
        if ref.kind == "project-call" and ref.ctx in ("runtime", "emitted"):
            ns_name, _, name = ref.name.rpartition("/")
            ns = target.project.namespace(ns_name) if target.project else None
            if ns is not None and ns.defs.get(name) == "defmacro":
                sites.setdefault(name, []).append((ref.file, ref.line))
    return sites


def run_target(cfg: Config, target: Target, suite: Suite, session: MaskSession,
               jvm_main: Path, use_jvm: bool) -> None:
    """Run a masked build natively and on the JVM over the same overlay."""
    jvm_roots = [str(p) for p in target.roots]
    classpath = cfg.jvm_classpath + [str(session.overlay)] + jvm_roots
    with_jvm = use_jvm and bool(cfg.jvm_classpath)
    app = [str(session.work / "app")]
    if target.entry_file is None:
        suite.native_run = run_isolated(app, cfg.timeout)
        if with_jvm:
            suite.jvm_run = run_isolated(jvm_command(classpath, jvm_main), max(cfg.timeout, 600))
            suite.comparison = compare(suite.native_run, suite.jvm_run)
    else:
        jvm_cmd = jvm_command(classpath, session.entry) if with_jvm else None
        suite.program = run_program_pair(app, jvm_cmd, cfg.timeout)


def run_bootstrap(cfg: Config, target: Target, suite: Suite, mains: tuple[Path, Path],
                  use_jvm: bool) -> None:
    """Run one target unmasked on the bootstrap interpreter and, when asked, on
    the JVM, into `suite`, whose single round stands for the skipped build."""
    native_main, jvm_main = mains
    command = [str(cfg.compiler), "run", str(native_main)]
    for root in target.roots:
        command += ["--source-path", str(root)]
    classpath = cfg.jvm_classpath + [str(p) for p in target.roots]
    with_jvm = use_jvm and bool(cfg.jvm_classpath)
    if target.entry_file is None:
        suite.native_run = run_isolated(command, cfg.timeout)
        if with_jvm:
            suite.jvm_run = run_isolated(jvm_command(classpath, jvm_main), max(cfg.timeout, 600))
            suite.comparison = compare(suite.native_run, suite.jvm_run)
    else:
        jvm_cmd = jvm_command(classpath, jvm_main) if with_jvm else None
        suite.program = run_program_pair(command, jvm_cmd, cfg.timeout)


def stage_diff(cfg: Config, analysis: Analysis, compiler: Compiler, out: Path) -> None:
    """Differential probes of the core functions the code calls at run time."""
    calls = {(r.name, r.argc) for r in analysis.refs
             if r.kind == "core-call" and r.ctx in ("runtime", "emitted")
             and analysis.status.get(ref_id(r), {"status": "supported"})["status"] == "supported"}
    runner = DifferentialRun(compiler, out / "work" / "diff", cfg.jvm_classpath)
    analysis.divergences, analysis.diff_stats = runner.run(make_cases(calls))


def run_pipeline(cfg: Config, out: Path, stages: set[str], use_jvm: bool,
                 only: Optional[set[str]] = None) -> Analysis:
    """Run the selected stages in order and write the reports."""
    compiler = Compiler(cfg.compiler)
    analysis = Analysis(cfg.name, f"{cfg.compiler} ({compiler.fingerprint}, motor {cfg.engine})")
    targets = make_targets(cfg, only)
    core = load_core_vars()
    scanned = [(target, scan_target(target, cfg, analysis, core)) for target in targets]
    if "catalog" in stages:
        analysis.probed = True
        for target, refs in scanned:
            catalog_target(target, refs, analysis, compiler, out)
    if stages & {"mask", "run"}:
        with ThreadPoolExecutor(max_workers=cfg.jobs) as pool:
            analysis.suites = list(pool.map(
                lambda t: build_and_run(cfg, t, compiler, out, "run" in stages, use_jvm), targets))
    if "diff" in stages and use_jvm and cfg.jvm_classpath:
        stage_diff(cfg, analysis, compiler, out)
    out.mkdir(parents=True, exist_ok=True)
    (out / "report.md").write_text(render_markdown(analysis))
    (out / "report.json").write_text(json.dumps(to_json(analysis), indent=1, ensure_ascii=False))
    return analysis


def parse_args(argv: list[str]) -> argparse.Namespace:
    """Command-line options."""
    parser = argparse.ArgumentParser(description="Análise estática e diferencial de compatibilidade.")
    parser.add_argument("--config", required=True, type=Path, help="arquivo JSON do alvo")
    parser.add_argument("--out", required=True, type=Path, help="diretório de saída")
    parser.add_argument("--stages", default=",".join(STAGES), help="etapas: " + ",".join(STAGES))
    parser.add_argument("--no-jvm", action="store_true", help="não roda o lado JVM")
    parser.add_argument("--only", default="", help="entradas ou programas, separados por vírgula")
    return parser.parse_args(argv)


def main(argv: Optional[list[str]] = None) -> int:
    """Entry point; returns the process exit code."""
    args = parse_args(sys.argv[1:] if argv is None else argv)
    stages = {s.strip() for s in args.stages.split(",") if s.strip()}
    unknown = stages - set(STAGES)
    if unknown:
        raise SystemExit(f"etapa desconhecida: {', '.join(sorted(unknown))}")
    only = {s.strip() for s in args.only.split(",") if s.strip()} or None
    run_pipeline(load_config(args.config), args.out.resolve(), stages, not args.no_jvm, only)
    print(f"relatório: {args.out.resolve() / 'report.md'}")
    return 0
