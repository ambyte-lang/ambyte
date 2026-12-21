"""The same cubic paths feed the PDF compositor and the editable SVG."""
from pathlib import Path
from reportlab.lib.colors import HexColor

MINT = "#77FAD4"
FIRE = "#FF6135"

def curves():
    for j in range(54):
        t = j / 53
        y = -108 + 4*j
        left = (-118, y, -120+135*t, 176-75*t, 0, 156-260*t)
        right = (120-135*t, 176-75*t, 118, y, 330, y)
        yield MINT if j < 27 else FIRE, (-330, y), left, right

def draw(c):
    c.saveState()
    c.translate(252, 252)
    for color, start, left, right in curves():
        c.setStrokeColor(HexColor(color))
        c.setLineWidth(1.55)
        path = c.beginPath()
        path.moveTo(*start)
        path.curveTo(*left)
        path.curveTo(*right)
        c.drawPath(path)
    c.restoreState()

def svg(path):
    data = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 504 324">',
            '<rect width="504" height="324" fill="#112638"/>',
            '<g transform="translate(252 160) scale(1 -1)" fill="none" stroke-width="1.55">']
    def coords(points):
        return ' '.join(str(p) for p in points)
    for color, start, left, right in curves():
        data.append(f'<path stroke="{color}" d="M {coords(start)} C {coords(left)} C {coords(right)}"/>')
    path.write_text('\n'.join(data+['</g>', '</svg>'])+'\n',encoding='utf8')
