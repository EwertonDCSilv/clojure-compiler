"""Reduce and replay grammar-derived Native/JVM reader divergences."""

import argparse
from dataclasses import replace
from itertools import islice
import json
from pathlib import Path
import shutil
import sys
import tempfile

from generate import Config, GRAMMARS, add_case_arguments, generate_case, requested_cases, write_record
from run_readers import ORACLE, add_engine_arguments, engine_commands, execute, run_case
from run_semantic import INTERPRETER_SPAN, require_memory_limit


REDUCTION_VERSION = 1


def alternatives(form, version):
    """Yield smaller ASTs in fixed order, preserving entry widths and prefix arities."""
    if not form.children:
        return
    children = form.children
    yield from children
    entry = GRAMMARS[version]["collections"][form.production]["entry"]
    if entry in {"form", "key-form", "key"}:
        width = 2 if entry == "key-form" else 1
        for index in range(0, len(children), width):
            yield replace(form, children=children[:index] + children[index + width:])

    if entry in {"key", "symbol"}:
        return
    positions = range(1, len(children), 2) if entry == "key-form" else range(len(children))
    for index in positions:
        for candidate in alternatives(children[index], version):
            yield replace(form, children=(*children[:index], candidate, *children[index + 1:]))


def divergence(report):
    """Preserve a structural mismatch or the rejecting engine and its diagnostic."""
    if report["result"] == "structural-mismatch":
        return ["structural-mismatch"]
    if report["result"] != "acceptance-mismatch":
        return None
    for engine in ("native", "jvm"):
        observation = report[engine]
        lines = observation["stderr"].strip().splitlines()
        if observation["status"] == "nonzero-exit" and lines:
            return ["acceptance-mismatch", engine, INTERPRETER_SPAN.sub("", lines[0])]
    return None


def shrink(original, observe, budget):
    """Greedily remove AST nodes while the original divergence persists."""
    first = observe(original)
    signature = divergence(first)
    report = {
        "version": REDUCTION_VERSION, "origin": original.record(),
        "signature": signature, "original": first, "steps": [], "attempts": 0,
    }
    if signature is None:
        return {**report, "status": "not-reducible", "reduced": None}

    current = first
    seen = {original.form}
    version = original.config.grammar_version
    candidates = enumerate(alternatives(original.form, version))
    while report["attempts"] < budget:
        step = next(candidates, None)
        if step is None:
            break
        position, form = step
        if form in seen:
            continue
        seen.add(form)
        report["attempts"] += 1
        candidate = observe(replace(original, form=form))
        if divergence(candidate) == signature:
            current = candidate
            report["steps"].append(position)
            candidates = enumerate(alternatives(form, version))
    return {**report, "status": "reduced" if report["steps"] else "unchanged", "reduced": current}


def replay_steps(case, steps):
    """Reconstruct the reduced AST from recorded deterministic choices."""
    if not isinstance(steps, list) or len(steps) >= case.config.max_nodes:
        raise ValueError("passos de redução inválidos")
    for step in steps:
        if type(step) is not int or not 0 <= step < sys.maxsize:
            raise ValueError("passo de redução inválido")
        options = alternatives(case.form, case.config.grammar_version)
        form = next(islice(options, step, step + 1), None)
        if form is None:
            raise ValueError(f"passo de redução inexistente: {step}")
        case = replace(case, form=form)
    return case


def load_replay(path):
    """Validate a report's provenance and reconstruct its reduced case."""
    report = json.loads(path.read_text(encoding="utf-8"))
    if (not isinstance(report, dict) or type(report.get("version")) is not int
            or report["version"] != REDUCTION_VERSION):
        raise ValueError("versão de redução inválida")
    origin = report.get("origin")
    signature = report.get("signature")
    if (not isinstance(origin, dict) or not isinstance(signature, list)
            or not signature or not all(isinstance(value, str) for value in signature)):
        raise ValueError("relatório de redução inválido")
    fields = ("seed", "max_depth", "max_nodes", "max_collection_size", "grammar_version", "index")
    if any(type(origin.get(field)) is not int for field in fields):
        raise ValueError("origem de redução inválida")
    config = Config(**{field: origin[field] for field in fields[:-1]})
    original = generate_case(config, origin["index"])
    if original.record() != origin:
        raise ValueError("origem não corresponde ao caso gerado")
    case = replay_steps(original, report.get("steps"))
    reduced = report.get("reduced")
    if not isinstance(reduced, dict) or reduced.get("case") != case.record():
        raise ValueError("replay não corresponde ao caso reduzido")
    return case, signature


def observe_case(case, commands, comparator, timeout_ms):
    """Compare the readers and retain both raw outputs and the structural verdict."""
    report = run_case(case, commands, timeout_ms)
    if report["result"] != "accepted-by-both":
        return report
    payload = (json.dumps(report) + "\n").encode("utf-8")
    with tempfile.TemporaryDirectory(prefix="cljn-shrink-reader-") as directory:
        outcome = execute((comparator,), directory, timeout_ms, input_bytes=payload)
    if outcome.exit_code not in (0, 1):
        raise ValueError(f"comparador estrutural: {outcome.stderr.strip() or outcome.status}")
    comparison = json.loads(outcome.stdout)
    return {**report, "result": comparison["result"], "comparison": comparison}


def main():
    """Shrink one generated reader case or replay a previously saved reduction."""
    parser = argparse.ArgumentParser(description=__doc__)
    add_case_arguments(parser)
    add_engine_arguments(parser)
    parser.add_argument("--comparator", required=True)
    parser.add_argument("--max-attempts", type=int, default=32)
    parser.add_argument("--replay", type=Path)
    args = parser.parse_args()
    if args.cases != 1 or (args.case is None) == (args.replay is None):
        parser.error("selecione exatamente um de --case ou --replay")
    if args.timeout_ms <= 0 or not 1 <= args.max_attempts <= 4096:
        parser.error("timeout-ms positivo e max-attempts entre 1 e 4096 são obrigatórios")
    try:
        require_memory_limit()
        comparator = shutil.which(args.comparator)
        if comparator is None:
            raise ValueError("comparador estrutural indisponível")
        comparator = str(Path(comparator).absolute())
        native, jvm = engine_commands(args)
        commands = ((*native, "read"), (*jvm, str(ORACLE), "reader"))

        def observe(case):
            return observe_case(case, commands, comparator, args.timeout_ms)

        if args.replay:
            case, signature = load_replay(args.replay)
            observed = observe(case)
            status = "reproduced" if divergence(observed) == signature else "changed"
            write_record({"status": status, "signature": signature, "observed": observed})
            return int(status == "changed")
        (case,) = requested_cases(args)
        report = shrink(case, observe, args.max_attempts)
        write_record(report)
        return int(report["status"] == "not-reducible")
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.exit(main())
