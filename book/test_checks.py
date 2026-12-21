"""Exercise the validators against small, intentionally adversarial editions."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

import pymupdf as pdf


class BookChecks(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / 'build').mkdir()
        for name in ['verify.py', 'check_html.py', 'fences.py']:
            if Path(name).exists():
                shutil.copy(name, self.root)

    def run_check(self, script):
        return subprocess.run([sys.executable, script], cwd=self.root,
                              capture_output=True, text=True)

    def test_indented_examples_match_pandoc(self):
        from fences import examples
        import json
        for width in range(4):
            for marker in ('```', '~~~~'):
                with self.subTest(width=width, marker=marker):
                    pad = ' ' * width
                    source = (f'{pad}{marker}sh\n{pad}first\n one\n'
                              f'{pad}  nested\n\ttab\n\nzero\n  {marker}\n')
                    data = subprocess.check_output(
                        ['pandoc', '-f', 'gfm', '-t', 'json'], input=source, text=True)
                    block, = json.loads(data)['blocks']
                    self.assertEqual(block['t'], 'CodeBlock')
                    self.assertEqual(list(examples(source)), [block['c'][1]])
        self.assertEqual(list(examples('    ```sh\n    echo hi\n    ```')), [])

    def test_fence_prefix_is_content(self):
        md = Path('AMBYTE.md').read_text()
        site = Path('build/index.html').read_text()
        shutil.copy('build/Ambyte.pdf', self.root / 'build')
        for marker in ['```', '````', '~~~~']:
            with self.subTest(marker=marker):
                body = f'first\n{marker}not-a-close\n{marker[:-1]}\n~~~\nlast'
                example = f'\n{marker}text\n{body}\n{marker*2}  \n'
                (self.root / 'AMBYTE.md').write_text(md + example)
                output = self.root / 'build/index.html'
                rendered = subprocess.check_output(['pandoc', '-f', 'gfm', '-t', 'html', '--no-highlight'], input=example, text=True)
                fragment = rendered.replace('<pre class="text">', '<pre tabindex="0">')
                self.assertIn('<pre tabindex="0">', fragment)
                output.write_text(site + fragment)
                result = self.run_check('check_html.py')
                self.assertEqual(result.returncode, 0, result.stderr)
                output.write_text(site + '<pre tabindex="0"><code>first</code></pre>')
                self.assertNotEqual(self.run_check('check_html.py').returncode, 0)

    def test_off_page_word_is_visible_to_checker(self):
        for suffix in ['', ' ' * 100 + 'OVERFLOW']:
            with pdf.open() as doc:
                page = doc.new_page(width=504, height=666)
                page.insert_text((264, 147), 'A' + suffix, fontsize=10.5)
                doc.save(self.root / 'build/Ambyte.pdf')
            result = self.run_check('verify.py')
            if suffix:
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('Outside page 1: OVERFLOW', result.stderr)
            else:
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_stage_rejects_extra_files_before_copy(self):
        from stage import stage
        build = self.root / 'build'
        for name in ('index.html', 'Ambyte.pdf'):
            (build / name).write_text('first')
        stage(build)
        stage(build)
        extra = build / 'site/.old'
        extra.write_text('preserve')
        (build / 'index.html').write_text('second')
        with self.assertRaisesRegex(ValueError, r'[.]old'):
            stage(build)
        self.assertEqual(extra.read_text(), 'preserve')
        self.assertEqual((build / 'site/index.html').read_text(), 'first')
