"""Running the native compiler and parsing its diagnostics.

The compiler prints rustc-style diagnostics:

    error[E0101]: função não resolvida: as->
      --> /path/file.clj:139:18

and a few unlocated lines, such as `namespace não encontrado no source-path: x`.
`parse_diagnostics` turns both into `Diagnostic` records.
"""

from __future__ import annotations

from dataclasses import asdict, dataclass, field
import hashlib
from pathlib import Path
import re
import subprocess
import time
from typing import Optional, Sequence

DIAG_RE = re.compile(r"^(error|warning)\[(E\d+)\]: (.*)$")
LOC_RE = re.compile(r"^\s*--> (.+):(\d+):(\d+)\s*$")
NOTE_RE = re.compile(r"^\s*note: (.*)$")
UNLOCATED = [
    (re.compile(r"^namespace não encontrado no source-path: (\S+)"), "NS-NOT-FOUND"),
    (re.compile(r"^erro(?: de leitura)?: (.*)"), "ERROR"),
    (re.compile(r"^ciclo de dependência de namespace: (.*)"), "NS-CYCLE"),
    (re.compile(r"has overflowed its stack"), "COMPILER-STACK-OVERFLOW"),
    (re.compile(r"panicked at"), "COMPILER-PANIC"),
]


@dataclass
class Diagnostic:
    """One compiler diagnostic; `file`/`line`/`col` are None when unlocated."""

    level: str
    code: str
    message: str
    file: Optional[str] = None
    line: Optional[int] = None
    col: Optional[int] = None
    notes: list[str] = field(default_factory=list)

    def to_json(self) -> dict:
        """Plain-dict form for reports."""
        return asdict(self)


@dataclass
class BuildResult:
    """Outcome of one `clojure-native build`."""

    ok: bool
    returncode: int
    diagnostics: list[Diagnostic]
    log: str
    seconds: float


def parse_diagnostics(text: str) -> list[Diagnostic]:
    """Every diagnostic in compiler output, in order."""
    diagnostics: list[Diagnostic] = []
    current: Optional[Diagnostic] = None
    for line in text.splitlines():
        match = DIAG_RE.match(line)
        if match:
            current = Diagnostic(match.group(1), match.group(2), match.group(3))
            diagnostics.append(current)
            continue
        if current is not None and current.file is None and (loc := LOC_RE.match(line)):
            current.file, current.line, current.col = loc.group(1), int(loc.group(2)), int(loc.group(3))
            continue
        if current is not None and (note := NOTE_RE.match(line)):
            current.notes.append(note.group(1))
            continue
        unlocated = parse_unlocated(line)
        if unlocated is not None:
            diagnostics.append(unlocated)
            current = None
    return diagnostics


def parse_unlocated(line: str) -> Optional[Diagnostic]:
    """A diagnostic for a known unlocated message line, else None."""
    for pattern, code in UNLOCATED:
        match = pattern.search(line)
        if match:
            return Diagnostic("error", code, line.strip())
    return None


class Compiler:
    """A `clojure-native` binary."""

    def __init__(self, path: Path):
        self.path = Path(path).resolve()
        if not self.path.is_file():
            raise FileNotFoundError(f"compiler not found: {self.path}")
        self.fingerprint = hashlib.sha256(self.path.read_bytes()).hexdigest()[:16]

    def build(self, entry: Path, source_paths: Sequence[Path], out: Path,
              timeout: int = 900, extra: Sequence[str] = ()) -> BuildResult:
        """Compile `entry` to `out`; never raises on compiler failure."""
        cmd = [str(self.path), "build", str(entry), "-o", str(out), *extra]
        for root in source_paths:
            cmd += ["--source-path", str(root)]
        started = time.monotonic()
        try:
            proc = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=timeout)
            log, code = proc.stdout + proc.stderr, proc.returncode
        except subprocess.TimeoutExpired as exc:
            log, code = f"timeout after {timeout}s\n{exc.stdout or ''}{exc.stderr or ''}", -1
        seconds = time.monotonic() - started
        diagnostics = parse_diagnostics(log)
        ok = code == 0 and out.exists() and not any(d.level == "error" for d in diagnostics)
        return BuildResult(ok, code, diagnostics, log, seconds)


def run_program(cmd: Sequence[str], timeout: int, env: Optional[dict] = None,
                cwd: Optional[Path] = None) -> tuple[int, str, str]:
    """Run a program; return `(returncode, stdout, stderr)`, -1 on timeout."""
    try:
        proc = subprocess.run(list(cmd), capture_output=True, text=True, errors="replace", timeout=timeout,
                              env=env, cwd=cwd)
        return proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired as exc:
        out = exc.stdout.decode(errors="replace") if isinstance(exc.stdout, bytes) else (exc.stdout or "")
        err = exc.stderr.decode(errors="replace") if isinstance(exc.stderr, bytes) else (exc.stderr or "")
        return -1, out, err + f"\ntimeout after {timeout}s"
