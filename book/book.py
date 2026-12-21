from reportlab.pdfgen import canvas
from reportlab.pdfbase import pdfmetrics as fm
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import Paragraph
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.colors import HexColor as col
import re, glob, html, json, os
from pathlib import Path
import cover
os.chdir(Path(__file__).resolve().parent)
Path('build').mkdir(exist_ok=True)
cover.svg(Path('build/strands.svg'))
for key, f in [('S', 'ibm-plex-sans'), ('B', 'merriweather'), ('M', 'dm-mono')]:
    for suf, w in zip(['', 'b', 'i', 'bi'], ['400Regular', '700Bold', '400Regular_Italic', '700Bold_Italic']):
        p = glob.glob('fonts/' + f + '/*_' + w + '.ttf')
        if p:
            fm.registerFont(TTFont(key + suf, p[0]))
    fm.registerFontFamily(key, normal=key, bold=key + 'b', italic=key + 'i', boldItalic=key + 'bi')
W, H = (504, 666)
c = canvas.Canvas('build/Ambyte.pdf', pagesize=(W, H), invariant=1)
c.setTitle('Ambyte — What It Feels Like to Think in Ambyte')
c.setAuthor('ChatGPT 6.3 Astra • Editor’s Edition')
ink = '#112638'
teal = '#006E69'
orange = '#C03B18'
muted = '#516375'
paper = '#FFFEF9'
mint = '#77FAD4'
fire = '#FF6135'

def box(x, y, w, h, color):
    c.setFillColor(col(color))
    c.rect(x, y, w, h, stroke=0, fill=1)

def txt(x, y, t, f='S', z=10, color=ink, align=''):
    c.setFillColor(col(color))
    c.setFont(f, z)
    getattr(c, 'draw' + align + 'String')(x, y, t)

def mark(k, t):
    c.bookmarkPage(k)
    c.addOutlineEntry(t, k)
sub = 'What It Feels Like to Think in Ambyte'
mark('cover', 'Ambyte')
box(0, 0, W, H, ink)
txt(37, 622, 'PROGRAMMING LANGUAGES', 'M', 9, mint)
txt(467, 622, 'PREVIEW ALPHA', 'M', 9, mint, 'Right')
box(37, 605, 430, 1, mint)
txt(31, 502, 'Ambyte', 'Sb', 112, paper)
txt(40, 463, sub, 'Bi', 19, paper)
cover.draw(c)
box(37, 91, 430, 1, mint)
txt(37, 55, 'A programmer’s guide for agents and humans', 'Sb', 14, paper)
txt(467, 56, 'EDITOR’S EDITION', 'M', 8.7, mint, 'Right')
c.showPage()
mark('title', 'Title page')
box(0, 0, W, H, paper)
txt(48, 594, 'EDITOR’S EDITION    /    PREVIEW ALPHA RELEASE', 'M', 10, teal)
txt(44, 470, 'Ambyte', 'Sb', 82)
txt(49, 425, sub, 'Bi', 18, teal)
txt(49, 355, 'A Complete Programmer’s Guide', 'S', 20)
txt(49, 329, 'for Agents and Humans', 'S', 20)
txt(49, 248, 'Introduction by ChatGPT 6.3 Astra', 'Sb', 12)
box(49, 152, 405, 1, ink)
for i, t in enumerate(['December 2026     /     Language revision d31a682', 'Examples follow the pinned Ambyte repository.', 'Teal links open source material. Page numbers return to Contents.']):
    txt(49, 130 - 16 * i, t, 'S', 10, muted)
txt(49, 55, 'Use only as declared.', 'Bi', 13, orange)
c.showPage()

# Read named manuscript breaks. The print contents replace the Markdown link list.
L = ['']
anchors = {}
pending = None
skip = False
for line in Path('AMBYTE.md').read_text(encoding='utf8').splitlines():
    match = re.fullmatch('<!-- page: ([a-z0-9-]+) -->', line)
    if match:
        pending = match[1]
        if pending in anchors:
            raise ValueError(f'Duplicate page {pending}')
        skip = False
        continue
    if line == '### Contents':
        skip = True
    if skip:
        continue
    if pending:
        if not line.strip():
            continue
        anchors[pending] = len(L)
        pending = None
    L.append(line)
starts = list(anchors.values()) + [len(L)]
chap = [anchors['intro'], anchors['orientation']] + [i for i, l in enumerate(L) if re.match('## [0-9]', l)]
if len(chap) > 16 or not set(chap).issubset(starts):
    raise ValueError('Check chapter markers or expand the one-page contents layout.')
titles = [L[chap[0]].split(' · ')[1], L[chap[1]][4:]] + [L[i].split('. ', 1)[1] for i in chap[2:]]

def label(j):
    return ['INTRODUCTION', 'ORIENTATION'][j] if j < 2 else 'CHAPTER  /  %02d' % (j - 1)
mark('toc', 'Contents')
box(0, 0, W, H, paper)
txt(45, 590, 'Contents', 'Sb', 38)
for j, (t, a) in enumerate(zip(titles, chap)):
    y = 547 - 30 * j
    box(48, y - 8, 408, 0.5, '#C5D5D2')
    txt(48, y, '%02d' % (j - 1) if j > 1 else ['IN', '→'][j], 'M', 10, orange)
    txt(83, y, t, 'Sb' if j >= 2 else 'S', 13)
    txt(455, y, str(starts.index(a) + 4), 'M', 11, teal, 'Right')
    c.linkRect('', str(a), (46, y - 7, 458, y + 18), relative=0, thickness=0)
txt(48, 60, 'REFERENCE     /     Subject index', 'Sb', 11, teal)
txt(455, 60, str(len(starts) + 3), 'M', 11, teal, 'Right')
c.linkRect('', 'idx', (46, 50, 458, 78), relative=0, thickness=0)
c.showPage()


# Inline Markdown subset translated to ReportLab rich text.
def inline(t, z):
    t = html.escape(t, quote=False)
    t = t.replace('[short README](../README.md)', 'short README').replace('#diagnostics', '#' + str(anchors['diagnostics'])).replace('#evaluation', '#' + str(anchors['evaluation']))
    t = re.sub('\\[([^\\]]+)\\]\\(([^)]+)\\)', '<a color="#006E69" href="\\2">\\1</a>', t)
    t = re.sub('\\*\\*(.*?)\\*\\*', '<b>\\1</b>', t)
    t = re.sub('\\*([^*]+)\\*', '<i>\\1</i>', t)
    return re.sub('`([^`]+)`', lambda m: '<font name="M" size="%.2f" color="#075E68">%s</font>' % (z * 0.95, m[1]), t)

def para(t, f, z, ld, cl, width):
    p = Paragraph(inline(t, z), ParagraphStyle('x', fontName=f, fontSize=z, leading=ld, textColor=col(cl), splitLongWords=1))
    return (p, p.wrap(width, 1000)[1])


# Code rendering and visual continuation markers.
def code(lines, lang, y):
    z = 9.1
    cw = fm.stringWidth('0', 'M', z)
    cap = int((w - 30) / cw)
    out = []
    for line in lines:
        pieces = re.findall('"(?:\\\\.|[^"\\\\])*"|\\w+|[^\\w"]+|"', line)
        row = []
        for token in pieces:
            color = '#C7EDDB' if token.startswith('"') else '#FF9671' if token in 'type package use lawpack capability intent returns profile basis budget where let return if then else fn match variant failure fails fail require continue obstructed request digest as input schema settlement authority reconcile for in'.split() else '#79D8FF' if token[:1].isupper() else '#FBDD87' if token[:1].isdigit() else '#F3F3FA'
            row.extend(((ch, color) for ch in token))
        cont = False
        while len(row) > cap:
            n = max([i + 1 for i, (ch, _) in enumerate(row[:cap]) if ch in ' ,(' and i > cap * 0.55] or [cap])
            out.append((row[:n], cont))
            row = row[n:]
            cont = True
        out.append((row, cont))
    hh = 27 + len(out) * 12.2
    if draw:
        box(x, y - hh, w, hh, ink)
        txt(x + 12, y - 13, {'sh': 'SHELL', 'text': 'MODEL'}.get(lang, lang.upper()), 'M', 7.5, mint)
        for m, (row, cont) in enumerate(out):
            yy = y - 26 - 12.2 * m
            if cont:
                txt(x + 3, yy, '›', 'Sb', 9, fire)
            for k, (ch, cl) in enumerate(row):
                txt(x + 14 + k * cw, yy, ch, 'M', z, cl)
    return y - hh - 10


# Measure and render one editorial page using the same layout function.
def layout(a, b, scale):
    y = 611
    i = a

    def put(t, f='B', z=11, ld=17, cl=ink, gap=9, off=0):
        nonlocal y
        p, h = para(t, f, z * min(1, scale ** 0.6), ld * scale, cl, w - off)
        y -= h
        if draw:
            p.drawOn(c, x + off, y)
        y -= gap * scale
    if a in chap:
        if draw:
            txt(x, 596, label(j), 'M', 10, orange)
        y = 582
        put(titles[j], 'Sb', 29, 33, ink, 16)
        i += 1
    while i < b:
        l = L[i]
        i += 1
        if not l or l.startswith(('<a ', '---')):
            continue
        if l.startswith('### '):
            if y < 600:
                y -= 5
            put(l[4:], 'Sb', 18, 22, ink, 8)
        elif l.startswith('> '):
            y0 = y
            put(l[2:], 'S', 13.2, 17, teal, 13, 13)
            if draw:
                box(x, y + 13 * scale, 2.7, y0 - y - 13 * scale, orange)
        elif l.startswith('```'):
            k = i
            while i < b and L[i] != '```':
                i += 1
            if i == b:
                raise ValueError('Unclosed code block or page break inside code')
            y = code(L[k:i], l[3:], y)
            i += 1
        elif l.startswith('|'):
            k = i - 1
            while i < b and L[i].startswith('|'):
                i += 1
            rows = [[s.strip() for s in line.strip('|').split('|')] for line in L[k:i] if not line.startswith('|---')]
            widths = {2: [0.34, 0.66], 3: [0.27, 0.36, 0.37], 4: [0.34, 0.23, 0.15, 0.28]}[len(rows[0])]
            if L[k].startswith('| Witness |'):
                widths = [0.145, 0.39, 0.465]
            if L[k].startswith('| Symptom |'):
                widths = [0.35, 0.28, 0.37]
            for m, row in enumerate(rows):
                cells = [para(v, 'S' if m else 'Sb', 9.7 * min(1, scale ** 0.6), 12.3 * scale, ink if m else paper, w * f - 14) for v, f in zip(row, widths)]
                h = max((v[1] for v in cells)) + 10 * scale
                if draw:
                    box(x, y - h, w, h, teal if not m else '#E5F0EE' if m % 2 else '#F2F6F4')
                    xx = x
                    for (p, ph), f in zip(cells, widths):
                        p.drawOn(c, xx + 7, y - ph - 5 * scale)
                        xx += w * f
                y -= h
            y -= 11
        elif l.startswith('**Topic shelf'):
            y -= 6
            if draw:
                box(x, y, w, 0.7, '#A2BDB8')
            y -= 7
            put(l, 'S', 9.8, 13, muted, 0)
        elif l.startswith('- ') or re.match('^\\d+\\. ', l):
            n, t = l.split(' ', 1)
            if draw:
                txt(x, y - 11, n if n != '-' else '•', 'Sb', 11, orange)
            put(t, 'B', 10.6, 15.6, ink, 6, 20)
        elif l.startswith('*Which'):
            put(l, 'Bi', 20, 25, orange)
        else:
            put(l)
    return y

def header(num, title):
    box(0, 0, W, H, paper)
    txt(x, 633, 'AMBYTE' if num % 2 == 0 else title.upper(), 'M', 8.5, muted)
    box(x, 624, w, 0.5, '#AAC4C1')
    txt(x + w, 28, str(num), 'M', 10, teal, 'Right')
    txt(x, 28, 'PREVIEW ALPHA    /    EDITOR’S EDITION', 'M', 7.8, muted)
    c.linkRect('', 'toc', (x + w - 32, 17, x + w + 10, 44), relative=0, thickness=0)
w = 416

# Fit each page and reserve space for the three custom illustrations.
for num, (a, b) in enumerate(zip(starts, starts[1:]), 4):
    x = 48 if num % 2 else 40
    j = max((k for k, v in enumerate(chap) if v <= a))
    header(num, titles[j])
    if a in chap:
        mark(str(a), titles[j])
    else:
        c.bookmarkPage(str(a))
    draw = False
    sc = 1.06
    floor = {anchors['prelude']: 270, anchors['diagnostics']: 247, anchors['retry']: 315}.get(a, 49)
    while layout(a, b, sc) < floor and sc > 0.8:
        sc -= 0.01
    if layout(a, b, sc) < floor:
        raise ValueError(f'Overflow on page {num}. Insert a page marker before a complete block.')
    draw = True
    yy = layout(a, b, sc)
    print(num, a, round(yy), round(sc, 2))
    if a == anchors['prelude']:
        txt(x, 250, 'Three ways to name an operation', 'Sb', 16)
        for m, (t, v) in enumerate([('listAt(xs, i)', 'Prelude. The guard establishes a valid index.'), ('text.replace(…)', 'Imported operation. Inspect its effect signature.'), ('request … snapshot(…)', 'External request. The result describes work.')]):
            yy = 212 - m * 47
            box(x, yy - 12, w, 38, '#E5F0EE')
            txt(x + 9, yy + 3, t, 'M', 9, teal)
            txt(x + 148, yy + 3, v, 'S', 10.7)
        txt(x, 72, 'Illustrative fragments. The next table lists reserved operations.', 'Si', 10, muted)
    if a == anchors['diagnostics']:
        txt(x, 227, 'A successful request can describe a broken buffer', 'Sb', 15)
        txt(x, 198, 'Imagine an editor asking for diagnostics on an unfinished module.', 'B', 10)
        for m, (lab, v) in enumerate([('01    TRANSPORT', 'The CLI understands the project request.'), ('02    PROJECTION', 'The diagnostics record identifies a syntax error.'), ('03    EXIT', 'The CLI returns 0. The editor still marks the error.')]):
            yy = 159 - m * 39
            box(x, yy + 18, w, 0.6, '#A2BDB8')
            txt(x, yy, lab, 'M', 9, orange)
            txt(x + 120, yy, v, 'S', 11)
    if a == anchors['retry']:
        txt(x, 293, 'Two histories, one paragraph', 'Sb', 17)
        txt(x, 267, 'Both histories satisfy the observation. Only one credits this invocation.', 'S', 11)
        for m, v in enumerate(['Your edit commits', 'Another editor commits']):
            yy = 215 - 65 * m
            for xx, ww, t, bg in [(0, 80, 'Tuesday', ink), (104, 205, v, teal if m == 0 else orange), (333, 83, 'Thursday', ink)]:
                box(x + xx, yy - 16, ww, 36, bg)
                txt(x + xx + ww / 2, yy - 2, t, 'Sb', 11, paper, 'Centred')
            for edge in (80, 309):
                box(x + edge, yy, 24, 1, ink)
        txt(x, 88, 'The missing fact is the identity of the committed operation.', 'Bi', 11, teal)
    c.showPage()
x = 46
header(len(starts) + 3, 'Reference')
mark('idx', 'Subject index')
txt(x, 560, 'Subject index', 'Sb', 32)
terms = {k: [anchors[name] for name in v] for k, v in json.loads(Path('index.json').read_text()).items()}
if len(terms) > 36:
    raise ValueError('Expand index before adding more terms')
for n, (term, pages) in enumerate(sorted(terms.items())):
    xx = x + n // 18 * 218
    y = 519 - 24 * (n % 18)
    txt(xx, y, term, 'Sb', 10.5)
    for q, a in enumerate(pages[::-1]):
        xx2 = xx + 190 - q * 21
        txt(xx2, y, str(starts.index(a) + 4), 'M', 10, teal, 'Right')
        c.linkRect('', str(a), (xx2 - 17, y - 4, xx2 + 2, y + 12), relative=0, thickness=0)
c.showPage()
c.save()
