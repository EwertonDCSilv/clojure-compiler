"""Launch fuzz runners with read-only inputs, private networking and bounded CPU."""

import argparse
import os
from pathlib import Path
import resource
import shutil

from run_semantic import require_memory_limit


SYSTEM_ROOTS = ("/usr", "/etc", "/bin", "/lib", "/lib64", "/sbin", "/sys/fs/cgroup")
PRIVATE_ROOTS = {Path(name) for name in ("/", "/dev", "/proc", "/run", "/sys", "/tmp")}


def input_mounts(paths):
    """Resolve explicit inputs without allowing an override of private roots."""
    for path in dict.fromkeys(Path(item).resolve(strict=True) for item in paths):
        if path in PRIVATE_ROOTS or any(
            path.is_relative_to(root) for root in PRIVATE_ROOTS - {Path("/"), Path("/tmp")}
        ):
            raise ValueError(f"montagem de entrada inválida: {path}")
        yield path


def build_command(bwrap, cwd, inputs, command, classpath=None):
    """Build a read-only execution tree with a fresh writable temporary directory."""
    args = [
        bwrap, "--die-with-parent", "--unshare-pid", "--unshare-net", "--unshare-ipc",
        "--unshare-uts", "--hostname", "cljn-fuzz", "--clearenv",
        "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/run", "--tmpfs", "/tmp",
        "--setenv", "HOME", "/tmp", "--setenv", "TMPDIR", "/tmp",
        "--setenv", "LANG", "C.UTF-8", "--setenv", "TZ", "UTC",
        "--setenv", "PATH", "/usr/bin:/bin", "--setenv", "PYTHONDONTWRITEBYTECODE", "1",
    ]
    for root in SYSTEM_ROOTS:
        path = Path(root)
        if path.is_symlink():
            args.extend(("--symlink", str(path.readlink()), root))
        elif path.exists():
            args.extend(("--ro-bind", root, root))
    for path in input_mounts((cwd, *inputs)):
        args.extend(("--ro-bind", str(path), str(path)))
    if classpath:
        args.extend(("--setenv", "CLOJURE_CLASSPATH", classpath))
    return [*args, "--chdir", str(cwd), "--", *command]


def limit_cpu(seconds):
    """Set inheritable per-process CPU limits while preserving stricter parent limits."""
    old_soft, old_hard = resource.getrlimit(resource.RLIMIT_CPU)
    hard = seconds + 1 if old_hard == resource.RLIM_INFINITY else min(seconds + 1, old_hard)
    soft = min(seconds, hard) if old_soft == resource.RLIM_INFINITY else min(seconds, hard, old_soft)
    resource.setrlimit(resource.RLIMIT_CPU, (soft, hard))


def main():
    """Validate memory containment and replace the launcher with the sandbox."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cpu-seconds", type=int, default=30)
    parser.add_argument("--read-only", type=Path, action="append", default=[])
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command or not 1 <= args.cpu_seconds <= 3600:
        parser.error("forneça um comando e cpu-seconds entre 1 e 3600")
    bwrap = shutil.which("bwrap")
    if bwrap is None:
        parser.error("Bubblewrap (bwrap) não está disponível")
    try:
        require_memory_limit()
        invocation = build_command(
            bwrap, Path.cwd(), args.read_only, command, os.environ.get("CLOJURE_CLASSPATH"),
        )
        limit_cpu(args.cpu_seconds)
        os.execv(bwrap, invocation)
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
