#!/usr/bin/env python3
"""The pin of the rewrite-clj benchmark inputs (#1389).

`manifest.json` records the upstream rewrite-clj revision, the JVM
reference versions, the SHA-256 of the four JVM jars in the Maven cache and
of every pinned file: the rewrite-clj sources, the vendored libraries, the
programs, the shared support code, the case list and the JVM reference
outputs. `check` lists every difference and fails on any; `write`
regenerates the manifest and is only run explicitly, after a reviewed change
of the inputs.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

SCHEMA = "clojure-compiler-rewrite-clj-bench-v1"
PINNED_DIRS = ("upstream", "vendor", "programs", "src", "expected")
PINNED_FILES = ("cases.tsv",)
JARS = (
    "org/clojure/clojure/1.12.5/clojure-1.12.5.jar",
    "org/clojure/spec.alpha/0.5.238/spec.alpha-0.5.238.jar",
    "org/clojure/core.specs.alpha/0.4.74/core.specs.alpha-0.4.74.jar",
    "org/clojure/tools.reader/1.6.0/tools.reader-1.6.0.jar",
)


def sha256(path: Path) -> str:
    """The hex SHA-256 of the bytes of `path`."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pinned_files(root: Path) -> dict[str, str]:
    """The SHA-256 of every pinned file under `root`, keyed by relative path."""
    paths = [root / name for name in PINNED_FILES]
    for directory in PINNED_DIRS:
        paths += [p for p in (root / directory).rglob("*") if p.is_file()]
    return {p.relative_to(root).as_posix(): sha256(p) for p in sorted(paths) if p.exists()}


def jar_hashes(m2: Path) -> dict[str, str]:
    """The SHA-256 of the JVM jars present in Maven cache `m2`."""
    return {jar: sha256(m2 / jar) for jar in JARS if (m2 / jar).exists()}


def build(root: Path, m2: Path | None, meta: dict[str, str]) -> dict:
    """The manifest of `root`, with the jars of `m2` when given."""
    manifest = {"schema": SCHEMA, **meta, "files": pinned_files(root)}
    if m2 is not None:
        manifest["jars"] = jar_hashes(m2)
    return manifest


def differences(expected: dict[str, str], actual: dict[str, str], kind: str) -> list[str]:
    """One line per changed, missing or unlisted entry of `actual`."""
    lines = []
    for path, digest in expected.items():
        if path not in actual:
            lines.append(f"{kind} ausente: {path}")
        elif actual[path] != digest:
            lines.append(f"{kind} alterado: {path}")
    lines += [f"{kind} fora do manifesto: {path}" for path in actual if path not in expected]
    return lines


def check(root: Path, manifest: dict, m2: Path | None) -> list[str]:
    """Every difference between `root` (and the jars of `m2`) and `manifest`."""
    problems = [] if manifest.get("schema") == SCHEMA else [f"esquema desconhecido: {manifest.get('schema')}"]
    problems += differences(manifest.get("files", {}), pinned_files(root), "arquivo")
    if m2 is not None:
        problems += differences(manifest.get("jars", {}), jar_hashes(m2), "jar")
    return problems


def parse_args(argv: list[str]):
    """The command line: `write` or `check`."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("command", choices=("write", "check"))
    parser.add_argument("root", type=Path)
    parser.add_argument("--m2", type=Path, help="Maven cache whose JVM jars are pinned or checked")
    parser.add_argument("--meta", action="append", default=[], metavar="KEY=VALUE")
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    """Writes or checks `ROOT/manifest.json`; `check` exits 1 on a difference."""
    args = parse_args(argv)
    path = args.root / "manifest.json"
    if args.command == "write":
        meta = dict(item.split("=", 1) for item in args.meta)
        path.write_text(json.dumps(build(args.root, args.m2, meta), indent=2, sort_keys=True) + "\n", encoding="utf-8")
        return 0
    problems = check(args.root, json.loads(path.read_text(encoding="utf-8")), args.m2)
    for line in problems:
        print(line, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
