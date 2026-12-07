# haiiro controller glyphs (2026-12-07): Xbox-layout buttons drawn as 24x24 pixel icons, haiiro inks.
# Own drawings (no third-party art, no Xbox logo: Guide is a plain ring with a diamond).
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

GLYPHS = {
 'btn-a': (face('A'), 'foam'), 'btn-b': (face('B'), 'love'), 'btn-x': (face('X'), 'pine'), 'btn-y': (face('Y'), 'gold'),
 'btn-lb': (bumper('L'), None), 'btn-rb': (bumper('R'), None), 'btn-lt': (trigger('L'), None), 'btn-rt': (trigger('R'), None),
 'dpad': (dpad(), None), 'dpad-up': (dpad('up'), None), 'dpad-down': (dpad('down'), None),
 'dpad-left': (dpad('left'), None), 'dpad-right': (dpad('right'), None),
 'dpad-ud': (dpad('up,down'), None), 'dpad-lr': (dpad('left,right'), None),
 'stick-l': (stick('L'), None), 'stick-r': (stick('R'), None),
 'btn-guide': (guide(), 'iris'), 'btn-view': (view(), None), 'btn-menu': (menu(), None),
}
def _path(g):
    out = []
    for y, r in enumerate(g):
        x = 0
        while x < N:
            if r[x]:
                s = x
                while x < N and r[x]: x += 1
                out.append(f'M{s} {y}h{x-s}v1h-{x-s}z')
            else: x += 1
    return ''.join(out)
def glyph(name, scale=1, label=None):
    g, tok = GLYPHS[name]
    fill = f'var(--color-{tok})' if tok else 'currentColor'
    lab = f' role="img" aria-label="{label}"' if label else ' aria-hidden="true"'
    return f'<svg class="cg" width="{24*scale}" height="{24*scale}" viewBox="0 0 24 24" shape-rendering="crispEdges"{lab} style="display: inline-block; vertical-align: middle; fill: {fill};"><path d="{_path(g)}"/></svg>'
if __name__ == '__main__':
    import sys
    for k in (sys.argv[1:] or GLYPHS):
        print(k); print('\n'.join(''.join('#' if v else '.' for v in r) for r in GLYPHS[k][0]))
