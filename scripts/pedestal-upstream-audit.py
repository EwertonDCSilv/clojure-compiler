#!/usr/bin/env python3
"""Verify and measure the pinned Pedestal corpus without resolving dependencies."""

import argparse
import base64
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
CORPUS = ROOT / "tests/upstream/pedestal/0.8.2-beta-10"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def safe_path(root, relative):
    path = Path(relative)
    if path.is_absolute() or ".." in path.parts or not (root / path).resolve().is_relative_to(root.resolve()):
        raise ValueError(f"unsafe path: {relative}")
    return root / path


def verify(lock_path, m2=None):
    """Return the pinned manifest after checking its integrity contracts."""
    lock_path = Path(lock_path)
    lock = json.loads(lock_path.read_text())
    if lock.get("schema") != 1:
        raise ValueError("unsupported manifest schema")
    artifacts = {a["coordinate"]: a for a in lock["artifacts"]}
    if len(artifacts) != len(lock["artifacts"]):
        raise ValueError("duplicate artifact")
    if not set(lock["roots"]) <= artifacts.keys():
        raise ValueError("unpinned dependency root")
    for artifact in artifacts.values():
        if not isinstance(artifact.get("version"), str) or not artifact["version"]:
            raise ValueError("invalid artifact version")
        if not set(artifact["dependencies"]) <= artifacts.keys():
            raise ValueError(f"unpinned dependency: {artifact['coordinate']}")
        if not re.fullmatch(r"[0-9a-f]{64}", artifact["jar_sha256"]):
            raise ValueError("invalid artifact hash")
        if m2:
            for kind in ("jar", "pom"):
                path = safe_path(Path(m2), artifact[kind])
                if not path.is_file() or digest(path.read_bytes()) != artifact[kind + "_sha256"]:
                    raise ValueError(f"artifact hash mismatch: {artifact['coordinate']} ({kind})")
    if m2:
        for oracle in lock.get("oracle_jars", []):
            path = safe_path(Path(m2), oracle["path"])
            if not path.is_file() or digest(path.read_bytes()) != oracle["sha256"]:
                raise ValueError(f"oracle artifact hash mismatch: {oracle['path']}")
    nodes = {n["name"]: n for n in lock["namespaces"]}
    if len(nodes) != len(lock["namespaces"]):
        raise ValueError("duplicate namespace")
    for node in nodes.values():
        if not set(node["requires"]) <= nodes.keys():
            raise ValueError(f"unrecorded namespace dependency: {node['name']}")
        if "artifact" in node and node["artifact"] not in artifacts:
            raise ValueError(f"unpinned namespace artifact: {node['name']}")
        if m2 and "resource" in node:
            with zipfile.ZipFile(safe_path(Path(m2), artifacts[node["artifact"]]["jar"])) as jar:
                if digest(jar.read(node["resource"])) != node["source_sha256"]:
                    raise ValueError(f"archive source hash mismatch: {node['name']}")
    for entry in lock["entries"]:
        path = safe_path(lock_path.parent, entry["path"])
        node = nodes.get(entry["namespace"])
        if not node or not path.is_file() or digest(path.read_bytes()) != node.get("source_sha256"):
            raise ValueError(f"source hash mismatch: {entry['namespace']}")
    return lock


def pin(basis, m2, lock_path):
    """Normalize an existing JVM basis; no resolution, downloads or source evaluation."""
    oracle = [("org/clojure/clojure/1.12.5", "clojure-1.12.5"),
              ("org/clojure/spec.alpha/0.5.238", "spec.alpha-0.5.238"),
              ("org/clojure/core.specs.alpha/0.4.74", "core.specs.alpha-0.4.74"),
              ("org/clojure/data.json/2.5.1", "data.json-2.5.1")]
    jars = [m2 / folder / (name + ".jar") for folder, name in oracle]
    result = subprocess.run(
        ["java", "-cp", ":".join(map(str, jars)), "clojure.main",
         str(ROOT / "scripts/pedestal-upstream-export.clj"), str(basis)],
        check=True, capture_output=True, text=True, timeout=60,
    )
    lock = json.loads(result.stdout)
    lock["schema"] = 1
    lock["scope"] = "resolved JVM reference graph; selected original sources for the native-connector target"
    lock["oracle_jars"] = [{"path": str(p.relative_to(m2)), "sha256": digest(p.read_bytes())} for p in jars]
    for artifact in lock["artifacts"]:
        path = Path(artifact["jar"])
        artifact["jar"] = str(path.relative_to(m2))
        artifact["jar_sha256"] = digest(path.read_bytes())
        pom = path.with_suffix(".pom")
        artifact["pom"] = str(pom.relative_to(m2))
        artifact["pom_sha256"] = digest(pom.read_bytes())
        artifact["role"] = "jvm-provider-reference" if artifact["coordinate"] in {
            "http-kit/http-kit", "io.pedestal/pedestal.http-kit"
        } else "dependency-inventory"
    nodes = {node["name"]: node for node in lock["namespaces"]}
    entries = []
    for name in lock["entries"]:
        node = nodes[name]
        data = base64.b64decode(node.pop("source_base64"))
        path = safe_path(lock_path.parent, node["resource"])
        if path.exists() and path.read_bytes() != data:
            raise ValueError(f"refusing to replace pinned source: {name}")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        entries.append({"namespace": name, "path": node["resource"],
                        "role": "jvm-provider-reference" if name == "io.pedestal.http.http-kit"
                        else "native-source-candidate"})
    lock["entries"] = entries
    if lock_path.exists():
        previous = {a["coordinate"]: a for a in json.loads(lock_path.read_text())["artifacts"]}
        for artifact in lock["artifacts"]:
            old = previous.get(artifact["coordinate"])
            if old and old["version"] == artifact["version"] and old["jar_sha256"] != artifact["jar_sha256"]:
                raise ValueError(f"refusing changed artifact at pinned version: {artifact['coordinate']}")
    lock_path.write_text(json.dumps(lock, indent=2, sort_keys=True) + "\n")
    verify(lock_path, m2)
    return lock


def measure(compiler, phase, source, output):
    """Record diagnostics; tool crashes/timeouts cannot masquerade as language gaps."""
    command = [str(compiler), phase, str(source)]
    if phase == "build":
        command.extend(["-o", str(output)])
    try:
        result = subprocess.run(command, capture_output=True, text=True, timeout=30)
    except subprocess.TimeoutExpired as error:
        raise ValueError(f"compiler timeout: {phase} {source.name}") from error
    if result.returncode not in (0, 1):
        raise ValueError(f"compiler tool failure: exit {result.returncode}")
    if result.returncode == 1 and not result.stderr.strip():
        raise ValueError("compiler tool failure: missing diagnostic")
    diagnostic = re.sub(r"\x1b\[[0-9;]*m", "", result.stderr).replace(str(ROOT), ".")
    code = re.search(r"\bE\d{4}\b", diagnostic)
    return {"phase": phase, "status": "pass" if result.returncode == 0 else "gap",
            "exit_code": result.returncode, "code": code.group() if code else None,
            "diagnostic": diagnostic[:2048]}


def audit(lock_path, compiler):
    lock = verify(lock_path)
    observations = []
    with tempfile.TemporaryDirectory(prefix="cljn-pedestal-audit-") as temporary:
        for entry in lock["entries"]:
            source = lock_path.parent / entry["path"]
            steps = [measure(compiler, "read", source, Path(temporary) / "app")]
            if steps[0]["status"] == "pass":
                steps.append(measure(compiler, "build", source, Path(temporary) / "app"))
            observations.append({"namespace": entry["namespace"], "role": entry["role"],
                                 "source_sha256": digest(source.read_bytes()), "steps": steps})
    return {"compiler_sha256": digest(compiler.read_bytes()),
            "source_commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
            "scope": "unchanged standalone entry files; no JAR/source dependency loader or execution",
            "observations": observations}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["check", "pin", "audit"])
    parser.add_argument("--lock", type=Path, default=CORPUS / "manifest.json")
    parser.add_argument("--m2", type=Path)
    parser.add_argument("--basis", type=Path)
    parser.add_argument("--compiler", type=Path, default=ROOT / "target/release/clojure-native")
    parser.add_argument("--output", type=Path, default=ROOT / "target/pedestal-upstream/report.json")
    parser.add_argument("--check", action="store_true", help="compare observed phase/status/code with the pinned baseline")
    args = parser.parse_args()
    if args.command == "pin":
        if not args.basis or not args.m2:
            parser.error("pin requires --basis and --m2 (an existing cache)")
        lock = pin(args.basis, args.m2, args.lock)
    else:
        lock = verify(args.lock, args.m2)
    if args.command == "audit":
        report = audit(args.lock, args.compiler.resolve())
        if args.check:
            baseline = json.loads((args.lock.parent / "native-baseline.json").read_text())
            def outcomes(value):
                return [(o["namespace"], [(s["phase"], s["status"], s["code"], s["diagnostic"]) for s in o["steps"]]) for o in value["observations"]]
            if outcomes(report) != outcomes(baseline):
                raise ValueError("native audit changed: review support/diagnostics before updating the baseline")
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
        for observation in report["observations"]:
            step = observation["steps"][-1]
            print(observation["namespace"], step["phase"], step["status"], step["code"] or "-")
    else:
        print(f"verified: {len(lock['artifacts'])} artifacts, {len(lock['namespaces'])} namespaces, {len(lock['entries'])} pinned entries")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
        raise SystemExit(f"pedestal audit: {error}") from error
