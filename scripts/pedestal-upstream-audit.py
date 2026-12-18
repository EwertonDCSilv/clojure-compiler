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
# Artifacts whose reachable sources are pinned beside the entries, mapped to the
# license file each requires in the corpus. Pedestal artifacts are covered by the
# corpus EPL-1.0 notice (`epl-v10.html`); a key ending in "/" matches a group.
PINNABLE_ARTIFACTS = {
    "io.pedestal/": None,
    "org.clj-commons/pretty": "licenses/org.clj-commons-pretty/LICENSE",
    "ring/ring-core": "licenses/ring-ring-core/LICENSE",
    "ring/ring-codec": "licenses/ring-ring-codec/LICENSE",
}
# Namespaces the native compiler embeds (`builtin_source` in clojure-native-cli/src/project.rs).
NATIVE_STDLIB = {
    "clojure.edn",
    "clojure.string",
    "clojure.java.io",
    "clojure.set",
    "clojure.pprint",
    "clojure.walk",
}


def digest(data):
    """Hex SHA-256 of `data`."""
    return hashlib.sha256(data).hexdigest()


def safe_path(root, relative):
    """`root / relative`; raise ValueError for an absolute path or one that leaves `root`."""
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
        if "license" in entry and not safe_path(lock_path.parent, entry["license"]).is_file():
            raise ValueError(f"missing license file: {entry['license']}")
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


def reachable(lock):
    """Namespaces required, transitively, by the native-source-candidate entries."""
    nodes = {n["name"]: n for n in lock["namespaces"]}
    pending = [e["namespace"] for e in lock["entries"] if e.get("role") == "native-source-candidate"]
    seen = set()
    while pending:
        name = pending.pop()
        if name not in seen:
            seen.add(name)
            pending.extend(nodes[name]["requires"])
    return seen


def pin_policy(coordinate):
    """Return (pinnable, license path or None) for an artifact coordinate."""
    for key, license_path in PINNABLE_ARTIFACTS.items():
        if coordinate == key or (key.endswith("/") and coordinate.startswith(key)):
            return True, license_path
    return False, None


def pin_sources(lock_path, m2):
    """Pin reachable Pedestal sources from verified archives as `pinned-dependency` entries.

    Every source is extracted from its locked JAR and must match the manifest hash
    before anything is written; existing pinned bytes are never replaced.
    """
    lock_path = Path(lock_path)
    lock = verify(lock_path)
    nodes = {n["name"]: n for n in lock["namespaces"]}
    artifacts = {a["coordinate"]: a for a in lock["artifacts"]}
    pinned = {e["namespace"] for e in lock["entries"]}
    additions = []
    for name in sorted(reachable(lock) - pinned):
        node = nodes[name]
        pinnable, license_path = pin_policy(node.get("artifact", ""))
        if not pinnable or "resource" not in node:
            continue
        artifact = artifacts[node["artifact"]]
        if license_path and not safe_path(lock_path.parent, license_path).is_file():
            raise ValueError(f"missing license for {artifact['coordinate']}: {license_path}")
        archive = safe_path(Path(m2), artifact["jar"])
        if digest(archive.read_bytes()) != artifact["jar_sha256"]:
            raise ValueError(f"artifact hash mismatch: {artifact['coordinate']} (jar)")
        with zipfile.ZipFile(archive) as jar:
            data = jar.read(node["resource"])
        if digest(data) != node["source_sha256"]:
            raise ValueError(f"archive source hash mismatch: {name}")
        additions.append((name, node["resource"], data, license_path))
    for name, resource, data, license_path in additions:
        path = safe_path(lock_path.parent, resource)
        if path.exists() and path.read_bytes() != data:
            raise ValueError(f"refusing to replace pinned source: {name}")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        entry = {"namespace": name, "path": resource, "role": "pinned-dependency"}
        if license_path:
            entry["license"] = license_path
        lock["entries"].append(entry)
    lock_path.write_text(json.dumps(lock, indent=2, sort_keys=True) + "\n")
    return verify(lock_path)


def boundaries(lock):
    """Classify reachable namespaces that are not pinned: native-stdlib, platform or external."""
    nodes = {n["name"]: n for n in lock["namespaces"]}
    pinned = {e["namespace"] for e in lock["entries"]}
    result = {}
    for name in sorted(reachable(lock) - pinned):
        if name in NATIVE_STDLIB:
            result[name] = "native-stdlib"
        elif nodes[name].get("artifact") == "org.clojure/clojure":
            result[name] = "platform"
        else:
            result[name] = "external"
    return result


# Gap classes, in reporting order. `language` gaps belong to plan step 4; the others
# are platform boundaries owned by later steps: basic JDK classes (#248), the native
# regex engine (#264), core.async (step 8) and third-party namespaces (providers).
GAP_CLASSES = ("language", "host", "regex", "async", "external")
REGEX_FUNCTIONS = {"re-pattern", "re-matches", "re-find", "re-seq", "re-groups", "re-matcher"}
UNRESOLVED_PREFIXES = ("função não resolvida: ", "símbolo não resolvido: ",
                       "referência qualificada não resolvida: ")
UNKNOWN_TYPE_PREFIX = "tipo desconhecido em extend-type: "
# ADR-0021 registry diagnostics: E0140 names the class, E0141 the member.
HOST_PREFIXES = ("classe do host não suportada: ", "membro do host não suportado: ")
ERROR_BLOCK = re.compile(
    r"error\[(E\d{4})\]: ([^\n]*)\n(?:[ \t]*--> [^\n]*:(\d+):(\d+)\n\d+ \| ([^\n]*)\n)?")
MISSING_NAMESPACE = re.compile(r"namespace não encontrado no source-path: (\S+)")


def span_token(text, column):
    """The symbol starting at 1-based `column` of a source line, skipping one `(`."""
    match = re.match(r"\(?\s*([^\s()\[\]{}\"]+)", text[column - 1:]) if column else None
    return match.group(1) if match else None


def gap_subject(message, token):
    """The construct a diagnostic is about: the unresolved name, qualified as written
    at the span (for example `Math/floorDiv`), an unknown `extend-type` type, the
    host class or member of E0140/E0141 as written (`StringBuilder.`), or the
    message itself."""
    if message.startswith(UNKNOWN_TYPE_PREFIX):
        return message[len(UNKNOWN_TYPE_PREFIX):]
    for prefix in HOST_PREFIXES:
        if message.startswith(prefix):
            name = message[len(prefix):].split(" com ", 1)[0]
            return token if token and token != name and token.startswith(name) else name
    for prefix in UNRESOLVED_PREFIXES:
        if message.startswith(prefix):
            name = message[len(prefix):].split(" (", 1)[0]
            if token and token != name and token.endswith("/" + name):
                return token
            return name
    return message


def is_host_subject(subject):
    """Whether a symbol names Java interop: `.`, `..`, `.method`, `Class.`,
    `Class/member` or `Class`."""
    if " " in subject:
        return False
    if subject.startswith(".") or subject.endswith("."):
        return True
    head = subject.split("/", 1)[0]
    last = head.rsplit(".", 1)[-1]
    return bool(last) and last[0].isupper()


def classify_gap(message, subject, boundaries):
    """Classify one gap as language, host, regex, async or external."""
    if message.startswith("namespace não encontrado"):
        if subject.startswith("clojure.core.async"):
            return "async"
        return "external" if boundaries.get(subject) == "external" else "language"
    # `clojure.string/split` (under any alias) takes a regex on the JVM.
    if "regex" in message or subject in REGEX_FUNCTIONS or subject.endswith("/split"):
        return "regex"
    return "host" if is_host_subject(subject) else "language"


def diagnostic_gaps(diagnostic, boundaries):
    """Every error of a full compiler diagnostic as `{code, class, subject, count}`,
    one entry per distinct construct, sorted by code, class and subject."""
    counts = {}
    for code, message, _line, column, text in ERROR_BLOCK.findall(diagnostic):
        token = span_token(text, int(column)) if column else None
        subject = gap_subject(message.strip(), token)
        key = (code, classify_gap(message, subject, boundaries), subject)
        counts[key] = counts.get(key, 0) + 1
    for namespace in MISSING_NAMESPACE.findall(diagnostic):
        message = "namespace não encontrado no source-path: " + namespace
        key = (None, classify_gap(message, namespace, boundaries), namespace)
        counts[key] = counts.get(key, 0) + 1
    ordered = sorted(counts.items(), key=lambda item: (item[0][0] or "", item[0][1], item[0][2]))
    return [{"code": code, "class": gap_class, "subject": subject, "count": count}
            for (code, gap_class, subject), count in ordered]


def gap_inventory(observations):
    """Per gap class, the number of pinned sources whose last step reports each subject."""
    inventory = {gap_class: {} for gap_class in GAP_CLASSES}
    for observation in observations:
        subjects = {(gap["class"], gap["subject"]) for gap in observation["steps"][-1].get("gaps", [])}
        for gap_class, subject in subjects:
            inventory[gap_class][subject] = inventory[gap_class].get(subject, 0) + 1
    return {gap_class: dict(sorted(subjects.items(), key=lambda item: (-item[1], item[0])))
            for gap_class, subjects in inventory.items()}


def summary_markdown(inventory):
    """A readable gap inventory: one table per class, language gaps first."""
    lines = ["# Pedestal corpus gap inventory", ""]
    for gap_class in GAP_CLASSES:
        subjects = dict(sorted(inventory.get(gap_class, {}).items(), key=lambda item: (-item[1], item[0])))
        lines += [f"## {gap_class} ({len(subjects)})", "", "| Subject | Sources |", "| --- | ---: |"]
        lines += [f"| `{subject}` | {count} |" for subject, count in subjects.items()]
        lines.append("")
    return "\n".join(lines)


def measure(compiler, phase, source, output, source_root=None, boundaries=None):
    """Record diagnostics; tool crashes/timeouts cannot masquerade as language gaps."""
    command = [str(compiler), phase, str(source)]
    if phase == "build":
        command.extend(["-o", str(output)])
        if source_root is not None:
            command.extend(["--source-path", str(source_root)])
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
            "diagnostic": diagnostic[:2048], "gaps": diagnostic_gaps(diagnostic, boundaries or {})}


def audit(lock_path, compiler):
    """Read and build every pinned entry with `compiler`; return the observations
    and the namespace boundaries.
    """
    lock = verify(lock_path)
    edges = boundaries(lock)
    observations = []
    with tempfile.TemporaryDirectory(prefix="cljn-pedestal-audit-") as temporary:
        for entry in lock["entries"]:
            source = lock_path.parent / entry["path"]
            steps = [measure(compiler, "read", source, Path(temporary) / "app", boundaries=edges)]
            if steps[0]["status"] == "pass":
                steps.append(measure(compiler, "build", source, Path(temporary) / "app",
                                     lock_path.parent, edges))
            observations.append({"namespace": entry["namespace"], "role": entry["role"],
                                 "source_sha256": digest(source.read_bytes()), "steps": steps})
    return {"compiler_sha256": digest(compiler.read_bytes()),
            "source_commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
            "scope": "unchanged pinned sources built with the corpus as source root; no JAR loading or execution",
            "boundaries": edges,
            "inventory": gap_inventory(observations),
            "observations": observations}


def main():
    """Command-line entry point: check, pin, pin-sources, audit or summary."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["check", "pin", "pin-sources", "audit", "summary"])
    parser.add_argument("--lock", type=Path, default=CORPUS / "manifest.json")
    parser.add_argument("--m2", type=Path)
    parser.add_argument("--basis", type=Path)
    parser.add_argument("--compiler", type=Path, default=ROOT / "target/release/clojure-native")
    parser.add_argument("--output", type=Path, default=ROOT / "target/pedestal-upstream/report.json")
    parser.add_argument("--check", action="store_true", help="compare observed phase/status/code with the pinned baseline")
    args = parser.parse_args()
    if args.command == "summary":
        baseline = json.loads((args.lock.parent / "native-baseline.json").read_text())
        print(summary_markdown(baseline["inventory"]))
        return
    if args.command == "pin":
        if not args.basis or not args.m2:
            parser.error("pin requires --basis and --m2 (an existing cache)")
        lock = pin(args.basis, args.m2, args.lock)
    elif args.command == "pin-sources":
        if not args.m2:
            parser.error("pin-sources requires --m2 (an existing cache)")
        lock = pin_sources(args.lock, args.m2)
    else:
        lock = verify(args.lock, args.m2)
    if args.command == "audit":
        report = audit(args.lock, args.compiler.resolve())
        if args.check:
            baseline = json.loads((args.lock.parent / "native-baseline.json").read_text())
            def outcomes(value):
                """The comparable phase, status, code, diagnostic and gaps of each observation."""
                return [(o["namespace"], [(s["phase"], s["status"], s["code"], s["diagnostic"],
                                           json.dumps(s.get("gaps"), sort_keys=True)) for s in o["steps"]])
                        for o in value["observations"]]
            if outcomes(report) != outcomes(baseline) or report["boundaries"] != baseline.get("boundaries"):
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
