"""Reduce an indexed integer expression while preserving a rejection or value divergence."""

import argparse
from dataclasses import replace
import sys

from core_profiles import FAMILIES, PROFILE_VERSION, profile_record
from generate import Config, write_record
from generate_semantic import (
    BINARY_OPERATIONS, add_semantic_arguments, call, case_record, generate_expression,
    selected_indices, terminal,
)
from run_readers import add_engine_arguments, engine_commands
from run_semantic import add_native_mode, rejection_signature, require_memory_limit, run_case


OPERATIONS = dict(BINARY_OPERATIONS)
VALUE_DIVERGENCES = {"value-mismatch", "unexpected-value"}
ZERO = terminal("0")
FOLD_PREFIX = [terminal("+"), ZERO]
MAP_INC = call("map", terminal("inc"))
BINDING_NAMES = {"x", "y"}


def evaluate(form, scope):
    """Evaluate the integer subset or reject an invalid or unbound subtree."""
    if form.production == "terminal":
        if form.text in scope:
            return scope[form.text]
        return int(form.text)
    if form.production != "list" or not form.children:
        raise ValueError("expected integer expression")
    head, *arguments = form.children
    if head.text in OPERATIONS and len(arguments) == 2:
        left, right = arguments
        return OPERATIONS[head.text](evaluate(left, scope), evaluate(right, scope))
    if head.text == "let" and len(arguments) == 2:
        return evaluate_binding(*arguments, scope)
    if head.text == "if" and len(arguments) == 3:
        return evaluate_conditional(*arguments, scope)
    if head.text == "reduce":
        return evaluate_fold(arguments, scope)
    if head.text == "transduce" and arguments and arguments[0] == MAP_INC:
        return evaluate_fold(arguments[1:], scope, increment=1)
    raise ValueError("unsupported integer expression")


def evaluate_binding(bindings, body, scope):
    """Validate a single binding and evaluate it with lexical scope."""
    if bindings.production != "vector" or len(bindings.children) != 2:
        raise ValueError("expected one binding pair")
    name, initializer = bindings.children
    if name.text not in BINDING_NAMES:
        raise ValueError("expected local binding name")
    return evaluate(body, {**scope, name.text: evaluate(initializer, scope)})


def evaluate_conditional(predicate, then, otherwise, scope):
    """Validate both branches, even when only one contributes to the value."""
    if (predicate.production != "list" or len(predicate.children) != 2
            or predicate.children[0].text != "zero?"):
        raise ValueError("expected unary zero? predicate")
    condition = evaluate(predicate.children[1], scope)
    then_value = evaluate(then, scope)
    otherwise_value = evaluate(otherwise, scope)
    return then_value if condition == 0 else otherwise_value


def evaluate_fold(arguments, scope, increment=0):
    """Validate the fixed reducer and initializer before evaluating the input vector."""
    if len(arguments) != 3 or arguments[:2] != FOLD_PREFIX:
        raise ValueError("expected + reducer with zero initializer")
    vector = arguments[2]
    if vector.production != "vector":
        raise ValueError("expected integer vector")
    return sum(evaluate(item, scope) + increment for item in vector.children)


def alternatives(form):
    """Yield replacements in preorder, each removing a node or zeroing a terminal."""
    if form != ZERO:
        yield ZERO
    yield from form.children
    for index, child in enumerate(form.children):
        before = form.children[:index]
        after = form.children[index + 1:]
        if form.production == "vector":
            yield replace(form, children=(*before, *after))
        for alternative in alternatives(child):
            yield replace(form, children=(*before, alternative, *after))


def encode_form(form):
    """Serialize the reduced AST without embedding executable source in the corpus."""
    if form.production == "terminal":
        return int(form.text) if form.text[-1:].isdigit() else form.text
    children = [encode_form(child) for child in form.children]
    return {"vector": children} if form.production == "vector" else children


def signature(report):
    """Identify a value divergence or rejection with its stable diagnostic."""
    if report["result"] not in VALUE_DIVERGENCES:
        rejection = rejection_signature(report)
        if rejection is not None:
            return report["result"], rejection["engine"], rejection.get("stage"), rejection["diagnostic"]
        return None
    expected = report["case"]["expected_value"]
    return report["result"], report["native_value"] != expected, report["jvm_value"] != expected


def shrink(form, case, observe, max_attempts):
    """Greedily keep smaller valid forms with the original divergence signature."""
    original = observe(case)
    desired = signature(original)
    if desired is None:
        return {"status": "not-value-divergence", "attempts": 0, "original": original, "reduced": None,
                "reduced_form": None}

    current = original
    current_form = form
    attempts = 0
    seen = {form}
    candidates = alternatives(form)
    while attempts < max_attempts:
        candidate = next(candidates, None)
        if candidate is None:
            break
        if candidate in seen:
            continue
        seen.add(candidate)
        try:
            expected = evaluate(candidate, {})
        except ValueError:
            continue
        attempts += 1
        report = observe({"source": candidate.render(), "expected_value": expected})
        if signature(report) == desired:
            current = report
            current_form = candidate
            candidates = alternatives(candidate)
    rejection = rejection_signature(current)
    return {
        **({"known_rejection": rejection} if rejection is not None else {}),
        "status": "unchanged" if current is original else "reduced",
        "attempts": attempts,
        "original": original,
        "reduced": current,
        "reduced_form": encode_form(current_form),
    }


def main():
    """Replay exactly one case and emit one reduction report as JSON Lines."""
    parser = argparse.ArgumentParser(description=__doc__)
    add_semantic_arguments(parser, replay_only=True)
    add_engine_arguments(parser)
    add_native_mode(parser)
    parser.add_argument("--max-attempts", type=int, default=32)
    parser.add_argument("--family", choices=FAMILIES)
    args = parser.parse_args()
    if args.family and args.native_mode != "build":
        parser.error("--family exige --native-mode build")
    if args.timeout_ms <= 0 or args.max_attempts <= 0:
        parser.error("timeout-ms e max-attempts devem ser positivos")
    try:
        config = Config(seed=args.seed, max_depth=args.max_depth, max_nodes=args.max_nodes)
        (index,) = selected_indices(args)
        require_memory_limit()
        native, jvm = engine_commands(args, java_options=("-Xmx512m",))
    except ValueError as error:
        parser.error(str(error))

    version = args.semantic_version
    expression = generate_expression(config, index, version)
    commands = (native, jvm)
    origin = case_record(config, index, expression, version)

    def observe(case):
        if args.family:
            case = profile_record(case, args.family)
        return run_case(case, commands, args.timeout_ms, args.native_mode)

    report = shrink(expression.form, origin, observe, args.max_attempts)
    if args.family:
        report.update(origin=origin, core_profile=args.family, profile_version=PROFILE_VERSION)
    write_record(report)
    return int(report["status"] == "not-value-divergence")


if __name__ == "__main__":
    sys.exit(main())
