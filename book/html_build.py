from pathlib import Path as P
from html import escape, unescape
import base64, re, subprocess, io
from fontTools import subset
from fontTools.ttLib import TTFont
from pygments.lexers import BashLexer, JsonLexer
from pygments import lex
from pygments.token import String, Number, Keyword, Name

def data(b):
    return base64.b64encode(b).decode()
md = P('AMBYTE.md').read_text()
md = re.sub('^<!-- page: [a-z0-9-]+ -->\\n', '', md, flags=re.M)
html = P('template.html').read_text()
styles = ''
for path in sorted(P('fonts').glob('*/*.ttf')):
    name = path.stem
    family = 'Body' if name.startswith('Merri') else 'Mono' if name.startswith('DM') else 'UI'
    if 'Italic' in name and (family != 'Body' or '700' in name):
        continue
    f = TTFont(path)
    sub = subset.Subsetter()
    sub.populate(text=md + html + ''.join(map(chr, range(32, 383))) + '←→↗−–—“”’‘…')
    sub.subset(f)
    f.flavor = 'woff'
    b = io.BytesIO()
    f.save(b)
    styles += f"@font-face{{font-family:{family};font-weight:{(700 if '700' in name else 400)};font-style:{('italic' if 'Italic' in name else 'normal')};src:url(data:font/woff;base64,{data(b.getvalue())}) format('woff');font-display:swap}}"

def code(m):
    lang = m[1]
    s = unescape(m[2])
    out = ''
    if lang in ('sh', 'json'):
        for typ, v in lex(s, BashLexer() if lang == 'sh' else JsonLexer()):
            cl = 'str' if typ in String else 'num' if typ in Number else 'kw' if typ in Keyword or typ in Name else ''
            out += f'<span class="{cl}">{escape(v)}</span>' if cl else escape(v)
    else:
        for token in re.findall('"(?:\\\\.|[^"\\\\])*"|\\w+|.', s, re.S):
            cl = 'kw' if token in 'package use lawpack capability as digest type intent returns profile basis budget where let return fn match variant if then else failure fails fail require continue obstructed request schema settlement reconcile authority for each in'.split() else 'str' if token.startswith('"') else 'num' if token[0].isdigit() else 'ty' if token[0].isupper() else ''
            out += f'<span class="{cl}">{escape(token)}</span>' if cl else escape(token)
    return f"""<figure><figcaption>{dict(sh='Shell', text='Pseudocode').get(lang, lang)}<button class="copy">Copy</button></figcaption><pre tabindex="0"><code>{out.rstrip()}</code></pre></figure>"""

def render(md):
    s = subprocess.check_output(['pandoc', '-f', 'gfm', '-t', 'html', '--no-highlight', '--wrap=none'], input=md, text=True)
    s = re.sub('<pre class="(\\w+)"><code>(.*?)</code></pre>', code, s, flags=re.S)
    return s.replace('<table>', '<div class="table" tabindex="0"><table>').replace('</table>', '</table></div>').replace('href="../README.md"', 'href="https://github.com/ambyte-lang/ambyte#readme"')
md = re.sub('### Contents.*?---', '', md, flags=re.S)
md = re.sub('<a id="[^"]+"></a>', '', md).replace('### How to use this book', '## How to use this book')
chapters = re.split('^## ', md, flags=re.M)[1:]
nav = body = ''
for i, chapter in enumerate(chapters):
    title, content = chapter.split('\n', 1)
    title = re.sub('^(Introduction · |\\d+\\. )', '', title)
    key = ['introduction', 'orientation'][i] if i < 2 else f'chapter-{i - 1}'
    n = f'{i - 1:02d}' if i > 1 else ['IN', '→'][i]
    label = 'Chapter ' + n if i > 1 else ['Introduction', 'Orientation'][i]
    nav += f'<a href="#{key}"><span>{n}</span>{escape(title)}</a>'
    body += f'<section id="{key}"><div class="eyebrow">{label}</div><h2>{escape(title)}</h2>' + render(content) + '</section>'
body = body.replace('href="#diagnostics"', 'href="#diagnose-the-smallest-disagreement"').replace('href="#evaluation"', 'href="#chapter-7"')
svg = P('build/strands.svg').read_text()
paths = svg[svg.index('<g '):svg.index('</svg>')]
assert paths.count('<path') == 54
for k, v in dict(NAV=nav, BOOK=body, STYLE=styles + P('style.css').read_text(), JS=P('reader.js').read_text(), ART=paths, PDF=data(P('build/Ambyte.pdf').read_bytes()), LICENSE='\n'.join((p.read_text() for p in P('fonts').glob('*/OFL.txt')))).items():
    html = html.replace('@@' + k + '@@', v)
P('build/index.html').write_text(html)
