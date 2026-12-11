"""Extraction for repository tooling: Python modules and shell scripts.

Python uses the standard `ast` module for module and function docstrings. Shell
scripts contribute the comment block after the shebang and each `name() {`
function with the comment lines directly above it.
"""

from __future__ import annotations

import ast
import re
from pathlib import Path

from model import Item, SourceFile

SHELL_FN = re.compile(r"^\s*(function\s+)?([A-Za-z_][\w:-]*)\s*\(\)\s*\{?")


def scan_python_file(root: Path, path: str) -> SourceFile:
    """Extract module, class and function docstrings from a Python file."""
    text = (root / path).read_text()
    source = SourceFile(path, "Python", text.count("\n") + 1)
    try:
        tree = ast.parse(text)
    except SyntaxError:
        return source
    source.header = ast.get_docstring(tree) or ""
    lines = text.splitlines()
    for node in ast.walk(tree):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            source.items.append(python_item(node, lines))
    source.items.sort(key=lambda item: item.line)
    return source


def python_item(node, lines: list[str]) -> Item:
    """Build an Item for a Python function or class definition."""
    kind = "class" if isinstance(node, ast.ClassDef) else "py function"
    header_end = node.body[0].lineno - 1 if node.body else node.lineno
    signature = "\n".join(line.strip() for line in lines[node.lineno - 1:max(header_end, node.lineno)]
                          if not line.strip().startswith(('"""', "'''")))
    visibility = "private" if node.name.startswith("_") else "public"
    return Item(kind, node.name, node.lineno, node.end_lineno or node.lineno,
                signature.split('"""')[0].rstrip(), ast.get_docstring(node) or "", visibility)


def scan_shell_file(root: Path, path: str) -> SourceFile:
    """Extract the header comment and functions of a shell script."""
    lines = (root / path).read_text().splitlines()
    source = SourceFile(path, "Shell", len(lines), header=shell_header(lines))
    for number, line in enumerate(lines, 1):
        match = SHELL_FN.match(line)
        if match and not line.lstrip().startswith("#"):
            source.items.append(Item("shell function", match.group(2), number,
                                     shell_function_end(lines, number), line.strip().rstrip("{ "),
                                     comments_above(lines, number)))
    return source


def shell_header(lines: list[str]) -> str:
    """Return the comment block following the shebang."""
    header = []
    for line in lines[1 if lines and lines[0].startswith("#!") else 0:]:
        if line.startswith("#"):
            header.append(line.lstrip("#").strip())
        elif line.strip() or header:
            break
    return "\n".join(header).strip()


def comments_above(lines: list[str], number: int) -> str:
    """Return `#` comment lines immediately above line `number`."""
    comments = []
    cursor = number - 2
    while cursor >= 0 and lines[cursor].lstrip().startswith("#"):
        comments.append(lines[cursor].lstrip().lstrip("#").strip())
        cursor -= 1
    return "\n".join(reversed(comments))


def shell_function_end(lines: list[str], number: int) -> int:
    """Return the line of the closing brace that matches a function's indentation."""
    indent = len(lines[number - 1]) - len(lines[number - 1].lstrip())
    for cursor in range(number, len(lines)):
        line = lines[cursor]
        if line.strip() == "}" and len(line) - len(line.lstrip()) == indent:
            return cursor + 1
    return number
