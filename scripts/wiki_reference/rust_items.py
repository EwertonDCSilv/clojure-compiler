"""Rust item extraction from rustdoc JSON, with a lexical fallback for test files.

`rustdoc_items` runs `cargo rustdoc --output-format json --document-private-items`
for every library, binary and example target and maps each local item to its
source file. JSON output is a nightly format; `RUSTC_BOOTSTRAP=1` enables it on
the pinned stable toolchain for this read-only documentation build.

Files that rustdoc does not see (integration tests, `#[cfg(test)]` modules,
benchmark tools) go through `scan_rust_file`, a lexical scanner that recovers
`//!` headers, `///` docs and `fn` signatures.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
from pathlib import Path

from model import Item, Member, SourceFile

DERIVED = "#derived"
ITEM_KINDS = {"function": "fn", "struct": "struct", "enum": "enum", "trait": "trait",
              "constant": "const", "static": "static", "type_alias": "type",
              "macro": "macro", "union": "union"}


def rustdoc_targets(root: Path) -> list[tuple[str, str, str]]:
    """List (package, target kind, target name) for lib, bin and example targets."""
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "-q"],
        cwd=root, check=True, capture_output=True, text=True).stdout)
    targets = []
    for package in meta["packages"]:
        for target in package["targets"]:
            kind = target["kind"][0]
            if kind in ("lib", "bin", "example"):
                targets.append((package["name"], kind, target["name"]))
    return targets


def run_rustdoc(root: Path, target_dir: Path, package: str, kind: str, name: str) -> dict:
    """Build rustdoc JSON for one target and return the parsed document."""
    selector = ["--lib"] if kind == "lib" else [f"--{kind}", name]
    env = dict(os.environ, RUSTC_BOOTSTRAP="1", CARGO_TARGET_DIR=str(target_dir))
    subprocess.run(["cargo", "rustdoc", "-q", "-p", package, *selector, "--",
                    "-Z", "unstable-options", "--output-format", "json",
                    "--document-private-items"],
                   cwd=root, env=env, check=True)
    output = target_dir / "doc" / f"{name.replace('-', '_')}.json"
    return json.loads(output.read_text())


def rustdoc_items(root: Path, target_dir: Path) -> dict[str, SourceFile]:
    """Extract items for every Rust file reachable from a rustdoc target."""
    files: dict[str, SourceFile] = {}
    for package, kind, name in rustdoc_targets(root):
        doc = run_rustdoc(root, target_dir, package, kind, name)
        collect_document(root, doc, files)
    for source in files.values():
        source.items.sort(key=lambda item: (item.line, item.name))
    return files


def collect_document(root: Path, doc: dict, files: dict[str, SourceFile]) -> None:
    """Merge one rustdoc JSON document into the per-file map."""
    index = doc["index"]
    parents = parent_labels(index)
    seen = {(source.path, item.name, item.line)
            for source in files.values() for item in source.items}
    for item_id, entry in index.items():
        span = entry.get("span")
        if entry.get("crate_id") != 0 or not span or not span["filename"].startswith("src/"):
            continue
        source = file_entry(root, span["filename"], files)
        inner_kind = next(iter(entry["inner"]))
        if inner_kind == "module":
            if entry.get("docs") and not source.header:
                source.header = entry["docs"]
            continue
        key = (source.path, entry.get("name"), span["begin"][0])
        if inner_kind not in ITEM_KINDS or key in seen or parents.get(str(item_id)) == DERIVED:
            continue
        source.items.append(make_item(root, index, item_id, entry, inner_kind, parents))
        seen.add(key)


def file_entry(root: Path, path: str, files: dict[str, SourceFile]) -> SourceFile:
    """Return the SourceFile for a path, creating it on first use."""
    if path not in files:
        text = (root / path).read_text()
        files[path] = SourceFile(path, "Rust", text.count("\n") + 1,
                                 header=module_header(text))
    return files[path]


def parent_labels(index: dict) -> dict[str, str]:
    """Map impl and trait member ids to a readable parent label."""
    labels = {}
    for entry in index.values():
        inner = entry.get("inner", {})
        if "impl" in inner:
            impl = inner["impl"]
            if impl.get("is_synthetic") or impl.get("blanket_impl"):
                continue
            if "automatically_derived" in str(entry.get("attrs")):
                for member in impl.get("items", []):
                    labels[str(member)] = DERIVED
                continue
            label = f"impl {type_name(impl.get('for'))}"
            if impl.get("trait"):
                label = f"impl {impl['trait'].get('path', '?')} for {type_name(impl.get('for'))}"
            for member in impl.get("items", []):
                labels[str(member)] = label
        elif "trait" in inner:
            for member in inner["trait"].get("items", []):
                labels[str(member)] = f"trait {entry.get('name')}"
    return labels


def type_name(ty: dict | None) -> str:
    """Render the head of a rustdoc type for impl labels."""
    if not ty:
        return "?"
    if "resolved_path" in ty:
        return ty["resolved_path"].get("path", "?")
    if "primitive" in ty:
        return ty["primitive"]
    if "borrowed_ref" in ty:
        return "&" + type_name(ty["borrowed_ref"].get("type"))
    return next(iter(ty))


def make_item(root: Path, index: dict, item_id: str, entry: dict, inner_kind: str,
              parents: dict[str, str]) -> Item:
    """Build an Item from a rustdoc entry, reading its signature from source."""
    span = entry["span"]
    parent = parents.get(str(item_id), "")
    kind = ITEM_KINDS[inner_kind]
    if kind == "fn" and parent:
        kind = "trait impl method" if " for " in parent else "method"
    lines = (root / span["filename"]).read_text().splitlines()
    return Item(kind=kind, name=entry.get("name") or "?", line=span["begin"][0],
                end_line=span["end"][0],
                signature=source_signature(lines, span["begin"][0], span["end"][0], kind),
                docs=entry.get("docs") or "", visibility=visibility(entry.get("visibility")),
                parent=parent, members=members(index, entry["inner"][inner_kind]))


def visibility(value) -> str:
    """Render rustdoc visibility as source-like text."""
    if value == "public":
        return "pub"
    if value == "crate":
        return "pub(crate)"
    if isinstance(value, dict) and "restricted" in value:
        return f"pub(in {value['restricted'].get('path', '?')})"
    return "private"


def members(index: dict, inner: dict) -> list[Member]:
    """List documented fields or variants of a struct, enum or union."""
    ids = []
    kind = inner.get("kind") if isinstance(inner, dict) else None
    if isinstance(kind, dict) and "plain" in kind:
        ids = kind["plain"].get("fields", [])
    elif isinstance(kind, dict) and "tuple" in kind:
        ids = [field for field in kind["tuple"] if field is not None]
    elif isinstance(inner, dict) and "variants" in inner:
        ids = inner["variants"]
    elif isinstance(inner, dict) and "fields" in inner:
        ids = inner["fields"]
    result = []
    for member_id in ids:
        entry = index.get(str(member_id))
        if entry:
            result.append(Member(entry.get("name") or "?", entry.get("docs") or ""))
    return result


def source_signature(lines: list[str], begin: int, end: int, kind: str) -> str:
    """Return the declaration text of an item, without attributes or body."""
    body = [line for line in lines[begin - 1:end]
            if not line.strip().startswith(("#[", "///", "//!", "#![", "//"))]
    text = "\n".join(body)
    cut = declaration_end(text, kind)
    signature = text[:cut].rstrip()
    signature_lines = signature.splitlines()
    if len(signature_lines) > 20:
        signature_lines = signature_lines[:20] + ["    …"]
    return dedent("\n".join(signature_lines))


def declaration_end(text: str, kind: str) -> int:
    """Find where a declaration's body or initializer starts."""
    depth = 0
    for index, char in enumerate(text):
        if char in "([":
            depth += 1
        elif char in ")]":
            depth -= 1
        elif depth == 0 and char == "{":
            return index
        elif depth == 0 and char == ";" and kind != "macro":
            return index + 1
        elif depth == 0 and char == "=" and kind in ("const", "static") \
                and text[index + 1:index + 2] != "=" and text[index - 1:index] not in "=!<>":
            return index
    return len(text)


def dedent(text: str) -> str:
    """Remove common leading indentation from every line."""
    lines = text.splitlines()
    widths = [len(line) - len(line.lstrip()) for line in lines if line.strip()]
    trim = min(widths) if widths else 0
    return "\n".join(line[trim:] for line in lines)


def module_header(text: str) -> str:
    """Collect the leading `//!` block of a Rust file."""
    header = []
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("//!"):
            header.append(stripped[3:][1:] if stripped[3:4] == " " else stripped[3:])
        elif stripped and not stripped.startswith("#!["):
            break
    return "\n".join(header)


FN_RE = re.compile(r"^\s*(pub(\([^)]*\))?\s+)?((const|async|unsafe|extern\s+\"C\")\s+)*fn\s+(\w+)")


def scan_rust_file(root: Path, path: str) -> SourceFile:
    """Lexically scan a Rust file that rustdoc does not cover (tests, tools)."""
    text = (root / path).read_text()
    lines = text.splitlines()
    source = SourceFile(path, "Rust", len(lines), header=module_header(text))
    for number, line in enumerate(lines, 1):
        match = FN_RE.match(line)
        if not match:
            continue
        docs, attributes = preceding_docs(lines, number - 1)
        kind = "test" if any("test" in attr for attr in attributes) else "fn"
        signature = source_signature(lines, number, min(number + 20, len(lines)), "fn")
        source.items.append(Item(kind, match.group(5), number, block_end(lines, number),
                                 signature, docs, "pub" if match.group(1) else "private"))
    return source


def preceding_docs(lines: list[str], index: int) -> tuple[str, list[str]]:
    """Collect `///` docs and attributes immediately above a line."""
    docs, attributes = [], []
    cursor = index - 1
    while cursor >= 0:
        stripped = lines[cursor].strip()
        if stripped.startswith("///"):
            docs.append(stripped[4:] if stripped[3:4] == " " else stripped[3:])
        elif stripped.startswith("#["):
            attributes.append(stripped)
        else:
            break
        cursor -= 1
    return "\n".join(reversed(docs)), attributes


def block_end(lines: list[str], start: int) -> int:
    """Approximate the last line of a brace-delimited item starting at `start`."""
    depth, opened = 0, False
    for number in range(start, len(lines) + 1):
        code = re.sub(r'"(\\.|[^"\\])*"|\'(\\.|[^\'\\])\'|//.*', "", lines[number - 1])
        depth += code.count("{") - code.count("}")
        opened = opened or "{" in code
        if opened and depth <= 0:
            return number
        if not opened and code.rstrip().endswith(";"):
            return number
    return len(lines)
