"""C runtime extraction: subsystem headers, functions, macros and types.

The runtime is written in a regular style: top-level definitions start in
column 0 and contract comments sit immediately above the definition. The scanner
masks comments and literals before matching braces, so braces inside strings or
comments do not end a function early.
"""

from __future__ import annotations

import re
from pathlib import Path

from model import Item, SourceFile

DEF_START = re.compile(r"^(?!typedef|struct\s+\w+\s*;|return|if|for|while|switch|else|#)"
                       r"[A-Za-z_][\w\s\*]*?\b(\w+)\s*\(")
TYPE_START = re.compile(r"^(typedef\s+)?(struct|union|enum)\s*(\w*)\s*\{")
MACRO_START = re.compile(r"^#define\s+(\w+)(\([^)]*\))?")


def mask(text: str) -> str:
    """Replace comments, strings and char literals with spaces, keeping newlines."""
    pattern = re.compile(r'/\*.*?\*/|//[^\n]*|"(\\.|[^"\\\n])*"|\'(\\.|[^\'\\\n])+\'', re.S)
    return pattern.sub(lambda match: re.sub(r"[^\n]", " ", match.group(0)), text)


def scan_c_file(root: Path, path: str) -> SourceFile:
    """Extract the header comment and every top-level definition of a C file."""
    text = (root / path).read_text()
    lines = text.split("\n")
    masked = mask(text).split("\n")
    source = SourceFile(path, "C", text.count("\n") + 1, header=leading_comment(text))
    number = 1
    while number <= len(lines):
        number = scan_line(lines, masked, number, source)
    return source


def scan_line(lines: list[str], masked: list[str], number: int, source: SourceFile) -> int:
    """Recognize a definition at `number`, append it, and return the next line."""
    line = lines[number - 1]
    if not line or line[0].isspace():
        return number + 1
    macro = MACRO_START.match(line)
    if macro:
        end = continuation_end(lines, number)
        if macro.group(2):
            source.items.append(Item("macro", macro.group(1), number, end,
                                     "\n".join(lines[number - 1:end]),
                                     declaration_comment(lines, number)))
        return end + 1
    type_match = TYPE_START.match(masked[number - 1])
    if type_match:
        end = brace_end(masked, number)
        name = type_name(lines, end) or type_match.group(3) or first_enumerator(line)
        signature = line.split("{")[0].rstrip() + " { … }" + (f" {name};" if type_match.group(1) else "")
        source.items.append(Item(type_match.group(2), name, number, end, signature,
                                 declaration_comment(lines, number, end)))
        return end + 1
    definition = DEF_START.match(masked[number - 1])
    if definition:
        return function_or_prototype(lines, masked, number, definition.group(1), source)
    return number + 1


def function_or_prototype(lines, masked, number, name, source) -> int:
    """Append a function definition; skip prototypes and declarations."""
    header_end = number
    joined = masked[number - 1]
    close = parameter_list_end(joined, name)
    while close < 0 and header_end < len(lines):
        header_end += 1
        joined += "\n" + masked[header_end - 1]
        close = parameter_list_end(joined, name)
    rest = joined[close + 1:].strip() if close >= 0 else ""
    if rest.startswith(";") or (not rest and header_end < len(lines)
                                and masked[header_end].strip().startswith(";")):
        return header_end + 1
    if "{" not in rest and not (header_end < len(lines) and masked[header_end].strip() == "{"):
        return header_end + 1
    end = brace_end(masked, number)
    signature = "\n".join(lines[number - 1:header_end]).split("{")[0].rstrip()
    visibility = "static" if lines[number - 1].startswith("static") else "extern"
    kind = "test" if name.startswith("test_") else "c function"
    source.items.append(Item(kind, name, number, end, signature,
                             comment_above(lines, number), visibility))
    return end + 1


def parameter_list_end(text: str, name: str) -> int:
    """Return the offset of the `)` closing `name`'s parameter list, or -1."""
    match = re.search(rf"\b{re.escape(name)}\s*\(", text)
    if not match:
        return -1
    depth = 0
    for index in range(match.end() - 1, len(text)):
        if text[index] == "(":
            depth += 1
        elif text[index] == ")":
            depth -= 1
            if depth == 0:
                return index
    return -1


def brace_end(masked: list[str], start: int) -> int:
    """Return the line that closes the first brace block opened at or after `start`."""
    depth, opened = 0, False
    for number in range(start, len(masked) + 1):
        code = masked[number - 1]
        depth += code.count("{") - code.count("}")
        opened = opened or "{" in code
        if opened and depth <= 0:
            return number
    return len(masked)


def continuation_end(lines: list[str], number: int) -> int:
    """Return the last line of a backslash-continued preprocessor directive."""
    while number < len(lines) and lines[number - 1].rstrip().endswith("\\"):
        number += 1
    return number


def type_name(lines: list[str], end: int) -> str:
    """Read the typedef name after the last closing brace, e.g. `} Name;`."""
    matches = re.findall(r"}\s*(\w+)\s*;", lines[end - 1])
    return matches[-1] if matches else ""


def first_enumerator(line: str) -> str:
    """Name an anonymous enum after its first enumerator, e.g. `T_STR…`."""
    match = re.search(r"{\s*(\w+)", line)
    return f"{match.group(1)}…" if match else "(anonymous)"


def declaration_comment(lines: list[str], number: int, end: int | None = None) -> str:
    """Comment for a macro or type: the block directly above, or a trailing one.

    A comment above a run of declarations is attributed to the first one only;
    the others need their own comment.
    """
    return comment_above(lines, number) or trailing_comment(lines[(end or number) - 1])


def comment_above(lines: list[str], number: int) -> str:
    """Return the block or line comment immediately above a definition."""
    cursor = number - 2
    if cursor < 0:
        return ""
    if lines[cursor].strip().endswith("*/"):
        block = []
        while cursor >= 0:
            block.append(lines[cursor])
            if "/*" in lines[cursor]:
                break
            cursor -= 1
        if cursor < 0 or not lines[cursor].strip().startswith("/*"):
            return ""
        return clean_block("\n".join(reversed(block)))
    comments = []
    while cursor >= 0 and lines[cursor].strip().startswith("//"):
        comments.append(lines[cursor].strip()[2:].strip())
        cursor -= 1
    return "\n".join(reversed(comments))


def trailing_comment(line: str) -> str:
    """Return a `/* ... */` comment that ends a single-line macro."""
    match = re.search(r"/\*(.*?)\*/\s*$", line)
    return match.group(1).strip() if match else ""


def clean_block(comment: str) -> str:
    """Strip `/*`, `*/` and leading `*` decoration from a block comment."""
    comment = re.sub(r"^\s*/\*+", "", comment)
    comment = re.sub(r"\*+/\s*$", "", comment)
    lines = [re.sub(r"^\s*\* ?", "", line) for line in comment.splitlines()]
    return "\n".join(lines).strip()


def leading_comment(text: str) -> str:
    """Return the first block comment of a file, the subsystem header."""
    match = re.match(r"\s*(/\*.*?\*/)", text, re.S)
    return clean_block(match.group(1)) if match else ""
