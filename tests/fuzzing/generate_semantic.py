"""Generate closed, replayable Clojure integer expressions and expected values."""

import argparse
from dataclasses import dataclass
import operator

from generate import Config, Form, Pcg32, write_record


DEFAULT_SEMANTIC_VERSION = 1
SEMANTIC_VERSIONS = (1, 2)
INDEX_LIMIT = 1 << 63
BINARY_OPERATIONS = (("+", operator.add), ("-", operator.sub))


def terminal(text):
    """Represent a symbol or literal as one syntax node."""
    return Form("terminal", text)


def call(name, *arguments):
    """Represent a call or special form with its head as a syntax node."""
    return Form("list", children=(terminal(name), *arguments))


@dataclass(frozen=True)
class Expression:
    """A generated integer expression, its value, and its syntax node count."""

    form: Form
    value: int
    nodes: int


class Generator:
    """Generate integer expressions using an explicit lexical environment."""

    def __init__(self, rng, version=DEFAULT_SEMANTIC_VERSION):
        self.rng = rng
        self.version = version

    def expression(self, depth, budget, scope):
        """Generate one expression with the root included in the budget."""
        choices = []
        if depth >= 1 and budget >= 4:
            choices.append(self.binary)
        if depth >= 2 and budget >= 6:
            choices.append(self.binding)
        if depth >= 2 and budget >= 7:
            choices.append(self.branch)
        if self.version == 2:
            if depth >= 1 and budget >= 5:
                choices.append(self.reduction)
            if depth >= 2 and budget >= 8:
                choices.append(self.transduction)
        choices.extend((self.atom, self.atom))
        return choices[self.rng.below(len(choices))](depth, budget, scope)

    def atom(self, _depth, _budget, scope):
        """Select a visible local or an integer in the interval [-9, 9]."""
        names = tuple(scope)
        choice = self.rng.below(len(names) + 1)
        if choice < len(names):
            name = names[choice]
            return Expression(terminal(name), scope[name], 1)
        value = self.rng.below(19) - 9
        return Expression(terminal(str(value)), value, 1)

    def binary(self, depth, budget, scope):
        """Apply an integer operator with two integer arguments."""
        symbol, operation = BINARY_OPERATIONS[self.rng.below(len(BINARY_OPERATIONS))]
        left = self.expression(depth - 1, budget - 3, scope)
        right = self.expression(depth - 1, budget - 2 - left.nodes, scope)
        return Expression(
            call(symbol, left.form, right.form),
            operation(left.value, right.value),
            2 + left.nodes + right.nodes,
        )

    def binding(self, depth, budget, scope):
        """Generate a single binding whose initializer sees the enclosing scope."""
        name = ("x", "y")[self.rng.below(2)]
        initializer = self.expression(depth - 2, budget - 5, scope)
        bindings = Form("vector", children=(terminal(name), initializer.form))
        body = self.expression(
            depth - 1, budget - 4 - initializer.nodes, {**scope, name: initializer.value},
        )
        return Expression(
            call("let", bindings, body.form), body.value, 4 + initializer.nodes + body.nodes,
        )

    def branch(self, depth, budget, scope):
        """Generate a Boolean predicate with two integer-valued branches."""
        predicate = self.expression(depth - 2, budget - 6, scope)
        then = self.expression(depth - 1, budget - 5 - predicate.nodes, scope)
        otherwise = self.expression(depth - 1, budget - 4 - predicate.nodes - then.nodes, scope)
        return Expression(
            call("if", call("zero?", predicate.form), then.form, otherwise.form),
            then.value if predicate.value == 0 else otherwise.value,
            4 + predicate.nodes + then.nodes + otherwise.nodes,
        )


    def vector_items(self, depth, budget, scope):
        """Generate at most eight items with a node reserved for each remaining item."""
        count = self.rng.below(min(8, budget) + 1) if depth >= 0 else 0
        for reserve in range(count - 1, -1, -1):
            item = self.expression(depth, budget - reserve, scope)
            yield item
            budget -= item.nodes

    def reduction(self, depth, budget, scope):
        """Generate reduction with a zero initializer and a vector of integers."""
        items = tuple(self.vector_items(depth - 2, budget - 5, scope))
        vector = Form("vector", children=tuple(item.form for item in items))
        return Expression(
            call("reduce", terminal("+"), terminal("0"), vector),
            sum(item.value for item in items),
            5 + sum(item.nodes for item in items),
        )

    def transduction(self, depth, budget, scope):
        """Map inc over a vector and reduce it to an integer with explicit initialization."""
        items = tuple(self.vector_items(depth - 2, budget - 8, scope))
        vector = Form("vector", children=tuple(item.form for item in items))
        return Expression(
            call("transduce", call("map", terminal("inc")), terminal("+"), terminal("0"), vector),
            sum(item.value + 1 for item in items),
            8 + sum(item.nodes for item in items),
        )


def generate_expression(config, index, version=DEFAULT_SEMANTIC_VERSION):
    """Derive an expression independently of the order of other cases."""
    return Generator(Pcg32(config.seed, index), version).expression(
        config.max_depth, config.max_nodes, {},
    )


def case_record(config, index, expression, version=DEFAULT_SEMANTIC_VERSION):
    """Attach replay parameters to an expression generated by this grammar."""
    return {
        "case_id": f"semantic-v{version}-d{config.max_depth}-n{config.max_nodes}"
                   f"-{config.seed}-{index}",
        "semantic_version": version,
        "seed": config.seed,
        "index": index,
        "max_depth": config.max_depth,
        "max_nodes": config.max_nodes,
        "source": expression.form.render(),
        "expected_value": expression.value,
    }


def selected_indices(args):
    """Validate corpus and replay indices before emitting any records."""
    if args.case is not None:
        if not 0 <= args.case < INDEX_LIMIT:
            raise ValueError("case index must be between 0 and 2^63-1")
        return (args.case,)
    if not 1 <= args.cases <= INDEX_LIMIT:
        raise ValueError("cases must be between 1 and 2^63")
    return range(args.cases)


def add_semantic_arguments(parser, replay_only=False):
    """Add the limits and replay selection shared with the semantic runner."""
    parser.add_argument(
        "--semantic-version", type=int, choices=SEMANTIC_VERSIONS, default=DEFAULT_SEMANTIC_VERSION,
    )
    parser.add_argument("--seed", type=int, default=Config.seed)
    parser.add_argument("--max-depth", type=int, default=Config.max_depth)
    parser.add_argument("--max-nodes", type=int, default=Config.max_nodes)
    if replay_only:
        parser.add_argument("--case", type=int, required=True)
    else:
        selection = parser.add_mutually_exclusive_group()
        selection.add_argument("--cases", type=int, default=1)
        selection.add_argument("--case", type=int)


def semantic_selection(args):
    """Validate the shared semantic bounds and case selection."""
    config = Config(seed=args.seed, max_depth=args.max_depth, max_nodes=args.max_nodes)
    return config, selected_indices(args)


def requested_records(args):
    """Validate the selection eagerly and generate each selected record lazily."""
    config, indices = semantic_selection(args)
    version = args.semantic_version
    return (
        case_record(config, index, generate_expression(config, index, version), version)
        for index in indices
    )


def main():
    """Write a corpus or one replayed semantic record to stdout."""
    parser = argparse.ArgumentParser(description=__doc__)
    add_semantic_arguments(parser)
    try:
        for record in requested_records(parser.parse_args()):
            write_record(record)
    except ValueError as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
