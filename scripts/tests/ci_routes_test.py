import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ci_routes as ci


class Routes(unittest.TestCase):
    def test_paths(self):
        self.assertEqual(ci.route([b'book/a\nb', b'.github/workflows/book.yml']), (False, True))
        self.assertEqual(ci.route([b'Cargo.lock', b'crates/a.rs']), (True, False))
        for paths in ([], [b'bookish/a'], [b'book/a', b'xtask/a'], [b'.github/workflows/ci.yml']):
            self.assertEqual(ci.route(paths), (True, True))

    def test_git_paths(self):
        with tempfile.TemporaryDirectory() as tmp:
            def git(*args):
                subprocess.run(['git', *args], cwd=tmp, check=True, capture_output=True)

            git('init')
            git('config', 'user.email', 'test@example.org')
            git('config', 'user.name', 'Test')
            root = Path(tmp)
            (root / 'book').mkdir()
            (root / 'Cargo.lock').touch()
            git('add', '.')
            git('commit', '-m', 'base')
            git('mv', 'Cargo.lock', 'book/a\nb')
            git('commit', '-m', 'move')
            for rev in ('HEAD^..HEAD', 'HEAD..HEAD^', 'HEAD^...HEAD', 'missing..HEAD'):
                self.assertEqual(ci.detect(rev, tmp), (True, True))
            git('rm', 'book/a\nb')
            git('commit', '-m', 'delete')
            self.assertEqual(ci.detect('HEAD^..HEAD', tmp), (False, True))

    def test_gate(self):
        for rust, book in [(True, False), (False, True), (True, True)]:
            for pr in (False, True):
                needs = {
                    'changes': {'result': 'success', 'outputs': {
                        'rust': str(rust).lower(), 'book': str(book).lower()}},
                    'local-paths': {'result': 'success'},
                }
                for job, active in [('book', book), ('pr-changelog', pr),
                                    *((job, rust) for job in ci.RUST)]:
                    needs[job] = {'result': 'success' if active else 'skipped'}
                self.assertTrue(ci.passes(needs, pr))
                for job, data in needs.items():
                    for result in {'success', 'failure', 'cancelled', 'skipped'} - {data['result']}:
                        self.assertFalse(ci.passes({**needs, job: {'result': result}}, pr))
                for invalid in ({}, {'rust': 'false', 'book': 'false'}, {'rust': '0', 'book': 'true'}):
                    needs['changes']['outputs'] = invalid
                    self.assertFalse(ci.passes(needs, pr))


if __name__ == '__main__':
    unittest.main()
