#!/usr/bin/env python3
"""Unit tests for scripts/check-local-paths.py."""

import importlib.util
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT_PATH = pathlib.Path(__file__).resolve().parent.parent / "check-local-paths.py"


def load_module():
    spec = importlib.util.spec_from_file_location("check_local_paths", SCRIPT_PATH)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"unable to load {SCRIPT_PATH}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


class LocalPathCheckerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.checker = load_module()

    def scan(self, text: str, rel_path: str = "docs/example.md"):
        return self.checker.scan_text(rel_path, text)

    def test_detects_tilde_home_paths(self):
        cases = [
            "- `~/git/blog/continuum-yolo-edict-runtime-neutral-design.md`",
            "~/agy-readings/aion-overview.md",
            "path = '~/git/jim/jedit'",
            'open("~alice/notes.md")',
        ]
        for line in cases:
            with self.subTest(line=line):
                findings = self.scan(line)
                self.assertEqual(len(findings), 1, f"expected 1 finding for {line!r}, got {findings}")

    def test_detects_unix_and_macos_machine_local_paths(self):
        cases = [
            "The note is /Users/alice/git/repo/doc.md",
            "ROOT=Path('/Users/j/git/edict-study-feedback')",
            "See /home/alice/work/file.txt",
            "Check /root/.ssh/config",
            "Mounted at /Volumes/Backup/data",
            "Temp at /private/tmp/scratch/out.txt",
            "Temp at /private/var/folders/xx/yy",
            "Temp at /var/folders/ab/cd/T/foo",
            "Cache at /Library/Caches/tool",
            "Brew at /opt/homebrew/bin/rg",
            "WSL at /mnt/c/Users/alice/repo",
            "Link: file:///Users/alice/doc.md",
        ]
        for line in cases:
            with self.subTest(line=line):
                findings = self.scan(line)
                self.assertGreaterEqual(len(findings), 1, f"expected finding for {line!r}")

    def test_detects_windows_drive_and_unc_paths(self):
        cases = [
            r"C:\Users\alice\git\ambyte\README.md",
            r"D:\work\project\file.txt",
            r"C:\x64\secret.md",
            r"C:\u1234\secret.md",
            "C:/Users/alice/repo/file.md",
            "C:/users/alice/file.md",
            "E:/projects/private/file.md",
            "C:/contracts/hello.edict",
            r"\\fileserver\share\notes.md",
            r"\\fileserver\share",
            r"\\fileserver\C$",
        ]
        for line in cases:
            with self.subTest(line=line):
                findings = self.scan(line)
                self.assertGreaterEqual(len(findings), 1, f"expected finding for {line!r}")

    def test_ignores_safe_non_local_patterns(self):
        safe_lines = [
            "Bytes used for world/root/snapshot are opaque target-defined identifiers.",
            "https://example.com/~alice/docs/index.html",
            "http://example.com/Users/guide",
            'assert_eq!(err.kind, kind, "wrong error for source:\\n{src}");',
            'let b = b"\\n\\r\\t\\x00";',
            "RUN apt-get update && rm -rf /var/lib/apt/lists/*",
            "contracts/jedit/rope.graphql",
            "docs/SPEC_edict-language-v1.md",
            "sha256:6877b7b3a0b79cb56c06a9eb070310683e7a57bffdf8eccec7cabdac9db201d9",
        ]
        for line in safe_lines:
            with self.subTest(line=line):
                findings = self.scan(line)
                self.assertEqual(findings, [], f"unexpected finding for safe line {line!r}: {findings}")

    def test_allowlist_is_scoped_to_exact_substring_not_whole_file(self):
        allowlist = {
            "docs/SPEC_continuum-contract-bundle-v1.md": ("/Users/<name>/",),
        }
        allowed = self.checker.scan_text(
            "docs/SPEC_continuum-contract-bundle-v1.md",
            "- never contains an absolute machine path such as `/Users/<name>/...`.",
            allowlist=allowlist,
        )
        self.assertEqual(allowed, [])

        disallowed = self.checker.scan_text(
            "docs/SPEC_continuum-contract-bundle-v1.md",
            "- leaked path `/Users/alice/secret.md`",
            allowlist=allowlist,
        )
        self.assertEqual(len(disallowed), 1)

    def test_scan_repo_checks_tracked_files_and_skips_binary(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = pathlib.Path(tmp)
            subprocess.run(["git", "init", "--quiet"], cwd=repo, check=True)
            (repo / "clean.md").write_text("docs/example.md\n", encoding="utf-8")
            (repo / "bad.md").write_text("See ~/git/private/note.md\n", encoding="utf-8")
            (repo / "binary.bin").write_bytes(b"\x00\x01/Users/alice/ignored\xff")
            subprocess.run(["git", "add", "."], cwd=repo, check=True)

            findings = self.checker.scan_repo(repo, allowlist={})
            self.assertEqual(len(findings), 1)
            self.assertEqual(findings[0].path, "bad.md")
            self.assertEqual(findings[0].line, 1)

    def test_scan_repo_checks_symlink_target_without_following_outside_repo(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = pathlib.Path(tmp)
            outside = base / "outside.txt"
            outside.write_text("Leaked ~/git/outside-secret.md\n", encoding="utf-8")

            repo = base / "repo"
            repo.mkdir()
            subprocess.run(["git", "init", "--quiet"], cwd=repo, check=True)
            # Symlink to a relative path outside the repo: target text is clean,
            # and scanner must NOT follow it to read outside.txt.
            os.symlink("../outside.txt", repo / "rel-link.txt")
            # Symlink whose stored target itself contains a machine-local path.
            os.symlink("/Users/alice/private/doc.md", repo / "abs-link.txt")
            subprocess.run(["git", "add", "."], cwd=repo, check=True)

            findings = self.checker.scan_repo(repo, allowlist={})
            self.assertEqual(len(findings), 1)
            self.assertEqual(findings[0].path, "abs-link.txt")
            self.assertEqual(findings[0].rule, "unix-machine-path")


if __name__ == "__main__":
    unittest.main()
