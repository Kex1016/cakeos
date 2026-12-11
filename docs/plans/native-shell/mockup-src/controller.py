# haiiro controller glyphs (2026-12-07): Xbox-layout buttons drawn as 24x24 pixel icons, haiiro inks.
# Own drawings (no third-party art, no Xbox logo: Guide is a plain ring with a diamond).
# 2026-12-08 (N20): 360 Back/Start, the shell-button chord glyphs (View+Menu, Back+Start, 48x24)
# and the held-A ring (40x40, fills in 24 steps).
FONT = {  # 5x7
 'A': ["..#..", ".#.#.", "#...#", "#...#", "#####", "#...#", "#...#"],
 'B': ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
 'X': ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
 'Y': ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
 'L': ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
 'R': ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
 'T': ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
 'S': [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
}
N = 24
def blank(): return [[0]*N for _ in range(N)]
def disc(g, cx, cy, r, v=1):
    for y in range(N):
        for x in range(N):
            if (x+.5-cx)**2 + (y+.5-cy)**2 <= r*r: g[y][x] = v
def ring(g, cx, cy, r, w, v=1):
    for y in range(N):
        for x in range(N):
            d = ((x+.5-cx)**2 + (y+.5-cy)**2) ** .5
            if r-w < d <= r: g[y][x] = v
def rect(g, x0, y0, x1, y1, v=1):
    for y in range(y0, y1):
        for x in range(x0, x1): g[y][x] = v
def text(g, s, x0, y0, scale=1, v=0):
    for i, ch in enumerate(s):
        for y, row in enumerate(FONT[ch]):
            for x, c in enumerate(row):
                if c == '#':
                    for dy in range(scale):
                        for dx in range(scale):
                            g[y0 + y*scale + dy][x0 + (x + i*6)*scale + dx] = v
def width(s, scale=1): return (len(s)*6 - 1) * scale

def face(letter):
    g = blank(); disc(g, 12, 12, 11)
    text(g, letter, 12 - width(letter, 2)//2, 12 - 7, 2, 0)
    return g
def bumper(side):
    g = blank()
    rect(g, 1, 7, 23, 18)
    # rounded outer top corner on the shoulder side, cut inner bottom corner
    cut = [(0, 0), (1, 0), (2, 0), (0, 1)] if side == 'L' else [(21, 0), (20, 0), (19, 0), (21, 1)]
    for (dx, dy) in cut: g[7+dy][1+dx if side == 'L' else dx+1] = 0
    for y in range(7, 18):
        for x in range(1, 23):
            if side == 'L' and x - 1 + (y - 7) < 3: g[y][x] = 0
            if side == 'R' and (22 - x) + (y - 7) < 3: g[y][x] = 0
    s = side + 'B'; text(g, s, 12 - width(s)//2, 9, 1, 0)
    return g
def trigger(side):
    g = blank()
    rect(g, 5, 4, 19, 22)
    for y in range(4, 22):
        for x in range(5, 19):
            dx = min(x - 5, 18 - x); dy = y - 4
            if dy < 4 and dx < 4 - dy: g[y][x] = 0          # round the top
    for y in range(4, 10):                                   # lean: the outer side is taller
        for x in range(5, 19):
            if side == 'L' and x >= 12 and (y - 4) < (x - 11) // 2: g[y][x] = 0
            if side == 'R' and x < 12 and (y - 4) < (12 - x) // 2: g[y][x] = 0
    s = side + 'T'; text(g, s, 12 - width(s)//2, 12, 1, 0)
    return g
def dpad(active=''):
    g = blank()
    rect(g, 8, 1, 16, 23); rect(g, 1, 8, 23, 16)
    rect(g, 10, 3, 14, 21, 0); rect(g, 3, 10, 21, 14, 0)
    rect(g, 10, 10, 14, 14, 1)
    areas = {'up': (10, 3, 14, 9), 'down': (10, 15, 14, 21), 'left': (3, 10, 9, 14), 'right': (15, 10, 21, 14)}
    for a in active.split(','):
        if a: rect(g, *areas[a], 1)
    return g
def stick(side):
    g = blank(); ring(g, 12, 12, 11, 2); disc(g, 12, 12, 7)
    text(g, side, 12 - width(side, 1)//2, 9, 1, 0)
    return g
def guide():
    g = blank(); ring(g, 12, 12, 11, 2)
    for y in range(N):
        for x in range(N):
            if abs(x + .5 - 12) + abs(y + .5 - 12) <= 6: g[y][x] = 1
    return g
def view():
    g = blank(); disc(g, 12, 12, 11)
    rect(g, 5, 5, 15, 15, 0); rect(g, 7, 7, 13, 13, 1)
    rect(g, 9, 9, 19, 19, 0); rect(g, 11, 11, 17, 17, 1)
    return g
def menu():
    g = blank(); disc(g, 12, 12, 11)
    for y in (7, 11, 15): rect(g, 7, y, 17, y + 2, 0)
    return g

def arrow_btn(direction):
    # 360 Back / Start: a disc with a solid arrowhead cut out (Back points left, Start right)
    g = blank(); disc(g, 12, 12, 11)
    for y in range(N):
        for x in range(N):
            dy = abs(y + .5 - 12)
            if direction == 'left' and 7 <= x <= 15 and (x + .5 - 7) >= dy * 1.15: g[y][x] = 0
            if direction == 'right' and 8 <= x <= 16 and (17 - (x + .5)) >= dy * 1.15: g[y][x] = 0
    return g
def back(): return arrow_btn('left')
def start(): return arrow_btn('right')

def _wide(w):
    return [[0]*w for _ in range(N)]
def _paste(dst, src, x0):
    for y, r in enumerate(src):
        for x, v in enumerate(r):
            if v: dst[y][x0 + x] = v
def _sgrid(kind):
    # the centre buttons redrawn on a 20x20 disc, for the chord glyphs
    M = 20; g = [[0]*M for _ in range(M)]
    for y in range(M):
        for x in range(M):
            if (x + .5 - 10)**2 + (y + .5 - 10)**2 <= 9.6**2: g[y][x] = 1
    def r(x0, y0, x1, y1, v):
        for y in range(y0, y1):
            for x in range(x0, x1): g[y][x] = v
    if kind == 'view':
        r(4, 4, 12, 12, 0); r(6, 6, 10, 10, 1); r(8, 8, 16, 16, 0); r(10, 10, 14, 14, 1)
    elif kind == 'menu':
        for y in (5, 9, 13): r(5, y, 15, y + 2, 0)
    elif kind in ('back', 'start'):
        for y in range(M):
            for x in range(M):
                dy = abs(y + .5 - 10)
                if kind == 'back' and 6 <= x <= 13 and (x + .5 - 6) >= dy * 1.15: g[y][x] = 0
                if kind == 'start' and 6 <= x <= 13 and (14 - (x + .5)) >= dy * 1.15: g[y][x] = 0
    return g
def pair(left, right):
    # two buttons pressed together, drawn as one 48x24 glyph: [left] + [right]
    g = _wide(48)
    _paste(g, [[0]*20]*2 + _sgrid(left) + [[0]*20]*2, 0)
    _paste(g, [[0]*20]*2 + _sgrid(right) + [[0]*20]*2, 28)
    for y in range(11, 13):
        for x in range(21, 27): g[y][x] = 1
    for y in range(9, 15):
        for x in range(23, 25): g[y][x] = 1
    return g

def hold_ring(p, done=False):
    # held-A confirm at 1x: 40x40, A disc in the middle, a 3px ring at r 15..18 filling clockwise
    # from 12 o'clock with progress p (0..1). Returns {layer: grid}: track, fill, face, cut.
    import math
    W = 40; c = 20
    lay = {k: [[0]*W for _ in range(W)] for k in ('track', 'fill', 'face', 'rumble')}
    a = face('A')
    for y in range(N):
        for x in range(N):
            if a[y][x]: lay['face'][y + 8][x + 8] = 1
    for y in range(W):
        for x in range(W):
            dx, dy = x + .5 - c, y + .5 - c
            d = (dx*dx + dy*dy) ** .5
            if 14.5 < d <= 18:
                ang = (math.atan2(dx, -dy) / (2*math.pi)) % 1
                # 24 steps of 15 degrees: the ring fills in visible pixel steps, never smoothly
                step = math.floor(ang * 24)
                (lay['fill'] if step < round(p * 24) else lay['track'])[y][x] = 1
    if done:
        for (x0, y0, x1, y1) in ((0, 17, 2, 23), (38, 17, 40, 23), (17, 0, 23, 2), (17, 38, 23, 40)):
            for y in range(y0, y1):
                for x in range(x0, x1): lay['rumble'][y][x] = 1
    return lay, W

GLYPHS = {
 'btn-a': (face('A'), 'foam'), 'btn-b': (face('B'), 'love'), 'btn-x': (face('X'), 'pine'), 'btn-y': (face('Y'), 'gold'),
 'btn-lb': (bumper('L'), None), 'btn-rb': (bumper('R'), None), 'btn-lt': (trigger('L'), None), 'btn-rt': (trigger('R'), None),
 'dpad': (dpad(), None), 'dpad-up': (dpad('up'), None), 'dpad-down': (dpad('down'), None),
 'dpad-left': (dpad('left'), None), 'dpad-right': (dpad('right'), None),
 'dpad-ud': (dpad('up,down'), None), 'dpad-lr': (dpad('left,right'), None),
 'stick-l': (stick('L'), None), 'stick-r': (stick('R'), None),
 'btn-guide': (guide(), 'iris'), 'btn-view': (view(), None), 'btn-menu': (menu(), None),
 'btn-back': (back(), None), 'btn-start': (start(), None),
 'btn-shell': (pair('view', 'menu'), None), 'btn-shell-360': (pair('back', 'start'), None),
}
def _path(g):
    out = []
    for y, r in enumerate(g):
        x = 0
        while x < len(r):
            if r[x]:
                s = x
                while x < len(r) and r[x]: x += 1
                out.append(f'M{s} {y}h{x-s}v1h-{x-s}z')
            else: x += 1
    return ''.join(out)
def glyph(name, scale=1, label=None):
    g, tok = GLYPHS[name]
    fill = f'var(--color-{tok})' if tok else 'currentColor'
    lab = f' role="img" aria-label="{label}"' if label else ' aria-hidden="true"'
    w = len(g[0])
    return f'<svg class="cg" width="{w*scale}" height="{24*scale}" viewBox="0 0 {w} 24" shape-rendering="crispEdges"{lab} style="display: inline-block; vertical-align: middle; fill: {fill};"><path d="{_path(g)}"/></svg>'
RING_INK = {'reboot': 'gold', 'danger': 'love', 'plain': 'foam'}
def ring_glyph(p, ink='danger', scale=1, done=False, label=None):
    # the held-A ring: track in the hairline ink, fill in the action's ink, A in foam, rumble ticks when done
    lay, W = hold_ring(p, done)
    lab = f' role="img" aria-label="{label}"' if label else ' aria-hidden="true"'
    tok = RING_INK.get(ink, ink)
    return (f'<svg class="cg" width="{W*scale}" height="{W*scale}" viewBox="0 0 {W} {W}" shape-rendering="crispEdges"{lab} style="display: inline-block; vertical-align: middle;">'
            f'<path fill="var(--color-highlight-high)" d="{_path(lay["track"])}"/>'
            f'<path fill="var(--color-{tok})" d="{_path(lay["fill"])}"/>'
            f'<path fill="var(--color-foam)" d="{_path(lay["face"])}"/>'
            f'<path fill="var(--color-{tok})" d="{_path(lay["rumble"])}"/></svg>')
if __name__ == '__main__':
    import sys
    for k in (sys.argv[1:] or GLYPHS):
        print(k); print('\n'.join(''.join('#' if v else '.' for v in r) for r in GLYPHS[k][0]))
