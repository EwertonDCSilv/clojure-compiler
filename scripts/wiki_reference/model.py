"""Language-neutral model of documented source files and their items.

Extractors for Rust, C, Clojure, Python and shell produce `SourceFile` values;
`pages.py` renders them as GitHub wiki Markdown. Line numbers are 1-based and
refer to the audited source tree.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field


@dataclass
class Member:
    """A field, enum variant or protocol method listed under its parent item."""

    name: str
    docs: str = ""
    signature: str = ""


@dataclass
class Item:
    """A documented code item: function, method, type, macro, constant, test."""

    kind: str
    name: str
    line: int
    end_line: int
    signature: str = ""
    docs: str = ""
    visibility: str = ""
    parent: str = ""
    members: list[Member] = field(default_factory=list)

    @property
    def is_function(self) -> bool:
        """Whether the item counts toward function coverage."""
        return self.kind in FUNCTION_KINDS


FUNCTION_KINDS = {"fn", "method", "macro", "defn", "defn-", "defmacro",
                  "defmulti", "defmethod", "def (fn)", "c function", "shell function",
                  "py function", "protocol method"}


@dataclass
class SourceFile:
    """One source file, its header documentation and its items."""

    path: str
    language: str
    line_count: int
    header: str = ""
    items: list[Item] = field(default_factory=list)

    def function_stats(self) -> tuple[int, int]:
        """Return (functions, documented functions) for coverage reports."""
        functions = [item for item in self.items if item.is_function]
        return len(functions), sum(1 for item in functions if item.docs.strip())


def first_sentence(text: str, limit: int = 160) -> str:
    """Return the first sentence of documentation as a one-line summary."""
    text = re.sub(r"```.*?```", "", text or "", flags=re.S)
    paragraph = text.strip().split("\n\n", 1)[0].replace("\n", " ").strip()
    paragraph = re.sub(r"^#+\s*", "", paragraph)
    match = re.match(r"(.+?[.!?])(\s|$)", paragraph)
    sentence = match.group(1) if match else paragraph
    if len(sentence) > limit:
        sentence = sentence[: limit - 1].rstrip() + "…"
    return sentence.replace("|", "\\|")
