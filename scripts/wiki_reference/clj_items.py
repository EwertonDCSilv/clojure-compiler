"""Clojure extraction: namespace docstring and top-level definitions.

A small tokenizer reads top-level forms well enough to recover definition heads,
docstrings, arglists and protocol method signatures. It is not a full reader:
reader conditionals and tagged literals are skipped as opaque tokens, which is
sufficient for definition headers in this repository.
"""

from __future__ import annotations

import re
from pathlib import Path

from model import Item, Member, SourceFile

DEF_HEADS = {"defn", "defn-", "defmacro", "defmulti", "defmethod", "defprotocol",
             "defrecord", "deftype", "def", "defonce", "definterface", "definline"}
CLOSERS = {"(": ")", "[": "]", "{": "}"}
WORD_END = set(" \t\r\n,()[]{}\"';")


class Reader:
    """Cursor over Clojure text that yields tokens with their offsets."""

    def __init__(self, text: str):
        """Start reading `text` at offset 0."""
        self.text = text
        self.pos = 0

    def skip_trivia(self) -> None:
        """Skip whitespace, commas and line comments."""
        text = self.text
        while self.pos < len(text):
            char = text[self.pos]
            if char in " \t\r\n,":
                self.pos += 1
            elif char == ";":
                newline = text.find("\n", self.pos)
                self.pos = len(text) if newline < 0 else newline + 1
            else:
                return

    def next_token(self) -> tuple[str, int, int] | None:
        """Return (kind, start, end) of the next token, skipping `#_` forms."""
        self.skip_trivia()
        if self.pos >= len(self.text):
            return None
        start, char = self.pos, self.text[self.pos]
        if char == "\"":
            self.pos = string_end(self.text, start)
            return "string", start, self.pos
        if char in CLOSERS:
            self.pos = form_end(self.text, start)
            return char, start, self.pos
        if char in ")]}":
            self.pos += 1
            return "close", start, self.pos
        if char == "^" or char == "'" or char == "@" or char == "`":
            self.pos += 1
            self.next_token()
            return ("meta" if char == "^" else "quoted"), start, self.pos
        if char == "#":
            return self.dispatch(start)
        if char == "\\":
            self.pos += 2
        while self.pos < len(self.text) and self.text[self.pos] not in WORD_END:
            self.pos += 1
        return "word", start, self.pos

    def dispatch(self, start: int) -> tuple[str, int, int]:
        """Read a `#` dispatch form as one opaque token."""
        follower = self.text[start + 1:start + 2]
        self.pos = start + 2 if follower in ("_", "?", "'", "^", "#") else start + 1
        if follower == "?" and self.text[self.pos:self.pos + 1] == "@":
            self.pos += 1
        if follower == "_":
            self.next_token()
            return self.next_token() or ("eof", start, self.pos)
        token = self.next_token()
        return "dispatch", start, token[2] if token else self.pos


def string_end(text: str, start: int) -> int:
    """Return the offset after the string literal that starts at `start`."""
    index = start + 1
    while index < len(text):
        if text[index] == "\\":
            index += 2
            continue
        if text[index] == "\"":
            return index + 1
        index += 1
    return len(text)


def form_end(text: str, start: int) -> int:
    """Return the offset after the balanced collection that starts at `start`."""
    reader = Reader(text)
    reader.pos = start + 1
    while True:
        token = reader.next_token()
        if token is None:
            return len(text)
        if token[0] == "close":
            return token[2]


def scan_clj_file(root: Path, path: str) -> SourceFile:
    """Extract the namespace docstring and top-level definitions of a file."""
    text = (root / path).read_text()
    source = SourceFile(path, "Clojure", text.count("\n") + 1, header=leading_comments(text))
    reader = Reader(text)
    while True:
        token = reader.next_token()
        if token is None:
            break
        if token[0] == "(":
            read_top_level(text, token[1], token[2], source)
    return source


def leading_comments(text: str) -> str:
    """Return the `;` comment block that opens a file, used when it has no `ns` docstring."""
    block = []
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith(";"):
            block.append(stripped.lstrip(";").strip())
        elif stripped or block:
            break
    return "\n".join(block).strip()


def read_top_level(text: str, start: int, end: int, source: SourceFile) -> None:
    """Interpret one top-level list as `ns` or a definition."""
    tokens = list_tokens(text, start, end)
    if not tokens or tokens[0][0] != "word":
        return
    head = token_text(text, tokens[0])
    line = text.count("\n", 0, start) + 1
    end_line = text.count("\n", 0, end) + 1
    if head == "ns":
        source.header = docstring_after(text, tokens, 2) or source.header
        return
    if head not in DEF_HEADS:
        return
    item = definition_item(text, tokens, head, line, end_line)
    if item:
        source.items.append(item)


def list_tokens(text: str, start: int, end: int) -> list[tuple[str, int, int]]:
    """Return the direct child tokens of the list at [start, end)."""
    reader = Reader(text[:end - 1])
    reader.pos = start + 1
    tokens = []
    while True:
        token = reader.next_token()
        if token is None or token[0] == "close":
            return tokens
        if token[0] != "meta":
            tokens.append(token)


def token_text(text: str, token: tuple[str, int, int]) -> str:
    """Return the source text of a token."""
    return text[token[1]:token[2]]


def docstring_after(text: str, tokens: list, index: int) -> str:
    """Return the docstring at `tokens[index]`, if it is a string literal."""
    if index < len(tokens) and tokens[index][0] == "string":
        return unescape(token_text(text, tokens[index])[1:-1])
    return ""


def unescape(value: str) -> str:
    """Decode the escapes used in docstrings and drop docstring indentation."""
    value = value.replace("\\\"", "\"").replace("\\n", "\n").replace("\\\\", "\\")
    lines = value.splitlines()
    rest = [line for line in lines[1:] if line.strip()]
    indent = min((len(line) - len(line.lstrip()) for line in rest), default=0)
    return "\n".join([lines[0].strip()] + [line[indent:] for line in lines[1:]]) if lines else ""


def definition_item(text, tokens, head, line, end_line) -> Item | None:
    """Build an Item for a `def*` form."""
    if len(tokens) < 2:
        return None
    name = token_text(text, tokens[1])
    if head == "defmethod" and len(tokens) > 2:
        name = f"{name} {token_text(text, tokens[2])}"
    docs = docstring_after(text, tokens, 2)
    kind = head
    value_index = 3 if docs else 2
    if head == "def" and value_index < len(tokens) \
            and token_text(text, tokens[value_index]).startswith("(fn"):
        kind = "def (fn)"
    private = head == "defn-" or "^:private" in text[tokens[0][2]:tokens[1][1]]
    item = Item(kind, name, line, end_line, signature_of(text, tokens, head, name, docs),
                docs, "private" if private else "public")
    if head == "defprotocol":
        item.members = protocol_methods(text, tokens[2 + (1 if docs else 0):])
    if head in ("defrecord", "deftype") and len(tokens) > 2:
        item.signature = f"({head} {name} {token_text(text, tokens[2])})"
    return item


def signature_of(text, tokens, head, name, docs) -> str:
    """Render `(head name args...)` lines for each arity of a function form."""
    if head not in ("defn", "defn-", "defmacro", "definline"):
        return f"({head} {name} …)"
    index = 3 if docs else 2
    if index < len(tokens) and tokens[index][0] == "{":
        index += 1
    if index >= len(tokens):
        return f"({head} {name})"
    if tokens[index][0] == "[":
        return f"({head} {name} {compact(token_text(text, tokens[index]))})"
    arities = []
    for token in tokens[index:]:
        if token[0] != "(":
            continue
        inner = list_tokens(text, token[1], token[2])
        if inner and inner[0][0] == "[":
            arities.append(f"({head} {name} {compact(token_text(text, inner[0]))})")
    return "\n".join(arities) or f"({head} {name} …)"


def protocol_methods(text: str, tokens: list) -> list[Member]:
    """List `(method [args...] "doc")` signatures of a protocol."""
    methods = []
    for token in tokens:
        if token[0] != "(":
            continue
        inner = list_tokens(text, token[1], token[2])
        if not inner:
            continue
        name = token_text(text, inner[0])
        vectors = [compact(token_text(text, tok)) for tok in inner[1:] if tok[0] == "["]
        doc = next((unescape(token_text(text, tok)[1:-1]) for tok in inner if tok[0] == "string"), "")
        methods.append(Member(name, doc, " ".join(vectors)))
    return methods


def compact(value: str) -> str:
    """Collapse whitespace inside an argument vector."""
    return re.sub(r"\s+", " ", value).strip()
