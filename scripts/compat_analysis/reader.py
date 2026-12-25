"""A position-preserving Clojure reader for static compatibility analysis.

The reader turns `.clj`/`.cljc` text into `Node` trees. It keeps the source
span of every node so that later passes can report `file:line:col` and replace
a top-level form in place. Reader conditionals are resolved for one feature set
(`{"clj"}` by default), as the JVM reader does with `:read-cond :allow`.

It is not a validating reader: it accepts every form the Clojure reader
accepts that this analysis needs, and it records reader features (regex,
ratios, tagged literals, `^[...]` param tags) instead of interpreting them.
"""

from __future__ import annotations

from dataclasses import dataclass, field
import re
from typing import Iterator, Optional

WHITESPACE = " \t\r\n,"
DELIMITERS = WHITESPACE + "()[]{}\";@^`~\\"
NUMBER_RE = re.compile(
    r"[+-]?(0[xX][0-9a-fA-F]+N?|[0-9]+[rR][0-9a-zA-Z]+|[0-9]+/[0-9]+"
    r"|[0-9]+(\.[0-9]*)?([eE][+-]?[0-9]+)?[NM]?)$"
)
MACRO_WRAPPERS = {
    "'": "quote",
    "`": "syntax-quote",
    "@": "clojure.core/deref",
    "~": "unquote",
    "~@": "unquote-splicing",
}


class ReadError(ValueError):
    """Malformed source; `line` and `col` locate the offending character."""

    def __init__(self, message: str, line: int, col: int):
        super().__init__(f"{message} at {line}:{col}")
        self.line = line
        self.col = col


@dataclass
class Node:
    """One read form.

    `kind` is one of list, vector, map, set, symbol, keyword, string, number,
    char, regex, nil, bool, tagged. `value` holds the token text for atoms and
    the tag for `tagged`. `items` holds children (a map stores keys and values
    alternately). `start`/`end` are character offsets of the whole form,
    including any reader prefix such as `#?` or `'`. `meta` is the `^...` form,
    and `features` lists reader features used directly by this node.
    """

    kind: str
    start: int
    end: int
    line: int
    col: int
    value: str = ""
    items: list["Node"] = field(default_factory=list)
    meta: Optional["Node"] = None
    features: list[str] = field(default_factory=list)

    def is_symbol(self, name: Optional[str] = None) -> bool:
        """True for a symbol, optionally with exactly `name`."""
        return self.kind == "symbol" and (name is None or self.value == name)

    def head(self) -> Optional["Node"]:
        """First element of a non-empty list, else None."""
        return self.items[0] if self.kind == "list" and self.items else None

    def head_name(self) -> Optional[str]:
        """Symbol text in head position of a list, else None."""
        head = self.head()
        return head.value if head is not None and head.kind == "symbol" else None


def symbol_parts(text: str) -> tuple[Optional[str], str]:
    """Split `ns/name` into `(ns, name)`; `/` and `clojure.core//` keep their name."""
    if text == "/" or "/" not in text[1:]:
        return None, text
    ns, _, name = text.partition("/")
    return (ns, name) if name else (None, text)


class Reader:
    """Reads every top-level form of one source text."""

    def __init__(self, text: str, features: frozenset[str] = frozenset({"clj"})):
        self.text = text
        self.pos = 0
        self.features = features
        self.line_starts = [0] + [m.end() for m in re.finditer("\n", text)]

    def location(self, offset: int) -> tuple[int, int]:
        """1-based `(line, col)` of a character offset."""
        lo, hi = 0, len(self.line_starts) - 1
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if self.line_starts[mid] <= offset:
                lo = mid
            else:
                hi = mid - 1
        return lo + 1, offset - self.line_starts[lo] + 1

    def error(self, message: str, offset: Optional[int] = None) -> ReadError:
        """A ReadError located at `offset` (default: current position)."""
        line, col = self.location(self.pos if offset is None else offset)
        return ReadError(message, line, col)

    def node(self, kind: str, start: int, **kw) -> Node:
        """A node spanning `start` to the current position."""
        line, col = self.location(start)
        return Node(kind, start, self.pos, line, col, **kw)

    def forms(self) -> Iterator[Node]:
        """Yield each top-level form, skipping comments and discarded forms."""
        while True:
            for form in self.read_next(top=True):
                yield form
            if self.at_eof():
                return

    def at_eof(self) -> bool:
        """Skip whitespace and comments; True when no characters remain."""
        self.skip_ignored()
        return self.pos >= len(self.text)

    def skip_ignored(self) -> None:
        """Advance past whitespace and `;` comments."""
        text = self.text
        while self.pos < len(text):
            ch = text[self.pos]
            if ch in WHITESPACE:
                self.pos += 1
            elif ch == ";":
                newline = text.find("\n", self.pos)
                self.pos = len(text) if newline < 0 else newline + 1
            else:
                return

    def read_next(self, top: bool = False) -> list[Node]:
        """Read one syntactic element.

        Returns zero forms (a discard or a non-matching reader conditional),
        one form, or several (a `#?@` splice).
        """
        if self.at_eof():
            return []
        ch = self.text[self.pos]
        if ch == "#":
            return self.read_dispatch()
        return [self.read_plain(ch)]

    def read_form(self, context: str) -> Node:
        """Read exactly one form, skipping discards; error on EOF or splice."""
        while True:
            if self.at_eof():
                raise self.error(f"EOF while reading {context}")
            if self.text[self.pos] in ")]}":
                raise self.error(f"unexpected {self.text[self.pos]} in {context}")
            forms = self.read_next()
            if len(forms) == 1:
                return forms[0]
            if len(forms) > 1:
                raise self.error(f"splice not allowed in {context}")

    def read_plain(self, ch: str) -> Node:
        """Read a form that does not start with `#`."""
        start = self.pos
        if ch in "([{":
            return self.read_collection(start, {"(": "list", "[": "vector", "{": "map"}[ch])
        if ch in ")]}":
            raise self.error(f"unmatched {ch}")
        if ch == '"':
            return self.node("string", start, value=self.read_string_body())
        if ch == "\\":
            return self.read_char(start)
        if ch == "^":
            return self.read_meta(start)
        if ch in "'`@~":
            return self.read_wrapper(start, ch)
        return self.read_token(start)

    def read_collection(self, start: int, kind: str, open_len: int = 1) -> Node:
        """Read items until the matching closer."""
        closer = {"list": ")", "vector": "]", "map": "}", "set": "}"}[kind]
        self.pos += open_len
        items: list[Node] = []
        while True:
            if self.at_eof():
                raise self.error(f"EOF in {kind} started", start)
            if self.text[self.pos] == closer:
                self.pos += 1
                return self.node(kind, start, items=items)
            if self.text[self.pos] in ")]}":
                raise self.error(f"mismatched {self.text[self.pos]}")
            items.extend(self.read_next())

    def read_string_body(self) -> str:
        """Read a string or regex body after its opening quote; return raw text."""
        self.pos += 1
        begin = self.pos
        text = self.text
        while self.pos < len(text):
            ch = text[self.pos]
            if ch == "\\":
                self.pos += 2
            elif ch == '"':
                self.pos += 1
                return text[begin:self.pos - 1]
            else:
                self.pos += 1
        raise self.error("EOF in string", begin - 1)

    def read_char(self, start: int) -> Node:
        """Read a character literal such as `\\a`, `\\newline` or `\\u0041`."""
        self.pos += 2
        while self.pos < len(self.text) and self.text[self.pos] not in DELIMITERS:
            self.pos += 1
        return self.node("char", start, value=self.text[start:self.pos])

    def read_meta(self, start: int) -> Node:
        """Read `^meta form`, attaching the metadata form to the target."""
        self.pos += 1
        meta = self.read_form("metadata")
        target = self.read_form("metadata target")
        feature = "param-tags" if meta.kind == "vector" else None
        target.meta = meta
        target.start = start
        target.line, target.col = self.location(start)
        if feature:
            target.features.append(feature)
        return target

    def read_wrapper(self, start: int, ch: str) -> Node:
        """Read `'x`, `` `x ``, `@x`, `~x` and `~@x` as `(head x)` lists."""
        prefix = "~@" if self.text.startswith("~@", self.pos) else ch
        self.pos += len(prefix)
        target = self.read_form(f"{prefix} form")
        line, col = self.location(start)
        head = Node("symbol", start, start + len(prefix), line, col, value=MACRO_WRAPPERS[prefix])
        return self.node("list", start, items=[head, target])

    def read_token(self, start: int) -> Node:
        """Read a symbol, keyword, number, nil or boolean token."""
        while self.pos < len(self.text) and self.text[self.pos] not in DELIMITERS:
            self.pos += 1
        token = self.text[start:self.pos]
        if not token:
            raise self.error("empty token")
        return self.classify_token(start, token)

    def classify_token(self, start: int, token: str) -> Node:
        """Turn token text into a typed node."""
        if token == "nil":
            return self.node("nil", start, value=token)
        if token in ("true", "false"):
            return self.node("bool", start, value=token)
        if token[0] == ":":
            return self.node("keyword", start, value=token)
        if NUMBER_RE.match(token):
            node = self.node("number", start, value=token)
            node.features.extend(number_features(token))
            return node
        return self.node("symbol", start, value=token)

    def read_dispatch(self) -> list[Node]:
        """Read a `#` dispatch form."""
        start = self.pos
        nxt = self.text[self.pos + 1:self.pos + 2]
        if nxt == "_":
            self.pos += 2
            self.read_form("#_ discard")
            return []
        if nxt == "?":
            return self.read_conditional(start)
        if nxt == "{":
            return [self.read_collection(start, "set", open_len=2)]
        if nxt == "(":
            return [self.read_anon_fn(start)]
        if nxt == '"':
            self.pos += 1
            node = self.node("regex", start, value=self.read_string_body())
            node.end = self.pos
            node.features.append("regex")
            return [node]
        return [self.read_dispatch_other(start, nxt)]

    def read_dispatch_other(self, start: int, nxt: str) -> Node:
        """Read `#'`, `##`, `#:`, `#=`, `#^` and tagged literals."""
        if nxt == "'":
            self.pos += 2
            target = self.read_form("#' form")
            line, col = self.location(start)
            head = Node("symbol", start, start + 2, line, col, value="var")
            return self.node("list", start, items=[head, target])
        if nxt == "#":
            self.pos += 2
            token = self.read_token(self.pos)
            node = self.node("number", start, value="##" + token.value)
            node.features.append("symbolic-value")
            return node
        if nxt == ":":
            return self.read_namespaced_map(start)
        if nxt == "^":
            self.pos += 1
            return self.read_meta(start)
        if nxt == "=":
            self.pos += 2
            form = self.read_form("#= form")
            return self.node("tagged", start, value="#=", items=[form], features=["read-eval"])
        return self.read_tagged(start)

    def read_tagged(self, start: int) -> Node:
        """Read `#tag form`, such as `#inst "..."` or `#uuid "..."`."""
        self.pos += 1
        tag = self.read_token(self.pos)
        form = self.read_form(f"#{tag.value} literal")
        return self.node("tagged", start, value=tag.value, items=[form],
                         features=[f"tagged-literal:{tag.value}"])

    def read_namespaced_map(self, start: int) -> Node:
        """Read `#:ns{...}` and `#::{...}` as a map node with a feature tag."""
        self.pos += 2
        if self.text.startswith(":", self.pos):
            self.pos += 1
        while self.pos < len(self.text) and self.text[self.pos] not in DELIMITERS:
            self.pos += 1
        self.skip_ignored()
        if not self.text.startswith("{", self.pos):
            raise self.error("namespaced map without {")
        node = self.read_collection(self.pos, "map")
        node.start = start
        node.line, node.col = self.location(start)
        node.features.append("namespaced-map")
        return node

    def read_anon_fn(self, start: int) -> Node:
        """Read `#(...)` as `(fn* [args] (...))`, collecting `%` parameters."""
        self.pos += 1
        body = self.read_collection(self.pos, "list")
        body.start = start
        body.line, body.col = self.location(start)
        params = sorted(anon_fn_params(body), key=anon_param_order)
        line, col = self.location(start)
        args = [Node("symbol", start, start, line, col, value=p) for p in params]
        head = Node("symbol", start, start, line, col, value="fn*")
        vector = Node("vector", start, start, line, col, items=args)
        return self.node("list", start, items=[head, vector, body], features=["anon-fn"])

    def read_conditional(self, start: int) -> list[Node]:
        """Resolve `#?(...)` or `#?@(...)` for the configured feature set."""
        splice = self.text.startswith("#?@", start)
        self.pos += 3 if splice else 2
        self.skip_ignored()
        if not self.text.startswith("(", self.pos):
            raise self.error("reader conditional without list")
        body = self.read_collection(self.pos, "list")
        chosen = self.choose_branch(body)
        if chosen is None:
            return []
        if splice:
            return list(chosen.items)
        chosen.features.append("reader-conditional")
        if not splice and len(body.items) >= 2:
            chosen.start, chosen.end = start, body.end
            chosen.line, chosen.col = self.location(start)
        return [chosen]

    def choose_branch(self, body: Node) -> Optional[Node]:
        """First branch whose feature keyword is enabled, or `:default`."""
        items = body.items
        for i in range(0, len(items) - 1, 2):
            key = items[i]
            if key.kind == "keyword" and (key.value[1:] in self.features or key.value == ":default"):
                return items[i + 1]
        return None


def number_features(token: str) -> list[str]:
    """Reader features implied by a numeric literal."""
    body = token.lstrip("+-")
    if "/" in body:
        return ["ratio"]
    if body.endswith("M"):
        return ["bigdecimal"]
    if body.endswith("N"):
        return ["bigint"]
    if re.match(r"[0-9]+[rR]", body):
        return ["radix"]
    return []


def anon_fn_params(node: Node) -> set[str]:
    """`%`, `%1`... and `%&` symbols used inside an anonymous function body."""
    found: set[str] = set()
    stack = [node]
    while stack:
        current = stack.pop()
        if current.kind == "symbol" and re.fullmatch(r"%(\d+|&)?", current.value):
            found.add(current.value)
        stack.extend(current.items)
    return found


def anon_param_order(name: str) -> tuple[int, int]:
    """Sort key placing `%`/`%1`, `%2`... before `%&`."""
    if name == "%&":
        return (1, 0)
    return (0, int(name[1:] or "1"))


def read_all(text: str, features: frozenset[str] = frozenset({"clj"})) -> list[Node]:
    """Every top-level form of `text` for the feature set."""
    return list(Reader(text, features).forms())


def walk(node: Node) -> Iterator[Node]:
    """Depth-first traversal of a node, its metadata and its children."""
    stack = [node]
    while stack:
        current = stack.pop()
        yield current
        if current.meta is not None:
            stack.append(current.meta)
        stack.extend(reversed(current.items))
