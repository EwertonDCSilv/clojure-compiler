#!/usr/bin/env python3
"""Contracts for the build configuration that benchmark reports record (#1474).

A fake compiler answers `build --print-build-config` with the pipeline it was
given, and a wrapper injects `--ir-pipeline integral` into `build`, as the
integral-pipeline wrappers of the IR plan do. The helper must report what the
wrapper injected, mark a changed tree as `dirty`, and say `unavailable` for a
compiler older than the flag. The cracking runner, which also serves Cormen
and Exercism, must write the same lines next to its CSV.
"""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[2]
HELPER = ROOT / "benchmarks/build-config.sh"
RUNNER = ROOT / "benchmarks/cracking/run.sh"

# Prints the configuration of `build --print-build-config`, or builds an
# executable that prints the expected checksum.
FAKE_COMPILER = r"""#!/usr/bin/env bash
set -eu
if [[ " $* " == *" --print-build-config "* ]]; then
  pipeline=direct previous=""
  for argument in "$@"; do
    [[ "$previous" == --ir-pipeline ]] && pipeline="$argument"
    previous="$argument"
  done
  printf 'ir_pipeline=%s\nir_opt=none\narguments=%s\n' "$pipeline" "${*:2}"
  exit 0
fi
printf '#!/usr/bin/env bash\necho 42\n' > "$4"
chmod +x "$4"
"""

# Injects --ir-pipeline integral into `build`, like the IR-plan wrappers.
WRAPPER = r"""#!/usr/bin/env bash
if [[ "$1" == build ]]; then exec "{real}" "$@" --ir-pipeline integral; fi
exec "{real}" "$@"
"""

# A compiler that predates --print-build-config.
OLD_COMPILER = """#!/usr/bin/env bash
echo "opção de build desconhecida: $2" >&2
exit 1
"""


def without_repository_variables():
    """The environment without the variables that bind Git to one repository.

    Git exports `GIT_DIR` and its siblings to hooks; `git -C` does not
    override them, so a command meant for a scratch repository would act on
    the one the hook runs for.
    """
    names = subprocess.run(["git", "rev-parse", "--local-env-vars"],
                           capture_output=True, text=True, check=True).stdout.split()
    return {name: value for name, value in os.environ.items() if name not in names}


def executable(path, text):
    """Writes the executable script `text` at `path` and returns the path."""
    path.write_text(text)
    path.chmod(0o755)
    return path


class BuildConfig(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.real = executable(self.root / "clojure-native", FAKE_COMPILER)
        self.wrapper = executable(self.root / "integral-clojure-native",
                                  WRAPPER.format(real=self.real))
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.git("init", "-q")
        self.git("-c", "user.name=t", "-c", "user.email=t@example.invalid",
                 "commit", "-q", "--allow-empty", "-m", "base")

    def tearDown(self):
        self.tmp.cleanup()

    def git(self, *args):
        subprocess.run(["git", "-C", str(self.repo), *args], check=True,
                       env=without_repository_variables())

    def helper(self, command):
        """The output of `command` run in bash after sourcing the helper."""
        result = subprocess.run(["bash", "-c", f'source "{HELPER}"; {command}'],
                                capture_output=True, text=True, check=True,
                                env=without_repository_variables())
        return result.stdout

    def test_a_wrapper_flag_shows_up_in_the_lines_and_the_summary(self):
        lines = self.helper(f'build_config_lines candidate "{self.wrapper}" --ir-opt none')
        self.assertIn(f"candidate_compiler={self.wrapper}\n", lines)
        self.assertRegex(lines, r"candidate_compiler_sha256=[0-9a-f]{64}\n")
        self.assertIn("candidate_ir_pipeline=integral\n", lines)
        self.assertIn("candidate_arguments=--print-build-config --ir-opt none "
                      "--ir-pipeline integral\n", lines)
        summary = self.helper(f'build_config_summary candidate "{self.wrapper}"')
        self.assertRegex(summary, rf"^{self.wrapper} \(sha256 [0-9a-f]{{16}}; "
                         r"ir_pipeline=integral, ir_opt=none\)\n$")

    def test_a_compiler_without_the_flag_is_unavailable(self):
        old = executable(self.root / "old-clojure-native", OLD_COMPILER)
        lines = self.helper(f'build_config_lines control "{old}"')
        self.assertTrue(lines.endswith("control_build_config=unavailable\n"), lines)

    def test_a_changed_tree_is_dirty(self):
        self.assertIn("git_worktree=clean\n", self.helper(f'git_state_lines "{self.repo}"'))
        self.assertNotIn("-dirty", self.helper(f'git_revision_label "{self.repo}"'))
        (self.repo / "changed.txt").write_text("x\n")
        self.assertIn("git_worktree=dirty\n", self.helper(f'git_state_lines "{self.repo}"'))
        self.assertTrue(self.helper(f'git_revision_label "{self.repo}"').endswith("-dirty\n"))

    def test_the_cracking_runner_writes_the_metadata_next_to_its_csv(self):
        suite = self.repo / "benchmarks/suite"
        (suite / "01-chapter").mkdir(parents=True)
        (suite / "01-chapter/a.clj").write_text("(ns a)\n(benchmark 4)\n")
        (suite / "expected.tsv").write_text("01-chapter/a.clj\t42\n")
        csv_path = self.root / "out/run.csv"
        env = {"PATH": os.environ["PATH"], "HOME": str(self.root), "TMPDIR": "/tmp",
               "CLJN_BENCHMARK_SUITE_DIR": str(suite)}
        result = subprocess.run([str(RUNNER), "--compiler", str(self.wrapper),
                                 "--csv", str(csv_path)], cwd=ROOT, env=env,
                                capture_output=True, text=True, check=False)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        metadata = (self.root / "out/run.metadata.txt").read_text()
        self.assertIn("git_worktree=dirty\n", metadata)
        self.assertIn(f"compiler={self.wrapper}\n", metadata)
        self.assertIn("ir_pipeline=integral\n", metadata)
        self.assertIn("arguments=--print-build-config --ir-opt none "
                      "--ir-pipeline integral\n", metadata)


class InsideAGitHook(unittest.TestCase):
    """The contracts hold when a Git hook exports `GIT_DIR` (#1525).

    `pre-push` runs these tests with the variables that point Git at the
    repository being pushed. A sentinel repository stands in for it: the
    tests must pass and leave its `HEAD` where it was.
    """

    def test_the_contracts_ignore_the_repository_of_the_hook(self):
        with tempfile.TemporaryDirectory() as tmp:
            sentinel = Path(tmp)
            subprocess.run(["git", "-C", tmp, "init", "-q"], check=True,
                           env=without_repository_variables())
            subprocess.run(["git", "-C", tmp, "-c", "user.name=s",
                            "-c", "user.email=s@example.invalid",
                            "commit", "-q", "--allow-empty", "-m", "sentinel"],
                           check=True, env=without_repository_variables())
            head = sentinel_head(sentinel)
            hook = {"GIT_DIR": str(sentinel / ".git"), "GIT_WORK_TREE": tmp}
            saved = {name: os.environ.get(name) for name in hook}
            os.environ.update(hook)
            try:
                with open(os.devnull, "w", encoding="utf-8") as quiet:
                    result = unittest.TextTestRunner(stream=quiet).run(
                        unittest.defaultTestLoader.loadTestsFromTestCase(BuildConfig))
            finally:
                for name, value in saved.items():
                    if value is None:
                        os.environ.pop(name, None)
                    else:
                        os.environ[name] = value
            self.assertTrue(result.wasSuccessful(),
                            [str(test) for test, _ in result.failures + result.errors])
            self.assertEqual(sentinel_head(sentinel), head)


def sentinel_head(repository):
    """The commit at `HEAD` of `repository`, read without the hook's variables."""
    return subprocess.run(["git", "-C", str(repository), "rev-parse", "HEAD"],
                          capture_output=True, text=True, check=True,
                          env=without_repository_variables()).stdout


if __name__ == "__main__":
    unittest.main()
