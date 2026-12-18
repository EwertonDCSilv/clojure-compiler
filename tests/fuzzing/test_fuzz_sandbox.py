"""Contracts for the opt-in Linux runner isolation profile."""

from pathlib import Path
import tempfile
import unittest

from fuzz_sandbox import build_command


class SandboxTests(unittest.TestCase):
    def test_mounts_inputs_read_only_and_allocates_private_scratch(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            root = Path(directory)
            inputs = root / "inputs"
            inputs.mkdir()
            command = build_command("/usr/bin/bwrap", root, [inputs], ("python3", "case.py"))
        for flag in ("--unshare-net", "--unshare-pid", "--clearenv", "--die-with-parent"):
            self.assertIn(flag, command)
        mount = command.index(str(inputs))
        self.assertEqual(command[mount - 1:mount + 2], ["--ro-bind", str(inputs), str(inputs)])
        scratch = command.index("/tmp")
        self.assertEqual(command[scratch - 1], "--tmpfs")
        self.assertEqual(command[-3:], ["--", "python3", "case.py"])

    def test_rejects_existing_host_scratch_as_an_input(self):
        with self.assertRaisesRegex(ValueError, "/tmp"):
            build_command("/usr/bin/bwrap", Path.cwd(), [Path("/tmp")], ("true",))
