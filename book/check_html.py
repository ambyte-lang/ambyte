from pathlib import Path
from html import unescape
import re, base64, io
from fontTools.ttLib import TTFont
s = Path('build/index.html').read_text()
md = Path('AMBYTE.md').read_text()
ids = re.findall(' id="([^"]+)"', s)
assert len(ids) == len(set(ids))
assert set(re.findall('href="#([^"]+)', s)) <= set(ids)
assert s.count('<section ') == 16 and s.count('<table>') == len(re.findall('^\\|[- :|]+\\|$', md, re.M))
raw = re.findall('^`{3}\\w+\\n(.*?)\\n`{3}', md, re.S | re.M)
out = [unescape(re.sub('<[^>]*>', '', v)) for v in re.findall('<pre tabindex="0"><code>(.*?)</code></pre>', s, re.S)]
assert raw == out and raw
assert base64.b64decode(re.search('data:application/pdf;base64,([^"]+)', s)[1]) == Path('build/Ambyte.pdf').read_bytes()
fonts = re.findall('data:font/woff;base64,([\\w+/=]+)', s)
assert len(fonts) == 6
for font in fonts:
    assert TTFont(io.BytesIO(base64.b64decode(font))).getBestCmap()
assert '@@' not in s
print('PASS: section count, tables, anchors, exact source code, PDF and six font faces')
