import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from version import WORKFLOW, next_version, release_version


class ReleaseVersions(unittest.TestCase):
    def test_rules(self):
        examples = [
            ("0.1.0-beta", ["docs: usage", "ci: use Node 22"], "0.1.1-beta"),
            ("0.1.1-beta", ["fix: reload", "feat(ui): search"], "0.2.0-beta"),
            ("0.2.0-beta", ["fix(index)!: migrate"], "0.3.0-beta"),
            ("0.2.0-beta", ["release: 1.0.0", "feat!: migrate"], "1.0.0"),
            ("1.0.0", ["feat: search", "fix: format\n\nBREAKING CHANGE: new layout"], "2.0.0"),
            ("1.0.0", ["feat(index): search"], "1.1.0"),
            ("1.1.0", ["docs: install"], "1.1.1"),
        ]
        for previous, messages, expected in examples:
            with self.subTest(previous=previous, messages=messages):
                self.assertEqual(next_version(previous, messages), expected)

    def test_overlapping_pushes_and_retries(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp.name)

        def git(*args):
            return subprocess.check_output(["git", *args], text=True).strip()

        def commit(subject):
            git("commit", "--allow-empty", "-qm", subject)
            return git("rev-parse", "HEAD")

        git("init", "-q")
        git("config", "user.name", "Release test")
        git("config", "user.email", "test@example.invalid")
        initial = commit("init")
        workflow = Path(WORKFLOW)
        workflow.parent.mkdir(parents=True)
        workflow.touch()
        git("add", WORKFLOW)
        first = commit("ci: release")
        commit("docs: instructions")
        second = commit("feat: search")
        third = commit("ci: update runner")
        boundaries = {first: initial, second: first, third: second}

        def version(head):
            return release_version(boundaries[head], head, boundaries.get)

        # A failed first build leaves the starting version available for a fixed push.
        self.assertEqual(version(first), "0.1.0-beta")
        self.assertEqual(version(second), "0.1.0-beta")
        git("tag", "-a", "v0.1.0-beta", first, "-m", "first")
        self.assertEqual(version(third), "0.2.1-beta")
        self.assertEqual(version(second), "0.2.0-beta")
        git("tag", "v0.2.1-beta", third)
        self.assertEqual(version(second), "0.2.0-beta")
        self.assertEqual(version(third), "0.2.1-beta")
        self.assertEqual(version(first), "0.1.0-beta")

        skipped = commit("feat: skipped build")
        after = commit("docs: instructions")
        self.assertEqual(release_version(skipped, after, boundaries.get), "0.3.0-beta")
