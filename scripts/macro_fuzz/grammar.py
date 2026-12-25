"""Grammar of core-macro uses for the macroexpansion differential fuzzer (#1202).

A generated form is a tree: an atom is a `str`, a compound form is a `Form`
with a `kind` (`list`, `vector` or `map`) and its items. `render` prints a tree
as Clojure source. `Generator` draws trees from a seeded `random.Random`, so a
case seed always yields the same program on every machine.

Each expression nests core macros (`let` with destructuring, `if-let`,
`when-let`, `cond`, `condp`, `case`, `->`, `->>`, `cond->`, `some->`, `and`,
`or`, `loop`, `letfn`, `dotimes`, `for`, `doseq`) over integers, booleans,
vectors and maps. Every value it computes is finite and printable, and no
form depends on host identity, randomness or timing, so the JVM, the compiled
program and the bootstrap interpreter must agree on its printed result.
"""

from __future__ import annotations

from dataclasses import dataclass
import random
from typing import Callable, Union

Tree = Union[str, "Form"]

CASE_CONSTANTS = ["0", "1", "2", "-1", ":a", ":b", '"s"', "nil", "true", "x", "(7 8)", "[3]"]
"""Distinct constants a `case` clause may test (a list tests each of its
members, none repeated elsewhere), several of them colliding by hash."""

CASE_SUBJECTS = ["0", "1", ":a", '"s"', "nil", "'x", "'(1 2)", "[3]"]
"""Non-integer values a `case` dispatches on, quoted where needed."""

LOCAL_NAMES = ["a", "b", "c", "d"]
"""Names a generated binding may introduce."""


@dataclass(frozen=True)
class Form:
    """A compound form: `kind` is `list`, `vector` or `map`."""

    kind: str
    items: tuple

    def replace(self, index: int, item: Tree) -> "Form":
        """A copy of this form with item `index` replaced by `item`."""
        items = list(self.items)
        items[index] = item
        return Form(self.kind, tuple(items))


def lst(*items: Tree) -> Form:
    """A list form of `items`."""
    return Form("list", tuple(items))


def vec(*items: Tree) -> Form:
    """A vector form of `items`."""
    return Form("vector", tuple(items))


def hmap(*items: Tree) -> Form:
    """A map form of the alternating keys and values `items`."""
    return Form("map", tuple(items))


DELIMITERS = {"list": ("(", ")"), "vector": ("[", "]"), "map": ("{", "}")}


def render(tree: Tree) -> str:
    """The Clojure source text of `tree`."""
    if isinstance(tree, str):
        return tree
    opening, closing = DELIMITERS[tree.kind]
    return opening + " ".join(render(item) for item in tree.items) + closing


def size(tree: Tree) -> int:
    """The number of nodes of `tree`, which shrinking reduces."""
    if isinstance(tree, str):
        return 1
    return 1 + sum(size(item) for item in tree.items)


class Generator:
    """Draws expression trees from `rng` up to `max_depth` nested macros."""

    def __init__(self, rng: random.Random, max_depth: int = 4):
        self.rng = rng
        self.max_depth = max_depth

    def expression(self) -> Tree:
        """One top-level expression of any generated type."""
        kind = self.rng.choice([self.integer, self.integer, self.vector, self.test])
        return kind(0, ())

    def _local(self, env: tuple) -> str:
        """A fresh local name, distinct from the names in `env` when possible."""
        free = [name for name in LOCAL_NAMES if name not in env]
        return self.rng.choice(free or LOCAL_NAMES)

    def _pick(self, depth: int, rules: list[Callable[[int, tuple], Tree]],
              leaf: Callable[[tuple], Tree], env: tuple) -> Tree:
        """A leaf past the depth limit or with some chance below the top, else
        one rule, so every top-level expression uses a macro."""
        if depth >= self.max_depth or (depth > 0 and self.rng.random() < 0.25):
            return leaf(env)
        return self.rng.choice(rules)(depth + 1, env)

    def int_leaf(self, env: tuple) -> str:
        """An integer literal or a bound local."""
        if env and self.rng.random() < 0.5:
            return self.rng.choice(env)
        return str(self.rng.randint(-3, 9))

    def integer(self, depth: int, env: tuple) -> Tree:
        """An expression whose value is an integer."""
        rules = [self.arith, self.if_int, self.let_int, self.cond_int, self.case_int,
                 self.thread_first, self.thread_last, self.cond_thread, self.some_thread,
                 self.if_let_int, self.condp_int, self.destructure_vector,
                 self.destructure_map, self.loop_sum, self.letfn_call, self.dotimes_sum,
                 self.doseq_sum, self.count_for]
        return self._pick(depth, rules, self.int_leaf, env)

    def test(self, depth: int, env: tuple) -> Tree:
        """An expression whose value is a boolean or nil."""
        rules = [
            lambda d, e: lst(self.rng.choice(["<", "=", "<="]), self.integer(d, e), self.integer(d, e)),
            lambda d, e: lst(self.rng.choice(["even?", "odd?", "pos?", "zero?"]), self.integer(d, e)),
            lambda d, e: lst("and", self.test(d, e), self.test(d, e)),
            lambda d, e: lst("or", self.test(d, e), self.test(d, e)),
            lambda d, e: lst("not", self.test(d, e)),
        ]
        return self._pick(depth, rules, lambda env: self.rng.choice(["true", "false", "nil"]), env)

    def vector(self, depth: int, env: tuple) -> Tree:
        """An expression whose value is a vector of integers."""
        rules = [
            lambda d, e: vec(*(self.integer(d, e) for _ in range(self.rng.randint(0, 3)))),
            lambda d, e: lst("mapv", self.rng.choice(["inc", "dec", "-"]), self.vector(d, e)),
            lambda d, e: lst("vec", self.for_form(d, e)),
            lambda d, e: lst("into", vec(), lst("map", "inc", self.vector(d, e))),
        ]
        return self._pick(depth, rules, lambda env: vec(self.int_leaf(env), self.int_leaf(env)), env)

    def small(self, depth: int, env: tuple) -> Tree:
        """An integer bounded to 0..5, so loops stay short."""
        return lst("mod", self.integer(depth, env), "6")

    def arith(self, depth: int, env: tuple) -> Tree:
        """`+`, `-`, `*`, `max` or `min` of two integers."""
        operator = self.rng.choice(["+", "-", "*", "max", "min"])
        return lst(operator, self.integer(depth, env), self.integer(depth, env))

    def if_int(self, depth: int, env: tuple) -> Tree:
        """`if`, `when` or `if-not` over integers."""
        head = self.rng.choice(["if", "if-not", "when"])
        branches = [self.integer(depth, env)]
        if head != "when":
            branches.append(self.integer(depth, env))
        return lst(head, self.test(depth, env), *branches)

    def let_int(self, depth: int, env: tuple) -> Tree:
        """A `let` binding one or two locals around an integer body."""
        first = self._local(env)
        bindings = [first, self.integer(depth, env)]
        inner = env + (first,)
        if self.rng.random() < 0.5:
            second = self._local(inner)
            bindings += [second, self.integer(depth, inner)]
            inner += (second,)
        return lst("let", vec(*bindings), self.integer(depth, inner))

    def cond_int(self, depth: int, env: tuple) -> Tree:
        """A `cond` with one or two tests and an `:else` clause."""
        clauses = []
        for _ in range(self.rng.randint(1, 2)):
            clauses += [self.test(depth, env), self.integer(depth, env)]
        return lst("cond", *clauses, ":else", self.integer(depth, env))

    def case_int(self, depth: int, env: tuple) -> Tree:
        """A `case` over a mixed value with distinct constants and a default."""
        constants = self.rng.sample(CASE_CONSTANTS, self.rng.randint(1, 4))
        clauses = []
        for constant in constants:
            clauses += [constant, self.integer(depth, env)]
        subject = self.rng.choice([self.integer(depth, env), self.rng.choice(CASE_SUBJECTS)])
        return lst("case", subject, *clauses, self.integer(depth, env))

    def thread_first(self, depth: int, env: tuple) -> Tree:
        """`->` through two arithmetic steps."""
        return lst("->", self.integer(depth, env), lst("+", self.int_leaf(env)),
                   lst("*", self.int_leaf(env)))

    def thread_last(self, depth: int, env: tuple) -> Tree:
        """`->>` reducing a vector."""
        return lst("->>", self.vector(depth, env), lst("map", "inc"), lst("reduce", "+", "0"))

    def cond_thread(self, depth: int, env: tuple) -> Tree:
        """`cond->` with one or two guarded steps."""
        steps = []
        for _ in range(self.rng.randint(1, 2)):
            steps += [self.test(depth, env), lst(self.rng.choice(["+", "-", "*"]), self.int_leaf(env))]
        return lst("cond->", self.integer(depth, env), *steps)

    def some_thread(self, depth: int, env: tuple) -> Tree:
        """`some->` over a map lookup, defaulted with `or`."""
        lookup = lst("some->", hmap(":k", self.integer(depth, env)), self.rng.choice([":k", ":z"]), "inc")
        return lst("or", lookup, self.int_leaf(env))

    def if_let_int(self, depth: int, env: tuple) -> Tree:
        """`if-let`, `when-let` or `if-some` over a map lookup."""
        head = self.rng.choice(["if-let", "when-let", "if-some"])
        name = self._local(env)
        binding = vec(name, lst("get", hmap(":k", self.integer(depth, env)), self.rng.choice([":k", ":z"])))
        body = [self.integer(depth, env + (name,))]
        if head != "when-let":
            body.append(self.integer(depth, env))
        return lst("or", lst(head, binding, *body), "0")

    def condp_int(self, depth: int, env: tuple) -> Tree:
        """`condp =` over small integers with a default."""
        clauses = []
        for value in self.rng.sample(["0", "1", "2", "3"], 2):
            clauses += [value, self.integer(depth, env)]
        return lst("condp", "=", self.small(depth, env), *clauses, self.integer(depth, env))

    def destructure_vector(self, depth: int, env: tuple) -> Tree:
        """Sequential destructuring with `& rest` and `:as`."""
        first, rest = self._local(env), "r"
        pattern = vec(first, "&", rest, ":as", "all")
        body = lst("+", lst("or", first, "0"), lst("count", rest), lst("count", "all"))
        return lst("let", vec(pattern, self.vector(depth, env)), body)

    def destructure_map(self, depth: int, env: tuple) -> Tree:
        """Associative destructuring with `:keys`, `:or` and `:as`."""
        pattern = hmap(":keys", vec("p", "q"), ":or", hmap("q", self.int_leaf(env)), ":as", "m")
        source = hmap(":p", self.integer(depth, env))
        return lst("let", vec(pattern, source), lst("+", "p", "q", lst("count", "m")))

    def loop_sum(self, depth: int, env: tuple) -> Tree:
        """A `loop`/`recur` summing the integers below a small bound."""
        bound = self.small(depth, env)
        step = lst("recur", lst("inc", "i"), lst("+", "acc", "i"))
        return lst("loop", vec("i", "0", "acc", "0"), lst("if", lst("<", "i", bound), step, "acc"))

    def letfn_call(self, depth: int, env: tuple) -> Tree:
        """`letfn` with two functions, one calling the other."""
        helper = lst("g", vec("x"), lst("*", "x", "2"))
        caller = lst("f", vec("x"), lst("+", lst("g", "x"), self.int_leaf(env)))
        return lst("letfn", vec(caller, helper), lst("f", self.integer(depth, env)))

    def dotimes_sum(self, depth: int, env: tuple) -> Tree:
        """`dotimes` accumulating into an atom."""
        body = lst("swap!", "acc", "+", "i")
        return lst("let", vec("acc", lst("atom", "0")),
                   lst("dotimes", vec("i", self.small(depth, env)), body), lst("deref", "acc"))

    def doseq_sum(self, depth: int, env: tuple) -> Tree:
        """`doseq` with a `:when` filter accumulating into an atom."""
        body = lst("swap!", "acc", "+", "x")
        return lst("let", vec("acc", lst("atom", "0")),
                   lst("doseq", vec("x", self.vector(depth, env), ":when", lst("odd?", "x")), body),
                   lst("deref", "acc"))

    def for_form(self, depth: int, env: tuple) -> Tree:
        """A `for` with `:let` and `:when` over a small range."""
        bindings = vec("x", lst("range", self.small(depth, env)), ":let", vec("y", lst("*", "x", "x")),
                       ":when", lst(self.rng.choice(["even?", "odd?"]), "x"))
        return lst("for", bindings, lst("+", "x", "y"))

    def count_for(self, depth: int, env: tuple) -> Tree:
        """The count of a `for`."""
        return lst("count", self.for_form(depth, env))


def program(expressions: list[Tree]) -> str:
    """A program that prints `id result` for each expression, `:throws` when it
    throws, so one failing expression does not hide the others."""
    lines = [
        "(defn fuzz-show",
        '  "The printed value of calling `f`, or :throws."',
        "  [f]",
        "  (try (pr-str (f)) (catch Exception _ \":throws\")))",
    ]
    for index, expression in enumerate(expressions):
        lines.append(f"(println {index} (fuzz-show (fn [] {render(expression)})))")
    return "\n".join(lines) + "\n"
