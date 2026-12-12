"""Generate bounded, replayable Clojure reader forms from a versioned grammar."""

import argparse
import json
import sys
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Tuple

GENERATOR_VERSION = 1
WORD_MASK = (1 << 32) - 1
STATE_MASK = (1 << 64) - 1
GRAMMAR_FILE = Path(__file__).with_name("grammar") / "reader-v1.json"
GRAMMAR = json.loads(GRAMMAR_FILE.read_text(encoding="utf-8"))


class Pcg32:
    """PCG-XSH-RR with an explicitly selected stream and 64-bit state."""

    def __init__(self, seed, stream):
        self.state = 0
        self.increment = ((stream << 1) | 1) & STATE_MASK
        self.next()
        self.state = (self.state + seed) & STATE_MASK
        self.next()

    def next(self):
        """Advance the state and return the next unsigned 32-bit word."""
        old = self.state
        self.state = (old * 6364136223846793005 + self.increment) & STATE_MASK
        bits = (((old >> 18) ^ old) >> 27) & WORD_MASK
        rotation = old >> 59
        return ((bits >> rotation) | (bits << ((-rotation) & 31))) & WORD_MASK

    def below(self, bound):
        """Sample the half-open interval [0, bound) without modulo bias."""
        threshold = (1 << 32) % bound
        while True:
            value = self.next()
            if value >= threshold:
                return value % bound


@dataclass(frozen=True)
class Config:
    """Reproduction parameters shared by every case of one corpus."""

    seed: int = 42
    max_depth: int = 4
    max_nodes: int = 64
    max_collection_size: int = 8

    def __post_init__(self):
        if not 0 <= self.seed <= STATE_MASK:
            raise ValueError("seed must be an unsigned 64-bit integer")
        if not 0 <= self.max_depth <= 32:
            raise ValueError("max-depth must be between 0 and 32")
        if not 1 <= self.max_nodes <= 4096:
            raise ValueError("max-nodes must be between 1 and 4096")
        if not 0 <= self.max_collection_size <= 64:
            raise ValueError("max-collection-size must be between 0 and 64")


@dataclass(frozen=True)
class Form:
    """A terminal or a collection of child forms in grammar order."""

    production: str
    text: str = ""
    children: Tuple["Form", ...] = ()

    def render(self):
        """Render the AST as a single Clojure form."""
        if self.production == "terminal":
            return self.text
        production = GRAMMAR["collections"][self.production]
        contents = " ".join(child.render() for child in self.children)
        return f'{production["open"]}{contents}{production["close"]}'


@dataclass(frozen=True)
class Case:
    """One indexed grammar derivation and its portable replay record."""

    config: Config
    index: int
    form: Form

    @property
    def source(self):
        return self.form.render()

    def record(self):
        config = self.config
        limits = f"d{config.max_depth}-n{config.max_nodes}-w{config.max_collection_size}"
        return {
            "case_id": f"g{GRAMMAR['version']}-v{GENERATOR_VERSION}-{limits}-{config.seed}-{self.index}",
            "generator_version": GENERATOR_VERSION,
            "grammar_version": GRAMMAR["version"],
            "index": self.index,
            **asdict(config),
            "source": self.source,
        }


def generate_form(rng, config, depth, budget):
    """Generate a form and return the number of AST nodes it consumes."""
    if depth == 0 or budget == 1 or rng.below(3) == 0:
        terminals = GRAMMAR["terminals"]
        return Form("terminal", terminals[rng.below(len(terminals))]), 1
    productions = tuple(GRAMMAR["collections"])
    production = productions[rng.below(len(productions))]
    entry = GRAMMAR["collections"][production]["entry"]
    minimum = 2 if entry == "key-form" else 1
    max_entries = min(config.max_collection_size, (budget - 1) // minimum)
    count = rng.below(max_entries + 1)
    used = 1
    children = []
    for index in range(count):
        if entry != "form":
            children.append(Form("terminal", f":k{index}"))
            used += 1
        if entry != "key":
            reserve = (count - index - 1) * minimum
            child, size = generate_form(rng, config, depth - 1, budget - used - reserve)
            children.append(child)
            used += size
    return Form(production, children=tuple(children)), used


def generate_case(config, index):
    """Generate a case independently of every other index."""
    if not 0 <= index < (1 << 63):
        raise ValueError("case index must be between 0 and 2^63-1")
    rng = Pcg32(config.seed, index)
    form, _ = generate_form(rng, config, config.max_depth, config.max_nodes)
    return Case(config, index, form)


def main():
    """Write one JSON Lines record per requested case."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, default=Config.seed)
    parser.add_argument("--max-depth", type=int, default=Config.max_depth)
    parser.add_argument("--max-nodes", type=int, default=Config.max_nodes)
    parser.add_argument("--max-collection-size", type=int, default=Config.max_collection_size)
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("--cases", type=int, default=1)
    selection.add_argument("--case", type=int)
    args = parser.parse_args()
    try:
        config = Config(args.seed, args.max_depth, args.max_nodes, args.max_collection_size)
        if not 1 <= args.cases <= (1 << 63):
            raise ValueError("cases must be between 1 and 2^63")
        indexes = [args.case] if args.case is not None else range(args.cases)
        for index in indexes:
            line = json.dumps(generate_case(config, index).record(), sort_keys=True)
            sys.stdout.buffer.write(line.encode("ascii") + b"\n")
    except ValueError as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
