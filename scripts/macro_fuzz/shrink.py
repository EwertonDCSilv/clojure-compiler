"""Greedy shrinking of a divergent expression (#1202).

`candidates` lists the one-step reductions of a tree, smallest first: a
compound form replaced by one of its compound items or operands or by
`0`/`nil`, an item removed from a list after its head, and the same reductions
applied inside each item. A list's head is never a replacement, so a macro
call does not shrink to the bare macro name.
`shrink` keeps the first candidate that still diverges and starts again, until
no candidate diverges or the run budget is spent, so the result is a local
minimum: every one-step reduction of it agrees between the engines.
"""

from __future__ import annotations

from typing import Callable, Iterator

from grammar import Form, Tree, size

LEAVES = ("0", "nil")
"""The atoms a compound form may shrink to."""


def candidates(tree: Tree) -> Iterator[Tree]:
    """The one-step reductions of `tree`, from the smallest replacement."""
    if isinstance(tree, str):
        return
    yield from LEAVES
    operands = tree.items[1:] if tree.kind == "list" else tree.items
    yield from (item for item in operands if not isinstance(item, str) or item not in LEAVES)
    if tree.kind == "list":
        for index in range(len(tree.items) - 1, 0, -1):
            yield Form(tree.kind, tree.items[:index] + tree.items[index + 1:])
    for index, item in enumerate(tree.items):
        for reduced in candidates(item):
            yield tree.replace(index, reduced)


def shrink(tree: Tree, diverges: Callable[[Tree], bool], budget: int = 40) -> tuple[Tree, int]:
    """A smaller tree that still `diverges`, and the number of checks spent.

    Only candidates smaller than the current tree are tried, so the loop ends;
    `budget` bounds the engine runs, each of which builds and runs a program.
    """
    spent = 0
    current = tree
    improved = True
    while improved and spent < budget:
        improved = False
        for candidate in candidates(current):
            if size(candidate) >= size(current):
                continue
            if spent >= budget:
                break
            spent += 1
            if diverges(candidate):
                current, improved = candidate, True
                break
    return current, spent
