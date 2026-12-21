"""Select CI jobs from a complete Git diff and validate their conclusions."""

import json
import os
import subprocess
import sys

RUST = ('rust', 'release-dates', 'windows-lawpack-containment', 'supply-chain')


def route(paths):
    rust = book = False
    for path in paths:
        if path.startswith(b'book/') or path == b'.github/workflows/book.yml':
            book = True
        elif path.startswith((b'crates/', b'xtask/')) or path in (b'Cargo.toml', b'Cargo.lock'):
            rust = True
        else:
            return True, True
    return (rust, book) if rust or book else (True, True)


def detect(revision, cwd=None):
    # Both sides of a rename matter. Keep filenames as NUL-delimited bytes.
    diff = subprocess.run(
        ['git', 'diff', '--name-only', '--no-renames', '-z', revision, '--'],
        cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    if diff.returncode:
        print('::warning::Diff unavailable, running both suites.', file=sys.stderr)
        return True, True
    return route(diff.stdout.rstrip(b'\0').split(b'\0'))


def passes(needs, pr):
    outputs = needs['changes'].get('outputs', {})
    flags = outputs.get('rust'), outputs.get('book')
    if flags not in [('true', 'false'), ('false', 'true'), ('true', 'true')]:
        return False
    expected = {job: flags[0] == 'true' for job in RUST}
    expected.update({'changes': True, 'local-paths': True, 'book': flags[1] == 'true', 'pr-changelog': pr})
    actual = {job: data['result'] for job, data in needs.items()}
    return actual == {job: 'success' if active else 'skipped' for job, active in expected.items()}


if __name__ == '__main__':
    pr = os.environ['GITHUB_EVENT_NAME'] == 'pull_request'
    if sys.argv[1] == 'gate':
        results = json.loads(os.environ['NEEDS'])
        print({job: data['result'] for job, data in results.items()})
        sys.exit(0 if passes(results, pr) else 1)
    if sys.argv[1] != 'detect':
        sys.exit('Expected detect or gate')

    if os.environ["GITHUB_EVENT_NAME"] == "workflow_dispatch":
        print("rust=false\nbook=true")
        sys.exit(0)
    base, head = os.environ['BASE'], os.environ['HEAD']
    rust, book = detect(base + ('...' if pr else '..') + head) if base and head else (True, True)
    print(f'rust={str(rust).lower()}')
    print(f'book={str(book).lower()}')
