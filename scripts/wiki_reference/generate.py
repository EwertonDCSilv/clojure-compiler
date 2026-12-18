#!/usr/bin/env python3
"""Generate the GitHub wiki code reference from a source checkout.

Usage:
    python3 scripts/wiki_reference/generate.py --source <checkout> --out <wiki clone>

The reference has one page per folder and per code file. Each file page lists
every function, method, type, macro and test, with its signature, visibility,
line range permalink and the documentation comment found in the source. Pages
from a previous run that carry the generated banner are removed before writing,
so renamed or deleted files do not leave stale pages.

The tool is read-only for the source checkout except for the rustdoc JSON build
in `--target-dir` (default: `<source>/target/wiki-reference`).
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from c_items import scan_c_file  # noqa: E402
from clj_items import scan_clj_file  # noqa: E402
from model import SourceFile, first_sentence  # noqa: E402
from pages import Folder, file_page, folder_page, folder_stats, page_name  # noqa: E402
from rust_items import rustdoc_items, scan_rust_file  # noqa: E402
from script_items import scan_python_file, scan_shell_file  # noqa: E402
import xref  # noqa: E402

CODE_EXTENSIONS = {".rs": "Rust", ".c": "C", ".h": "C", ".clj": "Clojure", ".py": "Python",
                   ".sh": "Shell"}
TOOL_EXTENSIONS = {".rs", ".sh", ".py"}
# Data trees: how many folder levels below the root still get their own page.
DATA_ROOTS = {"tests/conformance": 2, "tests/upstream": 1, "tests/differential": 1,
              "benchmarks": 2}
DATA_SEGMENTS = ("/fixtures", "/fuzz-corpus")
EXCLUDED_PREFIXES = (".claude/", ".agents/", ".cursor/", "temp/", "external_plan/")
GENERATED_MARK = "by `scripts/wiki_reference`"


def tracked_files(root: Path) -> list[str]:
    """Return tracked files of the checkout, excluding agent configuration."""
    output = subprocess.run(["git", "ls-files"], cwd=root, check=True,
                            capture_output=True, text=True).stdout.splitlines()
    return [path for path in output if not path.startswith(EXCLUDED_PREFIXES)
            and (root / path).is_file()]


def data_root(path: str) -> tuple[str, int] | None:
    """Return the data root containing `path` and its folder depth allowance."""
    for segment in DATA_SEGMENTS:
        index = path.find(segment + "/")
        if index >= 0:
            return path[:index + len(segment)], 0
    for root, depth in DATA_ROOTS.items():
        if path.startswith(root + "/"):
            return root, depth
    return None


def owning_folder(path: str) -> str:
    """Return the folder whose page lists `path`, collapsing deep data trees."""
    folder = path.rsplit("/", 1)[0] if "/" in path else ""
    located = data_root(path)
    if located:
        root, depth = located
        relative = folder[len(root):].strip("/")
        levels = relative.split("/") if relative else []
        folder = "/".join([root] + levels[:depth]) if levels else root
    return folder


def is_code_file(path: str) -> bool:
    """Whether a file gets its own reference page."""
    extension = Path(path).suffix
    if extension not in CODE_EXTENSIONS:
        return False
    located = data_root(path)
    if not located:
        return True
    return located[0] == "benchmarks" and extension in TOOL_EXTENSIONS


def build_folders(files: list[str]) -> dict[str, Folder]:
    """Create the folder tree and assign each file to its owning folder."""
    folders: dict[str, Folder] = {"": Folder("")}
    for path in files:
        folder = owning_folder(path)
        ensure_folder(folder, folders)
        direct_parent = path.rsplit("/", 1)[0] if "/" in path else ""
        if folder == direct_parent and (is_code_file(path) or not data_root(path)):
            folders[folder].files.append(path)
        else:
            extension = Path(path).suffix or "(none)"
            folders[folder].listed_only[extension] = folders[folder].listed_only.get(extension, 0) + 1
    return folders


def ensure_folder(path: str, folders: dict[str, Folder]) -> None:
    """Create `path` and its ancestors, linking each to its parent."""
    while path:
        parent = path.rsplit("/", 1)[0] if "/" in path else ""
        folders.setdefault(path, Folder(path))
        folders.setdefault(parent, Folder(parent))
        if path not in folders[parent].subfolders:
            folders[parent].subfolders.append(path)
        path = parent


def extract(root: Path, files: list[str], target_dir: Path) -> dict[str, SourceFile]:
    """Run the language extractors over every code file."""
    sources = rustdoc_items(root, target_dir)
    sources = {path: source for path, source in sources.items() if path in set(files)}
    scanners = {"C": scan_c_file, "Clojure": scan_clj_file, "Python": scan_python_file,
                "Shell": scan_shell_file, "Rust": scan_rust_file}
    for path in files:
        if path in sources or not is_code_file(path):
            continue
        sources[path] = scanners[CODE_EXTENSIONS[Path(path).suffix]](root, path)
    return sources


def describe_folders(root: Path, folders: dict[str, Folder], sources: dict[str, SourceFile]) -> None:
    """Fill folder descriptions from README files or crate root documentation."""
    for path, folder in folders.items():
        readme = root / path / "README.md"
        crate_roots = [f"{path}/src/lib.rs", f"{path}/src/main.rs", f"{path}/lib.rs",
                       f"{path}/mod.rs", f"{path}/runtime_all.c"]
        for candidate in crate_roots:
            if candidate in sources and sources[candidate].header:
                folder.description = sources[candidate].header.split("\n\n")[0]
                break
        if not folder.description and readme.is_file():
            folder.description = readme_paragraph(readme.read_text())


def readme_paragraph(text: str) -> str:
    """Return the first prose paragraph of a README."""
    for block in text.split("\n\n"):
        block = block.strip()
        if block and not block.startswith(("#", "<", "!", "[!", "|", "```")):
            return block
    return ""


def file_summaries(root: Path, files: list[str]) -> tuple[dict[str, int], dict[str, str]]:
    """Return line counts for all files and titles for Markdown documents."""
    counts, summaries = {}, {}
    for path in files:
        try:
            text = (root / path).read_text()
        except UnicodeDecodeError:
            continue
        counts[path] = text.count("\n") + (0 if text.endswith("\n") else 1)
        if path.endswith(".md"):
            title = next((line.lstrip("# ").strip() for line in text.splitlines()
                          if line.startswith("# ")), "")
            summaries[path] = title.replace("|", "\\|") or "Markdown document"
    return counts, summaries


def index_page(folders, sources, commit) -> str:
    """Render the Code-Reference landing page with totals and the folder tree."""
    files, functions, documented = folder_stats("", folders, sources)
    pages = len(sources) + len(folders)
    lines = ["# Code Reference", "", f"> Generated from commit [`{commit[:7]}`]"
             f"(https://github.com/EwertonDCSilv/clojure-compiler/tree/{commit}) "
             f"{GENERATED_MARK}. Do not edit in the wiki; regenerate instead.", "",
             "This reference covers **every folder, module, file and function** of the "
             "repository. Each file page lists its file-level documentation, then every "
             "function, method, type, macro and test with its signature, visibility, a "
             "permalink to its exact lines and the documentation comment written in the "
             "source. The narrative guides listed in the "
             "[Documentation Plan](Documentation-Plan) explain how the pieces work together.", "",
             "| Tracked files | Code files with pages | Folder pages | Functions | Documented |",
             "| ---: | ---: | ---: | ---: | ---: |",
             f"| {files} | {len(sources)} | {len(folders)} | {functions} | "
             f"{documented} ({percent(documented, functions)}) |", "",
             f"{pages} pages in total. Undocumented items are marked *undocumented* so that the "
             "gap is visible; their documentation belongs in the source, not in this wiki.", "",
             "## Coverage by language", "", "| Language | Files | Functions | Documented |",
             "| --- | ---: | ---: | ---: |"]
    lines += language_rows(sources)
    lines += ["", "## Folder tree", ""]
    lines += tree_lines("", folders, sources, 0)
    return "\n".join(lines) + "\n"


def percent(part: int, whole: int) -> str:
    """Format a percentage with one decimal place."""
    return f"{100 * part / whole:.1f}%" if whole else "—"


def language_rows(sources: dict[str, SourceFile]) -> list[str]:
    """Aggregate function coverage per language."""
    totals: dict[str, list[int]] = {}
    for source in sources.values():
        total, documented = source.function_stats()
        entry = totals.setdefault(source.language, [0, 0, 0])
        entry[0] += 1
        entry[1] += total
        entry[2] += documented
    return [f"| {language} | {files} | {functions} | {documented} ({percent(documented, functions)}) |"
            for language, (files, functions, documented) in sorted(totals.items())]


def tree_lines(path: str, folders: dict[str, Folder], sources, depth: int) -> list[str]:
    """Render the nested folder list for the index page."""
    lines = []
    for sub in sorted(folders[path].subfolders):
        files, functions, documented = folder_stats(sub, folders, sources)
        label = sub.rsplit("/", 1)[-1]
        detail = f"{files} files" + (f", {functions} functions ({documented} documented)" if functions else "")
        lines.append(f"{'  ' * depth}- [{label}/]({page_name(sub)}) — {detail}")
        lines += tree_lines(sub, folders, sources, depth + 1)
    return lines


def sidebar(folders: dict[str, Folder]) -> str:
    """Render the wiki sidebar with guide pages and top-level reference folders."""
    lines = ["**clojure-compiler internals**", "", "- [Home](Home)",
             "- [Documentation Plan](Documentation-Plan)", "- [Code Reference](Code-Reference)", "",
             "**Compiler crates**", ""]
    for crate in sorted(folders.get("src/compiler", Folder("")).subfolders):
        lines.append(f"- [{crate.rsplit('/', 1)[-1]}]({page_name(crate)})")
    lines += ["", "**Runtime and libraries**", "",
              "- [C runtime](clojure-codegen-runtime)", "- [Compiled stdlib](Folder-src-stdlib)",
              "", "**Tooling**", ""]
    for top in ("scripts", "tests", "benchmarks", "docs", "specs"):
        if top in folders:
            lines.append(f"- [{top}/]({page_name(top)})")
    return "\n".join(lines) + "\n"


def remove_stale(out: Path) -> None:
    """Delete pages produced by a previous run of this generator."""
    for page in out.glob("*.md"):
        if GENERATED_MARK in page.read_text(errors="replace"):
            page.unlink()


def write_pages(out: Path, pages: dict[str, str]) -> None:
    """Write pages, refusing to overwrite a hand-written page of the same name."""
    for name, content in pages.items():
        target = out / f"{name}.md"
        if target.exists() and GENERATED_MARK not in target.read_text(errors="replace") \
                and name != "_Sidebar":
            raise SystemExit(f"refusing to overwrite hand-written page {target}")
        target.write_text(content)


def main() -> None:
    """Parse arguments, extract every file and write the reference pages."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--target-dir", type=Path)
    args = parser.parse_args()
    root = args.source.resolve()
    commit = subprocess.run(["git", "rev-parse", "HEAD"], cwd=root, check=True,
                            capture_output=True, text=True).stdout.strip()
    files = tracked_files(root)
    folders = build_folders(files)
    sources = extract(root, files, args.target_dir or root / "target" / "wiki-reference")
    describe_folders(root, folders, sources)
    counts, summaries = file_summaries(root, files)
    xrefs = xref.build(root, sources)
    pages = {"Code-Reference": index_page(folders, sources, commit), "_Sidebar": sidebar(folders)}
    for path, folder in folders.items():
        if path:
            pages[page_name(path)] = folder_page(folder, folders, sources, counts, commit, summaries)
    for path, source in sources.items():
        name = page_name(path)
        if name in pages:
            raise SystemExit(f"page name collision: {name} ({path})")
        pages[name] = file_page(source, commit, owning_folder(path), xrefs)
    args.out.mkdir(parents=True, exist_ok=True)
    remove_stale(args.out)
    write_pages(args.out, pages)
    print(f"{len(pages)} pages from {len(sources)} code files and {len(folders)} folders "
          f"at {commit[:7]}")


if __name__ == "__main__":
    main()
