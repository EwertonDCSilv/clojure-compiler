"""Select an ordered semantic corpus that prioritizes unseen grammar coverage."""

import argparse
from dataclasses import dataclass

from generate import write_record
from generate_semantic import add_semantic_arguments, generate_expression, semantic_selection
from semantic_coverage import walk


MAX_POOL = 4096


@dataclass(frozen=True)
class Candidate:
    """Coverage contributed by one independently replayable case."""

    index: int
    productions: frozenset
    pairs: frozenset


def candidate_for(config, index, version):
    """Regenerate one case and collect its distinct grammar features."""
    edges = tuple(walk(generate_expression(config, index, version).form))
    return Candidate(
        index,
        frozenset(child for _, child in edges),
        frozenset((parent, child) for parent, child in edges if parent is not None),
    )


def summarize(candidates):
    """Count distinct productions and pairs in a schedule."""
    productions = set()
    pairs = set()
    for candidate in candidates:
        productions.update(candidate.productions)
        pairs.update(candidate.pairs)
    return {"productions": len(productions), "pairs": len(pairs)}


def prioritize(candidates, budget):
    """Select maximum new pair counts, then new production counts, then lower indexes."""
    remaining = {case.index: case for case in candidates}
    productions, pairs = set(), set()
    selected = []

    def score(case):
        return len(case.pairs - pairs), len(case.productions - productions), -case.index

    while len(selected) < budget:
        best = max(remaining.values(), key=score)
        if score(best)[:2] == (0, 0):
            selected.extend(sorted(remaining)[:budget - len(selected)])
            break
        selected.append(best.index)
        productions.update(best.productions)
        pairs.update(best.pairs)
        del remaining[best.index]
    return selected


def guided_inputs(args):
    """Validate a bounded pool and return its candidate coverage and execution order."""
    if args.case is not None:
        raise ValueError("--guided-pool não pode ser combinado com --case")
    if not 1 <= args.cases <= args.guided_pool <= MAX_POOL:
        raise ValueError(f"require 1 <= cases <= guided-pool <= {MAX_POOL}")
    config, _ = semantic_selection(args)
    pool = [candidate_for(config, index, args.semantic_version) for index in range(args.guided_pool)]
    return config, pool, prioritize(pool, args.cases)


def main():
    """Emit one deterministic schedule and compare it with the same-size prefix."""
    parser = argparse.ArgumentParser(description=__doc__)
    add_semantic_arguments(parser)
    parser.add_argument("--guided-pool", type=int, required=True)
    args = parser.parse_args()
    try:
        config, pool, indices = guided_inputs(args)
    except ValueError as error:
        parser.error(str(error))
    write_record({
        "selection_version": 1,
        "seed": config.seed,
        "max_depth": config.max_depth,
        "max_nodes": config.max_nodes,
        "semantic_version": args.semantic_version,
        "pool_size": args.guided_pool,
        "indices": indices,
        "guided": summarize(pool[index] for index in indices),
        "prefix": summarize(pool[:args.cases]),
    })


if __name__ == "__main__":
    main()
