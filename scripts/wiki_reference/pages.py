"""Render the code reference as GitHub wiki Markdown pages.

Page names are derived from repository paths: `/` becomes `-` and `.` becomes
`_`, because the wiki serves URLs with a file extension as raw files. Crate
paths drop the `src/compiler/` prefix to keep names short.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from model import Item, SourceFile, first_sentence
from xref import CrossReferences, Ref, key

REPO_URL = "https://github.com/EwertonDCSilv/clojure-compiler"
FENCE_LANG = {"Rust": "rust", "C": "c", "Clojure": "clojure", "Python": "python", "Shell": "bash"}
SPECIAL_NAMES = {"": "Code-Reference", "src": "Folder-src", "src/compiler": "Folder-src-compiler",
                 "src/stdlib": "Folder-src-stdlib"}


@dataclass
class Folder:
    """A directory in the reference tree with its files and subfolders."""

    path: str
    description: str = ""
    files: list[str] = field(default_factory=list)
    subfolders: list[str] = field(default_factory=list)
    listed_only: dict[str, int] = field(default_factory=dict)


def page_name(path: str) -> str:
    """Return the wiki page name for a repository path."""
    if path in SPECIAL_NAMES:
        return SPECIAL_NAMES[path]
    short = path
    if short.startswith("src/compiler/"):
        short = short[len("src/compiler/"):]
    elif short.startswith("src/stdlib/"):
        short = "stdlib/" + short[len("src/stdlib/"):]
    return short.replace("/", "-").replace(".", "_")


def blob(commit: str, path: str, start: int | None = None, end: int | None = None) -> str:
    """Return a permalink to a file, optionally to a line range."""
    url = f"{REPO_URL}/blob/{commit}/{path}"
    if start:
        url += f"#L{start}" + (f"-L{end}" if end and end != start else "")
    return url


def render_docs(text: str, language: str) -> str:
    """Adapt source documentation to wiki Markdown.

    Headings are demoted below item headings, hidden doctest lines are removed,
    and rustdoc intra-doc links become inline code because they have no wiki target.
    """
    if not text.strip():
        return ""
    if language in ("Clojure", "Shell"):
        return "\n".join(line.strip() for line in text.splitlines())
    out, in_fence, fence_lang = [], False, ""
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("```"):
            in_fence = not in_fence
            fence_lang = stripped[3:].strip()
            if in_fence and language == "Rust" and fence_lang in ("", "rust", "no_run", "ignore",
                                                                    "should_panic", "compile_fail"):
                line = line.replace(stripped, "```rust")
            out.append(line)
            continue
        if in_fence:
            if language == "Rust" and fence_lang in ("", "rust", "no_run", "ignore", "should_panic") \
                    and (stripped == "#" or stripped.startswith("# ")):
                continue
            out.append(line)
            continue
        out.append(rewrite_prose(line))
    return "\n".join(out).strip()


def rewrite_prose(line: str) -> str:
    """Demote headings and turn rustdoc intra-doc links into inline code."""
    if re.match(r"^#{1,6}\s", line):
        return "#### " + line.lstrip("#").strip()
    if re.match(r"^\s*\[[^\]]+\]:\s*(?!https?:)", line):
        return ""
    line = re.sub(r"\[([^\]]+)\]\((?!https?:|#|mailto:)[^)]*\)", r"\1", line)
    line = re.sub(r"\[(`[^`\]]+`)\](?![(\[:])", r"\1", line)
    line = re.sub(r"\[([A-Za-z_][\w:]*(?:::[\w]+)*(?:\(\))?)\](?![(\[:])", r"`\1`", line)
    return line


def audit_line(commit: str) -> str:
    """Return the audit banner shared by every generated page."""
    return (f"> Generated from commit [`{commit[:7]}`]({REPO_URL}/tree/{commit}) by "
            f"`scripts/wiki_reference`. Do not edit in the wiki; regenerate instead.")


def file_page(source: SourceFile, commit: str, folder: str, xrefs: CrossReferences) -> str:
    """Render the reference page of one source file."""
    functions, documented = source.function_stats()
    parts = [f"# `{source.path}`", "", audit_line(commit), "",
             f"**Folder:** [{folder or 'repository root'}]({page_name(folder)}) · "
             f"**Source:** [{source.path.rsplit('/', 1)[-1]}]({blob(commit, source.path)}) · "
             f"**Language:** {source.language} · **Lines:** {source.line_count} · "
             f"**Functions:** {functions} ({documented} documented)", "", "## Overview", ""]
    header = render_docs(source.header, source.language)
    parts.append(header or "*This file has no file-level documentation comment.*")
    parts += at_a_glance(source, xrefs)
    if source.items:
        parts += ["", "## Contents", "", "| Line | Kind | Name | Summary |", "| ---: | --- | --- | --- |"]
        for item in source.items:
            summary = first_sentence(render_docs(item.docs, source.language)) or undocumented_label(item)
            parts.append(f"| [{item.line}]({blob(commit, source.path, item.line)}) | {item.kind} "
                         f"| `{qualified(item)}` | {summary} |")
        parts += ["", "## Items", ""]
        for item in source.items:
            parts += item_section(item, source, commit, xrefs)
    return "\n".join(parts).rstrip() + "\n"


def undocumented_label(item: Item) -> str:
    """Explain a missing doc comment according to the item kind."""
    if item.kind == "trait impl method":
        return "*trait implementation; see the trait's documentation*"
    if item.kind == "test":
        return "*test; its name states the checked behavior*"
    return "*undocumented*"


def qualified(item: Item) -> str:
    """Return the display name of an item, qualified by its impl or trait."""
    name = item.name.replace("|", "\\|").replace("`", "")
    if item.parent:
        owner = re.sub(r"^impl (.* for )?", "", item.parent).replace("trait ", "")
        return f"{owner}::{name}"
    return name


def item_section(item: Item, source: SourceFile, commit: str, xrefs: CrossReferences) -> list[str]:
    """Render the detailed section of one item."""
    meta = [f"**{item.kind}**"]
    if item.visibility:
        meta.append(f"`{item.visibility}`")
    if item.parent:
        meta.append(f"in `{item.parent}`")
    meta.append(f"[lines {item.line}–{item.end_line}]({blob(commit, source.path, item.line, item.end_line)})")
    lines = [f"### `{qualified(item)}`", "", " · ".join(meta), ""]
    if item.signature.strip():
        lines += [f"```{FENCE_LANG.get(source.language, '')}", item.signature.strip(), "```", ""]
    docs = render_docs(item.docs, source.language)
    lines += [docs or f"*{undocumented_label(item).strip('*')}.*", ""]
    lines += relations(item, source, commit, xrefs)
    if item.members:
        lines += ["| Member | Description |", "| --- | --- |"]
        for member in item.members:
            label = f"`{member.name}`" + (f" `{member.signature}`" if member.signature else "")
            lines.append(f"| {label} | {first_sentence(member.docs, 300) or '—'} |")
        lines.append("")
    return lines


def folder_stats(folder: str, folders: dict[str, Folder], sources: dict[str, SourceFile]) -> tuple[int, int, int]:
    """Return (files, functions, documented functions) for a folder, recursively."""
    entry = folders[folder]
    files = len(entry.files) + sum(entry.listed_only.values())
    functions = documented = 0
    for path in entry.files:
        if path in sources:
            total, docs = sources[path].function_stats()
            functions, documented = functions + total, documented + docs
    for sub in entry.subfolders:
        sub_files, sub_functions, sub_documented = folder_stats(sub, folders, sources)
        files, functions, documented = files + sub_files, functions + sub_functions, documented + sub_documented
    return files, functions, documented


def folder_page(folder: Folder, folders: dict[str, Folder], sources: dict[str, SourceFile],
                line_counts: dict[str, int], commit: str, summaries: dict[str, str]) -> str:
    """Render the reference page of one folder."""
    parent = folder.path.rsplit("/", 1)[0] if "/" in folder.path else ""
    files, functions, documented = folder_stats(folder.path, folders, sources)
    parts = [f"# `{folder.path}/`", "", audit_line(commit), "",
             f"**Parent:** [{parent or 'Code Reference'}]({page_name(parent)}) · "
             f"**Source:** [{folder.path}]({REPO_URL}/tree/{commit}/{folder.path}) · "
             f"**Files:** {files} · **Functions:** {functions} ({documented} documented)", ""]
    if folder.description:
        parts += ["## Overview", "", folder.description, ""]
    if folder.subfolders:
        parts += ["## Folders", "", "| Folder | Files | Functions | Documented |", "| --- | ---: | ---: | ---: |"]
        for sub in sorted(folder.subfolders):
            sub_files, sub_functions, sub_documented = folder_stats(sub, folders, sources)
            parts.append(f"| [{sub.rsplit('/', 1)[-1]}/]({page_name(sub)}) | {sub_files} "
                         f"| {sub_functions} | {sub_documented} |")
        parts.append("")
    if folder.files:
        parts += ["## Files", "", "| File | Lines | Functions | Summary |", "| --- | ---: | ---: | --- |"]
        for path in sorted(folder.files):
            parts.append(file_row(path, sources, line_counts, commit, summaries))
        parts.append("")
    if folder.listed_only:
        parts += ["## Data files", "", "| Extension | Files |", "| --- | ---: |"]
        parts += [f"| `{ext}` | {count} |" for ext, count in sorted(folder.listed_only.items())]
        parts.append("")
    return "\n".join(parts).rstrip() + "\n"


def file_row(path: str, sources: dict[str, SourceFile], line_counts: dict[str, int], commit: str,
             summaries: dict[str, str]) -> str:
    """Render one row of a folder's file table."""
    name = path.rsplit("/", 1)[-1]
    if path in sources:
        source = sources[path]
        total, documented = source.function_stats()
        summary = first_sentence(render_docs(source.header, source.language)) or "—"
        return (f"| [{name}]({page_name(path)}) | {source.line_count} | {total} ({documented} doc) "
                f"| {summary} |")
    summary = summaries.get(path, "data or configuration")
    return f"| [{name}]({blob(commit, path)}) | {line_counts.get(path, '')} | — | {summary} |"


MAX_REFS = 12


def at_a_glance(source: SourceFile, xrefs: CrossReferences) -> list[str]:
    """Summarize what a file defines, who uses it and what it depends on."""
    kinds: dict[str, int] = {}
    for item in source.items:
        kinds[item.kind] = kinds.get(item.kind, 0) + 1
    if not kinds:
        return []
    lines = ["", "## At a glance", "",
             "- **Defines:** " + ", ".join(f"{count} {kind}" for kind, count in sorted(kinds.items()))]
    entry_points = [qualified(item) for item in source.items if is_entry_point(item)]
    if entry_points:
        shown = ", ".join(f"`{name}`" for name in entry_points[:15])
        more = f" and {len(entry_points) - 15} more" if len(entry_points) > 15 else ""
        lines.append(f"- **Entry points** (public or exported): {shown}{more}")
    users = xrefs.file_users(source)
    tests = {path: count for path, count in users.items() if is_test_path(path)}
    others = {path: count for path, count in users.items() if path not in tests}
    lines += file_list("Used by", others)
    lines += file_list("Depends on", xrefs.file_dependencies(source))
    lines += file_list("Exercised by tests in", tests)
    return lines


def is_entry_point(item: Item) -> bool:
    """Whether an item is part of the file's outward-facing surface."""
    if item.kind in ("test", "trait impl method"):
        return False
    return item.visibility in ("pub", "extern", "public") and item.is_function


def is_test_path(path: str) -> bool:
    """Whether a path belongs to a test tree."""
    return "/tests/" in path or path.startswith("tests/")


def file_list(label: str, counts: dict[str, int]) -> list[str]:
    """Render a ranked list of related files with reference counts."""
    if not counts:
        return []
    ranked = sorted(counts.items(), key=lambda entry: (-entry[1], entry[0]))
    shown = ", ".join(f"[{path.rsplit('/', 1)[-1]}]({page_name(path)}) ({count})"
                      for path, count in ranked[:MAX_REFS])
    more = f" and {len(ranked) - MAX_REFS} more files" if len(ranked) > MAX_REFS else ""
    return [f"- **{label}:** {shown}{more}"]


def relations(item: Item, source: SourceFile, commit: str, xrefs: CrossReferences) -> list[str]:
    """Render callers, callees and tests of one item."""
    callers = xrefs.callers.get(key(source.path, item), [])
    tests = [ref for ref in callers if is_test_path(ref.path) or ref.kind == "test"]
    users = [ref for ref in callers if ref not in tests]
    lines = []
    if users:
        lines.append(f"**Used by** ({len(users)}): " + ref_links(users, commit))
    callees = sorted({(ref.path, ref.item, ref.line) for ref in xrefs.callees.get(key(source.path, item), [])})
    if callees:
        shown = ", ".join(f"[`{name}`]({page_name(path)})" for path, name, _ in callees[:20])
        more = f" and {len(callees) - 20} more" if len(callees) > 20 else ""
        lines.append(f"**Calls** ({len(callees)}): {shown}{more}")
    if tests:
        lines.append(f"**Exercised by tests** ({len(tests)}): " + ref_links(tests, commit))
    return [line + "  " for line in lines] + ([""] if lines else [])


def ref_links(refs: list[Ref], commit: str) -> str:
    """Render reference sites as `item` in file (line) links."""
    ordered = sorted(refs, key=lambda ref: (ref.path, ref.line))
    shown = ", ".join(f"`{ref.item}` in [{ref.path.rsplit('/', 1)[-1]}]({page_name(ref.path)}) "
                      f"([L{ref.line}]({blob(commit, ref.path, ref.line)}))"
                      for ref in ordered[:MAX_REFS])
    more = f" and {len(ordered) - MAX_REFS} more" if len(ordered) > MAX_REFS else ""
    return shown + more
