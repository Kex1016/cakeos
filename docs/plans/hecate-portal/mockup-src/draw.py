# Tiny pixel canvas for the haiiro portal app icons.
# Cells hold an ink key: '#' outline (text ink), 'm' muted, 'p' pine, 'a' accent solid,
# 'd' accent dither (2x2 checker, dropped next to an outline pixel), 'w' highlight (text),
# 'g' gold, 'f' foam, 'i' iris, 'l' love, 'r' rose (fixed inks), '.' empty.
class G:
    def __init__(s, n):
        s.n = n; s.c = [['.'] * n for _ in range(n)]
    def px(s, x, y, ch):
        if 0 <= x < s.n and 0 <= y < s.n: s.c[y][x] = ch
    def get(s, x, y):
        return s.c[y][x] if 0 <= x < s.n and 0 <= y < s.n else '.'
    def hline(s, x0, x1, y, ch='#'):
        for x in range(min(x0, x1), max(x0, x1) + 1): s.px(x, y, ch)
    def vline(s, x, y0, y1, ch='#'):
        for y in range(min(y0, y1), max(y0, y1) + 1): s.px(x, y, ch)
    def rect(s, x0, y0, x1, y1, ch='#'):
        s.hline(x0, x1, y0, ch); s.hline(x0, x1, y1, ch); s.vline(x0, y0, y1, ch); s.vline(x1, y0, y1, ch)
    def frect(s, x0, y0, x1, y1, ch):
        for y in range(y0, y1 + 1): s.hline(x0, x1, y, ch)
    def line(s, x0, y0, x1, y1, ch='#'):
        dx = abs(x1 - x0); dy = -abs(y1 - y0); sx = 1 if x0 < x1 else -1; sy = 1 if y0 < y1 else -1
        e = dx + dy
        while True:
            s.px(x0, y0, ch)
            if x0 == x1 and y0 == y1: break
            e2 = 2 * e
            if e2 >= dy: e += dy; x0 += sx
            if e2 <= dx: e += dx; y0 += sy
    def circle(s, cx, cy, r, ch='#', fill=None):
        # pixel circle on cell centres; cx,cy may be .5 for even diameters
        pts = set()
        for y in range(s.n):
            for x in range(s.n):
                d = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
                if d <= r + 0.5: pts.add((x, y))
        for (x, y) in pts:
            edge = any((x + a, y + b) not in pts for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
            if edge: s.px(x, y, ch)
            elif fill: s.px(x, y, fill)
    def ellipse(s, cx, cy, rx, ry, ch='#'):
        pts = set()
        for y in range(s.n):
            for x in range(s.n):
                if ((x - cx) / (rx + .5)) ** 2 + ((y - cy) / (ry + .5)) ** 2 <= 1: pts.add((x, y))
        for (x, y) in pts:
            # 8-neighbour edge keeps the ring one pixel thin
            if any((x + a, y + b) not in pts for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))): s.px(x, y, ch)
    def fill(s, x, y, ch):
        old = s.get(x, y)
        if old == ch: return
        st = [(x, y)]
        while st:
            a, b = st.pop()
            if 0 <= a < s.n and 0 <= b < s.n and s.c[b][a] == old:
                s.c[b][a] = ch; st += [(a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)]
    def ascii(s, art, ox=0, oy=0, keep='.'):
        for y, row in enumerate(art.strip('\n').split('\n')):
            for x, ch in enumerate(row.rstrip()):
                if ch != keep: s.px(ox + x, oy + y, '.' if ch == 'x' else ch)
    def rows(s):
        return [''.join(r) for r in s.c]

def from_ascii(art):
    rows = [r for r in art.strip('\n').split('\n')]
    n = len(rows)
    assert all(len(r) == n for r in rows), [(i, len(r)) for i, r in enumerate(rows) if len(r) != n]
    g = G(n); g.c = [list(r) for r in rows]; return g

OUTLINE = set('#')
def resolve(rows, shade=True):
    """-> {(x,y): ink-key}; dither masked to a checker and kept off the outline."""
    n = len(rows); out = {}
    for y in range(n):
        for x in range(n):
            ch = rows[y][x]
            if ch == '.': continue
            if ch == 'd':
                if not shade or (x + y) % 2: continue
                if any(0 <= x + a < n and 0 <= y + b < n and rows[y + b][x + a] in OUTLINE
                       for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))): continue
            out[(x, y)] = ch
    return out
