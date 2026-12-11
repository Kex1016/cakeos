# haiiro pad icons v2 (2026-12-07): 24x24 pixel icons. Outlines from pixelarticons
# (MIT, (c) 2019 Gerrit Halfmann, https://github.com/halfmage/pixelarticons) except bluetooth
# and record, drawn here; haiiro adds a dithered shade (2x2 checker, one accent ink) in the
# largest enclosed area. Shown at whole multiples only: 24 / 48 / 72 px.
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from raster import raster
SRC = os.environ.get('PIXELARTICONS', 'pixelarticons/svg')

MAP = {  # pad icon -> (pixelarticons file or None, shade token or None)
 'home': ('home', 'rose'), 'search': ('search', 'foam'), 'quick': ('sliders-horizontal', None),
 'bell': ('bell', 'gold'), 'media': ('music', 'iris'), 'windows': ('copy', 'pine'),
 'screenshot': ('camera', 'foam'), 'record': (None, 'love'), 'power': ('power', 'love'),
 'sleep': ('moon', 'iris'), 'reboot': ('reload', None), 'logout': ('logout', 'rose'),
 'games': ('trophy', 'gold'), 'apps': ('grid-2x2-2', 'pine'), 'settings': ('settings-cog', 'subtle'),
 'pad': ('gamepad', 'foam'), 'gamemode': ('zap', 'gold'), 'volume': ('volume-3', 'foam'),
 'wifi': ('wifi', None), 'bluetooth': (None, None), 'mic': ('mic', 'rose'),
 'back': ('undo', None), 'check': ('check', None),
}
BT12 = """
.....#......
.....##.....
..#..#.#....
...#.#..#...
....##.#....
.....##.....
....##.#....
...#.#..#...
..#..#.#....
.....##.....
.....#......"""

def _grid(name):
    f, _ = MAP[name]
    if f:
        return raster(open(os.path.join(SRC, f + '.svg')).read())
    g = [[0]*24 for _ in range(24)]
    if name == 'bluetooth':
        rows = BT12.strip('\n').split('\n')
        for y, r in enumerate(rows):
            for x, ch in enumerate(r):
                if ch == '#':
                    for dy in (0, 1):
                        for dx in (0, 1):
                            g[1 + 2*y + dy][2*x + dx] = 1
    if name == 'record':
        g = raster(open(os.path.join(SRC, 'circle.svg')).read())
    return g

ALL_REGIONS = False
def _interior(g, all_regions=False):
    global ALL_REGIONS
    ALL_REGIONS = all_regions
    n = 24; seen = [[0]*n for _ in range(n)]
    st = [(x, y) for x in range(n) for y in (0, n-1)] + [(x, y) for y in range(n) for x in (0, n-1)]
    while st:
        x, y = st.pop()
        if 0 <= x < n and 0 <= y < n and not seen[y][x] and not g[y][x]:
            seen[y][x] = 1; st += [(x+1, y), (x-1, y), (x, y+1), (x, y-1)]
    regions = []; lab = [[0]*n for _ in range(n)]
    for y in range(n):
        for x in range(n):
            if not g[y][x] and not seen[y][x] and not lab[y][x]:
                reg = []; st = [(x, y)]
                while st:
                    a, b = st.pop()
                    if 0 <= a < n and 0 <= b < n and not g[b][a] and not seen[b][a] and not lab[b][a]:
                        lab[b][a] = 1; reg.append((a, b)); st += [(a+1, b), (a-1, b), (a, b+1), (a, b-1)]
                regions.append(reg)
    if not regions: return []
    return [pt for r in regions for pt in r] if ALL_REGIONS else max(regions, key=len)

def build(name):
    g = _grid(name)
    shade = [[0]*24 for _ in range(24)]
    _, tok = MAP[name]
    if tok:
        reg = _interior(g, name in ('apps',))
        if name == 'record':  # solid dot, not dither: it means "live"
            for (x, y) in reg:
                if 7 <= x <= 16 and 7 <= y <= 16 and not ((x in (7, 16)) and (y in (7, 16))):
                    shade[y][x] = 2
        else:
            def near(x, y):
                return any(0 <= x+dx < 24 and 0 <= y+dy < 24 and g[y+dy][x+dx]
                           for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
            for (x, y) in reg:
                if (x + y) % 2 == 0 and not near(x, y):
                    shade[y][x] = 1
    return g, shade, tok

def _path(g, val):
    out = []
    for y, r in enumerate(g):
        x = 0
        while x < 24:
            if r[x] == val:
                s = x
                while x < 24 and r[x] == val: x += 1
                out.append(f'M{s} {y}h{x-s}v1h-{x-s}z')
            else:
                x += 1
    return ''.join(out)

_cache = {}
def svg(name, scale=1, shade=True):
    if name not in _cache: _cache[name] = build(name)
    g, sh, tok = _cache[name]
    size = 24 * scale
    p = f'<path d="{_path(g, 1)}"/>'
    if shade and tok:
        d1 = _path(sh, 1); d2 = _path(sh, 2)
        if d1: p += f'<path d="{d1}" style="fill: var(--color-{tok});"/>'
        if d2: p += f'<path d="{d2}" style="fill: var(--color-{tok});"/>'
    return f'<svg width="{size}" height="{size}" viewBox="0 0 24 24" shape-rendering="crispEdges" aria-hidden="true" style="display: block; fill: currentColor;">{p}</svg>'

ICONS = MAP
if __name__ == '__main__':
    for k in (sys.argv[1:] or MAP):
        g, sh, t = build(k)
        print(k, t)
        print('\n'.join(''.join('#' if g[y][x] else ('o' if sh[y][x] else '.') for x in range(24)) for y in range(24)))
