"""Generate closed, replayable Clojure integer expressions and expected values."""

import argparse
from dataclasses import dataclass
import operator

from generate import Config, Form, Pcg32, write_record


SEMANTIC_VERSION = 1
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

    def __init__(self, rng):
        self.rng = rng

    def expression(self, depth, budget, scope):
        """Generate one expression with the root included in the budget."""
        choices = []
        if depth >= 1 and budget >= 4:
            choices.append(self.binary)
        if depth >= 2 and budget >= 6:
            choices.append(self.binding)
        if depth >= 2 and budget >= 7:
            choices.append(self.branch)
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


def generate_record(config, index):
    """Derive a semantic case independently of the order of other cases."""
    expression = Generator(Pcg32(config.seed, index)).expression(
        config.max_depth, config.max_nodes, {},
    )
    return {
        "case_id": f"semantic-v{SEMANTIC_VERSION}-d{config.max_depth}-n{config.max_nodes}"
                   f"-{config.seed}-{index}",
        "semantic_version": SEMANTIC_VERSION,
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


def add_semantic_arguments(parser):
    """Add the limits and replay selection shared with the semantic runner."""
    parser.add_argument("--seed", type=int, default=Config.seed)
    parser.add_argument("--max-depth", type=int, default=Config.max_depth)
    parser.add_argument("--max-nodes", type=int, default=Config.max_nodes)
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("--cases", type=int, default=1)
    selection.add_argument("--case", type=int)


def requested_records(args):
    """Validate the selection eagerly and generate each selected record lazily."""
    config = Config(seed=args.seed, max_depth=args.max_depth, max_nodes=args.max_nodes)
    indices = selected_indices(args)
    return (generate_record(config, index) for index in indices)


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
