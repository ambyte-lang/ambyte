"""Check PDF links and page bounds."""
from pathlib import Path

import pymupdf as pdf

root = Path(__file__).resolve().parent
out = root / 'build'
doc = pdf.open(out / 'Ambyte.pdf')
def check(ok, message):
    if not ok:
        raise SystemExit(message)

def links(page):
    return sorted((x['kind'], x.get('page',-1), x.get('uri','')) for x in page.get_links())

for p in doc:
    for k, target, url in links(p):
        check((k == pdf.LINK_GOTO and 0 <= target < len(doc)) or
              (k == pdf.LINK_NAMED and str(target).isdigit() and 1 <= int(target) <= len(doc)) or (k == pdf.LINK_URI and url.startswith('https://')),f'Check link on page {p.number+1}')
    for word in p.get_text('words', clip=pdf.INFINITE_RECT()):
        check(p.rect.contains(pdf.Rect(word[:4])),f'Outside page {p.number+1}: {word[4]}')
print(len(doc),'pages,',len(doc.get_toc()),'bookmarks,',sum(len(links(p)) for p in doc),'links')
