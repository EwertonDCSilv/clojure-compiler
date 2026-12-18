"""Measure production and parent-child coverage of deterministic integer expressions."""

import argparse
from itertools import product

from generate import write_record
from generate_semantic import add_semantic_arguments, generate_expression, semantic_selection


LEAVES = ("literal", "local")
COMPOSITES = {
    1: ("+", "-", "let", "if"),
    2: ("+", "-", "let", "if", "reduce", "transduce"),
}


def expression_parts(form):
    """Return the production and its nested expressions, bypassing syntax wrappers."""
    if form.production == "terminal":
        return ("local" if form.text in {"x", "y"} else "literal"), ()
    head, *arguments = form.children
    name = head.text
    if name == "let":
        bindings, body = arguments
        return name, (bindings.children[1], body)
    if name == "if":
        predicate, then, otherwise = arguments
        return name, (predicate.children[1], then, otherwise)
    if name in {"reduce", "transduce"}:
        return name, arguments[-1].children
    return name, arguments


def walk(form, parent=None):
    """Yield every expression and the production of its nearest expression parent."""
    production, children = expression_parts(form)
    yield parent, production
    for child in children:
        yield from walk(child, production)


def observe(row, index):
    """Count another occurrence and retain the first example's case index."""
    row["occurrences"] += 1
    if row["first_index"] is None:
        row["first_index"] = index


def measure(cases, version):
    """Stream indexed ASTs and report every production and pair in the grammar."""
    composites = COMPOSITES[version]
    names = sorted((*LEAVES, *composites))
    productions = {
        name: {"production": name, "occurrences": 0, "first_index": None} for name in names
    }
    pairs = {
        (parent, child): {"parent": parent, "child": child, "occurrences": 0, "first_index": None}
        for parent, child in product(sorted(composites), names)
    }
    case_count = 0
    for index, form in cases:
        case_count += 1
        for parent, name in walk(form):
            observe(productions[name], index)
            if parent is not None:
                observe(pairs[parent, name], index)
    return {"case_count": case_count, "productions": list(productions.values()), "pairs": list(pairs.values())}


def main():
    """Emit one report for an indexed corpus without launching either runtime."""
    parser = argparse.ArgumentParser(description=__doc__)
    add_semantic_arguments(parser)
    args = parser.parse_args()
    try:
        config, indices = semantic_selection(args)
    except ValueError as error:
        parser.error(str(error))
    version = args.semantic_version
    cases = ((index, generate_expression(config, index, version).form) for index in indices)
    write_record({
        **measure(cases, version),
        "semantic_version": version,
        "seed": config.seed,
        "max_depth": config.max_depth,
        "max_nodes": config.max_nodes,
        "first_index": indices[0],
    })


if __name__ == "__main__":
    main()
