#!/usr/bin/env python3
"""Reject machine-local or personal absolute paths in git-tracked files.

Run from the repository root: `python3 scripts/check-local-paths.py`.
Exit status 0 means no forbidden paths were found outside narrow, reviewed
negative-test and spec-illustration allowlist entries.
"""

from __future__ import annotations

from dataclasses import dataclass
import os
import pathlib
import re
import subprocess
import sys
from typing import Mapping, Sequence

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent

RULES: tuple[tuple[str, re.Pattern[str]], ...] = (
    (
        "home-tilde-path",
        re.compile(r"(?<![A-Za-z0-9_./\\-])~(?:[A-Za-z0-9._-]+)?/"),
    ),
    (
        "unix-machine-path",
        re.compile(
            r"(?<![A-Za-z0-9_./\\-])(?:"
            r"/Users/"
            r"|/home/"
            r"|/root/"
            r"|/Volumes/"
            r"|/private/tmp/"
            r"|/private/var/"
            r"|/var/folders/"
            r"|/Library/"
            r"|/opt/homebrew/"
            r"|/mnt/[A-Za-z]/"
            r")"
        ),
    ),
    (
        "file-uri",
        re.compile(r"file:///"),
    ),
    (
        "windows-drive-backslash",
        re.compile(
            r"(?<![A-Za-z0-9_\\])[A-Za-z]:\\"
            r"(?!(?:[nrt0\\'\"](?![A-Za-z0-9._-]*\\)"
            r"|x[0-9a-fA-F]{2}(?![A-Za-z0-9._-]*\\)"
            r"|u(?:\{[0-9a-fA-F]+\}|[0-9a-fA-F]{4})(?![A-Za-z0-9._-]*\\)"
            r"|U[0-9a-fA-F]{8}(?![A-Za-z0-9._-]*\\)))"
            r"[A-Za-z0-9._-]"
        ),
    ),
    (
        "windows-drive-slash",
        re.compile(r"(?<![A-Za-z0-9_:])[A-Za-z]:/(?!/)[A-Za-z0-9._-]+(?:/|$)"),
    ),
    (
        "windows-unc-path",
        re.compile(
            r"(?<![A-Za-z0-9_\\])\\\\[A-Za-z0-9._-]+\\[A-Za-z0-9._$-]+"
            r"(?:\\|(?=$|[\s\"'`\)\],;>]))"
        ),
    ),
)

# Narrow, reviewed exceptions for normative spec illustrations and negative
# tests that assert absolute/drive paths are rejected. Never ignore a whole
# non-checker file; allow only the exact reviewed substring on a matching line.
DEFAULT_ALLOWLIST: Mapping[str, tuple[str, ...]] = {
    "docs/SPEC_continuum-contract-bundle-v1.md": (
        "/Users/<name>/",
    ),
    "crates/ambyte-syntax/tests/contract_bundle.rs": (
        "/Users/example/git/edict/contracts/hello.edict",
        "C:/contracts/hello.edict",
    ),
    "crates/ambyte-syntax/src/canonical.rs": (
        "C:/contracts/main.edict",
    ),
}

# The checker itself and its unit tests necessarily contain literal pattern
# strings and negative test fixtures.
SELF_FILES: frozenset[str] = frozenset(
    {
        "scripts/check-local-paths.py",
        "scripts/tests/check_local_paths_test.py",
    }
)


@dataclass(frozen=True)
class Finding:
    path: str
    line: int
    rule: str
    match: str
    snippet: str


def _is_allowlisted(
    rel_path: str,
    line_text: str,
    match_start: int,
    match_end: int,
    allowlist: Mapping[str, Sequence[str]],
) -> bool:
    allowed_substrings = allowlist.get(rel_path)
    if not allowed_substrings:
        return False
    for allowed in allowed_substrings:
        start = 0
        while True:
            idx = line_text.find(allowed, start)
            if idx < 0:
                break
            if idx <= match_start and match_end <= idx + len(allowed):
                return True
            start = idx + 1
    return False


def scan_text(
    rel_path: str,
    text: str,
    allowlist: Mapping[str, Sequence[str]] = DEFAULT_ALLOWLIST,
) -> list[Finding]:
    findings: list[Finding] = []
    for line_no, line_text in enumerate(text.splitlines(), start=1):
        for rule_name, pattern in RULES:
            for m in pattern.finditer(line_text):
                if _is_allowlisted(rel_path, line_text, m.start(), m.end(), allowlist):
                    continue
                findings.append(
                    Finding(
                        path=rel_path,
                        line=line_no,
                        rule=rule_name,
                        match=m.group(0),
                        snippet=line_text.strip(),
                    )
                )
    return findings


def tracked_files(repo_root: pathlib.Path) -> list[str]:
    result = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=repo_root,
        check=True,
        stdout=subprocess.PIPE,
    )
    raw = result.stdout.decode("utf-8", errors="surrogateescape")
    return [entry for entry in raw.split("\0") if entry]


def scan_repo(
    repo_root: pathlib.Path = REPO_ROOT,
    allowlist: Mapping[str, Sequence[str]] = DEFAULT_ALLOWLIST,
    skip_files: frozenset[str] = SELF_FILES,
) -> list[Finding]:
    findings: list[Finding] = []
    for rel_path in tracked_files(repo_root):
        if rel_path in skip_files:
            continue
        full_path = repo_root / rel_path
        if full_path.is_symlink():
            # Never follow symlinks outside the checkout; inspect the tracked
            # link destination text itself.
            target_text = os.readlink(full_path)
            findings.extend(scan_text(rel_path, target_text, allowlist=allowlist))
            continue
        if not full_path.is_file():
            continue
        raw = full_path.read_bytes()
        if b"\x00" in raw:
            continue
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            continue
        findings.extend(scan_text(rel_path, text, allowlist=allowlist))
    return findings


def main() -> int:
    findings = scan_repo()
    if not findings:
        return 0
    print(
        f"Found {len(findings)} forbidden machine-local/absolute path(s) in tracked files:",
        file=sys.stderr,
    )
    for f in findings:
        print(
            f"  {f.path}:{f.line}: [{f.rule}] matched {f.match!r} -> {f.snippet}",
            file=sys.stderr,
        )
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
