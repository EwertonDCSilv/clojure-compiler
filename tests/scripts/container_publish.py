"""Publication policy and tag preservation with a fake registry and Docker CLI."""

import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch


PUBLISH = Path(__file__).resolve().parents[2] / "scripts/publish-container.sh"
SHA = "a" * 40
REGISTRY = "ghcr.io/ewertondcsilv/clojure-compiler"
DOCKER = r'''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
args = sys.argv[1:]
if args[0] == "--config":
    args = args[2:]
with open(os.environ["CALLS"], "a") as log:
    log.write(json.dumps(args) + "\n")
if args[:2] == ["image", "inspect"]:
    fmt = args[-1]
    if "revision" in fmt:
        print(os.environ.get("IMAGE_REVISION", "a" * 40))
    elif "source" in fmt:
        print("https://github.com/EwertonDCSilv/clojure-compiler")
    elif "RepoDigests" in fmt:
        print(json.dumps(["ghcr.io/ewertondcsilv/clojure-compiler@sha256:digest"]))
    else:
        print(os.environ.get("PULLED_ID", "sha256:tested") if ":sha-" in args[2] else "sha256:tested")
elif args[:2] == ["manifest", "inspect"]:
    remote = os.environ.get("REMOTE", "missing")
    if remote in ("missing", "error"):
        print("manifest unknown" if remote == "missing" else "registry unavailable", file=sys.stderr)
        sys.exit(1)
    print(json.dumps({"config": {"digest": "sha256:tested" if remote == "same" else "sha256:other"}}))
elif args[0] == "login":
    assert sys.stdin.read() == "test-token"
'''


class ContainerPublication(unittest.TestCase):
    """Untrusted runs cannot authenticate; SHA collisions cannot change releases."""

    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory()
        self.addCleanup(self.scratch.cleanup)
        self.root = Path(self.scratch.name)
        (self.root / "bin").mkdir()
        docker = self.root / "bin/docker"
        docker.write_text(DOCKER)
        docker.chmod(0o755)
        (self.root / "scripts").mkdir()
        smoke = self.root / "scripts/test-container.sh"
        smoke.write_text('#!/bin/sh\nprintf \'["smoke", "%s"]\\n\' "$1" >> "$CALLS"\nexit "${SMOKE_EXIT:-0}"\n')
        smoke.chmod(0o755)
        self.env = dict(os.environ, PATH=f"{self.root}/bin:{os.environ['PATH']}",
                        CALLS=str(self.root / "calls"), GHCR_TOKEN="test-token",
                        GITHUB_EVENT_NAME="push", GITHUB_REF="refs/heads/master",
                        GITHUB_REPOSITORY="EwertonDCSilv/clojure-compiler",
                        GITHUB_SHA=SHA, GITHUB_ACTOR="publisher")
        self.env.pop("GITHUB_STEP_SUMMARY", None)
        # Hooks export repository-local variables that override subprocess cwd.
        local_vars = subprocess.check_output(
            ["git", "rev-parse", "--local-env-vars"], text=True).splitlines()
        for name in local_vars:
            self.env.pop(name, None)

    def run_publish(self, **env):
        """Run the real publisher against the fake CLI and return its effects."""
        calls = self.root / "calls"
        calls.unlink(missing_ok=True)
        result = subprocess.run(["bash", str(PUBLISH)], cwd=self.root,
                                env=dict(self.env, **env), capture_output=True, text=True)
        effects = [json.loads(line) for line in calls.read_text().splitlines()] if calls.exists() else []
        return result, effects

    def test_untrusted_events_never_touch_docker(self):
        for env in ({"GITHUB_EVENT_NAME": "pull_request"},
                    {"GITHUB_REF": "refs/heads/feature/612-image"},
                    {"GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_REF": "refs/tags/v1"},
                    {"GITHUB_REPOSITORY": "someone/fork"}, {"GITHUB_SHA": "invalid"}):
            with self.subTest(env=env):
                result, calls = self.run_publish(**env)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertEqual(calls, [])

    def test_trusted_events_verify_before_promoting_edge(self):
        for event in ("push", "workflow_dispatch"):
            with self.subTest(event=event):
                result, calls = self.run_publish(GITHUB_EVENT_NAME=event)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual([c for c in calls if c[0] == "push"],
                                 [["push", f"{REGISTRY}:sha-{SHA}"], ["push", f"{REGISTRY}:edge"]])
                self.assertLess(calls.index(["pull", f"{REGISTRY}:sha-{SHA}"]),
                                calls.index(["smoke", f"{REGISTRY}:sha-{SHA}"]))
                self.assertLess(calls.index(["smoke", f"{REGISTRY}:sha-{SHA}"]),
                                calls.index(["push", f"{REGISTRY}:edge"]))

    def test_identical_sha_is_idempotent(self):
        result, calls = self.run_publish(REMOTE="same")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual([c for c in calls if c[0] == "push"], [["push", f"{REGISTRY}:edge"]])

    def test_collision_and_registry_failure_do_not_push(self):
        for remote in ("other", "error"):
            with self.subTest(remote=remote):
                result, calls = self.run_publish(REMOTE=remote)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertFalse(any(c[0] == "push" for c in calls))
                self.assertIn("outra imagem" if remote == "other" else "unavailable", result.stderr)

    def test_wrong_revision_never_authenticates(self):
        result, calls = self.run_publish(IMAGE_REVISION="b" * 40)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(any(c[0] == "login" for c in calls))

    def test_wrong_pulled_image_cannot_promote_edge(self):
        result, calls = self.run_publish(PULLED_ID="sha256:other")
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn(["push", f"{REGISTRY}:edge"], calls)

    def test_failed_registry_smoke_cannot_promote_edge(self):
        result, calls = self.run_publish(SMOKE_EXIT="7")
        self.assertEqual(result.returncode, 7, result.stderr)
        self.assertNotIn(["push", f"{REGISTRY}:edge"], calls)

    def tag_revision(self, merged=True):
        """Create an isolated commit graph with an origin/master reference."""
        git = ["git", "-c", "user.name=Container test", "-c",
               "user.email=container@example.invalid", "-c", "commit.gpgsign=false"]
        subprocess.run(git + ["init", "--quiet", "--object-format=sha1"],
                       cwd=self.root, env=self.env, check=True, capture_output=True)
        subprocess.run(git + ["commit", "--allow-empty", "--quiet", "-m", "master"],
                       cwd=self.root, env=self.env, check=True, capture_output=True)
        subprocess.run(git + ["update-ref", "refs/remotes/origin/master", "HEAD"],
                       cwd=self.root, env=self.env, check=True, capture_output=True)
        if not merged:
            subprocess.run(git + ["commit", "--allow-empty", "--quiet", "-m", "unmerged"],
                           cwd=self.root, env=self.env, check=True, capture_output=True)
        return subprocess.check_output(git + ["rev-parse", "HEAD"],
                                       cwd=self.root, env=self.env, text=True).strip()

    def test_pushed_git_tag_publishes_matching_image_without_moving_edge(self):
        revision = self.tag_revision()
        for tag, latest in (("v1.2.3", True), ("v1.2.3-rc.1", False), ("nightly", False)):
            with self.subTest(tag=tag):
                result, calls = self.run_publish(GITHUB_REF=f"refs/tags/{tag}",
                                                GITHUB_SHA=revision, IMAGE_REVISION=revision)
                self.assertEqual(result.returncode, 0, result.stderr)
                pushes = [["push", f"{REGISTRY}:{tag}"]]
                if latest:
                    pushes.append(["push", f"{REGISTRY}:latest"])
                self.assertEqual([c for c in calls if c[0] == "push"], pushes)
                self.assertIn(["smoke", f"{REGISTRY}:{tag}"], calls)

    def test_newest_stable_release_promotes_latest_after_smoke(self):
        revision = self.tag_revision()
        self.git_tag("v1.10.0")
        result, calls = self.run_publish(GITHUB_REF="refs/tags/v1.9.0",
                                        GITHUB_SHA=revision, IMAGE_REVISION=revision)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn(["push", f"{REGISTRY}:latest"], calls)
        result, calls = self.run_publish(GITHUB_REF="refs/tags/v1.10.0",
                                        GITHUB_SHA=revision, IMAGE_REVISION=revision)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertLess(calls.index(["smoke", f"{REGISTRY}:v1.10.0"]),
                        calls.index(["push", f"{REGISTRY}:latest"]))
        result, calls = self.run_publish(GITHUB_REF="refs/tags/v1.10.0", SMOKE_EXIT="7",
                                        GITHUB_SHA=revision, IMAGE_REVISION=revision)
        self.assertEqual(result.returncode, 7, result.stderr)
        self.assertNotIn(["push", f"{REGISTRY}:latest"], calls)

    def test_master_never_moves_latest(self):
        result, calls = self.run_publish()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn(["push", f"{REGISTRY}:latest"], calls)

    def git_tag(self, name):
        """Create lightweight tag `name` at HEAD of the isolated repository."""
        subprocess.run(["git", "tag", name], cwd=self.root, env=self.env,
                       check=True, capture_output=True)

    def test_git_hook_environment_cannot_redirect_fixture_or_publisher(self):
        """Hook-local Git variables cannot redirect commits or ancestry checks."""
        local_vars = subprocess.check_output(
            ["git", "rev-parse", "--local-env-vars"], text=True).splitlines()
        hook_env = {key: value for key, value in os.environ.items() if key not in local_vars}
        foreign = self.root / "foreign"
        foreign.mkdir()
        hook_env.update(GIT_DIR=str(foreign / ".git"), GIT_WORK_TREE=str(foreign))
        with patch.dict(os.environ, hook_env, clear=True):
            fixture = ContainerPublication()
            try:
                fixture.setUp()
                revision = fixture.tag_revision()
                self.assertTrue((fixture.root / ".git").is_dir())
                self.assertFalse((foreign / ".git").exists())
                result, calls = fixture.run_publish(GITHUB_REF="refs/tags/v1.2.3",
                                                    GITHUB_SHA=revision, IMAGE_REVISION=revision)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn(["push", f"{REGISTRY}:v1.2.3"], calls)
            finally:
                fixture.doCleanups()

    def test_unmerged_tag_cannot_authenticate(self):
        revision = self.tag_revision(merged=False)
        result, calls = self.run_publish(GITHUB_REF="refs/tags/v1.2.3",
                                        GITHUB_SHA=revision, IMAGE_REVISION=revision)
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn("master", result.stderr)
        self.assertEqual(calls, [])

    def test_reserved_and_incompatible_git_tags_cannot_authenticate(self):
        for tag in ("edge", "latest", f"sha-{SHA}", "release/1.2.3", "v1.2.3+meta", "v" * 129):
            with self.subTest(tag=tag):
                result, calls = self.run_publish(GITHUB_REF=f"refs/tags/{tag}")
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertEqual(calls, [])

    def test_git_tag_collision_never_replaces_an_image(self):
        revision = self.tag_revision()
        result, calls = self.run_publish(GITHUB_REF="refs/tags/v1.2.3", REMOTE="other",
                                        GITHUB_SHA=revision, IMAGE_REVISION=revision)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("outra imagem", result.stderr)
        self.assertFalse(any(c[0] == "push" for c in calls))


if __name__ == "__main__":
    unittest.main()
