"""Validate and replay the versioned corpus of reduced integer expressions."""

import argparse
import json
from pathlib import Path
import re
import sys

from core_profiles import FAMILIES, PROFILE_VERSION, profile_record
from generate import Config, Form, write_record
from generate_semantic import (
    DEFAULT_SEMANTIC_VERSION, SEMANTIC_VERSIONS, case_record, generate_expression,
    selected_indices, terminal,
)
from run_readers import add_engine_arguments, engine_commands
from run_semantic import rejection_signature, require_memory_limit, run_case
from shrink_semantic import evaluate


DEFAULT_CORPUS = Path(__file__).with_name("regressions") / "semantic-v1.json"
CASE_ID = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
V1_SYMBOLS = {"x", "y", "+", "-", "let", "if", "zero?"}
SYMBOLS = {1: V1_SYMBOLS, 2: V1_SYMBOLS | {"reduce", "transduce", "map", "inc"}}
ORIGIN_FIELDS = ("seed", "index", "max_depth", "max_nodes", "semantic_version")


def decode_form(encoded, version=DEFAULT_SEMANTIC_VERSION):
    """Construct the integer grammar AST from its bounded JSON representation."""
    remaining = 4096

    def visit(node, depth):
        nonlocal remaining
        remaining -= 1
        if remaining < 0 or depth > 32:
            raise ValueError("expressão excede os limites da gramática")
        if type(node) is int and -9 <= node <= 9:
            return terminal(str(node))
        if isinstance(node, str) and node in SYMBOLS[version]:
            return terminal(node)
        if isinstance(node, list):
            return Form("list", children=tuple(visit(child, depth + 1) for child in node))
        if isinstance(node, dict) and node.keys() == {"vector"} and isinstance(node["vector"], list):
            return Form("vector", children=tuple(visit(child, depth + 1) for child in node["vector"]))
        raise ValueError("nó fora da gramática inteira")

    return visit(encoded, 0)


def validate_origin(origin):
    """Require the recorded origin to reproduce the exact original generator case."""
    if not isinstance(origin, dict) or any(type(origin.get(key)) is not int for key in ORIGIN_FIELDS):
        raise ValueError("origem inválida")
    try:
        config = Config(seed=origin["seed"], max_depth=origin["max_depth"], max_nodes=origin["max_nodes"])
        (index,) = selected_indices(argparse.Namespace(case=origin["index"]))
    except ValueError as error:
        raise ValueError(f"origem inválida: {error}") from error
    version = origin["semantic_version"]
    if version not in SEMANTIC_VERSIONS:
        raise ValueError("versão semântica da origem não suportada")
    original = case_record(config, index, generate_expression(config, index, version), version)
    if origin != original:
        raise ValueError("origem não corresponde ao caso reproduzido")


def build_case(entry):
    """Validate provenance, render safe source, and check the frozen integer oracle."""
    case_id = entry.get("id") if isinstance(entry, dict) else None
    if not isinstance(case_id, str) or not CASE_ID.fullmatch(case_id):
        raise ValueError("identificador de regressão inválido")
    issue = entry.get("issue")
    if type(issue) is not int or issue <= 0:
        raise ValueError(f"{case_id}: issue inválida")
    try:
        validate_origin(entry.get("origin"))
    except ValueError as error:
        raise ValueError(f"{case_id}: {error}") from error
    try:
        form = decode_form(entry.get("form"), entry["origin"]["semantic_version"])
        actual = evaluate(form, {})
    except ValueError as error:
        raise ValueError(f"{case_id}: expressão inteira inválida: {error}") from error
    native_mode = entry.get("native_mode", "run")
    if native_mode not in ("run", "build"):
        raise ValueError(f"{case_id}: modo Native inválido")
    case = {"source": form.render(), "expected_value": actual}
    if "core_profile" in entry:
        family, version = entry["core_profile"], entry.get("profile_version")
        if family not in FAMILIES or type(version) is not int or version != PROFILE_VERSION or native_mode != "build":
            raise ValueError(f"{case_id}: perfil de core inválido")
        case = profile_record(case, family)
    expected = entry.get("expected_value")
    if type(expected) is not int or case["expected_value"] != expected:
        raise ValueError(f"{case_id}: valor esperado não corresponde à expressão")
    rejection = entry.get("known_rejection")
    if rejection is not None:
        validate_rejection(rejection, case_id, native_mode)
    return {
        **({"known_rejection": rejection} if rejection is not None else {}),
        **({"native_mode": native_mode} if native_mode == "build" else {}),
        "case_id": case_id, "issue": issue, "origin": entry["origin"],
        **case,
    }


def validate_rejection(rejection, case_id, native_mode):
    """Reject malformed or ambiguous known-rejection records."""
    if not isinstance(rejection, dict) or not {"engine", "diagnostic"} <= rejection.keys():
        raise ValueError(f"{case_id}: rejeição conhecida inválida")
    fields = {"engine", "diagnostic"}
    if native_mode == "build" and rejection["engine"] == "native":
        fields.add("stage")
        if rejection.get("stage") not in ("build", "execute"):
            raise ValueError(f"{case_id}: etapa da rejeição inválida")
    if rejection.keys() != fields:
        raise ValueError(f"{case_id}: rejeição conhecida inválida")
    engine, diagnostic = rejection["engine"], rejection["diagnostic"]
    if engine not in ("native", "jvm") or not isinstance(diagnostic, str):
        raise ValueError(f"{case_id}: assinatura de rejeição inválida")
    if not diagnostic or diagnostic.strip() != diagnostic or len(diagnostic.splitlines()) != 1:
        raise ValueError(f"{case_id}: diagnóstico de rejeição inválido")


def assess(report):
    """Keep known gaps visible and flag fixes or changes in their signature."""
    expected = report["case"].get("known_rejection")
    if expected is None:
        return report
    observed = report["result"]
    if rejection_signature(report) == expected:
        result = "known-rejection"
    elif observed == "equivalent":
        result = "known-rejection-resolved"
    else:
        result = "known-rejection-changed"
    return {**report, "observed_result": observed, "result": result}


def read_cases(path):
    """Validate every case before replay and preserve the manifest order."""
    try:
        manifest = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError, RecursionError) as error:
        raise ValueError(f"corpus inválido: {error}") from error
    if not isinstance(manifest, dict) or type(manifest.get("version")) is not int or manifest["version"] != 1:
        raise ValueError("versão do corpus deve ser 1")
    if not isinstance(manifest.get("cases"), list):
        raise ValueError("corpus deve conter uma lista de casos")
    cases = {}
    for entry in manifest["cases"]:
        case = build_case(entry)
        case_id = case["case_id"]
        if case_id in cases:
            raise ValueError(f"identificador duplicado: {case_id}")
        cases[case_id] = case
    return cases.values()


def main():
    """Check a manifest offline or emit differential reports for selected cases."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus", type=Path, default=DEFAULT_CORPUS)
    parser.add_argument("--case")
    parser.add_argument("--check", action="store_true")
    add_engine_arguments(parser, required=False)
    args = parser.parse_args()
    try:
        cases = read_cases(args.corpus)
        if args.case is not None:
            cases = [case for case in cases if case["case_id"] == args.case]
            if not cases:
                raise ValueError(f"caso de regressão desconhecido: {args.case}")
        if args.check or not cases:
            return 0
        if args.timeout_ms <= 0:
            raise ValueError("timeout-ms deve ser positivo")
        require_memory_limit()
        native, jvm = engine_commands(args, java_options=("-Xmx512m",))
    except ValueError as error:
        parser.error(str(error))

    failed = False
    for case in cases:
        mode = case.get("native_mode", "run")
        report = assess(run_case(case, (native, jvm), args.timeout_ms, mode))
        write_record(report)
        failed |= report["result"] not in {"equivalent", "known-rejection"}
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
